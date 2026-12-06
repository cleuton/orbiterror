//! How far things are along the corridors, and the first step toward them.

use std::collections::VecDeque;

use crate::maze::{Maze, Tile, TilePos};

use super::{brain::floor_neighbours, PATH_LIMIT};

/// The window is centred on the tile the search starts from.
const SIDE: usize = 2 * PATH_LIMIT as usize + 1;
const UNREACHED: u8 = u8::MAX;

// snippet: path-field
/// The number of steps from one tile to every tile near it: a breadth-first
/// search that stops after `PATH_LIMIT` steps. Nothing further than that can
/// leave the window, so the numbers fit in a small fixed array.
#[derive(Clone, Debug)]
pub struct Field {
    origin: TilePos,
    steps: [u8; SIDE * SIDE],
}

impl Field {
    /// Searches the floor around `origin`. The exit is not part of any path.
    pub fn from(maze: &Maze, origin: TilePos) -> Self {
        let mut field = Self {
            origin,
            steps: [UNREACHED; SIDE * SIDE],
        };
        if maze.tile(origin.x as i32, origin.y as i32) == Tile::Floor {
            field.set(origin, 0);
        }
        let mut queue = VecDeque::from([origin]);
        while let Some(tile) = queue.pop_front() {
            let Some(steps) = field.distance(tile) else {
                continue;
            };
            if steps == PATH_LIMIT {
                continue;
            }
            for next in floor_neighbours(maze, tile) {
                if field.distance(next).is_none() {
                    field.set(next, steps as u8 + 1);
                    queue.push_back(next);
                }
            }
        }
        field
    }
    // end snippet: path-field

    pub fn origin(&self) -> TilePos {
        self.origin
    }

    fn index(&self, tile: TilePos) -> Option<usize> {
        let x = tile.x as i64 - self.origin.x as i64 + i64::from(PATH_LIMIT);
        let y = tile.y as i64 - self.origin.y as i64 + i64::from(PATH_LIMIT);
        let inside = 0..SIDE as i64;
        (inside.contains(&x) && inside.contains(&y)).then(|| y as usize * SIDE + x as usize)
    }

    fn set(&mut self, tile: TilePos, steps: u8) {
        if let Some(i) = self.index(tile) {
            self.steps[i] = steps;
        }
    }

    /// Steps from the origin, or `None` when it is too far or not floor.
    pub fn distance(&self, tile: TilePos) -> Option<u32> {
        let steps = self.steps[self.index(tile)?];
        (steps != UNREACHED).then_some(u32::from(steps))
    }

    // snippet: path-step
    /// The tile to go to first, from the origin, on a shortest way to
    /// `target`. Found backwards: from the target, step to any neighbour one
    /// step nearer, until one step from the origin.
    pub fn first_step(&self, target: TilePos) -> Option<TilePos> {
        let mut at = target;
        let mut steps = self.distance(target).filter(|&steps| steps > 0)?;
        while steps > 1 {
            steps -= 1;
            at = crate::maze::DIRECTIONS.into_iter().find_map(|(dx, dy)| {
                let next = TilePos {
                    x: at.x.checked_add_signed(dx)?,
                    y: at.y.checked_add_signed(dy)?,
                };
                (self.distance(next) == Some(steps)).then_some(next)
            })?;
        }
        Some(at)
    }
    // end snippet: path-step
}
