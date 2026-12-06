//! Where the parts of a biobot are. The renderer draws these spheres and a
//! shot is tested against these spheres, so what is seen is what is hit.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::maze::{Maze, Tile, TilePos, DIRECTIONS, TILE_SIZE, WALL_HEIGHT};
use crate::rng::Rng;

use super::{
    brain::{centre, State},
    Blob, Worm, BLOB_RADIUS, WORM_HEAD_RADIUS, WORM_SEGMENT_RADIUS, WORM_SPACING,
};

/// A head and six segments.
pub const WORM_PARTS: usize = 7;
/// Height of the path of a worm that crawls on a wall, in metres.
const WALL_CRAWL: f32 = 1.5;
/// A change of surface takes this much of the way, in metres.
const TURN: f32 = 1.1;
/// The zigzag: how far to each side, and the length of one wave, in metres.
const ZIGZAG_WANDER: f32 = 0.07;
const ZIGZAG_CHASE: f32 = 0.12;
const ZIGZAG_WAVE: f32 = 0.45;
/// A blob floats around this height.
const FLOAT_HEIGHT: f32 = 1.7;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sphere {
    pub centre: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// The first `len` are used; the head comes first.
    pub spheres: [Sphere; WORM_PARTS],
    pub len: u8,
    /// Away from the surface the head crawls on.
    pub up: Vec3,
}

impl Body {
    pub fn parts(&self) -> &[Sphere] {
        &self.spheres[..usize::from(self.len)]
    }
}

// snippet: worm-surface
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Floor,
    Ceiling,
    /// The wall on this side: an index into `DIRECTIONS`.
    Wall(usize),
}

impl Surface {
    /// From the middle line of the corridor to a part of radius `r` lying on
    /// this surface. `y` is the height itself.
    fn offset(self, r: f32) -> Vec3 {
        match self {
            Surface::Floor => Vec3::new(0.0, r, 0.0),
            Surface::Ceiling => Vec3::new(0.0, WALL_HEIGHT - r, 0.0),
            Surface::Wall(side) => {
                let (dx, dy) = DIRECTIONS[side];
                let out = TILE_SIZE / 2.0 - r;
                Vec3::new(dx as f32 * out, WALL_CRAWL, dy as f32 * out)
            }
        }
    }

    pub fn up(self) -> Vec3 {
        match self {
            Surface::Floor => Vec3::Y,
            Surface::Ceiling => Vec3::NEG_Y,
            Surface::Wall(side) => {
                let (dx, dy) = DIRECTIONS[side];
                Vec3::new(-dx as f32, 0.0, -dy as f32)
            }
        }
    }

    /// Whether a worm can step from one to the other: floor and ceiling only
    /// meet by way of a wall.
    pub fn next_to(self, other: Surface) -> bool {
        self == other || (matches!(self, Surface::Wall(_)) != matches!(other, Surface::Wall(_)))
    }

    /// Whether the whole way from `from` to `to` has this surface.
    pub fn along(self, maze: &Maze, from: TilePos, to: TilePos) -> bool {
        let Surface::Wall(side) = self else {
            return true;
        };
        let (dx, dy) = DIRECTIONS[side];
        [from, to]
            .iter()
            .all(|t| maze.tile(t.x as i32 + dx, t.y as i32 + dy) != Tile::Floor)
    }
}

/// Which surface the next leg is crawled on: mostly the same as before.
fn choose_surface(maze: &Maze, from: TilePos, to: TilePos, now: Surface, rng: &mut Rng) -> Surface {
    let stays = now.along(maze, from, to);
    if stays && rng.below(10) < 6 {
        return now;
    }
    let all = [Surface::Floor, Surface::Ceiling]
        .into_iter()
        .chain((0..4).map(Surface::Wall));
    let others: Vec<Surface> = all
        .filter(|&s| s != now && s.along(maze, from, to))
        // A wall that ends leaves the floor or the ceiling.
        .filter(|&s| {
            if stays {
                now.next_to(s)
            } else {
                !matches!(s, Surface::Wall(_))
            }
        })
        .collect();
    if others.is_empty() {
        return if stays { now } else { Surface::Floor };
    }
    others[rng.below(others.len() as u32) as usize]
}
// end snippet: worm-surface

/// One way from tile to tile, and how the worm went along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub from: TilePos,
    pub to: TilePos,
    pub surface: Surface,
    /// The odometer when the head left `from`.
    pub start: f32,
    /// How wide the zigzag is on this leg.
    pub zigzag: f32,
}

impl Leg {
    /// The way a new worm is imagined to have come, for its tail to lie on.
    pub fn first(from: TilePos, to: TilePos) -> Self {
        Self {
            from,
            to,
            surface: Surface::Floor,
            start: -TILE_SIZE,
            zigzag: ZIGZAG_WANDER,
        }
    }

    fn direction(&self) -> Vec2 {
        (centre(self.to) - centre(self.from)).normalize_or(Vec2::X)
    }

