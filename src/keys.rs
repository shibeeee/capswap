//! Keys and mouse buttons, and the names they go by.

use std::fmt;

/// A Windows virtual key code, plus a flag for keys that share one with
/// another key (`PAD`), and codes of our own for the mouse (`MOUSE`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(pub u16);

const PAD: u16 = 0x100;
const MOUSE: u16 = 0x200;

pub const LBUTTON: Key = Key(MOUSE | 1);
pub const RBUTTON: Key = Key(MOUSE | 2);
pub const MBUTTON: Key = Key(MOUSE | 3);
pub const XBUTTON1: Key = Key(MOUSE | 4);
pub const XBUTTON2: Key = Key(MOUSE | 5);
pub const WHEEL_UP: Key = Key(MOUSE | 6);
pub const WHEEL_DOWN: Key = Key(MOUSE | 7);
pub const WHEEL_LEFT: Key = Key(MOUSE | 8);
pub const WHEEL_RIGHT: Key = Key(MOUSE | 9);
pub const ESCAPE: Key = Key(0x1B);
pub const RALT: Key = Key(0xA5);
/// Either Windows key. Windows itself has no code for that.
const WIN: Key = Key(0x15B);

/// name in files, code, label on a keycap, other accepted names
#[rustfmt::skip]
const TABLE: &[(&str, u16, &str, &[&str])] = &[
    ("LButton", LBUTTON.0, "Left click", &[]), ("RButton", RBUTTON.0, "Right click", &[]),
    ("MButton", MBUTTON.0, "Middle click", &[]),
    ("XButton1", XBUTTON1.0, "Mouse back", &[]), ("XButton2", XBUTTON2.0, "Mouse forward", &[]),
    ("WheelUp", WHEEL_UP.0, "Scroll up", &[]), ("WheelDown", WHEEL_DOWN.0, "Scroll down", &[]),
    ("WheelLeft", WHEEL_LEFT.0, "Scroll left", &[]), ("WheelRight", WHEEL_RIGHT.0, "Scroll right", &[]),
    ("Backspace", 0x08, "Backspace", &["BS"]), ("Tab", 0x09, "Tab", &[]),
    ("Enter", 0x0D, "Enter", &["Return"]), ("NumpadEnter", PAD | 0x0D, "Num Enter", &[]),
    ("Shift", 0x10, "Shift", &[]), ("Ctrl", 0x11, "Ctrl", &["Control"]), ("Alt", 0x12, "Alt", &["Menu"]),
    ("Win", WIN.0, "Windows", &[]),
    ("Pause", 0x13, "Pause", &["Break"]), ("CapsLock", 0x14, "Caps Lock", &[]),
    ("Escape", 0x1B, "Esc", &["Esc"]), ("Space", 0x20, "Space", &[]),
    ("PgUp", 0x21, "Page Up", &["PageUp"]), ("PgDn", 0x22, "Page Down", &["PageDown"]),
    ("End", 0x23, "End", &[]), ("Home", 0x24, "Home", &[]),
    ("Left", 0x25, "←", &[]), ("Up", 0x26, "↑", &[]), ("Right", 0x27, "→", &[]), ("Down", 0x28, "↓", &[]),
    ("PrintScreen", 0x2C, "Print Screen", &[]), ("Insert", 0x2D, "Insert", &["Ins"]), ("Delete", 0x2E, "Delete", &["Del"]),
    ("Help", 0x2F, "Help", &[]), ("LWin", 0x5B, "Left Windows", &[]), ("RWin", 0x5C, "Right Windows", &[]),
    ("AppsKey", 0x5D, "Menu", &[]), ("Sleep", 0x5F, "Sleep", &[]),
    ("Numpad0", 0x60, "Num 0", &[]), ("Numpad1", 0x61, "Num 1", &[]), ("Numpad2", 0x62, "Num 2", &[]),
    ("Numpad3", 0x63, "Num 3", &[]), ("Numpad4", 0x64, "Num 4", &[]), ("Numpad5", 0x65, "Num 5", &[]),
    ("Numpad6", 0x66, "Num 6", &[]), ("Numpad7", 0x67, "Num 7", &[]), ("Numpad8", 0x68, "Num 8", &[]),
    ("Numpad9", 0x69, "Num 9", &[]), ("NumpadMult", 0x6A, "Num *", &[]), ("NumpadAdd", 0x6B, "Num +", &[]),
    ("NumpadSub", 0x6D, "Num -", &[]), ("NumpadDot", 0x6E, "Num .", &[]), ("NumpadDiv", 0x6F, "Num /", &[]),
    ("NumpadPgUp", PAD | 0x21, "Num Page Up", &[]), ("NumpadPgDn", PAD | 0x22, "Num Page Down", &[]),
    ("NumpadEnd", PAD | 0x23, "Num End", &[]), ("NumpadHome", PAD | 0x24, "Num Home", &[]),
    ("NumpadLeft", PAD | 0x25, "Num ←", &[]), ("NumpadUp", PAD | 0x26, "Num ↑", &[]),
    ("NumpadRight", PAD | 0x27, "Num →", &[]), ("NumpadDown", PAD | 0x28, "Num ↓", &[]),
    ("NumpadIns", PAD | 0x2D, "Num Insert", &[]), ("NumpadDel", PAD | 0x2E, "Num Delete", &[]),
    ("NumpadClear", 0x0C, "Num Clear", &[]),
    ("NumLock", 0x90, "Num Lock", &[]), ("ScrollLock", 0x91, "Scroll Lock", &[]),
    ("LShift", 0xA0, "Left Shift", &[]), ("RShift", 0xA1, "Right Shift", &[]),
    ("LCtrl", 0xA2, "Left Ctrl", &["LControl"]), ("RCtrl", 0xA3, "Right Ctrl", &["RControl"]),
    ("LAlt", 0xA4, "Left Alt", &[]), ("RAlt", 0xA5, "Right Alt", &[]),
    ("Browser_Back", 0xA6, "Browser back", &[]), ("Browser_Forward", 0xA7, "Browser forward", &[]),
    ("Browser_Refresh", 0xA8, "Browser refresh", &[]), ("Browser_Stop", 0xA9, "Browser stop", &[]),
    ("Browser_Search", 0xAA, "Browser search", &[]), ("Browser_Favorites", 0xAB, "Favourites", &[]),
    ("Browser_Home", 0xAC, "Browser home", &[]),
    ("Volume_Mute", 0xAD, "Mute", &[]), ("Volume_Down", 0xAE, "Volume down", &[]), ("Volume_Up", 0xAF, "Volume up", &[]),
    ("Media_Next", 0xB0, "Next track", &[]), ("Media_Prev", 0xB1, "Previous track", &[]),
    ("Media_Stop", 0xB2, "Stop", &[]), ("Media_Play_Pause", 0xB3, "Play / pause", &[]),
    ("Launch_Mail", 0xB4, "Mail", &[]), ("Launch_Media", 0xB5, "Media player", &[]),
    ("Launch_App1", 0xB6, "My computer", &[]), ("Launch_App2", 0xB7, "Calculator", &[]),
];

