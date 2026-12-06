//! The MP4 reader: on files built here, and on the film of the game.

#[path = "common/mp4_writer.rs"]
mod writer;

use app::splash::decode_splash;
use app::video::mp4::{parse, Mp4Error, FFMPEG_COMMAND};
use writer::*;

fn samples(count: usize) -> Vec<Vec<u8>> {
    (0..count).map(|i| vec![i as u8 + 1; 10 + i]).collect()
}

/// The bytes the reader says belong to each sample are those written.
fn check(file: &[u8], wanted: &[Vec<u8>], got: &[app::video::mp4::Sample]) {
    assert_eq!(got.len(), wanted.len());
    for (sample, bytes) in got.iter().zip(wanted) {
        assert_eq!(
            &file[sample.offset..sample.offset + sample.size],
            &bytes[..]
        );
    }
}

#[test]
fn a_whole_film() {
    let file = film(12, 20);
    let movie = parse(&file).unwrap();
    assert_eq!((movie.video.width, movie.video.height), (64, 36));
    assert_eq!(movie.video.samples.len(), 12);
    for (i, sample) in movie.video.samples.iter().enumerate() {
        assert!((sample.time - i as f64 / 24.0).abs() < 1e-9);
        assert!((sample.duration - 1.0 / 24.0).abs() < 1e-9);
        let bytes = &file[sample.offset..sample.offset + sample.size];
        assert_eq!(bytes, FRAME);
        assert_eq!(decode_splash(bytes).unwrap().width, 64);
    }
    let sound = movie.sound.unwrap();
    assert_eq!((sound.rate, sound.channels, sound.start), (48_000, 2, 0.0));
    check(&file, &mp3_frames(1000, 20), &sound.samples);
    assert!((movie.duration - 0.5).abs() < 1e-9);
}

#[test]
fn chunks_of_changing_length_and_offsets_of_eight_bytes() {
    let wanted = samples(11);
    for (co64, large) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut track = Track::video(wanted.clone());
        track.chunks = vec![3, 3, 1, 1, 1, 2];
        track.co64 = co64;
        let file = write(&[track], large);
        let movie = parse(&file).unwrap();
        check(&file, &wanted, &movie.video.samples);
        assert_eq!(movie.sound, None);
    }
}

#[test]
fn one_size_for_all_and_runs_of_durations() {
    let wanted = vec![vec![7; 40]; 5];
    let mut track = Track::video(wanted.clone());
    track.one_size = true;
    track.durations = vec![512, 512, 1024, 1024, 256];
    let file = write(&[track], false);
    let movie = parse(&file).unwrap();
    check(&file, &wanted, &movie.video.samples);
    let times: Vec<f64> = movie.video.samples.iter().map(|s| s.time).collect();
    let ticks = [0.0, 512.0, 1024.0, 2048.0, 3072.0];
    assert_eq!(times, ticks.map(|t| t / 12_288.0));
}

fn refusal(tracks: &[Track]) -> Mp4Error {
    parse(&write(tracks, false)).unwrap_err()
}

#[test]
fn other_codecs_are_refused_with_the_way_out() {
    let mut video = Track::video(samples(2));
    video.entry = picture_entry(b"avc1", 64, 36, &[]);
    let error = refusal(std::slice::from_ref(&video));
    assert_eq!(error, Mp4Error::VideoCodec("H.264 (avc1)".into()));
    let message = error.to_string();
    assert!(message.contains("H.264") && message.contains(FFMPEG_COMMAND));

    video.entry = picture_entry(b"mp4v", 64, 36, &esds(0x20));
    assert!(matches!(refusal(&[video]), Mp4Error::VideoCodec(_)));

    // `jpeg` needs no `esds`.
    let mut plain = Track::video(samples(2));
    plain.entry = picture_entry(b"jpeg", 64, 36, &[]);
    assert!(parse(&write(&[plain], false)).is_ok());

    let mut sound = Track::sound(samples(2));
    sound.entry = sound_entry(b"mp4a", 48_000, 2, &esds(0x40));
    let error = refusal(&[Track::video(samples(2)), sound.clone()]);
    assert_eq!(error, Mp4Error::SoundCodec("AAC (mp4a)".into()));
    sound.entry = sound_entry(b".mp3", 48_000, 2, &[]);
    assert!(parse(&write(&[Track::video(samples(2)), sound], false)).is_ok());
}

