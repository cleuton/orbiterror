//! One run through the station.

use glam::{Vec2, Vec3};

use crate::arms::Arms;
use crate::biobots::bolt::TELEGRAPH;
use crate::biobots::{Biobots, Kind, Quarry, What, World, DRAW_RANGE};
use crate::breaking::Breaking;
use crate::camera::Camera;
use crate::countdown::countdown_seconds;
use crate::death::{self, DeathCause, DeathLook, DEATH_SECONDS};
use crate::gun::{BEAM_TICKS, FLASH_TICKS, IMPACT_TICKS};
use crate::hit::HitKind;
use crate::lamps::{Lamps, LAMP_HEIGHT};
use crate::map::MapState;
use crate::maze::{Maze, MazeSize, TilePos, TILE_SIZE};
use crate::player::{Input, Player};
use crate::rng::Rng;
use crate::sound::{
    breathing, buzzing_lamps, crawls, roar, Ambience, Breathing, SoundDirector, SoundEvent,
    SoundKind,
};
use crate::spark::SparkEmitter;
use crate::sticks::{Belt, StickEvent};
use crate::timestep::STEP_SECONDS;
use crate::viewmodel::{emitter_in_world, pose, Pose};

/// How many sparks can light the scene at once.
pub const MAX_ACTIVE_SPARKS: usize = 4;
/// How many lights the renderer is given per frame, the exit lamp included.
pub const MAX_LIGHTS: usize = 16;
/// Lamps further than this from the player (in metres) are left out.
pub const LAMP_RANGE: f32 = 9.0;
/// Lamps dimmer than this are not worth a shadow ray.
const LAMP_MIN_BRIGHTNESS: f32 = 0.05;
/// How long the station takes to break apart, in seconds.
pub const DESTRUCTION_SECONDS: f32 = 4.0;
/// Distance of the emergency light from the door, and its height, in metres.
const EXIT_LIGHT_OUT: f32 = 0.3;
const EXIT_LIGHT_HEIGHT: f32 = 2.6;
/// How many refill lights are lit at once, at most.
const MAX_REFILL_LIGHTS: usize = 2;
/// How far above a glow stick its light hangs.
const STICK_LIGHT_UP: f32 = 0.12;
/// Where a refill light hangs: in front of its box and above its middle.
const REFILL_LIGHT_OUT: f32 = 0.25;
const REFILL_LIGHT_HEIGHT: f32 = 1.5;
/// How many lights of each living or thrown thing there are at once, at most.
const MAX_BURST_LIGHTS: usize = 1;
const MAX_BOLT_LIGHTS: usize = 2;
const MAX_TELEGRAPH_LIGHTS: usize = 2;
const MAX_STICK_LIGHTS: usize = 3;
/// Drops of goo from a worm that blows itself up.
const BURST_DROPS: u32 = 40;
/// The glow of a hit is this far off the face.
const IMPACT_OUT: f32 = 0.1;

// snippet: game-state
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Playing,
    /// The player reached the exit in time.
    Escaped,
    /// The countdown reached zero first.
    Destroyed,
    /// The player left the run unfinished.
    GaveUp,
    /// A biobot got the astronaut.
    Died {
        cause: DeathCause,
    },
}
// end snippet: game-state

/// A burning spark, ready to be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub position: Vec3,
    /// Brightness, above 0 and at most 1.
    pub intensity: f32,
}

// snippet: light-kind
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    Exit,
    Spark,
    Lamp,
    /// The front of the gun as it fires.
    Flash,
    /// Where the ray strikes.
    Impact,
    /// The little light of a refill.
    Refill,
    GlowStick,
    /// A blob about to fire.
    Telegraph,
    Bolt,
    /// A worm blowing itself up.
    Explosion,
}
// end snippet: light-kind

/// One light for the renderer. The lantern is not in this list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub position: Vec3,
    pub kind: LightKind,
    /// Brightness, above 0 and at most 1.
    pub intensity: f32,
}

// snippet: game-options
/// Choices that make a run different without changing the maze.
#[derive(Clone, Copy, Debug, Default)]
pub struct GameOptions {
    /// Replaces the countdown that the maze would give.
    pub countdown_seconds: Option<u32>,
    /// Seed of the map's own random numbers. It is never the maze seed: the
    /// map must not be able to change the maze.
    pub map_seed: u64,
    /// Seed of the random numbers for sounds, apart from both of the others.
    pub sound_seed: u64,
    /// Seed of the random numbers for sparks off a shot and the sound of the
    /// gun. A shot must not change anything else about the run.
    pub effects_seed: u64,
    /// Seed of the random numbers the biobots decide with.
    pub brain_seed: u64,
    /// Leaves the station empty.
    pub no_biobots: bool,
    /// Reads a clock in microseconds, only to say how long the brains take.
    /// The rules have no clock of their own: a web browser gives us none.
    pub clock: Option<fn() -> u64>,
}
// end snippet: game-options

