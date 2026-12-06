//! The player is a circle on the floor plan. Walls are squares.

use glam::Vec2;

use crate::maze::{Maze, TILE_SIZE};

/// Pushes a circle out of every wall square it overlaps.
///
/// For each square, the closest point to the centre tells how deep the circle
/// is and in which direction to leave. The deepest overlap is fixed first:
/// on a flat wall made of several tiles this stops the circle from catching on
/// the seams. Pushing straight away from the wall keeps the motion along it,
/// which is what makes the player slide.
// snippet: resolve-circle
pub fn resolve_circle(maze: &Maze, mut position: Vec2, radius: f32) -> Vec2 {
    // A corner touches at most a few squares, so a few rounds are enough.
    for _ in 0..4 {
        let Some(push) = deepest_push(maze, position, radius) else {
            break;
        };
        position += push;
    }
    position
}
// end snippet: resolve-circle

// snippet: move-circle
/// Moves a circle one axis at a time, resolving after each.
///
/// The step must be much shorter than the radius, or a wall could be skipped.
pub fn move_circle(maze: &Maze, position: Vec2, delta: Vec2, radius: f32) -> Vec2 {
    let moved_x = resolve_circle(maze, position + Vec2::new(delta.x, 0.0), radius);
    resolve_circle(maze, moved_x + Vec2::new(0.0, delta.y), radius)
}
// end snippet: move-circle

/// How far the circle reaches into the walls around it. Zero when it is clear.
pub fn overlap_depth(maze: &Maze, position: Vec2, radius: f32) -> f32 {
    deepest_push(maze, position, radius).map_or(0.0, Vec2::length)
}

// snippet: deepest-push
fn deepest_push(maze: &Maze, position: Vec2, radius: f32) -> Option<Vec2> {
    let centre = (position / TILE_SIZE).floor().as_ivec2();
    let mut deepest: Option<Vec2> = None;

    for y in centre.y - 1..=centre.y + 1 {
        for x in centre.x - 1..=centre.x + 1 {
            if !maze.tile(x, y).is_wall() {
                continue;
            }
            let min = Vec2::new(x as f32, y as f32) * TILE_SIZE;
            if let Some(push) = push_out_of_square(position, radius, min) {
                if deepest.is_none_or(|d| push.length_squared() > d.length_squared()) {
                    deepest = Some(push);
                }
            }
        }
    }
    deepest
}
// end snippet: deepest-push

// snippet: push-out
fn push_out_of_square(position: Vec2, radius: f32, min: Vec2) -> Option<Vec2> {
    let max = min + Vec2::splat(TILE_SIZE);
    let closest = position.clamp(min, max);
    let away = position - closest;
    let distance = away.length();

    if distance >= radius {
        None
    } else if distance > 0.0 {
        Some(away / distance * (radius - distance))
    } else {
        // The centre is inside the square: leave by the nearest side.
        let exits = [
            Vec2::new(min.x - radius - position.x, 0.0),
            Vec2::new(max.x + radius - position.x, 0.0),
            Vec2::new(0.0, min.y - radius - position.y),
            Vec2::new(0.0, max.y + radius - position.y),
        ];
        exits
            .into_iter()
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
    }
}
// end snippet: push-out

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maze::MazeSize;

    const R: f32 = 0.3;

    /// In a size 5 maze, the cell (1,1) spans 2..4 metres on both axes and its
    /// north and west neighbours are the border.
    fn maze() -> Maze {
        Maze::generate(1, MazeSize::new(5).unwrap())
    }

    fn close(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-5
    }

    #[test]
    fn open_floor_is_unchanged() {
        let p = Vec2::new(3.0, 3.0);
        assert_eq!(resolve_circle(&maze(), p, R), p);
    }

    #[test]
    fn flat_wall_pushes_straight_out() {
        let p = resolve_circle(&maze(), Vec2::new(2.1, 3.0), R);
        assert!(close(p, Vec2::new(2.3, 3.0)), "{p}");
    }

    #[test]
    fn corner_pushes_out_of_both_walls() {
        let p = resolve_circle(&maze(), Vec2::new(2.1, 2.15), R);
        assert!(close(p, Vec2::new(2.3, 2.3)), "{p}");
    }

    #[test]
    fn diagonal_push_slides_along_the_wall() {
        let maze = maze();
        let mut p = Vec2::new(3.0, 2.3);
        p = move_circle(&maze, p, Vec2::new(0.05, -0.05), R);
        assert!(close(p, Vec2::new(3.05, 2.3)), "{p}");
    }

    #[test]
    fn centre_inside_a_wall_is_ejected() {
        let p = resolve_circle(&maze(), Vec2::new(1.9, 3.0), R);
        assert!(overlap_depth(&maze(), p, R) < 1e-5, "{p}");
    }
}
