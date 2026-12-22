//! One thread does all the key work: it owns the hooks, the engine and the
//! timers, so nothing the window does can slow a key press down.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ptr::null_mut;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::system::{exe_name, open_event, process_of, window_title};
use crate::engine::{Engine, Recorded, Send as SendKey};
use crate::keys::{self, ESCAPE, Key, LBUTTON};
use crate::platform::{Command, Event};

/// Marks what we send, so our own hooks leave it alone.
const OURS: usize = 0x4341_5053;

/// How often to look at the title of the window in front, which can change
/// without Windows telling anyone.
const LOOK: Duration = Duration::from_millis(500);

pub struct Hook {
    commands: Option<Sender<Command>>,
    id: u32,
    thread: Option<JoinHandle<()>>,
}

impl Hook {
    pub fn start(on_event: impl Fn(Event) + Send + 'static) -> Hook {
        let (commands, inbox) = channel();
        let (ready, started) = channel();
        let thread = std::thread::spawn(move || run(inbox, ready, Box::new(on_event)));
        Hook { commands: Some(commands), id: started.recv().unwrap_or_default(), thread: Some(thread) }
    }

    pub fn send(&self, command: Command) {
        if let Some(commands) = &self.commands
            && commands.send(command).is_ok()
        {
            unsafe { PostThreadMessageW(self.id, WM_APP, 0, 0) };
        }
    }
}

