//! What can be heard in the station, and from where.
//!
//! Only the facts are decided here: which sounds happen, at which place, how
//! many walls are in between and how loud the lasting ones are. Turning that
//! into samples is the job of the program that has a loudspeaker.

use std::collections::VecDeque;

use glam::Vec2;

use crate::arms::Cue;
use crate::biobots::{Kind, Voice};
use crate::breaking::creak_range;
use crate::game::DESTRUCTION_SECONDS;
use crate::lamps::{LampPattern, Lamps};
use crate::maze::{Maze, Tile, TilePos, DIRECTIONS, TILE_SIZE};
use crate::player::STRIDE;
use crate::rng::Rng;

// snippet: sound-constants
/// Metres walked from one footstep sound to the next: a step for every second
/// bob of the lantern, which is two a second at walking speed.
pub const FOOTSTEP_STRIDE: f32 = 2.0 * STRIDE;
/// Nothing further away than this is heard, in metres.
pub const HEARING_RANGE: f32 = 24.0;
/// Quiet time between two creaks, in seconds.
pub const CREAK_SECONDS: (f32, f32) = (6.0, 20.0);
/// How many tiles away from the player a creak may come from.
pub const CREAK_RADIUS: i32 = 4;
/// Quiet time between two scratching sounds, in seconds.
pub const HINT_SECONDS: (f32, f32) = (45.0, 120.0);
/// Most scratching sounds in one run.
pub const HINTS_PER_RUN: u32 = 4;
/// A scratch is at least this many tiles away along the corridors...
pub const HINT_PATH_TILES: u32 = 8;
/// ...and this far in a straight line, in metres.
pub const HINT_METRES: (f32, f32) = (8.0, 20.0);
/// Most lamps whose buzz is heard at once.
pub const BUZZ_LAYERS: usize = 4;
/// A steady lamp only hums, this much of a buzzing one.
pub const STEADY_BUZZ: f32 = 0.15;
// end snippet: sound-constants
/// Events kept while nobody collects them.
const MAX_EVENTS: usize = 256;
/// A creak starts this far in front of its wall, in metres.
const OUT: f32 = 0.05;

// snippet: sound-event
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundKind {
    /// `left` tells which boot it was.
    Footstep {
        left: bool,
    },
    /// A broken wire sparks for this long.
    Spark {
        seconds: f32,
    },
    Creak,
    /// Something that is not the station.
    Scratch,
    Escaped,
    Destroyed,
    /// The ray gun fires.
    Shot,
    /// The ray strikes something.
    Impact,
    /// The trigger of an empty gun.
    DryClick,
    /// A refill goes into the gun.
    PickUp,
    /// A blob warns that a bolt is coming, for this long.
    Charge {
        seconds: f32,
    },
    Bolt,
    /// A worm blows itself up.
    WormBurst,
    /// A shot kills a biobot.
    BiobotDeath,
    StickThrow,
    StickBounce,
    /// A glow stick snaps alight.
    StickLight,
    /// The astronaut dies.
    PlayerDeath,
}

/// One thing that happened and can be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundEvent {
    pub kind: SoundKind,
    /// Place on the floor plan in metres; `None` for the player's own sounds.
    pub position: Option<Vec2>,
    /// Wall tiles between the player and the place.
    pub walls: u32,
    /// A random number so that no two sounds of a kind are alike.
    pub variation: u32,
}
// end snippet: sound-event

/// The buzz of one lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buzz {
    /// Which lamp, so that its sound can go on without a break.
    pub lamp: u32,
    pub position: Vec2,
    /// From 0 to 1: it follows the light.
    pub level: f32,
    pub walls: u32,
}

/// Most biobots of one kind heard at once.
pub const CRAWL_LAYERS: usize = 2;

// snippet: crawl-voices
/// The lasting voice of one biobot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crawl {
    /// Which biobot, so that its sound goes on without a break.
    pub id: u32,
    pub position: Vec2,
    /// From 0 to 1; distance and walls are added by whoever plays it.
    pub walls: u32,
    pub chasing: bool,
}

