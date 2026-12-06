//! The opening film without a window or a sound card: its sound from our own
//! packets, the player on a tiny film, and what the mixer does meanwhile.

mod common;
#[path = "common/mp4_writer.rs"]
mod writer;

use std::sync::Arc;
use std::time::{Duration, Instant};

use app::audio::decode::decode_packets;
use app::audio::levels::VIDEO_FADE;
use app::audio::mixer::{Mixer, MusicSlot};
use app::audio::music::MusicTrack;
use app::audio::video::VideoSound;
use app::audio::Command;
use app::video::player::{Cutscene, Step};
use common::{both, peak, quiet, render, send, RATE};
use writer::{film, mp3_frames};

#[test]
fn mp3_frames_from_a_film_decode() {
    let frames = mp3_frames(1000, 20);
    let track = decode_packets(48_000, frames.iter().map(Vec::as_slice)).unwrap();
    assert_eq!(track.rate, 48_000);
    // 1152 samples to a frame; the first may be lost for want of what the
    // frame before it held.
    assert!(
        (18..=20).contains(&(track.frames() / 1152)),
        "{}",
        track.frames()
    );
    assert!(track.samples.iter().any(|&s| s.unsigned_abs() > 500));
    assert!(decode_packets(48_000, [&b"no sound here"[..]]).is_err());
}

/// A mixer with music ready, started in the film.
fn in_the_film() -> Mixer {
    let slot = MusicSlot::default();
    slot.set(Some(MusicTrack {
        samples: vec![12_000; 96_000],
        rate: RATE,
    }))
    .unwrap();
    let mut mixer = Mixer::new(RATE, slot);
    mixer.start_cutscene();
    mixer
}

fn film_frame() -> app::audio::SoundFrame {
    app::audio::SoundFrame {
        state: game_core::GameState::GaveUp,
        paused: true,
        cutscene: true,
        ..quiet()
    }
}

fn menu_frame() -> app::audio::SoundFrame {
    app::audio::SoundFrame {
        cutscene: false,
        ..film_frame()
    }
}

#[test]
fn sc_004_no_music_during_the_film_not_even_before_the_first_message() {
    let mut mixer = in_the_film();
    assert_eq!(peak(&render(&mut mixer, 0.2)), 0.0);
    send(&mut mixer, film_frame());
    assert_eq!(peak(&render(&mut mixer, 1.0)), 0.0);
    // Back in the menu the music comes in from silence, slowly.
    send(&mut mixer, menu_frame());
    assert!(peak(&render(&mut mixer, 0.01)) < 0.005);
    assert!(peak(&render(&mut mixer, 1.0)) > 0.04);
}

#[test]
fn the_film_is_heard_alone_and_counts_what_has_played() {
    let mut mixer = in_the_film();
    // Half a second of a steady level, at a rate that is not the device's.
    let sound = VideoSound::new(MusicTrack {
        samples: vec![8192; 44_100],
        rate: 44_100,
    });
    send(&mut mixer, film_frame());
    mixer.command(Command::Video(Arc::clone(&sound)));
    let out = render(&mut mixer, 0.25);
    assert!(both(&out).iter().all(|&v| (v - 0.25).abs() < 1e-4));
    assert!((sound.seconds_played() - 0.25).abs() < 0.001);
    assert_eq!(Arc::strong_count(&sound), 2);

    // It plays once, and then the mixer lets go of it.
    let rest = render(&mut mixer, 0.5);
    assert_eq!(peak(&rest[rest.len() - 4800..]), 0.0);
    assert!((sound.seconds_played() - sound.duration()).abs() < 1e-9);
    assert_eq!(Arc::strong_count(&sound), 1);
}

