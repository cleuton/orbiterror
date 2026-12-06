//! The station maze: a grid of square tiles.
//!
//! Tiles with two odd coordinates are *cells*. The tile between two cells is
//! either a wall or an opened passage.

use std::collections::VecDeque;
use std::fmt;

use crate::rng::Rng;

/// Side of one tile in metres.
pub const TILE_SIZE: f32 = 2.0;
/// Height of walls and ceiling in metres.
pub const WALL_HEIGHT: f32 = 3.0;

/// Number of tiles along one side: odd, from 5 to 101.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MazeSize(u32);

impl MazeSize {
    pub const MIN: u32 = 5;
    pub const MAX: u32 = 101;

    pub fn new(tiles: u32) -> Result<Self, MazeSizeError> {
        if (Self::MIN..=Self::MAX).contains(&tiles) && tiles % 2 == 1 {
            Ok(Self(tiles))
        } else {
            Err(MazeSizeError(tiles))
        }
    }

    pub fn tiles(self) -> u32 {
        self.0
    }
}

impl Default for MazeSize {
    fn default() -> Self {
        Self(21)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MazeSizeError(pub u32);

impl fmt::Display for MazeSizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is not an odd number from {} to {}",
            self.0,
            MazeSize::MIN,
            MazeSize::MAX
        )
    }
}

impl std::error::Error for MazeSizeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilePos {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallVariant {
    Plain,
    Pipes,
    BrokenWires,
    Vent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Wall(WallVariant),
    Floor,
    Exit,
}

impl Tile {
    /// The number the renderer and the digest use for this tile.
    pub fn code(self) -> u8 {
        match self {
            Tile::Floor => 0,
            Tile::Wall(WallVariant::Plain) => 1,
            Tile::Wall(WallVariant::Pipes) => 2,
            Tile::Wall(WallVariant::BrokenWires) => 3,
            Tile::Wall(WallVariant::Vent) => 4,
            Tile::Exit => 5,
        }
    }

    pub fn is_wall(self) -> bool {
        matches!(self, Tile::Wall(_))
    }
}

/// Neighbour directions in a fixed order: north, east, south, west.
pub const DIRECTIONS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Maze {
    seed: u64,
    size: MazeSize,
    tiles: Vec<Tile>,
    exit: TilePos,
}

impl Maze {
    pub const START: TilePos = TilePos { x: 1, y: 1 };

    // snippet: generate
    /// Builds the maze for a seed. The result depends on nothing else.
    pub fn generate(seed: u64, size: MazeSize) -> Self {
        let n = size.tiles();
        let mut maze = Self {
            seed,
            size,
            tiles: vec![Tile::Wall(WallVariant::Plain); (n * n) as usize],
            exit: Self::START,
        };
        let mut rng = Rng::new(seed);
        maze.carve(&mut rng);
        maze.choose_wall_variants(&mut rng);
        maze.exit = maze.farthest_from_start();
        maze.set(maze.exit, Tile::Exit);
        maze
    }
    // end snippet: generate

    /// A maze drawn by hand, for tests and pictures: one string per row, `#`
    /// for wall, `.` for floor, `E` for the exit. It must be square, with an
    /// odd side from 5, and closed all around.
    pub fn from_rows(rows: &[&str]) -> Self {
        let size = MazeSize::new(rows.len() as u32).expect("an odd number of rows");
        let mut maze = Self {
            seed: 0,
            size,
            tiles: Vec::new(),
            exit: Self::START,
        };
        for (y, row) in rows.iter().enumerate() {
            assert_eq!(row.len(), rows.len(), "row {y} is not square");
            for (x, mark) in row.chars().enumerate() {
                maze.tiles.push(match mark {
                    '#' => Tile::Wall(WallVariant::Plain),
                    '.' => Tile::Floor,
                    'E' => {
                        maze.exit = TilePos {
                            x: x as u32,
                            y: y as u32,
                        };
                        Tile::Exit
                    }
                    other => panic!("unknown tile {other:?}"),
                });
            }
        }
        maze
    }

    // snippet: backtracker
    /// Recursive backtracker, written with an explicit stack.
    ///
    /// Walk to a random unvisited neighbour cell, opening the wall in between.
    /// At a dead end, step back until a cell has an unvisited neighbour again.
    /// Every cell is entered exactly once, so no loop can ever form.
    fn carve(&mut self, rng: &mut Rng) {
        self.set(Self::START, Tile::Floor);
        let mut stack = vec![Self::START];

        while let Some(&cell) = stack.last() {
            let mut choices = [(Self::START, Self::START); 4];
            let mut count = 0;
            for (dx, dy) in DIRECTIONS {
                let (x, y) = (cell.x as i32 + 2 * dx, cell.y as i32 + 2 * dy);
                if self.contains(x, y) && self.tile(x, y).is_wall() {
                    let between = TilePos {
                        x: (cell.x as i32 + dx) as u32,
                        y: (cell.y as i32 + dy) as u32,
                    };
                    let next = TilePos {
                        x: x as u32,
                        y: y as u32,
                    };
                    choices[count] = (between, next);
                    count += 1;
                }
            }

            if count == 0 {
                stack.pop();
            } else {
                let (between, next) = choices[rng.below(count as u32) as usize];
                self.set(between, Tile::Floor);
                self.set(next, Tile::Floor);
                stack.push(next);
            }
        }
    }
    // end snippet: backtracker

