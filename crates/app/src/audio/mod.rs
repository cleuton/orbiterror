//! Sound, from the facts that `game-core` gives to the samples for the
//! loudspeaker. Nothing here talks to a device or reads a file, so all of it
//! can be tested by rendering into a buffer.

pub mod bridge;
pub mod decode;
pub mod dsp;
pub mod levels;
pub mod mixer;
pub mod music;
pub mod spatial;
pub mod synth;
pub mod video;

use std::sync::Arc;

use game_core::{Ambience, GameState, SoundEvent, Vec2};

use video::VideoSound;

/// The player's head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub position: Vec2,
    /// Unit vector the player is facing, on the floor plan.
    pub heading: Vec2,
}

impl Default for Listener {
    fn default() -> Self {
        Self {
            position: Vec2::ZERO,
            heading: Vec2::X,
        }
    }
}

// snippet: command
/// How things stand after a frame. It is sent whole every time, so a lost
/// message is repaired by the next one.
#[derive(Clone, Copy, Debug)]
pub struct SoundFrame {
    /// Goes up by one for every new run.
    pub run: u32,
    pub listener: Listener,
    pub ambience: Ambience,
    pub state: GameState,
    pub music_on: bool,
    /// True while the menu is open: effects and ambience fade out and wait
    /// where they are. The music is not touched.
    pub paused: bool,
    /// True while the opening film is on: no music, only the film's sound.
    pub cutscene: bool,
}

/// A message from the game to the mixer. Receiving one never has to free
/// anything: the film's sound is only a share of what the program still holds.
#[derive(Clone, Debug)]
pub enum Command {
    Play(SoundEvent),
    Frame(SoundFrame),
    Video(Arc<VideoSound>),
}
// end snippet: command
