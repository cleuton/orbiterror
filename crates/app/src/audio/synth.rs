//! One generator for every sound. All of them are made of oscillators, noise,
//! envelopes and filters: nothing is recorded, and nothing allocates.

use std::f32::consts::PI;

use super::dsp::{attack_decay, HighPass, LowPass, Noise, Oscillator};
use super::levels::*;

/// Most scrapes in one scratching sound.
const SCRAPES: usize = 7;

/// A short sound that plays once.
#[derive(Clone, Copy, Debug)]
pub struct Generator {
    kind: Kind,
    noise: Noise,
    rate: f32,
    /// Samples made so far, and in all.
    age: u32,
    length: u32,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Footstep {
        pitch: f32,
        level: f32,
        ring: [Oscillator; 3],
        high: HighPass,
    },
    Crackle {
        burst: f32,
        high: HighPass,
        low: LowPass,
    },
    Creak {
        from: f32,
        to: f32,
        wave: Oscillator,
        rough: LowPass,
        low: LowPass,
    },
    Scratch {
        /// Start and length of each scrape, in seconds.
        scrapes: [(f32, f32); SCRAPES],
        teeth: Oscillator,
        tooth_rate: f32,
        high: HighPass,
        low: LowPass,
    },
    Zap {
        /// Moves the pitch of this shot a little.
        pitch: f32,
        wave: Oscillator,
        ring: Oscillator,
        high: HighPass,
    },
    Click {
        high: HighPass,
        body: Oscillator,
    },
    PickUp {
        clunk: Oscillator,
        whine: Oscillator,
        low: LowPass,
    },
    Charge {
        wave: Oscillator,
        flutter: Oscillator,
        high: HighPass,
    },
    Bolt {
        wave: Oscillator,
        high: HighPass,
    },
    Burst {
        thump: Oscillator,
        wet: LowPass,
        wobble: Oscillator,
    },
    Squelch {
        pitch: f32,
        wave: Oscillator,
        wet: LowPass,
    },
    Whoosh {
        low: LowPass,
        high: HighPass,
    },
    Plastic {
        pitch: f32,
        wave: Oscillator,
    },
    Snap {
        high: HighPass,
        shimmer: [Oscillator; 2],
    },
    Ring {
        tones: [Oscillator; 2],
    },
    /// A plain tone, for measuring the mixer.
    Tone {
        frequency: f32,
        amplitude: f32,
        wave: Oscillator,
    },
}

impl Generator {
    fn new(kind: Kind, noise: Noise, seconds: f32, rate: f32) -> Self {
        Self {
            kind,
            noise,
            rate,
            age: 0,
            length: (seconds * rate) as u32,
        }
    }

    // snippet: footstep-synth
    /// A boot on a metal grating: a click of noise and three ringing
    /// resonances that die away at different speeds. `variation` moves pitch
    /// and level a little, so no two steps are the same.
    pub fn footstep(variation: u32, rate: f32) -> Self {
        let mut noise = Noise::new(variation);
        let kind = Kind::Footstep {
            pitch: 0.9 + 0.2 * noise.unit(),
            level: 0.8 + 0.2 * noise.unit(),
            ring: Default::default(),
            high: HighPass::new(800.0, rate),
        };
        Self::new(kind, noise, 0.18, rate)
    }
    // end snippet: footstep-synth

    /// A spark: a rain of tiny clicks for as long as the wire burns.
    pub fn crackle(variation: u32, burst: f32, rate: f32) -> Self {
        let kind = Kind::Crackle {
            burst,
            high: HighPass::new(1500.0, rate),
            low: LowPass::new(6000.0, rate),
        };
        Self::new(kind, Noise::new(variation), burst + 0.03, rate)
    }

    // snippet: creak-synth
    /// Metal under strain: a low note that bends slowly, with a rough skin.
    pub fn creak(variation: u32, rate: f32) -> Self {
        let mut noise = Noise::new(variation);
        let seconds = 0.6 + 0.8 * noise.unit();
        let kind = Kind::Creak {
            from: 70.0 + 90.0 * noise.unit(),
            to: 70.0 + 90.0 * noise.unit(),
            wave: Oscillator::default(),
            rough: LowPass::new(30.0, rate),
            low: LowPass::new(900.0, rate),
        };
        Self::new(kind, noise, seconds, rate)
    }
    // end snippet: creak-synth

