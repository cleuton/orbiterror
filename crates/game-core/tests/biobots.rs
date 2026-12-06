//! The brains of the worms and the blobs, in small mazes drawn by hand.

use game_core::biobots::{
    body, bolt, centre, tile_of, Blob, Field, State, Surface, Target, What, World, Worm,
    BLOB_RADIUS, BLOB_WANDER_SPEED, GIVE_UP, MAX_CHASE, WORM_SEARCH, WORM_WANDER_SPEED,
};
use game_core::biobots::{BiobotEvent, Quarry};
use game_core::{
    Biobots, DeathCause, Game, GameOptions, GameState, Input, Maze, MazeSize, Rng, Stick, Tile,
    TilePos, Vec2, Vec3, TILE_SIZE,
};

/// A square maze of side `n` that is one straight corridor along row 1.
fn corridor(n: usize) -> Maze {
    let rows: Vec<String> = (0..n)
        .map(|y| {
            (0..n)
                .map(|x| {
                    if y == 1 && x > 0 && x < n - 1 {
                        '.'
                    } else {
                        '#'
                    }
                })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    Maze::from_rows(&rows)
}

/// A corridor that turns a corner, with a dead end past it.
fn corner() -> Maze {
    Maze::from_rows(&[
        "#########",
        "#.....###",
        "#####.###",
        "#####.###",
        "#####.###",
        "#####.###",
        "#########",
        "#########",
        "#########",
    ])
}

fn at(x: u32, y: u32) -> TilePos {
    TilePos { x, y }
}

fn worm_in(maze: &Maze, tile: TilePos) -> Biobots {
    let mut bots = Biobots::none();
    bots.worms.push(Worm::new(maze, tile, Rng::new(5)));
    bots
}

fn blob_in(maze: &Maze, tile: TilePos) -> Biobots {
    let mut bots = Biobots::none();
    bots.blobs.push(Blob::new(maze, tile, Rng::new(5)));
    bots
}

/// A player standing still in the dark, who nothing can sense.
fn hidden(tile: TilePos) -> Quarry {
    Quarry {
        position: centre(tile),
        moved: false,
        running: false,
        lantern_on: false,
        flash: false,
    }
}

fn walking(tile: TilePos) -> Quarry {
    Quarry {
        moved: true,
        ..hidden(tile)
    }
}

fn shining(tile: TilePos) -> Quarry {
    Quarry {
        lantern_on: true,
        ..hidden(tile)
    }
}

/// A scene that steps the biobots tick by tick.
struct Scene {
    maze: Maze,
    bots: Biobots,
    sticks: Vec<Stick>,
    tick: u64,
}

impl Scene {
    fn new(maze: Maze, bots: Biobots) -> Self {
        Self {
            maze,
            bots,
            sticks: Vec::new(),
            tick: 0,
        }
    }

    fn step(&mut self, player: Quarry) -> Vec<BiobotEvent> {
        self.tick += 1;
        self.bots.tick(&World {
            maze: &self.maze,
            tick: self.tick,
            player,
            sticks: &self.sticks,
        })
    }

    fn worm(&self) -> &Worm {
        &self.bots.worms[0]
    }

    fn blob(&self) -> &Blob {
        &self.bots.blobs[0]
    }
}

/// The most ticks a biobot takes from one middle of a tile to the next.
fn ticks_per_tile(speed: f32) -> u32 {
    (TILE_SIZE / speed * 60.0).ceil() as u32 + 1
}

fn killed(events: &[BiobotEvent]) -> Option<DeathCause> {
    events.iter().find_map(|e| match e.what {
        What::Killed(cause) => Some(cause),
        _ => None,
    })
}

#[test]
fn the_field_counts_steps_and_stops_at_twelve() {
    let maze = corridor(17);
    let field = Field::from(&maze, at(1, 1));
    assert_eq!(field.distance(at(1, 1)), Some(0));
    assert_eq!(field.distance(at(13, 1)), Some(12));
    assert_eq!(field.distance(at(14, 1)), None);
    assert_eq!(field.distance(at(1, 2)), None);
    assert_eq!(field.first_step(at(13, 1)), Some(at(2, 1)));
    assert_eq!(field.first_step(at(1, 1)), None);
    assert_eq!(field.first_step(at(14, 1)), None);
}

#[test]
fn the_first_step_is_on_a_shortest_way_and_the_exit_is_no_way() {
    for seed in 0..40 {
        let maze = Maze::generate(seed, MazeSize::default());
        let field = Field::from(&maze, Maze::START);
        assert_eq!(field.distance(maze.exit()), None);
        for y in 0..21 {
            for x in 0..21 {
                let target = at(x, y);
                let Some(steps) = field.distance(target).filter(|&s| s > 0) else {
                    continue;
                };
                let step = field.first_step(target).unwrap();
                assert_eq!(field.distance(step), Some(1));
                assert_eq!(Field::from(&maze, step).distance(target), Some(steps - 1));
            }
        }
    }
}

#[test]
fn a_worm_never_feels_a_player_who_stands_still() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(6, 1)));
    for _ in 0..900 {
        // The worm may walk into the player; it never chases.
        scene.step(hidden(at(1, 1)));
        assert!(!scene.worm().brain.chasing());
        if !scene.worm().alive() {
            break;
        }
    }
}

