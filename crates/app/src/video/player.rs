//! Plays the film. A thread of its own reads the file, decodes the sound and
//! then the pictures, a few ahead of time; the program asks once per frame what
//! to show.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::Instant;

use super::mp4::{parse, Movie, SoundTrack};
use super::schedule::{Clock, Schedule};
use crate::audio::decode::decode_packets;
use crate::audio::music::MusicTrack;
use crate::audio::video::VideoSound;
use crate::splash::{decode_splash, Picture};

/// Decoded pictures that may wait to be shown.
const AHEAD: usize = 3;

enum Message {
    Ready {
        sound: Option<Arc<VideoSound>>,
        /// Seconds until both the pictures and the sound are over.
        end: f64,
        frames: usize,
    },
    Frame {
        number: usize,
        time: f64,
        /// How long it took to decode, in seconds.
        decoding: f64,
        picture: Picture,
    },
    Failed(String),
}

/// What there is to do in this frame of the program.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Show this new picture, or keep what is on the screen.
    Playing(Option<Picture>),
    Finished,
}

pub struct Cutscene {
    messages: Receiver<Message>,
    /// The time of the film, in microseconds, for the thread to read.
    now: Arc<AtomicU64>,
    sound: Option<Arc<VideoSound>>,
    sound_sent: bool,
    /// `None` until the file has been read.
    film: Option<(f64, usize)>,
    clock: Clock,
    schedule: Schedule<Picture>,
    last: Option<Instant>,
    decoding: f64,
    decoded: usize,
}

// snippet: cutscene-thread
/// Everything slow happens here, so the window never waits for the film. The
/// channel holds only a few pictures: when it is full, the thread waits.
fn load(bytes: Result<Vec<u8>, String>, out: &SyncSender<Message>, now: &AtomicU64) {
    let opened = bytes.and_then(|bytes| {
        let movie = parse(&bytes).map_err(|e| e.to_string())?;
        Ok((bytes, movie))
    });
    let (bytes, movie) = match opened {
        Ok(opened) => opened,
        Err(reason) => {
            let _ = out.send(Message::Failed(reason));
            return;
        }
    };
    let sound = movie.sound.as_ref().and_then(|track| {
        decode_sound(&bytes, track)
            .map_err(|reason| log::warn!("the film plays without sound: {reason}"))
            .ok()
    });
    let ready = Message::Ready {
        end: end_of(&movie, sound.as_deref()),
        frames: movie.video.samples.len(),
        sound,
    };
    // A closed channel means the film was skipped: stop at once.
    if out.send(ready).is_err() {
        return;
    }

    let mut failed = false;
    for (number, sample) in movie.video.samples.iter().enumerate() {
        // A picture whose time has passed is not worth decoding.
        let time = now.load(Ordering::Relaxed) as f64 * 1e-6;
        if sample.time + sample.duration < time && number + 1 < movie.video.samples.len() {
            continue;
        }
        let started = Instant::now();
        match decode_splash(&bytes[sample.offset..sample.offset + sample.size]) {
            Ok(picture) => {
                let frame = Message::Frame {
                    number,
                    time: sample.time,
                    decoding: started.elapsed().as_secs_f64(),
                    picture,
                };
                if out.send(frame).is_err() {
                    return;
                }
            }
            // The last good picture stays on the screen.
            Err(reason) if !failed => {
                failed = true;
                log::warn!("frame {number} of the film cannot be shown: {reason}");
            }
            Err(_) => {}
        }
    }
}
// end snippet: cutscene-thread

/// The whole sound track, without the silence the encoder put in front.
fn decode_sound(bytes: &[u8], track: &SoundTrack) -> Result<Arc<VideoSound>, String> {
    let packets = track
        .samples
        .iter()
        .map(|s| &bytes[s.offset..s.offset + s.size]);
    let MusicTrack { mut samples, rate } = decode_packets(track.rate, packets)?;
    let skip = 2 * (track.start * f64::from(rate)).round() as usize;
    samples.drain(..skip.min(samples.len()));
    Ok(VideoSound::new(MusicTrack { samples, rate }))
}

