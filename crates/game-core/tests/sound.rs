//! What the station sounds like, as far as the rules decide it.

use game_core::biobots::{Blob, Kind, Worm};
use game_core::sound::{
    breathing, roar, CREAK_RADIUS, CREAK_SECONDS, HEARING_RANGE, HINTS_PER_RUN, HINT_METRES,
    HINT_PATH_TILES, HINT_SECONDS, STEADY_BUZZ,
};
use game_core::{
    walls_between, Game, GameOptions, GameState, Input, LampPattern, Maze, MazeSize, SoundEvent,
    SoundKind, Tile, TilePos, Vec2, TILE_SIZE,
};
use game_core::{BiobotId, Rng};

const FORWARD: Input = Input {
    forward: 1.0,
    strafe: 0.0,
    run: false,
    fire: false,
    pick_up: false,
    throw: false,
    toggle_lantern: false,
};
const BACK: Input = Input {
    forward: -1.0,
    strafe: 0.0,
    run: false,
    fire: false,
    pick_up: false,
    throw: false,
    toggle_lantern: false,
};

fn game(seed: u64, size: u32, sound_seed: u64, countdown: u32) -> Game {
    Game::with_options(
        seed,
        MazeSize::new(size).unwrap(),
        GameOptions {
            countdown_seconds: Some(countdown),
            map_seed: 1,
            sound_seed,
            effects_seed: 1,
            no_biobots: true,
            ..GameOptions::default()
        },
    )
}

fn run(game: &mut Game, ticks: u32, input: Input) -> Vec<SoundEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        game.tick(input);
        events.extend(game.drain_sounds());
    }
    events
}

fn footsteps(events: &[SoundEvent]) -> Vec<bool> {
    events
        .iter()
        .filter_map(|e| match e.kind {
            SoundKind::Footstep { left } => Some(left),
            _ => None,
        })
        .collect()
}

fn walls(maze: &Maze, from: Vec2, to: Vec2) -> u32 {
    walls_between(|x, y| maze.tile(x, y).is_wall(), from, to)
}

fn tile_of(position: Vec2) -> TilePos {
    let t = (position / TILE_SIZE).floor();
    TilePos {
        x: t.x as u32,
        y: t.y as u32,
    }
}

/// Path length in tiles between two open tiles.
fn path_tiles(maze: &Maze, from: TilePos, to: TilePos) -> Option<u32> {
    let mut seen = vec![from];
    let mut edge = vec![from];
    for distance in 0.. {
        if edge.contains(&to) {
            return Some(distance);
        }
        let mut next = Vec::new();
        for tile in edge {
            for neighbour in maze.open_neighbours(tile) {
                if !seen.contains(&neighbour) {
                    seen.push(neighbour);
                    next.push(neighbour);
                }
            }
        }
        if next.is_empty() {
            return None;
        }
        edge = next;
    }
    None
}

#[test]
fn ten_metres_of_walking_give_six_footsteps_left_and_right_in_turn() {
    let mut game = game(42, 21, 1, 600);
    let mut events = Vec::new();
    // A metre forward and a metre back, five times: no wall is ever touched.
    for _ in 0..5 {
        events.extend(run(&mut game, 20, FORWARD));
        events.extend(run(&mut game, 20, BACK));
    }
    assert!((game.player.walk_phase - 10.0).abs() < 0.01);
    let steps = footsteps(&events);
    assert_eq!(steps.len(), 6);
    assert!(steps.windows(2).all(|w| w[0] != w[1]));
    assert!(events
        .iter()
        .filter(|e| matches!(e.kind, SoundKind::Footstep { .. }))
        .all(|e| e.position.is_none() && e.walls == 0));
}

