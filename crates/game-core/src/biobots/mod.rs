//! The biobots: living drones that grew in the dark of the station.
//!
//! There are two plain lists, worms and blobs. Both walk the corridors with
//! the same walker and decide with the same brain; they differ in what they
//! sense, how they look and how they kill.

pub mod body;
pub mod bolt;
pub mod brain;
pub mod paths;
pub mod place;

use glam::{Vec2, Vec3};

use crate::death::DeathCause;
use crate::hit::cast;
use crate::maze::{Maze, TilePos};
use crate::rng::Rng;
use crate::sticks::Stick;

pub use body::{Body, Leg, Sphere, Surface};
pub use bolt::Bolt;
pub use brain::{centre, floor_neighbours, tile_of, Brain, Sensed, State, Target, Walker};
pub use paths::Field;

// snippet: biobot-constants
/// The random stream for where biobots start, apart from the maze, the sparks,
/// the lamps and the refills.
pub const BIOBOT_STREAM: u64 = 1 << 34;
/// No biobot starts nearer to the start than this, in tiles of corridor...
pub const SPAWN_MIN_FROM_START: u32 = 10;
/// ...or nearer to another one than this.
pub const SPAWN_SPACING: u32 = 6;
/// How far along the corridors a biobot looks, in tiles.
pub const PATH_LIMIT: u32 = 12;
/// A chase never lasts longer: 7 s, in ticks.
pub const MAX_CHASE: u32 = 420;
/// After that it ignores everything for 5 s.
pub const GIVE_UP: u64 = 300;
/// How long a biobot that lost its prey keeps looking.
pub const WORM_SEARCH: u64 = 240;
pub const BLOB_SEARCH: u64 = 360;
/// How far a worm feels the ground, in tiles of corridor.
pub const WORM_FEEL_WALK: u32 = 6;
pub const WORM_FEEL_RUN: u32 = 9;
pub const WORM_FEEL_STICK: u32 = 6;
/// Speeds in metres per second. The player walks at 3 and runs at 5.
pub const WORM_WANDER_SPEED: f32 = 0.9;
pub const WORM_CHASE_SPEED: f32 = 2.2;
pub const BLOB_WANDER_SPEED: f32 = 0.6;
pub const BLOB_CHASE_SPEED: f32 = 1.3;
/// The shape of a worm, in metres: a head and six segments.
pub const WORM_HEAD_RADIUS: f32 = 0.08;
pub const WORM_SEGMENT_RADIUS: f32 = 0.06;
pub const WORM_SPACING: f32 = 0.12;
/// A blob is a little bigger than a baseball.
pub const BLOB_RADIUS: f32 = 0.09;
/// A blob this near to the body of the player kills.
pub const BLOB_TOUCH: f32 = 0.4;
/// How far a blob sees a light, in metres.
pub const BLOB_SIGHT: f32 = 16.0;
/// The player's body for bolts and touches: an upright line with a thickness.
pub const PLAYER_BODY_RADIUS: f32 = 0.3;
pub const PLAYER_BODY_HEIGHT: f32 = 1.8;
/// Where a blob aims on a player: the helmet lantern.
pub const PLAYER_AIM_HEIGHT: f32 = 1.4;
// end snippet: biobot-constants

/// The glow of a dead biobot fades in this many ticks...
pub const DEAD_GLOW_TICKS: u64 = 60;
/// ...and what is left of it is gone after this many.
pub const DEAD_GONE_TICKS: u64 = 240;
/// The light of a bursting worm.
pub const BURST_TICKS: u64 = 18;
/// Biobots further than this are not drawn, and never more than this many.
pub const DRAW_RANGE: f32 = 14.0;
pub const MAX_DRAWN_BIOBOTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Worm,
    Blob,
}

/// Which biobot: the kind, and its place in the list of that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiobotId {
    pub kind: Kind,
    pub index: usize,
}

/// Which part of a biobot a shot met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    WormHead,
    WormSegment(u8),
    Blob,
}