    // snippet: scratch-synth
    /// Claws on metal: a few short scrapes in an uneven rhythm.
    pub fn scratch(variation: u32, rate: f32) -> Self {
        let mut noise = Noise::new(variation);
        let count = 4 + (noise.unit() * 4.0) as usize;
        let mut scrapes = [(0.0, 0.0); SCRAPES];
        let mut at = 0.0;
        for scrape in scrapes.iter_mut().take(count.min(SCRAPES)) {
            let length = 0.04 + 0.1 * noise.unit();
            *scrape = (at, length);
            at += length + 0.02 + 0.16 * noise.unit();
        }
        let kind = Kind::Scratch {
            scrapes,
            teeth: Oscillator::default(),
            tooth_rate: 40.0 + 50.0 * noise.unit(),
            high: HighPass::new(900.0, rate),
            low: LowPass::new(3000.0, rate),
        };
        Self::new(kind, noise, at, rate)
    }
    // end snippet: scratch-synth

    // snippet: zap-synth
    /// The ray gun of an old film: a tone that falls fast, multiplied by a
    /// second one (ring modulation), which gives it its metallic voice.
    pub fn zap(variation: u32, rate: f32) -> Self {
        let mut noise = Noise::new(variation);
        let kind = Kind::Zap {
            pitch: 0.94 + 0.12 * noise.unit(),
            wave: Oscillator::default(),
            ring: Oscillator::default(),
            high: HighPass::new(150.0, rate),
        };
        Self::new(kind, noise, 0.25, rate)
    }
    // end snippet: zap-synth

    // snippet: click-synth
    /// The trigger of an empty gun: 20 ms of a small dry knock.
    pub fn click(variation: u32, rate: f32) -> Self {
        let kind = Kind::Click {
            high: HighPass::new(2000.0, rate),
            body: Oscillator::default(),
        };
        Self::new(kind, Noise::new(variation), 0.02, rate)
    }
    // end snippet: click-synth

    // snippet: pickup-synth
    /// A charge cell going in: a heavy clunk, then a whine that climbs.
    pub fn pick_up(variation: u32, rate: f32) -> Self {
        let kind = Kind::PickUp {
            clunk: Oscillator::default(),
            whine: Oscillator::default(),
            low: LowPass::new(2500.0, rate),
        };
        Self::new(kind, Noise::new(variation), 0.4, rate)
    }
    // end snippet: pickup-synth

    // snippet: charge-synth
    /// A blob loading its bolt: a buzz that climbs and crackles faster, as
    /// long as the warning glow.
    pub fn charge(variation: u32, seconds: f32, rate: f32) -> Self {
        let kind = Kind::Charge {
            wave: Oscillator::default(),
            flutter: Oscillator::default(),
            high: HighPass::new(300.0, rate),
        };
        Self::new(kind, Noise::new(variation), seconds, rate)
    }
    // end snippet: charge-synth

    // snippet: bolt-synth

    /// The bolt itself: a hard electric crack.
    pub fn bolt(variation: u32, rate: f32) -> Self {
        let kind = Kind::Bolt {
            wave: Oscillator::default(),
            high: HighPass::new(1000.0, rate),
        };
        Self::new(kind, Noise::new(variation), 0.18, rate)
    }
    // end snippet: bolt-synth

    // snippet: burst-synth
    /// A worm blowing itself up: a deep thump under a splash of wet noise.
    pub fn burst(variation: u32, rate: f32) -> Self {
        let kind = Kind::Burst {
            thump: Oscillator::default(),
            wet: LowPass::new(900.0, rate),
            wobble: Oscillator::default(),
        };
        Self::new(kind, Noise::new(variation), 0.6, rate)
    }
    // end snippet: burst-synth

    // snippet: squelch-synth
    /// A biobot shot dead: a wet note that slides down.
    pub fn squelch(variation: u32, rate: f32) -> Self {
        let mut noise = Noise::new(variation);
        let kind = Kind::Squelch {
            pitch: 0.85 + 0.3 * noise.unit(),
            wave: Oscillator::default(),
            wet: LowPass::new(1400.0, rate),
        };
        Self::new(kind, noise, 0.3, rate)
    }
    // end snippet: squelch-synth