/// These characters mean something in a profile file, so they get names there.
const PUNCTUATION: &[(char, &str)] =
    &[(';', "Semicolon"), ('=', "Equals"), (',', "Comma"), ('[', "LeftBracket"), ('+', "Plus")];

impl Key {
    /// `extended` is the flag Windows sends along with a key press.
    pub fn from_event(vk: u16, extended: bool) -> Key {
        let numpad = match vk {
            0x0D => extended,
            0x21..=0x28 | 0x2D | 0x2E => !extended,
            _ => false,
        };
        Key(if numpad { vk | PAD } else { vk })
    }

    /// The virtual key code and extended flag, for sending it.
    pub fn to_event(self) -> (u16, bool) {
        if self == WIN {
            return (0x5B, true);
        }
        let (vk, pad) = (self.0 & 0xFF, self.0 & PAD != 0);
        let extended = match vk {
            0x0D => pad,
            0x21..=0x28 | 0x2D | 0x2E => !pad,
            0x2C | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5..=0xB7 => true,
            _ => false,
        };
        // "Ctrl" on its own means either one, so send the left one.
        let vk = match vk {
            0x10 => 0xA0,
            0x11 => 0xA2,
            0x12 => 0xA4,
            vk => vk,
        };
        (vk, extended)
    }

    pub fn is_mouse(self) -> bool {
        self.0 & MOUSE != 0
    }

    pub fn is_wheel(self) -> bool {
        (WHEEL_UP.0..=WHEEL_RIGHT.0).contains(&self.0)
    }

    pub fn is_modifier(self) -> bool {
        matches!(self.0, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) || self == WIN
    }

    /// Left Ctrl is also "Ctrl".
    pub fn either_side(self) -> Key {
        match self.0 {
            0xA0 | 0xA1 => Key(0x10),
            0xA2 | 0xA3 => Key(0x11),
            0xA4 | 0xA5 => Key(0x12),
            0x5B | 0x5C => WIN,
            _ => self,
        }
    }

