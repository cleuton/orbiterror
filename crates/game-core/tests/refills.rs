//! Where the refills hang, and when one can be reached.

use std::collections::HashMap;

use game_core::refills::{count_for, spacing_for, REFILL_NEAR_PATH};
use game_core::{Maze, MazeSize, Refill, Refills, Tile, TilePos, Vec2, WallVariant, TILE_SIZE};

const WALLS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Steps along the corridors from the nearest of `from`, no further than
/// `limit`: tiles beyond it are not listed.
fn steps(maze: &Maze, from: &[TilePos], limit: u32) -> HashMap<(u32, u32), u32> {
    let mut found: HashMap<(u32, u32), u32> = from.iter().map(|t| ((t.x, t.y), 0)).collect();
    let mut queue: std::collections::VecDeque<TilePos> = from.iter().copied().collect();
    while let Some(tile) = queue.pop_front() {
        let here = found[&(tile.x, tile.y)];
        if here == limit {
            continue;
        }
        for next in maze.open_neighbours(tile) {
            found.entry((next.x, next.y)).or_insert_with(|| {
                queue.push_back(next);
                here + 1
            });
        }
    }
    found
}

#[test]
fn four_in_the_usual_maze_and_the_same_density_in_the_others() {
    let count = |tiles| count_for(MazeSize::new(tiles).unwrap());
    assert_eq!((count(5), count(21), count(31), count(101)), (1, 4, 9, 100));
}

#[test]
fn every_rule_holds_for_a_hundred_seeds_at_every_size() {
    for tiles in (5..=101).step_by(2) {
        let size = MazeSize::new(tiles).unwrap();
        for seed in 0..100 {
            let maze = Maze::generate(seed, size);
            let refills = Refills::place(&maze);
            let all = refills.all();
            assert_eq!(all.len(), count_for(size), "size {tiles} seed {seed}");
            assert_eq!(all, Refills::place(&maze).all());
            let from_start = maze.distances_from_start();
            let path = steps(&maze, &maze.shortest_path_tiles(), REFILL_NEAR_PATH);
            let mut near_path = false;
            for (i, refill) in all.iter().enumerate() {
                let floor = refill.floor;
                assert_eq!(maze.tile(floor.x as i32, floor.y as i32), Tile::Floor);
                let (dx, dy) = WALLS[refill.side];
                assert!(matches!(
                    maze.tile(floor.x as i32 + dx, floor.y as i32 + dy),
                    Tile::Wall(v) if v != WallVariant::BrokenWires
                ));
                assert!(from_start[(floor.y * tiles + floor.x) as usize].unwrap() > 2);
                assert!(!maze.open_neighbours(maze.exit()).any(|t| t == floor));
                near_path |= path.contains_key(&(floor.x, floor.y));
                // Far enough from every other one (which also means that no
                // two share a tile).
                let around = steps(&maze, &[floor], spacing_for(&maze) - 1);
                for other in &all[i + 1..] {
                    let tile = (other.floor.x, other.floor.y);
                    assert!(!around.contains_key(&tile), "size {tiles} seed {seed}");
                }
                assert!(!refill.taken);
            }
            assert!(near_path, "size {tiles} seed {seed}");
        }
    }
}

/// One refill on the north face seen from tile (1, 1), and the point below it
/// on the floor plan.
fn one() -> (Refills, Vec2) {
    let mut refills = Refills::default();
    refills.set(vec![Refill {
        floor: TilePos { x: 1, y: 1 },
        side: 0,
        phase: 0,
        taken: false,
    }]);
    (refills, Vec2::new(1.5, 1.0) * TILE_SIZE)
}

const NORTH: f32 = -std::f32::consts::FRAC_PI_2;

#[test]
fn in_reach_when_near_and_ahead() {
    let (refills, wall) = one();
    let back = |metres: f32| wall + Vec2::new(0.0, metres);
    assert_eq!(refills.in_reach(back(1.2), NORTH), Some(0));
    assert_eq!(refills.in_reach(back(1.4), NORTH), None);
    for (degrees, reached) in [(0.0_f32, true), (65.0, true), (75.0, false), (180.0, false)] {
        for sign in [-1.0, 1.0] {
            let yaw = NORTH + sign * degrees.to_radians();
            assert_eq!(
                refills.in_reach(back(1.0), yaw).is_some(),
                reached,
                "{degrees}"
            );
        }
    }
    // The other side of the face.
    assert_eq!(refills.in_reach(back(-0.5), -NORTH), None);
}

#[test]
fn the_nearest_of_two_is_the_one() {
    let (mut refills, wall) = one();
    let mut all = refills.all().to_vec();
    all.push(Refill {
        floor: TilePos { x: 1, y: 1 },
        side: 3,
        phase: 0,
        taken: false,
    });
    refills.set(all);
    // North is 0.9 m away and west 0.7 m; looking north-west sees both.
    let position = wall + Vec2::new(-0.3, 0.9);
    let yaw = NORTH - 45.0_f32.to_radians();
    assert_eq!(refills.in_reach(position, yaw), Some(1));
    refills.take(1);
    assert_eq!(refills.in_reach(position, yaw), Some(0));
    assert_eq!(refills.left(), 1);
}

#[test]
fn the_light_blinks_by_the_tick_alone() {
    let (mut refills, _) = one();
    let refill = refills.all()[0];
    let pattern: Vec<bool> = (0..120).map(|t| refill.lit(t)).collect();
    assert_eq!(pattern[..30], [true; 30]);
    assert_eq!(pattern[30..60], [false; 30]);
    assert_eq!(pattern[..60], pattern[60..]);
    refills.take(0);
    assert!(!refills.all()[0].lit(0));
}
