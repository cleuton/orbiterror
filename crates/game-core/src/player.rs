//! The first person player: where they stand, where they look, how they walk.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::collision::move_circle;
use crate::maze::{Maze, DIRECTIONS, TILE_SIZE};

pub const RADIUS: f32 = 0.3;
pub const EYE_HEIGHT: f32 = 1.6;
pub const WALK_SPEED: f32 = 3.0;
pub const RUN_SPEED: f32 = 5.0;
/// Radians turned for one unit of mouse movement.
pub const LOOK_SPEED: f32 = 0.0025;
pub const MAX_PITCH: f32 = 85.0 * PI / 180.0;

/// The lantern sits this far above and to the right of the eye. A light exactly
/// at the eye would hide every shadow behind the thing that casts it.
const LANTERN_OFFSET: f32 = 0.2;
/// Largest angle the beam swings away from the view on one axis, in radians.
const SWAY: f32 = 0.014;
/// Metres walked in one step.
pub const STRIDE: f32 = 0.75;

// snippet: input
/// What the keyboard asks for during one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// From -1 (back) to 1 (forward).
    pub forward: f32,
    /// From -1 (left) to 1 (right).
    pub strafe: f32,
    pub run: bool,
    /// The trigger was pressed. It counts once: one press, one shot.
    pub fire: bool,
    /// The pick-up key was pressed, once.
    pub pick_up: bool,
    /// The throw button was pressed, once.
    pub throw: bool,
    /// The lantern switch was pressed, once.
    pub toggle_lantern: bool,
}
// end snippet: input

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lantern {
    pub position: Vec3,
    /// Unit vector along the middle of the beam.
    pub direction: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// X (east) and Z (south) in metres.
    pub position: Vec2,
    /// Heading in radians: 0 looks east, a quarter turn looks south.
    pub yaw: f32,
    /// Radians above the horizon.
    pub pitch: f32,
    /// Metres walked, which drives the sway of the lantern.
    pub walk_phase: f32,
    /// The helmet lantern. It is part of the game, not only of the picture:
    /// some things in the dark can see it.
    pub lantern_on: bool,
}

impl Player {
    /// Stands in the middle of the start tile, facing an open way.
    pub fn at_start(maze: &Maze) -> Self {
        let start = Maze::START;
        let yaw = DIRECTIONS
            .into_iter()
            .find(|(dx, dy)| {
                !maze
                    .tile(start.x as i32 + dx, start.y as i32 + dy)
                    .is_wall()
            })
            .map_or(0.0, |(dx, dy)| (dy as f32).atan2(dx as f32));
        Self {
            position: Vec2::new(start.x as f32 + 0.5, start.y as f32 + 0.5) * TILE_SIZE,
            yaw,
            pitch: 0.0,
            walk_phase: 0.0,
            lantern_on: true,
        }
    }

    // snippet: look
    /// Turns the view. Positive `dx` is mouse right, positive `dy` mouse down.
    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw + dx * LOOK_SPEED).rem_euclid(TAU);
        // Stopping short of straight up and down keeps "right" well defined.
        self.pitch = (self.pitch - dy * LOOK_SPEED).clamp(-MAX_PITCH, MAX_PITCH);
    }
    // end snippet: look

    /// Walking direction on the floor plan.
    pub fn heading(&self) -> Vec2 {
        Vec2::new(self.yaw.cos(), self.yaw.sin())
    }

    // snippet: step
    /// Advances one tick of `dt` seconds.
    pub fn step(&mut self, maze: &Maze, input: Input, dt: f32) {
        let forward = self.heading();
        let right = Vec2::new(-forward.y, forward.x);
        // Limiting the length stops diagonal walking from being faster.
        let wish = (forward * input.forward + right * input.strafe).clamp_length_max(1.0);
        let speed = if input.run { RUN_SPEED } else { WALK_SPEED };

        let before = self.position;
        self.position = move_circle(maze, before, wish * speed * dt, RADIUS);
        // Count only real movement, so the lantern is still against a wall.
        self.walk_phase += before.distance(self.position);
    }
    // end snippet: step

    /// The eye, for a player standing at `position`.
    pub fn eye_at(position: Vec2) -> Vec3 {
        Vec3::new(position.x, EYE_HEIGHT, position.y)
    }

    pub fn view_direction(&self) -> Vec3 {
        direction(self.yaw, self.pitch)
    }

    // snippet: lantern
    /// The lantern for a player drawn at `position`, which may lie between two
    /// simulation ticks.
    pub fn lantern(&self, position: Vec2) -> Lantern {
        let right = Vec3::new(-self.yaw.sin(), 0.0, self.yaw.cos());
        let up = right.cross(self.view_direction());
        // One swing sideways for two steps, one bob for each step.
        let cycle = self.walk_phase / STRIDE * PI;
        let yaw = self.yaw + SWAY * cycle.sin();
        let pitch = self.pitch + SWAY * 0.6 * (2.0 * cycle).sin();
        Lantern {
            position: Self::eye_at(position) + (up + right) * LANTERN_OFFSET,
            direction: direction(yaw, pitch),
        }
    }
    // end snippet: lantern
}

