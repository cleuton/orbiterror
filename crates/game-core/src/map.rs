//! The helmet map that fails: it needs energy to load, shows for a few
//! seconds and is covered by blotches.

use glam::Vec2;

use crate::rng::Rng;
use crate::timestep::STEP_SECONDS;

const TICKS_PER_SECOND: u32 = (1.0 / STEP_SECONDS) as u32;

/// Shortest and longest wait before the map shows, in ticks (2 s and 6 s).
pub const LOAD_MIN_TICKS: u32 = 2 * TICKS_PER_SECOND;
pub const LOAD_MAX_TICKS: u32 = 6 * TICKS_PER_SECOND;
/// How long the map stays on screen, in ticks (10 s).
pub const SHOWN_TICKS: u32 = 10 * TICKS_PER_SECOND;
/// Fewest and most blotches on one showing.
pub const BLOTCH_MIN: u32 = 3;
pub const BLOTCH_MAX: u32 = 12;
/// The blotches may cover at most this share of the map.
pub const MAX_COVERAGE: f32 = 0.6;
/// Most a blotch edge is pushed in or out, as a share of its radius.
const MAX_BEND: f32 = 0.25;

/// A damaged patch of the display. Positions and sizes are shares of the map
/// side: the map is the square from (0, 0) to (1, 1), whatever the maze size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blotch {
    pub centre: Vec2,
    pub radii: Vec2,
    pub rotation: f32,
    pub noise_seed: u32,
    /// How strongly the edge is bent, 0 for a plain ellipse.
    pub bend: f32,
}

impl Blotch {
    // snippet: blotch-contains
    /// Whether a point of the map is under this blotch. The shape is an
    /// ellipse whose edge is pushed in and out by a smooth wobble that depends
    /// on the angle, so no two blotches look alike. Nothing here is random:
    /// the same blotch always answers the same way.
    pub fn contains(&self, point: Vec2) -> bool {
        let offset = point - self.centre;
        let (sin, cos) = (-self.rotation).sin_cos();
        let local = Vec2::new(
            offset.x * cos - offset.y * sin,
            offset.x * sin + offset.y * cos,
        );
        let scaled = local / self.radii;
        let angle = scaled.y.atan2(scaled.x);
        let edge = 1.0 + self.bend * self.wobble(angle);
        scaled.length() <= edge
    }
    // end snippet: blotch-contains

    /// A smooth number from -1 to 1 that depends only on the angle.
    fn wobble(&self, angle: f32) -> f32 {
        let phase =
            |shift: u32| ((self.noise_seed >> shift) & 0xff) as f32 / 255.0 * std::f32::consts::TAU;
        0.6 * (3.0 * angle + phase(0)).sin() + 0.4 * (5.0 * angle + phase(8)).sin()
    }

    /// An upper bound of the area, in map areas.
    fn area_bound(&self) -> f32 {
        std::f32::consts::PI * self.radii.x * self.radii.y * (1.0 + self.bend).powi(2)
    }
}

// snippet: map-state
/// The map as a machine with three states.
#[derive(Clone, Debug, PartialEq)]
pub enum MapState {
    Closed,
    Loading {
        ticks_left: u32,
    },
    Shown {
        ticks_left: u32,
        blotches: Vec<Blotch>,
    },
}

// end snippet: map-state

impl MapState {
    // snippet: map-press
    /// The player pressed the map key.
    pub fn press(&mut self, rng: &mut Rng) {
        match self {
            MapState::Closed => {
                let wait = LOAD_MIN_TICKS + rng.below(LOAD_MAX_TICKS - LOAD_MIN_TICKS + 1);
                *self = MapState::Loading { ticks_left: wait };
            }
            // Pressing again must not restart or speed up the loading.
            MapState::Loading { .. } => {}
            MapState::Shown { .. } => *self = MapState::Closed,
        }
    }
    // end snippet: map-press

    // snippet: map-tick
    /// One simulation tick.
    pub fn tick(&mut self, rng: &mut Rng) {
        match self {
            MapState::Closed => {}
            MapState::Loading { ticks_left } => {
                *ticks_left -= 1;
                if *ticks_left == 0 {
                    *self = MapState::Shown {
                        ticks_left: SHOWN_TICKS,
                        blotches: new_blotches(rng),
                    };
                }
            }
            MapState::Shown { ticks_left, .. } => {
                *ticks_left -= 1;
                if *ticks_left == 0 {
                    *self = MapState::Closed;
                }
            }
        }
    }
    // end snippet: map-tick

    /// Puts the map away, for example when the run ends.
    pub fn close(&mut self) {
        *self = MapState::Closed;
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, MapState::Loading { .. })
    }

    /// The blotches, while the map is shown.
    pub fn blotches(&self) -> Option<&[Blotch]> {
        match self {
            MapState::Shown { blotches, .. } => Some(blotches),
            _ => None,
        }
    }
}

