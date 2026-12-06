//! The short crooked ray a blob spits.

use glam::{Vec2, Vec3};

use crate::hit::cast;
use crate::maze::Maze;
use crate::rng::Rng;

use super::{PLAYER_BODY_HEIGHT, PLAYER_BODY_RADIUS};

/// The warning before a bolt: 0.5 s, in ticks.
pub const TELEGRAPH: u64 = 30;
/// The shortest time between two bolts of one blob.
pub const COOLDOWN: u64 = 90;
/// How long a bolt is seen, in ticks.
pub const LASTS: u32 = 6;
/// The longest bolt, one tile, in metres.
pub const LENGTH: f32 = 2.0;
/// The most a bolt misses its aim by, in degrees.
pub const SPREAD_DEGREES: f32 = 15.0;
/// Corners of the drawn line, the ends included.
pub const POINTS: usize = 8;
/// The most the drawn line leaves the straight one, in metres.
const JAG: f32 = 0.07;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bolt {
    pub start: Vec3,
    pub end: Vec3,
    /// Ticks since it was fired.
    pub age: u32,
    /// The jagged line that is drawn.
    pub points: [Vec3; POINTS],
}

impl Bolt {
    // snippet: bolt-fire
    /// A bolt from `start` toward `aim`, a little off, and cut at the first
    /// solid face.
    pub fn fire(maze: &Maze, start: Vec3, aim: Vec3, rng: &mut Rng) -> Self {
        let straight = (aim - start).try_normalize().unwrap_or(Vec3::NEG_Y);
        // Two directions across the aim, to push it off course with.
        let side = straight.any_orthonormal_vector();
        let other = straight.cross(side);
        let off = rng.range_f32(0.0, SPREAD_DEGREES).to_radians();
        let around = rng.range_f32(0.0, std::f32::consts::TAU);
        let way = straight * off.cos() + (side * around.cos() + other * around.sin()) * off.sin();
        let length = LENGTH.min(cast(maze, start, way).distance);
        let end = start + way * length;
        let mut points = [start; POINTS];
        for (i, point) in points.iter_mut().enumerate() {
            *point = start.lerp(end, i as f32 / (POINTS - 1) as f32);
            if i > 0 && i < POINTS - 1 {
                *point += side * rng.range_f32(-JAG, JAG) + other * rng.range_f32(-JAG, JAG);
            }
        }
        Self {
            start,
            end,
            age: 0,
            points,
        }
    }
    // end snippet: bolt-fire

    // snippet: bolt-hit
    /// Whether the bolt passes through the body of a player at `player`.
    pub fn hits(&self, player: Vec2) -> bool {
        distance_to_player(self.start, self.end, player) < PLAYER_BODY_RADIUS
    }
    // end snippet: bolt-hit
}

/// The distance between the line from `a` to `b` and the upright line through
/// the middle of a player at `player`.
pub fn distance_to_player(a: Vec3, b: Vec3, player: Vec2) -> f32 {
    let foot = Vec3::new(player.x, 0.0, player.y);
    segment_distance(a, b, foot, foot + Vec3::Y * PLAYER_BODY_HEIGHT)
}

/// The shortest distance between two segments, each of which may be a point.
fn segment_distance(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> f32 {
    let (u, v, w) = (a1 - a0, b1 - b0, a0 - b0);
    let (uu, uv, vv) = (u.length_squared(), u.dot(v), v.length_squared());
    let (uw, vw) = (u.dot(w), v.dot(w));
    // Where along each segment the nearest points lie, from 0 to 1.
    let denominator = uu * vv - uv * uv;
    let mut s = if denominator > 1e-9 {
        ((uv * vw - vv * uw) / denominator).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let t = if vv > 1e-9 {
        ((uv * s + vw) / vv).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // With `t` clamped, the best point on the first segment may have moved.
    if uu > 1e-9 {
        s = ((uv * t - uw) / uu).clamp(0.0, 1.0);
    }
    (w + u * s - v * t).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distances() {
        let y = Vec3::Y;
        let x = Vec3::X;
        let z = Vec3::Z;
        // Crossing at a distance of 1.
        let d = segment_distance(-x, x, z - y, z + y);
        assert!((d - 1.0).abs() < 1e-6, "{d}");
        // Past the end of one.
        let d = segment_distance(Vec3::ZERO, x, x * 3.0, x * 3.0 + y);
        assert!((d - 2.0).abs() < 1e-6, "{d}");
        // A point and a segment, and parallel segments.
        assert!((segment_distance(x, x, Vec3::ZERO, y) - 1.0).abs() < 1e-6);
        assert!((segment_distance(Vec3::ZERO, y, z, z + y) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_body_is_as_thick_as_it_says() {
        let player = Vec2::new(4.0, 4.0);
        let bolt = |off: f32| Bolt {
            start: Vec3::new(3.0, 1.0, 4.0 + off),
            end: Vec3::new(5.0, 1.0, 4.0 + off),
            age: 0,
            points: [Vec3::ZERO; POINTS],
        };
        assert!(bolt(0.29).hits(player));
        assert!(!bolt(0.31).hits(player));
    }
}
