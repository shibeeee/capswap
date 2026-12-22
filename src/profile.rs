//! A profile: some remapped keys and the apps they work in, stored as a small
//! text file that is pleasant to edit by hand.

use crate::keys::{Key, combo_name, parse_combo};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// Down for as long as the key is held.
    #[default]
    Hold,
    /// One quick press.
    Tap,
    /// Press for on, press again for off.
    Toggle,
    /// Again and again while the key is held.
    Repeat,
}

pub const FASTEST_REPEAT: u32 = 20;

/// Text the way it was written, and what it means if it means anything.
#[derive(Clone, PartialEq, Debug)]
pub struct Named<T> {
    pub text: String,
    pub value: Option<T>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Binding {
    pub from: Named<Key>,
    /// Empty means the key is blocked.
    pub to: Named<Vec<Key>>,
    pub mode: Mode,
    pub interval: u32,
    /// Also let the original key through.
    pub pass: bool,
    pub enabled: bool,
    pub note: String,
    above: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub enabled: bool,
    /// Empty means every app.
    pub apps: Vec<String>,
    pub keys: Vec<Binding>,
    head: Vec<String>,
    tail: Vec<String>,
}

impl Binding {
    pub fn new(from: Key, to: Vec<Key>) -> Binding {
        Binding {
            from: Named { text: from.name(), value: Some(from) },
            to: name_target(to),
            mode: Mode::Hold,
            interval: 60,
            pass: false,
            enabled: true,
            note: String::new(),
            above: Vec::new(),
        }
    }

    fn parse(from: &str, value: &str) -> Binding {
        let (value, note) = split_note(value);
        let mut parts = value.split(',').map(str::trim).filter(|p| !p.is_empty());
        let to = parts.next().unwrap_or("none");
        let mut b = Binding::new(Key(0x41), vec![]);
        b.from = Named { value: Key::parse(from), text: from.into() };
        if let Some(key) = b.from.value {
            b.from.text = key.name();
        }
        b.to = if to.eq_ignore_ascii_case("none") {
            name_target(vec![])
        } else {
            match parse_combo(to) {
                Some(keys) => name_target(keys),
                None => Named { text: to.into(), value: None },
            }
        };
        b.note = note.into();
        for option in parts {
            let option = option.to_ascii_lowercase();
            match option.as_str() {
                "hold" => b.mode = Mode::Hold,
                "tap" => b.mode = Mode::Tap,
                "toggle" => b.mode = Mode::Toggle,
                "pass" => b.pass = true,
                "off" => b.enabled = false,
                _ => {
                    // "turbo" is what version 2 called it.
                    if let Some(ms) = option.strip_prefix("repeat").or(option.strip_prefix("turbo")) {
                        b.mode = Mode::Repeat;
                        b.interval = ms.trim().parse().unwrap_or(60).max(FASTEST_REPEAT);
                    }
                }
            }
        }
        b
    }

    /// Takes on the settings of another, but keeps the comments above it.
    pub fn replace(&mut self, with: Binding) {
        *self = Binding { above: std::mem::take(&mut self.above), enabled: self.enabled, ..with };
    }

    fn value(&self) -> String {
        let mut out = self.to.text.clone();
        match self.mode {
            Mode::Hold => {}
            Mode::Tap => out += ", tap",
            Mode::Toggle => out += ", toggle",
            Mode::Repeat => out += &format!(", repeat {}", self.interval),
        }
        if self.pass {
            out += ", pass";
        }
        if !self.enabled {
            out += ", off";
        }
        out
    }

