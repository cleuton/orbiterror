//! Window, input and main loop for orbiterror.com.

pub mod app;
pub mod args;
pub mod audio;
pub mod input;
pub mod platform;
pub mod records;
pub mod settings;
pub mod splash;
pub mod video;

/// The version shared by every part of the game.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