/// The nearest biobots of one kind that can be heard, nearest first.
pub(crate) fn crawls(
    maze: &Maze,
    voices: &[Voice],
    kind: Kind,
    listener: Vec2,
) -> [Option<Crawl>; CRAWL_LAYERS] {
    let mut near: Vec<(f32, &Voice)> = voices
        .iter()
        .filter(|voice| voice.id.kind == kind)
        .map(|voice| (voice.at.distance(listener), voice))
        .filter(|&(distance, _)| distance <= HEARING_RANGE)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut layers = [None; CRAWL_LAYERS];
    for (slot, (_, voice)) in layers.iter_mut().zip(near) {
        *slot = Some(Crawl {
            id: voice.id.index as u32,
            position: voice.at,
            walls: walls_in(maze, listener, voice.at),
            chasing: voice.chasing,
        });
    }
    layers
}
// end snippet: crawl-voices

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Breathing {
    /// One breath in and out, in seconds.
    pub period_seconds: f32,
    /// From 0 (nothing) to 1.
    pub level: f32,
}

/// The sounds that go on and on, as they are right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambience {
    /// 1 while the station hums, 0 once it stops.
    pub hum: f32,
    pub buzz: [Option<Buzz>; BUZZ_LAYERS],
    pub breathing: Breathing,
    /// The noise of the break-up, 0 to 1.
    pub roar: f32,
    /// The feet of the nearest worms and the hum of the nearest blobs.
    pub worms: [Option<Crawl>; CRAWL_LAYERS],
    pub blobs: [Option<Crawl>; CRAWL_LAYERS],
}

// snippet: breathing
/// How the player breathes with this much time left: calmly above a minute,
/// then faster and louder all the way to zero.
pub fn breathing(seconds_left: f32) -> Breathing {
    const CALM: (f32, f32) = (4.5, 0.12);
    const PANIC: (f32, f32) = (1.6, 0.35);
    const WORRY_SECONDS: f32 = 60.0;
    let calm = (seconds_left / WORRY_SECONDS).clamp(0.0, 1.0);
    if calm >= 1.0 {
        return Breathing {
            period_seconds: CALM.0,
            level: CALM.1,
        };
    }
    Breathing {
        period_seconds: PANIC.0 + (CALM.0 - PANIC.0) * calm,
        level: PANIC.1 + (CALM.1 - PANIC.1) * calm,
    }
}
// end snippet: breathing

// snippet: roar
/// The roar of the station this long after it started to break apart. It grows
/// like the shaking of the picture, and stops when the picture is black.
pub fn roar(seconds: f32) -> f32 {
    if seconds >= DESTRUCTION_SECONDS {
        0.0
    } else {
        (seconds / DESTRUCTION_SECONDS).max(0.0).powi(2)
    }
}
// end snippet: roar

// snippet: walls-between
/// Counts the wall tiles a straight line crosses on the floor plan. It visits
/// the tiles one by one, in order, the way the renderer walks a ray through
/// the grid, but in two dimensions.
pub fn walls_between(is_wall: impl Fn(i32, i32) -> bool, from: Vec2, to: Vec2) -> u32 {
    let (a, b) = (from / TILE_SIZE, to / TILE_SIZE);
    let way = b - a;
    let mut tile = a.floor().as_ivec2();
    let end = b.floor().as_ivec2();
    let step = (end - tile).signum();
    // How far along the line (0 to 1) one whole tile is, on each axis...
    let delta = Vec2::new(1.0 / way.x.abs(), 1.0 / way.y.abs());
    // ...and how far along the first border is.
    let first = |start: f32, tile: i32, way: f32, delta: f32| {
        if way > 0.0 {
            (tile as f32 + 1.0 - start) * delta
        } else {
            (start - tile as f32) * delta
        }
    };
    let mut next_x = first(a.x, tile.x, way.x, delta.x);
    let mut next_y = first(a.y, tile.y, way.y, delta.y);

    let mut walls = 0;
    while tile != end {
        // Cross whichever border comes first. Exactly through a corner, the
        // X border is crossed first.
        if tile.y == end.y || (tile.x != end.x && next_x <= next_y) {
            tile.x += step.x;
            next_x += delta.x;
        } else {
            tile.y += step.y;
            next_y += delta.y;
        }
        walls += u32::from(is_wall(tile.x, tile.y));
    }
    walls
}
// end snippet: walls-between

