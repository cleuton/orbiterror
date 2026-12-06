//! What Module 2 built for a seed must stay as it was: the countdown, the
//! lamps and the moments the sparks burst.
//!
//! Run with `BLESS=1` to write the file again, which is only right when one of
//! these is meant to change.

use std::fmt::Write as _;

use game_core::{Game, MazeSize, SparkEmitter};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden_atmosphere.txt");

/// 32-bit FNV-1a, enough to notice any change.
struct Fnv(u32);

impl Fnv {
    fn new() -> Self {
        Self(0x811c_9dc5)
    }

    fn add(&mut self, value: u32) {
        for byte in value.to_le_bytes() {
            self.0 = (self.0 ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
}

fn line(seed: u64) -> String {
    let game = Game::new(seed, MazeSize::default());

    let mut lamps = Fnv::new();
    for lamp in game.lamps().all() {
        lamps.add(lamp.tile.x);
        lamps.add(lamp.tile.y);
        lamps.add(lamp.pattern as u32);
        lamps.add(lamp.seed);
    }

    let mut sparks = Fnv::new();
    for mut emitter in SparkEmitter::for_maze(&game.maze) {
        let p = emitter.position();
        for x in [p.x, p.y, p.z] {
            sparks.add(x.to_bits());
        }
        let mut burning = false;
        for tick in 0..3600u32 {
            emitter.tick(1.0 / 60.0);
            let now = emitter.intensity() > 0.0;
            if now && !burning {
                sparks.add(tick);
            }
            burning = now;
        }
    }

    format!(
        "{seed} {} {:08x} {:08x}",
        game.total_seconds(),
        lamps.0,
        sparks.0
    )
}

#[test]
fn countdown_lamps_and_spark_bursts_are_those_of_version_0_2_0() {
    let mut text = String::new();
    for seed in 0..100 {
        writeln!(text, "{}", line(seed)).unwrap();
    }
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(GOLDEN, &text).unwrap();
    }
    let golden = std::fs::read_to_string(GOLDEN).unwrap();
    assert_eq!(text, golden);
}