// snippet: direction
fn direction(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(
        yaw.cos() * pitch.cos(),
        pitch.sin(),
        yaw.sin() * pitch.cos(),
    )
}
// end snippet: direction

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maze::MazeSize;

    fn setup() -> (Maze, Player) {
        let maze = Maze::generate(5, MazeSize::default());
        let player = Player::at_start(&maze);
        (maze, player)
    }

    #[test]
    fn starts_in_the_start_tile_facing_an_open_way() {
        for seed in 0..50 {
            let maze = Maze::generate(seed, MazeSize::default());
            let player = Player::at_start(&maze);
            assert_eq!(player.position, Vec2::new(3.0, 3.0));
            let ahead = ((player.position + player.heading() * TILE_SIZE) / TILE_SIZE).floor();
            assert!(!maze.tile(ahead.x as i32, ahead.y as i32).is_wall());
        }
    }

    #[test]
    fn mouse_turns_the_expected_way_and_pitch_is_limited() {
        let (_, mut player) = setup();
        player.yaw = 0.0;
        player.look(100.0, 0.0);
        // Facing east, turning right looks toward the south (+Z).
        assert!(player.view_direction().z > 0.0);
        player.look(0.0, 100.0);
        assert!(player.pitch < 0.0);
        player.look(0.0, 1e9);
        assert_eq!(player.pitch, -MAX_PITCH);
        player.look(0.0, -1e9);
        assert_eq!(player.pitch, MAX_PITCH);
    }

    fn distance_of_one_tick(input: Input) -> f32 {
        let (maze, mut player) = setup();
        let before = player.position;
        player.step(&maze, input, 1.0 / 60.0);
        before.distance(player.position)
    }

    #[test]
    fn walks_and_runs_at_the_set_speeds() {
        let mut input = Input {
            forward: 1.0,
            ..Input::default()
        };
        assert!((distance_of_one_tick(input) - 3.0 / 60.0).abs() < 1e-5);
        input.run = true;
        assert!((distance_of_one_tick(input) - 5.0 / 60.0).abs() < 1e-5);
    }

    #[test]
    fn diagonal_is_not_faster() {
        let input = Input {
            forward: 1.0,
            strafe: 1.0,
            ..Input::default()
        };
        assert!(distance_of_one_tick(input) <= 3.0 / 60.0 + 1e-5);
    }

    #[test]
    fn walk_phase_counts_distance_moved_only() {
        let (maze, mut player) = setup();
        player.step(&maze, Input::default(), 1.0 / 60.0);
        assert_eq!(player.walk_phase, 0.0);
        let forward = Input {
            forward: 1.0,
            ..Input::default()
        };
        player.step(&maze, forward, 1.0 / 60.0);
        assert!(player.walk_phase > 0.0);
    }

    #[test]
    fn lantern_is_steady_before_walking_and_sways_a_little_after() {
        let (_, mut player) = setup();
        let still = player.lantern(player.position);
        assert!(still.direction.distance(player.view_direction()) < 1e-6);
        let offset = still.position - Player::eye_at(player.position);
        assert!((offset.length() - LANTERN_OFFSET * 2f32.sqrt()).abs() < 1e-5);
        assert!(offset.y > 0.0);

        let mut largest: f32 = 0.0;
        for i in 0..300 {
            player.walk_phase = i as f32 * 0.01;
            let swung = player.lantern(player.position).direction;
            largest = largest.max(swung.angle_between(player.view_direction()));
        }
        assert!(largest > 0.0 && largest < 1.5f32.to_radians(), "{largest}");
    }
}