#[derive(Clone, Debug)]
pub struct Game {
    pub maze: Maze,
    pub player: Player,
    /// Where the player was one tick ago, for smooth drawing.
    pub previous_position: Vec2,
    sparks: Vec<SparkEmitter>,
    lamps: Lamps,
    map: MapState,
    map_rng: Rng,
    sound: SoundDirector,
    arms: Arms,
    biobots: Biobots,
    belt: Belt,
    clock: Option<fn() -> u64>,
    brain_micros: u64,
    dead_ticks: u32,
    state: GameState,
    ticks: u64,
    ticks_left: u32,
    total_ticks: u32,
    destroyed_ticks: u32,
}

impl Game {
    pub fn new(seed: u64, size: MazeSize) -> Self {
        Self::with_options(seed, size, GameOptions::default())
    }

    /// A run in a station with nothing alive in it, for tests and pictures
    /// about everything else.
    pub fn without_biobots(seed: u64, size: MazeSize) -> Self {
        let options = GameOptions {
            no_biobots: true,
            ..GameOptions::default()
        };
        Self::with_options(seed, size, options)
    }

    pub fn with_options(seed: u64, size: MazeSize, options: GameOptions) -> Self {
        let maze = Maze::generate(seed, size);
        let player = Player::at_start(&maze);
        let path_tiles = maze.shortest_path_tiles().len() as u32 - 1;
        let seconds = options
            .countdown_seconds
            .unwrap_or_else(|| countdown_seconds(path_tiles, size));
        let total_ticks = seconds * 60;
        Self {
            previous_position: player.position,
            sparks: SparkEmitter::for_maze(&maze),
            lamps: Lamps::place(&maze),
            map: MapState::Closed,
            map_rng: Rng::new(options.map_seed),
            sound: SoundDirector::new(options.sound_seed),
            arms: Arms::new(&maze, options.effects_seed),
            biobots: if options.no_biobots {
                Biobots::none()
            } else {
                Biobots::place(&maze, options.brain_seed)
            },
            belt: Belt::default(),
            clock: options.clock,
            brain_micros: 0,
            dead_ticks: 0,
            maze,
            player,
            state: GameState::Playing,
            ticks: 0,
            ticks_left: total_ticks,
            total_ticks,
            destroyed_ticks: 0,
        }
    }

    // snippet: tick
    /// Advances the simulation by 1/60 of a second. Once the run is over,
    /// nothing moves; only the clock of the destruction keeps going.
    pub fn tick(&mut self, input: Input) {
        self.previous_position = self.player.position;
        if self.state != GameState::Playing {
            self.biobots.rest();
            self.belt.rest();
            match self.state {
                GameState::Destroyed => self.destroyed_ticks += 1,
                GameState::Died { .. } => self.dead_ticks += 1,
                _ => return,
            }
            // What was already flying goes on flying.
            self.arms.age();
            self.biobots.age_bolts();
            return;
        }
        // The view the player was looking at, before anything moves: a shot
        // fired in this tick flies along it.
        let seen = self.camera(self.player.position);
        // And the living things as they were seen through it.
        let targets = if input.fire {
            self.biobots.targets(self.ticks, 1.0)
        } else {
            Vec::new()
        };
        // The switch works before anything looks for light.
        if input.toggle_lantern {
            self.player.lantern_on = !self.player.lantern_on;
        }
        let walked = self.player.walk_phase;
        self.player.step(&self.maze, input, STEP_SECONDS as f32);
        self.sound.walked(walked, self.player.walk_phase);
        for spark in &mut self.sparks {
            if spark.tick(STEP_SECONDS as f32) {
                let wire = Vec2::new(spark.position().x, spark.position().z);
                let seconds = spark.burst_length();
                self.sound
                    .spark(&self.maze, self.player.position, wire, seconds);
            }
        }
        self.map.tick(&mut self.map_rng);
        self.ticks += 1;
        let events = self.belt.tick(&self.maze, self.ticks);
        self.hear_sticks(events);
        // The exit comes first: reaching it on the last tick is an escape.
        if self.player_tile() == self.maze.exit() {
            self.state = GameState::Escaped;
            self.map.close();
            self.sound.run_ended(SoundKind::Escaped);
            return;
        }
        // The biobots come before the countdown: death wins over destruction.
        let moved = self.player.walk_phase > walked;
        if let Some(cause) = self.run_biobots(moved, input.run && moved) {
            self.kill_player(cause);
            return;
        }
        self.ticks_left -= 1;
        if self.ticks_left == 0 {
            self.state = GameState::Destroyed;
            self.map.close();
            self.sound.run_ended(SoundKind::Destroyed);
            return;
        }
        // Only now, with the run known to go on, can the gun fire.
        let now = self.ticks;
        let cues = self
            .arms
            .tick(input, &self.maze, &self.player, &seen, &targets, now);
        for cue in cues {
            self.sound.gun(&self.maze, self.player.position, cue);
        }
        self.apply_shot();
        if input.throw {
            let events = self.belt.throw(&self.maze, &self.player, self.ticks);
            self.hear_sticks(events);
        }
        let seconds_left = self.ticks_left as f32 * STEP_SECONDS as f32;
        self.sound
            .tick(&self.maze, self.player.position, seconds_left);
    }
    // end snippet: tick

