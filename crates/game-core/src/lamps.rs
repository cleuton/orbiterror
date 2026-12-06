//! Ceiling lamps: where they hang and how each one fails.

use std::collections::HashSet;

use crate::maze::{Maze, Tile, TilePos};
use crate::rng::Rng;

/// The random stream for lamps. Stream 0 builds the maze and streams 1, 2, ...
/// belong to the spark emitters, so this one starts far above them. The maze
/// and the sparks therefore stay exactly as they were without lamps.
pub const LAMP_STREAM: u64 = 1 << 32;
/// Chance that a floor tile has a lamp.
pub const LAMP_DENSITY: f32 = 0.10;
/// Chance that a lamp on the shortest way out still works. Lamps off the way
/// are less lucky: this is how the light leads the player without a word.
pub const WORKING_ON_PATH: f32 = 0.60;
pub const WORKING_OFF_PATH: f32 = 0.20;
/// Share of the working lamps that are steady; the rest buzz.
const STEADY_SHARE: f32 = 0.6;
/// Height of the lamp fixtures, in metres.
pub const LAMP_HEIGHT: f32 = 2.9;

/// Length of one cycle of a dying lamp, in ticks (6 s).
const DYING_CYCLE: u32 = 360;
/// Ticks between two changes of a buzzing lamp.
const BUZZ_PERIOD: u32 = 3;

// snippet: lamp-pattern
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LampPattern {
    /// Works.
    Steady,
    /// Fast, irregular flicker.
    Buzzing,
    /// Long dark periods with short weak bursts.
    Dying,
    /// Never lights.
    Dead,
}

// end snippet: lamp-pattern

impl LampPattern {
    /// Steady or buzzing: the lamp gives light most of the time.
    pub fn works(self) -> bool {
        matches!(self, LampPattern::Steady | LampPattern::Buzzing)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lamp {
    pub tile: TilePos,
    pub pattern: LampPattern,
    /// Gives each lamp its own flicker.
    pub seed: u32,
}

/// A mix of two numbers into one that looks random but always repeats.
fn hash(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// 0 to 1 from a hash.
fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

impl Lamp {
    // snippet: lamp-brightness
    /// Brightness from 0 to 1 at a simulation tick. It depends on the tick
    /// and nothing else, so a slow frame cannot skip a flicker, and the same
    /// seed always flickers the same way.
    pub fn brightness(&self, tick: u64) -> f32 {
        let tick = tick as u32;
        match self.pattern {
            LampPattern::Steady => 1.0,
            LampPattern::Dead => 0.0,
            LampPattern::Buzzing => {
                let step = tick / BUZZ_PERIOD;
                if unit(hash(self.seed, step)) < 0.25 {
                    0.0
                } else {
                    0.35 + 0.65 * unit(hash(self.seed ^ 0xa5a5, step))
                }
            }
            LampPattern::Dying => {
                let shifted = tick.wrapping_add(self.seed % DYING_CYCLE);
                let (cycle, place) = (shifted / DYING_CYCLE, shifted % DYING_CYCLE);
                // One short, weak burst somewhere in each cycle.
                let start = hash(self.seed, cycle) % (DYING_CYCLE - 30);
                let length = 6 + hash(self.seed ^ 0x5a5a, cycle) % 14;
                if place >= start && place < start + length {
                    0.25 + 0.25 * unit(hash(self.seed, tick))
                } else {
                    0.0
                }
            }
        }
    }
    // end snippet: lamp-brightness
}

/// All the lamps of one maze.
#[derive(Clone, Debug, Default)]
pub struct Lamps {
    lamps: Vec<Lamp>,
}

impl Lamps {
    // snippet: lamp-place
    /// Hangs lamps over floor tiles. Lamps on the shortest way from the start
    /// to the exit work more often than the others.
    pub fn place(maze: &Maze) -> Self {
        let mut rng = Rng::with_stream(maze.seed(), LAMP_STREAM);
        let on_path: HashSet<(u32, u32)> = maze
            .shortest_path_tiles()
            .into_iter()
            .map(|t| (t.x, t.y))
            .collect();
        let n = maze.size().tiles();
        let mut lamps = Vec::new();
        for y in 0..n {
            for x in 0..n {
                if maze.tile(x as i32, y as i32) != Tile::Floor {
                    continue;
                }
                if rng.range_f32(0.0, 1.0) >= LAMP_DENSITY {
                    continue;
                }
                let chance = if on_path.contains(&(x, y)) {
                    WORKING_ON_PATH
                } else {
                    WORKING_OFF_PATH
                };
                let pattern = if rng.range_f32(0.0, 1.0) < chance {
                    if rng.range_f32(0.0, 1.0) < STEADY_SHARE {
                        LampPattern::Steady
                    } else {
                        LampPattern::Buzzing
                    }
                } else if rng.range_f32(0.0, 1.0) < 0.5 {
                    LampPattern::Dying
                } else {
                    LampPattern::Dead
                };
                lamps.push(Lamp {
                    tile: TilePos { x, y },
                    pattern,
                    seed: rng.next_u32(),
                });
            }
        }
        Self { lamps }
    }
    // end snippet: lamp-place

    pub fn all(&self) -> &[Lamp] {
        &self.lamps
    }

    pub fn clear(&mut self) {
        self.lamps.clear();
    }
}
