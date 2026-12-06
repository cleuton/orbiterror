//! The background music: the file itself, the loop, the rates and the switch.

mod common;

use std::sync::{Arc, OnceLock};

use app::audio::bridge::SoundBridge;
use app::audio::decode::{decode, decode_mp3};
use app::audio::mixer::{Mixer, MusicSlot};
use app::audio::music::{MusicPlayer, MusicStatus, MusicTrack};
use common::*;

fn track() -> &'static MusicTrack {
    static TRACK: OnceLock<MusicTrack> = OnceLock::new();
    TRACK.get_or_init(|| decode_mp3(bytes()).unwrap())
}

fn bytes() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/music/station-x.mp3"
    );
    std::fs::read(path).unwrap()
}

const FRAMES: usize = 4_262_400;

/// Frames at the start (or the end) that hold nothing.
fn silent_edge(track: &MusicTrack, from_end: bool) -> usize {
    (0..track.frames())
        .map(|i| if from_end { track.frames() - 1 - i } else { i })
        .take_while(|&i| track.frame(i).iter().all(|v| v.abs() < 1e-4))
        .count()
}

#[test]
fn the_track_decodes_whole_and_without_silent_edges() {
    let track = track();
    assert_eq!(track.rate, 48_000);
    // 1 min 28.8 s, to within one MP3 frame.
    assert!(
        track.frames().abs_diff(FRAMES) <= 1152,
        "{}",
        track.frames()
    );
    assert!(silent_edge(track, false) < 240);
    assert!(silent_edge(track, true) < 240);
}

#[test]
fn without_gapless_decoding_there_would_be_a_gap() {
    let padded = decode(bytes(), false).unwrap();
    assert!(padded.frames() > track().frames());
    assert!(silent_edge(&padded, false) > 480);
}

#[test]
fn broken_bytes_are_an_error_and_not_a_crash() {
    assert!(decode_mp3(Vec::new()).is_err());
    assert!(decode_mp3(vec![0; 4096]).is_err());
    assert!(decode_mp3(b"this is not music".repeat(100)).is_err());
}

#[test]
fn the_last_frame_is_followed_by_the_first() {
    let track = track();
    let mut player = MusicPlayer::at((track.frames() - 100) as f64);
    for i in 0..200 {
        let expected = track.frame((track.frames() - 100 + i) % track.frames());
        assert_eq!(player.next(track, 48_000.0, true), expected, "frame {i}");
    }
    let (last, first) = (track.frame(track.frames() - 1), track.frame(0));
    for side in 0..2 {
        assert!((last[side] - first[side]).abs() < 0.05);
    }
}

#[test]
fn another_rate_keeps_the_speed_and_the_pitch() {
    let tone: Vec<i16> = (0..48_000)
        .flat_map(|i| {
            let x = (i as f32 * 1000.0 * std::f32::consts::TAU / 48_000.0).sin();
            let sample = (x * 16_000.0) as i16;
            [sample, sample]
        })
        .collect();
    let tone = MusicTrack {
        samples: tone,
        rate: 48_000,
    };
    let mut player = MusicPlayer::at(0.0);
    let heard: Vec<f32> = (0..44_099)
        .map(|_| player.next(&tone, 44_100.0, true)[0])
        .collect();
    // Just under one second of device time is just under one of track time.
    assert!((player.position() - 47_998.9).abs() < 1.0);
    let rises = heard.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0);
    let frequency = rises.count() as f32 / (heard.len() as f32 / 44_100.0);
    assert!((frequency - 1000.0).abs() < 10.0, "{frequency}");
}

/// A steady tone as a track, in which any click shows.
fn smooth_track() -> MusicTrack {
    let samples = (0..48_000)
        .flat_map(|i| {
            let x = (i as f32 * 100.0 * std::f32::consts::TAU / 48_000.0).sin();
            let sample = (x * 30_000.0) as i16;
            [sample, sample]
        })
        .collect();
    MusicTrack {
        samples,
        rate: 48_000,
    }
}

#[test]
fn switching_off_and_on_fades_without_a_click_and_keeps_the_place() {
    let track = smooth_track();
    let mut player = MusicPlayer::default();
    let mut heard = Vec::new();
    let mut run = |player: &mut MusicPlayer, on, samples| {
        for _ in 0..samples {
            heard.push(player.next(&track, 48_000.0, on));
        }
    };
    // The first fade-in takes half a second, starting at the first frame.
    run(&mut player, true, 12_000);
    assert_eq!(player.position(), 12_000.0);
    run(&mut player, true, 24_000);
    run(&mut player, false, 959);
    run(&mut player, false, 2);
    let stopped_at = player.position();
    run(&mut player, false, 5_000);
    assert_eq!(player.position(), stopped_at);
    run(&mut player, true, 2_000);
    assert_eq!(player.position(), stopped_at + 2_000.0);

    assert!(largest_step(&heard) < 0.05, "{}", largest_step(&heard));
    let at = |i: usize| peak(&heard[i..i + 480]);
    assert!(at(6_000) < 0.4 * at(30_000));
    // 20 ms after switching off there is nothing left.
    assert!(at(36_000) > 0.2);
    assert_eq!(peak(&heard[37_000..41_900]), 0.0);
    assert!(at(heard.len() - 480) > 0.9);
}

#[test]
fn an_empty_track_is_silent() {
    let empty = MusicTrack {
        samples: Vec::new(),
        rate: 48_000,
    };
    assert_eq!(
        MusicPlayer::default().next(&empty, 48_000.0, true),
        [0.0; 2]
    );
}

#[test]
fn the_mixer_plays_the_music_once_it_arrives() {
    let slot = MusicSlot::default();
    let mut mixer = Mixer::new(RATE, Arc::clone(&slot));
    assert_eq!(mixer.music_status(), MusicStatus::On);
    assert_eq!(peak(&render(&mut mixer, 0.5)), 0.0);
    slot.set(Some(smooth_track())).unwrap();
    render(&mut mixer, 0.6);
    assert!(peak(&render(&mut mixer, 0.5)) > 0.1);

    let mut off = quiet();
    off.music_on = false;
    send(&mut mixer, off);
    assert_eq!(mixer.music_status(), MusicStatus::Off);
    render(&mut mixer, 0.05);
    assert_eq!(peak(&render(&mut mixer, 0.5)), 0.0);

    // A new run does not switch it on again.
    off.run = 1;
    send(&mut mixer, off);
    assert_eq!(peak(&render(&mut mixer, 0.5)), 0.0);
    assert!(SoundBridge::default().music_on);
}

#[test]
fn a_missing_track_is_reported_and_everything_else_goes_on() {
    let slot = MusicSlot::default();
    slot.set(None).unwrap();
    let mut mixer = Mixer::new(RATE, slot);
    assert_eq!(mixer.music_status(), MusicStatus::Missing);
    mixer.command(app::audio::Command::Frame(quiet()));
    mixer.play_tone(200.0, 0.5, 0.2, None, 0);
    assert!(peak(&render(&mut mixer, 0.3)) > 0.1);
}
