//! What one shot leaves behind, and the lights it brings.

use game_core::effects::{MAX_PARTICLES, MAX_SCORCHES};
use game_core::gun::{BEAM_TICKS, FLASH_TICKS, IMPACT_TICKS, SHOT_COOLDOWN_TICKS};
use game_core::{
    Effects, Game, GameOptions, GameState, Input, LightKind, MazeSize, Refill, Rng, Vec3,
    MAX_LIGHTS,
};

fn game(size: u32, countdown: u32) -> Game {
    Game::with_options(
        42,
        MazeSize::new(size).unwrap(),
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

const FIRE: Input = Input {
    forward: 0.0,
    strafe: 0.0,
    run: false,
    fire: true,
    pick_up: false,
    throw: false,
    toggle_lantern: false,
};

fn count(game: &Game, kind: LightKind) -> usize {
    game.lights().iter().filter(|l| l.kind == kind).count()
}

#[test]
fn flash_beam_and_glow_last_their_ticks() {
    let mut game = game(21, 600);
    game.tick(FIRE);
    let (mut flash, mut beam, mut glow) = (0, 0, 0);
    for _ in 0..30 {
        flash += count(&game, LightKind::Flash) as u32;
        glow += count(&game, LightKind::Impact) as u32;
        beam += u32::from(game.beam(game.player.position).is_some());
        game.tick(Input::default());
    }
    assert_eq!((flash, beam, glow), (FLASH_TICKS, BEAM_TICKS, IMPACT_TICKS));
}

#[test]
fn a_shot_leaves_a_mark_on_the_face_it_hit_and_throws_sparks() {
    let mut game = game(21, 600);
    game.tick(FIRE);
    let hit = game.arms().last_shot().unwrap().hit;
    let effects = &game.arms().effects;
    let marks: Vec<_> = effects.scorches().collect();
    assert_eq!(marks.len(), 1);
    assert_eq!((marks[0].point, marks[0].normal), (hit.point, hit.normal));
    let sparks = effects.particles().len();
    assert!((12..=20).contains(&sparks));
    // All gone within 0.8 s.
    for _ in 0..48 {
        game.tick(Input::default());
    }
    assert_eq!(game.arms().effects.particles().len(), 0);
    assert_eq!(game.arms().effects.scorches().len(), 1);
}

#[test]
fn the_oldest_mark_and_spark_make_room() {
    let mut effects = Effects::default();
    let mut rng = Rng::new(1);
    for i in 0..=MAX_SCORCHES {
        effects.scorch(Vec3::new(i as f32, 1.0, 0.0), Vec3::X, i as u64);
        effects.burst(Vec3::new(1.0, 1.0, 1.0), Vec3::X, &mut rng);
        assert!(effects.particles().len() <= MAX_PARTICLES);
    }
    assert_eq!(effects.scorches().len(), MAX_SCORCHES);
    assert_eq!(effects.scorches().next().unwrap().born, 1);
}

#[test]
fn sparks_leave_the_face_and_end_at_the_floor() {
    let mut rng = Rng::new(9);
    for normal in [Vec3::X, Vec3::NEG_Y, Vec3::Y, Vec3::NEG_Z] {
        let mut effects = Effects::default();
        let point = Vec3::new(3.0, if normal == Vec3::Y { 0.0 } else { 1.0 }, 3.0);
        effects.burst(point, normal, &mut rng);
        assert!(effects.particles().all(|p| p.velocity.dot(normal) > 0.0));
        for _ in 0..60 {
            effects.tick(1.0 / 60.0);
            assert!(effects.particles().all(|p| p.position.y > 0.0));
        }
        assert_eq!(effects.particles().len(), 0);
    }
}

#[test]
fn the_shot_before_zero_does_not_freeze_on_the_screen() {
    let mut game = game(21, 1);
    for _ in 0..58 {
        game.tick(Input::default());
    }
    game.tick(FIRE);
    game.tick(Input::default());
    assert_eq!(game.state(), GameState::Destroyed);
    for _ in 0..60 {
        game.tick(Input::default());
    }
    assert!(game.beam(game.player.position).is_none());
    assert_eq!(count(&game, LightKind::Flash), 0);
    assert_eq!(game.arms().effects.particles().len(), 0);
}

#[test]
fn a_new_run_is_clean() {
    let game = game(21, 600);
    assert_eq!(game.arms().effects.scorches().len(), 0);
    assert_eq!(game.arms().effects.particles().len(), 0);
}

#[test]
fn the_lights_come_in_order_and_never_more_than_sixteen() {
    let mut game = game(101, 600);
    // Three refills right by the player, two of them wanted.
    let floor = game_core::Maze::START;
    game.arms_mut().refills.set(
        (0..3)
            .map(|side| Refill {
                floor,
                side,
                phase: 0,
                taken: false,
            })
            .collect(),
    );
    let mut fullest = 0;
    for tick in 0..300u32 {
        let fire = tick % SHOT_COOLDOWN_TICKS == 0;
        if fire {
            game.arms_mut().gun.refill();
        }
        game.tick(Input {
            fire,
            ..Input::default()
        });
        let kinds: Vec<_> = game.lights().iter().map(|l| l.kind).collect();
        assert!(kinds.len() <= MAX_LIGHTS);
        let rank = |k: &LightKind| match k {
            LightKind::Exit => 0,
            LightKind::Explosion => 1,
            LightKind::Flash => 2,
            LightKind::Impact => 3,
            LightKind::Bolt => 4,
            LightKind::Telegraph => 5,
            LightKind::GlowStick => 6,
            LightKind::Spark => 7,
            LightKind::Refill => 8,
            LightKind::Lamp => 9,
        };
        assert!(
            kinds.windows(2).all(|w| rank(&w[0]) <= rank(&w[1])),
            "{kinds:?}"
        );
        let refills = kinds.iter().filter(|&&k| k == LightKind::Refill).count();
        // On for 30 ticks, off for 30, by the count of ticks alone.
        let lit = (game.animation_tick() / 30).is_multiple_of(2);
        assert_eq!(refills, if lit { 2 } else { 0 });
        fullest = fullest.max(kinds.len());
    }
    assert!(fullest >= 8);

    for index in 0..3 {
        game.arms_mut().refills.take(index);
    }
    for _ in 0..60 {
        game.tick(Input::default());
        assert_eq!(count(&game, LightKind::Refill), 0);
    }
}

#[test]
fn the_fixture_bytes_say_where_which_way_lit_and_taken() {
    let mut game = game(21, 600);
    let mut bytes = Vec::new();
    game.fixtures(&mut bytes);
    assert_eq!(bytes.iter().filter(|&&b| b != 0).count(), 4);
    let first = game.arms().refills.all()[0];
    let at = (first.floor.y * 21 + first.floor.x) as usize;
    assert_eq!(bytes[at] & 7, first.side as u8 + 1);
    assert_eq!(bytes[at] & 8 != 0, first.lit(0));
    assert_eq!(bytes[at] & 16, 0);
    game.arms_mut().refills.take(0);
    game.fixtures(&mut bytes);
    assert_eq!(bytes[at], (first.side as u8 + 1) | 16);
}
