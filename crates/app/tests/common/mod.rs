//! Rendering into a buffer and measuring what comes out: how the sound is
//! checked on a machine that has no loudspeaker.

#![allow(dead_code)]

use app::audio::mixer::{Mixer, MusicSlot};
use app::audio::{Command, Listener, SoundFrame};
use game_core::{Ambience, GameState, SoundEvent, SoundKind, Vec2};

pub const RATE: u32 = 48_000;

pub fn mixer() -> Mixer {
    Mixer::new(RATE, MusicSlot::default())
}

/// A frame of a running game with nothing lasting going on.
pub fn quiet() -> SoundFrame {
    SoundFrame {
        run: 0,
        listener: Listener::default(),
        ambience: Ambience::default(),
        state: GameState::Playing,
        music_on: true,
        paused: false,
        cutscene: false,
    }
}

pub fn send(mixer: &mut Mixer, frame: SoundFrame) {
    mixer.command(Command::Frame(frame));
}

pub fn play(mixer: &mut Mixer, kind: SoundKind, position: Option<Vec2>, walls: u32) {
    mixer.command(Command::Play(SoundEvent {
        kind,
        position,
        walls,
        variation: 12_345,
    }));
}

pub fn render(mixer: &mut Mixer, seconds: f32) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; (seconds * RATE as f32) as usize];
    for block in out.chunks_mut(512) {
        mixer.render(block);
    }
    out
}

pub fn ear(sound: &[[f32; 2]], side: usize) -> Vec<f32> {
    sound.iter().map(|f| f[side]).collect()
}

/// Both ears one after the other, for measures that do not care which.
pub fn both(sound: &[[f32; 2]]) -> Vec<f32> {
    sound.iter().flatten().copied().collect()
}

pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

pub fn db(level: f32) -> f32 {
    20.0 * level.max(1e-12).log10()
}

/// Level while something is heard: from the first to the last sample above
/// -50 dB.
pub fn active_db(x: &[f32]) -> f32 {
    let heard = |v: &f32| v.abs() > 0.003_16;
    match (x.iter().position(heard), x.iter().rposition(heard)) {
        (Some(a), Some(b)) => db(rms(&x[a..=b])),
        _ => -240.0,
    }
}

pub fn peak(sound: &[[f32; 2]]) -> f32 {
    sound.iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
}

/// The largest jump from one sample to the next, which is what a click is.
pub fn largest_step(sound: &[[f32; 2]]) -> f32 {
    sound
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs().max((w[1][1] - w[0][1]).abs()))
        .fold(0.0, f32::max)
}

/// How much of the signal is quick wiggle: the level of the difference
/// between neighbours, over the level of the signal.
pub fn brightness(x: &[f32]) -> f32 {
    let steps: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&steps) / rms(x).max(1e-12)
}
