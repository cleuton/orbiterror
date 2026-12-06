//! Our mixer: a fixed set of voices, the lasting layers and the music, added
//! up sample by sample. Neither `command` nor `render` allocates or frees.

use std::sync::{Arc, OnceLock};

use game_core::{
    Buzz, Crawl, GameState, SoundEvent, SoundKind, Vec2, BUZZ_LAYERS, CRAWL_LAYERS, HEARING_RANGE,
};

use super::dsp::{smoothing, Fade, LowPass};
use super::levels::*;
use super::music::{MusicPlayer, MusicStatus, MusicTrack};
use super::spatial;
use super::synth::{Breath, BuzzTone, Generator, Hum, Motor, Patter, Roar};
use super::video::VideoVoice;
use super::{Command, Listener, SoundFrame};

/// Short sounds that can play at once.
pub const VOICES: usize = 32;

/// How far to the right the gun sounds, and how long an impact crackles.
const GUN_SIDE: f32 = 0.25;
const IMPACT_SECONDS: f32 = 0.12;

/// How far a footstep sits to its side of the middle.
const FOOT_SIDE: f32 = 0.15;

/// What the cut-off of the dulling filter falls from and to as one dies.
const DULL_CUTOFF: (f32, f32) = (150.0, 8000.0);

/// Where the mixer finds the music: empty until it has been decoded, then the
/// track, or `None` if there is none to be had.
pub type MusicSlot = Arc<OnceLock<Option<MusicTrack>>>;

/// One short sound being played.
#[derive(Clone, Copy)]
struct Voice {
    generator: Generator,
    /// `None` for the player's own sounds, which have no place.
    position: Option<Vec2>,
    walls: u32,
    muffle: Option<LowPass>,
    gain: [f32; 2],
    target: [f32; 2],
    fade: Fade,
    last: [f32; 2],
}

impl Voice {
    fn loudness(&self) -> f32 {
        (self.target[0] + self.target[1]) * self.generator.peak() * self.fade.target()
    }
}

#[derive(Clone, Copy)]
struct BuzzLayer {
    tone: BuzzTone,
    lamp: Option<u32>,
    muffle: Option<LowPass>,
    gain: [f32; 2],
    target: [f32; 2],
}

/// The lasting voice of one worm or blob.
#[derive(Clone, Copy)]
struct CrawlLayer {
    /// The first layers play feet, the others the hum.
    feet: Patter,
    motor: Motor,
    worm: bool,
    id: Option<u32>,
    chasing: bool,
    muffle: Option<LowPass>,
    gain: [f32; 2],
    target: [f32; 2],
}

pub struct Mixer {
    rate: f32,
    voices: [Option<Voice>; VOICES],
    /// What is left of a voice that was cut off to make room.
    residue: [f32; 2],
    listener: Listener,
    run: u32,
    state: GameState,
    /// 1 during a run, 0 behind the menu.
    run_gate: Fade,
    hum: Hum,
    hum_level: Fade,
    buzz: [BuzzLayer; BUZZ_LAYERS],
    breath: Breath,
    breath_period: f32,
    breath_level: f32,
    breath_target: f32,
    roar: Roar,
    roar_level: f32,
    roar_target: f32,
    crawl: [CrawlLayer; 2 * CRAWL_LAYERS],
    /// 1 while alive; falls to 0 as the astronaut dies.
    death: Fade,
    dull: [LowPass; 2],
    ring: Option<Generator>,
    music: MusicSlot,
    player: MusicPlayer,
    music_on: bool,
    /// The sound of the opening film.
    video: VideoVoice,
    /// True while the film is on.
    cutscene: bool,
}

// snippet: limiter
/// Soft limiter: untouched up to the knee, then bent so that however loud the
/// sum gets, the output stays between -1 and 1.
pub fn limit(x: f32) -> f32 {
    let size = x.abs();
    if size <= LIMIT_KNEE {
        return x;
    }
    let room = 1.0 - LIMIT_KNEE;
    (LIMIT_KNEE + room * ((size - LIMIT_KNEE) / room).tanh()).copysign(x)
}
// end snippet: limiter

// snippet: channel-layout
/// What one channel of the device gets. One channel: left and right averaged.
/// More than two: the sound goes to the first two and the rest stay silent.
pub fn channel_value(frame: [f32; 2], channel: usize, channels: usize) -> f32 {
    match (channels, channel) {
        (1, _) => 0.5 * (frame[0] + frame[1]),
        (_, 0 | 1) => frame[channel],
        _ => 0.0,
    }
}
// end snippet: channel-layout