/// The film is over when the pictures and the sound both are.
fn end_of(movie: &Movie, sound: Option<&VideoSound>) -> f64 {
    let pictures = movie
        .video
        .samples
        .last()
        .map_or(0.0, |s| s.time + s.duration);
    // The last MP3 frame runs a little past the film; the length the file
    // declares says where the sound should stop.
    let sound = sound.map_or(0.0, |s| s.duration().min(movie.duration));
    pictures.max(sound)
}

impl Cutscene {
    /// `read` fetches the bytes of the file, on the new thread.
    pub fn start(read: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static) -> Self {
        let (sender, messages) = sync_channel(AHEAD);
        let now = Arc::new(AtomicU64::new(0));
        let shared = Arc::clone(&now);
        std::thread::spawn(move || load(read(), &sender, &shared));
        Self {
            messages,
            now,
            sound: None,
            sound_sent: false,
            film: None,
            clock: Clock::default(),
            schedule: Schedule::default(),
            last: None,
            decoding: 0.0,
            decoded: 0,
        }
    }

    /// The sound, once it has been decoded, for whoever wants to hold on to it.
    pub fn sound(&self) -> Option<&Arc<VideoSound>> {
        self.sound.as_ref()
    }

    // snippet: cutscene-player
    /// Called once per frame of the program. `play` hands the sound to the
    /// device and says whether it was taken; it is `None` with no device.
    pub fn update(&mut self, at: Instant, play: Option<&dyn Fn(Arc<VideoSound>) -> bool>) -> Step {
        let (end, frames) = match self.film {
            Some(film) => film,
            None => match self.messages.try_recv() {
                Ok(Message::Ready { sound, end, frames }) => {
                    self.sound = sound;
                    *self.film.insert((end, frames))
                }
                // Still reading: the screen stays black.
                Err(TryRecvError::Empty) => return Step::Playing(None),
                Ok(Message::Failed(reason)) => {
                    log::warn!("no opening film: {reason}");
                    return Step::Finished;
                }
                Ok(Message::Frame { .. }) | Err(TryRecvError::Disconnected) => {
                    log::warn!("no opening film: it could not be loaded");
                    return Step::Finished;
                }
            },
        };
        if let (false, Some(sound), Some(play)) = (self.sound_sent, &self.sound, play) {
            self.sound_sent = play(Arc::clone(sound));
        }
        let elapsed = self
            .last
            .map_or(0.0, |last| at.duration_since(last).as_secs_f64());
        self.last = Some(at);
        // The sound is followed while there is a device and some of it left.
        let heard = self
            .sound
            .as_ref()
            .filter(|_| play.is_some())
            .map(|s| (s.seconds_played(), s.duration()))
            .filter(|&(played, length)| played < length)
            .map(|(played, _)| played);
        let time = self.clock.tick(elapsed, heard);
        self.now.store((time * 1e6) as u64, Ordering::Relaxed);

        let (messages, decoding, decoded) = (&self.messages, &mut self.decoding, &mut self.decoded);
        let picture = self.schedule.pick(time, || match messages.try_recv() {
            Ok(Message::Frame {
                number,
                time: due,
                decoding: seconds,
                picture,
            }) => {
                *decoding += seconds;
                *decoded += 1;
                Some((number, due, picture))
            }
            _ => None,
        });
        if time >= end {
            self.schedule.finish(frames);
            return Step::Finished;
        }
        Step::Playing(picture)
    }
    // end snippet: cutscene-player

    /// The line for the log when the film is over or skipped.
    pub fn report(&self) -> String {
        let frames = self.film.map_or(0, |(_, frames)| frames);
        let average = 1000.0 * self.decoding / self.decoded.max(1) as f64;
        format!(
            "opening film: {} of {frames} frames shown, {} dropped, {average:.1} ms to decode one",
            self.schedule.shown, self.schedule.dropped
        )
    }
}
