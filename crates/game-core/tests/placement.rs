//! How many biobots a station has, and where they start.

use std::collections::VecDeque;

use game_core::biobots::place::count_per_kind;
use game_core::biobots::{floor_neighbours, SPAWN_MIN_FROM_START, SPAWN_SPACING};
use game_core::{Biobots, Maze, MazeSize, Tile, TilePos};

fn starts(bots: &Biobots) -> (Vec<TilePos>, Vec<TilePos>) {
    (
        bots.worms.iter().map(|w| w.walker.from).collect(),
        bots.blobs.iter().map(|b| b.walker.from).collect(),
    )
}

/// Steps along the corridors from one tile to another.
fn steps(maze: &Maze, from: TilePos, to: TilePos) -> u32 {
    let mut seen = vec![from];
    let mut queue = VecDeque::from([(from, 0)]);
    while let Some((tile, d)) = queue.pop_front() {
        if tile == to {
            return d;
        }
        for next in floor_neighbours(maze, tile) {
            if !seen.contains(&next) {
                seen.push(next);
                queue.push_back((next, d + 1));
            }
        }
    }
    u32::MAX
}

#[test]
fn two_of_each_in_the_usual_station_and_more_in_bigger_ones() {
    let count = |tiles| count_per_kind(MazeSize::new(tiles).unwrap());
    assert_eq!(
        (count(5), count(11), count(21), count(41), count(101)),
        (1, 1, 2, 4, 10)
    );
    let maze = Maze::generate(42, MazeSize::default());
    let bots = Biobots::place(&maze, 1);
    assert_eq!(bots.live(), (2, 2));
}

#[test]
fn never_near_the_start_the_exit_or_each_other() {
    for tiles in (5..=101).step_by(2) {
        let size = MazeSize::new(tiles).unwrap();
        for seed in 0..100 {
            let maze = Maze::generate(seed, size);
            let from_start = maze.distances_from_start();
            let (worms, blobs) = starts(&Biobots::place(&maze, 3));
            let wanted = count_per_kind(size);
            assert!(worms.len() <= wanted && blobs.len() <= wanted);
            assert!(worms.len() >= blobs.len() && worms.len() <= blobs.len() + 1);
            if tiles >= 21 {
                assert_eq!(
                    (worms.len(), blobs.len()),
                    (wanted, wanted),
                    "{tiles} {seed}"
                );
            }
            let all: Vec<TilePos> = worms.iter().chain(&blobs).copied().collect();
            let exit = maze.exit();
            for (i, &tile) in all.iter().enumerate() {
                assert_eq!(maze.tile(tile.x as i32, tile.y as i32), Tile::Floor);
                assert!(
                    from_start[(tile.y * tiles + tile.x) as usize].unwrap() >= SPAWN_MIN_FROM_START
                );
                assert!(tile.x.abs_diff(exit.x) + tile.y.abs_diff(exit.y) > 1);
                // Checking every pair of the largest stations takes too long.
                if tiles <= 41 || seed < 5 {
                    for &other in &all[i + 1..] {
                        assert!(steps(&maze, tile, other) >= SPAWN_SPACING);
                    }
                }
            }
        }
    }
}

#[test]
fn the_same_maze_starts_them_in_the_same_places_whatever_the_brains() {
    for seed in 0..20 {
        let maze = Maze::generate(seed, MazeSize::default());
        assert_eq!(
            starts(&Biobots::place(&maze, 1)),
            starts(&Biobots::place(&maze, 2))
        );
    }
}
