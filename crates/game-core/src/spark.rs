//! Sparks from broken wires: when they burn and how brightly.

use glam::{Vec2, Vec3};

use crate::maze::{Maze, Tile, TilePos, WallVariant, DIRECTIONS, TILE_SIZE};
use crate::rng::Rng;

/// Quiet time between two bursts, in seconds.
const WAIT: (f32, f32) = (2.0, 8.0);
/// Length of one burst, in seconds.
const BURST: (f32, f32) = (0.1, 0.4);
/// Heights a spark can sit at, in metres.
const HEIGHT: (f32, f32) = (1.5, 2.6);
/// Distance from the wall face, so that the light falls on the wall too.
const OUT: f32 = 0.05;
/// Largest distance from the middle of the face, where the torn panel is.
const SIDEWAYS: f32 = 0.4;

/// One broken wire that sparks now and then.
#[derive(Clone, Debug)]
pub struct SparkEmitter {
    position: Vec3,
    rng: Rng,
    /// Time to the next burst.
    wait: f32,
    /// Time left in the current burst; zero when quiet.
    burst: f32,
    /// Length of the current burst.
    length: f32,
    /// Random brightness of this tick, which makes the light stutter.
    flicker: f32,
}

impl SparkEmitter {
    /// One emitter for every broken wire wall that has an open face.
    ///
    /// Each draws from its own random stream. Stream 0 builds the maze, so
    /// nothing that happens here can change it.
    pub fn for_maze(maze: &Maze) -> Vec<Self> {
        let n = maze.size().tiles();
        let tiles = (0..n).flat_map(|y| (0..n).map(move |x| TilePos { x, y }));
        tiles
            .filter(|&pos| {
                maze.tile(pos.x as i32, pos.y as i32) == Tile::Wall(WallVariant::BrokenWires)
            })
            .zip(1u64..)
            .filter_map(|(pos, stream)| Self::on_wall(maze, pos, stream))
            .collect()
    }

