//! Game rules for orbiterror.com: no window and no graphics code lives here.

pub mod arms;
pub mod best;
pub mod biobots;
pub mod breaking;
pub mod camera;
pub mod collision;
pub mod countdown;
pub mod death;
pub mod effects;
pub mod game;
pub mod gun;
pub mod help;
pub mod hit;
pub mod hud;
pub mod keys;
pub mod lamps;
pub mod map;
pub mod maze;
pub mod menu;
pub mod player;
pub mod refills;
pub mod rng;
pub mod session;
pub mod settings;
pub mod sound;
pub mod spark;
pub mod sticks;
pub mod text;
pub mod timestep;
pub mod viewmodel;

pub use arms::{Arms, Cue, Shot};
pub use best::BestTimes;
pub use biobots::{BiobotId, Biobots, Part};
pub use breaking::Breaking;
pub use camera::Camera;
pub use death::{DeathCause, DeathLook, DEATH_SECONDS};
pub use effects::{Effects, Particle, Scorch};
pub use game::{
    Game, GameOptions, GameState, Light, LightKind, Spark, DESTRUCTION_SECONDS, MAX_ACTIVE_SPARKS,
    MAX_LIGHTS,
};
pub use glam::{Vec2, Vec3};
pub use gun::{Gun, Trigger, MAX_CHARGES};
pub use hit::{cast, cast_biobots, Hit, HitKind};
pub use hud::{gun_hud, hud, stick_hud, GunHud, Hint, Hud, HudColour, StickHud};
pub use keys::{KeyHelp, KeyWhen, KEYS};
pub use lamps::{Lamp, LampPattern, Lamps, LAMP_HEIGHT};
pub use map::{Blotch, MapState};
pub use maze::{Maze, MazeSize, MazeSizeError, Tile, TilePos, WallVariant, TILE_SIZE, WALL_HEIGHT};
pub use menu::{menu_text, MenuInfo, MenuText, AUTHOR_LINE};
pub use player::{Input, Lantern, Player};
pub use refills::{Refill, Refills};
pub use rng::Rng;
pub use session::{Effect, Event, Outcome, RunResult, Screen, Session};
pub use settings::Settings;
pub use sound::{
    walls_between, Ambience, Breathing, Buzz, Crawl, SoundEvent, SoundKind, BUZZ_LAYERS,
    CRAWL_LAYERS, HEARING_RANGE,
};
pub use spark::SparkEmitter;
pub use sticks::{Belt, Stick, GLOW_STICKS};
pub use text::{text, Key, Lang};
pub use timestep::{FixedStep, STEP_SECONDS};
pub use viewmodel::Pose;
