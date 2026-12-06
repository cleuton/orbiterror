//! Keeping the best times from one start of the game to the next. Nothing here
//! can stop the game: if the file fails, the times last until the game closes.

use std::io::ErrorKind;
use std::path::PathBuf;

use game_core::BestTimes;

use crate::platform::{read_text, write_text};

#[derive(Clone, Debug)]
pub struct BestFile {
    /// `None`: there is nowhere to keep them.
    path: Option<PathBuf>,
}

impl BestFile {
    pub fn new(path: Option<PathBuf>) -> Self {
        if path.is_none() {
            log::warn!("no folder for best times: they are kept only until the game closes");
        }
        Self { path }
    }

    // snippet: best-load
    /// The stored times, or an empty table. At most one line is logged.
    pub fn load(&self) -> BestTimes {
        let Some(path) = &self.path else {
            return BestTimes::default();
        };
        match read_text(path) {
            Ok(text) => {
                let (times, skipped) = BestTimes::parse(&text);
                if skipped > 0 {
                    log::warn!("{}: {skipped} bad lines ignored", path.display());
                } else if text.trim().is_empty() {
                    log::info!("{}: no best times yet", path.display());
                }
                times
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                log::info!("{}: no best times yet", path.display());
                BestTimes::default()
            }
            Err(error) => {
                log::warn!("cannot read {}: {error}", path.display());
                BestTimes::default()
            }
        }
    }
    // end snippet: best-load

    // snippet: best-save
    /// Rewrites the file. It is only called after a new best.
    pub fn save(&self, times: &BestTimes) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        match write_text(path, &times.to_text()) {
            Ok(()) => true,
            Err(error) => {
                log::warn!("cannot save {}: {error}", path.display());
                false
            }
        }
    }
    // end snippet: best-save
}
