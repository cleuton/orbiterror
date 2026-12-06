//! Where the biobots are when a run begins.

use std::collections::VecDeque;

use crate::maze::{Maze, MazeSize, Tile, TilePos};
use crate::rng::Rng;

use super::{
    brain::floor_neighbours, Biobots, Blob, Worm, BIOBOT_STREAM, SPAWN_MIN_FROM_START,
    SPAWN_SPACING,
};

/// How many of each kind a maze of this size has: 2 in the usual one.
pub fn count_per_kind(size: MazeSize) -> usize {
    ((2 * size.tiles() + 10) / 21).max(1) as usize
}

impl Biobots {
    // snippet: biobot-place
    /// Places worms and blobs in turn. Where they start depends on the maze
    /// seed alone; what they do depends on `brain_seed`.
    pub fn place(maze: &Maze, brain_seed: u64) -> Self {
        let mut rng = Rng::with_stream(maze.seed(), BIOBOT_STREAM);
        let n = maze.size().tiles();
        let from_start = maze.distances_from_start();
        let exit = maze.exit();
        let mut tiles: Vec<TilePos> = (0..n * n)
            .map(|i| TilePos { x: i % n, y: i / n })
            .filter(|&t| {
                maze.tile(t.x as i32, t.y as i32) == Tile::Floor
                    && from_start[(t.y * n + t.x) as usize]
                        .is_some_and(|d| d >= SPAWN_MIN_FROM_START)
                    && t.x.abs_diff(exit.x) + t.y.abs_diff(exit.y) > 1
            })
            .collect();
        // Shuffle, then take the first ones that are far enough apart.
        for i in (1..tiles.len()).rev() {
            tiles.swap(i, rng.below(i as u32 + 1) as usize);
        }

        let wanted = 2 * count_per_kind(maze.size());
        let mut taken = vec![false; (n * n) as usize];
        let mut bots = Biobots::none();
        let mut placed = 0;
        for tile in tiles {
            if placed == wanted {
                break;
            }
            if taken[(tile.y * n + tile.x) as usize] {
                continue;
            }
            mark_near(maze, tile, SPAWN_SPACING - 1, &mut taken);
            let own = Rng::with_stream(brain_seed, 1 + placed as u64);
            if placed % 2 == 0 {
                bots.worms.push(Worm::new(maze, tile, own));
            } else {
                bots.blobs.push(Blob::new(maze, tile, own));
            }
            placed += 1;
        }
        bots
    }
    // end snippet: biobot-place
}

/// Marks every tile at most `steps` steps of corridor from `from`.
fn mark_near(maze: &Maze, from: TilePos, steps: u32, marked: &mut [bool]) {
    let n = maze.size().tiles();
    // The maze has no loops: remembering where a way came from is enough to
    // never walk back along it.
    let mut queue = VecDeque::from([(from, from, 0)]);
    while let Some((tile, behind, distance)) = queue.pop_front() {
        marked[(tile.y * n + tile.x) as usize] = true;
        if distance < steps {
            for next in floor_neighbours(maze, tile) {
                if next != behind {
                    queue.push_back((next, tile, distance + 1));
                }
            }
        }
    }
}
