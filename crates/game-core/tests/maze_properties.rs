//! Properties that must hold for every maze.

use game_core::{Maze, MazeSize, Tile, TilePos};

fn check(seed: u64, tiles: u32) {
    let size = MazeSize::new(tiles).unwrap();
    let maze = Maze::generate(seed, size);
    let n = tiles as i32;
    let context = format!("seed {seed}, size {tiles}");

    let mut open = 0;
    let mut links = 0;
    let mut exits = 0;
    for y in 0..n {
        for x in 0..n {
            let tile = maze.tile(x, y);
            if x == 0 || y == 0 || x == n - 1 || y == n - 1 {
                assert!(tile.is_wall(), "open border, {context}");
            }
            if x % 2 == 1 && y % 2 == 1 {
                assert!(!tile.is_wall(), "closed cell, {context}");
            }
            if x % 2 == 0 && y % 2 == 0 {
                assert!(tile.is_wall(), "open pillar, {context}");
            }
            if !tile.is_wall() {
                open += 1;
                // Count each pair of touching open tiles once.
                links += u32::from(!maze.tile(x + 1, y).is_wall());
                links += u32::from(!maze.tile(x, y + 1).is_wall());
            }
            exits += u32::from(tile == Tile::Exit);
        }
    }

    // A connected graph with one link fewer than its nodes is a tree, which is
    // exactly "one path between any two cells".
    let distances = maze.distances_from_start();
    let reached = distances.iter().filter(|d| d.is_some()).count() as u32;
    assert_eq!(reached, open, "not connected, {context}");
    assert_eq!(links, open - 1, "has a loop, {context}");
    let cells = ((tiles - 1) / 2).pow(2);
    assert_eq!(open, 2 * cells - 1, "wrong passage count, {context}");

    let exit = maze.exit();
    assert_eq!(exits, 1, "{context}");
    assert_ne!(exit, Maze::START, "{context}");
    assert_eq!(maze.tile(exit.x as i32, exit.y as i32), Tile::Exit);
    assert_eq!(maze.open_neighbours(exit).count(), 1, "{context}");

    let index = |p: TilePos| (p.y * tiles + p.x) as usize;
    let farthest = distances.iter().flatten().max().unwrap();
    assert_eq!(distances[index(exit)].as_ref(), Some(farthest), "{context}");
}

#[test]
fn a_thousand_seeds_give_perfect_mazes() {
    for seed in 0..1000_u64 {
        check(seed, 5);
        check(seed, 21);
    }
    for seed in 0..1000_u64 {
        check(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15), 21);
    }
}

#[test]
fn largest_mazes_are_perfect() {
    for seed in 0..1000_u64 {
        check(seed, 101);
    }
}

#[test]
fn sizes_are_checked() {
    for bad in [0, 1, 3, 4, 6, 20, 102, 103] {
        assert!(MazeSize::new(bad).is_err(), "{bad}");
    }
    for good in [5, 21, 101] {
        assert_eq!(MazeSize::new(good).unwrap().tiles(), good);
    }
    assert_eq!(MazeSize::default().tiles(), 21);
}

#[test]
fn outside_the_grid_is_wall() {
    let maze = Maze::generate(1, MazeSize::default());
    assert!(maze.tile(-1, 1).is_wall());
    assert!(maze.tile(1, 21).is_wall());
}

#[test]
fn every_wall_variant_appears() {
    let maze = Maze::generate(3, MazeSize::default());
    for code in 1..=4 {
        assert!(maze.tiles().iter().any(|t| t.code() == code), "{code}");
    }
}

/// Timing only means something in an optimised build.
#[test]
fn generation_time() {
    let size = MazeSize::new(101).unwrap();
    let start = std::time::Instant::now();
    let maze = Maze::generate(42, size);
    let elapsed = start.elapsed();
    assert!(!maze.tiles().is_empty());
    if !cfg!(debug_assertions) {
        assert!(elapsed.as_millis() < 50, "took {elapsed:?}");
    }
}
