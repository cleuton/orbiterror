//! How a run ends when a biobot gets the astronaut.

use game_core::biobots::{centre, tile_of, Blob, Worm};
use game_core::{
    DeathCause, Game, GameOptions, GameState, Input, LightKind, MazeSize, Rng, SoundKind,
    MAX_LIGHTS,
};

fn empty_station(countdown: u32) -> Game {
    let options = GameOptions {
        countdown_seconds: Some(countdown),
        no_biobots: true,
        ..GameOptions::default()
    };
    Game::with_options(42, MazeSize::default(), options)
}

fn worm_on_the_player(game: &mut Game) {
    let tile = tile_of(game.player.position);
    let worm = Worm::new(&game.maze, tile, Rng::new(1));
    game.biobots_mut().worms.push(worm);
}

#[test]
fn a_worm_in_the_players_tile_ends_the_run() {
    let mut game = empty_station(600);
    worm_on_the_player(&mut game);
    worm_on_the_player(&mut game);
    game.tick(Input::default());
    assert_eq!(
        game.state(),
        GameState::Died {
            cause: DeathCause::Worm
        }
    );
    let sounds = game.drain_sounds();
    assert!(sounds.iter().any(|s| s.kind == SoundKind::PlayerDeath));
    assert!(sounds.iter().any(|s| s.kind == SoundKind::WormBurst));
    assert_eq!(
        sounds
            .iter()
            .filter(|s| s.kind == SoundKind::PlayerDeath)
            .count(),
        1
    );
}

#[test]
fn after_death_nothing_moves_and_the_end_waits_two_and_a_half_seconds() {
    let mut game = empty_station(600);
    worm_on_the_player(&mut game);
    let far = game_core::TilePos { x: 19, y: 19 };
    let blob = Blob::new(&game.maze, far, Rng::new(2));
    game.biobots_mut().blobs.push(blob);
    game.tick(Input::default());
    let (position, ticks) = (game.player.position, game.elapsed_ticks());
    let remaining = game.remaining_ticks();
    let blob_at = game.biobots().blobs[0].walker.position();
    let sparks = game.arms().effects.particles().len();
    assert!(sparks > 0);
    for tick in 0..150 {
        assert!(!game.death_finished(), "{tick}");
        game.tick(Input {
            forward: 1.0,
            fire: true,
            throw: true,
            toggle_lantern: true,
            ..Input::default()
        });
    }
    assert!(game.death_finished());
    assert_eq!(game.player.position, position);
    assert!(game.player.lantern_on);
    assert_eq!(
        (game.elapsed_ticks(), game.remaining_ticks()),
        (ticks, remaining)
    );
    assert_eq!(game.biobots().blobs[0].walker.position(), blob_at);
    assert_eq!((game.arms().gun.charges(), game.belt().left()), (6, 7));
    // What was flying went on and fell.
    assert_eq!(game.arms().effects.particles().len(), 0);
    assert_eq!(game.death_look().unwrap().clear, 0.0);
}

#[test]
fn death_wins_over_the_countdown_and_escape_wins_over_death() {
    let mut game = empty_station(1);
    for _ in 0..59 {
        game.tick(Input::default());
    }
    worm_on_the_player(&mut game);
    game.tick(Input::default());
    assert!(matches!(game.state(), GameState::Died { .. }));

    let mut game = empty_station(600);
    let exit = game.maze.exit();
    let front = game.maze.open_neighbours(exit).next().unwrap();
    // A step short of the door, with a blob in the way out.
    let way = (centre(exit) - centre(front)).normalize();
    game.player.position = centre(front) + way * 0.98;
    game.previous_position = game.player.position;
    game.player.yaw = way.y.atan2(way.x);
    let blob = Blob::new(&game.maze, front, Rng::new(2));
    game.biobots_mut().blobs.push(blob);
    game.tick(Input {
        forward: 1.0,
        ..Input::default()
    });
    assert_eq!(game.state(), GameState::Escaped);
}

#[test]
fn nothing_is_heard_of_the_biobots_in_an_empty_station_or_a_dead_one() {
    let mut game = Game::new(42, MazeSize::default());
    let at = game.biobots().worms[0].walker.position();
    assert!(game.ambience(at).worms[0].is_some());
    assert!(game
        .ambience(at)
        .blobs
        .iter()
        .all(|b| b.is_none_or(|b| b.position.distance(at) <= game_core::HEARING_RANGE)));
    game.kill_player(DeathCause::Blob);
    assert!(game.ambience(at).worms[0].is_none());
    let empty = empty_station(600);
    assert!(empty.ambience(at).worms[0].is_none());
}

#[test]
fn never_more_than_sixteen_lights_with_everything_burning() {
    let options = GameOptions {
        countdown_seconds: Some(600),
        no_biobots: true,
        ..GameOptions::default()
    };
    let mut game = Game::with_options(7, MazeSize::new(101).unwrap(), options);
    let tile = tile_of(game.player.position + game.player.heading() * 2.0);
    for i in 0..6 {
        let blob = Blob::new(&game.maze, tile, Rng::new(i));
        game.biobots_mut().blobs.push(blob);
    }
    let mut kinds = Vec::new();
    for tick in 0..2000u32 {
        game.tick(Input {
            throw: tick % 31 == 0,
            fire: tick % 25 == 0,
            ..Input::default()
        });
        // Keep the astronaut alive: only the lights are counted here.
        if game.state() != GameState::Playing {
            break;
        }
        let lights = game.lights();
        assert!(lights.len() <= MAX_LIGHTS);
        assert_eq!(lights[0].kind, LightKind::Exit);
        for light in lights {
            assert!(light.intensity > 0.0 && light.intensity <= 1.0);
            if !kinds.contains(&light.kind) {
                kinds.push(light.kind);
            }
        }
    }
    assert!(kinds.contains(&LightKind::GlowStick), "{kinds:?}");
    assert!(kinds.contains(&LightKind::Telegraph), "{kinds:?}");
}