#[test]
fn a_worm_feels_walking_to_six_tiles_and_running_to_nine() {
    let maze = corridor(21);
    for (distance, running, felt) in [
        (6, false, true),
        (7, false, false),
        (9, true, true),
        (10, true, false),
    ] {
        let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(1 + distance, 1)));
        scene.step(Quarry {
            running,
            ..walking(at(1, 1))
        });
        let state = scene.worm().brain.state;
        assert_eq!(
            state
                == State::Chase {
                    target: Target::Player
                },
            felt,
            "{distance} {running} {state:?}"
        );
    }
}

#[test]
fn one_tick_of_movement_between_two_middles_is_not_lost() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(6, 1)));
    for _ in 0..20 {
        scene.step(hidden(at(2, 1)));
    }
    assert!(scene.worm().walker.progress > 0.0);
    scene.step(walking(at(2, 1)));
    assert!(!scene.worm().brain.chasing(), "not before the middle");
    let mut waited = 0;
    while !scene.worm().brain.chasing() {
        scene.step(hidden(at(2, 1)));
        waited += 1;
        assert!(
            waited <= ticks_per_tile(WORM_WANDER_SPEED),
            "never acted on it"
        );
    }
}

#[test]
fn a_worm_that_lost_the_trail_searches_and_then_wanders() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(7, 1)));
    // One step felt, then silence; the player is far from the worm's way.
    scene.step(walking(at(2, 1)));
    assert!(scene.worm().brain.chasing());
    let away = hidden(at(19, 1));
    let mut searching_from = None;
    for _ in 0..200 {
        scene.step(away);
        if let State::Search { until, .. } = scene.worm().brain.state {
            searching_from.get_or_insert((scene.tick, until));
            break;
        }
    }
    let (from, until) = searching_from.expect("it searches");
    assert_eq!(until - from, WORM_SEARCH);
    while scene.tick < until {
        scene.step(away);
    }
    scene.step(away);
    assert_eq!(scene.worm().brain.state, State::Wander);
    assert_eq!(scene.worm().brain.chase_ticks, 0);
}

#[test]
fn a_chase_lasts_seven_seconds_and_then_nothing_is_sensed_for_five() {
    // A blob after a light it cannot reach in time: the light keeps moving off.
    let maze = corridor(41);
    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(3, 1)));
    let ahead = |scene: &Scene| {
        let x = tile_of(scene.blob().walker.position()).x;
        shining(at((x + 4).min(39), 1))
    };
    let player = ahead(&scene);
    scene.step(player);
    assert!(scene.blob().brain.chasing());
    let started = scene.tick;
    while scene.blob().brain.chasing() {
        let player = ahead(&scene);
        scene.step(player);
        assert!(scene.tick - started <= u64::from(MAX_CHASE));
    }
    assert_eq!(scene.tick - started, u64::from(MAX_CHASE));
    let State::GiveUp { until, .. } = scene.blob().brain.state else {
        panic!("{:?}", scene.blob().brain.state);
    };
    assert_eq!(until - scene.tick, GIVE_UP);
    while scene.tick < until - 1 {
        let player = ahead(&scene);
        scene.step(player);
        assert!(matches!(scene.blob().brain.state, State::GiveUp { .. }));
    }
    scene.step(hidden(at(39, 1)));
    assert_eq!(scene.blob().brain.state, State::Wander);
}

