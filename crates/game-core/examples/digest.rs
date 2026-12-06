//! Exposes the maze fingerprint so that a WebAssembly build can be compared
//! with the desktop one.

use game_core::{Maze, MazeSize};

/// Returns 0 for a size that is not allowed.
#[no_mangle]
pub extern "C" fn maze_digest(seed: u64, size: u32) -> u32 {
    MazeSize::new(size)
        .map(|size| Maze::generate(seed, size).digest())
        .unwrap_or(0)
}
