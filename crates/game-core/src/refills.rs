//! Charge cells fixed to the walls: where they hang, when one can be reached.

use std::collections::VecDeque;

use glam::{Vec2, Vec3};

use crate::maze::{Maze, MazeSize, Tile, TilePos, WallVariant, DIRECTIONS, TILE_SIZE};
use crate::rng::Rng;

/// The random stream for refills, apart from those of the maze (0), the sparks
/// (1, 2, ...) and the lamps, so that none of them changes.
pub const REFILL_STREAM: u64 = 1 << 33;
/// Height of the middle of the box, in metres.
pub const REFILL_HEIGHT: f32 = 1.2;
/// At least one refill is this many tiles or fewer off the shortest way out.
pub const REFILL_NEAR_PATH: u32 = 3;
/// A refill is in reach this near, in metres...
pub const PICK_UP_REACH: f32 = 1.3;
/// ...and no further than this from straight ahead, in degrees.
pub const PICK_UP_DEGREES: f32 = 70.0;
/// Half a blink of the little light, in ticks.
const BLINK_TICKS: u64 = 30;

// snippet: refill-types
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refill {
    /// The floor tile the box looks onto.
    pub floor: TilePos,
    /// Which neighbour is the wall it hangs on: an index into `DIRECTIONS`.
    pub side: usize,
    /// Moves its blinking, in ticks, so that they do not blink together.
    pub phase: u32,
    pub taken: bool,
}

impl Refill {
    /// The middle of the box where it touches the wall.
    pub fn point(&self) -> Vec3 {
        let (dx, dy) = DIRECTIONS[self.side];
        let x = (self.floor.x as f32 + 0.5 + dx as f32 * 0.5) * TILE_SIZE;
        let z = (self.floor.y as f32 + 0.5 + dy as f32 * 0.5) * TILE_SIZE;
        Vec3::new(x, REFILL_HEIGHT, z)
    }

    /// Out of the wall.
    pub fn normal(&self) -> Vec3 {
        let (dx, dy) = DIRECTIONS[self.side];
        Vec3::new(-dx as f32, 0.0, -dy as f32)
    }

    /// Whether the little light is on. It depends on the tick alone.
    pub fn lit(&self, tick: u64) -> bool {
        !self.taken && ((tick + u64::from(self.phase)) / BLINK_TICKS).is_multiple_of(2)
    }
}
// end snippet: refill-types

/// How many refills a maze of this size gets: 4 for every 100 cells, and at
/// least one.
pub fn count_for(size: MazeSize) -> usize {
    let cells = ((size.tiles() - 1) / 2).pow(2) as usize;
    ((4 * cells + 50) / 100).max(1)
}

/// The fewest steps along the corridors between two refills.
pub fn spacing_for(maze: &Maze) -> u32 {
    let floors = maze.tiles().iter().filter(|&&t| t == Tile::Floor).count();
    ((floors / (2 * count_for(maze.size()))) as u32).max(2)
}

/// Marks every tile reached from `from` in at most `steps` steps along the
/// corridors. The search stops there, so it stays cheap in a large maze.
fn mark_within(maze: &Maze, from: &[TilePos], steps: u32, marked: &mut [bool]) {
    let n = maze.size().tiles();
    let index = |t: TilePos| (t.y * n + t.x) as usize;
    // The maze has no loops: remembering where a way came from is enough to
    // never walk back along it.
    let mut queue: VecDeque<(TilePos, TilePos, u32)> = from.iter().map(|&t| (t, t, 0)).collect();
    while let Some((tile, behind, distance)) = queue.pop_front() {
        marked[index(tile)] = true;
        if distance == steps {
            continue;
        }
        for next in maze.open_neighbours(tile) {
            if next != behind {
                queue.push_back((next, tile, distance + 1));
            }
        }
    }
}