    /// What is wrong with it, if anything is.
    pub fn problem(&self) -> Option<String> {
        if self.from.value.is_none() {
            return Some(format!("There is no key called {}", self.from.text));
        }
        if self.to.value.is_none() {
            return Some(format!("There is no key called {}", self.to.text));
        }
        None
    }
}

fn name_target(keys: Vec<Key>) -> Named<Vec<Key>> {
    let text = if keys.is_empty() { "none".into() } else { combo_name(&keys) };
    Named { text, value: Some(keys) }
}

impl Profile {
    pub fn parse(text: &str, fallback_name: &str) -> Profile {
        let mut p = Profile { name: fallback_name.into(), ..Profile::default() };
        let mut section = String::new();
        let mut above: Vec<String> = Vec::new();

        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.is_empty() || line.starts_with(';') {
                above.push(line.into());
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.trim().to_ascii_lowercase();
                if section == "profile" {
                    p.head = std::mem::take(&mut above);
                }
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            if section == "profile" {
                let (value, _) = split_note(value);
                match key.to_ascii_lowercase().as_str() {
                    "name" if !value.is_empty() => p.name = value.into(),
                    "description" => p.description = value.into(),
                    "enabled" => {
                        p.enabled = matches!(value.to_ascii_lowercase().as_str(), "1" | "yes" | "true" | "on")
                    }
                    "match" | "apps" => p.apps = split_list(value),
                    _ => {}
                }
            } else if section == "keys" && !key.is_empty() {
                let mut b = Binding::parse(key, value);
                b.above = std::mem::take(&mut above);
                p.keys.push(b);
            }
        }
        p.tail = above;
        // Blank lines at the edges are layout, not something to keep.
        for list in [&mut p.head, &mut p.tail] {
            while list.last().is_some_and(|l| l.is_empty()) {
                list.pop();
            }
        }
        if let Some(first) = p.keys.first_mut() {
            let blank = first.above.iter().take_while(|l| l.is_empty()).count();
            first.above.drain(..blank);
        }
        p
    }

    pub fn format(&self) -> String {
        let mut lines: Vec<String> = self.head.clone();
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push("[profile]".into());
        lines.push(format!("name        = {}", self.name));
        lines.push(format!("description = {}", self.description).trim_end().into());
        lines.push(format!("enabled     = {}", if self.enabled { "yes" } else { "no" }));
        lines.push(format!("match       = {}", self.apps.join(", ")).trim_end().into());
        lines.push(String::new());
        lines.push("[keys]".into());
        let width = self.keys.iter().map(|b| b.from.text.chars().count()).max().unwrap_or(0);
        for b in &self.keys {
            lines.extend(b.above.iter().cloned());
            let line = format!("{:width$} = {}", b.from.text, b.value());
            lines.push(if b.note.is_empty() { line } else { format!("{line:<24} ; {}", b.note) });
        }
        lines.extend(self.tail.iter().cloned());
        lines.push(String::new());
        lines.join("\r\n")
    }

