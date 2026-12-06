//! Lamp placement and patterns.

use game_core::lamps::{Lamp, LampPattern, Lamps};
use game_core::{Maze, MazeSize, Tile};

#[test]
fn the_same_seed_gives_the_same_lamps() {
    for seed in 0..20 {
        let maze = Maze::generate(seed, MazeSize::default());
        assert_eq!(Lamps::place(&maze).all(), Lamps::place(&maze).all());
    }
}

#[test]
fn lamps_hang_only_over_floor_tiles() {
    for seed in 0..50 {
        let maze = Maze::generate(seed, MazeSize::default());
        let lamps = Lamps::place(&maze);
        assert!(!lamps.all().is_empty());
        for lamp in lamps.all() {
            assert_eq!(
                maze.tile(lamp.tile.x as i32, lamp.tile.y as i32),
                Tile::Floor
            );
        }
    }
}

#[test]
fn lamps_do_not_share_a_tile() {
    let maze = Maze::generate(3, MazeSize::default());
    let lamps = Lamps::place(&maze);
    let mut tiles: Vec<_> = lamps.all().iter().map(|l| (l.tile.x, l.tile.y)).collect();
    tiles.sort();
    let before = tiles.len();
    tiles.dedup();
    assert_eq!(tiles.len(), before);
}

#[test]
fn lamps_on_the_way_out_work_more_often() {
    let (mut on, mut on_working) = (0u32, 0u32);
    let (mut off, mut off_working) = (0u32, 0u32);
    for seed in 0..1000 {
        let maze = Maze::generate(seed, MazeSize::default());
        let path: Vec<_> = maze.shortest_path_tiles();
        for lamp in Lamps::place(&maze).all() {
            let works = lamp.pattern.works();
            if path.contains(&lamp.tile) {
                on += 1;
                on_working += u32::from(works);
            } else {
                off += 1;
                off_working += u32::from(works);
            }
        }
    }
    let on_share = on_working as f32 / on as f32;
    let off_share = off_working as f32 / off as f32;
    assert!(on_share > off_share + 0.2, "{on_share} against {off_share}");
}

fn lamp(pattern: LampPattern, seed: u32) -> Lamp {
    Lamp {
        tile: game_core::TilePos { x: 1, y: 1 },
        pattern,
        seed,
    }
}

#[test]
fn patterns_behave() {
    for seed in [1, 99, 123_456] {
        let steady = lamp(LampPattern::Steady, seed);
        let dead = lamp(LampPattern::Dead, seed);
        let buzzing = lamp(LampPattern::Buzzing, seed);
        let dying = lamp(LampPattern::Dying, seed);
        let (mut buzz_changes, mut dying_dark) = (0, 0);
        let ticks = 3600u64;
        for tick in 0..ticks {
            assert_eq!(steady.brightness(tick), 1.0);
            assert_eq!(dead.brightness(tick), 0.0);
            for l in [buzzing, dying] {
                assert!((0.0..=1.0).contains(&l.brightness(tick)));
            }
            if tick > 0 && buzzing.brightness(tick) != buzzing.brightness(tick - 1) {
                buzz_changes += 1;
            }
            if dying.brightness(tick) == 0.0 {
                dying_dark += 1;
            }
        }
        assert!(buzz_changes > 200, "buzzing changed {buzz_changes} times");
        assert!(dying_dark > ticks / 2, "dying was dark {dying_dark} ticks");
        assert!((0..ticks).any(|t| dying.brightness(t) > 0.0));
    }
}

#[test]
fn brightness_depends_only_on_the_tick() {
    let l = lamp(LampPattern::Buzzing, 77);
    for tick in 0..500 {
        assert_eq!(l.brightness(tick), l.brightness(tick));
    }
}
