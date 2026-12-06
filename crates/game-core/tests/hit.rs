//! Where a shot lands.

use game_core::hit::{cast, Hit, HitKind};
use game_core::{Maze, MazeSize, Rng, Tile, TilePos, Vec3, TILE_SIZE, WALL_HEIGHT};

fn maze(seed: u64) -> Maze {
    Maze::generate(seed, MazeSize::default())
}

fn floor_tiles(maze: &Maze) -> Vec<TilePos> {
    let n = maze.size().tiles();
    (0..n)
        .flat_map(|y| (0..n).map(move |x| TilePos { x, y }))
        .filter(|t| maze.tile(t.x as i32, t.y as i32) == Tile::Floor)
        .collect()
}

/// The point `height` metres up in the middle of a tile.
fn centre(tile: TilePos, height: f32) -> Vec3 {
    Vec3::new(
        (tile.x as f32 + 0.5) * TILE_SIZE,
        height,
        (tile.y as f32 + 0.5) * TILE_SIZE,
    )
}

/// The first solid thing found by creeping along the ray.
fn march(maze: &Maze, origin: Vec3, direction: Vec3) -> (HitKind, TilePos) {
    let mut at = origin.as_dvec3();
    let step = direction.as_dvec3() * 0.0002;
    loop {
        at += step;
        let x = (at.x / f64::from(TILE_SIZE)).floor() as i32;
        let z = (at.z / f64::from(TILE_SIZE)).floor() as i32;
        let tile = TilePos {
            x: x as u32,
            y: z as u32,
        };
        match maze.tile(x, z) {
            Tile::Wall(_) => return (HitKind::Wall, tile),
            Tile::Exit => return (HitKind::Door, tile),
            Tile::Floor if at.y <= 0.0 => return (HitKind::Floor, tile),
            Tile::Floor if at.y >= f64::from(WALL_HEIGHT) => return (HitKind::Ceiling, tile),
            Tile::Floor => {}
        }
    }
}

fn assert_on_surface(hit: &Hit, origin: Vec3, direction: Vec3) {
    assert!(hit.point.distance(origin + direction * hit.distance) < 1e-3);
    // The ray meets the face from the front.
    assert!(hit.normal.dot(direction) < 0.0);
    assert!((hit.normal.length() - 1.0).abs() < 1e-6);
}

#[test]
fn each_way_from_the_start_ends_where_a_walk_along_the_tiles_ends() {
    for seed in 0..20 {
        let maze = maze(seed);
        let origin = centre(Maze::START, 1.6);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let direction = Vec3::new(dx as f32, 0.0, dz as f32);
            let mut tile = (1i32, 1i32);
            while maze.tile(tile.0, tile.1) == Tile::Floor {
                tile = (tile.0 + dx, tile.1 + dz);
            }
            let hit = cast(&maze, origin, direction);
            assert_eq!((hit.tile.x as i32, hit.tile.y as i32), tile);
            assert_eq!(hit.normal, -direction);
            let open = (tile.0 - 1).abs() + (tile.1 - 1).abs();
            let expected = open as f32 * TILE_SIZE - TILE_SIZE / 2.0;
            assert!((hit.distance - expected).abs() < 1e-3);
            assert_on_surface(&hit, origin, direction);
        }
    }
}

#[test]
fn straight_up_and_down() {
    let maze = maze(42);
    let origin = centre(Maze::START, 1.6);
    let down = cast(&maze, origin, Vec3::NEG_Y);
    assert_eq!((down.kind, down.tile), (HitKind::Floor, Maze::START));
    assert_eq!(down.normal, Vec3::Y);
    assert!(down.point.distance(centre(Maze::START, 0.0)) < 1e-3);
    let up = cast(&maze, origin, Vec3::Y);
    assert_eq!((up.kind, up.normal), (HitKind::Ceiling, Vec3::NEG_Y));
    assert!(up.point.distance(centre(Maze::START, WALL_HEIGHT)) < 1e-3);
}

