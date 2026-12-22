//! What the app needs from the operating system.

use crate::keys::Key;
use crate::profile::Profile;

#[cfg(windows)]
#[path = "win/mod.rs"]
mod imp;
#[cfg(not(windows))]
#[path = "stub.rs"]
mod imp;

pub use imp::*;

/// From the window to the keyboard thread.
pub enum Command {
    Profiles(Vec<Profile>),
    Enabled(bool),
    Shortcuts { toggle: Vec<Key>, open: Vec<Key> },
    /// Catch the next key. With `combo`, together with modifiers.
    Record { combo: bool },
    StopRecording,
    /// Catch the next click and report which app it was on.
    PickApp,
    /// Report every key press, to show them on screen.
    Watch(bool),
}

/// From the keyboard thread to the window.
#[derive(Debug, PartialEq)]
pub enum Event {
    TogglePressed,
    OpenPressed,
    /// Names of the profiles in use right now.
    Active(Vec<String>),
    /// `None` when it was cancelled.
    Recorded(Option<Vec<Key>>),
    PickedApp(Option<String>),
    Key(Key, bool),
}

/// An app with a window open.
#[derive(Clone, Debug, PartialEq)]
pub struct RunningApp {
    pub exe: String,
    pub title: String,
}

/// The US layout, for when Windows is not there to ask.
#[cfg_attr(windows, allow(dead_code))]
const US: &[(char, u16)] = &[
    (';', 0xBA), ('=', 0xBB), (',', 0xBC), ('-', 0xBD), ('.', 0xBE), ('/', 0xBF), ('`', 0xC0),
    ('[', 0xDB), ('\\', 0xDC), (']', 0xDD), ('\'', 0xDE),
];

/// TEMPORARY
pub fn trace(text: String) {
    use std::io::Write;
    if let Some(path) = std::env::var_os("CAPSWAP_TRACE")
        && let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(path)
    {
        let _ = writeln!(f, "{text}");
    }
}
