//! The last minute and the break-up.

use game_core::breaking::{
    break_up_glow, break_up_shake, creak_range, glow_for, shake_for, GLOW_PEAK, SHAKE_PEAK,
};
use game_core::sound::CREAK_SECONDS;
use game_core::{Game, GameOptions, Input, MazeSize, SoundKind};

fn game(countdown: u32) -> Game {
    Game::with_options(
        42,
        MazeSize::default(),
        GameOptions {
            countdown_seconds: Some(countdown),
            map_seed: 1,
            sound_seed: 3,
            effects_seed: 3,
            no_biobots: true,
            ..GameOptions::default()
        },
    )
}

#[test]
fn nothing_happens_before_the_last_minute_and_then_it_only_grows() {
    for left in [60.0, 61.0, 600.0] {
        assert_eq!((shake_for(left), glow_for(left)), (0.0, 0.0));
        assert_eq!(creak_range(left), CREAK_SECONDS);
    }
    let mut previous = (0.0, 0.0, CREAK_SECONDS);
    for tick in (0..3600).rev() {
        let left = tick as f32 / 60.0;
        let (shake, glow, range) = (shake_for(left), glow_for(left), creak_range(left));
        assert!(shake >= previous.0 && glow >= previous.1);
        assert!(range.0 <= previous.2 .0 && range.1 <= previous.2 .1);
        previous = (shake, glow, range);
    }
    assert_eq!(previous, (SHAKE_PEAK, GLOW_PEAK, (2.0, 6.0)));
}

#[test]
fn the_break_up_starts_where_the_last_minute_ends() {
    const { assert!(SHAKE_PEAK > 0.0) };
    assert_eq!(shake_for(0.0), break_up_shake(0.0));
    assert_eq!(glow_for(0.0), break_up_glow(0.0));
    let mut previous = break_up_shake(0.0);
    for tick in 0..=240 {
        let now = break_up_shake(tick as f32 / 60.0);
        assert!(now >= previous);
        previous = now;
    }
    assert_eq!(previous, 1.0);
    assert_eq!(break_up_glow(3.0), GLOW_PEAK);
    assert_eq!(break_up_glow(4.0), 0.0);
}

#[test]
fn the_shaking_does_not_jump_when_the_countdown_ends() {
    let mut game = game(2);
    let mut previous = game.breaking();
    for tick in 0..300 {
        game.tick(Input::default());
        let now = game.breaking();
        // The clock moves on by exactly one tick, also across the end.
        if tick < 360 {
            assert!(
                (now.clock - previous.clock - 1.0 / 60.0).abs() < 1e-9,
                "{tick}"
            );
        }
        // Under a countdown of 2 s the strengths are already near the peak.
        assert!((now.shake - previous.shake).abs() < 0.02, "{tick}");
        if tick < 150 {
            assert!((now.glow - previous.glow).abs() < 0.02, "{tick}");
        }
        previous = now;
    }
}

#[test]
fn shaking_never_moves_the_player() {
    let (mut watched, mut unwatched) = (game(30), game(30));
    let input = Input {
        forward: 1.0,
        strafe: 0.3,
        run: false,
        fire: false,
        pick_up: false,
        ..Default::default()
    };
    for _ in 0..1500 {
        assert!(watched.breaking().shake > 0.0);
        watched.tick(input);
        unwatched.tick(input);
        assert_eq!(watched.player.position, unwatched.player.position);
        assert_eq!(watched.player.yaw, unwatched.player.yaw);
    }
}

#[test]
fn a_run_that_ends_well_is_calm() {
    let mut game = game(10);
    game.give_up();
    assert_eq!((game.breaking().shake, game.breaking().glow), (0.0, 0.0));
}

/// Ticks at which the metal creaked.
fn creaks(countdown: u32, ticks: u32) -> Vec<u32> {
    let mut game = game(countdown);
    let mut found = Vec::new();
    for tick in 0..ticks {
        game.tick(Input::default());
        if game
            .drain_sounds()
            .iter()
            .any(|e| e.kind == SoundKind::Creak)
        {
            found.push(tick);
        }
    }
    found
}

#[test]
fn creaks_come_closer_together_in_the_last_half_minute() {
    let found = creaks(90, 90 * 60 - 1);
    let late: Vec<_> = found.iter().filter(|&&t| t >= 60 * 60).collect();
    assert!(late.len() >= 3, "{late:?}");
    for pair in late.windows(2) {
        assert!(pair[1] - pair[0] <= 12 * 60, "{late:?}");
    }
}

#[test]
fn creaks_far_from_the_end_keep_their_old_gaps() {
    let found = creaks(600, 300 * 60);
    for pair in found.windows(2) {
        let gap = (pair[1] - pair[0]) as f32 / 60.0;
        assert!((CREAK_SECONDS.0..=CREAK_SECONDS.1).contains(&gap), "{gap}");
    }
    assert!(found.len() > 14);
}
