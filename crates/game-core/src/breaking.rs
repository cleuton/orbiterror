//! How the station comes apart: in the last minute of the countdown, and then
//! in the few seconds after it.
//!
//! Only numbers are decided here. Moving the camera and tinting the picture
//! are the job of the program that draws.

use crate::game::DESTRUCTION_SECONDS;
use crate::sound::CREAK_SECONDS;

// snippet: breaking-constants
/// The station starts to give way this long before the end, in seconds.
pub const LAST_SECONDS: f32 = 60.0;
/// Camera shake when the countdown reaches zero, as a part of the strongest
/// shake of the break-up.
pub const SHAKE_PEAK: f32 = 0.35;
/// Strength of the heat glow at the edges when the countdown reaches zero.
pub const GLOW_PEAK: f32 = 0.45;
/// Quiet time between two creaks at the very end, in seconds.
pub const LAST_CREAK_SECONDS: (f32, f32) = (2.0, 6.0);
// end snippet: breaking-constants

// snippet: breaking-curves
/// From 0, a minute or more before the end, to 1 at the end. It is squared:
/// the change is hardly felt at first and quick near zero.
fn rise(seconds_left: f32) -> f32 {
    ((LAST_SECONDS - seconds_left) / LAST_SECONDS)
        .clamp(0.0, 1.0)
        .powi(2)
}

/// Camera shake with this much time left.
pub fn shake_for(seconds_left: f32) -> f32 {
    SHAKE_PEAK * rise(seconds_left)
}

/// Heat glow with this much time left.
pub fn glow_for(seconds_left: f32) -> f32 {
    GLOW_PEAK * rise(seconds_left)
}

/// Camera shake this long after the countdown ended. It starts where the last
/// minute stopped and grows to the full strength.
pub fn break_up_shake(seconds: f32) -> f32 {
    let progress = (seconds / DESTRUCTION_SECONDS).clamp(0.0, 1.0);
    SHAKE_PEAK + (1.0 - SHAKE_PEAK) * progress.powi(2)
}

/// Heat glow after the countdown ended. It leaves together with the picture,
/// in the last second, so that the screen ends black.
pub fn break_up_glow(seconds: f32) -> f32 {
    let t = (seconds - (DESTRUCTION_SECONDS - 1.0)).clamp(0.0, 1.0);
    GLOW_PEAK * (1.0 - t * t * (3.0 - 2.0 * t))
}
// end snippet: breaking-curves

// snippet: creak-range
/// Shortest and longest wait between two creaks with this much time left.
pub fn creak_range(seconds_left: f32) -> (f32, f32) {
    if seconds_left >= LAST_SECONDS {
        return CREAK_SECONDS;
    }
    let k = (seconds_left / LAST_SECONDS).max(0.0);
    let towards = |last: f32, normal: f32| last + (normal - last) * k;
    (
        towards(LAST_CREAK_SECONDS.0, CREAK_SECONDS.0),
        towards(LAST_CREAK_SECONDS.1, CREAK_SECONDS.1),
    )
}
// end snippet: creak-range

// snippet: breaking-state
/// How the station is breaking up at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breaking {
    /// Camera shake, from 0 to 1 (the strongest moment of the break-up).
    pub shake: f32,
    /// Heat glow, from 0 to 1 (the opacity at the corners of the picture).
    pub glow: f32,
    /// Seconds of simulation so far. The shaking is drawn from this clock, so
    /// the same moment always looks the same.
    pub clock: f64,
}
// end snippet: breaking-state

impl Breaking {
    pub fn calm(clock: f64) -> Self {
        Self {
            shake: 0.0,
            glow: 0.0,
            clock,
        }
    }

    pub fn counting_down(seconds_left: f32, clock: f64) -> Self {
        Self {
            shake: shake_for(seconds_left),
            glow: glow_for(seconds_left),
            clock,
        }
    }

    pub fn broken(seconds: f32, clock: f64) -> Self {
        Self {
            shake: break_up_shake(seconds),
            glow: break_up_glow(seconds),
            clock,
        }
    }
}
