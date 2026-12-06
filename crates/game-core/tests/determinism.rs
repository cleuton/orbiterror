//! The recorded fingerprints in `golden.txt` must never change by accident.

use game_core::{Maze, MazeSize};

#[test]
fn mazes_match_the_recorded_fingerprints() {
    let mut checked = 0;
    for line in include_str!("golden.txt").lines() {
        let mut fields = line.split_whitespace();
        let mut next = || fields.next().expect("three fields per line");
        let seed: u64 = next().parse().unwrap();
        let size = MazeSize::new(next().parse().unwrap()).unwrap();
        let digest: u32 = next().parse().unwrap();
        assert_eq!(Maze::generate(seed, size).digest(), digest, "{line}");
        checked += 1;
    }
    assert_eq!(checked, 15);
}

#[test]
fn different_seeds_give_different_mazes() {
    let size = MazeSize::default();
    assert_ne!(Maze::generate(1, size), Maze::generate(2, size));
}