#[test]
fn standing_or_pushing_a_wall_makes_no_footstep() {
    let mut game = game(42, 21, 1, 600);
    assert!(footsteps(&run(&mut game, 600, Input::default())).is_empty());
    // Turn until the way ahead is a wall, then walk into it.
    let maze = game.maze.clone();
    for _ in 0..4 {
        let ahead = game.player.position + game.player.heading() * TILE_SIZE;
        let tile = tile_of(ahead);
        if maze.tile(tile.x as i32, tile.y as i32).is_wall() {
            break;
        }
        game.player.yaw += std::f32::consts::FRAC_PI_2;
    }
    run(&mut game, 120, FORWARD);
    assert!(footsteps(&run(&mut game, 600, FORWARD)).is_empty());
}

#[test]
fn the_hum_is_on_and_the_nearest_lamps_buzz_with_their_own_light() {
    for seed in 0..20 {
        let mut game = game(seed, 41, 1, 600);
        for tick in 1..=200u64 {
            game.tick(Input::default());
            let ambience = game.ambience(game.player.position);
            assert_eq!(ambience.hum, 1.0);
            assert_eq!(ambience.roar, 0.0);
            for buzz in ambience.buzz.iter().flatten() {
                let lamp = game.lamps().all()[buzz.lamp as usize];
                assert_ne!(lamp.pattern, LampPattern::Dead);
                let scale = if lamp.pattern == LampPattern::Steady {
                    STEADY_BUZZ
                } else {
                    1.0
                };
                assert_eq!(buzz.level, lamp.brightness(tick) * scale);
                assert!(buzz.position.distance(game.player.position) <= HEARING_RANGE);
                assert_eq!(
                    buzz.walls,
                    walls(&game.maze, game.player.position, buzz.position)
                );
            }
            let used = ambience.buzz.iter().flatten().count();
            let near = game
                .lamps()
                .all()
                .iter()
                .filter(|l| l.pattern != LampPattern::Dead)
                .filter(|l| {
                    let centre = Vec2::new(l.tile.x as f32 + 0.5, l.tile.y as f32 + 0.5);
                    (centre * TILE_SIZE).distance(game.player.position) <= HEARING_RANGE
                })
                .count();
            assert_eq!(used, near.min(4));
        }
    }
}

#[test]
fn sparks_crackle_where_the_wire_is_and_only_within_hearing() {
    let mut heard = 0;
    for seed in 0..10 {
        let mut game = game(seed, 101, 1, 600);
        let ear = game.player.position;
        for event in run(&mut game, 1200, Input::default()) {
            let SoundKind::Spark { seconds } = event.kind else {
                continue;
            };
            heard += 1;
            assert!((0.1..0.4).contains(&seconds));
            let position = event.position.unwrap();
            assert!(position.distance(ear) <= HEARING_RANGE);
            assert_eq!(event.walls, walls(&game.maze, ear, position));
        }
    }
    assert!(heard > 20, "{heard}");
}

#[test]
fn creaks_come_at_random_times_from_walls_near_the_player() {
    let mut game = game(42, 21, 7, 700);
    let mut creaks = Vec::new();
    for tick in 0..36_000u32 {
        game.tick(Input::default());
        for event in game.drain_sounds() {
            if event.kind == SoundKind::Creak {
                creaks.push((tick, event));
            }
        }
    }
    assert!(creaks.len() >= 29, "{}", creaks.len());
    let mut previous = 0;
    let here = tile_of(game.player.position);
    for (tick, event) in creaks {
        let gap = (tick + 1 - previous) as f32 / 60.0;
        assert!(
            (CREAK_SECONDS.0 - 0.02..=CREAK_SECONDS.1 + 0.02).contains(&gap),
            "{gap}"
        );
        previous = tick + 1;
        let position = event.position.unwrap();
        let tile = tile_of(position);
        // Just in front of a wall face, on the floor side.
        assert!(!game.maze.tile(tile.x as i32, tile.y as i32).is_wall());
        assert!([(0.1, 0.0), (-0.1, 0.0), (0.0, 0.1), (0.0, -0.1)]
            .iter()
            .any(|&(dx, dy)| {
                let t = tile_of(position + Vec2::new(dx, dy));
                game.maze.tile(t.x as i32, t.y as i32).is_wall()
            }));
        let reach = CREAK_RADIUS as u32 + 1;
        assert!(tile.x.abs_diff(here.x) <= reach && tile.y.abs_diff(here.y) <= reach);
    }
}