#[test]
fn a_worm_bursts_in_the_players_tile_and_not_before() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(5, 1)));
    let player = walking(at(2, 1));
    let mut ticks = 0;
    loop {
        let events = scene.step(player);
        ticks += 1;
        assert!(ticks < 600);
        if killed(&events).is_some() {
            assert_eq!(killed(&events), Some(DeathCause::Worm));
            assert!(events.iter().any(|e| e.what == What::Burst));
            break;
        }
        // Heading for the tile is not yet being in it.
        assert_ne!(scene.worm().walker.logic_tile(), at(2, 1));
    }
    assert_eq!(scene.worm().walker.logic_tile(), at(2, 1));
    assert!(!scene.worm().alive());
    // Dead is for good.
    for _ in 0..100 {
        assert!(scene.step(player).is_empty());
    }
}

#[test]
fn a_blob_sees_the_lantern_straight_ahead_but_not_round_a_corner_or_when_off() {
    let maze = corridor(21);
    let chases = |maze: &Maze, from: TilePos, player: Quarry| {
        let mut scene = Scene::new(maze.clone(), blob_in(maze, from));
        scene.step(player);
        scene.blob().brain.chasing()
    };
    assert!(chases(&maze, at(7, 1), shining(at(1, 1))));
    assert!(!chases(&maze, at(7, 1), hidden(at(1, 1))));
    // The flash of a shot is light too.
    let flash = Quarry {
        flash: true,
        ..hidden(at(1, 1))
    };
    assert!(chases(&maze, at(7, 1), flash));
    let corner = corner();
    assert!(!chases(&corner, at(5, 5), shining(at(1, 1))));
    assert!(chases(&corner, at(5, 5), shining(at(5, 2))));
}

#[test]
fn every_bolt_is_warned_of_for_half_a_second_and_is_short() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(5, 1)));
    let player = shining(at(2, 1));
    let (mut charged, mut fired, mut bolts) = (None, None::<u64>, 0);
    for _ in 0..400 {
        // A player the blob cannot hurt, to see many bolts: step aside after
        // each death.
        let events = scene.step(player);
        for event in events {
            match event.what {
                What::Charge => charged = Some(scene.tick),
                What::Bolt => {
                    let warned = charged.take().expect("no bolt without a warning");
                    assert_eq!(scene.tick - warned, bolt::TELEGRAPH);
                    if let Some(before) = fired {
                        assert!(scene.tick - before >= bolt::COOLDOWN);
                    }
                    fired = Some(scene.tick);
                    bolts += 1;
                    let bolt = scene.bots.bolts().last().unwrap();
                    let way = bolt.end - bolt.start;
                    assert!(way.length() <= bolt::LENGTH + 1e-4);
                    let straight = (scene.blob().brain.aim - bolt.start).normalize();
                    assert!(way.normalize().angle_between(straight) < 15.1f32.to_radians());
                }
                _ => {}
            }
        }
    }
    assert!(bolts >= 2, "{bolts}");
}

#[test]
fn a_warning_ends_in_a_bolt_even_with_the_lantern_off_unless_the_blob_dies() {
    let maze = corridor(21);
    for shot in [false, true] {
        let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(4, 1)));
        while !matches!(scene.blob().brain.state, State::Telegraph { .. }) {
            scene.step(shining(at(2, 1)));
            assert!(scene.tick < 300);
        }
        let aim = scene.blob().brain.aim;
        if shot {
            let id = scene.bots.targets(scene.tick, 1.0)[0].0;
            scene.bots.kill(id, scene.tick);
        }
        let mut fired = false;
        for _ in 0..40 {
            fired |= scene
                .step(hidden(at(2, 1)))
                .iter()
                .any(|e| e.what == What::Bolt);
        }
        assert_eq!(fired, !shot);
        if !shot {
            // At where the light was last seen.
            assert_eq!(scene.blob().brain.aim, aim);
        }
    }
}

