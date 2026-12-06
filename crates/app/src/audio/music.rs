//! The background music: one decoded track, played round and round.

use super::dsp::Fade;
use super::levels::{MUSIC_FADE, MUSIC_FIRST_FADE};

/// A decoded track: left and right in turn, 16 bits each.
#[derive(Clone, Debug, PartialEq)]
pub struct MusicTrack {
    pub samples: Vec<i16>,
    pub rate: u32,
}

impl MusicTrack {
    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn frame(&self, i: usize) -> [f32; 2] {
        let scale = 1.0 / 32_768.0;
        [
            f32::from(self.samples[2 * i]) * scale,
            f32::from(self.samples[2 * i + 1]) * scale,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicStatus {
    On,
    Off,
    /// The file is not there or cannot be decoded.
    Missing,
}

/// Where in the track we are, and how loud.
#[derive(Clone, Copy, Debug, Default)]
pub struct MusicPlayer {
    /// In frames of the track, with a fraction when the rates differ.
    position: f64,
    fade: Fade,
    /// True once the long first fade-in is over.
    started: bool,
}

impl MusicPlayer {
    /// Already playing at full level from `position`: for measurements.
    pub fn at(position: f64) -> Self {
        Self {
            position,
            fade: Fade::at(1.0),
            started: true,
        }
    }

    pub fn position(&self) -> f64 {
        self.position
    }

    // snippet: music-player
    /// The next sample for a device running at `rate`. When the rates differ,
    /// the value lies on the straight line between two samples of the track.
    /// The last sample is followed by the first, with nothing in between.
    pub fn next(&mut self, track: &MusicTrack, rate: f32, on: bool) -> [f32; 2] {
        let frames = track.frames();
        let target = if on { 1.0 } else { 0.0 };
        if self.fade.target() != target {
            let first = on && !self.started;
            let seconds = if first { MUSIC_FIRST_FADE } else { MUSIC_FADE };
            self.fade.to(target, seconds, rate);
        }
        let level = self.fade.tick();
        if level == 1.0 || (!on && level == 0.0) {
            self.started = true;
        }
        // Switched off, the music waits where it is.
        if frames == 0 || (level == 0.0 && !on) {
            return [0.0; 2];
        }

        let i = self.position as usize % frames;
        let between = self.position.fract() as f32;
        let (a, b) = (track.frame(i), track.frame((i + 1) % frames));
        self.position += f64::from(track.rate) / f64::from(rate);
        if self.position >= frames as f64 {
            self.position -= frames as f64;
        }
        [
            (a[0] + (b[0] - a[0]) * between) * level,
            (a[1] + (b[1] - a[1]) * between) * level,
        ]
    }
    // end snippet: music-player
}
