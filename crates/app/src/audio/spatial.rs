//! Where a sound comes from: which ear, how far, behind how many walls.

use std::f32::consts::FRAC_PI_4;

use game_core::{Vec2, HEARING_RANGE};

use super::levels::{MAX_WALLS, MIN_CUTOFF, REFERENCE_DISTANCE, WALL_CUTOFF, WALL_GAIN};
use super::Listener;

// snippet: pan
/// Left and right gains for `side`, from -1 (all left) to 1 (all right). The
/// two squares always add to one, so the power stays the same as a sound moves.
pub fn equal_power(side: f32) -> [f32; 2] {
    let angle = (side.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    [angle.cos(), angle.sin()]
}

/// How far to the right of the listener a source is: the sine of the angle
/// between where the player faces and where the source is.
pub fn side(listener: Listener, source: Vec2) -> f32 {
    let to_source = source - listener.position;
    let distance = to_source.length();
    if distance < 0.1 {
        return 0.0;
    }
    let right = Vec2::new(-listener.heading.y, listener.heading.x);
    right.dot(to_source) / distance
}
// end snippet: pan

// snippet: attenuation
/// Half as loud at twice the distance, and fading to nothing at the edge of
/// the hearing range so that sources do not pop in and out.
pub fn distance_gain(metres: f32) -> f32 {
    if metres >= HEARING_RANGE {
        return 0.0;
    }
    let inverse = REFERENCE_DISTANCE / metres.max(REFERENCE_DISTANCE);
    inverse * (1.0 - (metres / HEARING_RANGE).powi(4))
}
// end snippet: attenuation

// snippet: occlusion-gain
/// What walls do to a sound: a lower level, and for the low-pass filter a
/// lower cut-off (`None` with no wall in the way).
pub fn occlusion(walls: u32) -> (f32, Option<f32>) {
    let walls = walls.min(MAX_WALLS);
    if walls == 0 {
        return (1.0, None);
    }
    let cutoff = WALL_CUTOFF * 0.5f32.powi(walls as i32);
    (WALL_GAIN.powi(walls as i32), Some(cutoff.max(MIN_CUTOFF)))
}
// end snippet: occlusion-gain

// snippet: gains
/// Left and right gains of a source at `position` behind `walls` walls.
pub fn gains(listener: Listener, position: Vec2, walls: u32) -> [f32; 2] {
    let level = distance_gain(position.distance(listener.position)) * occlusion(walls).0;
    equal_power(side(listener, position)).map(|g| g * level)
}
// end snippet: gains

#[cfg(test)]
mod tests {
    use super::*;

    // Facing east: south (+Y) is on the right.
    const EAR: Listener = Listener {
        position: Vec2::ZERO,
        heading: Vec2::X,
    };

    #[test]
    fn ahead_and_behind_are_centred_and_the_sides_are_one_ear() {
        for ahead in [Vec2::new(5.0, 0.0), Vec2::new(-5.0, 0.0)] {
            let [left, right] = gains(EAR, ahead, 0);
            assert!((left - right).abs() < 1e-6 && left > 0.0);
        }
        let [left, right] = gains(EAR, Vec2::new(0.0, -5.0), 0);
        assert!(left > 0.1 && right.abs() < 1e-6);
        let [left, right] = gains(EAR, Vec2::new(0.0, 5.0), 0);
        assert!(right > 0.1 && left.abs() < 1e-6);
    }

    #[test]
    fn power_stays_the_same_across_the_pan() {
        for i in -10..=10 {
            let [l, r] = equal_power(i as f32 / 10.0);
            assert!((l * l + r * r - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn farther_is_quieter_and_beyond_range_silent() {
        let mut previous = distance_gain(0.0);
        assert_eq!(previous, 1.0 - 0.0);
        for metres in 3..24 {
            let now = distance_gain(metres as f32);
            assert!(now < previous);
            previous = now;
        }
        assert_eq!(distance_gain(24.0), 0.0);
        assert_eq!(distance_gain(1000.0), 0.0);
    }

    #[test]
    fn every_wall_muffles_more_up_to_a_limit() {
        assert_eq!(occlusion(0), (1.0, None));
        assert_eq!(occlusion(1), (0.5, Some(3000.0)));
        assert_eq!(occlusion(2), (0.25, Some(1500.0)));
        assert_eq!(occlusion(3), (0.125, Some(750.0)));
        assert_eq!(occlusion(9), occlusion(3));
    }

    #[test]
    fn a_source_on_top_of_the_listener_is_centred() {
        let [left, right] = gains(EAR, Vec2::ZERO, 0);
        assert!(left.is_finite() && (left - right).abs() < 1e-6);
    }
}
