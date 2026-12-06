//! The mixer, listened to with numbers.

mod common;

use std::sync::Arc;

use app::audio::decode::decode_mp3;
use app::audio::mixer::{channel_value, limit, Mixer, MusicSlot, VOICES};
use app::audio::Listener;
use common::*;
use game_core::{Breathing, Buzz, Crawl, DeathCause, GameState, SoundKind, Vec2};

/// A click would be a larger jump than this.
const CLICK: f32 = 0.05;

fn step() -> SoundKind {
    SoundKind::Footstep { left: true }
}

fn spark() -> SoundKind {
    SoundKind::Spark { seconds: 0.4 }
}

/// A spark heard by a listener at the origin facing east.
fn spark_at(position: Vec2, walls: u32) -> Vec<[f32; 2]> {
    let mut mixer = mixer();
    play(&mut mixer, spark(), Some(position), walls);
    render(&mut mixer, 0.5)
}

#[test]
fn silence_in_silence_out() {
    let mut mixer = mixer();
    assert_eq!(peak(&render(&mut mixer, 1.0)), 0.0);
    send(&mut mixer, quiet());
    assert_eq!(peak(&render(&mut mixer, 1.0)), 0.0);
}

#[test]
fn many_loud_voices_never_leave_the_range() {
    let mut mixer = mixer();
    for i in 0..64 {
        mixer.play_tone(100.0 + i as f32, 1.0, 0.5, None, 0);
    }
    assert_eq!(mixer.active_voices(), VOICES);
    let sound = render(&mut mixer, 0.5);
    assert!(peak(&sound) <= 1.0);
    assert!(peak(&sound) > 0.99);
    assert_eq!(limit(0.5), 0.5);
    assert!(limit(100.0) <= 1.0 && limit(-100.0) >= -1.0);
    assert!(limit(0.81) > limit(0.8));
}

#[test]
fn a_new_sound_takes_the_place_of_the_quietest() {
    let mut mixer = mixer();
    for i in 0..VOICES {
        let amplitude = if i == 7 { 0.01 } else { 0.2 };
        mixer.play_tone(100.0, amplitude, 2.0, None, 0);
    }
    let quietest = |m: &Mixer| m.voice_loudness().into_iter().fold(f32::MAX, f32::min);
    let before = quietest(&mixer);
    mixer.play_tone(100.0, 0.5, 2.0, None, 0);
    assert_eq!(mixer.active_voices(), VOICES);
    assert!(quietest(&mixer) > 10.0 * before);
}

#[test]
fn starting_stopping_and_stealing_do_not_click() {
    let mut mixer = mixer();
    mixer.play_tone(100.0, 0.3, 1.0, None, 0);
    let mut sound = render(&mut mixer, 0.2525);
    let mut next = quiet();
    next.run = 1;
    send(&mut mixer, next);
    sound.extend(render(&mut mixer, 0.1));
    assert_eq!(mixer.active_voices(), 0);
    assert!(largest_step(&sound) < CLICK, "{}", largest_step(&sound));

    for _ in 0..VOICES {
        mixer.play_tone(100.0, 0.02, 1.0, None, 0);
    }
    let mut sound = render(&mut mixer, 0.2525);
    mixer.play_tone(100.0, 0.3, 0.2, None, 0);
    sound.extend(render(&mut mixer, 0.4));
    assert!(largest_step(&sound) < CLICK, "{}", largest_step(&sound));
}

#[test]
fn the_channels_of_the_device() {
    let frame = [0.5, -0.25];
    assert_eq!(channel_value(frame, 0, 1), 0.125);
    assert_eq!(channel_value(frame, 0, 2), 0.5);
    assert_eq!(channel_value(frame, 1, 2), -0.25);
    assert_eq!(channel_value(frame, 1, 6), -0.25);
    assert_eq!(channel_value(frame, 4, 6), 0.0);
}