    // snippet: stick-synth
    /// A glow stick through the air.
    pub fn whoosh(variation: u32, rate: f32) -> Self {
        let kind = Kind::Whoosh {
            low: LowPass::new(2200.0, rate),
            high: HighPass::new(500.0, rate),
        };
        Self::new(kind, Noise::new(variation), 0.25, rate)
    }

    /// Plastic on metal.
    pub fn plastic(variation: u32, rate: f32) -> Self {
        let mut noise = Noise::new(variation);
        let kind = Kind::Plastic {
            pitch: 0.85 + 0.3 * noise.unit(),
            wave: Oscillator::default(),
        };
        Self::new(kind, noise, 0.06, rate)
    }

    /// The stick snaps and begins to shine.
    pub fn snap(variation: u32, rate: f32) -> Self {
        let kind = Kind::Snap {
            high: HighPass::new(2500.0, rate),
            shimmer: Default::default(),
        };
        Self::new(kind, Noise::new(variation), 0.5, rate)
    }
    // end snippet: stick-synth

    // snippet: ring-synth
    /// What is left in the ears: two high notes that beat against each other.
    pub fn ring(variation: u32, rate: f32) -> Self {
        let kind = Kind::Ring {
            tones: Default::default(),
        };
        Self::new(kind, Noise::new(variation), 3.2, rate)
    }
    // end snippet: ring-synth

    pub fn tone(frequency: f32, amplitude: f32, seconds: f32, rate: f32) -> Self {
        let kind = Kind::Tone {
            frequency,
            amplitude,
            wave: Oscillator::default(),
        };
        Self::new(kind, Noise::new(1), seconds, rate)
    }

    /// Roughly the loudest it gets, which is how the mixer compares voices.
    pub fn peak(&self) -> f32 {
        match self.kind {
            Kind::Footstep { .. } => FOOTSTEP_LEVEL,
            Kind::Crackle { .. } => CRACKLE_LEVEL / 2.0,
            Kind::Creak { .. } => CREAK_LEVEL,
            Kind::Scratch { .. } => SCRATCH_LEVEL / 2.0,
            Kind::Zap { .. } => ZAP_LEVEL,
            Kind::Click { .. } => CLICK_LEVEL,
            Kind::PickUp { .. } => PICK_UP_LEVEL,
            Kind::Charge { .. } => CHARGE_LEVEL,
            Kind::Bolt { .. } => BOLT_LEVEL,
            Kind::Burst { .. } => BURST_LEVEL,
            Kind::Squelch { .. } => SQUELCH_LEVEL,
            Kind::Whoosh { .. } => WHOOSH_LEVEL / 2.0,
            Kind::Plastic { .. } => PLASTIC_LEVEL,
            Kind::Snap { .. } => SNAP_LEVEL,
            Kind::Ring { .. } => RING_LEVEL,
            Kind::Tone { amplitude, .. } => amplitude,
        }
    }

    pub fn finished(&self) -> bool {
        self.age >= self.length
    }