impl Mixer {
    pub fn new(sample_rate: u32, music: MusicSlot) -> Self {
        let rate = sample_rate as f32;
        let layer = BuzzLayer {
            tone: BuzzTone::new(rate),
            lamp: None,
            muffle: None,
            gain: [0.0; 2],
            target: [0.0; 2],
        };
        Self {
            rate,
            voices: [None; VOICES],
            residue: [0.0; 2],
            listener: Listener::default(),
            run: 0,
            state: GameState::Playing,
            run_gate: Fade::at(1.0),
            hum: Hum::default(),
            hum_level: Fade::at(0.0),
            buzz: [layer; BUZZ_LAYERS],
            breath: Breath::new(rate),
            breath_period: 4.5,
            breath_level: 0.0,
            breath_target: 0.0,
            roar: Roar::new(rate),
            roar_level: 0.0,
            roar_target: 0.0,
            crawl: std::array::from_fn(|i| CrawlLayer {
                feet: Patter::new(0x0f33_7000 + i as u32, rate),
                motor: Motor::new(rate),
                worm: i < CRAWL_LAYERS,
                id: None,
                chasing: false,
                muffle: None,
                gain: [0.0; 2],
                target: [0.0; 2],
            }),
            death: Fade::at(1.0),
            dull: [LowPass::new(DULL_CUTOFF.1, rate); 2],
            ring: None,
            music,
            player: MusicPlayer::default(),
            music_on: true,
            video: VideoVoice::default(),
            cutscene: false,
        }
    }

    /// For a game that starts with the film. It is called before the device
    /// starts, so that not even one sample of music slips out first.
    pub fn start_cutscene(&mut self) {
        self.cutscene = true;
    }

