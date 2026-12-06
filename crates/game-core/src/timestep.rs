//! A fixed simulation rate, independent of how fast frames are drawn.

/// Length of one simulation tick.
pub const STEP_SECONDS: f64 = 1.0 / 60.0;
/// Longest frame that is simulated in full. Beyond this the game slows down
/// instead of jumping.
const MAX_FRAME_SECONDS: f64 = 0.25;

#[derive(Clone, Debug, Default)]
pub struct FixedStep {
    /// Time that has passed but has not been simulated yet.
    accumulator: f64,
}

impl FixedStep {
    // snippet: fixed-step
    /// Adds one frame of time. Returns how many ticks to run now, and how far
    /// (0 to 1) the picture should be between the last two ticks.
    pub fn advance(&mut self, frame_seconds: f64) -> (u32, f32) {
        self.accumulator += frame_seconds.clamp(0.0, MAX_FRAME_SECONDS);
        let mut ticks = 0;
        // The tiny margin absorbs rounding when frames match the tick exactly.
        while self.accumulator >= STEP_SECONDS - 1e-9 {
            self.accumulator -= STEP_SECONDS;
            ticks += 1;
        }
        let alpha = (self.accumulator / STEP_SECONDS).clamp(0.0, 1.0);
        (ticks, alpha as f32)
    }
    // end snippet: fixed-step

    /// Forgets leftover time, for example after the window was minimised.
    pub fn reset(&mut self) {
        self.accumulator = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_tick_per_sixtieth() {
        let mut step = FixedStep::default();
        for _ in 0..600 {
            assert_eq!(step.advance(STEP_SECONDS).0, 1);
        }
    }

    #[test]
    fn short_frames_accumulate() {
        let mut step = FixedStep::default();
        let (ticks, alpha) = step.advance(STEP_SECONDS / 2.0);
        assert_eq!(ticks, 0);
        assert!((alpha - 0.5).abs() < 1e-3);
        assert_eq!(step.advance(STEP_SECONDS / 2.0).0, 1);
    }

    #[test]
    fn slow_frame_catches_up() {
        assert_eq!(FixedStep::default().advance(0.2).0, 12);
    }

    #[test]
    fn long_stall_is_capped() {
        assert_eq!(FixedStep::default().advance(10.0).0, 15);
    }

    #[test]
    fn negative_time_is_ignored_and_reset_clears() {
        let mut step = FixedStep::default();
        assert_eq!(step.advance(-1.0), (0, 0.0));
        step.advance(STEP_SECONDS * 0.9);
        step.reset();
        assert_eq!(step.advance(STEP_SECONDS * 0.5).0, 0);
    }
}