#[test]
fn other_shapes_are_refused() {
    let video = Track::video(samples(2));
    let sound = Track::sound(samples(2));
    assert_eq!(refusal(&[]), Mp4Error::NoVideo);
    assert_eq!(refusal(std::slice::from_ref(&sound)), Mp4Error::NoVideo);
    assert_eq!(
        refusal(&[video.clone(), video.clone()]),
        Mp4Error::TwoTracks("video")
    );
    assert_eq!(
        refusal(&[video.clone(), sound.clone(), sound]),
        Mp4Error::TwoTracks("sound")
    );
    let mut fragmented = write(std::slice::from_ref(&video), false);
    fragmented.extend(mp4_box(b"moof", &[]));
    assert_eq!(parse(&fragmented), Err(Mp4Error::Fragmented));
    assert!(matches!(parse(b""), Err(Mp4Error::Damaged(_))));
    assert!(matches!(
        parse(b"this is not a film at all"),
        Err(Mp4Error::Damaged(_))
    ));
}

#[test]
fn only_a_plain_edit_list_is_read() {
    let with = |edits| {
        let mut sound = Track::sound(samples(3));
        sound.edits = Some(edits);
        parse(&write(&[Track::video(samples(2)), sound], false))
    };
    let normal = 0x0001_0000;
    let movie = with(vec![(100, 1105, normal)]).unwrap();
    let sound = movie.sound.unwrap();
    assert!((sound.start - 1105.0 / 48_000.0).abs() < 1e-12);
    assert!((sound.samples[0].time + sound.start).abs() < 1e-12);
    for bad in [
        vec![(100, -1, normal)],
        vec![(100, 48_000, normal)],
        vec![(100, 0, normal / 2)],
        vec![(100, -1, normal), (100, 0, normal)],
    ] {
        assert_eq!(with(bad), Err(Mp4Error::EditList));
    }
}

#[test]
fn tables_that_lie_are_refused() {
    let file = write(&[Track::video(samples(3))], false);
    let at = |name: &[u8]| file.windows(4).position(|w| w == name).unwrap() + 4;
    let broken = |place: usize, value: u32| {
        let mut copy = file.clone();
        copy[place..place + 4].copy_from_slice(&value.to_be_bytes());
        parse(&copy)
    };
    // An offset past the end, absurd counts and a sample too large.
    for (place, value) in [
        (at(b"stco") + 8, 1_000_000),
        (at(b"stco") + 4, u32::MAX),
        (at(b"stsz") + 8, u32::MAX),
        (at(b"stsz") + 12, u32::MAX),
        (at(b"stts") + 4, u32::MAX),
        (at(b"stts") + 8, u32::MAX),
        (at(b"stsc") + 4, u32::MAX),
    ] {
        assert!(
            matches!(broken(place, value), Err(Mp4Error::Damaged(_))),
            "{place} {value}"
        );
    }
}

#[test]
fn sc_009_a_file_cut_anywhere_never_panics() {
    let file = film(3, 4);
    for length in 0..file.len() {
        assert!(parse(&file[..length]).is_err(), "cut at {length}");
    }
    // Nor does a file with any one byte spoilt.
    for place in 0..file.len() {
        let mut spoilt = file.clone();
        spoilt[place] ^= 0xFF;
        let _ = parse(&spoilt);
    }
}

#[test]
fn the_film_of_the_game_is_read_and_every_frame_decodes() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/video/intro.mp4");
    let Ok(file) = std::fs::read(path) else {
        eprintln!("no film at {path}: skipped");
        return;
    };
    let movie = parse(&file).unwrap();
    assert_eq!((movie.video.width, movie.video.height), (960, 540));
    assert!((9.0..12.0).contains(&movie.duration), "{}", movie.duration);
    let frames = movie.video.samples.len() as f64;
    assert!((frames / movie.duration - 24.0).abs() < 0.5);
    for sample in &movie.video.samples {
        let bytes = &file[sample.offset..sample.offset + sample.size];
        let picture = decode_splash(bytes).unwrap();
        assert_eq!((picture.width, picture.height), (960, 540));
    }
    let sound = movie.sound.unwrap();
    assert_eq!((sound.rate, sound.channels), (48_000, 2));
    assert!(sound.start > 0.0 && sound.start < 0.05);
}
