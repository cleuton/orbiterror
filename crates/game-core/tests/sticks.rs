//! Glow sticks: the belt, the flight, the bounces and the light.

use game_core::biobots::{centre, tile_of};
use game_core::sticks::{
    StickEvent, NO_STICKS_TICKS, STICK_LIT_AFTER_STOP, STICK_SPEED, THROW_COOLDOWN,
};
use game_core::{Belt, Maze, MazeSize, Player, Rng, Tile, TilePos, Vec2, GLOW_STICKS, TILE_SIZE};

/// A room of 3 x 3 tiles with walls all round.
fn room() -> Maze {
    Maze::from_rows(&["#####", "#...#", "#...#", "#...#", "#####"])
}

fn player_at(maze: &Maze, tile: TilePos, yaw: f32) -> Player {
    let mut player = Player::at_start(maze);
    player.position = centre(tile);
    player.yaw = yaw;
    player
}

fn open(maze: &Maze, p: Vec2) -> bool {
    let t = tile_of(p);
    maze.tile(t.x as i32, t.y as i32) == Tile::Floor
}

#[test]
fn seven_sticks_a_pause_between_throws_and_a_warning_when_empty() {
    let maze = room();
    let player = player_at(&maze, TilePos { x: 2, y: 2 }, 0.3);
    let mut belt = Belt::default();
    assert_eq!((belt.left(), GLOW_STICKS), (7, 7));
    assert_eq!(belt.throw(&maze, &player, 0).len(), 1);
    assert!(belt.throw(&maze, &player, 0).is_empty(), "too soon");
    assert_eq!(belt.left(), 6);
    for tick in 1..=u64::from(THROW_COOLDOWN) * 8 {
        belt.tick(&maze, tick);
        belt.throw(&maze, &player, tick);
    }
    assert_eq!((belt.left(), belt.sticks().len()), (0, 7));
    // The last of those presses warned; let the warning run out.
    for tick in 1000..1000 + u64::from(NO_STICKS_TICKS) {
        belt.tick(&maze, tick);
    }
    assert_eq!(belt.empty_ticks(), 0);
    assert!(belt.throw(&maze, &player, 2000).is_empty());
    assert_eq!(belt.empty_ticks(), NO_STICKS_TICKS);
}

#[test]
fn it_bounces_off_every_face_like_a_billiard_ball_and_loses_speed() {
    let maze = room();
    // East, south, west, north, and a slanted throw.
    use std::f32::consts::{FRAC_PI_2, PI};
    for yaw in [0.0f32, FRAC_PI_2, PI, -FRAC_PI_2, 0.5] {
        let player = player_at(&maze, TilePos { x: 2, y: 2 }, yaw);
        let mut belt = Belt::default();
        belt.throw(&maze, &player, 0);
        let mut bounced = false;
        for tick in 1..200 {
            let before = belt.sticks()[0].velocity;
            let events = belt.tick(&maze, tick);
            let after = belt.sticks()[0].velocity;
            assert!(open(&maze, belt.sticks()[0].position));
            let hit = events
                .iter()
                .any(|e| matches!(e, StickEvent::Bounce { .. }));
            if hit && !bounced && belt.sticks()[0].moving() {
                bounced = true;
                // The part across the face turns round; the other keeps going.
                let flipped_x = before.x * after.x < 0.0;
                let flipped_y = before.y * after.y < 0.0;
                assert!(flipped_x ^ flipped_y, "{yaw}: {before} {after}");
                assert!(after.length() < 0.61 * before.length());
            }
        }
        assert!(bounced, "{yaw}");
        assert!(!belt.sticks()[0].moving());
    }
}

#[test]
fn a_throw_against_a_wall_bounces_at_once_and_never_starts_inside() {
    let maze = room();
    // As near to the east wall as a player can stand.
    let mut player = player_at(&maze, TilePos { x: 3, y: 2 }, 0.0);
    player.position.x = 4.0 * TILE_SIZE - 0.3;
    let mut belt = Belt::default();
    belt.throw(&maze, &player, 0);
    let stick = belt.sticks()[0];
    assert!(open(&maze, stick.position));
    assert!(stick.velocity.x < 0.0 && stick.velocity.x.abs() < STICK_SPEED);
}

#[test]
fn ten_thousand_throws_never_put_a_stick_in_a_wall_and_each_goes_out() {
    let mut rng = Rng::new(9);
    for seed in 0..20 {
        let maze = Maze::generate(seed, MazeSize::default());
        for _ in 0..500 {
            let x = 1 + 2 * rng.below(10);
            let y = 1 + 2 * rng.below(10);
            let mut player = player_at(&maze, TilePos { x, y }, rng.range_f32(0.0, 6.3));
            if maze.tile(x as i32, y as i32) != Tile::Floor {
                continue;
            }
            player.position += Vec2::new(rng.range_f32(-0.6, 0.6), rng.range_f32(-0.6, 0.6));
            let mut belt = Belt::default();
            belt.throw(&maze, &player, 0);
            let mut stopped_at = None;
            for tick in 1..600 {
                belt.tick(&maze, tick);
                let stick = belt.sticks()[0];
                assert!(open(&maze, stick.position), "seed {seed}: {stick:?}");
                if let Some(stop) = stick.stopped {
                    stopped_at = Some(stop);
                    assert_eq!(stick.light(tick) > 0.0, tick < stop + STICK_LIT_AFTER_STOP);
                }
            }
            assert!(stopped_at.is_some_and(|stop| stop < 150));
        }
    }
}

#[test]
fn it_falls_to_the_floor_and_snaps_alight_there() {
    let maze = room();
    let player = player_at(&maze, TilePos { x: 2, y: 2 }, 0.0);
    let mut belt = Belt::default();
    belt.throw(&maze, &player, 10);
    assert!((belt.sticks()[0].height(10) - 1.3).abs() < 1e-5);
    let mut lit = Vec::new();
    for tick in 11..200 {
        if belt
            .tick(&maze, tick)
            .iter()
            .any(|e| matches!(e, StickEvent::Lit { .. }))
        {
            lit.push(tick);
        }
    }
    assert_eq!(lit, vec![28]);
    assert!(belt.sticks()[0].height(28) < 0.05);
}