    /// One tick of the biobots. Says what killed the player, if anything did.
    fn run_biobots(&mut self, moved: bool, running: bool) -> Option<DeathCause> {
        let world = World {
            maze: &self.maze,
            tick: self.ticks,
            player: Quarry {
                position: self.player.position,
                moved,
                running,
                lantern_on: self.player.lantern_on,
                flash: self
                    .arms
                    .gun
                    .since_shot()
                    .is_some_and(|ticks| ticks < FLASH_TICKS),
            },
            sticks: self.belt.sticks(),
        };
        let started = self.clock.map(|read| read());
        let events = self.biobots.tick(&world);
        if let (Some(read), Some(started)) = (self.clock, started) {
            self.brain_micros = read().saturating_sub(started);
        }
        let mut killed = None;
        for event in events {
            let kind = match event.what {
                What::Charge => SoundKind::Charge {
                    seconds: TELEGRAPH as f32 * STEP_SECONDS as f32,
                },
                What::Bolt => SoundKind::Bolt,
                What::Burst => {
                    self.arms.splash(event.at, BURST_DROPS);
                    SoundKind::WormBurst
                }
                // The first one to kill is the one named.
                What::Killed(cause) => {
                    killed = killed.or(Some(cause));
                    continue;
                }
            };
            let at = Vec2::new(event.at.x, event.at.z);
            self.sound
                .happening(&self.maze, self.player.position, kind, at, event.variation);
        }
        killed
    }

    /// A shot of this tick that met a biobot, anywhere on it, kills it.
    fn apply_shot(&mut self) {
        if self.arms.gun.since_shot() != Some(0) {
            return;
        }
        let Some(hit) = self.arms.last_shot().map(|shot| shot.hit) else {
            return;
        };
        let HitKind::Biobot { id, .. } = hit.kind else {
            return;
        };
        self.biobots.kill(id, self.ticks);
        let at = Vec2::new(hit.point.x, hit.point.z);
        let variation = self.arms.variation();
        self.sound.happening(
            &self.maze,
            self.player.position,
            SoundKind::BiobotDeath,
            at,
            variation,
        );
    }

    fn hear_sticks(&mut self, events: Vec<StickEvent>) {
        for event in events {
            let (kind, at) = match event {
                StickEvent::Thrown { at } => (SoundKind::StickThrow, at),
                StickEvent::Bounce { at } => (SoundKind::StickBounce, at),
                StickEvent::Lit { at } => (SoundKind::StickLight, at),
            };
            let variation = self.arms.variation();
            self.sound
                .happening(&self.maze, self.player.position, kind, at, variation);
        }
    }

    /// The astronaut dies. Only a running game has someone left to kill.
    pub fn kill_player(&mut self, cause: DeathCause) {
        if self.state == GameState::Playing {
            self.state = GameState::Died { cause };
            self.biobots.rest();
            self.belt.rest();
            self.map.close();
            let variation = self.arms.variation();
            self.sound.died(variation);
        }
    }

    /// What the dying astronaut sees, or `None` while alive.
    pub fn death_look(&self) -> Option<DeathLook> {
        match self.state {
            GameState::Died { cause } => Some(death::look(cause, self.dead_ticks)),
            _ => None,
        }
    }

    /// True once the death has played out and the end screen may show.
    pub fn death_finished(&self) -> bool {
        matches!(self.state, GameState::Died { .. })
            && self.dead_ticks as f32 * STEP_SECONDS as f32 >= DEATH_SECONDS
    }

    pub fn biobots(&self) -> &Biobots {
        &self.biobots
    }

    /// For tests and pictures that set a scene up.
    pub fn biobots_mut(&mut self) -> &mut Biobots {
        &mut self.biobots
    }

    /// The glow sticks, thrown and not.
    pub fn belt(&self) -> &Belt {
        &self.belt
    }

    /// Time the brains took in the last tick, if there was a clock to ask.
    pub fn brain_micros(&self) -> u64 {
        self.brain_micros
    }

    // snippet: drain-sounds
    /// The sounds that happened since the last call, oldest first. They come
    /// from ticks, so a slow frame neither loses nor repeats one.
    pub fn drain_sounds(&mut self) -> Vec<SoundEvent> {
        self.sound.drain()
    }
    // end snippet: drain-sounds

    // snippet: ambience
    /// The lasting sounds as heard from `listener` right now.
    pub fn ambience(&self, listener: Vec2) -> Ambience {
        let playing = self.state == GameState::Playing;
        let breaking = self.state == GameState::Destroyed && !self.destruction_finished();
        let dying = matches!(self.state, GameState::Died { .. }) && !self.death_finished();
        let sounding = playing || breaking || dying;
        let voices = if playing {
            self.biobots.voices()
        } else {
            Vec::new()
        };
        Ambience {
            worms: crawls(&self.maze, &voices, Kind::Worm, listener),
            blobs: crawls(&self.maze, &voices, Kind::Blob, listener),
            hum: if sounding { 1.0 } else { 0.0 },
            buzz: if sounding {
                buzzing_lamps(&self.maze, &self.lamps, listener, self.lamp_tick())
            } else {
                Default::default()
            },
            breathing: if playing {
                breathing(self.ticks_left as f32 * STEP_SECONDS as f32)
            } else {
                Breathing::default()
            },
            roar: self.destroyed_seconds().map_or(0.0, roar),
        }
    }
    // end snippet: ambience

