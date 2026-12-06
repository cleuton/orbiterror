//! Keeping the chosen language from one start of the game to the next. Like the
//! best times, nothing here can stop the game.

use std::io::ErrorKind;
use std::path::PathBuf;

use game_core::Settings;

use crate::platform::{read_text, write_text};

#[derive(Clone, Debug)]
pub struct SettingsFile {
    /// `None`: there is nowhere to keep them.
    path: Option<PathBuf>,
}

impl SettingsFile {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self { path }
    }

    // snippet: settings-file
    /// What was saved, or the defaults. At most one line is logged.
    pub fn load(&self) -> Settings {
        let Some(path) = &self.path else {
            return Settings::default();
        };
        match read_text(path) {
            Ok(text) => {
                let (settings, bad) = Settings::parse(&text);
                if bad {
                    log::warn!("{}: unknown language, using Portuguese", path.display());
                }
                settings
            }
            // The first start: there is nothing to say about it.
            Err(error) if error.kind() == ErrorKind::NotFound => Settings::default(),
            Err(error) => {
                log::warn!("cannot read {}: {error}", path.display());
                Settings::default()
            }
        }
    }

    /// Called only when the player changes something.
    pub fn save(&self, settings: &Settings) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        match write_text(path, &settings.to_text()) {
            Ok(()) => true,
            Err(error) => {
                log::warn!("cannot save {}: {error}", path.display());
                false
            }
        }
    }
    // end snippet: settings-file
}