#[test]
fn another_device_rate_keeps_the_pitch_and_length() {
    for rate in [44_100u32, 96_000] {
        let mut mixer = Mixer::new(rate, MusicSlot::default());
        mixer.play_tone(100.0, 0.3, 1.0, None, 0);
        let mut out = vec![[0.0; 2]; rate as usize + 100];
        mixer.render(&mut out);
        let crossings = out
            .windows(2)
            .filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0)
            .count();
        assert!((99..=101).contains(&crossings), "{crossings}");
        assert_eq!(mixer.active_voices(), 0);
    }
}

#[test]
fn footsteps_differ_and_end_in_silence() {
    let one = |variation| {
        let mut mixer = mixer();
        mixer.command(app::audio::Command::Play(game_core::SoundEvent {
            kind: step(),
            position: None,
            walls: 0,
            variation,
        }));
        let sound = render(&mut mixer, 0.4);
        assert_eq!(mixer.active_voices(), 0);
        sound
    };
    let (a, b) = (one(1), one(999));
    assert_ne!(a, b);
    assert_eq!(peak(&a[RATE as usize / 4..]), 0.0);
    // The left boot sounds a little to the left.
    assert!(rms(&ear(&a, 0)) > rms(&ear(&a, 1)));
}

#[test]
fn the_hum_never_stops_and_hardly_changes_while_playing() {
    let mut mixer = mixer();
    let mut frame = quiet();
    frame.ambience.hum = 1.0;
    send(&mut mixer, frame);
    render(&mut mixer, 0.5);
    let levels: Vec<f32> = (0..30)
        .map(|_| db(rms(&both(&render(&mut mixer, 1.0)))))
        .collect();
    let low = levels.iter().copied().fold(f32::MAX, f32::min);
    let high = levels.iter().copied().fold(f32::MIN, f32::max);
    assert!(low > -34.0 && high < -18.0, "{low} {high}");
    assert!(high - low < 5.0, "{low} {high}");
}

fn buzzing(level: f32) -> Vec<f32> {
    let mut mixer = mixer();
    let mut frame = quiet();
    frame.ambience.buzz[0] = Some(Buzz {
        lamp: 3,
        position: Vec2::new(2.0, 0.0),
        level,
        walls: 0,
    });
    send(&mut mixer, frame);
    render(&mut mixer, 0.1);
    both(&render(&mut mixer, 0.5))
}

#[test]
fn the_buzz_follows_the_light_of_its_lamp() {
    assert!(rms(&buzzing(0.0)) < 1e-6);
    let (weak, strong) = (rms(&buzzing(0.4)), rms(&buzzing(1.0)));
    assert!((strong / weak - 2.5).abs() < 0.1, "{weak} {strong}");
}

#[test]
fn a_source_to_the_left_is_heard_on_the_left() {
    let sound = spark_at(Vec2::new(0.0, -3.0), 0);
    assert!(db(rms(&ear(&sound, 0))) - db(rms(&ear(&sound, 1))) > 10.0);
    let ahead = spark_at(Vec2::new(3.0, 0.0), 0);
    assert!((db(rms(&ear(&ahead, 0))) - db(rms(&ear(&ahead, 1)))).abs() < 0.5);
}

#[test]
fn turning_the_head_moves_the_sound() {
    let mut mixer = mixer();
    let mut frame = quiet();
    mixer.play_tone(300.0, 0.5, 2.0, Some(Vec2::new(3.0, 0.0)), 0);
    render(&mut mixer, 0.1);
    // Facing south, the east is on the left.
    frame.listener = Listener {
        position: Vec2::ZERO,
        heading: Vec2::Y,
    };
    send(&mut mixer, frame);
    render(&mut mixer, 0.1);
    let sound = render(&mut mixer, 0.2);
    assert!(rms(&ear(&sound, 0)) > 100.0 * rms(&ear(&sound, 1)));
}

#[test]
fn farther_is_quieter_and_out_of_range_uses_no_voice() {
    let mut previous = f32::MAX;
    for metres in [2.0, 5.0, 10.0, 20.0] {
        let level = rms(&both(&spark_at(Vec2::new(metres, 0.0), 0)));
        assert!(level < previous && level > 0.0, "{metres} m: {level}");
        previous = level;
    }
    let mut mixer = mixer();
    play(&mut mixer, spark(), Some(Vec2::new(25.0, 0.0)), 0);
    assert_eq!(mixer.active_voices(), 0);
    assert_eq!(peak(&render(&mut mixer, 0.5)), 0.0);
}