/// What a biobot knows of the player.
#[derive(Clone, Copy, Debug)]
pub struct Quarry {
    pub position: Vec2,
    /// Whether the player really moved in this tick.
    pub moved: bool,
    pub running: bool,
    pub lantern_on: bool,
    /// The flash of a shot is lighting the player up.
    pub flash: bool,
}

impl Quarry {
    pub fn aim_point(&self) -> Vec3 {
        Vec3::new(self.position.x, PLAYER_AIM_HEIGHT, self.position.y)
    }
}

/// Everything outside the biobots that one tick of them needs.
#[derive(Clone, Copy, Debug)]
pub struct World<'a> {
    pub maze: &'a Maze,
    pub tick: u64,
    pub player: Quarry,
    pub sticks: &'a [Stick],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// A blob started to glow: a bolt is coming.
    Charge,
    Bolt,
    /// A worm blew itself up.
    Burst,
    Killed(DeathCause),
}

/// Something a biobot did, for the ears and for the rules of the run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiobotEvent {
    pub what: What,
    pub at: Vec3,
    /// Gives each sound a slightly different voice.
    pub variation: u32,
}

#[derive(Clone, Debug)]
pub struct Worm {
    pub walker: Walker,
    pub brain: Brain,
    /// The leg being walked, and the one before it, where the tail still is.
    pub legs: [Leg; 2],
    /// Where and when it blew up.
    pub burst: Option<(u64, Vec3)>,
}

#[derive(Clone, Debug)]
pub struct Blob {
    pub walker: Walker,
    pub brain: Brain,
    pub last_bolt: Option<u64>,
    /// Where it was a tick ago, for smooth drawing.
    pub previous: Vec2,
    /// Moves its bobbing, so that two blobs do not float together.
    pub phase: f32,
}

/// One biobot ready to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub kind: Kind,
    pub body: Body,
    /// 1 while alive, fading after death.
    pub glow: f32,
    /// How far a blob is into its warning, 0 to 1.
    pub charge: f32,
    pub dead: bool,
}

/// A voice that lasts: a worm's feet or a blob's hum.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    pub id: BiobotId,
    pub at: Vec2,
    pub chasing: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Biobots {
    pub worms: Vec<Worm>,
    pub blobs: Vec<Blob>,
    bolts: Vec<Bolt>,
}

impl Worm {
    /// A worm resting in `tile`, its body trailing toward a neighbour.
    pub fn new(maze: &Maze, tile: TilePos, rng: Rng) -> Self {
        let behind = brain::floor_neighbours(maze, tile)
            .first()
            .copied()
            .unwrap_or(tile);
        let leg = Leg::first(behind, tile);
        Self {
            walker: Walker::at(tile),
            brain: Brain::new(maze, tile, rng),
            legs: [leg, leg],
            burst: None,
        }
    }

    pub fn alive(&self) -> bool {
        !matches!(self.brain.state, State::Dead { .. })
    }

    // snippet: worm-senses
    /// A worm is blind. It feels the floor: a player who moves, or a glow
    /// stick that is still rolling, if the way there is short enough.
    fn sense(&mut self, world: &World) {
        let player = &world.player;
        if player.moved {
            let range = if player.running {
                WORM_FEEL_RUN
            } else {
                WORM_FEEL_WALK
            };
            self.feel(Target::Player, player.aim_point(), range, world.tick);
        }
        for (i, stick) in world.sticks.iter().enumerate() {
            if stick.moving() {
                let at = stick.point(world.tick);
                self.feel(Target::Stick(i as u8), at, WORM_FEEL_STICK, world.tick);
            }
        }
    }

    fn feel(&mut self, target: Target, point: Vec3, range: u32, tick: u64) {
        let tile = tile_of(Vec2::new(point.x, point.z));
        if self
            .brain
            .field
            .distance(tile)
            .is_some_and(|steps| steps <= range)
        {
            self.brain.sense(target, Sensed { tile, point, tick });
        }
    }
    // end snippet: worm-senses