    /// The next sample.
    pub fn sample(&mut self) -> f32 {
        if self.finished() {
            return 0.0;
        }
        let rate = self.rate;
        let t = self.age as f32 / rate;
        let whole = self.length as f32 / rate;
        // The last few milliseconds go to zero, whatever the sound is.
        let tail = ((whole - t) / 0.005).min(1.0);
        self.age += 1;
        let noise = &mut self.noise;
        let value = match &mut self.kind {
            // snippet: footstep-sample
            Kind::Footstep {
                pitch,
                level,
                ring,
                high,
            } => {
                let click = high.process(noise.sample()) * attack_decay(t, 0.001, 0.008);
                let mut metal = 0.0;
                // Frequency, strength and how fast each resonance dies.
                let modes = [(220.0, 0.5, 0.045), (540.0, 0.3, 0.03), (1130.0, 0.2, 0.02)];
                for (wave, (frequency, strength, decay)) in ring.iter_mut().zip(modes) {
                    let tone = wave.sine(frequency * *pitch, rate);
                    metal += tone * strength * attack_decay(t, 0.002, decay);
                }
                (0.6 * click + metal) * *level * FOOTSTEP_LEVEL
            }
            // end snippet: footstep-sample
            // snippet: crackle-sample
            Kind::Crackle { burst, high, low } => {
                // About 600 clicks a second, at random moments.
                let click = if noise.unit() < 600.0 / rate {
                    noise.sample()
                } else {
                    0.0
                };
                let band = low.process(high.process(click * 3.0));
                let envelope = (t / 0.002).min(1.0) * ((*burst + 0.03 - t) / 0.03).clamp(0.0, 1.0);
                band * envelope * CRACKLE_LEVEL
            }
            // end snippet: crackle-sample
            // snippet: creak-sample
            Kind::Creak {
                from,
                to,
                wave,
                rough,
                low,
            } => {
                let progress = t / whole;
                let frequency = *from + (*to - *from) * progress * progress;
                // Slow noise shakes the loudness: the sound of metal catching.
                let grain = (0.6 + 6.0 * rough.process(noise.sample())).clamp(0.0, 1.0);
                let swell = (PI * progress).sin();
                low.process(wave.saw(frequency, rate)) * grain * swell * CREAK_LEVEL
            }
            // end snippet: creak-sample
            // snippet: scratch-sample
            Kind::Scratch {
                scrapes,
                teeth,
                tooth_rate,
                high,
                low,
            } => {
                let envelope = scrapes
                    .iter()
                    .find(|(start, length)| t >= *start && t < start + length)
                    .map_or(0.0, |(start, length)| (PI * (t - start) / length).sin());
                let grind = 0.6 + 0.4 * teeth.saw(*tooth_rate, rate);
                low.process(high.process(noise.sample())) * envelope * grind * SCRATCH_LEVEL
            }
            // end snippet: scratch-sample
            // snippet: zap-sample
            Kind::Zap {
                pitch,
                wave,
                ring,
                high,
            } => {
                // From 1400 Hz down to 220 Hz, fast at first.
                let fall = (1.0 - t / whole).powi(2);
                let frequency = (220.0 + 1180.0 * fall) * *pitch;
                let tone = wave.saw(frequency, rate);
                let metal = ring.sine(frequency * 1.47, rate);
                let hiss = noise.sample() * attack_decay(t, 0.001, 0.01);
                let body = tone * (0.55 + 0.45 * metal) + 0.5 * hiss;
                high.process(body) * attack_decay(t, 0.002, 0.09) * ZAP_LEVEL
            }
            // end snippet: zap-sample
            // snippet: click-sample
            Kind::Click { high, body } => {
                let snap = high.process(noise.sample()) * attack_decay(t, 0.0005, 0.002);
                let knock = body.sine(900.0, rate) * attack_decay(t, 0.001, 0.004);
                (snap + 0.6 * knock) * CLICK_LEVEL
            }
            // end snippet: click-sample
            // snippet: pickup-sample
            Kind::PickUp { clunk, whine, low } => {
                let knock = clunk.sine(110.0, rate) * attack_decay(t, 0.002, 0.03)
                    + 0.5 * low.process(noise.sample()) * attack_decay(t, 0.001, 0.012);
                // The whine starts after the clunk and climbs as the cell
                // charges the gun.
                let progress = ((t - 0.08) / (whole - 0.08)).clamp(0.0, 1.0);
                let rising =
                    whine.sine(380.0 + 1500.0 * progress, rate) * (PI * progress).sin() * 0.45;
                (knock + rising) * PICK_UP_LEVEL
            }
            // end snippet: pickup-sample
            Kind::Charge {
                wave,
                flutter,
                high,
            } => {
                let progress = t / whole;
                let buzz = wave.saw(180.0 + 900.0 * progress * progress, rate);
                let gate = 0.55 + 0.45 * flutter.sine(18.0 + 70.0 * progress, rate);
                let sparks = if noise.unit() < 900.0 * progress / rate {
                    noise.sample()
                } else {
                    0.0
                };
                let swell = (0.2 + 0.8 * progress) * (t / 0.01).min(1.0);
                (high.process(buzz) * gate * 0.7 + sparks) * swell * CHARGE_LEVEL
            }
            Kind::Bolt { wave, high } => {
                let snap = high.process(noise.sample()) * attack_decay(t, 0.0005, 0.025);
                let arc = wave.saw(95.0, rate) * noise.unit() * attack_decay(t, 0.002, 0.05);
                (0.7 * snap + 0.5 * arc) * BOLT_LEVEL
            }
            Kind::Burst { thump, wet, wobble } => {
                let deep =
                    thump.sine(90.0 - 55.0 * (t / whole), rate) * attack_decay(t, 0.003, 0.16);
                let slosh = 0.6 + 0.4 * wobble.sine(23.0, rate);
                let splash = wet.process(noise.sample()) * slosh * attack_decay(t, 0.004, 0.12);
                (0.7 * deep + 0.9 * splash) * BURST_LEVEL
            }
            Kind::Squelch { pitch, wave, wet } => {
                let fall = (1.0 - t / whole).max(0.0);
                let note = wave.sine((90.0 + 420.0 * fall * fall) * *pitch, rate);
                let slime = wet.process(noise.sample());
                (note * (0.5 + slime * 1.5).clamp(-1.0, 1.0) + 0.4 * slime)
                    * attack_decay(t, 0.003, 0.08)
                    * SQUELCH_LEVEL
            }
            Kind::Whoosh { low, high } => {
                let air = high.process(low.process(noise.sample()));
                air * (PI * t / whole).sin() * WHOOSH_LEVEL
            }
            Kind::Plastic { pitch, wave } => {
                let knock = wave.sine(1750.0 * *pitch, rate) * attack_decay(t, 0.0005, 0.008);
                (knock + 0.4 * noise.sample() * attack_decay(t, 0.0005, 0.002)) * PLASTIC_LEVEL
            }
            Kind::Snap { high, shimmer } => {
                let crack = high.process(noise.sample()) * attack_decay(t, 0.0005, 0.006);
                let glow = shimmer[0].sine(2300.0, rate) + shimmer[1].sine(3480.0, rate);
                (crack + 0.2 * glow * attack_decay(t, 0.03, 0.15)) * SNAP_LEVEL
            }
            Kind::Ring { tones } => {
                let notes = tones[0].sine(3150.0, rate) + tones[1].sine(3162.0, rate);
                let envelope = (t / 0.3).min(1.0) * ((whole - t) / 1.2).clamp(0.0, 1.0);
                0.5 * notes * envelope * RING_LEVEL
            }
            Kind::Tone {
                frequency,
                amplitude,
                wave,
            } => wave.sine(*frequency, rate) * *amplitude,
        };
        value * tail
    }
}

