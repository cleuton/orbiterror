//! The only place that talks to the sound card.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    SupportedBufferSize,
};

use crate::audio::mixer::{channel_value, Mixer, MusicSlot};
use crate::audio::music::MusicStatus;
use crate::audio::Command;

// snippet: buffer-size
/// Frames the device is asked to take at a time: 10.7 ms at 48 kHz.
const BUFFER_FRAMES: u32 = 512;
// end snippet: buffer-size
/// Messages that may wait for the audio thread.
const QUEUE: usize = 256;
/// The mixer renders in pieces of at most this many frames.
const SCRATCH: usize = 512;

/// What the audio thread tells the rest of the program.
#[derive(Default)]
struct Shared {
    voices: AtomicUsize,
    music_off: AtomicBool,
    music_missing: AtomicBool,
    lost: AtomicBool,
}

// snippet: engine
/// Everything the audio thread owns. It is given to the device once and never
/// touched from outside: the game talks to it through the queue.
struct Engine {
    mixer: Mixer,
    commands: Receiver<Command>,
    scratch: [[f32; 2]; SCRATCH],
    shared: Arc<Shared>,
}

impl Engine {
    /// The device wants `data` filled, now. Nothing here waits for anything or
    /// asks for memory.
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, data: &mut [T], channels: usize) {
        while let Ok(command) = self.commands.try_recv() {
            self.mixer.command(command);
        }
        for block in data.chunks_mut(SCRATCH * channels) {
            let frames = block.len() / channels;
            self.mixer.render(&mut self.scratch[..frames]);
            for (out, frame) in block.chunks_mut(channels).zip(&self.scratch) {
                for (channel, sample) in out.iter_mut().enumerate() {
                    *sample = T::from_sample(channel_value(*frame, channel, channels));
                }
            }
        }
        let status = self.mixer.music_status();
        let shared = &self.shared;
        shared
            .voices
            .store(self.mixer.active_voices(), Ordering::Relaxed);
        shared
            .music_off
            .store(status == MusicStatus::Off, Ordering::Relaxed);
        shared
            .music_missing
            .store(status == MusicStatus::Missing, Ordering::Relaxed);
    }
}
// end snippet: engine

/// A playing output stream. Dropping it stops the sound.
pub struct AudioOutput {
    _stream: Stream,
    commands: SyncSender<Command>,
    shared: Arc<Shared>,
    rate: u32,
}

impl AudioOutput {
    /// Opens the default output device. Without one the game runs silent, and
    /// the log says why in one line.
    pub fn open(music: MusicSlot, cutscene: bool) -> Option<Self> {
        match Self::try_open(music, cutscene) {
            Ok(output) => Some(output),
            Err(reason) => {
                log::warn!("no sound: {reason}");
                None
            }
        }
    }

    // snippet: open-device
    fn try_open(music: MusicSlot, cutscene: bool) -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("there is no output device")?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let mut config = supported.config();
        // A small buffer keeps the sound close to the picture. Some devices
        // refuse one, and then their own choice has to do.
        let wanted = match *supported.buffer_size() {
            SupportedBufferSize::Range { min, max } => BUFFER_FRAMES.clamp(min, max),
            SupportedBufferSize::Unknown => BUFFER_FRAMES,
        };
        config.buffer_size = BufferSize::Fixed(wanted);
        let opened = open_as(&device, config, format, &music, cutscene).or_else(|first| {
            config.buffer_size = BufferSize::Default;
            open_as(&device, config, format, &music, cutscene).map_err(|_| first)
        })?;
        log::info!(
            "sound: {} Hz, {} channels, {format}, buffer {:?}",
            config.sample_rate,
            config.channels,
            config.buffer_size
        );
        Ok(opened)
    }
    // end snippet: open-device

    // snippet: send-command
    /// Never waits: if the queue is full the message is dropped, and the next
    /// frame says the same things again. The film's sound is said only once,
    /// so the answer tells whether the message was taken.
    pub fn send(&self, command: Command) -> bool {
        self.commands.try_send(command).is_ok()
    }
    // end snippet: send-command

    /// True once the device has gone away.
    pub fn lost(&self) -> bool {
        self.shared.lost.load(Ordering::Relaxed)
    }

    /// The line for the debug overlay.
    pub fn status(&self) -> String {
        let shared = &self.shared;
        if self.lost() {
            return "audio: off".into();
        }
        let music = if shared.music_missing.load(Ordering::Relaxed) {
            "missing"
        } else if shared.music_off.load(Ordering::Relaxed) {
            "off"
        } else {
            "on"
        };
        format!(
            "audio: {} Hz, {} voices, music {music}",
            self.rate,
            shared.voices.load(Ordering::Relaxed)
        )
    }
}

fn open_as(
    device: &Device,
    config: StreamConfig,
    format: SampleFormat,
    music: &MusicSlot,
    cutscene: bool,
) -> Result<AudioOutput, String> {
    let mut mixer = Mixer::new(config.sample_rate, Arc::clone(music));
    if cutscene {
        mixer.start_cutscene();
    }
    match format {
        SampleFormat::F32 => build::<f32>(device, config, mixer),
        SampleFormat::I16 => build::<i16>(device, config, mixer),
        SampleFormat::U16 => build::<u16>(device, config, mixer),
        SampleFormat::I32 => build::<i32>(device, config, mixer),
        other => Err(format!("the sample format {other} is not handled")),
    }
}

// snippet: build-stream
fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mixer: Mixer,
) -> Result<AudioOutput, String> {
    let (sender, receiver) = sync_channel(QUEUE);
    let shared = Arc::new(Shared::default());
    let channels = usize::from(config.channels);
    let mut engine = Engine {
        mixer,
        commands: receiver,
        scratch: [[0.0; 2]; SCRATCH],
        shared: Arc::clone(&shared),
    };
    let watch = Arc::clone(&shared);
    let stream = device
        .build_output_stream(
            config,
            // This closure runs on the audio thread, again and again.
            move |data: &mut [T], _| engine.fill(data, channels),
            move |error| match error.kind() {
                ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
                    if !watch.lost.swap(true, Ordering::Relaxed) {
                        log::warn!("the sound device is gone: {error}");
                    }
                }
                _ => log::debug!("sound stream: {error}"),
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(AudioOutput {
        _stream: stream,
        commands: sender,
        shared,
        rate: config.sample_rate,
    })
}
// end snippet: build-stream