#[test]
fn the_exit_door_is_a_surface_of_its_own() {
    let maze = maze(42);
    let exit = maze.exit();
    let front = maze.open_neighbours(exit).next().unwrap();
    let origin = centre(front, 1.6);
    let direction = (centre(exit, 1.6) - origin).normalize();
    let hit = cast(&maze, origin, direction);
    assert_eq!((hit.kind, hit.tile), (HitKind::Door, exit));
    assert!((hit.distance - TILE_SIZE / 2.0).abs() < 1e-3);
}

#[test]
fn exactly_through_a_corner_gives_one_answer_and_no_leak() {
    let maze = maze(42);
    // From the middle of the start tile at 45 degrees: the corner shared with
    // a pillar tile, which has two even coordinates.
    let origin = centre(Maze::START, 1.6);
    for (dx, dz) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let direction = Vec3::new(dx, 0.0, dz).normalize();
        let hit = cast(&maze, origin, direction);
        assert_ne!(maze.tile(hit.tile.x as i32, hit.tile.y as i32), Tile::Floor);
        assert!(hit.distance >= TILE_SIZE / 2.0 * 2.0_f32.sqrt() - 1e-3);
        assert_eq!(hit, cast(&maze, origin, direction));
        // A tie goes to the border across Z.
        if hit.distance < 1.5 {
            assert_eq!(hit.normal.x, 0.0);
        }
        assert_on_surface(&hit, origin, direction);
    }
}

#[test]
fn a_thousand_random_rays_agree_with_creeping_along_them() {
    let mut rng = Rng::new(5);
    for seed in 0..10 {
        let maze = maze(seed);
        let tiles = floor_tiles(&maze);
        for _ in 0..100 {
            let tile = tiles[rng.below(tiles.len() as u32) as usize];
            let origin = centre(tile, rng.range_f32(0.2, 2.8))
                + Vec3::new(rng.range_f32(-0.9, 0.9), 0.0, rng.range_f32(-0.9, 0.9));
            let direction = Vec3::new(
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-0.7, 0.7),
                rng.range_f32(-1.0, 1.0),
            )
            .normalize();
            let hit = cast(&maze, origin, direction);
            assert_on_surface(&hit, origin, direction);
            let (kind, tile) = march(&maze, origin, direction);
            // Creeping can cut a corner that the exact walk only grazes.
            let grazing = {
                let in_tile = |v: f32| (v / TILE_SIZE).fract().min(1.0 - (v / TILE_SIZE).fract());
                in_tile(hit.point.x) < 2e-3 && in_tile(hit.point.z) < 2e-3
            };
            if !grazing {
                assert_eq!((hit.kind, hit.tile), (kind, tile), "{origin} {direction}");
            }
        }
    }
}

#[test]
fn every_ray_from_every_floor_tile_ends_inside_the_maze() {
    let maze = maze(7);
    let n = maze.size().tiles();
    for tile in floor_tiles(&maze) {
        for i in 0..36 {
            let angle = i as f32 * std::f32::consts::TAU / 36.0;
            let direction = Vec3::new(angle.cos(), 0.1, angle.sin()).normalize();
            let hit = cast(&maze, centre(tile, 1.6), direction);
            assert!(hit.distance.is_finite() && hit.distance > 0.0);
            assert!(hit.tile.x < n && hit.tile.y < n);
        }
    }
}

mod living {
    use game_core::biobots::{Body, Kind, Sphere, Worm};
    use game_core::{
        cast, cast_biobots, BiobotId, Game, GameOptions, GameState, HitKind, Input, Maze, MazeSize,
        Rng, SoundKind, Vec3,
    };

    fn ball(centre: Vec3, radius: f32) -> Body {
        let mut spheres = [Sphere::default(); 7];
        spheres[0] = Sphere { centre, radius };
        Body {
            spheres,
            len: 1,
            up: Vec3::Y,
        }
    }

    const BLOB: BiobotId = BiobotId {
        kind: Kind::Blob,
        index: 0,
    };

