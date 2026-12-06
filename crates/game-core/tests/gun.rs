//! The ray gun: one press, one shot, six charges.

use game_core::gun::{EMPTY_TICKS, SHOT_COOLDOWN_TICKS};
use game_core::hit::cast;
use game_core::{
    Game, GameOptions, GameState, Input, Maze, MazeSize, Refill, SoundKind, Vec2, MAX_CHARGES,
    TILE_SIZE,
};

fn game(countdown: u32) -> Game {
    Game::with_options(
        42,
        MazeSize::default(),
        GameOptions {
            countdown_seconds: Some(countdown),
            map_seed: 1,
            sound_seed: 2,
            effects_seed: 3,
            no_biobots: true,
            ..GameOptions::default()
        },
    )
}

fn fire() -> Input {
    Input {
        fire: true,
        ..Input::default()
    }
}

fn pick_up() -> Input {
    Input {
        pick_up: true,
        ..Input::default()
    }
}

fn wait(game: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        game.tick(Input::default());
    }
}

fn kinds(game: &mut Game) -> Vec<SoundKind> {
    game.drain_sounds()
        .into_iter()
        .map(|e| e.kind)
        .filter(|k| {
            matches!(
                k,
                SoundKind::Shot | SoundKind::Impact | SoundKind::DryClick | SoundKind::PickUp
            )
        })
        .collect()
}

/// Fires until the gun is empty.
fn empty(game: &mut Game) {
    for _ in 0..MAX_CHARGES {
        game.tick(fire());
        wait(game, SHOT_COOLDOWN_TICKS);
    }
    game.drain_sounds();
}

#[test]
fn one_press_is_one_shot_along_the_view() {
    let mut game = game(600);
    game.player.pitch = 0.2;
    let seen = game.camera(game.player.position);
    assert_eq!(game.arms().gun.charges(), MAX_CHARGES);
    game.tick(fire());
    assert_eq!(game.arms().gun.charges(), MAX_CHARGES - 1);
    let shot = *game.arms().last_shot().unwrap();
    assert_eq!((shot.origin, shot.direction), (seen.eye, seen.forward));
    assert_eq!(shot.hit, cast(&game.maze, seen.eye, seen.forward));
    assert_eq!(kinds(&mut game), [SoundKind::Shot, SoundKind::Impact]);
    wait(&mut game, 120);
    assert_eq!(game.arms().gun.charges(), MAX_CHARGES - 1);
}

#[test]
fn presses_during_the_recharge_do_nothing_at_all() {
    let mut game = game(600);
    game.tick(fire());
    game.drain_sounds();
    for _ in 1..SHOT_COOLDOWN_TICKS {
        game.tick(fire());
    }
    assert_eq!(game.arms().gun.charges(), MAX_CHARGES - 1);
    assert_eq!(kinds(&mut game), []);
    game.tick(fire());
    assert_eq!(game.arms().gun.charges(), MAX_CHARGES - 2);
}

#[test]
fn the_seventh_press_only_clicks_and_warns() {
    let mut game = game(600);
    empty(&mut game);
    assert_eq!(game.arms().gun.charges(), 0);
    let before = *game.arms().last_shot().unwrap();
    game.tick(fire());
    assert_eq!(kinds(&mut game), [SoundKind::DryClick]);
    assert_eq!(*game.arms().last_shot().unwrap(), before);
    assert_eq!(game.arms().gun.empty_ticks(), EMPTY_TICKS);
    wait(&mut game, EMPTY_TICKS);
    assert_eq!(game.arms().gun.empty_ticks(), 0);
}

#[test]
fn a_shot_in_the_last_minute_follows_the_shaken_view() {
    let mut game = game(20);
    wait(&mut game, 15 * 60);
    let seen = game.camera(game.player.position);
    assert_ne!(seen.forward, game.player.view_direction());
    game.tick(fire());
    let shot = game.arms().last_shot().unwrap();
    assert_eq!((shot.origin, shot.direction), (seen.eye, seen.forward));
}