#[test]
fn walls_make_a_sound_quieter_and_duller() {
    let at = Vec2::new(4.0, 0.0);
    let heard: Vec<Vec<f32>> = (0..3).map(|walls| ear(&spark_at(at, walls), 0)).collect();
    for (walls, sound) in heard.iter().enumerate() {
        println!(
            "{walls} walls: {:.1} dB, brightness {:.3}",
            db(rms(sound)),
            brightness(sound)
        );
    }
    for pair in heard.windows(2) {
        assert!(rms(&pair[1]) < 0.7 * rms(&pair[0]));
        assert!(brightness(&pair[1]) < 0.9 * brightness(&pair[0]));
    }
}

fn effect_db(kind: SoundKind, position: Option<Vec2>) -> f32 {
    let mut mixer = mixer();
    play(&mut mixer, kind, position, 0);
    let sound = render(&mut mixer, 1.5);
    // The louder ear.
    active_db(&ear(&sound, 0)).max(active_db(&ear(&sound, 1)))
}

// snippet: music-level-test
#[test]
fn the_music_stays_well_below_the_effects() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/music/station-x.mp3"
    );
    let track = decode_mp3(std::fs::read(path).unwrap()).unwrap();
    let seconds = track.frames() as f32 / RATE as f32;
    let slot = MusicSlot::default();
    slot.set(Some(track)).unwrap();
    let mut mixer = Mixer::new(RATE, Arc::clone(&slot));
    render(&mut mixer, 1.0);
    let music = db(rms(&both(&render(&mut mixer, seconds))));

    let footstep = effect_db(step(), None);
    let crackle = effect_db(spark(), Some(Vec2::new(2.0, 0.0)));
    println!("music {music:.1} dB, footstep {footstep:.1} dB, spark {crackle:.1} dB");
    let margin = (footstep - music).min(crackle - music);
    assert!((10.0..15.0).contains(&margin), "margin {margin} dB");
}
// end snippet: music-level-test

#[test]
fn the_farthest_scratch_is_quiet_but_can_be_heard() {
    let far = effect_db(SoundKind::Scratch, None);
    let footstep = effect_db(step(), None);
    let mut mixer = mixer();
    play(
        &mut mixer,
        SoundKind::Scratch,
        Some(Vec2::new(20.0, 0.0)),
        5,
    );
    let sound = both(&render(&mut mixer, 2.0));
    let level = active_db(&sound);
    println!("far scratch {level:.1} dB, footstep {footstep:.1} dB, unplaced {far:.1} dB");
    assert!(level > -45.0 && level < footstep - 10.0, "{level}");
    // The nearest it can be: 8 m and one wall.
    let mut mixer = common::mixer();
    play(&mut mixer, SoundKind::Scratch, Some(Vec2::new(8.0, 0.0)), 1);
    let near = active_db(&both(&render(&mut mixer, 2.0)));
    println!("near scratch {near:.1} dB");
    assert!(near < footstep && near > level);
}

#[test]
fn creaks_sound_and_stop_by_themselves() {
    let mut mixer = mixer();
    play(&mut mixer, SoundKind::Creak, Some(Vec2::new(3.0, 0.0)), 0);
    let sound = render(&mut mixer, 1.6);
    assert!(active_db(&both(&sound)) > -30.0);
    assert_eq!(mixer.active_voices(), 0);
    println!("creak {:.1} dB", active_db(&both(&sound)));
}

