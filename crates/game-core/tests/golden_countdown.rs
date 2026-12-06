//! The countdown of the mazes up to the default size stays as it was in
//! Module 3: bigger mazes may change the rule, these may not.
//!
//! Run with `BLESS=1` to write the file again, which is only right when the
//! countdown of these sizes is meant to change.

use std::fmt::Write as _;

use game_core::{Game, MazeSize};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden_countdown.txt");

#[test]
fn countdowns_up_to_the_default_size_are_those_of_version_0_3_0() {
    let mut text = String::new();
    for size in (5..=21).step_by(2) {
        for seed in 0..100 {
            let game = Game::new(seed, MazeSize::new(size).unwrap());
            writeln!(text, "{size} {seed} {}", game.total_seconds()).unwrap();
        }
    }
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(GOLDEN, &text).unwrap();
    }
    let golden = std::fs::read_to_string(GOLDEN).unwrap();
    assert_eq!(text, golden);
}
