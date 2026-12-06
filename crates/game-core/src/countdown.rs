//! How long the player has before the station burns up.

use crate::maze::{MazeSize, TILE_SIZE};

/// How fast the player walks, in metres per second (the player's own speed).
pub use crate::player::WALK_SPEED;
/// Time given for every second of walking along the shortest way, in mazes up
/// to `EASY_SIZE`. A player who is a little lost still gets out.
pub const MARGIN: f32 = 3.0;
/// The same in the largest maze. A margin of 2 still leaves twice the time that
/// the shortest way takes.
pub const LARGEST_MARGIN: f32 = 2.0;
/// Mazes up to this many tiles per side get the full margin.
pub const EASY_SIZE: u32 = 21;
/// Extra seconds on top, so that even a short way leaves time to look around.
pub const RESERVE_SECONDS: f32 = 30.0;
/// The countdown is never shorter than this, in seconds.
pub const MIN_SECONDS: u32 = 60;

// snippet: countdown-margin
/// The margin for a maze of this size: full up to `EASY_SIZE`, then a little
/// less for every tile, in a straight line down to `LARGEST_MARGIN`.
pub fn margin(size: MazeSize) -> f32 {
    let over = size.tiles().saturating_sub(EASY_SIZE) as f32;
    let span = (MazeSize::MAX - EASY_SIZE) as f32;
    MARGIN - (MARGIN - LARGEST_MARGIN) * over / span
}
// end snippet: countdown-margin

// snippet: countdown-length
/// Seconds on the clock for a maze of `size` whose shortest way out is
/// `path_tiles` steps long. The clock comes from the maze, and it has no upper
/// limit, so every run can be won.
pub fn countdown_seconds(path_tiles: u32, size: MazeSize) -> u32 {
    let metres = path_tiles as f32 * TILE_SIZE;
    // Multiply before dividing: 80 m * 3 / 3 is exactly 80, with no rounding noise.
    let seconds = (metres * margin(size) / WALK_SPEED + RESERVE_SECONDS).ceil();
    (seconds as u32).max(MIN_SECONDS)
}
// end snippet: countdown-length

#[cfg(test)]
mod tests {
    use super::*;

    fn size(tiles: u32) -> MazeSize {
        MazeSize::new(tiles).unwrap()
    }

    #[test]
    fn forty_tiles_give_one_hundred_and_ten_seconds() {
        // 40 tiles are 80 m; 80 m / 3 m/s * 3 = 80 s; plus the reserve.
        assert_eq!(countdown_seconds(40, size(21)), 110);
    }

    #[test]
    fn the_clock_has_a_floor_and_no_ceiling() {
        assert_eq!(countdown_seconds(0, size(21)), MIN_SECONDS);
        assert_eq!(countdown_seconds(1, size(101)), MIN_SECONDS);
        assert!(countdown_seconds(100_000, size(101)) > 100_000);
    }

    #[test]
    fn the_margin_goes_down_in_a_straight_line() {
        assert_eq!(margin(size(5)), 3.0);
        assert_eq!(margin(size(21)), 3.0);
        assert_eq!(margin(size(61)), 2.5);
        assert_eq!(margin(size(101)), 2.0);
    }

    #[test]
    fn longer_ways_never_get_less_time_and_bigger_mazes_never_more() {
        let mut previous = 0;
        for tiles in 0..3000 {
            let now = countdown_seconds(tiles, size(51));
            assert!(now >= previous);
            previous = now;
        }
        for path in [10, 100, 1000, 3000] {
            let mut previous = u32::MAX;
            for tiles in (5..=101).step_by(2) {
                let now = countdown_seconds(path, size(tiles));
                assert!(now <= previous);
                previous = now;
            }
        }
    }
}
