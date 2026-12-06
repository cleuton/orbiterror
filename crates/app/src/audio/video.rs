//! The sound of the opening film: one channel of the mixer that plays a
//! decoded track once and counts how far it has got. The picture takes its
//! time from that count, so it never runs away from the sound.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use super::dsp::Fade;
use super::levels::VIDEO_FADE;
use super::music::MusicTrack;

// snippet: video-sound
/// Shared by the program, which watches it, and the mixer, which plays it.
#[derive(Debug)]
pub struct VideoSound {
    track: MusicTrack,
    /// Frames of the track that have been played.
    played: AtomicU64,
}

impl VideoSound {
    pub fn new(track: MusicTrack) -> Arc<Self> {
        Arc::new(Self {
            track,
            played: AtomicU64::new(0),
        })
    }

    pub fn seconds_played(&self) -> f64 {
        self.played.load(Ordering::Relaxed) as f64 / f64::from(self.track.rate)
    }

    pub fn duration(&self) -> f64 {
        self.track.frames() as f64 / f64::from(self.track.rate)
    }

    pub fn track(&self) -> &MusicTrack {
        &self.track
    }
}
// end snippet: video-sound

/// The mixer's side. It holds a share of the sound only while it plays it. The
/// program keeps its own share until it sees that this one is gone, so the
/// memory is never given back on the audio thread.
#[derive(Debug, Default)]
pub struct VideoVoice {
    sound: Option<Arc<VideoSound>>,
    /// In frames of the track, with a fraction when the rates differ.
    position: f64,
    fade: Fade,
}

impl VideoVoice {
    pub fn start(&mut self, sound: Arc<VideoSound>) {
        self.sound = Some(sound);
        self.position = 0.0;
        self.fade = Fade::at(1.0);
    }

    /// The film is over or was skipped: a very short fade, so nothing clicks.
    pub fn stop(&mut self, rate: f32) {
        if self.sound.is_some() && self.fade.target() != 0.0 {
            self.fade.to(0.0, VIDEO_FADE, rate);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.sound.is_some()
    }

    // snippet: video-voice
    /// The next sample for a device running at `rate`, on the straight line
    /// between two samples of the track, like the music.
    pub fn next(&mut self, rate: f32) -> [f32; 2] {
        let Some(sound) = &self.sound else {
            return [0.0; 2];
        };
        let track = &sound.track;
        let frames = track.frames();
        let level = self.fade.tick();
        let i = self.position as usize;
        let silenced = level == 0.0 && self.fade.target() == 0.0;
        if i >= frames || silenced {
            self.publish();
            self.sound = None;
            return [0.0; 2];
        }
        let between = self.position.fract() as f32;
        let a = track.frame(i);
        let b = track.frame((i + 1).min(frames - 1));
        self.position += f64::from(track.rate) / f64::from(rate);
        [0, 1].map(|ear| (a[ear] + (b[ear] - a[ear]) * between) * level)
    }

    /// Tells the program how far the sound has got. Once a block is enough.
    pub fn publish(&self) {
        if let Some(sound) = &self.sound {
            let frames = sound.track.frames() as u64;
            sound
                .played
                .store((self.position as u64).min(frames), Ordering::Relaxed);
        }
    }
    // end snippet: video-voice
}