    /// Whether it works in this app, going by its file name or window title.
    pub fn applies_to(&self, exe: &str, title: &str) -> bool {
        self.apps.is_empty() || self.apps.iter().any(|app| app_matches(app, exe, title))
    }
}

fn app_matches(app: &str, exe: &str, title: &str) -> bool {
    let app = app.to_lowercase();
    if app.ends_with(".exe") {
        wildcard(app.as_bytes(), exe.to_lowercase().as_bytes())
    } else {
        title.to_lowercase().contains(&app)
    }
}

fn wildcard(pattern: &[u8], text: &[u8]) -> bool {
    match (pattern.first(), text.first()) {
        (None, None) => true,
        (Some(b'*'), _) => wildcard(&pattern[1..], text) || !text.is_empty() && wildcard(pattern, &text[1..]),
        (Some(b'?'), Some(_)) => wildcard(&pattern[1..], &text[1..]),
        (Some(p), Some(t)) => p == t && wildcard(&pattern[1..], &text[1..]),
        _ => false,
    }
}

/// "value ; note". The semicolon only counts after a space.
fn split_note(value: &str) -> (&str, &str) {
    if let Some(note) = value.strip_prefix(';') {
        return ("", note.trim());
    }
    match value.find(" ;").or(value.find("\t;")) {
        Some(at) => (value[..at].trim(), value[at + 2..].trim()),
        None => (value, ""),
    }
}

pub fn split_list(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect()
}

/// Typed text made safe for one line of a file.
pub fn clean(text: &str) -> String {
    let parts = text.split([';', '\r', '\n']).map(str::trim).filter(|p| !p.is_empty());
    parts.collect::<Vec<_>>().join(", ")
}

/// Explains why a remap that is switched on will not do what it says.
pub fn conflict(profiles: &[Profile], at: usize, b: &Binding) -> Option<String> {
    if let Some(problem) = b.problem() {
        return Some(problem);
    }
    let p = &profiles[at];
    if !b.enabled || !p.enabled {
        return None;
    }
    for (i, q) in profiles.iter().enumerate() {
        if i == at || !q.enabled || !q.keys.iter().any(|k| k.enabled && k.from.value == b.from.value) {
            continue;
        }
        let shared = p.apps.iter().any(|a| q.apps.iter().any(|c| a.eq_ignore_ascii_case(c)));
        match (p.apps.is_empty(), q.apps.is_empty()) {
            (true, false) => return Some(format!("{} uses this key in {}", q.name, q.apps.join(", "))),
            (true, true) if i < at => return Some(format!("{} already uses this key", q.name)),
            (false, false) if i < at && shared => return Some(format!("{} already uses this key", q.name)),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::RBUTTON;

    #[test]
    fn starters_are_tidy_and_valid() {
        for (file, text) in crate::store::STARTERS {
            let p = Profile::parse(text, "");
            assert_eq!(p.format().replace('\r', ""), text.replace('\r', ""), "{file}");
            for b in &p.keys {
                assert_eq!(b.problem(), None, "{file}");
            }
        }
    }

    #[test]
    fn options() {
        let b = Binding::parse("e", "RButton, TURBO 80, pass, off ; hello");
        assert_eq!((b.mode, b.interval, b.pass, b.enabled), (Mode::Repeat, 80, true, false));
        assert_eq!((b.to.value.unwrap(), b.note.as_str()), (vec![RBUTTON], "hello"));
        assert_eq!(Binding::parse("e", "x, repeat 1").interval, FASTEST_REPEAT);
        assert_eq!(Binding::parse("e", "").to.value, Some(vec![]));
        assert_eq!(Binding::parse("e", "none ; nothing").to.value, Some(vec![]));
        assert_eq!(Binding::parse("e", "RButton, block").problem(), None, "option from version 2.0");
    }

    #[test]
    fn mistakes_survive_a_save() {
        let text = "[profile]\nname = A\n[keys]\nx = RButon, tap\nwat = b\n";
        let p = Profile::parse(&Profile::parse(text, "").format(), "");
        assert_eq!(p.keys[0].problem().unwrap(), "There is no key called RButon");
        assert_eq!((p.keys[0].mode, p.keys[1].from.text.as_str()), (Mode::Tap, "wat"));
    }

    #[test]
    fn comments_survive_a_save() {
        let p = Profile::parse("; top\n[profile]\nname = A\n[keys]\n; why\ne = x ; note\n; end", "");
        let want = "; top\n\n[profile]\nname        = A\ndescription =\nenabled     = no\nmatch       =\n\n\
                    [keys]\n; why\ne = x                    ; note\n; end\n";
        assert_eq!(p.format().replace('\r', ""), want);
    }

    #[test]
    fn junk_is_harmless() {
        let p = Profile::parse("===\n[\n]\n[keys]\n= x\nfoo\n[x", "Fallback");
        assert_eq!((p.keys.len(), p.name.as_str()), (0, "Fallback"));
        assert_eq!(clean("a; b\r\n[keys]"), "a, b, [keys]");
    }

    #[test]
    fn apps() {
        let on = |app: &str, exe, title| app_matches(app, exe, title);
        assert!(on("Game*.exe", "GAME2.EXE", ""));
        assert!(!on("Game*.exe", "MyGame.exe", ""));
        assert!(!on("abc.exe", "abcXexe", ""));
        assert!(on("puzzle", "x.exe", "Space Puzzle"));
        assert!(!on("*.exe", "", ""));
        assert!(Profile::default().applies_to("", ""));
    }

    #[test]
    fn conflicts() {
        let all = Profile::parse("[profile]\nname=All\nenabled=yes\n[keys]\ne=a", "");
        let one = Profile::parse("[profile]\nname=One\nenabled=yes\nmatch=x.exe\n[keys]\ne=b", "");
        let list = [all, one];
        assert_eq!(conflict(&list, 0, &list[0].keys[0]).unwrap(), "One uses this key in x.exe");
        assert_eq!(conflict(&list, 1, &list[1].keys[0]), None);
    }
}