    // snippet: give-up
    /// Ends a running game without a winner. The clock and everything else
    /// stop where they are.
    pub fn give_up(&mut self) {
        if self.state == GameState::Playing {
            self.state = GameState::GaveUp;
            self.map.close();
        }
    }
    // end snippet: give-up

    // snippet: game-breaking
    /// How badly the station is breaking up right now. Its clock counts every
    /// tick, before and after the countdown ends, so the shaking never jumps.
    pub fn breaking(&self) -> Breaking {
        let clock = self.lamp_tick() as f64 * STEP_SECONDS;
        match self.state {
            // A death freezes the station as it was.
            GameState::Playing | GameState::Died { .. } => {
                Breaking::counting_down(self.ticks_left as f32 * STEP_SECONDS as f32, clock)
            }
            GameState::Destroyed => {
                Breaking::broken(self.destroyed_ticks as f32 * STEP_SECONDS as f32, clock)
            }
            GameState::Escaped | GameState::GaveUp => Breaking::calm(clock),
        }
    }
    // end snippet: game-breaking

    /// The camera of the player drawn at `position`, shake included. The
    /// renderer and the gun both ask here.
    pub fn camera(&self, position: Vec2) -> Camera {
        Camera::new(&self.player, position, &self.breaking())
    }

    /// The gun, the refills and what the shots left behind.
    pub fn arms(&self) -> &Arms {
        &self.arms
    }

    /// For tests and pictures that set a scene up.
    pub fn arms_mut(&mut self) -> &mut Arms {
        &mut self.arms
    }

    /// The tick that everything animated goes by. It keeps counting while the
    /// station breaks apart.
    pub fn animation_tick(&self) -> u64 {
        self.lamp_tick()
    }

    /// How the hand and the gun are held right now.
    pub fn pose(&self) -> Pose {
        pose(
            self.lamp_tick(),
            self.player.walk_phase,
            self.arms.gun.since_shot(),
        )
    }

    // snippet: beam-muzzle
    /// The beam of a shot that has just been fired, seen by a player drawn at
    /// `position`: from the front of the gun to what was hit.
    pub fn beam(&self, position: Vec2) -> Option<(Vec3, Vec3)> {
        let shot = self.arms.last_shot()?;
        self.arms
            .gun
            .since_shot()
            .is_some_and(|ticks| ticks < BEAM_TICKS)
            .then(|| (self.muzzle(position), shot.hit.point))
    }

    fn muzzle(&self, position: Vec2) -> Vec3 {
        emitter_in_world(&self.maze, &self.camera(position), &self.pose())
    }
    // end snippet: beam-muzzle

    /// The refill that the pick-up key would take now.
    pub fn refill_in_reach(&self) -> Option<usize> {
        if self.state != GameState::Playing {
            return None;
        }
        self.arms
            .refills
            .in_reach(self.player.position, self.player.yaw)
    }

    // snippet: fixtures
    /// One byte per tile for the renderer, as for lamps: 0 no refill, else
    /// the side of its wall plus 1, 8 when its light is on, 16 when taken.
    pub fn fixtures(&self, out: &mut Vec<u8>) {
        let n = self.maze.size().tiles() as usize;
        out.clear();
        out.resize(n * n, 0);
        let tick = self.lamp_tick();
        for refill in self.arms.refills.all() {
            let mut code = refill.side as u8 + 1;
            if refill.lit(tick) {
                code |= 8;
            }
            if refill.taken {
                code |= 16;
            }
            out[refill.floor.y as usize * n + refill.floor.x as usize] = code;
        }
    }
    // end snippet: fixtures

    /// Ticks left on the countdown.
    pub fn remaining_ticks(&self) -> u32 {
        self.ticks_left
    }

    /// Ticks the run has been played.
    pub fn elapsed_ticks(&self) -> u64 {
        self.ticks
    }

    /// The player pressed the map key. Only a running game has a map.
    pub fn press_map(&mut self) {
        if self.state == GameState::Playing {
            self.map.press(&mut self.map_rng);
        }
    }

    pub fn map(&self) -> &MapState {
        &self.map
    }

    /// Whole seconds left on the countdown, rounded up.
    pub fn remaining_seconds(&self) -> u32 {
        self.ticks_left.div_ceil(60)
    }

    /// The countdown the run started with, in whole seconds.
    pub fn total_seconds(&self) -> u32 {
        self.total_ticks / 60
    }

    // snippet: destroyed-clock
    /// Seconds since the station started to break apart, or `None` while it
    /// has not. The renderer draws the whole sequence from this one number.
    pub fn destroyed_seconds(&self) -> Option<f32> {
        (self.state == GameState::Destroyed)
            .then_some(self.destroyed_ticks as f32 * STEP_SECONDS as f32)
    }

    /// True once the break-up has played out and the end screen may show.
    pub fn destruction_finished(&self) -> bool {
        self.destroyed_seconds()
            .is_some_and(|seconds| seconds >= DESTRUCTION_SECONDS)
    }
    // end snippet: destroyed-clock

