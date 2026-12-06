//! What a biobot remembers and decides, and how it walks the grid.
//!
//! The senses run on every tick; the decision is made only when the biobot
//! reaches the middle of a tile. In between it remembers what it sensed.

use glam::{Vec2, Vec3};

use crate::maze::{Maze, Tile, TilePos, TILE_SIZE};
use crate::rng::Rng;
use crate::sticks::GLOW_STICKS;

use super::{bolt, paths::Field, GIVE_UP, MAX_CHASE};

/// A searching biobot stays this near to the place, in tiles.
const SEARCH_NEAR: u32 = 2;

/// The middle of a tile on the floor plan.
pub fn centre(tile: TilePos) -> Vec2 {
    Vec2::new(tile.x as f32 + 0.5, tile.y as f32 + 0.5) * TILE_SIZE
}

/// The tile under a point of the floor plan.
pub fn tile_of(point: Vec2) -> TilePos {
    let tile = (point / TILE_SIZE).floor();
    TilePos {
        x: tile.x.max(0.0) as u32,
        y: tile.y.max(0.0) as u32,
    }
}

/// The neighbours a biobot can walk to. It never enters the exit.
pub fn floor_neighbours(maze: &Maze, tile: TilePos) -> Vec<TilePos> {
    maze.open_neighbours(tile)
        .filter(|next| maze.tile(next.x as i32, next.y as i32) == Tile::Floor)
        .collect()
}

/// What can be sensed: the astronaut, or one of the glow sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Player,
    Stick(u8),
}

// snippet: brain-memory
/// Where a target was when it was last sensed, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sensed {
    pub tile: TilePos,
    pub point: Vec3,
    pub tick: u64,
}

/// One slot for each glow stick and one for the player: the player's is last,
/// so that a stick wins a tie.
type Memory = [Option<Sensed>; GLOW_STICKS as usize + 1];

fn slot(target: Target) -> usize {
    match target {
        Target::Stick(i) => usize::from(i).min(GLOW_STICKS as usize - 1),
        Target::Player => GLOW_STICKS as usize,
    }
}

fn target_of(slot: usize) -> Target {
    if slot == GLOW_STICKS as usize {
        Target::Player
    } else {
        Target::Stick(slot as u8)
    }
}
// end snippet: brain-memory

// snippet: brain-state
/// What a biobot is doing. Times are ticks of the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Going nowhere in particular.
    Wander,
    /// Going after something it senses.
    Chase {
        target: Target,
    },
    /// Lost it: going to where it was, then looking around.
    Search {
        place: TilePos,
        reached: bool,
        until: u64,
    },
    /// Chased too long: turns away from `from` and senses nothing.
    GiveUp {
        from: TilePos,
        until: u64,
    },
    /// A blob warning that a bolt is coming.
    Telegraph {
        target: Target,
        until: u64,
    },
    Dead {
        since: u64,
    },
}
// end snippet: brain-state

#[derive(Clone, Debug)]
pub struct Brain {
    pub state: State,
    memory: Memory,
    /// Ticks spent chasing since it last wandered.
    pub chase_ticks: u32,
    /// Distances from the middle of the tile it last decided in.
    pub field: Field,
    /// Where the thing it is after was last sensed.
    pub aim: Vec3,
    /// Its own random numbers, and nobody else's.
    pub rng: Rng,
}

impl Brain {
    pub fn new(maze: &Maze, tile: TilePos, rng: Rng) -> Self {
        Self {
            state: State::Wander,
            memory: Default::default(),
            chase_ticks: 0,
            field: Field::from(maze, tile),
            aim: Vec3::ZERO,
            rng,
        }
    }

    pub fn chasing(&self) -> bool {
        matches!(self.state, State::Chase { .. } | State::Telegraph { .. })
    }

    /// Something was sensed. A biobot that gave up, or died, takes no notice.
    pub fn sense(&mut self, target: Target, sensed: Sensed) {
        if !matches!(self.state, State::GiveUp { .. } | State::Dead { .. }) {
            self.memory[slot(target)] = Some(sensed);
        }
    }

    /// What was sensed of `target` in this very tick.
    pub fn seen_at(&self, target: Target, tick: u64) -> Option<Sensed> {
        self.memory[slot(target)].filter(|sensed| sensed.tick == tick)
    }

    /// A warning may only start if it can end before the chase must.
    pub fn can_telegraph(&self) -> bool {
        u64::from(self.chase_ticks) + bolt::TELEGRAPH <= u64::from(MAX_CHASE)
    }

    // snippet: brain-clock
    /// The timers, once a tick. A chase ends after `MAX_CHASE` ticks wherever
    /// the biobot is.
    pub fn clock(&mut self, now: u64) {
        match self.state {
            State::Chase { .. } | State::Telegraph { .. } => {
                self.chase_ticks += 1;
                if self.chase_ticks >= MAX_CHASE {
                    self.state = State::GiveUp {
                        from: tile_of(Vec2::new(self.aim.x, self.aim.z)),
                        until: now + GIVE_UP,
                    };
                    self.memory = Default::default();
                }
            }
            State::Search { until, .. } | State::GiveUp { until, .. } if now >= until => {
                self.state = State::Wander;
                self.chase_ticks = 0;
            }
            _ => {}
        }
    }
    // end snippet: brain-clock

