//! How long the brains of the biobots take in one tick.
//!
//! `cargo run --release -p game-core --example brain` walks about the largest
//! station and prints the mean and the worst time.

use std::sync::OnceLock;
use std::time::Instant;

use game_core::{Game, GameOptions, GameState, Input, MazeSize};

/// The game itself has no clock; the program that runs it lends one.
fn micros() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as u64
}

fn main() {
    let size = MazeSize::new(101).unwrap_or_default();
    let (mut total, mut worst, mut ticks) = (0u64, 0u64, 0u64);
    let mut count = (0, 0);
    for seed in 0..20 {
        let mut game = Game::with_options(
            seed,
            size,
            GameOptions {
                countdown_seconds: Some(900),
                brain_seed: seed,
                clock: Some(micros),
                ..GameOptions::default()
            },
        );
        count = game.biobots().live();
        for tick in 0..3600u32 {
            if tick % 120 == 0 {
                game.player.look(700.0, 0.0);
            }
            game.tick(Input {
                forward: 1.0,
                run: tick % 600 < 200,
                ..Input::default()
            });
            if game.state() != GameState::Playing {
                break;
            }
            total += game.brain_micros();
            worst = worst.max(game.brain_micros());
            ticks += 1;
        }
    }
    println!(
        "size 101, {} worms and {} blobs, {ticks} ticks: mean {:.1} us, worst {worst} us",
        count.0,
        count.1,
        total as f64 / ticks.max(1) as f64
    );
}