    #[test]
    fn a_thousand_rays_agree_with_a_march_along_them() {
        let maze = Maze::generate(3, MazeSize::default());
        let mut rng = Rng::new(4);
        let origin = Vec3::new(3.0, 1.6, 3.0);
        let mut met = 0;
        for _ in 0..1000 {
            let way = Vec3::new(
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-0.3, 0.3),
                rng.range_f32(-1.0, 1.0),
            )
            .normalize();
            let aside = Vec3::new(rng.range_f32(-0.06, 0.06), rng.range_f32(-0.06, 0.06), 0.0);
            let centre = origin + way * rng.range_f32(0.5, 4.0) + aside;
            let radius = rng.range_f32(0.05, 0.1);
            let wall = cast(&maze, origin, way).distance;
            let mut expected = None;
            let mut t = 0.0;
            while t < wall.min(6.0) {
                if (origin + way * t - centre).length() <= radius {
                    expected = Some(t);
                    break;
                }
                t += 0.001;
            }
            let hit = cast_biobots(&maze, origin, way, &[(BLOB, ball(centre, radius))]);
            match (expected, hit.kind) {
                (Some(t), HitKind::Biobot { .. }) => {
                    met += 1;
                    assert!((hit.distance - t).abs() < 0.002, "{t} {}", hit.distance);
                }
                (None, HitKind::Biobot { .. }) => {
                    // The march can step over the very edge of a ball, or over
                    // the last sliver before a wall.
                    let miss = (centre - origin).cross(way).length();
                    assert!(radius - miss < 1e-3 || wall - hit.distance < 2e-3);
                }
                (Some(t), other) => panic!("missed at {t}: {other:?}"),
                (None, _) => {}
            }
        }
        assert!(met > 100, "{met}");
    }

    /// A game with one worm straight ahead, and the player looking at part `i`.
    fn aiming_at(part: usize) -> (Game, Vec3) {
        let options = GameOptions {
            countdown_seconds: Some(600),
            no_biobots: true,
            ..GameOptions::default()
        };
        let mut game = Game::with_options(42, MazeSize::default(), options);
        let tile = game_core::biobots::tile_of(game.player.position + game.player.heading() * 2.0);
        let worm = Worm::new(&game.maze, tile, Rng::new(1));
        game.biobots_mut().worms.push(worm);
        let eye = game.camera(game.player.position).eye;
        let body = game.biobots().targets(game.elapsed_ticks(), 1.0)[0].1;
        let to = body.spheres[part].centre - eye;
        game.player.yaw = to.z.atan2(to.x);
        game.player.pitch = (to.y / to.length()).asin();
        (game, body.spheres[part].centre)
    }

    fn shoot(game: &mut Game) -> Vec<SoundKind> {
        game.tick(Input {
            fire: true,
            ..Input::default()
        });
        game.drain_sounds().iter().map(|s| s.kind).collect()
    }

    #[test]
    fn a_shot_anywhere_on_a_worm_kills_it() {
        // The head, and the last segment.
        for aimed in [0, 6] {
            let (mut game, _) = aiming_at(aimed);
            let sounds = shoot(&mut game);
            assert_eq!(game.state(), GameState::Playing);
            assert!(!game.biobots().worms[0].alive(), "part {aimed}");
            assert!(sounds.contains(&SoundKind::BiobotDeath));
            assert_eq!(game.arms().effects.scorches().len(), 0);
            assert!(game.arms().effects.particles().all(|p| p.goo));
        }
    }

    #[test]
    fn a_wall_protects_what_is_behind_it() {
        let maze = Maze::from_rows(&["#####", "#.#.#", "#.#.#", "#...#", "#####"]);
        let origin = Vec3::new(3.0, 1.6, 3.0);
        let behind = ball(Vec3::new(7.0, 1.6, 3.0), 0.1);
        let hit = cast_biobots(&maze, origin, Vec3::X, &[(BLOB, behind)]);
        assert_eq!(hit.kind, HitKind::Wall);
        assert!((hit.distance - 1.0).abs() < 1e-5);
    }
}