    /// Understands every name in the table, single characters, F1 to F24 and vkNN.
    pub fn parse(text: &str) -> Option<Key> {
        let text = text.trim();
        let mut chars = text.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return char_to_key(c);
        }
        if let Some((c, _)) = PUNCTUATION.iter().find(|(_, n)| n.eq_ignore_ascii_case(text)) {
            return char_to_key(*c);
        }
        let same = |n: &str| n.eq_ignore_ascii_case(text);
        if let Some(row) = TABLE.iter().find(|r| same(r.0) || r.3.iter().any(|a| same(a))) {
            return Some(Key(row.1));
        }
        let lower = text.to_ascii_lowercase();
        if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
            return (1..=24).contains(&n).then_some(Key(0x6F + n));
        }
        let hex = lower.strip_prefix("vk")?;
        let vk = u16::from_str_radix(hex, 16).ok()?;
        // Codes 1 to 7 are mouse buttons and reserved.
        (8..0xFF).contains(&vk).then_some(Key(vk))
    }

    /// The name used in profile files.
    pub fn name(self) -> String {
        if let Some(row) = TABLE.iter().find(|r| r.1 == self.0) {
            return row.0.into();
        }
        if let 0x70..=0x87 = self.0 {
            return format!("F{}", self.0 - 0x6F);
        }
        if let Some(c) = key_to_char(self) {
            return match PUNCTUATION.iter().find(|p| p.0 == c) {
                Some((_, name)) => (*name).into(),
                None => c.into(),
            };
        }
        format!("vk{:02X}", self.0)
    }

    /// What it says on the keycap.
    pub fn label(self) -> String {
        if let Some(row) = TABLE.iter().find(|r| r.1 == self.0) {
            return row.2.into();
        }
        match key_to_char(self) {
            Some(c) => c.to_uppercase().collect(),
            None => self.name(),
        }
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

/// "Ctrl+c" as keys. `None` when a part is not a key. A lone "+" is the plus key.
pub fn parse_combo(text: &str) -> Option<Vec<Key>> {
    let text = text.trim();
    if text.chars().count() <= 1 {
        return Some(vec![Key::parse(text)?]);
    }
    if let Some(rest) = text.strip_suffix("++") {
        let mut keys = parse_combo(rest)?;
        keys.push(Key::parse("+")?);
        return Some(keys);
    }
    text.split('+').map(Key::parse).collect()
}

pub fn combo_name(keys: &[Key]) -> String {
    keys.iter().map(|k| k.name()).collect::<Vec<_>>().join("+")
}

fn char_to_key(c: char) -> Option<Key> {
    let c = c.to_lowercase().next()?;
    if c.is_ascii_digit() || c.is_ascii_lowercase() {
        return Some(Key(c.to_ascii_uppercase() as u16));
    }
    crate::platform::char_to_vk(c).map(Key)
}

fn key_to_char(key: Key) -> Option<char> {
    match key.0 {
        0x30..=0x39 | 0x41..=0x5A => Some((key.0 as u8 as char).to_ascii_lowercase()),
        0xBA..=0xE2 => crate::platform::vk_to_char(key.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_round_trips() {
        for (name, code, _, aliases) in TABLE {
            assert_eq!(Key::parse(name), Some(Key(*code)));
            assert_eq!(Key(*code).name(), *name);
            for alias in *aliases {
                assert_eq!(Key::parse(alias), Some(Key(*code)), "{alias}");
            }
        }
        for name in ["a", "7", "F1", "F24", "Semicolon", "Equals", "Comma", "LeftBracket", "]", "vkE8"] {
            assert_eq!(Key::parse(name).expect(name).name(), name);
        }
    }

    #[test]
    fn events_round_trip() {
        for (name, code, ..) in TABLE {
            let key = Key(*code);
            if key.is_mouse() || key == key.either_side() && key.is_modifier() {
                continue;
            }
            let (vk, ext) = key.to_event();
            assert_eq!(Key::from_event(vk, ext), key, "{name}");
        }
    }

    #[test]
    fn typos_are_not_keys() {
        for bad in ["", "RButon", "nope", "F25", "F0", "vk01", "vkZZ", "Joy1"] {
            assert_eq!(Key::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn combinations() {
        for text in ["Ctrl+c", "Ctrl+Shift+Escape", "Semicolon"] {
            assert_eq!(combo_name(&parse_combo(text).expect(text)), text);
        }
        assert_eq!(parse_combo("Ctrl++"), parse_combo("Ctrl+Plus"));
        assert_eq!(parse_combo("+"), parse_combo("Plus"));
        assert!(parse_combo("Plus").is_some());
        assert_eq!(parse_combo("Ctrl+nope"), None);
        assert_eq!(parse_combo("Ctrl+"), None);
    }
}
