//! The Windows side: watching the keyboard and mouse, sending keys, and
//! finding out which app is in front.

mod hook;
mod system;

pub use hook::Hook;
pub use system::*;

/// Text the way Windows wants it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn from_wide(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}
