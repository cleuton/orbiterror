//! Desktop versions of the platform services.

use std::path::{Path, PathBuf};

use winit::dpi::PhysicalSize;
use winit::window::{CursorGrabMode, Window, WindowAttributes};

use crate::video::mp4::{Mp4Error, MAX_FILE};

// snippet: random-seed
/// A different maze for every run.
pub fn random_seed() -> u64 {
    rand::random()
}
// end snippet: random-seed

/// Microseconds since the first call, for the debug panel.
pub fn micros() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_micros() as u64
}

pub fn window_attributes() -> WindowAttributes {
    Window::default_attributes()
        .with_title("orbiterror.com")
        .with_inner_size(PhysicalSize::new(1280, 720))
}

/// Hides the pointer and keeps it in the window. Returns false if the system
/// refused, which can happen before the window has focus.
pub fn grab_mouse(window: &Window) -> bool {
    // Some systems cannot lock the pointer in place (X11 is one), but can
    // confine it to the window.
    let grabbed = window
        .set_cursor_grab(CursorGrabMode::Locked)
        .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
    match grabbed {
        Ok(()) => window.set_cursor_visible(false),
        Err(ref error) => log::warn!("cannot grab the mouse: {error}"),
    }
    grabbed.is_ok()
}

pub fn release_mouse(window: &Window) {
    if let Err(error) = window.set_cursor_grab(CursorGrabMode::None) {
        log::warn!("cannot release the mouse: {error}");
    }
    window.set_cursor_visible(true);
}

/// Where the background music is, from the folder that holds `assets`.
const MUSIC: &str = "assets/music/station-x.mp3";

// snippet: read-music
/// The bytes of the music file.
pub fn read_music() -> Result<Vec<u8>, String> {
    read_asset(MUSIC)
}

/// The bytes of a file in `assets`. It is looked for from the folder the game
/// was started in, and then from the folders above the program, which finds it
/// when the program sits in `target` inside the project.
pub(super) fn read_asset(name: &str) -> Result<Vec<u8>, String> {
    let found = find_asset(name).ok_or_else(|| format!("{name} was not found"))?;
    std::fs::read(&found).map_err(|e| format!("{}: {e}", found.display()))
}

/// Where a file of `assets` is, if it is anywhere.
fn find_asset(name: &str) -> Option<PathBuf> {
    let program = std::env::current_exe().ok();
    let above = program.iter().flat_map(|p| p.ancestors().skip(1));
    std::iter::once(Path::new("."))
        .chain(above)
        .map(|folder| folder.join(name))
        .find(|path: &PathBuf| path.is_file())
}
// end snippet: read-music

/// Where the opening film is, from the folder that holds `assets`.
pub const VIDEO: &str = "assets/video/intro.mp4";

// snippet: read-video
/// The film, if the file is there.
pub fn find_video() -> Option<PathBuf> {
    find_asset(VIDEO)
}

/// The bytes of the film. A file too large is refused before it is read.
pub fn read_video(path: &Path) -> Result<Vec<u8>, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if std::fs::metadata(path).map_err(fail)?.len() > MAX_FILE {
        return Err(Mp4Error::TooBig.to_string());
    }
    std::fs::read(path).map_err(fail)
}
// end snippet: read-video
