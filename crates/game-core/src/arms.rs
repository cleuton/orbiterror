//! Everything a run holds because of the gun: the gun itself, the refills on
//! the walls and what the shots left behind.

use glam::{Vec2, Vec3};

use crate::biobots::{BiobotId, Body};
use crate::camera::Camera;
use crate::effects::Effects;
use crate::gun::{Gun, Trigger};
use crate::hit::{cast_biobots, Hit, HitKind};
use crate::maze::Maze;
use crate::player::{Input, Player};
use crate::refills::Refills;
use crate::rng::Rng;
use crate::sound::SoundKind;
use crate::timestep::STEP_SECONDS;

/// The last shot fired.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub origin: Vec3,
    pub direction: Vec3,
    pub hit: Hit,
}

/// Drops of goo from a shot that meets a biobot.
const KILL_DROPS: u32 = 28;

/// A sound the gun asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub kind: SoundKind,
    /// `None` for what happens in the player's own hands.
    pub position: Option<Vec2>,
    pub variation: u32,
}

// snippet: arms-state
#[derive(Clone, Debug)]
pub struct Arms {
    pub gun: Gun,
    pub refills: Refills,
    pub effects: Effects,
    last_shot: Option<Shot>,
    /// Random numbers for sparks and gun sounds, and for nothing else.
    rng: Rng,
}
// end snippet: arms-state

impl Arms {
    pub fn new(maze: &Maze, effects_seed: u64) -> Self {
        Self {
            gun: Gun::default(),
            refills: Refills::place(maze),
            effects: Effects::default(),
            last_shot: None,
            rng: Rng::new(effects_seed),
        }
    }

    pub fn last_shot(&self) -> Option<&Shot> {
        self.last_shot.as_ref()
    }

    /// Time passes for the things already in motion.
    pub fn age(&mut self) {
        self.gun.tick();
        self.effects.tick(STEP_SECONDS as f32);
    }

    /// A random number for a sound that is not the station's.
    pub fn variation(&mut self) -> u32 {
        self.rng.next_u32()
    }

    /// For goo that does not come from a shot.
    pub fn splash(&mut self, point: Vec3, count: u32) {
        self.effects.splash(point, Vec3::Y, count, &mut self.rng);
    }

    // snippet: arms-tick
    /// One tick of a running game. `seen` is the camera the player was looking
    /// through when they pressed the trigger, and `targets` the living things
    /// as they were seen through it.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        input: Input,
        maze: &Maze,
        player: &Player,
        seen: &Camera,
        targets: &[(BiobotId, Body)],
        now: u64,
    ) -> Vec<Cue> {
        self.age();
        let mut cues = Vec::new();
        // Picking up and firing have keys of their own: neither does the other.
        if input.pick_up {
            if let Some(index) = self.refills.in_reach(player.position, player.yaw) {
                if self.gun.refill() {
                    self.refills.take(index);
                    cues.push(self.cue(SoundKind::PickUp, None));
                }
            }
        }
        if input.fire {
            match self.gun.pull() {
                Trigger::Shot => {
                    let hit = cast_biobots(maze, seen.eye, seen.forward, targets);
                    if let HitKind::Biobot { .. } = hit.kind {
                        // Goo instead of a burn mark.
                        self.effects
                            .splash(hit.point, hit.normal, KILL_DROPS, &mut self.rng);
                    } else {
                        self.effects.scorch(hit.point, hit.normal, now);
                        self.effects.burst(hit.point, hit.normal, &mut self.rng);
                    }
                    self.last_shot = Some(Shot {
                        origin: seen.eye,
                        direction: seen.forward,
                        hit,
                    });
                    cues.push(self.cue(SoundKind::Shot, None));
                    // Just off the face, so that the wall that was hit is not
                    // counted as being in the way of its own sound.
                    let at = hit.point + hit.normal * 0.05;
                    cues.push(self.cue(SoundKind::Impact, Some(Vec2::new(at.x, at.z))));
                }
                Trigger::Dry => cues.push(self.cue(SoundKind::DryClick, None)),
                Trigger::Ignored => {}
            }
        }
        cues
    }
    // end snippet: arms-tick

    fn cue(&mut self, kind: SoundKind, position: Option<Vec2>) -> Cue {
        Cue {
            kind,
            position,
            variation: self.rng.next_u32(),
        }
    }
}
