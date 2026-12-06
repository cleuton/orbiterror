//! The files the game reads and writes: the title picture, the best times and
//! the settings.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use super::desktop::read_asset;

/// Where the title picture is, from the folder that holds `assets`.
const SPLASH: &str = "assets/images/splash.jpg";

pub fn read_splash() -> Result<Vec<u8>, String> {
    read_asset(SPLASH)
}

/// The kinds of system that keep user data in different places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    /// Linux and the other Unix systems.
    Unix,
    Windows,
    MacOs,
}

// snippet: data-folder
/// Where the best times live, worked out from environment variables alone.
/// `var` looks one up. `None` if none of the useful ones is set.
pub fn best_times_path(system: System, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    // An empty variable is as good as an unset one.
    let folder = |name: &str| var(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let data = match system {
        System::Unix => folder("XDG_DATA_HOME")
            .or_else(|| folder("HOME").map(|home| home.join(".local").join("share"))),
        System::Windows => folder("APPDATA"),
        System::MacOs => {
            folder("HOME").map(|home| home.join("Library").join("Application Support"))
        }
    };
    data.map(|data| data.join("orbiterror").join("best-times.txt"))
}

pub fn default_best_times_path() -> Option<PathBuf> {
    let system = if cfg!(target_os = "windows") {
        System::Windows
    } else if cfg!(target_os = "macos") {
        System::MacOs
    } else {
        System::Unix
    };
    best_times_path(system, |name| std::env::var_os(name))
}
// end snippet: data-folder

/// The settings live next to the best times, whichever folder that is.
pub fn settings_path(best_times: &Path) -> PathBuf {
    best_times.with_file_name("settings.txt")
}

// snippet: text-files
/// The whole file as text. Bytes that are not text turn into odd characters,
/// which spoils their own line and no other.
pub fn read_text(path: &Path) -> io::Result<String> {
    std::fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Writes the whole file, making its folder first if need be.
pub fn write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, text)
}
// end snippet: text-files