    fn tick(&mut self, world: &World, events: &mut Vec<BiobotEvent>) {
        self.walker.previous_odometer = self.walker.odometer;
        if !self.alive() {
            return;
        }
        self.brain.clock(world.tick);
        self.sense(world);
        let speed = if self.brain.chasing() {
            WORM_CHASE_SPEED
        } else {
            WORM_WANDER_SPEED
        };
        let brain = &mut self.brain;
        let new_leg = self
            .walker
            .advance(speed * crate::STEP_SECONDS as f32, |at, came_from| {
                brain.decide(world.maze, at, came_from, world.tick, WORM_SEARCH)
            });
        if new_leg {
            self.start_leg(world.maze);
        }
        // snippet: worm-explode
        // The tile the worm is in, not the one it is heading for.
        if self.walker.logic_tile() == tile_of(world.player.position) {
            let head = body::worm_head(self, 1.0);
            let variation = self.brain.rng.next_u32();
            self.brain.state = State::Dead { since: world.tick };
            self.burst = Some((world.tick, head));
            self.walker.previous_odometer = self.walker.odometer;
            for what in [What::Burst, What::Killed(DeathCause::Worm)] {
                events.push(BiobotEvent {
                    what,
                    at: head,
                    variation,
                });
            }
        }
        // end snippet: worm-explode
    }
}

impl Blob {
    pub fn new(maze: &Maze, tile: TilePos, mut rng: Rng) -> Self {
        let phase = rng.range_f32(0.0, std::f32::consts::TAU);
        Self {
            walker: Walker::at(tile),
            brain: Brain::new(maze, tile, rng),
            last_bolt: None,
            previous: centre(tile),
            phase,
        }
    }

    pub fn alive(&self) -> bool {
        !matches!(self.brain.state, State::Dead { .. })
    }

    // snippet: blob-senses
    /// A blob sees light, along a straight line: the lantern, the flash of a
    /// shot, a glow stick that still shines.
    fn sense(&mut self, world: &World, eye: Vec3) {
        let player = &world.player;
        if player.lantern_on || player.flash {
            self.see(world, eye, Target::Player, player.aim_point());
        }
        for (i, stick) in world.sticks.iter().enumerate() {
            if stick.light(world.tick) > 0.0 {
                self.see(world, eye, Target::Stick(i as u8), stick.point(world.tick));
            }
        }
    }

    fn see(&mut self, world: &World, eye: Vec3, target: Target, point: Vec3) {
        let tile = tile_of(Vec2::new(point.x, point.z));
        let way = point - eye;
        let distance = way.length();
        if distance > BLOB_SIGHT || self.brain.field.distance(tile).is_none() {
            return;
        }
        // Nothing solid before the light.
        if distance < 1e-3 || cast(world.maze, eye, way / distance).distance >= distance {
            self.brain.sense(
                target,
                Sensed {
                    tile,
                    point,
                    tick: world.tick,
                },
            );
        }
    }
    // end snippet: blob-senses

    // snippet: blob-telegraph
    /// Starts the warning, or ends it with a bolt. The warning always comes
    /// first, and once started it always ends in a bolt.
    fn aim_and_fire(
        &mut self,
        world: &World,
        eye: Vec3,
        bolts: &mut Vec<Bolt>,
        events: &mut Vec<BiobotEvent>,
    ) {
        let now = world.tick;
        match self.brain.state {
            State::Chase { target } => {
                let Some(seen) = self.brain.seen_at(target, now) else {
                    return;
                };
                let cooled = self
                    .last_bolt
                    .is_none_or(|fired| now - fired >= bolt::COOLDOWN);
                if cooled && seen.point.distance(eye) <= bolt::LENGTH && self.brain.can_telegraph()
                {
                    self.brain.aim = seen.point;
                    self.brain.state = State::Telegraph {
                        until: now + bolt::TELEGRAPH,
                        target,
                    };
                    events.push(BiobotEvent {
                        what: What::Charge,
                        at: eye,
                        variation: self.brain.rng.next_u32(),
                    });
                }
            }
            State::Telegraph { until, target } => {
                // The aim follows what is still in sight, and stays where it
                // was last seen when that is gone.
                if let Some(seen) = self.brain.seen_at(target, now) {
                    self.brain.aim = seen.point;
                }
                if now >= until {
                    let fired = Bolt::fire(world.maze, eye, self.brain.aim, &mut self.brain.rng);
                    self.last_bolt = Some(now);
                    self.brain.state = State::Chase { target };
                    let variation = self.brain.rng.next_u32();
                    events.push(BiobotEvent {
                        what: What::Bolt,
                        at: eye,
                        variation,
                    });
                    if fired.hits(world.player.position) {
                        events.push(BiobotEvent {
                            what: What::Killed(DeathCause::Blob),
                            at: fired.end,
                            variation,
                        });
                    }
                    bolts.push(fired);
                }
            }
            _ => {}
        }
    }
    // end snippet: blob-telegraph