    pub fn command(&mut self, command: Command) {
        match command {
            Command::Play(event) => self.play(event),
            Command::Frame(frame) => self.update(frame),
            Command::Video(sound) => self.video.start(sound),
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().flatten().count()
    }

    /// How loud each busy voice is, for measurements. It allocates, so the
    /// audio thread does not call it.
    pub fn voice_loudness(&self) -> Vec<f32> {
        self.voices.iter().flatten().map(Voice::loudness).collect()
    }

    pub fn music_status(&self) -> MusicStatus {
        match self.music.get() {
            Some(None) => MusicStatus::Missing,
            _ if self.music_on => MusicStatus::On,
            _ => MusicStatus::Off,
        }
    }

    // snippet: play-event
    fn play(&mut self, event: SoundEvent) {
        let rate = self.rate;
        let generator = match event.kind {
            SoundKind::Footstep { .. } => Generator::footstep(event.variation, rate),
            SoundKind::Spark { seconds } => Generator::crackle(event.variation, seconds, rate),
            SoundKind::Creak => Generator::creak(event.variation, rate),
            SoundKind::Scratch => Generator::scratch(event.variation, rate),
            SoundKind::Shot => Generator::zap(event.variation, rate),
            // The spot that was hit spits sparks for a moment.
            SoundKind::Impact => Generator::crackle(event.variation, IMPACT_SECONDS, rate),
            SoundKind::DryClick => Generator::click(event.variation, rate),
            SoundKind::PickUp => Generator::pick_up(event.variation, rate),
            SoundKind::Charge { seconds } => Generator::charge(event.variation, seconds, rate),
            SoundKind::Bolt => Generator::bolt(event.variation, rate),
            SoundKind::WormBurst => Generator::burst(event.variation, rate),
            SoundKind::BiobotDeath => Generator::squelch(event.variation, rate),
            SoundKind::StickThrow => Generator::whoosh(event.variation, rate),
            SoundKind::StickBounce => Generator::plastic(event.variation, rate),
            SoundKind::StickLight => Generator::snap(event.variation, rate),
            // The ringing stays outside the fade that takes everything else.
            SoundKind::PlayerDeath => {
                self.ring = Some(Generator::ring(event.variation, rate));
                return;
            }
            // The end of a run shows in the frames that follow.
            SoundKind::Escaped | SoundKind::Destroyed => return,
        };
        let walls = match event.kind {
            SoundKind::Scratch => event.walls.min(SCRATCH_WALLS),
            _ => event.walls,
        };
        let gain = match (event.kind, event.position) {
            (_, Some(position)) => {
                // Out of earshot: no voice is spent on it.
                if position.distance(self.listener.position) >= HEARING_RANGE {
                    return;
                }
                spatial::gains(self.listener, position, walls)
            }
            (SoundKind::Footstep { left }, None) => {
                spatial::equal_power(if left { -FOOT_SIDE } else { FOOT_SIDE })
            }
            // The gun is in the right hand.
            (SoundKind::Shot | SoundKind::DryClick | SoundKind::PickUp, None) => {
                spatial::equal_power(GUN_SIDE)
            }
            (_, None) => spatial::equal_power(0.0),
        };
        self.start(generator, event.position, walls, gain);
    }
    // end snippet: play-event

    /// A plain tone, for measuring what the mixer does to a sound.
    pub fn play_tone(
        &mut self,
        frequency: f32,
        amplitude: f32,
        seconds: f32,
        position: Option<Vec2>,
        walls: u32,
    ) {
        let generator = Generator::tone(frequency, amplitude, seconds, self.rate);
        let gain = match position {
            Some(p) if p.distance(self.listener.position) >= HEARING_RANGE => return,
            Some(p) => spatial::gains(self.listener, p, walls),
            None => spatial::equal_power(0.0),
        };
        self.start(generator, position, walls, gain);
    }

    // snippet: voice-start
    /// Gives the sound a free voice. If all are busy, the quietest one is
    /// given up, and what it was playing dies away instead of being cut.
    fn start(&mut self, generator: Generator, position: Option<Vec2>, walls: u32, gain: [f32; 2]) {
        let slot = match self.voices.iter().position(Option::is_none) {
            Some(free) => free,
            None => {
                let mut quietest = (0, f32::MAX);
                for (i, voice) in self.voices.iter().enumerate() {
                    let loudness = voice.as_ref().map_or(0.0, Voice::loudness);
                    if loudness < quietest.1 {
                        quietest = (i, loudness);
                    }
                }
                if let Some(old) = &self.voices[quietest.0] {
                    self.residue[0] += old.last[0];
                    self.residue[1] += old.last[1];
                }
                quietest.0
            }
        };
        let mut fade = Fade::at(0.0);
        fade.to(1.0, START_FADE, self.rate);
        let cutoff = spatial::occlusion(walls).1;
        self.voices[slot] = Some(Voice {
            generator,
            position,
            walls,
            muffle: cutoff.map(|c| LowPass::new(c, self.rate)),
            gain,
            target: gain,
            fade,
            last: [0.0; 2],
        });
    }
    // end snippet: voice-start

    fn stop_voices(&mut self, seconds: f32) {
        for voice in self.voices.iter_mut().flatten() {
            voice.fade.to(0.0, seconds, self.rate);
        }
    }

    // snippet: mixer-update
    /// Follows the game: the head turns, levels change, runs begin and end.
    fn update(&mut self, frame: SoundFrame) {
        let new_run = frame.run != self.run;
        let ended = self.state == GameState::Playing && frame.state != GameState::Playing;
        let dying = matches!(frame.state, GameState::Died { .. });
        // A death fades its sounds slowly; every other end cuts them.
        if new_run || (ended && !dying) {
            self.stop_voices(STOP_FADE);
        }
        let death = if dying { 0.0 } else { 1.0 };
        if self.death.target() != death {
            let seconds = if dying { DEATH_FADE } else { MUSIC_FIRST_FADE };
            self.death.to(death, seconds, self.rate);
        }
        if new_run {
            self.ring = None;
        }
        if new_run {
            self.run = frame.run;
            self.breath.restart();
        }
        self.state = frame.state;
        self.listener = frame.listener;
        self.music_on = frame.music_on;
        self.cutscene = frame.cutscene;
        if !frame.cutscene {
            self.video.stop(self.rate);
        }
        // The menu is a state sent with every frame, not a switch to flip, so
        // a lost message cannot leave the game silent.
        let gate = if frame.paused { 0.0 } else { 1.0 };
        if self.run_gate.target() != gate {
            self.run_gate.to(gate, PAUSE_FADE, self.rate);
        }

        for voice in self.voices.iter_mut().flatten() {
            if let Some(position) = voice.position {
                voice.target = spatial::gains(frame.listener, position, voice.walls);
            }
        }

        let ambience = frame.ambience;
        // Black screen after the break-up: all but the music stops at once.
        let black = frame.state == GameState::Destroyed && ambience.hum == 0.0;
        if black {
            self.stop_voices(CUT_FADE);
        }
        if self.hum_level.target() != ambience.hum {
            let seconds = match (ambience.hum > 0.0, black) {
                (true, _) => 0.05,
                (false, true) => CUT_FADE,
                (false, false) => ESCAPE_FADE,
            };
            self.hum_level.to(ambience.hum, seconds, self.rate);
        }
        self.breath_target = ambience.breathing.level * BREATH_LEVEL;
        if ambience.breathing.period_seconds > 0.0 {
            self.breath_period = ambience.breathing.period_seconds;
        }
        self.roar_target = ambience.roar * ROAR_LEVEL;
        self.update_buzz(ambience.buzz);
        self.update_crawl(ambience.worms, true);
        self.update_crawl(ambience.blobs, false);
    }
    // end snippet: mixer-update

    // snippet: buzz-layers
    /// Each lamp keeps its layer for as long as it is heard. A layer is given
    /// to another lamp only once it has fallen silent.
    fn update_buzz(&mut self, lamps: [Option<Buzz>; BUZZ_LAYERS]) {
        for layer in &mut self.buzz {
            layer.target = [0.0; 2];
        }
        for buzz in lamps.into_iter().flatten() {
            let kept = self.buzz.iter().position(|l| l.lamp == Some(buzz.lamp));
            let slot = kept.or_else(|| {
                self.buzz.iter().position(|l| {
                    l.target == [0.0; 2]
                        && l.gain[0].max(l.gain[1]) < 1e-3
                        && !lamps.iter().flatten().any(|b| Some(b.lamp) == l.lamp)
                })
            });
            let Some(slot) = slot else {
                continue;
            };
            let level = buzz.level * BUZZ_LEVEL;
            let target = spatial::gains(self.listener, buzz.position, buzz.walls);
            let cutoff = spatial::occlusion(buzz.walls).1;
            let layer = &mut self.buzz[slot];
            layer.lamp = Some(buzz.lamp);
            layer.target = target.map(|g| g * level);
            layer.muffle = cutoff.map(|c| {
                let mut filter = LowPass::new(c, self.rate);
                // Keep what the filter holds, so the sound does not jump.
                if let Some(old) = layer.muffle {
                    filter.adopt(old);
                }
                filter
            });
        }
    }
    // end snippet: buzz-layers

    /// Like the lamps: each biobot keeps its layer while it is heard.
    fn update_crawl(&mut self, heard: [Option<Crawl>; CRAWL_LAYERS], worm: bool) {
        let first = if worm { 0 } else { CRAWL_LAYERS };
        let layers = &mut self.crawl[first..first + CRAWL_LAYERS];
        for layer in layers.iter_mut() {
            layer.target = [0.0; 2];
        }
        for crawl in heard.into_iter().flatten() {
            let kept = layers.iter().position(|l| l.id == Some(crawl.id));
            let slot = kept.or_else(|| {
                layers.iter().position(|l| {
                    l.target == [0.0; 2]
                        && l.gain[0].max(l.gain[1]) < 1e-3
                        && !heard.iter().flatten().any(|c| Some(c.id) == l.id)
                })
            });
            let Some(slot) = slot else {
                continue;
            };
            let layer = &mut layers[slot];
            let level = if layer.worm {
                PATTER_LEVEL
            } else {
                MOTOR_LEVEL
            };
            layer.id = Some(crawl.id);
            layer.chasing = crawl.chasing;
            layer.target =
                spatial::gains(self.listener, crawl.position, crawl.walls).map(|g| g * level);
            layer.muffle = spatial::occlusion(crawl.walls).1.map(|cutoff| {
                let mut filter = LowPass::new(cutoff, self.rate);
                if let Some(old) = layer.muffle {
                    filter.adopt(old);
                }
                filter
            });
        }
    }

    // snippet: run-sample
    /// One sample of everything that belongs to the run: the voices, the roar
    /// and the ambience.
    fn run_sample(&mut self, smooth: f32, slow: f32) -> [f32; 2] {
        let rate = self.rate;
        // Effects: the short voices and the roar of the station.
        let mut effects = [0.0f32; 2];
        for slot in &mut self.voices {
            let Some(voice) = slot else {
                continue;
            };
            let mut value = voice.generator.sample();
            if let Some(filter) = &mut voice.muffle {
                value = filter.process(value);
            }
            let fade = voice.fade.tick();
            let ears = voice.gain.iter_mut().zip(voice.target);
            for (((gain, target), last), out) in ears.zip(&mut voice.last).zip(&mut effects) {
                *gain += smooth * (target - *gain);
                *last = value * *gain * fade;
                *out += *last;
            }
            let silenced = fade == 0.0 && voice.fade.target() == 0.0;
            if voice.generator.finished() || silenced {
                *slot = None;
            }
        }
        self.roar_level += smooth * (self.roar_target - self.roar_level);
        let roar = self.roar.sample(rate) * self.roar_level;

        // Ambience: hum, lamps and breathing.
        let hum = self.hum.sample(rate) * self.hum_level.tick() * HUM_LEVEL;
        self.breath_level += slow * (self.breath_target - self.breath_level);
        let breath = self.breath.sample(self.breath_period, rate) * self.breath_level;
        let mut ambience = [hum + breath; 2];
        for layer in &mut self.buzz {
            let mut value = layer.tone.sample(rate);
            if let Some(filter) = &mut layer.muffle {
                value = filter.process(value);
            }
            for ((gain, target), out) in layer.gain.iter_mut().zip(layer.target).zip(&mut ambience)
            {
                *gain += smooth * (target - *gain);
                *out += value * *gain;
            }
        }

        // The biobots: feet and hums.
        for layer in &mut self.crawl {
            // A silent layer is not computed.
            if layer.target == [0.0; 2] && layer.gain[0].max(layer.gain[1]) < 1e-4 {
                layer.gain = [0.0; 2];
                continue;
            }
            let mut value = if layer.worm {
                layer.feet.sample(layer.chasing, rate)
            } else {
                layer.motor.sample(layer.chasing, rate)
            };
            if let Some(filter) = &mut layer.muffle {
                value = filter.process(value);
            }
            for ((gain, target), out) in layer.gain.iter_mut().zip(layer.target).zip(&mut effects) {
                *gain += smooth * (target - *gain);
                *out += value * *gain;
            }
        }

        [0, 1].map(|ear| (effects[ear] + roar) * EFFECTS_GAIN + ambience[ear] * AMBIENCE_GAIN)
    }
    // end snippet: run-sample

    // snippet: render
    /// Fills `out` with the next stereo samples.
    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        let rate = self.rate;
        let smooth = smoothing(SMOOTH_SECONDS, rate);
        let slow = smoothing(0.05, rate);
        let residue_left = 1.0 - smooth;
        // A second handle to the slot, so that the track can stay borrowed
        // while the rest of the mixer changes. It allocates nothing.
        let slot = MusicSlot::clone(&self.music);
        let track = slot.get().and_then(Option::as_ref);

        for sample in out {
            let gate = self.run_gate.tick();
            // Behind the menu nothing of the run is even computed, so every
            // sound waits where it was.
            let held = gate == 0.0 && self.run_gate.target() == 0.0;
            let mut run = if held {
                [0.0; 2]
            } else {
                self.run_sample(smooth, slow).map(|v| v * gate)
            };

            // snippet: video-channel
            // During the film the music has not even begun, so its slow
            // first fade-in is still to come.
            let music = match track {
                Some(track) if !self.cutscene => self.player.next(track, rate, self.music_on),
                _ => [0.0; 2],
            };
            let video = self.video.next(rate);
            // end snippet: video-channel

            // Dying: everything goes dull and fades, and only the ringing in
            // the ears is left.
            let alive = self.death.tick();
            if alive < 1.0 {
                let cutoff = DULL_CUTOFF.0 + (DULL_CUTOFF.1 - DULL_CUTOFF.0) * alive * alive;
                for (value, filter) in run.iter_mut().zip(&mut self.dull) {
                    filter.set_cutoff(cutoff, rate);
                    *value = filter.process(*value);
                }
            }
            let ring = match &mut self.ring {
                Some(generator) if !held => {
                    let value = generator.sample();
                    if generator.finished() {
                        self.ring = None;
                    }
                    value * gate
                }
                _ => 0.0,
            };

            for ear in 0..2 {
                self.residue[ear] *= residue_left;
                let world = run[ear] + music[ear] * MUSIC_GAIN + self.residue[ear] * gate;
                sample[ear] = limit(world * alive + ring * EFFECTS_GAIN + video[ear] * VIDEO_GAIN);
            }
        }
        self.video.publish();
    }
    // end snippet: render
}
