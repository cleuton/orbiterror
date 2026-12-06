//! Every loudness and every fade time, in one place.

// snippet: group-gains
/// The three groups of the mixer.
pub const EFFECTS_GAIN: f32 = 1.0;
pub const AMBIENCE_GAIN: f32 = 0.7;
/// Low enough to stay about 12 dB under a footstep or a spark nearby.
pub const MUSIC_GAIN: f32 = 0.14;
// end snippet: group-gains

// snippet: fade-times
/// A new voice, or one that takes the place of another, in seconds.
pub const START_FADE: f32 = 0.005;
/// The voices of an old run.
pub const STOP_FADE: f32 = 0.01;
/// The music switched on or off.
pub const MUSIC_FADE: f32 = 0.02;
/// The music when it first starts.
pub const MUSIC_FIRST_FADE: f32 = 0.5;
/// The hum after escaping.
pub const ESCAPE_FADE: f32 = 1.0;
/// Everything but the music when the picture turns black.
pub const CUT_FADE: f32 = 0.03;
/// The sounds of a run going away when the menu opens, and coming back.
pub const PAUSE_FADE: f32 = 0.1;
/// How quickly a level or a direction follows the game.
pub const SMOOTH_SECONDS: f32 = 0.005;
// end snippet: fade-times

// snippet: spatial-constants
/// A source nearer than this is as loud as it gets, in metres.
pub const REFERENCE_DISTANCE: f32 = 2.0;
/// What is left of the level behind each wall.
pub const WALL_GAIN: f32 = 0.5;
/// Cut-off of the low-pass filter with no wall in between, halved by each one.
pub const WALL_CUTOFF: f32 = 6000.0;
pub const MIN_CUTOFF: f32 = 400.0;
/// More walls than this make no further difference.
pub const MAX_WALLS: u32 = 3;
/// The scratching is muffled as through this many walls at most. It is always
/// far away, and with more it could not be heard at all.
pub const SCRATCH_WALLS: u32 = 1;
// end snippet: spatial-constants

/// Above this the limiter starts to bend the signal.
pub const LIMIT_KNEE: f32 = 0.8;

// snippet: voice-levels
/// Peak levels of the sounds before distance, walls and group gain.
pub const FOOTSTEP_LEVEL: f32 = 0.75;
pub const CRACKLE_LEVEL: f32 = 1.25;
pub const CREAK_LEVEL: f32 = 0.6;
pub const SCRATCH_LEVEL: f32 = 11.0;
pub const HUM_LEVEL: f32 = 0.07;
pub const BUZZ_LEVEL: f32 = 0.22;
pub const BREATH_LEVEL: f32 = 2.0;
pub const ROAR_LEVEL: f32 = 0.9;
pub const ZAP_LEVEL: f32 = 0.5;
pub const CLICK_LEVEL: f32 = 0.35;
pub const PICK_UP_LEVEL: f32 = 0.45;
// end snippet: voice-levels

// snippet: biobot-levels
/// The biobots, the glow sticks and the end of the astronaut.
pub const PATTER_LEVEL: f32 = 0.8;
pub const MOTOR_LEVEL: f32 = 0.4;
pub const CHARGE_LEVEL: f32 = 0.45;
pub const BOLT_LEVEL: f32 = 0.7;
pub const BURST_LEVEL: f32 = 0.9;
pub const SQUELCH_LEVEL: f32 = 0.7;
pub const WHOOSH_LEVEL: f32 = 0.8;
pub const PLASTIC_LEVEL: f32 = 0.35;
pub const SNAP_LEVEL: f32 = 0.35;
pub const RING_LEVEL: f32 = 0.16;
/// The world going dull as the astronaut dies, in seconds.
pub const DEATH_FADE: f32 = 2.5;
// end snippet: biobot-levels

// snippet: video-levels
/// The film's sound goes out as it was mixed, at the level of the effects.
pub const VIDEO_GAIN: f32 = 1.0;
/// How fast it dies away when the film is skipped.
pub const VIDEO_FADE: f32 = 0.03;
// end snippet: video-levels