#[test]
fn alien_hints_are_rare_far_and_out_of_sight() {
    let mut total = 0;
    for seed in 0..20 {
        let mut game = game(seed, 41, seed + 100, 700);
        let ear = game.player.position;
        let mut previous = 0;
        let mut count = 0;
        for tick in 1..=36_000u32 {
            game.tick(Input::default());
            for event in game.drain_sounds() {
                if event.kind != SoundKind::Scratch {
                    continue;
                }
                count += 1;
                let gap = (tick - previous) as f32 / 60.0;
                // A gap may be skipped when no tile qualifies, never shortened.
                assert!(gap >= HINT_SECONDS.0 - 0.02, "{gap}");
                if previous == 0 {
                    assert!(gap <= HINT_SECONDS.1 + 0.02, "{gap}");
                }
                previous = tick;
                let position = event.position.unwrap();
                let tile = tile_of(position);
                assert_eq!(game.maze.tile(tile.x as i32, tile.y as i32), Tile::Floor);
                let distance = position.distance(ear);
                assert!((HINT_METRES.0..=HINT_METRES.1).contains(&distance));
                assert!(path_tiles(&game.maze, tile_of(ear), tile).unwrap() >= HINT_PATH_TILES);
                assert!(event.walls >= 1);
                assert_eq!(event.walls, walls(&game.maze, ear, position));
            }
        }
        assert!(count <= HINTS_PER_RUN, "{count}");
        total += count;
    }
    assert!(total >= 20, "{total}");
}

#[test]
fn a_maze_with_nowhere_far_enough_gives_no_hint() {
    let mut game = game(3, 5, 5, 700);
    let events = run(&mut game, 36_000, Input::default());
    assert!(events.iter().all(|e| e.kind != SoundKind::Scratch));
}

#[test]
fn breathing_is_calm_and_then_quickens_towards_zero() {
    let calm = breathing(700.0);
    assert_eq!((calm.period_seconds, calm.level), (4.5, 0.12));
    assert_eq!(breathing(60.0), calm);
    let end = breathing(0.0);
    assert!((end.period_seconds - 1.6).abs() < 1e-5 && (end.level - 0.35).abs() < 1e-5);
    let mut previous = calm;
    for seconds in (0..60).rev() {
        let now = breathing(seconds as f32);
        assert!(now.period_seconds < previous.period_seconds);
        assert!(now.level > previous.level);
        previous = now;
    }
}

#[test]
fn the_roar_grows_with_the_shake_and_stops_at_black() {
    assert_eq!(roar(0.0), 0.0);
    assert_eq!(roar(2.0), 0.25);
    assert!(roar(3.9) > 0.9);
    assert_eq!(roar(4.0), 0.0);
    assert_eq!(roar(60.0), 0.0);
}

#[test]
fn destruction_is_announced_once_and_silences_the_rest() {
    let mut game = game(42, 21, 1, 2);
    let events = run(&mut game, 1800, FORWARD);
    let destroyed: Vec<usize> = (0..events.len())
        .filter(|&i| events[i].kind == SoundKind::Destroyed)
        .collect();
    assert_eq!(destroyed, [events.len() - 1]);
    assert_eq!(game.state(), GameState::Destroyed);
    // Still breaking up: the roar is rising and nobody breathes.
    let mut early = self::game(42, 21, 1, 1);
    run(&mut early, 180, Input::default());
    let ambience = early.ambience(early.player.position);
    assert_eq!((ambience.hum, ambience.roar), (1.0, 0.25));
    assert_eq!(ambience.breathing.level, 0.0);
    // Black picture: silence.
    let after = game.ambience(game.player.position);
    assert_eq!(
        (after.hum, after.roar, after.breathing.level),
        (0.0, 0.0, 0.0)
    );
    assert!(after.buzz.iter().all(Option::is_none));
}