// snippet: blotch-generate
/// A fresh set of blotches. Their total area is kept under `MAX_COVERAGE`, so
/// part of the maze is always visible.
pub fn new_blotches(rng: &mut Rng) -> Vec<Blotch> {
    let count = BLOTCH_MIN + rng.below(BLOTCH_MAX - BLOTCH_MIN + 1);
    let mut blotches: Vec<Blotch> = (0..count)
        .map(|_| Blotch {
            centre: Vec2::new(rng.range_f32(0.0, 1.0), rng.range_f32(0.0, 1.0)),
            radii: Vec2::new(rng.range_f32(0.06, 0.20), rng.range_f32(0.05, 0.16)),
            rotation: rng.range_f32(0.0, std::f32::consts::PI),
            noise_seed: rng.next_u32(),
            bend: rng.range_f32(0.05, MAX_BEND),
        })
        .collect();
    let total: f32 = blotches.iter().map(Blotch::area_bound).sum();
    if total > MAX_COVERAGE {
        // Area grows with the square of the radius.
        let scale = (MAX_COVERAGE / total).sqrt();
        for blotch in &mut blotches {
            blotch.radii *= scale;
        }
    }
    blotches
}
// end snippet: blotch-generate

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of the map covered, by sampling a grid.
    fn coverage(blotches: &[Blotch]) -> f32 {
        let n = 64;
        let mut covered = 0;
        for y in 0..n {
            for x in 0..n {
                let p = Vec2::new((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
                if blotches.iter().any(|b| b.contains(p)) {
                    covered += 1;
                }
            }
        }
        covered as f32 / (n * n) as f32
    }

    fn ticks_until_shown(map: &mut MapState, rng: &mut Rng) -> u32 {
        let mut ticks = 0;
        while !matches!(map, MapState::Shown { .. }) {
            map.tick(rng);
            ticks += 1;
            assert!(ticks <= LOAD_MAX_TICKS, "loading took too long");
        }
        ticks
    }

    #[test]
    fn delay_is_between_two_and_six_seconds_and_never_early() {
        let mut rng = Rng::new(5);
        let (mut shortest, mut longest) = (u32::MAX, 0);
        for _ in 0..500 {
            let mut map = MapState::Closed;
            map.press(&mut rng);
            let MapState::Loading { ticks_left } = map else {
                panic!("not loading")
            };
            assert!((LOAD_MIN_TICKS..=LOAD_MAX_TICKS).contains(&ticks_left));
            for _ in 0..ticks_left - 1 {
                map.tick(&mut rng);
                assert!(map.is_loading(), "shown before its delay");
            }
            map.tick(&mut rng);
            assert!(map.blotches().is_some());
            shortest = shortest.min(ticks_left);
            longest = longest.max(ticks_left);
        }
        assert!(shortest < LOAD_MIN_TICKS + 30 && longest > LOAD_MAX_TICKS - 30);
    }

    #[test]
    fn stays_shown_for_exactly_ten_seconds() {
        let mut rng = Rng::new(6);
        let mut map = MapState::Closed;
        map.press(&mut rng);
        ticks_until_shown(&mut map, &mut rng);
        for _ in 0..SHOWN_TICKS - 1 {
            map.tick(&mut rng);
            assert!(map.blotches().is_some());
        }
        map.tick(&mut rng);
        assert_eq!(map, MapState::Closed);
    }

    #[test]
    fn pressing_while_loading_changes_nothing() {
        let mut rng = Rng::new(7);
        let mut map = MapState::Closed;
        map.press(&mut rng);
        for _ in 0..30 {
            map.tick(&mut rng);
        }
        let before = map.clone();
        map.press(&mut rng);
        assert_eq!(map, before);
    }

    #[test]
    fn pressing_while_shown_closes_at_once() {
        let mut rng = Rng::new(8);
        let mut map = MapState::Closed;
        map.press(&mut rng);
        ticks_until_shown(&mut map, &mut rng);
        map.press(&mut rng);
        assert_eq!(map, MapState::Closed);
    }

    #[test]
    fn two_showings_have_different_blotches() {
        let mut rng = Rng::new(9);
        let mut map = MapState::Closed;
        let mut sets = Vec::new();
        for _ in 0..2 {
            map.press(&mut rng);
            ticks_until_shown(&mut map, &mut rng);
            sets.push(map.blotches().unwrap().to_vec());
            map.close();
        }
        assert_ne!(sets[0], sets[1]);
    }

    #[test]
    fn count_and_coverage_stay_in_bounds() {
        let mut rng = Rng::new(10);
        let mut counts = std::collections::BTreeSet::new();
        for _ in 0..300 {
            let blotches = new_blotches(&mut rng);
            assert!((BLOTCH_MIN as usize..=BLOTCH_MAX as usize).contains(&blotches.len()));
            counts.insert(blotches.len());
            assert!(coverage(&blotches) < MAX_COVERAGE);
        }
        assert!(counts.len() > 5);
    }

    #[test]
    fn a_blotch_contains_its_centre_and_not_far_points() {
        let mut rng = Rng::new(11);
        for blotch in new_blotches(&mut rng) {
            assert!(blotch.contains(blotch.centre));
            assert!(!blotch.contains(blotch.centre + Vec2::splat(2.0)));
        }
    }

    #[test]
    fn same_generator_state_gives_the_same_blotches() {
        assert_eq!(
            new_blotches(&mut Rng::new(3)),
            new_blotches(&mut Rng::new(3))
        );
    }
}
