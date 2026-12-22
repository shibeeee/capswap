//! Capswap: turn one key into another, only in the apps you choose.

pub mod engine;
pub mod keys;
pub mod platform;
pub mod profile;
pub mod store;

pub const APP_NAME: &str = "Capswap";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
