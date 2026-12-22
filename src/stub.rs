//! Stands in for Windows, so the window can be worked on anywhere. Remaps nothing.

use super::{Command, Event, RunningApp, US};

pub struct Hook;

impl Hook {
    pub fn start(_on_event: impl Fn(Event) + Send + 'static) -> Hook {
        Hook
    }
    pub fn send(&self, _command: Command) {}
}

pub fn char_to_vk(c: char) -> Option<u16> {
    let c = if c == '+' { '=' } else { c };
    US.iter().find(|p| p.0 == c).map(|p| p.1)
}

pub fn vk_to_char(vk: u16) -> Option<char> {
    US.iter().find(|p| p.1 == vk).map(|p| p.0)
}

pub fn running_apps() -> Vec<RunningApp> {
    let app = |exe: &str, title: &str| RunningApp { exe: exe.into(), title: title.into() };
    vec![app("firefox.exe", "Mozilla Firefox"), app("game.exe", "Space Puzzle"), app("Spotify.exe", "Spotify")]
}

pub fn starts_with_windows() -> bool {
    false
}
pub fn set_starts_with_windows(_on: bool) -> std::io::Result<()> {
    Ok(())
}
pub fn open_folder(_path: &std::path::Path) {}
pub fn is_admin() -> bool {
    false
}
pub fn restart_as_admin() -> bool {
    false
}
pub fn already_running() -> bool {
    false
}
pub fn data_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("capswap-dev")
}
pub fn recycle(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::remove_file(path)
}
pub fn style_title_bar(_window: isize, _dark: bool, _colour: [u8; 3]) {}
pub fn bring_to_front(_window: isize) {}
