//! How long the graphics card takes to trace a frame.
//!
//! `cargo run --release -p app --example timing` traces 120 frames at
//! 1280x720 for each case and prints the mean time. Without a graphics card it
//! says so and stops.

use std::time::Instant;

use game_core::biobots::{tile_of, Blob, Worm};
use game_core::effects::{MAX_PARTICLES, MAX_SCORCHES};
use game_core::rng::Rng;
use game_core::{Game, GameOptions, GameState, Input, MazeSize, Tile, Vec3, TILE_SIZE};
use renderer::{Gpu, Tracer, View};

const FRAMES: u32 = 120;
const VIEW: View = View {
    alpha: 1.0,
    dust: true,
};

/// A station with the given number of burn marks and sparks in view.
fn station(marks: usize, sparks: usize) -> Game {
    let mut game = Game::without_biobots(42, MazeSize::default());
    let mut rng = Rng::new(1);
    let at = game.player.position;
    // On the floor and in the air just ahead of the player.
    for i in 0..marks {
        let offset = (i % 8) as f32 * 0.2;
        let point = Vec3::new(at.x + 0.8 + offset, 0.0, at.y - 0.7 + (i / 8) as f32 * 0.2);
        game.arms_mut().effects.scorch(point, Vec3::Y, 0);
    }
    while game.arms().effects.particles().len() < sparks {
        let point = Vec3::new(at.x + 1.5, 1.4, at.y);
        game.arms_mut()
            .effects
            .burst(point, Vec3::new(-1.0, 0.0, 0.0), &mut rng);
    }
    game
}

/// The worst case of Module 6: the largest station with all its biobots,
/// more of them crowded in front of the player, seven glow sticks, a bolt and
/// a shot.
fn crowded() -> Game {
    let size = MazeSize::new(101).unwrap_or_default();
    let mut game = Game::with_options(
        42,
        size,
        GameOptions {
            countdown_seconds: Some(600),
            brain_seed: 5,
            ..GameOptions::default()
        },
    );
    // The open way from the start.
    let heading = game.player.heading();
    let ahead = tile_of(game.player.position + heading * TILE_SIZE);
    let farther = tile_of(game.player.position + heading * TILE_SIZE * 2.0);
    let far = if game.maze.tile(farther.x as i32, farther.y as i32) == Tile::Floor {
        farther
    } else {
        ahead
    };
    for i in 0..7 {
        game.player.yaw += 0.03 * (i as f32 - 3.0);
        game.tick(Input {
            throw: true,
            ..Input::default()
        });
        game.player.yaw -= 0.03 * (i as f32 - 3.0);
        for _ in 0..30 {
            game.tick(Input::default());
        }
    }
    let maze = game.maze.clone();
    let blob = Blob::new(&maze, far, Rng::new(2));
    game.biobots_mut().blobs.insert(0, blob);
    for _ in 0..600 {
        if !game.biobots().bolts().is_empty() || game.state() != GameState::Playing {
            break;
        }
        game.tick(Input::default());
    }
    for i in 0..7 {
        let tile = if i % 2 == 0 { ahead } else { far };
        let worm = Worm::new(&maze, tile, Rng::new(10 + i));
        let blob = Blob::new(&maze, tile, Rng::new(20 + i));
        game.biobots_mut().worms.insert(0, worm);
        game.biobots_mut().blobs.insert(0, blob);
    }
    game.tick(Input {
        fire: true,
        ..Input::default()
    });
    game
}

/// Mean milliseconds to trace one frame and wait for it.
fn measure(gpu: &Gpu, game: &Game) -> Result<f64, String> {
    let mut tracer = Tracer::new(gpu, 1280, 720);
    tracer.set_maze(gpu, &game.maze);
    let frame = || {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        tracer.render(gpu, &mut encoder, game, &VIEW);
        gpu.queue.submit([encoder.finish()]);
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())
    };
    // The first frames pay for setting up.
    for _ in 0..10 {
        frame()?;
    }
    let started = Instant::now();
    for _ in 0..FRAMES {
        frame()?;
    }
    Ok(started.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES))
}

fn main() -> Result<(), String> {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(error) => {
            println!("no timing without a graphics adapter: {error}");
            return Ok(());
        }
    };
    for (name, marks, sparks) in [
        ("hand and gun", 0, 0),
        ("with 64 burn marks", MAX_SCORCHES, 0),
        ("and 128 sparks", MAX_SCORCHES, MAX_PARTICLES),
    ] {
        let game = station(marks, sparks);
        println!("{name:<20} {:.2} ms", measure(&gpu, &game)?);
    }
    let game = crowded();
    println!(
        "{:<20} {:.2} ms  ({} lights, {} bolts, {} sticks, state {:?})",
        "size 101, crowded",
        measure(&gpu, &game)?,
        game.lights().len(),
        game.biobots().bolts().len(),
        game.belt().sticks().len(),
        game.state(),
    );
    Ok(())
}