    /// The tick that lamps flicker by. It keeps going while the station breaks
    /// apart, so the lights do not freeze.
    fn lamp_tick(&self) -> u64 {
        self.ticks + u64::from(self.destroyed_ticks)
    }

    /// Takes every lamp away (for tests and for debugging the other lights).
    pub fn remove_lamps(&mut self) {
        self.lamps.clear();
    }

    pub fn lamps(&self) -> &Lamps {
        &self.lamps
    }

    // snippet: lights
    /// The lights for this frame, at most `MAX_LIGHTS`, the ones that matter
    /// most first: the exit lamp, the flash and the glow of a shot, the burning
    /// sparks, the nearest refill lights, then the lit lamps nearest to the
    /// player. Far and dark ones are left out, which keeps the cost of a frame
    /// in check.
    pub fn lights(&self) -> Vec<Light> {
        let eye = Player::eye_at(self.player.position);
        let mut lights = vec![Light {
            position: self.exit_light_position(),
            kind: LightKind::Exit,
            intensity: 1.0,
        }];
        let tick = self.lamp_tick();
        let bursts = self.biobots.bursts(tick).into_iter();
        lights.extend(bursts.take(MAX_BURST_LIGHTS).map(|(position, left)| Light {
            position,
            kind: LightKind::Explosion,
            intensity: left.clamp(0.05, 1.0),
        }));
        lights.extend(self.shot_lights());
        let bolts = self.biobots.bolts().iter();
        lights.extend(bolts.take(MAX_BOLT_LIGHTS).map(|bolt| Light {
            position: bolt.start.lerp(bolt.end, 0.5),
            kind: LightKind::Bolt,
            intensity: 1.0,
        }));
        let warnings = self.biobots.telegraphs(tick).into_iter();
        let warnings = warnings.map(|(position, charge)| Light {
            position,
            kind: LightKind::Telegraph,
            intensity: charge,
        });
        lights.extend(
            nearest(eye, DRAW_RANGE, warnings)
                .into_iter()
                .take(MAX_TELEGRAPH_LIGHTS),
        );
        let sticks = self.belt.sticks().iter().filter_map(|stick| {
            let intensity = stick.light(tick);
            // Just off the floor, so that the floor around it is lit.
            (intensity > 0.0).then(|| Light {
                position: stick.point(tick) + Vec3::Y * STICK_LIGHT_UP,
                kind: LightKind::GlowStick,
                intensity,
            })
        });
        lights.extend(
            nearest(eye, DRAW_RANGE, sticks)
                .into_iter()
                .take(MAX_STICK_LIGHTS),
        );
        lights.extend(self.active_sparks().into_iter().map(|s| Light {
            position: s.position,
            kind: LightKind::Spark,
            intensity: s.intensity,
        }));
        let refills = self.arms.refills.all().iter().filter(|r| r.lit(tick));
        let near = nearest(
            eye,
            LAMP_RANGE,
            refills.map(|r| {
                let mut position = r.point() + r.normal() * REFILL_LIGHT_OUT;
                position.y = REFILL_LIGHT_HEIGHT;
                Light {
                    position,
                    kind: LightKind::Refill,
                    intensity: 1.0,
                }
            }),
        );
        lights.extend(near.into_iter().take(MAX_REFILL_LIGHTS));
        let lamps = self.lamps.all().iter().filter_map(|lamp| {
            let intensity = lamp.brightness(tick);
            (intensity >= LAMP_MIN_BRIGHTNESS).then(|| Light {
                position: lamp_position(lamp.tile),
                kind: LightKind::Lamp,
                intensity,
            })
        });
        let room = MAX_LIGHTS.saturating_sub(lights.len());
        lights.extend(nearest(eye, LAMP_RANGE, lamps).into_iter().take(room));
        lights.truncate(MAX_LIGHTS);
        lights
    }
    // end snippet: lights

    // snippet: shot-lights
    /// The two short lights of a shot: at the front of the gun and at the spot
    /// that was hit. Both fade while they last.
    fn shot_lights(&self) -> Vec<Light> {
        let (Some(shot), Some(since)) = (self.arms.last_shot(), self.arms.gun.since_shot()) else {
            return Vec::new();
        };
        let fading = |ticks: u32| 1.0 - 0.7 * since as f32 / ticks as f32;
        let mut lights = Vec::new();
        if since < FLASH_TICKS {
            lights.push(Light {
                position: self.muzzle(self.player.position),
                kind: LightKind::Flash,
                intensity: fading(FLASH_TICKS),
            });
        }
        if since < IMPACT_TICKS {
            lights.push(Light {
                position: shot.hit.point + shot.hit.normal * IMPACT_OUT,
                kind: LightKind::Impact,
                intensity: fading(IMPACT_TICKS),
            });
        }
        lights
    }
    // end snippet: shot-lights

    /// One byte per tile for the renderer: 0 no lamp, 1 a dark fixture, and
    /// from 2 up the brightness of a lit one.
    pub fn lamp_states(&self, out: &mut Vec<u8>) {
        let n = self.maze.size().tiles() as usize;
        out.clear();
        out.resize(n * n, 0);
        let tick = self.lamp_tick();
        for lamp in self.lamps.all() {
            let b = lamp.brightness(tick);
            out[lamp.tile.y as usize * n + lamp.tile.x as usize] = if b < 0.01 {
                1
            } else {
                2 + (b.min(1.0) * 253.0) as u8
            };
        }
    }

