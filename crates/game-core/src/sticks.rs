//! Bioluminescent glow sticks: thrown, they bounce, shine for a while and go
//! out.

use glam::{Vec2, Vec3};

use crate::maze::{Maze, Tile, TILE_SIZE};
use crate::player::Player;
use crate::timestep::STEP_SECONDS;

// snippet: stick-constants
/// Sticks in the belt when a run starts.
pub const GLOW_STICKS: u8 = 7;
/// The shortest time between two throws, in ticks.
pub const THROW_COOLDOWN: u32 = 30;
/// How long the visor warns that the belt is empty, in ticks.
pub const NO_STICKS_TICKS: u32 = 60;
/// Speed of a throw, in metres per second, and what the floor takes from it
/// in every second.
pub const STICK_SPEED: f32 = 9.0;
pub const STICK_FRICTION: f32 = 4.0;
/// The share of its speed a stick keeps when it bounces.
pub const STICK_BOUNCE: f32 = 0.6;
/// Slower than this it stops.
pub const STICK_STOP_SPEED: f32 = 0.3;
/// A stick that stopped shines for 2.5 s more, fading in the last 0.5 s.
pub const STICK_LIT_AFTER_STOP: u64 = 150;
pub const STICK_FADE: u64 = 30;
// end snippet: stick-constants

/// A stick leaves the hand this far ahead of the player.
const THROW_AHEAD: f32 = 0.3;
const THROW_HEIGHT: f32 = 1.3;
/// Half the thickness of a stick.
const STICK_RADIUS: f32 = 0.05;
const REST_HEIGHT: f32 = 0.03;
/// Ticks from the hand to the floor.
const FALL_TICKS: u64 = 18;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stick {
    pub position: Vec2,
    /// Where it was a tick ago, for smooth drawing.
    pub previous: Vec2,
    pub velocity: Vec2,
    /// The tick it was thrown, and the tick it came to rest.
    pub thrown: u64,
    pub stopped: Option<u64>,
}

impl Stick {
    pub fn moving(&self) -> bool {
        self.stopped.is_none()
    }

    /// It drops from the hand to the floor as it goes.
    pub fn height(&self, tick: u64) -> f32 {
        let fallen = (tick.saturating_sub(self.thrown) as f32 / FALL_TICKS as f32).min(1.0);
        THROW_HEIGHT + (REST_HEIGHT - THROW_HEIGHT) * fallen * fallen
    }

    pub fn point(&self, tick: u64) -> Vec3 {
        Vec3::new(self.position.x, self.height(tick), self.position.y)
    }

    // snippet: stick-light
    /// How brightly it shines: 1 while it moves, 0 once it is out.
    pub fn light(&self, tick: u64) -> f32 {
        let Some(stopped) = self.stopped else {
            return 1.0;
        };
        let left = STICK_LIT_AFTER_STOP.saturating_sub(tick.saturating_sub(stopped));
        (left as f32 / STICK_FADE as f32).min(1.0)
    }
    // end snippet: stick-light
}

/// Something a stick did that can be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StickEvent {
    Thrown { at: Vec2 },
    Bounce { at: Vec2 },
    Lit { at: Vec2 },
}

// snippet: stick-bounce
/// Moves a stick by `step`, one axis at a time. Where that would take it into
/// something solid, it stays, turns back on that axis and loses speed: the
/// reflection of a billiard ball, for walls that run along the axes. Returns
/// whether it bounced.
fn slide(maze: &Maze, position: &mut Vec2, velocity: &mut Vec2, step: Vec2) -> bool {
    let solid = |p: Vec2| {
        let tile = (p / TILE_SIZE).floor();
        maze.tile(tile.x as i32, tile.y as i32) != Tile::Floor
    };
    let mut bounced = false;
    for axis in 0..2 {
        let mut next = *position;
        next[axis] += step[axis];
        let mut edge = next;
        edge[axis] += STICK_RADIUS * step[axis].signum();
        if solid(edge) {
            velocity[axis] = -velocity[axis];
            *velocity *= STICK_BOUNCE;
            bounced = true;
        } else {
            *position = next;
        }
    }
    bounced
}
// end snippet: stick-bounce

/// The sticks of one run: those still in the belt and those already thrown.
#[derive(Clone, Debug)]
pub struct Belt {
    left: u8,
    cooldown: u32,
    empty_ticks: u32,
    sticks: Vec<Stick>,
}

impl Default for Belt {
    fn default() -> Self {
        Self {
            left: GLOW_STICKS,
            cooldown: 0,
            empty_ticks: 0,
            sticks: Vec::new(),
        }
    }
}

impl Belt {
    pub fn left(&self) -> u8 {
        self.left
    }

    /// Ticks the empty warning still has to show.
    pub fn empty_ticks(&self) -> u32 {
        self.empty_ticks
    }

    /// Every stick thrown in this run, oldest first.
    pub fn sticks(&self) -> &[Stick] {
        &self.sticks
    }

    /// Nothing moves any more: the picture must not slide between two ticks.
    pub fn rest(&mut self) {
        for stick in &mut self.sticks {
            stick.previous = stick.position;
        }
    }

    // snippet: stick-throw
    /// The throw button was pressed once.
    pub fn throw(&mut self, maze: &Maze, player: &Player, tick: u64) -> Vec<StickEvent> {
        if self.cooldown > 0 {
            return Vec::new();
        }
        if self.left == 0 {
            self.empty_ticks = NO_STICKS_TICKS;
            return Vec::new();
        }
        self.left -= 1;
        self.cooldown = THROW_COOLDOWN;
        let heading = player.heading();
        let (mut position, mut velocity) = (player.position, heading * STICK_SPEED);
        // From the middle of the player to the hand, by the same rule as the
        // flight: against a wall it bounces at once and never starts inside.
        slide(maze, &mut position, &mut velocity, heading * THROW_AHEAD);
        self.sticks.push(Stick {
            position,
            previous: position,
            velocity,
            thrown: tick,
            stopped: None,
        });
        vec![StickEvent::Thrown { at: position }]
    }
    // end snippet: stick-throw

    /// One tick: every stick in motion goes on.
    pub fn tick(&mut self, maze: &Maze, tick: u64) -> Vec<StickEvent> {
        self.cooldown = self.cooldown.saturating_sub(1);
        self.empty_ticks = self.empty_ticks.saturating_sub(1);
        let dt = STEP_SECONDS as f32;
        let mut events = Vec::new();
        for stick in &mut self.sticks {
            stick.previous = stick.position;
            // It snaps alight as it reaches the floor.
            if tick == stick.thrown + FALL_TICKS {
                events.push(StickEvent::Lit { at: stick.position });
            }
            if !stick.moving() {
                continue;
            }
            let step = stick.velocity * dt;
            if slide(maze, &mut stick.position, &mut stick.velocity, step) {
                events.push(StickEvent::Bounce { at: stick.position });
            }
            let speed = stick.velocity.length() - STICK_FRICTION * dt;
            if speed < STICK_STOP_SPEED {
                stick.velocity = Vec2::ZERO;
                stick.stopped = Some(tick);
            } else {
                stick.velocity = stick.velocity.normalize() * speed;
            }
        }
        events
    }
}
