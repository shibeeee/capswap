//! Decides what happens when a key goes down or up. Knows nothing about
//! Windows: events go in, the keys to send come out.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::keys::{ESCAPE, Key};
use crate::profile::{Mode, Profile};

/// Games read the keyboard once per frame, so a press that is over instantly
/// can be missed. This is about two frames.
const TAP: Duration = Duration::from_millis(35);

struct Action {
    from: Key,
    to: Vec<Key>,
    mode: Mode,
    interval: Duration,
    pass: bool,
}

/// A profile, ready to use.
pub struct Ready {
    profile: Profile,
    actions: Vec<Rc<Action>>,
}

/// A key to press (`true`) or let go of.
pub type Send = (Key, bool);

#[derive(PartialEq, Debug)]
pub enum Recorded {
    Keys(Vec<Key>),
    Cancelled,
}

struct Recorder {
    combo: bool,
    held: Vec<Key>,
}

struct Timed {
    action: Rc<Action>,
    at: Instant,
}

#[derive(Default)]
pub struct Engine {
    profiles: Vec<Ready>,
    /// Indexes of the profiles in use, strongest first.
    active: Vec<usize>,
    live: HashMap<Key, Rc<Action>>,
    /// Remapped keys that are down, and what each is doing.
    down: HashMap<Key, Rc<Action>>,
    /// Keys we blocked on the way down. Their repeats and release stay blocked.
    swallowed: HashSet<Key>,
    latched: Vec<Rc<Action>>,
    /// How many sources hold each target.
    held: HashMap<Key, u32>,
    taps: Vec<Timed>,
    repeats: Vec<Timed>,
    recorder: Option<Recorder>,
    pub recorded: Option<Recorded>,
    pub out: Vec<Send>,
}

impl Engine {
    pub fn set_profiles(&mut self, profiles: Vec<Profile>) {
        self.release_all();
        self.active.clear();
        self.live.clear();
        let ready = |profile: Profile| {
            let action = |b: &crate::profile::Binding| {
                Some(Rc::new(Action {
                    from: b.from.value?,
                    to: b.to.value.clone()?,
                    mode: b.mode,
                    interval: Duration::from_millis(b.interval.into()),
                    pass: b.pass,
                }))
            };
            Ready { actions: profile.keys.iter().filter(|b| b.enabled).filter_map(action).collect(), profile }
        };
        self.profiles = profiles.into_iter().filter(|p| p.enabled).map(ready).collect();
    }

    /// Switches to what the app in front should have. `None` means nothing.
    /// Returns the names of the profiles in use when that changed.
    pub fn focus(&mut self, app: Option<(&str, &str)>) -> Option<Vec<String>> {
        let mut active = Vec::new();
        if let Some((exe, title)) = app {
            // A profile made for this app goes before one for every app.
            for scoped in [true, false] {
                active.extend(self.profiles.iter().enumerate().filter_map(|(i, r)| {
                    let p = &r.profile;
                    (p.apps.is_empty() != scoped && p.applies_to(exe, title)).then_some(i)
                }));
            }
        }
        if active == self.active {
            return None;
        }
        let mut live: HashMap<Key, Rc<Action>> = HashMap::new();
        for action in active.iter().flat_map(|&i| &self.profiles[i].actions) {
            live.entry(action.from).or_insert_with(|| action.clone());
        }
        let gone = |a: &Rc<Action>| !live.get(&a.from).is_some_and(|b| Rc::ptr_eq(a, b));
        let keys: Vec<Key> = self.down.iter().filter(|(_, a)| gone(a)).map(|(k, _)| *k).collect();
        let latched: Vec<_> = self.latched.iter().filter(|a| gone(a)).cloned().collect();
        for key in keys {
            self.let_go(key);
        }
        for action in latched {
            self.unlatch(&action);
        }
        self.live = live;
        self.active = active;
        Some(self.active.iter().map(|&i| self.profiles[i].profile.name.clone()).collect())
    }

    /// Whether this key does something in the app in front.
    pub fn remaps(&self, key: Key) -> bool {
        self.lookup(key).is_some()
    }

