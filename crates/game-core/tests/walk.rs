//! Long random walks: the player must never end a tick inside a wall.

use game_core::collision::overlap_depth;
use game_core::player::RADIUS;
use game_core::{FixedStep, Game, Input, MazeSize, Rng, TILE_SIZE};

fn assert_clear(game: &Game, context: &str) {
    let position = game.player.position;
    let depth = overlap_depth(&game.maze, position, RADIUS);
    assert!(depth < 1e-4, "{depth} m inside a wall, {context}");
    let tile = (position / TILE_SIZE).floor();
    assert!(
        !game.maze.tile(tile.x as i32, tile.y as i32).is_wall(),
        "centre inside a wall, {context}"
    );
}

#[test]
fn ten_thousand_random_steps_stay_out_of_walls() {
    for seed in 0..8 {
        for size in [5, 21] {
            let mut game = Game::without_biobots(seed, MazeSize::new(size).unwrap());
            let mut rng = Rng::new(seed + 1000);
            let mut input = Input::default();
            for step in 0..10_000 {
                // Hold each choice for a while so that walls get pushed against.
                if step % 20 == 0 {
                    input = Input {
                        forward: rng.below(3) as f32 - 1.0,
                        strafe: rng.below(3) as f32 - 1.0,
                        run: rng.below(2) == 0,
                        fire: false,
                        pick_up: false,
                        ..Default::default()
                    };
                    game.player.look(rng.range_f32(-900.0, 900.0), 0.0);
                }
                game.tick(input);
                assert_clear(&game, &format!("seed {seed}, size {size}, step {step}"));
            }
        }
    }
}

#[test]
fn a_slow_frame_does_not_tunnel() {
    for heading in 0..16 {
        let mut game = Game::without_biobots(3, MazeSize::default());
        game.player.yaw = heading as f32 * std::f32::consts::TAU / 16.0;
        let run = Input {
            forward: 1.0,
            run: true,
            ..Input::default()
        };
        let mut step = FixedStep::default();
        for frame in 0..50 {
            let (ticks, _) = step.advance(0.2);
            for _ in 0..ticks {
                game.tick(run);
                assert_clear(&game, &format!("heading {heading}, frame {frame}"));
            }
        }
    }
}

#[test]
fn time_and_interpolation_follow_the_ticks() {
    let mut game = Game::without_biobots(1, MazeSize::default());
    let start = game.player.position;
    let forward = Input {
        forward: 1.0,
        ..Input::default()
    };
    game.tick(forward);
    let end = game.player.position;
    assert_eq!(game.interpolated_position(0.0), start);
    assert_eq!(game.interpolated_position(1.0), end);
    for _ in 1..120 {
        game.tick(forward);
    }
    assert!((game.elapsed_seconds() - 2.0).abs() < 1e-9);
}
