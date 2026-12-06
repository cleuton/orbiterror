//! The words the station itself writes are English and do not change with the
//! language of the menu. Each screen is drawn and its pixels are compared with
//! a fingerprint taken from version 0.6.0.

use game_core::{gun_hud, hud, stick_hud, DeathCause, Outcome, RunResult};
use renderer::Canvas;

/// FNV-1a over every byte of the canvas.
fn fingerprint(draw: impl FnOnce(&mut Canvas)) -> u64 {
    let mut canvas = Canvas::default();
    draw(&mut canvas);
    canvas
        .pixels()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

fn result(outcome: Outcome) -> RunResult {
    RunResult {
        outcome,
        run_seconds: 83.42,
        remaining_seconds: 37,
        best: Some(8342),
        new_best: false,
    }
}

fn screens() -> Vec<(&'static str, u64)> {
    let died = |cause| result(Outcome::Died { cause });
    vec![
        ("hud", fingerprint(|c| c.draw_hud(&hud(5000)))),
        (
            "empty",
            fingerprint(|c| c.draw_gun_hud(&gun_hud(0, 60, false))),
        ),
        (
            "pick up",
            fingerprint(|c| c.draw_gun_hud(&gun_hud(3, 0, true))),
        ),
        (
            "full",
            fingerprint(|c| c.draw_gun_hud(&gun_hud(6, 0, true))),
        ),
        (
            "no sticks",
            fingerprint(|c| c.draw_stick_hud(&stick_hud(0, 60))),
        ),
        ("loading", fingerprint(|c| c.draw_loading())),
        (
            "escaped",
            fingerprint(|c| c.draw_escaped(&result(Outcome::Escaped))),
        ),
        ("destroyed", fingerprint(|c| c.draw_destroyed())),
        ("gave up", fingerprint(|c| c.draw_gave_up())),
        (
            "worm",
            fingerprint(|c| c.draw_died(DeathCause::Worm, &died(DeathCause::Worm))),
        ),
        (
            "blob",
            fingerprint(|c| c.draw_died(DeathCause::Blob, &died(DeathCause::Blob))),
        ),
    ]
}

const RECORDED: [(&str, u64); 11] = [
    ("hud", 0x9424677e73faa5b1),
    ("empty", 0xea532da894a2bc41),
    ("pick up", 0x4dfe43a93a54399e),
    ("full", 0x6ecab42f09d7badb),
    ("no sticks", 0x7512c652488adf5),
    ("loading", 0x4c6b434aa2e665bd),
    ("escaped", 0xf5bb5b56003afcbd),
    ("destroyed", 0x80782faa61487959),
    ("gave up", 0x38cf035bf72a125),
    ("worm", 0xddc6d3ca29c63e18),
    ("blob", 0xceaedb263ed3c858),
];

#[test]
fn the_messages_of_the_station_are_as_they_were() {
    assert_eq!(screens(), RECORDED);
}
