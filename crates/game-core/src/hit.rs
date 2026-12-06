//! Where a ray from inside the station first meets something solid.
//!
//! This is the walk the renderer makes for every pixel, done once for a shot:
//! tile border by tile border on the floor plan, with the floor or the ceiling
//! as the limit.

use glam::{Vec2, Vec3};

use crate::biobots::{BiobotId, Body, Kind, Part};
use crate::maze::{Maze, Tile, TilePos, TILE_SIZE, WALL_HEIGHT};

/// More borders than any ray can cross in the largest maze.
const MAX_STEPS: u32 = 256;

// snippet: hit-types
/// What was hit. Later modules add things that are not part of the station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Wall,
    Floor,
    Ceiling,
    /// The airlock of the shuttle bay.
    Door,
    /// One of the living things.
    Biobot {
        id: BiobotId,
        part: Part,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub kind: HitKind,
    /// The wall or door tile; for floor and ceiling, the tile under the point.
    pub tile: TilePos,
    /// Unit vector out of the face that was hit.
    pub normal: Vec3,
    pub point: Vec3,
    /// Metres from the start of the ray.
    pub distance: f32,
}
// end snippet: hit-types

// snippet: hit-cast
/// Follows a ray until it meets a wall, the floor or the ceiling. `origin`
/// must be in open space and `direction` of length 1. There is no range limit:
/// the outer walls stop every ray.
pub fn cast(maze: &Maze, origin: Vec3, direction: Vec3) -> Hit {
    // How far the ray goes before it meets the floor or the ceiling.
    let (mut limit, mut kind, mut normal) = (f32::MAX, HitKind::Floor, Vec3::Y);
    if direction.y < -1e-9 {
        limit = origin.y / -direction.y;
    } else if direction.y > 1e-9 {
        limit = (WALL_HEIGHT - origin.y) / direction.y;
        (kind, normal) = (HitKind::Ceiling, Vec3::NEG_Y);
    }

    let flat = Vec2::new(direction.x, direction.z);
    let from = Vec2::new(origin.x, origin.z) / TILE_SIZE;
    // How far the ray travels to cross one whole tile on each axis...
    let delta = Vec2::splat(TILE_SIZE) / flat.abs().max(Vec2::splat(1e-9));
    // ...and to reach the first border on each axis.
    let ahead = |inside: f32, way: f32| {
        if way >= 0.0 {
            1.0 - inside
        } else {
            inside
        }
    };
    let inside = from - from.floor();
    let mut side = Vec2::new(ahead(inside.x, flat.x), ahead(inside.y, flat.y)) * delta;
    let mut tile = from.floor().as_ivec2();
    let step = (
        if flat.x >= 0.0 { 1 } else { -1 },
        if flat.y >= 0.0 { 1 } else { -1 },
    );

    for _ in 0..MAX_STEPS {
        // Cross whichever border comes first. Exactly through a corner it is
        // the one across Z, as in the renderer.
        let across_x = side.x < side.y;
        let distance = side.x.min(side.y);
        if distance >= limit {
            break;
        }
        if across_x {
            side.x += delta.x;
            tile.x += step.0;
        } else {
            side.y += delta.y;
            tile.y += step.1;
        }
        let found = maze.tile(tile.x, tile.y);
        if found != Tile::Floor {
            let normal = if across_x {
                Vec3::new(-step.0 as f32, 0.0, 0.0)
            } else {
                Vec3::new(0.0, 0.0, -step.1 as f32)
            };
            return Hit {
                kind: if found == Tile::Exit {
                    HitKind::Door
                } else {
                    HitKind::Wall
                },
                tile: TilePos {
                    x: tile.x.max(0) as u32,
                    y: tile.y.max(0) as u32,
                },
                normal,
                point: origin + direction * distance,
                distance,
            };
        }
    }

    let point = origin + direction * limit;
    Hit {
        kind,
        tile: TilePos {
            x: (point.x / TILE_SIZE).max(0.0) as u32,
            y: (point.z / TILE_SIZE).max(0.0) as u32,
        },
        normal,
        point,
        distance: limit,
    }
}
// end snippet: hit-cast

// snippet: biobot-hit
/// Like `cast`, with living things in the way. The walls are asked first; then
/// every sphere of every body, and the nearest of all is what the ray meets.
/// So a wall protects what is behind it, and a segment protects the head.
pub fn cast_biobots(
    maze: &Maze,
    origin: Vec3,
    direction: Vec3,
    targets: &[(BiobotId, Body)],
) -> Hit {
    let mut hit = cast(maze, origin, direction);
    for (id, body) in targets {
        for (i, sphere) in body.parts().iter().enumerate() {
            let Some(distance) = ray_sphere(origin, direction, sphere.centre, sphere.radius) else {
                continue;
            };
            if distance < hit.distance {
                let point = origin + direction * distance;
                let part = match (id.kind, i) {
                    (Kind::Blob, _) => Part::Blob,
                    (Kind::Worm, 0) => Part::WormHead,
                    (Kind::Worm, i) => Part::WormSegment(i as u8),
                };
                hit = Hit {
                    kind: HitKind::Biobot { id: *id, part },
                    tile: crate::biobots::tile_of(Vec2::new(point.x, point.z)),
                    normal: (point - sphere.centre).normalize_or(-direction),
                    point,
                    distance,
                };
            }
        }
    }
    hit
}

/// How far along the ray it first enters the sphere, if it does.
fn ray_sphere(origin: Vec3, direction: Vec3, centre: Vec3, radius: f32) -> Option<f32> {
    let to = centre - origin;
    // The nearest the ray comes to the centre, and how near that is.
    let along = to.dot(direction);
    let miss = to.length_squared() - along * along;
    let half = radius * radius - miss;
    if half < 0.0 {
        return None;
    }
    let (enter, leave) = (along - half.sqrt(), along + half.sqrt());
    (leave > 0.0).then_some(enter.max(0.0))
}
// end snippet: biobot-hit