    // snippet: wall-variants
    fn choose_wall_variants(&mut self, rng: &mut Rng) {
        for tile in &mut self.tiles {
            if tile.is_wall() {
                let variant = match rng.below(100) {
                    0..=54 => WallVariant::Plain,
                    55..=74 => WallVariant::Pipes,
                    75..=84 => WallVariant::BrokenWires,
                    _ => WallVariant::Vent,
                };
                *tile = Tile::Wall(variant);
            }
        }
    }
    // end snippet: wall-variants

    // snippet: farthest
    /// Path length in tiles from the start to every open tile, found by a
    /// breadth-first search. Walls hold `None`.
    pub fn distances_from_start(&self) -> Vec<Option<u32>> {
        let mut distances = vec![None; self.tiles.len()];
        distances[self.index(Self::START)] = Some(0);
        let mut queue = VecDeque::from([(Self::START, 0)]);

        while let Some((pos, distance)) = queue.pop_front() {
            for next in self.open_neighbours(pos) {
                let i = self.index(next);
                if distances[i].is_none() {
                    distances[i] = Some(distance + 1);
                    queue.push_back((next, distance + 1));
                }
            }
        }
        distances
    }
    // end snippet: farthest

    // snippet: farthest-cell
    /// The cell with the longest path from the start. The first in row order
    /// wins a tie.
    fn farthest_from_start(&self) -> TilePos {
        let distances = self.distances_from_start();
        let mut best = (Self::START, 0);
        for y in (1..self.size.tiles()).step_by(2) {
            for x in (1..self.size.tiles()).step_by(2) {
                let pos = TilePos { x, y };
                if let Some(distance) = distances[self.index(pos)] {
                    if distance > best.1 {
                        best = (pos, distance);
                    }
                }
            }
        }
        best.0
    }
    // end snippet: farthest-cell

    /// The tiles of the shortest way from the start to the exit, start first.
    pub fn shortest_path_tiles(&self) -> Vec<TilePos> {
        let distances = self.distances_from_start();
        let mut path = vec![self.exit];
        let mut at = self.exit;
        while let Some(distance) = distances[self.index(at)].filter(|&d| d > 0) {
            // Step back to any neighbour one step nearer to the start.
            at = self
                .open_neighbours(at)
                .find(|&n| distances[self.index(n)] == Some(distance - 1))
                .expect("every reachable tile has a nearer neighbour");
            path.push(at);
        }
        path.reverse();
        path
    }

    pub fn open_neighbours(&self, pos: TilePos) -> impl Iterator<Item = TilePos> + '_ {
        DIRECTIONS.into_iter().filter_map(move |(dx, dy)| {
            let (x, y) = (pos.x as i32 + dx, pos.y as i32 + dy);
            (!self.tile(x, y).is_wall()).then_some(TilePos {
                x: x as u32,
                y: y as u32,
            })
        })
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn size(&self) -> MazeSize {
        self.size
    }

    pub fn exit(&self) -> TilePos {
        self.exit
    }

    /// All tiles, row by row.
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        let n = self.size.tiles() as i32;
        (0..n).contains(&x) && (0..n).contains(&y)
    }

    /// The tile at a position. Everything outside the grid counts as wall.
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if self.contains(x, y) {
            self.tiles[(y as u32 * self.size.tiles() + x as u32) as usize]
        } else {
            Tile::Wall(WallVariant::Plain)
        }
    }

    fn index(&self, pos: TilePos) -> usize {
        (pos.y * self.size.tiles() + pos.x) as usize
    }

    fn set(&mut self, pos: TilePos, tile: Tile) {
        let i = self.index(pos);
        self.tiles[i] = tile;
    }

    // snippet: digest
    /// A fingerprint of the whole maze (32-bit FNV-1a), used to prove that two
    /// platforms built the same one.
    pub fn digest(&self) -> u32 {
        let n = self.size.tiles();
        let header = [n, Self::START.x, Self::START.y, self.exit.x, self.exit.y];
        header
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .chain(self.tiles.iter().map(|tile| tile.code()))
            .fold(0x811c_9dc5, |hash, byte| {
                (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
            })
    }
    // end snippet: digest
}