    /// The sideways direction of the zigzag, in the plane of the surface.
    fn across(&self) -> Vec3 {
        match self.surface {
            Surface::Wall(_) => Vec3::Y,
            _ => {
                let d = self.direction();
                Vec3::new(-d.y, 0.0, d.x)
            }
        }
    }
}

impl Worm {
    /// The walker has just set off on a new leg.
    pub(super) fn start_leg(&mut self, maze: &Maze) {
        let (from, to) = (self.walker.from, self.walker.to);
        let surface = choose_surface(maze, from, to, self.legs[0].surface, &mut self.brain.rng);
        self.legs[1] = self.legs[0];
        self.legs[0] = Leg {
            from,
            to,
            surface,
            start: self.walker.odometer - self.walker.progress * TILE_SIZE,
            zigzag: if self.brain.chasing() {
                ZIGZAG_CHASE
            } else {
                ZIGZAG_WANDER
            },
        };
    }
}

// snippet: worm-path
/// Where a part of radius `r` is when it is `s` metres along the way the worm
/// has walked. Every part follows this one path, so the body follows the head.
pub fn path(legs: &[Leg; 2], s: f32, r: f32) -> (Vec3, Vec3) {
    let current = s >= legs[0].start;
    let leg = if current { &legs[0] } else { &legs[1] };
    let along = ((s - leg.start) / TILE_SIZE).clamp(0.0, 1.0);
    let flat = centre(leg.from).lerp(centre(leg.to), along);
    let mut offset = leg.surface.offset(r);
    let mut across = leg.across();
    let mut zigzag = leg.zigzag;
    let mut up = leg.surface.up();
    // Just after a middle, slide over from the surface of the leg before.
    let t = (s - leg.start) / TURN;
    if current && t < 1.0 {
        let before = &legs[1];
        let old = before.surface.offset(r);
        // Through the corner of the corridor, where wall and floor meet.
        let corner = match (before.surface, leg.surface) {
            (Surface::Wall(_), Surface::Floor | Surface::Ceiling) => {
                Vec3::new(old.x, offset.y, old.z)
            }
            (Surface::Floor | Surface::Ceiling, Surface::Wall(_)) => {
                Vec3::new(offset.x, old.y, offset.z)
            }
            _ => (old + offset) / 2.0,
        };
        let t = t.max(0.0);
        offset = old.lerp(corner, t).lerp(corner.lerp(offset, t), t);
        across = before.across().lerp(across, t);
        zigzag = before.zigzag + (zigzag - before.zigzag) * t;
        up = before.surface.up().lerp(up, t).normalize_or(up);
    }
    let wave = (s * TAU / ZIGZAG_WAVE).sin() * zigzag;
    (Vec3::new(flat.x, 0.0, flat.y) + offset + across * wave, up)
}
// end snippet: worm-path

/// The distance walked, `alpha` of the way from the last tick to this one.
fn walked(worm: &Worm, alpha: f32) -> f32 {
    let w = &worm.walker;
    w.previous_odometer + (w.odometer - w.previous_odometer) * alpha
}

pub fn worm_head(worm: &Worm, alpha: f32) -> Vec3 {
    path(&worm.legs, walked(worm, alpha), WORM_HEAD_RADIUS).0
}

// snippet: worm-body
pub fn worm(worm: &Worm, alpha: f32) -> Body {
    let head = walked(worm, alpha);
    let mut spheres = [Sphere::default(); WORM_PARTS];
    for (i, sphere) in spheres.iter_mut().enumerate() {
        let radius = if i == 0 {
            WORM_HEAD_RADIUS
        } else {
            WORM_SEGMENT_RADIUS
        };
        *sphere = Sphere {
            centre: path(&worm.legs, head - i as f32 * WORM_SPACING, radius).0,
            radius,
        };
    }
    Body {
        spheres,
        len: WORM_PARTS as u8,
        up: path(&worm.legs, head, WORM_HEAD_RADIUS).1,
    }
}
// end snippet: worm-body

// snippet: blob-body
/// Where a blob floats: over its place on the floor plan, bobbing and drifting.
pub fn blob_centre(blob: &Blob, tick: u64, alpha: f32) -> Vec3 {
    let flat = blob.previous.lerp(blob.walker.position(), alpha);
    // A dead blob stops where it was.
    let ticks = match blob.brain.state {
        State::Dead { since } => since as f32,
        _ => (tick as f32 - 1.0 + alpha).max(0.0),
    };
    let t = ticks / 60.0 + blob.phase;
    let height = FLOAT_HEIGHT + 0.4 * (t * 1.3).sin() + 0.08 * (t * 3.7).sin();
    Vec3::new(
        flat.x + 0.14 * (t * 0.9).sin(),
        height,
        flat.y + 0.14 * (t * 0.7).cos(),
    )
}
// end snippet: blob-body

pub fn blob(blob: &Blob, tick: u64, alpha: f32) -> Body {
    let mut spheres = [Sphere::default(); WORM_PARTS];
    spheres[0] = Sphere {
        centre: blob_centre(blob, tick, alpha),
        radius: BLOB_RADIUS,
    };
    Body {
        spheres,
        len: 1,
        up: Vec3::Y,
    }
}