#[test]
fn escaping_is_announced_once_and_turns_the_ambience_off() {
    let mut game = game(42, 21, 1, 600);
    let exit = game.maze.exit();
    let front = game.maze.open_neighbours(exit).next().unwrap();
    let direction = Vec2::new(
        exit.x as f32 - front.x as f32,
        exit.y as f32 - front.y as f32,
    );
    game.player.position = Vec2::new(front.x as f32 + 0.5, front.y as f32 + 0.5) * TILE_SIZE;
    game.player.yaw = direction.y.atan2(direction.x);
    let events = run(&mut game, 900, FORWARD);
    assert_eq!(game.state(), GameState::Escaped);
    let ends = events
        .iter()
        .filter(|e| e.kind == SoundKind::Escaped)
        .count();
    assert_eq!(ends, 1);
    assert_eq!(events.last().unwrap().kind, SoundKind::Escaped);
    let ambience = game.ambience(game.player.position);
    assert_eq!((ambience.hum, ambience.breathing.level), (0.0, 0.0));
    assert!(ambience.buzz.iter().all(Option::is_none));
}

#[test]
fn the_sound_stream_changes_nothing_but_sound() {
    for seed in 0..100 {
        let mut a = game(seed, 21, 1, 600);
        let mut b = game(seed, 21, 987_654, 600);
        a.press_map();
        b.press_map();
        run(&mut a, 420, Input::default());
        run(&mut b, 420, Input::default());
        assert_eq!(a.maze.digest(), b.maze.digest());
        assert_eq!(a.lamps().all(), b.lamps().all());
        assert_eq!(a.total_seconds(), b.total_seconds());
        assert_eq!(a.map(), b.map());
        assert_eq!(a.active_sparks(), b.active_sparks());
    }
}

#[test]
fn events_do_not_pile_up_without_limit() {
    let mut game = game(7, 101, 1, 900);
    for _ in 0..54_000 {
        game.tick(Input::default());
    }
    assert!(game.drain_sounds().len() <= 256);
    assert!(game.drain_sounds().is_empty());
}

#[test]
fn a_glow_stick_is_heard_leaving_landing_and_lighting_where_it_is() {
    let mut game = game(42, 21, 9, 600);
    let mut events = run(
        &mut game,
        1,
        Input {
            throw: true,
            ..Input::default()
        },
    );
    events.extend(run(&mut game, 300, Input::default()));
    let of = |kind| events.iter().filter(|e| e.kind == kind).count();
    assert_eq!(of(SoundKind::StickThrow), 1);
    assert_eq!(of(SoundKind::StickLight), 1);
    assert!(events
        .iter()
        .filter(|e| e.kind == SoundKind::StickBounce || e.kind == SoundKind::StickLight)
        .all(|e| e.position.is_some()));
}

#[test]
fn the_nearest_two_of_each_kind_are_heard_and_only_while_they_live() {
    let mut game = game(42, 21, 9, 600);
    let maze = game.maze.clone();
    let tile = tile_of(game.player.position);
    for i in 0..3 {
        let worm = Worm::new(&maze, tile, Rng::new(i));
        let blob = Blob::new(&maze, tile, Rng::new(10 + i));
        game.biobots_mut().worms.push(worm);
        game.biobots_mut().blobs.push(blob);
    }
    let heard = game.ambience(game.player.position);
    assert!(heard.worms.iter().chain(&heard.blobs).all(Option::is_some));
    // Two different ones of each kind.
    for two in [heard.worms, heard.blobs] {
        assert_ne!(two[0].map(|crawl| crawl.id), two[1].map(|crawl| crawl.id));
    }
    for index in 0..3 {
        for kind in [Kind::Worm, Kind::Blob] {
            game.biobots_mut().kill(BiobotId { kind, index }, 0);
        }
    }
    let heard = game.ambience(game.player.position);
    assert!(heard.worms.iter().chain(&heard.blobs).all(Option::is_none));
}
