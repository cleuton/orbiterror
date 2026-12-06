//! What a shot leaves behind: burn marks that stay and sparks that fall.

use std::collections::VecDeque;

use glam::Vec3;

use crate::rng::Rng;

/// Most burn marks kept in a run; a new one replaces the oldest.
pub const MAX_SCORCHES: usize = 64;
/// Most sparks in the air at once.
pub const MAX_PARTICLES: usize = 128;
/// Radius of a burn mark, in metres.
pub const SCORCH_RADIUS: f32 = 0.12;
/// A new mark glows for this long, in ticks.
pub const SCORCH_GLOW_TICKS: u64 = 90;
/// Pull on the sparks, in metres per second squared.
const GRAVITY: f32 = 7.0;

// snippet: scorch
/// One burn mark on one face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scorch {
    pub point: Vec3,
    /// Which way the burnt face looks. The mark shows on such faces only.
    pub normal: Vec3,
    /// The tick it was made, so that it can cool down.
    pub born: u64,
}
// end snippet: scorch

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub position: Vec3,
    /// Where it was a tick ago, for smooth drawing.
    pub previous: Vec3,
    /// Metres per second.
    pub velocity: Vec3,
    /// Ticks lived and ticks it may live.
    pub age: u32,
    pub life: u32,
    /// Green goo instead of a hot spark.
    pub goo: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Effects {
    scorches: VecDeque<Scorch>,
    particles: VecDeque<Particle>,
}

impl Effects {
    /// Oldest first.
    pub fn scorches(&self) -> impl ExactSizeIterator<Item = &Scorch> {
        self.scorches.iter()
    }

    pub fn particles(&self) -> impl ExactSizeIterator<Item = &Particle> {
        self.particles.iter()
    }

    pub fn scorch(&mut self, point: Vec3, normal: Vec3, now: u64) {
        if self.scorches.len() == MAX_SCORCHES {
            self.scorches.pop_front();
        }
        self.scorches.push_back(Scorch {
            point,
            normal,
            born: now,
        });
    }

    // snippet: particle-burst
    /// 12 to 20 sparks thrown off a face.
    pub fn burst(&mut self, point: Vec3, normal: Vec3, rng: &mut Rng) {
        let count = 12 + rng.below(9);
        self.throw(point, normal, count, false, rng);
    }

    /// Drops of goo off a biobot.
    pub fn splash(&mut self, point: Vec3, normal: Vec3, count: u32, rng: &mut Rng) {
        self.throw(point, normal, count, true, rng);
    }

    fn throw(&mut self, point: Vec3, normal: Vec3, count: u32, goo: bool, rng: &mut Rng) {
        for _ in 0..count {
            let spread = Vec3::new(
                rng.range_f32(-0.9, 0.9),
                rng.range_f32(-0.9, 0.9),
                rng.range_f32(-0.9, 0.9),
            );
            // The spread is shorter than the normal on every axis, so no
            // spark ever starts into the face.
            let way = (normal + spread).normalize_or(normal);
            let start = point + normal * 0.01;
            if self.particles.len() == MAX_PARTICLES {
                self.particles.pop_front();
            }
            self.particles.push_back(Particle {
                position: start,
                previous: start,
                velocity: way * rng.range_f32(1.2, 3.2),
                age: 0,
                // From 0.3 s to 0.8 s.
                life: 18 + rng.below(31),
                goo,
            });
        }
    }
    // end snippet: particle-burst

    // snippet: particle-tick
    /// Moves the sparks by `dt` seconds. A spark ends with its life or at the
    /// floor.
    pub fn tick(&mut self, dt: f32) {
        for spark in &mut self.particles {
            spark.previous = spark.position;
            spark.velocity.y -= GRAVITY * dt;
            spark.position += spark.velocity * dt;
            spark.age += 1;
        }
        self.particles
            .retain(|spark| spark.age < spark.life && spark.position.y > 0.0);
    }
    // end snippet: particle-tick
}