    /// The nearest thing remembered, along the corridors. Sticks come first in
    /// the list, so a stick wins when two things are equally far.
    fn nearest(&self) -> Option<(Target, Sensed)> {
        let mut best: Option<(u32, Target, Sensed)> = None;
        for (i, sensed) in self.memory.iter().enumerate() {
            let Some(sensed) = sensed else { continue };
            let Some(steps) = self.field.distance(sensed.tile) else {
                continue;
            };
            if best.is_none_or(|(fewest, ..)| steps < fewest) {
                best = Some((steps, target_of(i), *sensed));
            }
        }
        best.map(|(_, target, sensed)| (target, sensed))
    }

    // snippet: brain-decide
    /// At the middle of tile `at`: takes in what was sensed since the last
    /// middle and says which tile to walk to next.
    pub fn decide(
        &mut self,
        maze: &Maze,
        at: TilePos,
        came_from: Option<TilePos>,
        now: u64,
        search_ticks: u64,
    ) -> TilePos {
        self.field = Field::from(maze, at);
        match self.state {
            State::Dead { .. } => return at,
            State::GiveUp { .. } => {}
            // The warning goes on; only the place to go to is brought up to date.
            State::Telegraph { target, .. } => {
                if let Some(sensed) = self.memory[slot(target)] {
                    self.aim = sensed.point;
                }
            }
            _ => {
                if let Some((target, sensed)) = self.nearest() {
                    self.state = State::Chase { target };
                    self.aim = sensed.point;
                } else if let State::Chase { .. } = self.state {
                    self.state = State::Search {
                        place: tile_of(Vec2::new(self.aim.x, self.aim.z)),
                        reached: false,
                        until: now + search_ticks,
                    };
                }
            }
        }
        self.memory = Default::default();
        self.next_tile(maze, at, came_from)
    }
    // end snippet: brain-decide

    // snippet: wander-choice
    fn next_tile(&mut self, maze: &Maze, at: TilePos, came_from: Option<TilePos>) -> TilePos {
        let mut ways = floor_neighbours(maze, at);
        match self.state {
            State::Chase { .. } | State::Telegraph { .. } => {
                let place = tile_of(Vec2::new(self.aim.x, self.aim.z));
                if let Some(step) = self.field.first_step(place) {
                    return step;
                }
                // Already there: it keeps moving around the spot.
            }
            State::Search {
                place,
                reached,
                until,
            } => {
                if !reached {
                    if let Some(step) = self.field.first_step(place) {
                        return step;
                    }
                    self.state = State::Search {
                        place,
                        reached: true,
                        until,
                    };
                }
                let near = |t: &TilePos| t.x.abs_diff(place.x) + t.y.abs_diff(place.y);
                if ways.iter().any(|t| near(t) <= SEARCH_NEAR) {
                    ways.retain(|t| near(t) <= SEARCH_NEAR);
                }
            }
            State::GiveUp { from, .. } => {
                // Not toward what it was chasing, while there is another way.
                let toward = self.field.first_step(from);
                if ways.len() > 1 {
                    ways.retain(|&t| Some(t) != toward);
                }
            }
            State::Wander | State::Dead { .. } => {}
        }
        // Not straight back, except out of a dead end.
        if ways.len() > 1 {
            ways.retain(|&t| Some(t) != came_from);
        }
        if ways.is_empty() {
            return at;
        }
        ways[self.rng.below(ways.len() as u32) as usize]
    }
    // end snippet: wander-choice
}

// snippet: walker
/// Movement from the middle of one tile to the middle of the next.
#[derive(Clone, Copy, Debug)]
pub struct Walker {
    pub from: TilePos,
    pub to: TilePos,
    /// How much of the way from `from` to `to` is done, 0 to 1.
    pub progress: f32,
    pub came_from: Option<TilePos>,
    /// Metres walked in all, now and a tick ago. The body of a worm is laid
    /// out along these.
    pub odometer: f32,
    pub previous_odometer: f32,
}

impl Walker {
    pub fn at(tile: TilePos) -> Self {
        Self {
            from: tile,
            to: tile,
            progress: 0.0,
            came_from: None,
            odometer: 0.0,
            previous_odometer: 0.0,
        }
    }

    pub fn position(&self) -> Vec2 {
        centre(self.from).lerp(centre(self.to), self.progress)
    }

    /// The tile the walker counts as being in: the nearer of the two.
    pub fn logic_tile(&self) -> TilePos {
        if self.progress < 0.5 {
            self.from
        } else {
            self.to
        }
    }

    /// Walks `metres`. Each time it reaches a middle, `decide` names the next
    /// tile. Returns whether a new leg was started.
    pub fn advance(
        &mut self,
        metres: f32,
        mut decide: impl FnMut(TilePos, Option<TilePos>) -> TilePos,
    ) -> bool {
        let mut new_leg = false;
        if self.from == self.to {
            self.to = decide(self.from, self.came_from);
            self.progress = 0.0;
            if self.to == self.from {
                return false;
            }
            new_leg = true;
        }
        self.progress += metres / TILE_SIZE;
        self.odometer += metres;
        if self.progress >= 1.0 {
            self.progress -= 1.0;
            self.came_from = Some(self.from);
            self.from = self.to;
            self.to = decide(self.from, self.came_from);
            if self.to == self.from {
                self.odometer -= self.progress * TILE_SIZE;
                self.progress = 0.0;
            }
            new_leg = true;
        }
        new_leg
    }
}
// end snippet: walker
