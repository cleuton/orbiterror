//! The building blocks every synthesised sound is made of.

use std::f32::consts::TAU;

// snippet: noise
/// White noise: every sample a new random number. A small generator of our
/// own, cheap enough to call for every sample.
#[derive(Clone, Copy, Debug)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        // Zero would repeat for ever.
        Self(seed | 1)
    }

    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        // Xorshift: three shifts scramble the bits.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    /// -1 to 1.
    pub fn sample(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}
// end snippet: noise

// snippet: oscillator
/// A wave that repeats. `phase` is the place inside one cycle, from 0 to 1;
/// each sample moves it on by `frequency / sample_rate`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Oscillator {
    phase: f32,
}

impl Oscillator {
    fn advance(&mut self, frequency: f32, rate: f32) -> f32 {
        let now = self.phase;
        self.phase = (self.phase + frequency / rate).fract();
        now
    }

    /// A pure tone.
    pub fn sine(&mut self, frequency: f32, rate: f32) -> f32 {
        (self.advance(frequency, rate) * TAU).sin()
    }

    /// A ramp that jumps back: bright and buzzing, full of overtones.
    pub fn saw(&mut self, frequency: f32, rate: f32) -> f32 {
        self.advance(frequency, rate) * 2.0 - 1.0
    }
}
// end snippet: oscillator

// snippet: envelope
/// How loud a struck thing is `t` seconds after the blow: it rises for
/// `attack` seconds and then dies away, falling to 37% every `decay` seconds.
pub fn attack_decay(t: f32, attack: f32, decay: f32) -> f32 {
    if t < attack {
        t / attack
    } else {
        (-(t - attack) / decay).exp()
    }
}
// end snippet: envelope

// snippet: filters
/// One-pole low-pass: each output moves only part of the way to the input, so
/// quick wiggles are smoothed away and slow ones pass.
#[derive(Clone, Copy, Debug, Default)]
pub struct LowPass {
    step: f32,
    value: f32,
}

impl LowPass {
    pub fn new(cutoff: f32, rate: f32) -> Self {
        Self {
            step: 1.0 - (-TAU * cutoff / rate).exp(),
            value: 0.0,
        }
    }

    /// Moves the cut-off, keeping what the filter holds.
    pub fn set_cutoff(&mut self, cutoff: f32, rate: f32) {
        self.step = 1.0 - (-TAU * cutoff / rate).exp();
    }

    /// Carries on from where another filter was.
    pub fn adopt(&mut self, other: LowPass) {
        self.value = other.value;
    }

    pub fn process(&mut self, input: f32) -> f32 {
        self.value += self.step * (input - self.value);
        // Numbers very close to zero are slow to compute with.
        if self.value.abs() < 1e-20 {
            self.value = 0.0;
        }
        self.value
    }
}

/// High-pass: what the low-pass takes out is what is left.
#[derive(Clone, Copy, Debug, Default)]
pub struct HighPass(LowPass);

impl HighPass {
    pub fn new(cutoff: f32, rate: f32) -> Self {
        Self(LowPass::new(cutoff, rate))
    }

    pub fn process(&mut self, input: f32) -> f32 {
        input - self.0.process(input)
    }
}
// end snippet: filters

// snippet: fade
/// A level that moves to its target at a steady speed, so that nothing starts
/// or stops with a jump.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fade {
    value: f32,
    target: f32,
    step: f32,
}

impl Fade {
    pub fn at(value: f32) -> Self {
        Self {
            value,
            target: value,
            step: 0.0,
        }
    }

    /// Goes to `target`; a change of the whole range takes `seconds`.
    pub fn to(&mut self, target: f32, seconds: f32, rate: f32) {
        self.target = target;
        self.step = 1.0 / (seconds * rate).max(1.0);
    }

    pub fn tick(&mut self) -> f32 {
        if self.value < self.target {
            self.value = (self.value + self.step).min(self.target);
        } else {
            self.value = (self.value - self.step).max(self.target);
        }
        self.value
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn target(&self) -> f32 {
        self.target
    }
}
// end snippet: fade

/// The share of the way a smoothed level covers in one sample.
pub fn smoothing(seconds: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds * rate)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    #[test]
    fn a_sine_crosses_zero_twice_per_cycle() {
        let mut oscillator = Oscillator::default();
        let wave: Vec<f32> = (0..48_000).map(|_| oscillator.sine(100.0, RATE)).collect();
        let crossings = wave
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        assert!((199..=201).contains(&crossings), "{crossings}");
        let mut saw = Oscillator::default();
        assert!((0..1000).all(|_| (-1.0..=1.0).contains(&saw.saw(440.0, RATE))));
    }

    #[test]
    fn noise_fills_the_range_and_averages_zero() {
        let mut noise = Noise::new(5);
        let all: Vec<f32> = (0..48_000).map(|_| noise.sample()).collect();
        assert!(all.iter().all(|x| (-1.0..1.0).contains(x)));
        assert!((all.iter().sum::<f32>() / 48_000.0).abs() < 0.02);
    }

    #[test]
    fn the_envelope_rises_and_dies_away() {
        assert_eq!(attack_decay(0.0, 0.01, 0.1), 0.0);
        assert_eq!(attack_decay(0.01, 0.01, 0.1), 1.0);
        assert!((attack_decay(0.11, 0.01, 0.1) - 0.368).abs() < 0.001);
    }

    #[test]
    fn the_low_pass_takes_more_from_a_high_tone() {
        let level = |frequency: f32| {
            let mut oscillator = Oscillator::default();
            let mut filter = LowPass::new(500.0, RATE);
            (0..48_000)
                .map(|_| filter.process(oscillator.sine(frequency, RATE)).powi(2))
                .sum::<f32>()
        };
        assert!(level(100.0) > 10.0 * level(4000.0));
        let mut high = HighPass::new(500.0, RATE);
        let still = (0..48_000).map(|_| high.process(1.0)).last().unwrap();
        assert!(still.abs() < 1e-3);
    }

    #[test]
    fn a_fade_arrives_in_its_time() {
        let mut fade = Fade::at(0.0);
        fade.to(1.0, 0.01, RATE);
        for _ in 0..479 {
            assert!(fade.tick() < 1.0);
        }
        fade.tick();
        assert!((fade.tick() - 1.0).abs() < 1e-5);
    }
}
