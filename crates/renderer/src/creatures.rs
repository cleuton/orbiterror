//! What the shader needs to draw the living things, the glow sticks and the
//! bolts. The spheres sent here are the very ones a shot is tested against.

use bytemuck::{Pod, Zeroable};
use game_core::biobots::{bolt, Drawn, Kind, MAX_DRAWN_BIOBOTS};
use game_core::{Game, Vec3, GLOW_STICKS};

/// Most bolts in the air that are drawn.
pub const MAX_DRAWN_BOLTS: usize = 4;
/// Half the length of a glow stick, in metres.
const STICK_HALF: f32 = 0.09;
/// A glow stick turns this much in a tick of flight, in radians.
const STICK_SPIN: f32 = 0.35;
/// Room around the spheres of a biobot for its legs and its lumps.
const MARGIN: f32 = 0.08;

// snippet: creature-buffer
/// One biobot; matches `Bot` in `creatures.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct BotData {
    /// A ball around all of it: a ray that misses this misses the biobot.
    bound: [f32; 4],
    /// Kind (0 worm, 1 blob), glow, charge, dead.
    info: [f32; 4],
    /// Away from its surface, and the number of parts.
    up: [f32; 4],
    /// Centre and radius of each part, the head first.
    parts: [[f32; 4]; 7],
}

/// A glow stick: its two ends; the first also says how brightly it shines.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct StickData {
    a: [f32; 4],
    b: [f32; 4],
}

/// A bolt: the corners of its jagged line, each with its strength.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct BoltData {
    points: [[f32; 4]; bolt::POINTS],
}

/// Matches `Creatures` in `creatures.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct CreatureData {
    /// Biobots, sticks, bolts, unused.
    counts: [u32; 4],
    bots: [BotData; MAX_DRAWN_BIOBOTS],
    sticks: [StickData; GLOW_STICKS as usize],
    bolts: [BoltData; MAX_DRAWN_BOLTS],
}
// end snippet: creature-buffer

fn four(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

// snippet: creature-fill
fn bot(drawn: &Drawn) -> BotData {
    let parts = drawn.body.parts();
    let middle = parts.iter().map(|s| s.centre).sum::<Vec3>() / parts.len() as f32;
    let reach = parts
        .iter()
        .map(|s| s.centre.distance(middle) + s.radius)
        .fold(0.0, f32::max);
    let flag = |yes| f32::from(u8::from(yes));
    let mut data = BotData {
        bound: four(middle, reach + MARGIN),
        info: [
            flag(drawn.kind == Kind::Blob),
            drawn.glow,
            drawn.charge,
            flag(drawn.dead),
        ],
        up: four(drawn.body.up, parts.len() as f32),
        parts: Default::default(),
    };
    for (slot, sphere) in data.parts.iter_mut().zip(parts) {
        *slot = four(sphere.centre, sphere.radius);
    }
    data
}

impl CreatureData {
    /// The biobots near the player, the thrown sticks and the bolts, drawn
    /// `alpha` of the way between the last two ticks.
    pub fn new(game: &Game, alpha: f32) -> Box<Self> {
        let mut data = Box::new(Self::zeroed());
        let tick = game.animation_tick();
        let from = game.interpolated_position(alpha);
        let near = game.biobots().drawn(from, tick, alpha);
        for (slot, drawn) in data.bots.iter_mut().zip(&near) {
            *slot = bot(drawn);
        }
        let sticks = game.belt().sticks();
        for (slot, stick) in data.sticks.iter_mut().zip(sticks) {
            let flat = stick.previous.lerp(stick.position, alpha);
            let middle = Vec3::new(flat.x, stick.height(tick), flat.y);
            // It spins while it flies and lies still where it stopped.
            let turned = stick.stopped.unwrap_or(tick).saturating_sub(stick.thrown);
            let angle = turned as f32 * STICK_SPIN + stick.thrown as f32;
            let half = Vec3::new(angle.cos(), 0.0, angle.sin()) * STICK_HALF;
            slot.a = four(middle - half, stick.light(tick));
            slot.b = four(middle + half, 0.0);
        }
        let bolts = game.biobots().bolts();
        for (slot, fired) in data.bolts.iter_mut().zip(bolts) {
            let strength = 1.0 - 0.7 * fired.age as f32 / bolt::LASTS as f32;
            slot.points = fired.points.map(|p| four(p, strength));
        }
        data.counts = [
            near.len() as u32,
            sticks.len() as u32,
            bolts.len().min(MAX_DRAWN_BOLTS) as u32,
            0,
        ];
        data
    }
}
// end snippet: creature-fill

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::biobots::{Blob, Worm};
    use game_core::{GameOptions, MazeSize, Rng};

    #[test]
    fn the_buffer_has_the_size_the_shader_expects() {
        assert_eq!(size_of::<BotData>(), 160);
        assert_eq!(size_of::<CreatureData>(), 16 + 16 * 160 + 7 * 32 + 4 * 128);
    }

    #[test]
    fn what_is_drawn_is_what_a_shot_meets() {
        let options = GameOptions {
            no_biobots: true,
            ..GameOptions::default()
        };
        let mut game = Game::with_options(42, MazeSize::default(), options);
        let tile = game_core::biobots::tile_of(game.player.position);
        let ahead = game_core::TilePos {
            x: tile.x + 2,
            y: tile.y,
        };
        let worm = Worm::new(&game.maze, ahead, Rng::new(1));
        let blob = Blob::new(&game.maze, ahead, Rng::new(2));
        game.biobots_mut().worms.push(worm);
        game.biobots_mut().blobs.push(blob);
        for _ in 0..40 {
            game.tick(Default::default());
        }
        let data = CreatureData::new(&game, 1.0);
        let targets = game.biobots().targets(game.animation_tick(), 1.0);
        assert_eq!(data.counts[0] as usize, targets.len());
        for (_, body) in targets {
            let found = data.bots[..data.counts[0] as usize].iter().any(|bot| {
                body.parts()
                    .iter()
                    .zip(&bot.parts)
                    .all(|(sphere, part)| *part == four(sphere.centre, sphere.radius))
                    && bot.up[3] as usize == body.parts().len()
            });
            assert!(found);
        }
    }
}