    pub fn remaps_mouse(&self) -> bool {
        self.live.keys().any(|k| k.is_mouse()) || self.recorder.is_some() || self.swallowed.iter().any(|k| k.is_mouse())
    }

    fn lookup(&self, key: Key) -> Option<&Rc<Action>> {
        self.live.get(&key).or_else(|| self.live.get(&key.either_side()))
    }

    /// A key went down or up. Returns true when the app must not see it.
    pub fn key(&mut self, key: Key, down: bool, now: Instant) -> bool {
        if self.recorder.is_some() {
            return self.record_key(key, down);
        }
        if !down {
            self.let_go(key);
            return self.swallowed.remove(&key);
        }
        if let Some(action) = self.down.get(&key).cloned() {
            // Windows repeats a held key. Pass that on, so Backspace still works.
            if let (Mode::Hold, Some(&last)) = (action.mode, action.to.last())
                && !last.is_mouse()
            {
                self.out.push((last, true));
            }
            return !action.pass;
        }
        if self.swallowed.contains(&key) {
            return true;
        }
        let Some(action) = self.lookup(key).cloned() else { return false };

        if key.is_wheel() {
            // A notch of the wheel is over as soon as it starts.
            match action.mode {
                Mode::Toggle => self.toggle(&action),
                _ => self.tap(&action, now),
            }
            return !action.pass;
        }
        self.down.insert(key, action.clone());
        if !action.pass {
            self.swallowed.insert(key);
        }
        match action.mode {
            Mode::Hold => self.press(&action),
            Mode::Tap => self.tap(&action, now),
            Mode::Toggle => self.toggle(&action),
            Mode::Repeat => {
                self.tap(&action, now);
                self.repeats.push(Timed { at: now + action.interval, action: action.clone() });
            }
        }
        !action.pass
    }

    /// Blocks the rest of a key press that something else has dealt with.
    pub fn swallow(&mut self, key: Key) {
        self.swallowed.insert(key);
    }

    fn let_go(&mut self, key: Key) {
        let Some(action) = self.down.remove(&key) else { return };
        self.repeats.retain(|r| !Rc::ptr_eq(&r.action, &action));
        if action.mode == Mode::Hold {
            self.unpress(&action);
        }
    }

    fn toggle(&mut self, action: &Rc<Action>) {
        if self.latched.iter().any(|a| Rc::ptr_eq(a, action)) {
            self.unlatch(action);
        } else {
            self.latched.push(action.clone());
            self.press(action);
        }
    }

    fn unlatch(&mut self, action: &Rc<Action>) {
        self.latched.retain(|a| !Rc::ptr_eq(a, action));
        self.unpress(action);
    }

    fn tap(&mut self, action: &Rc<Action>, now: Instant) {
        if let Some(i) = self.taps.iter().position(|t| Rc::ptr_eq(&t.action, action)) {
            self.taps.remove(i);
            self.unpress(action);
        }
        self.press(action);
        let length = if action.mode == Mode::Repeat { TAP.min(action.interval / 2) } else { TAP };
        self.taps.push(Timed { action: action.clone(), at: now + length });
    }

    /// Two keys may hold the same target. It comes up when the last one lets go.
    fn press(&mut self, action: &Action) {
        for &key in &action.to {
            if key.is_wheel() {
                self.out.push((key, true));
                continue;
            }
            let count = self.held.entry(key).or_default();
            *count += 1;
            if *count == 1 {
                self.out.push((key, true));
            }
        }
    }

    fn unpress(&mut self, action: &Action) {
        for &key in action.to.iter().rev() {
            let Some(count) = self.held.get_mut(&key) else { continue };
            *count -= 1;
            if *count == 0 {
                self.held.remove(&key);
                self.out.push((key, false));
            }
        }
    }

    /// Does whatever is due by now.
    pub fn tick(&mut self, now: Instant) {
        while let Some(i) = self.taps.iter().position(|t| t.at <= now) {
            let action = self.taps.remove(i).action;
            self.unpress(&action);
        }
        let mut due = Vec::new();
        for r in self.repeats.iter_mut().filter(|r| r.at <= now) {
            r.at = (r.at + r.action.interval).max(now);
            due.push(r.action.clone());
        }
        for action in due {
            self.tap(&action, now);
        }
    }

