//! The countdown length for real mazes.

use game_core::countdown::{countdown_seconds, MIN_SECONDS, WALK_SPEED};
use game_core::{Game, Maze, MazeSize, TILE_SIZE};

fn path_tiles(maze: &Maze) -> u32 {
    maze.shortest_path_tiles().len() as u32 - 1
}

#[test]
fn the_path_runs_from_the_start_to_the_exit_one_step_at_a_time() {
    for seed in 0..50 {
        let maze = Maze::generate(seed, MazeSize::default());
        let path = maze.shortest_path_tiles();
        assert_eq!(path[0], Maze::START);
        assert_eq!(*path.last().unwrap(), maze.exit());
        for pair in path.windows(2) {
            let dx = pair[0].x.abs_diff(pair[1].x);
            let dy = pair[0].y.abs_diff(pair[1].y);
            assert_eq!(dx + dy, 1);
            assert!(!maze.tile(pair[1].x as i32, pair[1].y as i32).is_wall());
        }
    }
}

#[test]
fn every_maze_of_every_size_leaves_twice_the_walking_time() {
    for tiles in (5..=101).step_by(2) {
        let size = MazeSize::new(tiles).unwrap();
        for seed in 0..100 {
            let path = path_tiles(&Maze::generate(seed, size));
            let seconds = countdown_seconds(path, size);
            let walking = path as f32 * TILE_SIZE / WALK_SPEED;
            assert!(seconds >= MIN_SECONDS);
            assert!(
                seconds as f32 >= 2.0 * walking,
                "size {tiles} seed {seed}: {seconds} s for {walking} s of walking"
            );
        }
    }
}

#[test]
fn the_largest_maze_gets_more_than_a_quarter_of_an_hour() {
    let game = Game::new(0, MazeSize::new(101).unwrap());
    assert!(game.total_seconds() > 900);
}

#[test]
fn the_same_seed_and_size_give_the_same_countdown() {
    for seed in 0..20 {
        let a = Game::new(seed, MazeSize::default());
        let b = Game::new(seed, MazeSize::default());
        assert_eq!(a.total_seconds(), b.total_seconds());
    }
}