    fn tick(&mut self, world: &World, bolts: &mut Vec<Bolt>, events: &mut Vec<BiobotEvent>) {
        self.previous = self.walker.position();
        if !self.alive() {
            return;
        }
        let eye = body::blob_centre(self, world.tick, 1.0);
        self.brain.clock(world.tick);
        self.sense(world, eye);
        self.aim_and_fire(world, eye, bolts, events);
        let speed = if self.brain.chasing() {
            BLOB_CHASE_SPEED
        } else {
            BLOB_WANDER_SPEED
        };
        let brain = &mut self.brain;
        self.walker
            .advance(speed * crate::STEP_SECONDS as f32, |at, came_from| {
                brain.decide(world.maze, at, came_from, world.tick, BLOB_SEARCH)
            });
        // snippet: blob-touch
        let at = body::blob_centre(self, world.tick, 1.0);
        if bolt::distance_to_player(at, at, world.player.position) < BLOB_TOUCH {
            events.push(BiobotEvent {
                what: What::Killed(DeathCause::Blob),
                at,
                variation: 0,
            });
        }
        // end snippet: blob-touch
    }
}

impl Biobots {
    /// An empty station.
    pub fn none() -> Self {
        Self::default()
    }

    pub fn bolts(&self) -> &[Bolt] {
        &self.bolts
    }

    /// One tick of every biobot: worms first, then blobs, each in list order.
    pub fn tick(&mut self, world: &World) -> Vec<BiobotEvent> {
        let mut events = Vec::new();
        self.age_bolts();
        for worm in &mut self.worms {
            worm.tick(world, &mut events);
        }
        for blob in &mut self.blobs {
            blob.tick(world, &mut self.bolts, &mut events);
        }
        events
    }

    /// Nothing moves any more: the picture must not slide between two ticks.
    pub fn rest(&mut self) {
        for worm in &mut self.worms {
            worm.walker.previous_odometer = worm.walker.odometer;
        }
        for blob in &mut self.blobs {
            blob.previous = blob.walker.position();
        }
    }

    /// Bolts already in the air go on fading after the run is over.
    pub fn age_bolts(&mut self) {
        for bolt in &mut self.bolts {
            bolt.age += 1;
        }
        self.bolts.retain(|bolt| bolt.age < bolt::LASTS);
    }

    // snippet: biobot-kill
    /// A shot that kills. Dead is for the rest of the run.
    pub fn kill(&mut self, id: BiobotId, tick: u64) {
        match id.kind {
            Kind::Worm => {
                let worm = &mut self.worms[id.index];
                if worm.alive() {
                    worm.brain.state = State::Dead { since: tick };
                    worm.walker.previous_odometer = worm.walker.odometer;
                }
            }
            Kind::Blob => {
                let blob = &mut self.blobs[id.index];
                if blob.alive() {
                    blob.brain.state = State::Dead { since: tick };
                    blob.previous = blob.walker.position();
                }
            }
        }
    }
    // end snippet: biobot-kill

    /// The bodies a shot can meet: those of the living.
    pub fn targets(&self, tick: u64, alpha: f32) -> Vec<(BiobotId, Body)> {
        let worms = self.worms.iter().enumerate().filter(|(_, w)| w.alive());
        let blobs = self.blobs.iter().enumerate().filter(|(_, b)| b.alive());
        let id = |kind, index| BiobotId { kind, index };
        worms
            .map(|(i, w)| (id(Kind::Worm, i), body::worm(w, alpha)))
            .chain(blobs.map(|(i, b)| (id(Kind::Blob, i), body::blob(b, tick, alpha))))
            .collect()
    }