#[test]
fn breathing_follows_the_period_and_level_given() {
    let breathe = |period_seconds, level| {
        let mut mixer = mixer();
        let mut frame = quiet();
        frame.ambience.breathing = Breathing {
            period_seconds,
            level,
        };
        send(&mut mixer, frame);
        render(&mut mixer, 1.0);
        let mut restart = frame;
        restart.run = 1;
        send(&mut mixer, restart);
        ear(&render(&mut mixer, 9.0), 0)
    };
    let calm = breathe(4.5, 0.12);
    let fast = breathe(1.6, 0.35);
    assert!(rms(&fast) > 2.0 * rms(&calm));
    // The rest at the end of each breath is silent.
    let at = |x: &[f32], t: f32| {
        let i = (t * RATE as f32) as usize;
        rms(&x[i - 1000..i + 1000])
    };
    for (sound, period) in [(&calm, 4.5), (&fast, 1.6)] {
        assert!(at(sound, 0.2 * period) > 20.0 * at(sound, 0.97 * period));
        assert!(at(sound, 1.2 * period) > 20.0 * at(sound, 1.97 * period));
    }
    println!(
        "breathing calm {:.1} dB, fast {:.1} dB",
        db(rms(&calm)),
        db(rms(&fast))
    );
}

/// A running game with hum, a buzzing lamp and breathing.
fn lively() -> app::audio::SoundFrame {
    let mut frame = quiet();
    frame.ambience.hum = 1.0;
    frame.ambience.breathing = Breathing {
        period_seconds: 4.5,
        level: 0.12,
    };
    frame.ambience.buzz[0] = Some(Buzz {
        lamp: 1,
        position: Vec2::new(2.0, 0.0),
        level: 1.0,
        walls: 0,
    });
    frame
}

#[test]
fn after_escaping_everything_fades_away_within_a_second() {
    let mut mixer = mixer();
    send(&mut mixer, lively());
    play(&mut mixer, SoundKind::Creak, Some(Vec2::new(3.0, 0.0)), 0);
    render(&mut mixer, 0.5);
    let mut after = quiet();
    after.state = GameState::Escaped;
    send(&mut mixer, after);
    let fading = render(&mut mixer, 1.1);
    assert!(rms(&both(&fading[..4800])) > 0.01);
    assert_eq!(mixer.active_voices(), 0);
    assert!(peak(&render(&mut mixer, 3.0)) < 1e-4);
}

#[test]
fn the_roar_grows_and_black_cuts_everything_but_the_music() {
    let mut mixer = mixer();
    send(&mut mixer, lively());
    render(&mut mixer, 0.5);
    let mut breaking = quiet();
    breaking.state = GameState::Destroyed;
    breaking.ambience.hum = 1.0;
    let mut previous = 0.0;
    for tenth in 1..=3 {
        breaking.ambience.roar = (tenth as f32 / 3.2).powi(2);
        send(&mut mixer, breaking);
        let level = rms(&both(&render(&mut mixer, 1.0)));
        assert!(level > previous);
        previous = level;
    }
    breaking.ambience = Default::default();
    send(&mut mixer, breaking);
    render(&mut mixer, 0.1);
    assert!(peak(&render(&mut mixer, 1.0)) < 1e-4);
}

#[test]
fn the_cuts_of_the_lasting_sounds_do_not_click() {
    // The hum is smooth, so any jump would show.
    for state in [GameState::Escaped, GameState::Destroyed, GameState::GaveUp] {
        let mut mixer = mixer();
        let mut frame = quiet();
        frame.ambience.hum = 1.0;
        send(&mut mixer, frame);
        let mut sound = render(&mut mixer, 0.505);
        frame.state = state;
        frame.ambience.hum = 0.0;
        send(&mut mixer, frame);
        sound.extend(render(&mut mixer, 1.2));
        assert!(largest_step(&sound) < CLICK, "{}", largest_step(&sound));
        assert!(peak(&sound[sound.len() - 100..]) < 1e-6);
    }
}

#[test]
fn a_new_run_brings_the_hum_back() {
    let mut mixer = mixer();
    send(&mut mixer, lively());
    render(&mut mixer, 0.5);
    let mut over = quiet();
    over.state = GameState::Escaped;
    send(&mut mixer, over);
    render(&mut mixer, 1.5);
    let mut again = lively();
    again.run = 1;
    send(&mut mixer, again);
    render(&mut mixer, 0.2);
    assert!(rms(&both(&render(&mut mixer, 1.0))) > 0.02);
}