    fn on_wall(maze: &Maze, pos: TilePos, stream: u64) -> Option<Self> {
        let mut faces = [(0, 0); 4];
        let mut count = 0;
        for (dx, dy) in DIRECTIONS {
            if maze.tile(pos.x as i32 + dx, pos.y as i32 + dy) == Tile::Floor {
                faces[count] = (dx, dy);
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        let mut rng = Rng::with_stream(maze.seed(), stream);
        let (dx, dy) = faces[rng.below(count as u32) as usize];
        let normal = Vec2::new(dx as f32, dy as f32);
        let along = Vec2::new(-normal.y, normal.x);
        let centre = Vec2::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5) * TILE_SIZE;
        let floor =
            centre + normal * (TILE_SIZE / 2.0 + OUT) + along * rng.range_f32(-SIDEWAYS, SIDEWAYS);
        let height = rng.range_f32(HEIGHT.0, HEIGHT.1);
        let wait = rng.range_f32(WAIT.0, WAIT.1);
        Some(Self {
            position: Vec3::new(floor.x, height, floor.y),
            rng,
            wait,
            burst: 0.0,
            length: 0.0,
            flicker: 0.0,
        })
    }

    // snippet: spark-tick
    /// Advances the timer by `dt` seconds. Returns true on the tick a burst
    /// starts, which is when it can be heard.
    pub fn tick(&mut self, dt: f32) -> bool {
        let mut started = false;
        if self.burst > 0.0 {
            self.burst -= dt;
            if self.burst <= 0.0 {
                self.burst = 0.0;
                self.wait = self.rng.range_f32(WAIT.0, WAIT.1);
            }
        } else {
            self.wait -= dt;
            if self.wait <= 0.0 {
                self.length = self.rng.range_f32(BURST.0, BURST.1);
                self.burst = self.length;
                started = true;
            }
        }
        if self.burst > 0.0 {
            self.flicker = self.rng.range_f32(0.35, 1.0);
        }
        started
    }

    /// Brightness from 0 to 1: it stutters and fades out over the burst.
    pub fn intensity(&self) -> f32 {
        if self.burst > 0.0 {
            self.flicker * (0.3 + 0.7 * self.burst / self.length)
        } else {
            0.0
        }
    }
    // end snippet: spark-tick

    /// How long the current burst lasts, in seconds.
    pub fn burst_length(&self) -> f32 {
        self.length
    }

    pub fn position(&self) -> Vec3 {
        self.position
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maze::MazeSize;

    const DT: f32 = 1.0 / 60.0;

    fn maze() -> Maze {
        Maze::generate(42, MazeSize::default())
    }

    fn history(emitter: &mut SparkEmitter) -> Vec<f32> {
        (0..3000)
            .map(|_| {
                emitter.tick(DT);
                emitter.intensity()
            })
            .collect()
    }

    #[test]
    fn emitters_sit_just_in_front_of_broken_walls() {
        for seed in 0..50 {
            let maze = Maze::generate(seed, MazeSize::default());
            for emitter in SparkEmitter::for_maze(&maze) {
                let p = emitter.position();
                let tile = (Vec2::new(p.x, p.z) / TILE_SIZE).floor().as_ivec2();
                assert_eq!(maze.tile(tile.x, tile.y), Tile::Floor, "seed {seed}");
                assert!((HEIGHT.0..HEIGHT.1).contains(&p.y));
                let behind = DIRECTIONS.into_iter().any(|(dx, dy)| {
                    let wire = Tile::Wall(WallVariant::BrokenWires);
                    maze.tile(tile.x + dx, tile.y + dy) == wire
                });
                assert!(behind, "seed {seed}");
            }
        }
    }

    #[test]
    fn the_same_maze_sparks_the_same_way() {
        let mut a = SparkEmitter::for_maze(&maze());
        let mut b = SparkEmitter::for_maze(&maze());
        assert!(!a.is_empty());
        for (a, b) in a.iter_mut().zip(&mut b) {
            assert_eq!(a.position(), b.position());
            assert_eq!(history(a), history(b));
        }
    }

    #[test]
    fn sparking_leaves_the_maze_unchanged() {
        let maze = maze();
        let before = maze.digest();
        for emitter in &mut SparkEmitter::for_maze(&maze) {
            history(emitter);
        }
        assert_eq!(maze.digest(), before);
        assert_eq!(Maze::generate(42, MazeSize::default()).digest(), before);
    }

    #[test]
    fn tick_tells_exactly_when_a_burst_starts() {
        let mut emitter = SparkEmitter::for_maze(&maze()).swap_remove(0);
        let mut burning = false;
        let mut starts = 0;
        for _ in 0..3000 {
            let started = emitter.tick(DT);
            let now = emitter.intensity() > 0.0;
            assert_eq!(started, now && !burning);
            if started {
                starts += 1;
                assert!((BURST.0..BURST.1).contains(&emitter.burst_length()));
            }
            burning = now;
        }
        assert!(starts > 2);
    }

    #[test]
    fn bursts_are_short_and_pauses_long() {
        let levels = history(&mut SparkEmitter::for_maze(&maze())[0]);
        assert!(levels.iter().all(|&l| (0.0..=1.0).contains(&l)));
        let runs: Vec<(bool, usize)> = levels
            .chunk_by(|a, b| (*a > 0.0) == (*b > 0.0))
            .map(|run| (run[0] > 0.0, run.len()))
            .collect();
        assert!(runs.len() > 4);
        // The last run is cut off by the end of the recording.
        for &(burning, ticks) in &runs[..runs.len() - 1] {
            let seconds = ticks as f32 * DT;
            let (lo, hi) = if burning { BURST } else { WAIT };
            assert!(seconds > lo - 2.0 * DT && seconds < hi + 2.0 * DT);
        }
    }
}