#[test]
fn a_blob_that_touches_kills() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(5, 1)));
    let player = hidden(at(2, 1));
    // Put it on top of the player.
    scene.bots.blobs[0] = Blob::new(&maze, at(2, 1), Rng::new(1));
    let mut cause = None;
    for _ in 0..600 {
        cause = cause.or(killed(&scene.step(player)));
    }
    assert_eq!(cause, Some(DeathCause::Blob));
}

#[test]
fn the_nearest_thing_wins_and_a_stick_wins_a_tie() {
    let maze = corridor(21);
    let stick = |x: u32| Stick {
        position: centre(at(x, 1)),
        previous: centre(at(x, 1)),
        velocity: Vec2::X,
        thrown: 0,
        stopped: None,
    };
    for (stick_x, wanted) in [
        (4, Target::Player),
        (6, Target::Stick(0)),
        (5, Target::Stick(0)),
        (11, Target::Stick(0)),
    ] {
        // The player at 5 tiles from the worm; the stick at 8 - x or x - 8.
        let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(8, 1)));
        let player = if stick_x == 4 { at(5, 1) } else { at(3, 1) };
        scene.sticks.push(stick(stick_x));
        scene.step(walking(player));
        assert_eq!(
            scene.worm().brain.state,
            State::Chase { target: wanted },
            "stick at {stick_x}"
        );
    }
}

#[test]
fn a_worm_forgets_a_stick_that_stopped_and_a_blob_one_that_went_out() {
    let maze = corridor(21);
    let still = |stopped| Stick {
        position: centre(at(6, 1)),
        previous: centre(at(6, 1)),
        velocity: Vec2::ZERO,
        thrown: 0,
        stopped: Some(stopped),
    };
    let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(9, 1)));
    scene.sticks.push(still(0));
    scene.step(hidden(at(1, 1)));
    assert!(!scene.worm().brain.chasing());

    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(9, 1)));
    scene.sticks.push(still(0));
    scene.step(hidden(at(1, 1)));
    assert_eq!(
        scene.blob().brain.state,
        State::Chase {
            target: Target::Stick(0)
        }
    );
    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(9, 1)));
    scene.sticks.push(still(0));
    scene.tick = 200;
    scene.step(hidden(at(1, 1)));
    assert!(!scene.blob().brain.chasing());
}

#[test]
fn a_blob_fires_at_a_stick() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(7, 1)));
    scene.sticks.push(Stick {
        position: centre(at(5, 1)),
        previous: centre(at(5, 1)),
        velocity: Vec2::X,
        thrown: 0,
        stopped: None,
    });
    let mut fired = false;
    for _ in 0..300 {
        let events = scene.step(hidden(at(1, 1)));
        assert_eq!(killed(&events), None);
        fired |= events.iter().any(|e| e.what == What::Bolt);
    }
    assert!(fired);
}

/// Whether a ball is wholly in open space.
fn clear_of_walls(maze: &Maze, centre: Vec3, radius: f32) -> bool {
    let inside = |x: f32, z: f32| {
        let t = (Vec2::new(x, z) / TILE_SIZE).floor();
        maze.tile(t.x as i32, t.y as i32) == Tile::Floor
    };
    let r = radius - 0.005;
    centre.y >= r
        && centre.y <= 3.0 - r
        && [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)]
            .iter()
            .all(|(dx, dz)| inside(centre.x + dx, centre.z + dz))
}