/// Waits until every key we hold is let go of.
impl Drop for Hook {
    fn drop(&mut self) {
        self.commands = None;
        unsafe { PostThreadMessageW(self.id, WM_APP, 0, 0) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct State {
    engine: Engine,
    enabled: bool,
    toggle: Vec<Key>,
    open: Vec<Key>,
    watch: bool,
    picking: bool,
    /// Modifiers that are down right now.
    modifiers: HashSet<Key>,
    front: HWND,
    front_is_ours: bool,
    mouse_hook: HHOOK,
    emit: Box<dyn Fn(Event)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Runs `f` on the state, then sends the keys it asked for. The state is free
/// again by then, because sending calls straight back into our hooks.
fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    let (result, keys) = STATE.with(|cell| {
        let Ok(mut cell) = cell.try_borrow_mut() else {
            crate::platform::trace("BUSY".into());
            return None;
        };
        let state = cell.as_mut()?;
        let result = f(state);
        state.update_mouse_hook();
        Some((result, std::mem::take(&mut state.engine.out)))
    })?;
    send_keys(&keys);
    Some(result)
}

fn run(inbox: Receiver<Command>, ready: Sender<u32>, emit: Box<dyn Fn(Event)>) {
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        // Creates the message queue, so commands sent right away are not lost.
        PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set(Some(State {
            engine: Engine::default(),
            enabled: true,
            toggle: vec![],
            open: vec![],
            watch: false,
            picking: false,
            modifiers: HashSet::new(),
            front: null_mut(),
            front_is_ours: false,
            mouse_hook: null_mut(),
            emit,
        }));
        let module = GetModuleHandleW(std::ptr::null());
        let mut keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_DESKTOPSWITCH] {
            SetWinEventHook(event, event, null_mut(), Some(on_window_event), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
        let opened = open_event();
        let _ = ready.send(GetCurrentThreadId());

        let mut look_at = Instant::now();
        let mut precise = false;
        loop {
            let now = Instant::now();
            let next = STATE.with(|c| c.borrow().as_ref().and_then(|s| s.engine.next_tick()));
            if next.is_some() != precise {
                precise = !precise;
                if precise { timeBeginPeriod(1) } else { timeEndPeriod(1) };
            }
            let wake = next.unwrap_or(look_at).min(look_at);
            let wait = wake.saturating_duration_since(now).as_micros().div_ceil(1000) as u32;
            let woke = MsgWaitForMultipleObjectsEx(1, &opened, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if woke == WAIT_OBJECT_0 {
                with_state(|s| (s.emit)(Event::OpenPressed));
            }
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            loop {
                match inbox.try_recv() {
                    Ok(command) => _ = with_state(|s| s.command(command)),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        with_state(|s| s.engine.release_all());
                        UnhookWindowsHookEx(keyboard);
                        return;
                    }
                }
            }
            let now = Instant::now();
            with_state(|s| s.engine.tick(now));
            if now >= look_at {
                look_at = now + LOOK;
                with_state(|s| s.look());
            }
            if REHOOK.replace(false) {
                UnhookWindowsHookEx(keyboard);
                keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
            }
        }
    }
}

thread_local! {
    static REHOOK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl State {
    fn command(&mut self, command: Command) {
        match command {
            Command::Profiles(profiles) => {
                self.engine.set_profiles(profiles);
                self.look();
            }
            Command::Enabled(on) => {
                self.enabled = on;
                self.look();
            }
            Command::Shortcuts { toggle, open } => (self.toggle, self.open) = (toggle, open),
            Command::Record { combo } => self.engine.start_recording(combo),
            Command::StopRecording => {
                self.engine.stop_recording();
                self.picking = false;
            }
            Command::PickApp => self.picking = true,
            Command::Watch(on) => self.watch = on,
        }
    }

    /// Checks which app is in front. Remaps rest while our own window is, so
    /// a remapped left click can always be undone.
    fn look(&mut self) {
        self.front = unsafe { GetForegroundWindow() };
        let pid = process_of(self.front);
        self.front_is_ours = pid == std::process::id();
        let changed = if self.enabled && !self.front_is_ours && !self.front.is_null() {
            self.engine.focus(Some((&exe_name(pid), &window_title(self.front))))
        } else {
            self.engine.focus(None)
        };
        if let Some(names) = changed {
            crate::platform::trace(format!("active {names:?} front {:?} pid {pid}", self.front));
            (self.emit)(Event::Active(names));
        }
    }

    /// Returns true to block it.
    fn input(&mut self, key: Key, down: bool) -> bool {
        if key.is_modifier() {
            if down { self.modifiers.insert(key) } else { self.modifiers.remove(&key) };
        }
        if unsafe { GetForegroundWindow() } != self.front {
            self.look();
        }
        if self.watch && self.front_is_ours {
            (self.emit)(Event::Key(key, down));
        }
        if self.picking && down && (key == ESCAPE || key == LBUTTON) {
            self.picking = false;
            self.engine.swallow(key);
            (self.emit)(Event::PickedApp(if key == LBUTTON { app_under_pointer() } else { None }));
            return true;
        }
        if down && !self.engine.is_recording() && !self.engine.is_swallowed(key) {
            for (shortcut, event) in [(&self.toggle, Event::TogglePressed), (&self.open, Event::OpenPressed)] {
                if self.is_pressed(shortcut, key) {
                    self.engine.swallow(key);
                    (self.emit)(event);
                    return true;
                }
            }
        }
        let block = self.engine.key(key, down, Instant::now());
        match self.engine.recorded.take() {
            Some(Recorded::Keys(keys)) => (self.emit)(Event::Recorded(Some(keys))),
            Some(Recorded::Cancelled) => (self.emit)(Event::Recorded(None)),
            None => {}
        }
        block
    }

    fn is_pressed(&self, shortcut: &[Key], key: Key) -> bool {
        let Some((last, modifiers)) = shortcut.split_last() else { return false };
        let held: HashSet<Key> = self.modifiers.iter().filter(|m| **m != key).map(|m| m.either_side()).collect();
        *last == key && held == modifiers.iter().map(|m| m.either_side()).collect()
    }

    /// Mouse moves would come through here too, so only listen when needed.
    fn update_mouse_hook(&mut self) {
        let want = self.picking || self.engine.remaps_mouse() || self.watch && self.front_is_ours;
        unsafe {
            if want && self.mouse_hook.is_null() {
                let module = GetModuleHandleW(std::ptr::null());
                self.mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), module, 0);
            } else if !want && !self.mouse_hook.is_null() {
                UnhookWindowsHookEx(self.mouse_hook);
                self.mouse_hook = null_mut();
            }
        }
    }
}

fn app_under_pointer() -> Option<String> {
    unsafe {
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        let pid = process_of(GetAncestor(WindowFromPoint(at), GA_ROOT));
        let exe = exe_name(pid);
        (pid != std::process::id() && !exe.is_empty()).then_some(exe)
    }
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    let info = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
    let start = Instant::now();
    let late = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(info.time);
    let result = unsafe { on_key2(code, message, data) };
    let took = start.elapsed().as_millis();
    if late > 60 && late < 100000 || took > 30 {
        crate::platform::trace(format!("slow: key {} late {late} took {took} result {result}", info.vkCode));
    }
    result
}

unsafe fn on_key2(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        // 255 is not a key, some keyboards send it along with special ones.
        if info.dwExtraInfo != OURS && info.vkCode != 0xFF {
            let down = matches!(message as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let key = Key::from_event(info.vkCode as u16, info.flags & LLKHF_EXTENDED != 0);
            // Right Alt on many layouts is AltGr, and comes with a fake Left Ctrl.
            let fake = info.vkCode == VK_LCONTROL as u32 && info.scanCode & 0x200 != 0;
            let block = with_state(|s| {
                if fake { s.engine.is_recording() || s.engine.remaps(keys::RALT) } else { s.input(key, down) }
            });
            if block == Some(true) {
                return 1;
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

unsafe extern "system" fn on_mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && message as u32 != WM_MOUSEMOVE {
        let info = unsafe { &*(data as *const MSLLHOOKSTRUCT) };
        let extra = (info.mouseData >> 16) as i16;
        let side = if extra == XBUTTON1 as i16 { keys::XBUTTON1 } else { keys::XBUTTON2 };
        let event = match message as u32 {
            WM_LBUTTONDOWN => Some((keys::LBUTTON, true)),
            WM_LBUTTONUP => Some((keys::LBUTTON, false)),
            WM_RBUTTONDOWN => Some((keys::RBUTTON, true)),
            WM_RBUTTONUP => Some((keys::RBUTTON, false)),
            WM_MBUTTONDOWN => Some((keys::MBUTTON, true)),
            WM_MBUTTONUP => Some((keys::MBUTTON, false)),
            WM_XBUTTONDOWN => Some((side, true)),
            WM_XBUTTONUP => Some((side, false)),
            WM_MOUSEWHEEL if extra > 0 => Some((keys::WHEEL_UP, true)),
            WM_MOUSEWHEEL => Some((keys::WHEEL_DOWN, true)),
            WM_MOUSEHWHEEL if extra > 0 => Some((keys::WHEEL_RIGHT, true)),
            WM_MOUSEHWHEEL => Some((keys::WHEEL_LEFT, true)),
            _ => None,
        };
        if let Some((key, down)) = event
            && info.dwExtraInfo != OURS
            && with_state(|s| s.input(key, down)) == Some(true)
        {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

unsafe extern "system" fn on_window_event(
    _: HWINEVENTHOOK, event: u32, _: HWND, _: i32, _: i32, _: u32, _: u32,
) {
    with_state(|s| {
        if event == EVENT_SYSTEM_DESKTOPSWITCH {
            // The lock screen and admin prompts hide key releases from us, and
            // Windows can drop a hook while it is there.
            s.engine.forget_keys();
            s.modifiers.clear();
            REHOOK.set(true);
        }
        s.look();
    });
}

fn send_keys(list: &[SendKey]) {
    if list.is_empty() {
        return;
    }
    let inputs: Vec<INPUT> = list.iter().map(|&(key, down)| input(key, down)).collect();
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
}

fn input(key: Key, down: bool) -> INPUT {
    if key.is_mouse() {
        // Windows swaps the buttons again for people who have them swapped.
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let left = (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0);
        let right = (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0);
        let (on, off, data) = match key {
            keys::LBUTTON => if swapped { right } else { left },
            keys::RBUTTON => if swapped { left } else { right },
            keys::MBUTTON => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            keys::XBUTTON1 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1 as i32),
            keys::XBUTTON2 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2 as i32),
            keys::WHEEL_UP => (MOUSEEVENTF_WHEEL, 0, 120),
            keys::WHEEL_DOWN => (MOUSEEVENTF_WHEEL, 0, -120),
            keys::WHEEL_RIGHT => (MOUSEEVENTF_HWHEEL, 0, 120),
            _ => (MOUSEEVENTF_HWHEEL, 0, -120),
        };
        let mi = MOUSEINPUT {
            dx: 0,
            dy: 0,
            mouseData: data as _,
            dwFlags: if down { on } else { off },
            time: 0,
            dwExtraInfo: OURS,
        };
        return INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
    }
    let (vk, extended) = key.to_event();
    let mut flags = if down { 0 } else { KEYEVENTF_KEYUP };
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    // Many games read the scan code instead of the key code, so send both.
    let scan = unsafe { MapVirtualKeyW(vk.into(), MAPVK_VK_TO_VSC) } as u16;
    let ki = KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OURS };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}