    /// What there is to draw around `from`, nearest first.
    pub fn drawn(&self, from: Vec2, tick: u64, alpha: f32) -> Vec<Drawn> {
        let fade = |state: State| match state {
            State::Dead { since } => {
                let ticks = tick.saturating_sub(since);
                (ticks < DEAD_GONE_TICKS)
                    .then(|| (1.0 - ticks as f32 / DEAD_GLOW_TICKS as f32).max(0.0))
            }
            _ => Some(1.0),
        };
        // A worm that blew up has left nothing to draw.
        let worms = self
            .worms
            .iter()
            .filter(|w| w.burst.is_none())
            .filter_map(|w| {
                Some(Drawn {
                    kind: Kind::Worm,
                    body: body::worm(w, alpha),
                    glow: fade(w.brain.state)?,
                    charge: 0.0,
                    dead: !w.alive(),
                })
            });
        let blobs = self.blobs.iter().filter_map(|b| {
            Some(Drawn {
                kind: Kind::Blob,
                body: body::blob(b, tick, alpha),
                glow: fade(b.brain.state)?,
                charge: b.charge(tick),
                dead: !b.alive(),
            })
        });
        let mut near: Vec<(f32, Drawn)> = worms
            .chain(blobs)
            .map(|drawn| {
                let at = drawn.body.spheres[0].centre;
                (from.distance(Vec2::new(at.x, at.z)), drawn)
            })
            .filter(|(distance, _)| *distance <= DRAW_RANGE)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(MAX_DRAWN_BIOBOTS);
        near.into_iter().map(|(_, drawn)| drawn).collect()
    }

    /// Where blobs are warning, and how far into the warning each one is.
    pub fn telegraphs(&self, tick: u64) -> Vec<(Vec3, f32)> {
        self.blobs
            .iter()
            .filter(|b| b.charge(tick) > 0.0)
            .map(|b| (body::blob_centre(b, tick, 1.0), b.charge(tick)))
            .collect()
    }

    /// Where worms are bursting right now, and how much of the burst is left.
    pub fn bursts(&self, tick: u64) -> Vec<(Vec3, f32)> {
        self.worms
            .iter()
            .filter_map(|w| w.burst)
            .filter(|(when, _)| tick.saturating_sub(*when) < BURST_TICKS)
            .map(|(when, at)| (at, 1.0 - (tick - when) as f32 / BURST_TICKS as f32))
            .collect()
    }

    pub fn voices(&self) -> Vec<Voice> {
        let worms = self.worms.iter().enumerate().filter(|(_, w)| w.alive());
        let blobs = self.blobs.iter().enumerate().filter(|(_, b)| b.alive());
        worms
            .map(|(index, w)| Voice {
                id: BiobotId {
                    kind: Kind::Worm,
                    index,
                },
                at: w.walker.position(),
                chasing: w.brain.chasing(),
            })
            .chain(blobs.map(|(index, b)| Voice {
                id: BiobotId {
                    kind: Kind::Blob,
                    index,
                },
                at: b.walker.position(),
                chasing: b.brain.chasing(),
            }))
            .collect()
    }

    /// How many are chasing something now.
    pub fn chasing(&self) -> usize {
        self.voices().iter().filter(|v| v.chasing).count()
    }

    /// Worms and blobs still alive.
    pub fn live(&self) -> (usize, usize) {
        (
            self.worms.iter().filter(|w| w.alive()).count(),
            self.blobs.iter().filter(|b| b.alive()).count(),
        )
    }
}

impl Blob {
    /// How far into its warning a blob is: 0 when it is not warning.
    pub fn charge(&self, tick: u64) -> f32 {
        match self.brain.state {
            State::Telegraph { until, .. } => {
                let left = until.saturating_sub(tick) as f32;
                (1.0 - left / bolt::TELEGRAPH as f32).clamp(0.05, 1.0)
            }
            _ => 0.0,
        }
    }
}