// snippet: hum
/// The drone of the machines that still run: mains frequency and overtones,
/// swelling and drifting very slowly.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hum {
    partials: [Oscillator; 4],
    swell: Oscillator,
    drift: Oscillator,
}

impl Hum {
    pub fn sample(&mut self, rate: f32) -> f32 {
        let drift = 1.0 + 0.004 * self.drift.sine(0.07, rate);
        let swell = 1.0 + 0.2 * self.swell.sine(0.11, rate);
        let parts = [(50.0, 1.0), (100.0, 0.6), (150.0, 0.3), (200.0, 0.15)];
        let sum: f32 = self
            .partials
            .iter_mut()
            .zip(parts)
            .map(|(wave, (frequency, strength))| wave.sine(frequency * drift, rate) * strength)
            .sum();
        sum * swell
    }
}
// end snippet: hum

// snippet: buzz
/// A failing lamp: a harsh 100 Hz saw with its bottom cut away.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuzzTone {
    wave: Oscillator,
    high: HighPass,
}

impl BuzzTone {
    pub fn new(rate: f32) -> Self {
        Self {
            wave: Oscillator::default(),
            high: HighPass::new(300.0, rate),
        }
    }

    pub fn sample(&mut self, rate: f32) -> f32 {
        self.high.process(self.wave.saw(100.0, rate))
    }
}
// end snippet: buzz

// snippet: breath
/// Breathing inside the helmet: filtered noise that swells as the player
/// breathes in, again as they breathe out, and rests in between.
#[derive(Clone, Copy, Debug)]
pub struct Breath {
    noise: Noise,
    /// Place in one breath, 0 to 1.
    phase: f32,
    inhale: LowPass,
    exhale: LowPass,
    high: HighPass,
}