#[test]
fn no_shot_once_the_run_is_over() {
    // The tick on which the countdown reaches zero.
    let mut at_zero = game(1);
    wait(&mut at_zero, 59);
    at_zero.tick(fire());
    assert_eq!(at_zero.state(), GameState::Destroyed);
    assert!(at_zero.arms().last_shot().is_none());
    at_zero.tick(fire());
    assert!(at_zero.arms().last_shot().is_none());

    // The tick on which the player reaches the exit.
    let mut escaping = game(600);
    let exit = escaping.maze.exit();
    escaping.player.position = Vec2::new(exit.x as f32 + 0.5, exit.y as f32 + 0.5) * TILE_SIZE;
    escaping.tick(fire());
    assert_eq!(escaping.state(), GameState::Escaped);
    assert!(escaping.arms().last_shot().is_none());

    let mut given_up = game(600);
    given_up.give_up();
    given_up.tick(fire());
    assert!(given_up.arms().last_shot().is_none());
    assert_eq!(given_up.arms().gun.charges(), MAX_CHARGES);
}

/// Hangs one refill on the west wall of the start tile and faces it.
fn facing_a_refill(game: &mut Game) {
    let west = 3;
    game.arms_mut().refills.set(vec![Refill {
        floor: Maze::START,
        side: west,
        phase: 0,
        taken: false,
    }]);
    game.player.yaw = std::f32::consts::PI;
}

#[test]
fn a_refill_gives_three_charges_up_to_a_full_gun() {
    let mut game = game(600);
    facing_a_refill(&mut game);
    assert_eq!(game.refill_in_reach(), Some(0));

    // A full gun leaves it where it is.
    game.tick(pick_up());
    assert_eq!(game.arms().refills.left(), 1);
    assert_eq!(kinds(&mut game), []);

    empty(&mut game);
    assert_eq!(game.arms().refills.left(), 1, "firing never takes it");
    game.tick(pick_up());
    assert_eq!(game.arms().gun.charges(), 3);
    assert_eq!(game.arms().refills.left(), 0);
    assert_eq!(kinds(&mut game), [SoundKind::PickUp]);
    assert_eq!(game.refill_in_reach(), None);
    game.tick(pick_up());
    assert_eq!(game.arms().gun.charges(), 3);
    assert_eq!(kinds(&mut game), []);

    facing_a_refill(&mut game);
    game.tick(fire());
    wait(&mut game, SHOT_COOLDOWN_TICKS);
    game.tick(fire());
    wait(&mut game, SHOT_COOLDOWN_TICKS);
    game.arms_mut().gun.refill();
    assert_eq!(game.arms().gun.charges(), 4);
    game.tick(pick_up());
    assert_eq!(game.arms().gun.charges(), MAX_CHARGES);
}

/// Shots must not change anything else that is random in a run.
#[test]
fn fifty_shots_leave_every_other_random_thing_as_it_was() {
    let (mut quiet, mut loud) = (game(600), game(600));
    for tick in 0..50 * 30u32 {
        if tick % 400 == 0 {
            quiet.press_map();
            loud.press_map();
        }
        let mut input = Input::default();
        if tick % 30 == 0 {
            loud.arms_mut().gun.refill();
            input.fire = true;
        }
        quiet.tick(Input::default());
        loud.tick(input);
        assert_eq!(quiet.map(), loud.map());
        assert_eq!(quiet.active_sparks(), loud.active_sparks());
        let (mut a, mut b) = (Vec::new(), Vec::new());
        quiet.lamp_states(&mut a);
        loud.lamp_states(&mut b);
        assert_eq!(a, b);
        let station = |game: &mut Game| {
            game.drain_sounds()
                .into_iter()
                .filter(|e| !matches!(e.kind, SoundKind::Shot | SoundKind::Impact))
                .collect::<Vec<_>>()
        };
        assert_eq!(station(&mut quiet), station(&mut loud));
    }
    assert!(loud.arms().effects.scorches().len() >= 50);
}
