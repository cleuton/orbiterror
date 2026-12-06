//! Where the picture is seen from. The renderer draws with this camera and a
//! shot flies along it, so what is under the crosshair is what gets hit.

use glam::Vec3;

use crate::breaking::Breaking;
use crate::player::Player;

// snippet: camera
/// The eye and three unit vectors, at right angles to each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

impl Camera {
    /// A point given relative to the camera (x to the right, y up, z ahead),
    /// as a point of the world.
    pub fn to_world(&self, local: Vec3) -> Vec3 {
        self.eye + self.right * local.x + self.up * local.y + self.forward * local.z
    }
}
// end snippet: camera

/// The picture shakes up to this far while the station breaks up, in radians
/// and metres. Small on purpose: a lot of shake makes people sick.
const SHAKE_ANGLE: f32 = 0.05;
const SHAKE_SHIFT: f32 = 0.04;
/// How far the horizon tips at the strongest shake, in radians.
const ROLL_ANGLE: f32 = 0.012;

impl Camera {
    // snippet: camera-shake
    /// The camera of `player`, drawn at `position` on the floor plan.
    ///
    /// The station shakes it: gently in the last minute, then more and more
    /// while it breaks up. Only the picture and the aim move; the player and
    /// the walls they bump into stay where they are.
    pub fn new(player: &Player, position: glam::Vec2, breaking: &Breaking) -> Self {
        let mut forward = player.view_direction();
        let mut right = Vec3::new(-player.yaw.sin(), 0.0, player.yaw.cos());
        let mut up = right.cross(forward);
        let mut eye = Player::eye_at(position);
        let strength = breaking.shake;
        if strength > 0.0 {
            // Worked out in f64: a long countdown makes large angles.
            let wobble = |speed: f64, phase: f64| {
                let at = breaking.clock * speed;
                (0.6 * (at + phase).sin() + 0.4 * (at * 1.7 + phase).sin()) as f32
            };
            forward = (forward
                + right * wobble(31.0, 0.0) * SHAKE_ANGLE * strength
                + up * wobble(23.0, 2.0) * SHAKE_ANGLE * strength)
                .normalize();
            // Level, and to the same side as `right` above: with the signs the
            // other way round, `up` points down and the world is upside down.
            right = Vec3::new(-forward.z, 0.0, forward.x).normalize_or(right);
            up = right.cross(forward);
            // A very small roll: tilting the horizon turns stomachs quickly.
            let roll = wobble(19.0, 5.0) * ROLL_ANGLE * strength;
            (right, up) = (
                right * roll.cos() + up * roll.sin(),
                up * roll.cos() - right * roll.sin(),
            );
            eye += Vec3::new(wobble(37.0, 1.0), wobble(29.0, 4.0), wobble(41.0, 3.0))
                * SHAKE_SHIFT
                * strength;
        }
        Self {
            eye,
            forward,
            right,
            up,
        }
    }
    // end snippet: camera-shake
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maze::{Maze, MazeSize};

    fn player() -> Player {
        let mut player = Player::at_start(&Maze::generate(42, MazeSize::default()));
        player.pitch = 0.3;
        player
    }

    #[test]
    fn a_calm_camera_looks_where_the_player_looks() {
        let player = player();
        let camera = Camera::new(&player, player.position, &Breaking::calm(12.5));
        assert_eq!(camera.forward, player.view_direction());
        assert_eq!(camera.eye, Player::eye_at(player.position));
        assert!(camera.up.y > 0.0);
        assert!(camera.right.cross(camera.forward).distance(camera.up) < 1e-6);
        let ahead = camera.to_world(Vec3::new(0.0, 0.0, 2.0));
        assert!(ahead.distance(camera.eye + camera.forward * 2.0) < 1e-6);
    }

    /// Shaking tilts the view a little. It must never turn it over.
    #[test]
    fn shaking_never_turns_the_view_over_or_moves_the_player() {
        let player = player();
        let before = player.clone();
        let calm = Camera::new(&player, player.position, &Breaking::calm(0.0));
        for tick in 0..2000u32 {
            let breaking = Breaking::broken(tick as f32 / 500.0, f64::from(tick) / 60.0);
            let camera = Camera::new(&player, player.position, &breaking);
            assert!(camera.up.dot(calm.up) > 0.98, "tick {tick}");
            assert!(camera.right.dot(calm.right) > 0.98, "tick {tick}");
            assert!(camera.eye.distance(calm.eye) < 0.08);
        }
        assert_eq!(player, before);
    }
}