fn walls_in(maze: &Maze, from: Vec2, to: Vec2) -> u32 {
    walls_between(|x, y| maze.tile(x, y).is_wall(), from, to)
}

fn centre(tile: TilePos) -> Vec2 {
    Vec2::new(tile.x as f32 + 0.5, tile.y as f32 + 0.5) * TILE_SIZE
}

// snippet: buzz-choice
/// The lamps near enough to be heard, the nearest first. A lamp is chosen by
/// where it is and not by its light this instant, so that the same few lamps
/// keep their voices while they flicker.
pub(crate) fn buzzing_lamps(
    maze: &Maze,
    lamps: &Lamps,
    listener: Vec2,
    tick: u64,
) -> [Option<Buzz>; BUZZ_LAYERS] {
    let mut near: Vec<(f32, usize)> = lamps
        .all()
        .iter()
        .enumerate()
        .filter(|(_, lamp)| lamp.pattern != LampPattern::Dead)
        .map(|(i, lamp)| (centre(lamp.tile).distance(listener), i))
        .filter(|&(distance, _)| distance <= HEARING_RANGE)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut buzz = [None; BUZZ_LAYERS];
    for (slot, (_, i)) in buzz.iter_mut().zip(near) {
        let lamp = lamps.all()[i];
        let position = centre(lamp.tile);
        let loudness = if lamp.pattern == LampPattern::Steady {
            STEADY_BUZZ
        } else {
            1.0
        };
        *slot = Some(Buzz {
            lamp: i as u32,
            position,
            level: lamp.brightness(tick) * loudness,
            walls: walls_in(maze, listener, position),
        });
    }
    buzz
}
// end snippet: buzz-choice

/// Decides when the sounds of a run happen. It has random numbers of its own:
/// nothing it does can change the maze, the lamps, the sparks or the map.
#[derive(Clone, Debug)]
pub(crate) struct SoundDirector {
    rng: Rng,
    creak_ticks: u32,
    hint_ticks: u32,
    hints_left: u32,
    events: Vec<SoundEvent>,
}

fn wait(rng: &mut Rng, seconds: (f32, f32)) -> u32 {
    (rng.range_f32(seconds.0, seconds.1) * 60.0).round() as u32
}

