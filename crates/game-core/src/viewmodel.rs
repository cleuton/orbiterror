//! Where the hand and the gun are held, relative to the eye.
//!
//! Everything here is in camera space: x to the right, y up, z ahead, in
//! metres. The picture of the hand never enters the world, so it can never go
//! into a wall.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::camera::Camera;
use crate::gun::RECOIL_TICKS;
use crate::hit::cast;
use crate::maze::Maze;
use crate::sound::FOOTSTEP_STRIDE;

/// The front of the gun, at rest.
pub const EMITTER: Vec3 = Vec3::new(0.15, -0.060, 0.64);
/// The middle of the grip, at rest. The recoil turns the gun around it.
pub const GRIP: Vec3 = Vec3::new(0.208, -0.159, 0.474);

/// How far the hand swings sideways and rises with each step.
const BOB_SIDE: f32 = 0.012;
const BOB_UP: f32 = 0.010;
/// A very slow movement as of breathing, and its period in ticks.
const SWAY: f32 = 0.003;
const SWAY_TICKS: u64 = 240;
/// The kick of a shot: back, up and nose up.
const KICK_BACK: f32 = 0.06;
const KICK_UP: f32 = 0.018;
const KICK_PITCH: f32 = 0.22;

/// How far the hand and gun are from their rest place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub offset: Vec3,
    /// Nose up, in radians.
    pub pitch: f32,
}

// snippet: pose
/// The pose at a tick, after `walk_phase` metres of walking, this long after
/// the last shot.
pub fn pose(tick: u64, walk_phase: f32, since_shot: Option<u32>) -> Pose {
    // One swing for each footstep: the hand is lowest when a boot lands.
    let step = (PI * walk_phase / FOOTSTEP_STRIDE).sin();
    let breath = (TAU * (tick % SWAY_TICKS) as f32 / SWAY_TICKS as f32).sin();
    // 1 on the tick of the shot, falling to 0 after 0.15 s.
    let kick = since_shot
        .filter(|&ticks| ticks < RECOIL_TICKS)
        .map_or(0.0, |ticks| {
            (1.0 - ticks as f32 / RECOIL_TICKS as f32).powi(2)
        });
    Pose {
        offset: Vec3::new(
            BOB_SIDE * step,
            BOB_UP * step.abs() + SWAY * breath + KICK_UP * kick,
            -KICK_BACK * kick,
        ),
        pitch: KICK_PITCH * kick,
    }
}
// end snippet: pose

/// Where the front of the gun is in camera space. The shader moves its shapes
/// the same way.
pub fn emitter(pose: &Pose) -> Vec3 {
    let from_grip = EMITTER - GRIP;
    let (sin, cos) = pose.pitch.sin_cos();
    let turned = Vec3::new(
        from_grip.x,
        from_grip.y * cos + from_grip.z * sin,
        from_grip.z * cos - from_grip.y * sin,
    );
    GRIP + turned + pose.offset
}

// snippet: emitter-world
/// The front of the gun as a point of the world, for the flash and the beam.
/// The player can stand closer to a wall than the gun is long, so the point is
/// pulled back to stay in front of whatever is there.
pub fn emitter_in_world(maze: &Maze, camera: &Camera, pose: &Pose) -> Vec3 {
    let target = camera.to_world(emitter(pose));
    let way = target - camera.eye;
    let length = way.length();
    let direction = way / length;
    let free = cast(maze, camera.eye, direction).distance - 0.02;
    camera.eye + direction * length.min(free)
}
// end snippet: emitter-world

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breaking::Breaking;
    use crate::maze::{MazeSize, Tile, TILE_SIZE};
    use crate::player::Player;

    #[test]
    fn at_rest_when_standing_at_the_start() {
        assert_eq!(pose(0, 0.0, None), Pose::default());
        assert!(emitter(&Pose::default()).distance(EMITTER) < 1e-6);
    }

    #[test]
    fn lowest_at_each_footstep_and_to_each_side_in_turn() {
        for step in 0..4 {
            let landing = pose(0, step as f32 * FOOTSTEP_STRIDE, None);
            assert!(landing.offset.y.abs() < 1e-5);
            let between = pose(0, (step as f32 + 0.5) * FOOTSTEP_STRIDE, None);
            assert!((between.offset.y - BOB_UP).abs() < 1e-5);
            let side = if step % 2 == 0 { BOB_SIDE } else { -BOB_SIDE };
            assert!((between.offset.x - side).abs() < 1e-5);
        }
    }

    #[test]
    fn standing_still_only_breathes_slowly() {
        for tick in 0..480 {
            let now = pose(tick, 3.7, None);
            let next = pose(tick + 1, 3.7, None);
            assert!(now.offset.distance(next.offset) < 1e-4);
            assert_eq!(now.pitch, 0.0);
        }
    }

    #[test]
    fn the_recoil_is_over_in_nine_ticks() {
        let kicked = pose(0, 0.0, Some(0));
        assert!(kicked.offset.z < -0.05 && kicked.pitch > 0.2);
        assert!(emitter(&kicked).y > EMITTER.y);
        let mut last = kicked.pitch;
        for since in 1..RECOIL_TICKS {
            let now = pose(0, 0.0, Some(since)).pitch;
            assert!(now < last);
            last = now;
        }
        assert_eq!(pose(0, 0.0, Some(RECOIL_TICKS)), Pose::default());
    }

    #[test]
    fn pressed_against_a_wall_the_front_of_the_gun_stays_in_the_corridor() {
        let maze = Maze::generate(42, MazeSize::default());
        let mut player = Player::at_start(&maze);
        // West of the start is the outer wall.
        player.position.x = TILE_SIZE + 0.3;
        player.yaw = std::f32::consts::PI;
        let camera = Camera::new(&player, player.position, &Breaking::calm(0.0));
        assert!(camera.to_world(EMITTER).x < TILE_SIZE);
        let point = emitter_in_world(&maze, &camera, &Pose::default());
        let tile = (point.x / TILE_SIZE, point.z / TILE_SIZE);
        assert_eq!(maze.tile(tile.0 as i32, tile.1 as i32), Tile::Floor);
        assert!(point.x >= TILE_SIZE);
    }
}
