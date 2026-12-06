//! Once per frame: reads what the game did and tells the mixer.

use game_core::Game;

use super::{Command, Listener, SoundFrame};
use game_core::{Ambience, GameState};

/// What the program, rather than the game, knows about the sound.
#[derive(Clone, Copy, Debug)]
pub struct SoundBridge {
    run: u32,
    /// Never saved: every start of the program has the music on.
    pub music_on: bool,
}

impl Default for SoundBridge {
    fn default() -> Self {
        Self {
            run: 0,
            music_on: true,
        }
    }
}

impl SoundBridge {
    pub fn new_run(&mut self) {
        self.run += 1;
    }

    pub fn toggle_music(&mut self) {
        self.music_on = !self.music_on;
    }

    // snippet: sound-bridge
    /// Sends the state of this frame first, so that the new sounds are placed
    /// around where the head is now, and then one message for each of them.
    pub fn send(&self, game: &mut Game, alpha: f32, paused: bool, mut out: impl FnMut(Command)) {
        let listener = Listener {
            position: game.interpolated_position(alpha),
            heading: game.player.heading(),
        };
        out(Command::Frame(SoundFrame {
            run: self.run,
            listener,
            ambience: game.ambience(listener.position),
            state: game.state(),
            music_on: self.music_on,
            paused,
            cutscene: false,
        }));
        for event in game.drain_sounds() {
            out(Command::Play(event));
        }
    }
    // end snippet: sound-bridge

    // snippet: sound-idle
    /// The frame of a menu with no run behind it: only the music plays.
    pub fn send_idle(&self, mut out: impl FnMut(Command)) {
        out(Command::Frame(SoundFrame {
            run: self.run,
            listener: Listener::default(),
            ambience: Ambience::default(),
            state: GameState::GaveUp,
            music_on: self.music_on,
            paused: true,
            cutscene: false,
        }));
    }
    // end snippet: sound-idle

    // snippet: sound-cutscene
    /// The frame sent while the film is on: nothing but the film's own sound.
    pub fn send_cutscene(&self, mut out: impl FnMut(Command)) {
        self.send_idle(|command| match command {
            Command::Frame(frame) => out(Command::Frame(SoundFrame {
                cutscene: true,
                ..frame
            })),
            other => out(other),
        });
    }
    // end snippet: sound-cutscene
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{Input, MazeSize};

    #[test]
    fn the_music_starts_on_and_the_state_goes_before_the_events() {
        let mut bridge = SoundBridge::default();
        assert!(bridge.music_on);
        let mut game = Game::without_biobots(42, MazeSize::default());
        for _ in 0..60 {
            game.tick(Input {
                forward: 1.0,
                ..Input::default()
            });
        }
        let mut sent = Vec::new();
        bridge.send(&mut game, 1.0, false, |c| sent.push(c));
        assert!(matches!(sent[0], Command::Frame(f) if f.run == 0 && f.music_on));
        assert!(sent.len() > 1);
        assert!(sent[1..].iter().all(|c| matches!(c, Command::Play(_))));

        bridge.new_run();
        bridge.toggle_music();
        sent.clear();
        bridge.send(&mut game, 1.0, true, |c| sent.push(c));
        assert!(matches!(sent[..], [Command::Frame(f)] if f.run == 1 && !f.music_on && f.paused));

        sent.clear();
        bridge.send_idle(|c| sent.push(c));
        assert!(matches!(sent[..], [Command::Frame(f)] if f.paused && !f.cutscene && f.run == 1));

        sent.clear();
        bridge.send_cutscene(|c| sent.push(c));
        assert!(matches!(sent[..], [Command::Frame(f)] if f.paused && f.cutscene));
    }
}