impl SoundDirector {
    pub(crate) fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            creak_ticks: wait(&mut rng, CREAK_SECONDS),
            hint_ticks: wait(&mut rng, HINT_SECONDS),
            hints_left: HINTS_PER_RUN,
            rng,
            events: Vec::new(),
        }
    }

    pub(crate) fn drain(&mut self) -> Vec<SoundEvent> {
        std::mem::take(&mut self.events)
    }

    fn push(&mut self, kind: SoundKind, position: Option<Vec2>, walls: u32) {
        if self.events.len() < MAX_EVENTS {
            let variation = self.rng.next_u32();
            self.add(kind, position, walls, variation);
        }
    }

    // snippet: gun-sound
    /// A sound of the gun. It brings its own random number: taking one from
    /// the sound stream would move every later creak and scratch.
    pub(crate) fn gun(&mut self, maze: &Maze, listener: Vec2, cue: Cue) {
        let walls = cue.position.map_or(0, |at| walls_in(maze, listener, at));
        if self.events.len() < MAX_EVENTS {
            self.add(cue.kind, cue.position, walls, cue.variation);
        }
    }
    // end snippet: gun-sound

    /// A sound of a biobot or of a glow stick. Like the gun's, it brings its
    /// own random number, and it is dropped when too far to hear.
    pub(crate) fn happening(
        &mut self,
        maze: &Maze,
        listener: Vec2,
        kind: SoundKind,
        position: Vec2,
        variation: u32,
    ) {
        if position.distance(listener) <= HEARING_RANGE && self.events.len() < MAX_EVENTS {
            let walls = walls_in(maze, listener, position);
            self.add(kind, Some(position), walls, variation);
        }
    }

    /// The astronaut's own end, heard from inside the helmet.
    pub(crate) fn died(&mut self, variation: u32) {
        self.add(SoundKind::PlayerDeath, None, 0, variation);
    }

    fn add(&mut self, kind: SoundKind, position: Option<Vec2>, walls: u32, variation: u32) {
        self.events.push(SoundEvent {
            kind,
            position,
            walls,
            variation,
        });
    }

    // snippet: footsteps
    /// One footstep each time the distance walked passes another stride. Only
    /// real movement is counted, so pushing against a wall is silent.
    pub(crate) fn walked(&mut self, before: f32, after: f32) {
        let steps = (after / FOOTSTEP_STRIDE) as u32;
        if steps > (before / FOOTSTEP_STRIDE) as u32 {
            let left = steps % 2 == 1;
            self.push(SoundKind::Footstep { left }, None, 0);
        }
    }
    // end snippet: footsteps

    // snippet: spark-event
    /// A wire at `position` started to spark.
    pub(crate) fn spark(&mut self, maze: &Maze, listener: Vec2, position: Vec2, seconds: f32) {
        if position.distance(listener) <= HEARING_RANGE {
            let walls = walls_in(maze, listener, position);
            self.push(SoundKind::Spark { seconds }, Some(position), walls);
        }
    }
    // end snippet: spark-event

    pub(crate) fn run_ended(&mut self, kind: SoundKind) {
        self.push(kind, None, 0);
    }

    // snippet: sound-timers
    /// One tick of a running game: creaks and, rarely, something else.
    pub(crate) fn tick(&mut self, maze: &Maze, listener: Vec2, seconds_left: f32) {
        // In the last minute the metal groans more often. A long wait drawn
        // earlier is cut short, without drawing a new random number.
        let range = creak_range(seconds_left);
        let longest = (range.1 * 60.0).round() as u32;
        self.creak_ticks = self.creak_ticks.min(longest).max(1) - 1;
        if self.creak_ticks == 0 {
            self.creak_ticks = wait(&mut self.rng, range);
            self.creak(maze, listener);
        }
        if self.hints_left > 0 {
            self.hint_ticks -= 1;
            if self.hint_ticks == 0 {
                self.hint_ticks = wait(&mut self.rng, HINT_SECONDS);
                self.scratch(maze, listener);
            }
        }
    }
    // end snippet: sound-timers

    fn choose<T: Copy>(&mut self, list: &[T]) -> Option<T> {
        (!list.is_empty()).then(|| list[self.rng.below(list.len() as u32) as usize])
    }

    // snippet: creak-place
    /// The metal groans somewhere on a wall face near the player.
    fn creak(&mut self, maze: &Maze, listener: Vec2) {
        let here = (listener / TILE_SIZE).floor().as_ivec2();
        let mut faces = Vec::new();
        for y in here.y - CREAK_RADIUS..=here.y + CREAK_RADIUS {
            for x in here.x - CREAK_RADIUS..=here.x + CREAK_RADIUS {
                if !maze.contains(x, y) || !maze.tile(x, y).is_wall() {
                    continue;
                }
                for (dx, dy) in DIRECTIONS {
                    if maze.tile(x + dx, y + dy) == Tile::Floor {
                        let middle = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * TILE_SIZE;
                        let normal = Vec2::new(dx as f32, dy as f32);
                        faces.push(middle + normal * (TILE_SIZE / 2.0 + OUT));
                    }
                }
            }
        }
        if let Some(position) = self.choose(&faces) {
            let walls = walls_in(maze, listener, position);
            self.push(SoundKind::Creak, Some(position), walls);
        }
    }
    // end snippet: creak-place

    // snippet: scratch-place
    /// Something scratches the metal: far along the corridors, far in a
    /// straight line and never where the player could see it. If no tile fits,
    /// nothing is heard this time.
    fn scratch(&mut self, maze: &Maze, listener: Vec2) {
        let here = (listener / TILE_SIZE).floor().as_uvec2();
        let from = TilePos {
            x: here.x,
            y: here.y,
        };
        let places: Vec<(Vec2, u32)> = tiles_at_least(maze, from, HINT_PATH_TILES)
            .into_iter()
            .map(centre)
            .filter(|p| (HINT_METRES.0..=HINT_METRES.1).contains(&p.distance(listener)))
            .map(|p| (p, walls_in(maze, listener, p)))
            .filter(|&(_, walls)| walls > 0)
            .collect();
        if let Some((position, walls)) = self.choose(&places) {
            self.hints_left -= 1;
            self.push(SoundKind::Scratch, Some(position), walls);
        }
    }
    // end snippet: scratch-place
}

