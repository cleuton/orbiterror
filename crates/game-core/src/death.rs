//! The end of the astronaut: a flash, burns, and red closing in.

use crate::timestep::STEP_SECONDS;

/// From the blow to the end message.
pub const DEATH_SECONDS: f32 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathCause {
    Worm,
    Blob,
}

/// What the dying astronaut sees. The picture is made of these numbers alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeathLook {
    pub flash: [f32; 3],
    /// 1 on the tick of death, 0 after 0.15 s.
    pub flash_strength: f32,
    /// How much of the visor is burnt, 0 to 1.
    pub burn: f32,
    /// Radius of the middle that is still clear, in half diagonals.
    pub clear: f32,
}

// snippet: death-look
/// The look, `ticks` after the death.
pub fn look(cause: DeathCause, ticks: u32) -> DeathLook {
    let seconds = ticks as f32 * STEP_SECONDS as f32;
    let share = |from: f32, to: f32| ((seconds - from) / (to - from)).clamp(0.0, 1.0);
    DeathLook {
        flash: match cause {
            // Orange-white from a burst, green-white from a bolt.
            DeathCause::Worm => [1.0, 0.82, 0.55],
            DeathCause::Blob => [0.75, 1.0, 0.72],
        },
        flash_strength: 1.0 - share(0.0, 0.15),
        burn: share(0.1, 1.8),
        clear: 1.2 * (1.0 - share(0.3, DEATH_SECONDS)),
    }
}
// end snippet: death-look

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_then_burns_then_all_red() {
        for cause in [DeathCause::Worm, DeathCause::Blob] {
            let first = look(cause, 0);
            assert_eq!(
                (first.flash_strength, first.burn, first.clear),
                (1.0, 0.0, 1.2)
            );
            assert_eq!(look(cause, 9).flash_strength, 0.0);
            let mut before = first;
            for tick in 1..=150 {
                let now = look(cause, tick);
                assert!(now.burn >= before.burn && now.clear <= before.clear);
                before = now;
            }
            assert_eq!((before.burn, before.clear), (1.0, 0.0));
        }
        assert_ne!(
            look(DeathCause::Worm, 0).flash,
            look(DeathCause::Blob, 0).flash
        );
    }
}