/// The sides of a floor tile that a box can hang on. A wall with broken wires
/// is left out: its sparks would hide the box.
fn sides(maze: &Maze, tile: TilePos) -> Vec<usize> {
    (0..DIRECTIONS.len())
        .filter(|&side| {
            let (dx, dy) = DIRECTIONS[side];
            matches!(
                maze.tile(tile.x as i32 + dx, tile.y as i32 + dy),
                Tile::Wall(variant) if variant != WallVariant::BrokenWires
            )
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct Refills {
    all: Vec<Refill>,
}

impl Refills {
    // snippet: refill-place
    /// Hangs the refills of a maze. The same maze always gets the same ones.
    pub fn place(maze: &Maze) -> Self {
        let mut rng = Rng::with_stream(maze.seed(), REFILL_STREAM);
        let n = maze.size().tiles();
        let index = |t: TilePos| (t.y * n + t.x) as usize;
        let from_start = maze.distances_from_start();
        let by_exit: Vec<TilePos> = maze.open_neighbours(maze.exit()).collect();

        // Floor tiles with a wall to hang on, away from the two ends.
        let candidates = |least_from_start: u32| -> Vec<TilePos> {
            (0..n)
                .flat_map(|y| (0..n).map(move |x| TilePos { x, y }))
                .filter(|&t| {
                    maze.tile(t.x as i32, t.y as i32) == Tile::Floor
                        && from_start[index(t)].is_some_and(|d| d > least_from_start)
                        && !by_exit.contains(&t)
                        && !sides(maze, t).is_empty()
                })
                .collect()
        };
        let mut open = candidates(2);
        if open.is_empty() {
            // A very small maze: better close to the start than none at all.
            open = candidates(0);
        }

        let wanted = count_for(maze.size());
        let spacing = spacing_for(maze);
        // Tiles too near a refill that already hangs.
        let mut blocked = vec![false; (n * n) as usize];
        let mut all = Vec::new();
        let hang = |tile: TilePos, rng: &mut Rng, all: &mut Vec<Refill>, blocked: &mut [bool]| {
            let walls = sides(maze, tile);
            all.push(Refill {
                floor: tile,
                side: walls[rng.below(walls.len() as u32) as usize],
                phase: rng.below(2 * BLINK_TICKS as u32),
                taken: false,
            });
            mark_within(maze, &[tile], spacing - 1, blocked);
        };

        // The first one lies near the way out, so that a player who does not
        // explore can still find it.
        let mut path = vec![false; (n * n) as usize];
        let way_out = maze.shortest_path_tiles();
        // The way itself has no single "behind", so mark from each of its tiles.
        for &tile in &way_out {
            mark_within(maze, &[tile], REFILL_NEAR_PATH, &mut path);
        }
        let near: Vec<TilePos> = open.iter().copied().filter(|&t| path[index(t)]).collect();
        if !near.is_empty() {
            let first = near[rng.below(near.len() as u32) as usize];
            hang(first, &mut rng, &mut all, &mut blocked);
        }
        // The others anywhere, in a random order.
        for i in (1..open.len()).rev() {
            open.swap(i, rng.below(i as u32 + 1) as usize);
        }
        for &tile in &open {
            if all.len() == wanted {
                break;
            }
            if !blocked[index(tile)] {
                hang(tile, &mut rng, &mut all, &mut blocked);
            }
        }
        Self { all }
    }
    // end snippet: refill-place

    pub fn all(&self) -> &[Refill] {
        &self.all
    }

    /// Refills not yet taken.
    pub fn left(&self) -> usize {
        self.all.iter().filter(|r| !r.taken).count()
    }

    // snippet: refill-reach
    /// The nearest refill that a player at `position`, heading `yaw`, can take.
    pub fn in_reach(&self, position: Vec2, yaw: f32) -> Option<usize> {
        let heading = Vec2::new(yaw.cos(), yaw.sin());
        let narrow = PICK_UP_DEGREES.to_radians().cos();
        self.all
            .iter()
            .enumerate()
            .filter(|(_, refill)| !refill.taken)
            .filter_map(|(i, refill)| {
                let (point, normal) = (refill.point(), refill.normal());
                let way = Vec2::new(point.x, point.z) - position;
                let distance = way.length();
                // Near enough, ahead enough, and on the front side of the wall.
                let reachable = distance <= PICK_UP_REACH
                    && heading.dot(way.normalize_or_zero()) >= narrow
                    && way.dot(Vec2::new(normal.x, normal.z)) < 0.0;
                reachable.then_some((i, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    // end snippet: refill-reach

    pub fn take(&mut self, index: usize) {
        if let Some(refill) = self.all.get_mut(index) {
            refill.taken = true;
        }
    }

    /// Replaces the refills with chosen ones (for tests and pictures).
    pub fn set(&mut self, all: Vec<Refill>) {
        self.all = all;
    }
}