    pub fn next_tick(&self) -> Option<Instant> {
        self.taps.iter().chain(&self.repeats).map(|t| t.at).min()
    }

    pub fn release_all(&mut self) {
        for key in self.down.keys().copied().collect::<Vec<_>>() {
            self.let_go(key);
        }
        for action in std::mem::take(&mut self.latched) {
            self.unpress(&action);
        }
        for tap in std::mem::take(&mut self.taps) {
            self.unpress(&tap.action);
        }
    }

    /// Windows may have dropped key releases, for example on the lock screen.
    pub fn forget_keys(&mut self) {
        self.release_all();
        self.swallowed.clear();
    }

    /// Catches the next key instead of acting on it. With `combo`, modifiers
    /// held at the time are included.
    pub fn start_recording(&mut self, combo: bool) {
        self.release_all();
        self.recorded = None;
        self.recorder = Some(Recorder { combo, held: Vec::new() });
    }

    pub fn stop_recording(&mut self) {
        self.recorder = None;
    }

    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }

    pub fn is_swallowed(&self, key: Key) -> bool {
        self.swallowed.contains(&key)
    }

    fn record_key(&mut self, key: Key, down: bool) -> bool {
        let Some(rec) = &mut self.recorder else { return false };
        if !down {
            // A modifier pressed and released on its own.
            if rec.combo && rec.held.contains(&key) {
                self.recorded = Some(Recorded::Keys(vec![key]));
                self.recorder = None;
            }
            return self.swallowed.remove(&key);
        }
        if !key.is_wheel() {
            self.swallowed.insert(key);
        }
        if key == ESCAPE && rec.held.is_empty() {
            self.recorded = Some(Recorded::Cancelled);
        } else if rec.combo && key.is_modifier() {
            if !rec.held.contains(&key) {
                rec.held.push(key);
            }
            return true;
        } else {
            let mut keys: Vec<Key> = rec.held.iter().map(|k| k.either_side()).collect();
            keys.push(key);
            self.recorded = Some(Recorded::Keys(keys));
        }
        self.recorder = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::parse_combo;

    struct Bench(Engine, Instant);

    impl Bench {
        fn new(keys: &str) -> Bench {
            let mut e = Engine::default();
            let text = format!("[profile]\nname=T\nenabled=yes\nmatch=game.exe\n[keys]\n{keys}");
            let all = "[profile]\nname=All\nenabled=yes\n[keys]\ne = z\nk = j";
            e.set_profiles(vec![Profile::parse(all, ""), Profile::parse(&text, "")]);
            e.focus(Some(("game.exe", "")));
            Bench(e, Instant::now())
        }

        /// "+e -e 50" presses e, lets go of it and waits 50 ms. What the app
        /// sees comes back the same way, blocked keys left out.
        fn run(&mut self, steps: &str) -> String {
            let mut seen = Vec::new();
            for step in steps.split_whitespace() {
                if let Ok(ms) = step.parse::<u64>() {
                    for _ in 0..ms {
                        self.1 += Duration::from_millis(1);
                        self.0.tick(self.1);
                    }
                } else {
                    let key = parse_combo(&step[1..]).unwrap()[0];
                    if !self.0.key(key, step.starts_with('+'), self.1) {
                        seen.push(step.to_string());
                    }
                }
                let name = |(k, down): Send| format!("{}{}", if down { '+' } else { '-' }, k.name());
                seen.extend(self.0.out.drain(..).map(name));
            }
            seen.join(" ")
        }
    }

    fn run(keys: &str, steps: &str) -> String {
        Bench::new(keys).run(steps)
    }

    #[test]
    fn hold_blocks_the_original() {
        assert_eq!(run("e = RButton", "+e 100 -e"), "+RButton -RButton");
        assert_eq!(run("e = RButton", "+w -w"), "+w -w");
        assert_eq!(run("e = none", "+e +e -e"), "");
        assert_eq!(run("e = b, off\nx = y", "+e -e"), "+z -z", "an off line does not hide another profile");
    }

    #[test]
    fn held_keys_repeat_but_buttons_do_not() {
        assert_eq!(run("u = b", "+u +u +u -u"), "+b +b +b -b");
        assert_eq!(run("u = RButton", "+u +u -u"), "+RButton -RButton");
    }

    #[test]
    fn shared_targets_wait_for_the_last_key() {
        assert_eq!(run("u = b\ni = b", "+u +i -u -i"), "+b -b");
    }

    #[test]
    fn tap_toggle_and_repeat() {
        assert_eq!(run("t = x, tap", "+t 34 1 100 -t"), "+x -x");
        assert_eq!(run("g = x, toggle", "+g -g 100 +w -w +g -g"), "+x +w -w -x");
        assert_eq!(run("y = x, repeat 50", "+y 120 -y 100"), "+x -x +x -x +x -x");
    }

    #[test]
    fn combinations_and_wheel() {
        assert_eq!(run("Semicolon = Ctrl+x", "+Semicolon -Semicolon"), "+Ctrl +x -x -Ctrl");
        assert_eq!(run("WheelDown = r", "+WheelDown 50"), "+r -r");
        assert_eq!(run("j = WheelUp", "+j -j"), "+WheelUp");
    }

    #[test]
    fn pass_lets_the_original_through() {
        assert_eq!(run("p = q, pass", "+p -p"), "+p +q -p -q");
    }

    #[test]
    fn either_side_of_a_modifier() {
        assert_eq!(run("Ctrl = x", "+RCtrl -RCtrl"), "+x -x");
        assert_eq!(run("Ctrl = x\nRCtrl = y", "+RCtrl -RCtrl +LCtrl -LCtrl"), "+y -y +x -x");
    }

    #[test]
    fn leaving_the_app_lets_go_of_everything() {
        let mut b = Bench::new("e = RButton\ng = x, toggle\ny = c, repeat 50");
        assert_eq!(b.run("+e +g -g +y"), "+RButton +x +c");
        assert_eq!(b.0.focus(Some(("other.exe", ""))), Some(vec!["All".to_string()]));
        let mut out = b.run("40");
        out = out.split(' ').map(String::from).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(" ");
        assert_eq!(out, "-RButton -c -x");
        assert_eq!(b.run("+e +e -e"), "", "the key still held does not start typing");
        assert_eq!(b.run("+e -e"), "+z -z", "the profile for every app takes over");
        assert!(b.0.held.is_empty() && b.0.down.is_empty() && b.0.swallowed.contains(&Key::parse("y").unwrap()));
    }

    #[test]
    fn the_app_profile_wins() {
        assert_eq!(run("e = b", "+e -e +k -k"), "+b -b +j -j");
    }

    #[test]
    fn mashing_never_leaks() {
        let mut b = Bench::new("u = b\ne = RButton");
        let seen = b.run(&"+u +e -u -e ".repeat(200));
        assert!(!seen.split(' ').any(|s| matches!(s, "+u" | "-u" | "+e" | "-e")));
        assert_eq!(seen.split(' ').count(), 800);
    }

    #[test]
    fn recording() {
        let rec = |combo, steps: &str| {
            let mut b = Bench::new("e = b");
            b.0.start_recording(combo);
            let seen = b.run(steps);
            assert_eq!(seen, "", "recording blocks everything");
            match b.0.recorded.take() {
                Some(Recorded::Keys(k)) => crate::keys::combo_name(&k),
                other => format!("{other:?}"),
            }
        };
        assert_eq!(rec(false, "+e -e"), "e");
        assert_eq!(rec(true, "+LCtrl +LShift +c -c -LShift -LCtrl"), "Ctrl+Shift+c");
        assert_eq!(rec(true, "+RAlt -RAlt"), "RAlt");
        assert_eq!(rec(false, "+LShift -LShift"), "LShift");
        assert_eq!(rec(true, "+RButton -RButton"), "RButton");
        assert_eq!(rec(true, "+WheelUp"), "WheelUp");
        assert_eq!(rec(true, "+Escape -Escape"), "Some(Cancelled)");
    }
}