    pub fn state(&self) -> GameState {
        self.state
    }

    /// The tile under the middle of the player.
    fn player_tile(&self) -> TilePos {
        let tile = (self.player.position / TILE_SIZE).floor();
        TilePos {
            x: tile.x as u32,
            y: tile.y as u32,
        }
    }

    // snippet: exit-light
    /// The red lamp above the way into the shuttle bay: in the open tile next
    /// to the exit, just in front of the door.
    pub fn exit_light_position(&self) -> Vec3 {
        let exit = self.maze.exit();
        // The exit is a dead end, so it has exactly one open neighbour.
        let front = self.maze.open_neighbours(exit).next().unwrap_or(exit);
        let centre = |t: TilePos| Vec2::new(t.x as f32 + 0.5, t.y as f32 + 0.5) * TILE_SIZE;
        let towards = (centre(front) - centre(exit)) / TILE_SIZE;
        let floor = centre(exit) + towards * (TILE_SIZE / 2.0 + EXIT_LIGHT_OUT);
        Vec3::new(floor.x, EXIT_LIGHT_HEIGHT, floor.y)
    }
    // end snippet: exit-light

    // snippet: active-sparks
    /// The burning sparks nearest to the player, nearest first.
    pub fn active_sparks(&self) -> Vec<Spark> {
        let eye = Player::eye_at(self.player.position);
        let mut burning: Vec<Spark> = self
            .sparks
            .iter()
            .filter(|s| s.intensity() > 0.0)
            .map(|s| Spark {
                position: s.position(),
                intensity: s.intensity(),
            })
            .collect();
        burning.sort_by(|a, b| {
            let distance = |s: &Spark| s.position.distance_squared(eye);
            distance(a).total_cmp(&distance(b))
        });
        burning.truncate(MAX_ACTIVE_SPARKS);
        burning
    }
    // end snippet: active-sparks

    // snippet: interpolate
    /// The position to draw, `alpha` of the way from the previous tick to the
    /// latest one.
    pub fn interpolated_position(&self, alpha: f32) -> Vec2 {
        self.previous_position.lerp(self.player.position, alpha)
    }
    // end snippet: interpolate

    pub fn elapsed_seconds(&self) -> f64 {
        self.ticks as f64 * STEP_SECONDS
    }
}

/// The lights within `range` of the eye, nearest first.
fn nearest(eye: Vec3, range: f32, lights: impl Iterator<Item = Light>) -> Vec<Light> {
    let mut near: Vec<(f32, Light)> = lights
        .map(|light| (light.position.distance_squared(eye), light))
        .filter(|(distance, _)| *distance <= range * range)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().map(|(_, light)| light).collect()
}