#[test]
fn skipping_fades_the_sound_without_a_click() {
    let mut mixer = in_the_film();
    let sound = VideoSound::new(MusicTrack {
        samples: vec![8192; 96_000],
        rate: RATE,
    });
    send(&mut mixer, film_frame());
    mixer.command(Command::Video(Arc::clone(&sound)));
    render(&mut mixer, 0.1);
    send(&mut mixer, menu_frame());
    let out = render(&mut mixer, VIDEO_FADE * 3.0);
    let jump = out
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0.0, f32::max);
    assert!(jump < 0.002, "{jump}");
    assert!(out[0][0] > 0.2);
    assert_eq!(Arc::strong_count(&sound), 1);
}

/// Plays a film to its end, as the program would, and returns what happened.
fn play(bytes: Vec<u8>, mixer: Option<&mut Mixer>) -> (usize, String, f64) {
    let mut cutscene = Cutscene::start(move || Ok(bytes));
    let mixer = std::cell::RefCell::new(mixer);
    let hand = |sound| {
        if let Some(mixer) = mixer.borrow_mut().as_mut() {
            mixer.command(Command::Video(sound));
        }
        true
    };
    let with_device = mixer.borrow().is_some();
    let play = with_device.then_some(&hand as &dyn Fn(Arc<VideoSound>) -> bool);
    let (mut shown, mut at, began) = (0, Instant::now(), None::<Instant>);
    let mut began = began;
    for _ in 0..2000 {
        std::thread::sleep(Duration::from_millis(2));
        // A screen at 100 frames a second, whatever the machine.
        at += Duration::from_millis(10);
        match cutscene.update(at, play) {
            Step::Playing(picture) => {
                if let Some(picture) = picture {
                    assert_eq!((picture.width, picture.height), (64, 36));
                    began.get_or_insert(at);
                    shown += 1;
                }
            }
            Step::Finished => {
                let seconds = began.map_or(0.0, |b| at.duration_since(b).as_secs_f64());
                return (shown, cutscene.report(), seconds);
            }
        }
        // The device takes as much sound as time has passed.
        if let Some(mixer) = mixer.borrow_mut().as_mut() {
            render(mixer, 0.01);
        }
    }
    panic!("the film did not end: {}", cutscene.report());
}

#[test]
fn a_film_without_a_device_follows_the_wall_clock() {
    let (shown, report, seconds) = play(film(24, 40), None);
    assert!((20..=24).contains(&shown), "{report}");
    assert!((0.9..1.2).contains(&seconds), "{seconds}");
    assert!(report.contains("of 24 frames"), "{report}");
}

#[test]
fn a_film_with_a_device_follows_the_sound() {
    let mut mixer = in_the_film();
    send(&mut mixer, film_frame());
    let (shown, report, seconds) = play(film(24, 42), Some(&mut mixer));
    assert!((20..=24).contains(&shown), "{report}");
    assert!((0.9..1.2).contains(&seconds), "{seconds}");
}

#[test]
fn a_silent_film_and_a_short_sound_still_end() {
    for sounds in [0, 5] {
        let mut mixer = in_the_film();
        send(&mut mixer, film_frame());
        let (shown, report, seconds) = play(film(12, sounds), Some(&mut mixer));
        assert!(shown >= 9, "{report}");
        assert!((0.4..1.2).contains(&seconds), "{sounds}: {seconds}");
    }
}

#[test]
fn a_bad_frame_does_not_stop_the_film() {
    let mut frames = vec![writer::FRAME.to_vec(); 12];
    frames[3] = b"not a picture".to_vec();
    frames[4] = b"nor this".to_vec();
    let bytes = writer::write(&[writer::Track::video(frames)], false);
    let (shown, report, _) = play(bytes, None);
    assert!((7..=10).contains(&shown), "{report}");
}

#[test]
fn a_file_that_is_no_film_ends_at_once() {
    for bytes in [b"nothing".to_vec(), Vec::new()] {
        let (shown, report, _) = play(bytes, None);
        assert_eq!(shown, 0, "{report}");
    }
    let mut cutscene = Cutscene::start(|| Err("cannot read".into()));
    for _ in 0..500 {
        std::thread::sleep(Duration::from_millis(2));
        if cutscene.update(Instant::now(), None) == Step::Finished {
            return;
        }
    }
    panic!("the failure was not told");
}
