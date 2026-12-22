use std::io;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{from_wide, wide};
use crate::APP_NAME;
use crate::platform::RunningApp;

pub fn char_to_vk(c: char) -> Option<u16> {
    let mut units = [0u16; 2];
    let [unit] = c.encode_utf16(&mut units) else { return None };
    match unsafe { VkKeyScanW(*unit) } {
        -1 => None,
        found => Some(found as u16 & 0xFF),
    }
}

pub fn vk_to_char(vk: u16) -> Option<char> {
    // The top bit marks an accent key.
    let c = unsafe { MapVirtualKeyW(vk.into(), MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
    char::from_u32(c).filter(|c| !c.is_control()).and_then(|c| c.to_lowercase().next())
}

pub(super) fn process_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

/// "game.exe", or nothing when Windows will not say.
pub(super) fn exe_name(pid: u32) -> String {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return String::new();
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&path[..len as usize]);
        path.rsplit('\\').next().unwrap_or_default().into()
    }
}

/// Uses `InternalGetWindowText`, which never waits for an app that hangs.
pub(super) fn window_title(hwnd: HWND) -> String {
    let mut title = [0u16; 256];
    unsafe { InternalGetWindowText(hwnd, title.as_mut_ptr(), title.len() as i32) };
    from_wide(&title)
}

/// Every app with a window open, once each.
pub fn running_apps() -> Vec<RunningApp> {
    unsafe extern "system" fn each(hwnd: HWND, list: LPARAM) -> windows_sys::core::BOOL {
        let list = unsafe { &mut *(list as *mut Vec<RunningApp>) };
        let mut cloaked = 0u32;
        let hidden = unsafe {
            DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
            IsWindowVisible(hwnd) == 0
                || cloaked != 0
                || !GetWindow(hwnd, GW_OWNER).is_null()
                || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        };
        let pid = process_of(hwnd);
        if hidden || pid == std::process::id() {
            return 1;
        }
        let (exe, title) = (exe_name(pid), window_title(hwnd));
        if !exe.is_empty() && !title.is_empty() && title != "Program Manager" && !list.iter().any(|a| a.exe == exe) {
            list.push(RunningApp { exe, title });
        }
        1
    }
    let mut list: Vec<RunningApp> = Vec::new();
    unsafe { EnumWindows(Some(each), (&raw mut list) as LPARAM) };
    list.sort_by_key(|a| a.exe.to_lowercase());
    list
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn autostart_command() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    format!("\"{}\" --background", exe.display())
}

/// Only true when it starts this copy, not one that was moved or deleted.
pub fn starts_with_windows() -> bool {
    let mut value = [0u16; 1024];
    let mut size = size_of_val(&value) as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(APP_NAME).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    found == 0 && from_wide(&value) == autostart_command()
}

pub fn set_starts_with_windows(on: bool) -> io::Result<()> {
    let (key, name) = (wide(RUN_KEY), wide(APP_NAME));
    let result = unsafe {
        if on {
            let value = wide(&autostart_command());
            let bytes = (value.len() * 2) as u32;
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), bytes)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        }
    };
    match result {
        0 => Ok(()),
        ERROR_FILE_NOT_FOUND if !on => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

fn shell(verb: &str, file: &str, arguments: &str) -> bool {
    let (verb, file, arguments) = (wide(verb), wide(file), wide(arguments));
    let done =
        unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), arguments.as_ptr(), null(), SW_SHOWNORMAL) };
    done as usize > 32
}

pub fn open_folder(path: &Path) {
    shell("open", &path.display().to_string(), "");
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Returns true when the new copy was started and this one should quit.
pub fn restart_as_admin() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    shell("runas", &exe.display().to_string(), "--replace")
}

pub(super) fn open_event() -> HANDLE {
    unsafe { CreateEventW(null(), 0, 0, wide("Local\\Capswap.Open").as_ptr()) }
}

/// Only one copy may run. A second one asks the first to show its window.
pub fn already_running() -> bool {
    // The old copy needs a moment to quit after a restart as administrator.
    let tries = if std::env::args().any(|a| a == "--replace") { 50 } else { 1 };
    for attempt in 1..=tries {
        unsafe {
            let mutex = CreateMutexW(null(), 0, wide("Local\\Capswap.Running").as_ptr());
            if !mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS {
                return false; // Held until this process ends.
            }
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
        }
        if attempt < tries {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    unsafe {
        let event = open_event();
        SetEvent(event);
        CloseHandle(event);
    }
    true
}

/// Next to the exe when there is a profiles folder there, otherwise in AppData.
pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    match exe.parent() {
        Some(dir) if dir.join("profiles").is_dir() => dir.into(),
        _ => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(APP_NAME),
    }
}

/// Moves a file to the Recycle Bin.
pub fn recycle(path: &Path) -> io::Result<()> {
    let mut from = wide(&path.display().to_string());
    from.push(0); // The list of files ends with an empty one.
    let mut job: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    job.wFunc = FO_DELETE;
    job.pFrom = from.as_ptr();
    job.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16;
    match unsafe { SHFileOperationW(&mut job) } {
        0 => Ok(()),
        _ => std::fs::remove_file(path),
    }
}

/// Makes the title bar the same colour as the window below it.
pub fn style_title_bar(window: isize, dark: bool, colour: [u8; 3]) {
    let window = window as HWND;
    let dark = i32::from(dark);
    let [r, g, b] = colour.map(u32::from);
    let colour = r | g << 8 | b << 16;
    unsafe {
        DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), 4);
        // Windows 10 does not know this one and ignores it.
        DwmSetWindowAttribute(window, DWMWA_CAPTION_COLOR as u32, (&raw const colour).cast(), 4);
    }
}

pub fn bring_to_front(window: isize) {
    unsafe {
        if IsIconic(window as HWND) != 0 {
            ShowWindow(window as HWND, SW_RESTORE);
        }
        // Windows only lets an app come forward if it had the last input, so
        // send an empty mouse event first.
        let mut nothing: INPUT = std::mem::zeroed();
        nothing.r#type = INPUT_MOUSE;
        SendInput(1, &nothing, size_of::<INPUT>() as i32);
        let before = GetForegroundWindow();
        let ok = SetForegroundWindow(window as HWND);
        crate::platform::trace(format!("front: window {window:x} was {before:?} ok {ok} now {:?}", GetForegroundWindow()));
    }
}