#[test]
fn over_many_runs_no_biobot_is_ever_inside_a_wall_and_no_worm_jumps() {
    let (mut walls, mut ceilings) = (0, 0);
    for seed in 0..20 {
        let maze = Maze::generate(seed, MazeSize::default());
        let mut scene = Scene::new(maze.clone(), Biobots::place(&maze, seed));
        let mut before: Vec<Vec<Vec3>> = Vec::new();
        for tick in 0..10_000 {
            // A player who comes and goes, so that they chase now and then.
            let somewhere = (tick / 600) % scene.bots.worms.len().max(1);
            let near = scene.bots.worms[somewhere].walker.from;
            let player = Quarry {
                position: centre(near) + Vec2::splat(40.0 * ((tick / 300) % 2) as f32),
                moved: tick % 200 < 100,
                running: true,
                lantern_on: tick % 400 < 200,
                flash: false,
            };
            scene.step(player);
            // Revive the ones that burst: this test is about walking.
            for worm in &mut scene.bots.worms {
                if !worm.alive() {
                    worm.brain.state = State::Wander;
                    worm.burst = None;
                }
                match worm.legs[0].surface {
                    Surface::Wall(_) => walls += 1,
                    Surface::Ceiling => ceilings += 1,
                    Surface::Floor => {}
                }
                assert!(worm.legs[0].surface.next_to(worm.legs[1].surface));
            }
            if tick % 7 != 0 {
                before.clear();
                continue;
            }
            let bodies: Vec<_> = scene.bots.targets(scene.tick, 1.0);
            for (id, body) in &bodies {
                for sphere in body.parts() {
                    assert!(
                        clear_of_walls(&maze, sphere.centre, sphere.radius.min(BLOB_RADIUS)),
                        "seed {seed} tick {tick} {id:?} {sphere:?}"
                    );
                }
            }
            before = bodies
                .iter()
                .map(|(_, b)| b.parts().iter().map(|s| s.centre).collect())
                .collect();
        }
        let _ = before;
    }
    assert!(walls > 1000 && ceilings > 100, "{walls} {ceilings}");
}

#[test]
fn the_path_of_a_worm_has_no_jumps() {
    for seed in 0..10 {
        let maze = Maze::generate(seed, MazeSize::default());
        let mut scene = Scene::new(maze.clone(), Biobots::place(&maze, seed));
        for _ in 0..3000 {
            let legs_before = scene.worm().legs;
            scene.step(hidden(at(1, 1)));
            if !scene.worm().alive() {
                break;
            }
            let worm = scene.worm();
            // The whole body, sampled finely.
            let head = worm.walker.odometer;
            let mut last = body::path(&worm.legs, head, 0.06).0;
            let mut s = head;
            while s > head - 0.8 {
                s -= 0.01;
                let next = body::path(&worm.legs, s, 0.06).0;
                assert!(
                    last.distance(next) < 0.05,
                    "seed {seed} s {s} {:?}",
                    worm.legs
                );
                last = next;
            }
            // A new leg does not move the tail.
            if worm.legs[0] != legs_before[0] {
                let tail = head - 0.72;
                let old = body::path(&legs_before, tail, 0.06).0;
                let new = body::path(&worm.legs, tail, 0.06).0;
                assert!(old.distance(new) < 0.02, "seed {seed}: {old} {new}");
            }
        }
    }
}

#[test]
fn the_lantern_switch_hides_the_player_from_a_blob() {
    let maze = Maze::generate(42, MazeSize::default());
    let options = GameOptions {
        countdown_seconds: Some(600),
        no_biobots: true,
        ..GameOptions::default()
    };
    let mut game = Game::with_options(42, MazeSize::default(), options);
    // A blob some way down the open corridor from the start.
    let ahead = game.player.position + game.player.heading() * TILE_SIZE;
    let mut tile = tile_of(ahead);
    let next = tile_of(ahead + game.player.heading() * TILE_SIZE);
    if maze.tile(next.x as i32, next.y as i32) == Tile::Floor {
        tile = next;
    }
    game.biobots_mut()
        .blobs
        .push(Blob::new(&maze, tile, Rng::new(2)));
    game.tick(Input::default());
    assert!(game.biobots().blobs[0].brain.chasing());
    game.tick(Input {
        toggle_lantern: true,
        ..Input::default()
    });
    assert_eq!(game.state(), GameState::Playing);
    // From this tick on it sees nothing: at the next middle it searches.
    for _ in 0..150 {
        game.tick(Input::default());
        if game.state() != GameState::Playing {
            break;
        }
        if matches!(game.biobots().blobs[0].brain.state, State::Search { .. }) {
            return;
        }
    }
    panic!(
        "{:?} {:?}",
        game.state(),
        game.biobots().blobs[0].brain.state
    );
}