impl Breath {
    pub fn new(rate: f32) -> Self {
        Self {
            noise: Noise::new(0x00b2_ea74),
            phase: 0.0,
            inhale: LowPass::new(1800.0, rate),
            exhale: LowPass::new(900.0, rate),
            high: HighPass::new(250.0, rate),
        }
    }

    /// Starts again with a breath in.
    pub fn restart(&mut self) {
        self.phase = 0.0;
    }

    pub fn sample(&mut self, period_seconds: f32, rate: f32) -> f32 {
        let phase = self.phase;
        self.phase = (self.phase + 1.0 / (period_seconds.max(0.5) * rate)).fract();
        let noise = self.high.process(self.noise.sample());
        let (inhale, exhale) = (self.inhale.process(noise), self.exhale.process(noise));
        // 0 to 0.4 of the cycle is in, 0.5 to 0.9 is out.
        if phase < 0.4 {
            inhale * (PI * phase / 0.4).sin().powi(2)
        } else if (0.5..0.9).contains(&phase) {
            exhale * (PI * (phase - 0.5) / 0.4).sin().powi(2) * 1.3
        } else {
            0.0
        }
    }
}
// end snippet: breath

// snippet: roar-synth
/// The station coming apart: noise with everything but the deepest part taken
/// out, over a shudder at 38 Hz.
#[derive(Clone, Copy, Debug)]
pub struct Roar {
    noise: Noise,
    low: [LowPass; 2],
    shudder: Oscillator,
}

impl Roar {
    pub fn new(rate: f32) -> Self {
        Self {
            noise: Noise::new(0x0000_7a4d),
            low: [LowPass::new(160.0, rate); 2],
            shudder: Oscillator::default(),
        }
    }

    pub fn sample(&mut self, rate: f32) -> f32 {
        let first = self.low[0].process(self.noise.sample());
        let deep = self.low[1].process(first) * 5.0;
        (deep + 0.35 * self.shudder.sine(38.0, rate)).clamp(-1.0, 1.0)
    }
}
// end snippet: roar-synth

// snippet: patter
/// Many small feet on metal: short clicks in a quick, uneven run, quicker
/// when the worm is after something.
#[derive(Clone, Copy, Debug)]
pub struct Patter {
    noise: Noise,
    high: HighPass,
    /// Seconds since the last foot, and seconds to the next.
    since: f32,
    wait: f32,
    weight: f32,
}

impl Patter {
    pub fn new(seed: u32, rate: f32) -> Self {
        Self {
            noise: Noise::new(seed),
            high: HighPass::new(1400.0, rate),
            since: 0.0,
            wait: 0.0,
            weight: 1.0,
        }
    }

    pub fn sample(&mut self, chasing: bool, rate: f32) -> f32 {
        self.since += 1.0 / rate;
        if self.since >= self.wait {
            self.since = 0.0;
            let feet = if chasing { 30.0 } else { 13.0 };
            self.wait = (0.6 + 0.8 * self.noise.unit()) / feet;
            self.weight = 0.4 + 0.6 * self.noise.unit();
        }
        let click = self.high.process(self.noise.sample());
        click * attack_decay(self.since, 0.0005, 0.004) * self.weight
    }
}
// end snippet: patter

// snippet: motor-hum
/// A blob hums like a small electric motor: a low saw with its harsh top
/// taken off, higher when it is after something.
#[derive(Clone, Copy, Debug)]
pub struct Motor {
    wave: Oscillator,
    second: Oscillator,
    wobble: Oscillator,
    low: LowPass,
}

impl Motor {
    pub fn new(rate: f32) -> Self {
        Self {
            wave: Oscillator::default(),
            second: Oscillator::default(),
            wobble: Oscillator::default(),
            low: LowPass::new(900.0, rate),
        }
    }

    pub fn sample(&mut self, chasing: bool, rate: f32) -> f32 {
        let base = if chasing { 68.0 } else { 52.0 };
        let note = base * (1.0 + 0.02 * self.wobble.sine(5.0, rate));
        let saw = self.wave.saw(note, rate) + 0.5 * self.second.saw(note * 2.01, rate);
        self.low.process(saw)
    }
}
// end snippet: motor-hum
