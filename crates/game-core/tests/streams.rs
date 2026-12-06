//! The map's random numbers must not touch anything else.

use game_core::{Game, GameOptions, GameState, Input, MazeSize};

fn game(seed: u64, map_seed: u64) -> Game {
    Game::with_options(
        seed,
        MazeSize::default(),
        GameOptions {
            countdown_seconds: None,
            map_seed,
            sound_seed: 0,
            effects_seed: 0,
            no_biobots: true,
            ..GameOptions::default()
        },
    )
}

#[test]
fn the_map_generator_cannot_change_the_maze_the_lamps_or_the_countdown() {
    for seed in 0..100 {
        let quiet = game(seed, 1);
        let mut busy = game(seed, 999);
        // Open and close the map many times, so the map generator is used a lot.
        for _ in 0..20 {
            busy.press_map();
            for _ in 0..1000 {
                busy.tick(Input::default());
            }
            busy.press_map();
        }
        assert_eq!(busy.maze.digest(), quiet.maze.digest());
        assert_eq!(busy.lamps().all(), quiet.lamps().all());
        assert_eq!(busy.total_seconds(), quiet.total_seconds());
    }
}

#[test]
fn lamps_do_not_change_the_maze() {
    // The maze digests are checked against Module 1's golden file in the
    // determinism test; here the lamps are only required to leave a maze
    // exactly as the maze generator alone makes it.
    for seed in 0..100 {
        let alone = game_core::Maze::generate(seed, MazeSize::default());
        assert_eq!(game(seed, 0).maze.digest(), alone.digest());
    }
}

#[test]
fn biobots_change_no_other_random_sequence() {
    for seed in 0..20 {
        let with = |no_biobots| {
            Game::with_options(
                seed,
                MazeSize::default(),
                GameOptions {
                    countdown_seconds: Some(120),
                    map_seed: 3,
                    sound_seed: 5,
                    effects_seed: 7,
                    brain_seed: 11,
                    no_biobots,
                    clock: None,
                },
            )
        };
        let (mut alive, mut empty) = (with(false), with(true));
        assert_ne!(alive.biobots().live(), (0, 0));
        assert_eq!(alive.maze.digest(), empty.maze.digest());
        assert_eq!(alive.total_seconds(), empty.total_seconds());
        assert_eq!(alive.arms().refills.all(), empty.arms().refills.all());
        alive.press_map();
        empty.press_map();
        for tick in 0..1800 {
            // Walking about makes the worms act; the lantern draws the blobs.
            let input = Input {
                forward: if tick % 200 < 120 { 1.0 } else { 0.0 },
                strafe: if tick % 90 < 30 { 1.0 } else { 0.0 },
                ..Input::default()
            };
            if tick % 90 == 0 {
                alive.player.look(500.0, 0.0);
                empty.player.look(500.0, 0.0);
            }
            alive.tick(input);
            empty.tick(input);
            if alive.state() != GameState::Playing {
                break;
            }
            assert_eq!(alive.lamps().all(), empty.lamps().all(), "tick {tick}");
            assert_eq!(alive.map(), empty.map(), "tick {tick}");
            assert_eq!(alive.active_sparks(), empty.active_sparks(), "tick {tick}");
            // Everything heard with no biobots is heard just the same.
            let mut heard = alive.drain_sounds();
            for sound in empty.drain_sounds() {
                let at = heard.iter().position(|s| *s == sound);
                heard.remove(at.unwrap_or_else(|| panic!("tick {tick}: {sound:?}")));
            }
        }
    }
}
