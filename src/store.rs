//! Where profiles and settings live on disk.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::profile::Profile;

macro_rules! starters {
    ($($name:literal),*) => { &[$(($name, include_str!(concat!("../profiles/", $name)))),*] };
}

pub const STARTERS: &[(&str, &str)] = starters!(
    "arrow-keys-as-wasd.ini",
    "block-windows-key.ini",
    "caps-lock-to-ctrl.ini",
    "clicks-on-the-keyboard.ini",
    "mouse-copy-paste.ini",
    "trackpad-gaming.ini"
);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub toggle_shortcut: String,
    pub open_shortcut: String,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: true, toggle_shortcut: "F8".into(), open_shortcut: "F9".into(), theme: Theme::System }
    }
}

/// A profile and the file it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub profile: Profile,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// Creates the folder with the included profiles if it is not there yet.
    pub fn open(dir: PathBuf) -> io::Result<Store> {
        let store = Store { dir };
        if !store.profiles_dir().is_dir() {
            fs::create_dir_all(store.profiles_dir())?;
            for (name, text) in STARTERS {
                let text = text.replace('\r', "").replace('\n', "\r\n");
                write(&store.profiles_dir().join(name), &text)?;
            }
        }
        Ok(store)
    }

    pub fn profiles_dir(&self) -> PathBuf {
        self.dir.join("profiles")
    }

    fn settings_file(&self) -> PathBuf {
        self.dir.join("settings.ini")
    }

    pub fn is_first_run(&self) -> bool {
        !self.settings_file().exists()
    }

    pub fn load_settings(&self) -> Settings {
        let mut s = Settings::default();
        for line in fs::read_to_string(self.settings_file()).unwrap_or_default().lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "enabled" => s.enabled = value != "no",
                "toggle_shortcut" => s.toggle_shortcut = value.into(),
                "open_shortcut" => s.open_shortcut = value.into(),
                "theme" => {
                    s.theme = match value {
                        "light" => Theme::Light,
                        "dark" => Theme::Dark,
                        _ => Theme::System,
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        let theme = match s.theme {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        };
        let text = format!(
            "[settings]\r\nenabled         = {}\r\ntoggle_shortcut = {}\r\nopen_shortcut   = {}\r\ntheme           = {theme}\r\n",
            if s.enabled { "yes" } else { "no" },
            s.toggle_shortcut,
            s.open_shortcut
        );
        write(&self.settings_file(), &text)
    }

    fn files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = fs::read_dir(self.profiles_dir())
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.retain(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")));
        files.sort();
        files
    }

    pub fn load(&self) -> Vec<Entry> {
        let read = |path: PathBuf| {
            let bytes = fs::read(&path).ok()?;
            let name = path.file_stem()?.to_string_lossy().into_owned();
            Some(Entry { profile: Profile::parse(&String::from_utf8_lossy(&bytes), &name), path })
        };
        self.files().into_iter().filter_map(read).collect()
    }

    /// Changes whenever a profile file does.
    pub fn signature(&self) -> Vec<(PathBuf, u64, Option<SystemTime>)> {
        let stat = |p: PathBuf| {
            let meta = fs::metadata(&p).ok()?;
            Some((p, meta.len(), meta.modified().ok()))
        };
        self.files().into_iter().filter_map(stat).collect()
    }

    pub fn save(&self, entry: &Entry) -> io::Result<()> {
        write(&entry.path, &entry.profile.format())
    }

    /// Never an existing file, because two profiles may share a name.
    pub fn new_path(&self, name: &str) -> PathBuf {
        let mut base = String::new();
        for c in name.trim().to_lowercase().chars() {
            let bad = c.is_whitespace() || c.is_control() || r#"\/:*?"<>|.-"#.contains(c);
            if !bad {
                base.push(c);
            } else if !base.is_empty() && !base.ends_with('-') {
                base.push('-');
            }
        }
        let base = match base.trim_end_matches('-') {
            "" => "profile",
            // Windows keeps these names for devices.
            b if matches!(b, "con" | "prn" | "aux" | "nul") || b.len() == 4 && (b.starts_with("com") || b.starts_with("lpt")) => {
                "profile"
            }
            b => b,
        };
        let file = |n: usize| match n {
            1 => self.profiles_dir().join(format!("{base}.ini")),
            n => self.profiles_dir().join(format!("{base}-{n}.ini")),
        };
        (1..).map(file).find(|p| !p.exists()).unwrap()
    }
}

/// Written next to the real file and swapped in, so a crash cannot eat it.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_life() {
        let dir = std::env::temp_dir().join(format!("capswap-test-{}", std::process::id()));
        let store = Store::open(dir.clone()).unwrap();
        assert!(store.is_first_run());
        let mut all = store.load();
        assert_eq!(all.len(), STARTERS.len());

        let gaming = all.iter_mut().find(|e| e.profile.name == "Trackpad gaming").unwrap();
        assert!(!gaming.profile.enabled);
        let before = store.signature();
        gaming.profile.description = "changed, and longer".into();
        store.save(gaming).unwrap();
        assert_ne!(store.signature(), before);
        assert!(store.load().contains(gaming));

        let name = |n| store.new_path(n).file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(name("Trackpad gaming"), "trackpad-gaming-2.ini");
        assert_eq!(name("a/b: c?"), "a-b-c.ini");
        assert_eq!((name(" .. "), name("CON")), ("profile.ini".into(), "profile.ini".into()));

        let s = Settings { enabled: false, open_shortcut: String::new(), theme: Theme::Dark, ..Settings::default() };
        store.save_settings(&s).unwrap();
        assert_eq!(store.load_settings(), s);
        assert!(!store.is_first_run());
        fs::remove_dir_all(dir).unwrap();
    }
}