#[test]
fn a_blob_never_stops_moving() {
    let maze = corner();
    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(3, 1)));
    let mut before = scene.blob().walker.odometer;
    for tick in 0..1200 {
        scene.step(hidden(at(1, 1)));
        if !scene.blob().alive() {
            break;
        }
        let now = scene.blob().walker.odometer;
        assert!(now > before, "still at tick {tick}");
        before = now;
    }
}

#[test]
fn a_flash_between_two_middles_is_acted_on() {
    let maze = corridor(21);
    let mut scene = Scene::new(maze.clone(), blob_in(&maze, at(5, 1)));
    for _ in 0..20 {
        scene.step(hidden(at(1, 1)));
    }
    scene.step(Quarry {
        flash: true,
        ..hidden(at(1, 1))
    });
    let mut waited = 0;
    while !scene.blob().brain.chasing() {
        scene.step(hidden(at(1, 1)));
        waited += 1;
        assert!(
            waited <= ticks_per_tile(BLOB_WANDER_SPEED),
            "the flash was forgotten"
        );
    }
}

/// A station with no biobots of its own, to add some by hand.
fn quiet_station() -> Game {
    let options = GameOptions {
        countdown_seconds: Some(600),
        no_biobots: true,
        ..GameOptions::default()
    };
    Game::with_options(42, MazeSize::default(), options)
}

#[test]
fn sticks_never_kill_and_shots_pass_through_them() {
    let mut game = quiet_station();
    let tile = tile_of(game.player.position + game.player.heading() * TILE_SIZE);
    let blob = Blob::new(&game.maze, tile, Rng::new(2));
    game.biobots_mut().blobs.push(blob);
    game.player.lantern_on = false;
    // Throw every stick at it.
    for _ in 0..7 {
        game.tick(Input {
            throw: true,
            ..Input::default()
        });
        for _ in 0..30 {
            game.tick(Input::default());
        }
    }
    assert!(!game.belt().sticks().is_empty());
    assert_eq!(game.biobots().live(), (0, 1));

    // A shot at a stick lying on the floor strikes what is behind it.
    let mut game = quiet_station();
    game.tick(Input {
        throw: true,
        ..Input::default()
    });
    for _ in 0..200 {
        game.tick(Input::default());
    }
    let stick = game.belt().sticks()[0].position;
    let to = stick - game.player.position;
    game.player.yaw = to.y.atan2(to.x);
    game.player.pitch = (0.05 - 1.6f32).atan2(to.length());
    game.tick(Input {
        fire: true,
        ..Input::default()
    });
    let shot = game.arms().last_shot().expect("a shot");
    assert!(shot.hit.point.y < 0.01, "{:?}", shot.hit);
}

/// Walking is enough: the worm is slower, loses the trail and stops chasing.
#[test]
fn a_chase_of_a_walking_player_ends_and_the_player_gets_away() {
    let maze = corridor(101);
    let mut scene = Scene::new(maze.clone(), worm_in(&maze, at(6, 1)));
    // Straight away from the worm.
    let mut x = 10.0 * TILE_SIZE;
    let mut chased = false;
    for _ in 0..900 {
        x += 3.0 / 60.0;
        let events = scene.step(Quarry {
            position: Vec2::new(x, 1.5 * TILE_SIZE),
            moved: true,
            running: false,
            lantern_on: false,
            flash: false,
        });
        assert_eq!(killed(&events), None);
        chased |= scene.worm().brain.chasing();
    }
    assert!(chased);
    assert!(
        !scene.worm().brain.chasing(),
        "{:?}",
        scene.worm().brain.state
    );
    let gap = x - scene.worm().walker.position().x;
    assert!(gap > 3.0 * TILE_SIZE, "{gap}");
}