#[test]
fn giving_up_sounds_like_escaping() {
    let mut mixer = mixer();
    send(&mut mixer, lively());
    play(&mut mixer, SoundKind::Creak, Some(Vec2::new(3.0, 0.0)), 0);
    render(&mut mixer, 0.5);
    let mut after = quiet();
    after.state = GameState::GaveUp;
    send(&mut mixer, after);
    render(&mut mixer, 1.1);
    assert_eq!(mixer.active_voices(), 0);
    assert!(peak(&render(&mut mixer, 3.0)) < 1e-4);
}

#[test]
fn the_menu_silences_the_run_and_the_sounds_wait_for_it() {
    let mut mixer = mixer();
    send(&mut mixer, lively());
    play(&mut mixer, SoundKind::Creak, Some(Vec2::new(3.0, 0.0)), 0);
    render(&mut mixer, 0.2);
    let mut menu = lively();
    menu.paused = true;
    send(&mut mixer, menu);
    render(&mut mixer, 0.11);
    // Ten seconds behind the menu: silent, and the creak has not moved on.
    assert!(peak(&render(&mut mixer, 10.0)) < 1e-6);
    assert_eq!(mixer.active_voices(), 1);
    send(&mut mixer, lively());
    assert!(rms(&both(&render(&mut mixer, 0.3))) > 0.01);
    assert_eq!(mixer.active_voices(), 1);
    render(&mut mixer, 2.0);
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
fn pausing_and_resuming_do_not_click() {
    let mut mixer = mixer();
    let mut frame = quiet();
    frame.ambience.hum = 1.0;
    send(&mut mixer, frame);
    let mut sound = render(&mut mixer, 0.505);
    for paused in [true, false, true, false] {
        frame.paused = paused;
        send(&mut mixer, frame);
        sound.extend(render(&mut mixer, 0.2307));
    }
    assert!(largest_step(&sound) < CLICK, "{}", largest_step(&sound));
}

#[test]
fn the_music_plays_on_behind_the_menu() {
    use app::audio::music::MusicTrack;
    let slot = app::audio::mixer::MusicSlot::default();
    slot.set(Some(MusicTrack {
        samples: vec![8000; 96_000],
        rate: RATE,
    }))
    .unwrap();
    let mut mixer = app::audio::mixer::Mixer::new(RATE, slot);
    let mut frame = quiet();
    frame.paused = true;
    send(&mut mixer, frame);
    render(&mut mixer, 1.0);
    assert!(rms(&both(&render(&mut mixer, 1.0))) > 0.01);
}

#[test]
fn a_new_run_after_a_paused_one_keeps_none_of_its_voices() {
    let mut mixer = mixer();
    send(&mut mixer, lively());
    play(&mut mixer, SoundKind::Creak, Some(Vec2::new(3.0, 0.0)), 0);
    render(&mut mixer, 0.2);
    let mut menu = lively();
    menu.paused = true;
    send(&mut mixer, menu);
    render(&mut mixer, 0.5);
    let mut again = lively();
    again.run = 1;
    send(&mut mixer, again);
    render(&mut mixer, 0.05);
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
fn each_gun_sound_is_heard_ends_and_stays_in_range() {
    for (kind, position) in [
        (SoundKind::Shot, None),
        (SoundKind::Impact, Some(Vec2::new(4.0, 0.0))),
        (SoundKind::DryClick, None),
        (SoundKind::PickUp, None),
    ] {
        let mut mixer = mixer();
        play(&mut mixer, kind, position, 0);
        let sound = render(&mut mixer, 0.6);
        assert!(peak(&sound) > 0.02, "{kind:?} is silent: {}", peak(&sound));
        assert!(peak(&sound) <= 1.0);
        assert_eq!(mixer.active_voices(), 0, "{kind:?} never ends");
        assert_eq!(peak(&render(&mut mixer, 0.2)), 0.0);
    }
}

#[test]
fn the_gun_sounds_from_the_right_hand_and_stops_for_the_menu() {
    let mut mixer = mixer();
    send(&mut mixer, quiet());
    play(&mut mixer, SoundKind::Shot, None, 0);
    let sound = render(&mut mixer, 0.05);
    let side = |i: usize| sound.iter().map(|s| s[i].abs()).sum::<f32>();
    assert!(side(1) > side(0) * 1.1);

    let mut paused = quiet();
    paused.paused = true;
    send(&mut mixer, paused);
    render(&mut mixer, 0.15);
    assert_eq!(peak(&render(&mut mixer, 0.05)), 0.0);
}

const BIOBOT_SOUNDS: [SoundKind; 7] = [
    SoundKind::Charge { seconds: 0.5 },
    SoundKind::Bolt,
    SoundKind::WormBurst,
    SoundKind::BiobotDeath,
    SoundKind::StickThrow,
    SoundKind::StickBounce,
    SoundKind::StickLight,
];

#[test]
fn each_biobot_and_stick_sound_is_heard_ends_and_stays_in_range() {
    for kind in BIOBOT_SOUNDS {
        let mut mixer = mixer();
        play(&mut mixer, kind, Some(Vec2::new(2.0, 0.0)), 0);
        let sound = render(&mut mixer, 1.5);
        assert!(peak(&sound) > 0.005, "{kind:?} is silent: {}", peak(&sound));
        assert!(peak(&sound) <= 1.0);
        assert_eq!(mixer.active_voices(), 0, "{kind:?} never ends");
        assert!(peak(&render(&mut mixer, 0.2)) < 1e-4, "{kind:?}");
    }
}

fn crawling(worm: bool, chasing: bool) -> app::audio::SoundFrame {
    let mut frame = quiet();
    let heard = Some(Crawl {
        id: 3,
        position: Vec2::new(2.0, 0.0),
        walls: 0,
        chasing,
    });
    if worm {
        frame.ambience.worms[0] = heard;
    } else {
        frame.ambience.blobs[0] = heard;
    }
    frame
}

#[test]
fn feet_and_hum_go_on_pause_with_the_run_and_stop_when_the_biobot_is_gone() {
    for (worm, chasing) in [(true, false), (true, true), (false, false), (false, true)] {
        let mut mixer = mixer();
        send(&mut mixer, crawling(worm, chasing));
        render(&mut mixer, 0.5);
        let heard = render(&mut mixer, 1.0);
        assert!(rms(&both(&heard)) > 0.001, "worm {worm} {chasing}");
        assert!(peak(&heard) <= 1.0);

        let mut menu = crawling(worm, chasing);
        menu.paused = true;
        send(&mut mixer, menu);
        render(&mut mixer, 0.2);
        assert!(peak(&render(&mut mixer, 0.5)) < 1e-6);
        send(&mut mixer, crawling(worm, chasing));
        render(&mut mixer, 0.2);
        assert!(rms(&both(&render(&mut mixer, 0.5))) > 0.001);

        send(&mut mixer, quiet());
        render(&mut mixer, 1.0);
        assert!(peak(&render(&mut mixer, 0.5)) < 1e-4);
    }
}

#[test]
fn dying_fades_the_world_to_the_ringing_and_then_to_silence() {
    let mut mixer = mixer();
    send(&mut mixer, lively());
    render(&mut mixer, 0.5);
    let mut dead = lively();
    dead.state = GameState::Died {
        cause: DeathCause::Worm,
    };
    send(&mut mixer, dead);
    play(&mut mixer, SoundKind::PlayerDeath, None, 0);
    let dying = render(&mut mixer, 2.5);
    assert!(rms(&both(&dying[..4800])) > 0.01);
    assert!(peak(&dying) <= 1.0);
    // The ringing outlasts the world, and then there is nothing.
    render(&mut mixer, 1.5);
    assert!(peak(&render(&mut mixer, 1.0)) < 1e-4);

    let mut again = lively();
    again.run = 1;
    send(&mut mixer, again);
    render(&mut mixer, 2.0);
    assert!(rms(&both(&render(&mut mixer, 0.5))) > 0.01);
}