/// Where the light of a lamp hangs: in the middle of its tile, at the ceiling.
fn lamp_position(tile: TilePos) -> Vec3 {
    Vec3::new(
        (tile.x as f32 + 0.5) * TILE_SIZE,
        LAMP_HEIGHT,
        (tile.y as f32 + 0.5) * TILE_SIZE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maze::DIRECTIONS;

    const FORWARD: Input = Input {
        forward: 1.0,
        strafe: 0.0,
        run: false,
        fire: false,
        pick_up: false,
        throw: false,
        toggle_lantern: false,
    };

    /// Puts the player in the tile before the exit, facing the door.
    fn before_the_door(seed: u64) -> (Game, (i32, i32)) {
        let mut game = Game::without_biobots(seed, MazeSize::default());
        let exit = game.maze.exit();
        let front = game.maze.open_neighbours(exit).next().unwrap();
        let direction = (
            exit.x as i32 - front.x as i32,
            exit.y as i32 - front.y as i32,
        );
        game.player.position = Vec2::new(front.x as f32 + 0.5, front.y as f32 + 0.5) * TILE_SIZE;
        game.previous_position = game.player.position;
        game.player.yaw = (direction.1 as f32).atan2(direction.0 as f32);
        (game, direction)
    }

    #[test]
    fn the_lantern_starts_on_and_the_switch_flips_it_while_playing() {
        let flip = Input {
            toggle_lantern: true,
            ..Input::default()
        };
        let mut game = Game::without_biobots(42, MazeSize::default());
        assert!(game.player.lantern_on);
        game.tick(flip);
        assert!(!game.player.lantern_on);
        game.tick(Input::default());
        assert!(!game.player.lantern_on);
        game.tick(flip);
        assert!(game.player.lantern_on);
        game.give_up();
        game.tick(flip);
        assert!(game.player.lantern_on);
        assert!(
            Game::without_biobots(42, MazeSize::default())
                .player
                .lantern_on
        );
    }

    #[test]
    fn entering_the_exit_tile_escapes() {
        let (mut game, _) = before_the_door(42);
        assert_eq!(game.state(), GameState::Playing);
        // The door face is 1 m away: 20 ticks at 3 m/s.
        for _ in 0..19 {
            game.tick(FORWARD);
        }
        assert_eq!(game.state(), GameState::Playing);
        game.tick(FORWARD);
        game.tick(FORWARD);
        assert_eq!(game.state(), GameState::Escaped);
        assert_eq!(game.player_tile(), game.maze.exit());
    }

    #[test]
    fn time_and_movement_stop_after_escaping() {
        let (mut game, _) = before_the_door(42);
        for _ in 0..60 {
            game.tick(FORWARD);
        }
        let (position, seconds) = (game.player.position, game.elapsed_seconds());
        for _ in 0..60 {
            game.tick(FORWARD);
        }
        assert_eq!(game.player.position, position);
        assert_eq!(game.interpolated_position(0.0), position);
        assert_eq!(game.elapsed_seconds(), seconds);
        assert!(seconds < 0.5);
    }

    #[test]
    fn exit_light_hangs_in_front_of_the_door_from_every_side() {
        let mut seen = Vec::new();
        for seed in 0..200 {
            let (game, direction) = before_the_door(seed);
            let light = game.exit_light_position();
            assert_eq!(light.y, EXIT_LIGHT_HEIGHT);
            // Level with the player in the middle of the corridor, and
            // 0.7 m ahead: 0.3 m short of the door face.
            let ahead = Vec2::new(direction.0 as f32, direction.1 as f32);
            let expected = game.player.position + ahead * (TILE_SIZE / 2.0 - EXIT_LIGHT_OUT);
            assert!(Vec2::new(light.x, light.z).distance(expected) < 1e-4);
            if !seen.contains(&direction) {
                seen.push(direction);
            }
        }
        assert_eq!(seen.len(), DIRECTIONS.len());
    }

    #[test]
    fn at_most_four_sparks_nearest_first() {
        let mut game = Game::without_biobots(7, MazeSize::new(101).unwrap());
        let eye = Player::eye_at(game.player.position);
        let mut most = 0;
        for _ in 0..600 {
            game.tick(Input::default());
            let sparks = game.active_sparks();
            assert!(sparks.len() <= MAX_ACTIVE_SPARKS);
            assert!(sparks.iter().all(|s| s.intensity > 0.0));
            assert!(sparks
                .windows(2)
                .all(|w| w[0].position.distance(eye) <= w[1].position.distance(eye)));
            most = most.max(sparks.len());
        }
        assert_eq!(most, MAX_ACTIVE_SPARKS);
    }

    fn run_ticks(game: &mut Game, ticks: u32, input: Input) {
        for _ in 0..ticks {
            game.tick(input);
        }
    }

    #[test]
    fn destroyed_on_exactly_the_last_tick() {
        let options = GameOptions {
            countdown_seconds: Some(3),
            map_seed: 1,
            sound_seed: 1,
            effects_seed: 1,
            no_biobots: true,
            ..GameOptions::default()
        };
        let mut game = Game::with_options(42, MazeSize::default(), options);
        assert_eq!(game.total_seconds(), 3);
        run_ticks(&mut game, 179, Input::default());
        assert_eq!(game.state(), GameState::Playing);
        assert_eq!(game.remaining_seconds(), 1);
        game.tick(Input::default());
        assert_eq!(game.state(), GameState::Destroyed);
        assert_eq!(game.remaining_seconds(), 0);
    }

    #[test]
    fn remaining_seconds_count_down_once_per_second() {
        let options = GameOptions {
            countdown_seconds: Some(10),
            map_seed: 1,
            sound_seed: 1,
            effects_seed: 1,
            no_biobots: true,
            ..GameOptions::default()
        };
        let mut game = Game::with_options(42, MazeSize::default(), options);
        assert_eq!(game.remaining_seconds(), 10);
        run_ticks(&mut game, 60, Input::default());
        assert_eq!(game.remaining_seconds(), 9);
        run_ticks(&mut game, 59, Input::default());
        assert_eq!(game.remaining_seconds(), 9);
        run_ticks(&mut game, 1, Input::default());
        assert_eq!(game.remaining_seconds(), 8);
    }

    #[test]
    fn the_exit_wins_when_it_is_reached_on_the_last_tick() {
        // How many ticks does the walk to the exit take?
        let (mut probe, _) = before_the_door(42);
        let mut needed = 0;
        while probe.state() == GameState::Playing {
            probe.tick(FORWARD);
            needed += 1;
        }
        let (mut game, _) = before_the_door(42);
        game.ticks_left = needed;
        run_ticks(&mut game, needed, FORWARD);
        assert_eq!(game.state(), GameState::Escaped);

        // One tick less on the clock and the station wins.
        let (mut game, _) = before_the_door(42);
        game.ticks_left = needed - 1;
        run_ticks(&mut game, needed, FORWARD);
        assert_eq!(game.state(), GameState::Destroyed);
    }

    #[test]
    fn nothing_moves_after_the_station_is_destroyed() {
        let options = GameOptions {
            countdown_seconds: Some(1),
            map_seed: 1,
            sound_seed: 1,
            effects_seed: 1,
            no_biobots: true,
            ..GameOptions::default()
        };
        let mut game = Game::with_options(42, MazeSize::default(), options);
        run_ticks(&mut game, 60, Input::default());
        assert_eq!(game.state(), GameState::Destroyed);
        let (position, seconds, left) = (
            game.player.position,
            game.elapsed_seconds(),
            game.remaining_seconds(),
        );
        run_ticks(&mut game, 600, FORWARD);
        assert_eq!(game.player.position, position);
        assert_eq!(game.elapsed_seconds(), seconds);
        assert_eq!(game.remaining_seconds(), left);
    }

    #[test]
    fn slow_frames_cannot_skip_zero() {
        // A 200 ms frame is 12 ticks; a countdown of 1 s still ends exactly.
        let options = GameOptions {
            countdown_seconds: Some(1),
            map_seed: 1,
            sound_seed: 1,
            effects_seed: 1,
            no_biobots: true,
            ..GameOptions::default()
        };
        let mut game = Game::with_options(42, MazeSize::default(), options);
        let mut step = crate::timestep::FixedStep::default();
        let mut frames = 0;
        while game.state() == GameState::Playing {
            let (ticks, _) = step.advance(0.2);
            run_ticks(&mut game, ticks, Input::default());
            frames += 1;
            assert!(frames < 20);
        }
        assert_eq!(game.state(), GameState::Destroyed);
    }

    #[test]
    fn the_destruction_clock_runs_for_four_seconds() {
        let options = GameOptions {
            countdown_seconds: Some(1),
            map_seed: 1,
            sound_seed: 1,
            effects_seed: 1,
            no_biobots: true,
            ..GameOptions::default()
        };
        let mut game = Game::with_options(42, MazeSize::default(), options);
        assert_eq!(game.destroyed_seconds(), None);
        run_ticks(&mut game, 60, Input::default());
        assert_eq!(game.destroyed_seconds(), Some(0.0));
        assert!(!game.destruction_finished());
        run_ticks(&mut game, 239, Input::default());
        assert!(!game.destruction_finished());
        run_ticks(&mut game, 1, Input::default());
        assert!(game.destruction_finished());
    }

    #[test]
    fn escaping_closes_the_map_and_pressing_it_later_does_nothing() {
        let (mut game, _) = before_the_door(42);
        game.press_map();
        assert!(game.map().is_loading());
        run_ticks(&mut game, 40, FORWARD);
        assert_eq!(game.state(), GameState::Escaped);
        assert_eq!(*game.map(), crate::map::MapState::Closed);
        game.press_map();
        assert_eq!(*game.map(), crate::map::MapState::Closed);
    }

    #[test]
    fn lights_hold_the_exit_first_and_at_most_sixteen() {
        let mut game = Game::without_biobots(7, MazeSize::new(101).unwrap());
        for _ in 0..300 {
            game.tick(Input::default());
            let lights = game.lights();
            assert!(lights.len() <= MAX_LIGHTS);
            assert_eq!(lights[0].kind, LightKind::Exit);
            assert!(lights.iter().all(|l| l.intensity > 0.0));
        }
    }

    #[test]
    fn lamps_nearest_to_the_player_come_first() {
        let game = Game::without_biobots(42, MazeSize::default());
        let eye = Player::eye_at(game.player.position);
        let lamps: Vec<Light> = game
            .lights()
            .into_iter()
            .filter(|l| l.kind == LightKind::Lamp)
            .collect();
        assert!(lamps
            .windows(2)
            .all(|w| w[0].position.distance(eye) <= w[1].position.distance(eye)));
        assert!(lamps.iter().all(|l| l.position.distance(eye) <= LAMP_RANGE));
    }

    #[test]
    fn lamp_states_mark_every_lamp() {
        let game = Game::without_biobots(42, MazeSize::default());
        let mut bytes = Vec::new();
        game.lamp_states(&mut bytes);
        let n = game.maze.size().tiles() as usize;
        assert_eq!(bytes.len(), n * n);
        let marked = bytes.iter().filter(|&&b| b != 0).count();
        assert_eq!(marked, game.lamps().all().len());
    }

    #[test]
    fn giving_up_stops_a_running_game_for_good() {
        let mut game = Game::without_biobots(42, MazeSize::default());
        for _ in 0..30 {
            game.tick(FORWARD);
        }
        game.press_map();
        game.give_up();
        assert_eq!(game.state(), GameState::GaveUp);
        assert_eq!(game.map(), &MapState::Closed);
        let (position, left) = (game.player.position, game.remaining_ticks());
        for _ in 0..600 {
            game.tick(FORWARD);
        }
        assert_eq!(game.player.position, position);
        assert_eq!(game.remaining_ticks(), left);
        assert_eq!(game.elapsed_ticks(), 30);
        let ambience = game.ambience(position);
        assert_eq!((ambience.hum, ambience.breathing.level), (0.0, 0.0));
    }

    #[test]
    fn only_a_running_game_can_be_given_up() {
        let mut game = Game::with_options(
            42,
            MazeSize::default(),
            GameOptions {
                countdown_seconds: Some(1),
                ..GameOptions::default()
            },
        );
        for _ in 0..60 {
            game.tick(Input::default());
        }
        game.give_up();
        assert_eq!(game.state(), GameState::Destroyed);
    }
}