/// Floor tiles whose shortest way from `from` is at least `least` tiles long,
/// found by a breadth-first search.
fn tiles_at_least(maze: &Maze, from: TilePos, least: u32) -> Vec<TilePos> {
    let n = maze.size().tiles();
    let index = |t: TilePos| (t.y * n + t.x) as usize;
    let mut seen = vec![false; (n * n) as usize];
    seen[index(from)] = true;
    let mut queue = VecDeque::from([(from, 0)]);
    let mut far = Vec::new();
    while let Some((tile, distance)) = queue.pop_front() {
        if distance >= least && maze.tile(tile.x as i32, tile.y as i32) == Tile::Floor {
            far.push(tile);
        }
        for next in maze.open_neighbours(tile) {
            if !seen[index(next)] {
                seen[index(next)] = true;
                queue.push_back((next, distance + 1));
            }
        }
    }
    far
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counts walls on a map drawn as text, one character per tile.
    fn count(map: &[&str], from: (f32, f32), to: (f32, f32)) -> u32 {
        let wall = |x: i32, y: i32| {
            map.get(y as usize)
                .and_then(|row| row.as_bytes().get(x as usize))
                .is_none_or(|&c| c == b'#')
        };
        let metres = |(x, y): (f32, f32)| Vec2::new(x, y) * TILE_SIZE;
        walls_between(wall, metres(from), metres(to))
    }

    #[test]
    fn an_open_corridor_has_no_wall() {
        let map = ["#######", "#.....#", "#######"];
        assert_eq!(count(&map, (1.5, 1.5), (5.5, 1.5)), 0);
        assert_eq!(count(&map, (1.5, 1.5), (1.7, 1.2)), 0);
    }

    #[test]
    fn walls_are_counted_one_by_one_both_ways() {
        let map = ["#########", "#.#.#.#.#", "#########"];
        assert_eq!(count(&map, (1.5, 1.5), (3.5, 1.5)), 1);
        assert_eq!(count(&map, (1.5, 1.5), (7.5, 1.5)), 3);
        assert_eq!(count(&map, (7.5, 1.5), (1.5, 1.5)), 3);
    }

    #[test]
    fn a_slanted_line_visits_every_tile_it_crosses() {
        let map = ["....", ".#..", "..#.", "...."];
        assert_eq!(count(&map, (0.5, 0.7), (3.5, 3.1)), 2);
        assert_eq!(count(&map, (3.5, 3.1), (0.5, 0.7)), 2);
        assert_eq!(count(&map, (0.5, 3.5), (0.5, 0.5)), 0);
    }
}
