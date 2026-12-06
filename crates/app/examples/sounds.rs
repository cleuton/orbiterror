//! Renders every sound of the game through the real mixer, so that it can be
//! listened to and looked at without playing.
//!
//! `cargo run --release -p app --example sounds` writes WAV files into
//! `target/sounds/` and the waveform pictures of the Module 3 handout.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use app::audio::decode::decode;
use app::audio::mixer::{Mixer, MusicSlot};
use app::audio::music::{MusicPlayer, MusicTrack};
use app::audio::{Command, Listener, SoundFrame};
use game_core::{
    Ambience, Breathing, Buzz, Crawl, DeathCause, GameState, SoundEvent, SoundKind, Vec2,
};

const RATE: u32 = 48_000;
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn quiet() -> SoundFrame {
    SoundFrame {
        run: 0,
        listener: Listener::default(),
        ambience: Ambience::default(),
        state: GameState::Playing,
        music_on: true,
        paused: false,
        cutscene: false,
    }
}

fn play(mixer: &mut Mixer, kind: SoundKind, position: Option<Vec2>, walls: u32, variation: u32) {
    mixer.command(Command::Play(SoundEvent {
        kind,
        position,
        walls,
        variation,
    }));
}

fn render(mixer: &mut Mixer, seconds: f32) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; (seconds * RATE as f32) as usize];
    mixer.render(&mut out);
    out
}

/// One sound alone, from a fresh mixer.
fn alone(seconds: f32, setup: impl FnOnce(&mut Mixer)) -> Vec<[f32; 2]> {
    let mut mixer = Mixer::new(RATE, MusicSlot::default());
    setup(&mut mixer);
    render(&mut mixer, seconds)
}

fn ambient(seconds: f32, change: impl FnOnce(&mut Ambience)) -> Vec<[f32; 2]> {
    alone(seconds, |mixer| {
        let mut frame = quiet();
        change(&mut frame.ambience);
        mixer.command(Command::Frame(frame));
    })
}

/// What Module 6 added, each alone.
fn biobot_sounds(wav: &Path) -> io::Result<()> {
    let ahead = Some(Vec2::new(2.0, 0.0));
    let one = |kind, seconds| alone(seconds, |m| play(m, kind, ahead, 0, 7));
    let near = |chasing| {
        Some(Crawl {
            id: 1,
            position: Vec2::new(2.0, 0.0),
            walls: 0,
            chasing,
        })
    };
    let sounds = [
        ("charge", one(SoundKind::Charge { seconds: 0.5 }, 0.7)),
        ("bolt", one(SoundKind::Bolt, 0.6)),
        ("worm-burst", one(SoundKind::WormBurst, 1.2)),
        ("biobot-death", one(SoundKind::BiobotDeath, 0.8)),
        ("stick-throw", one(SoundKind::StickThrow, 0.5)),
        ("stick-bounce", one(SoundKind::StickBounce, 0.3)),
        ("stick-light", one(SoundKind::StickLight, 0.8)),
        ("worm-feet", ambient(2.0, |a| a.worms[0] = near(false))),
        ("worm-feet-chase", ambient(2.0, |a| a.worms[0] = near(true))),
        ("blob-hum", ambient(2.0, |a| a.blobs[0] = near(false))),
        ("blob-hum-chase", ambient(2.0, |a| a.blobs[0] = near(true))),
        (
            "death",
            alone(3.5, |m| {
                let mut frame = quiet();
                frame.ambience.hum = 1.0;
                frame.state = GameState::Died {
                    cause: DeathCause::Worm,
                };
                m.command(Command::Frame(frame));
                play(m, SoundKind::PlayerDeath, None, 0, 7);
            }),
        ),
    ];
    for (name, sound) in &sounds {
        write_wav(&wav.join(format!("{name}.wav")), sound)?;
        report(name, sound);
    }
    Ok(())
}

/// A WAV file is a 44 byte header and then the samples.
fn write_wav(path: &Path, sound: &[[f32; 2]]) -> io::Result<()> {
    let bytes = (sound.len() * 4) as u32;
    let mut file = Vec::with_capacity(44 + bytes as usize);
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes()); // plain samples
    file.extend(2u16.to_le_bytes()); // two channels
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 4).to_le_bytes()); // bytes a second
    file.extend(4u16.to_le_bytes()); // bytes a frame
    file.extend(16u16.to_le_bytes()); // bits a sample
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    for sample in sound.iter().flatten() {
        let value = (sample.clamp(-1.0, 1.0) * 32_767.0) as i16;
        file.extend(value.to_le_bytes());
    }
    fs::write(path, file)
}

/// A picture of the left channel: for each column, a stroke from the lowest to
/// the highest sample in it. The vertical scale makes the peak fill it.
fn waveform(path: &Path, samples: &[f32], title: &str) -> io::Result<()> {
    const WIDTH: usize = 640;
    const HEIGHT: f32 = 150.0;
    let peak = samples.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    let y = |v: f32| HEIGHT / 2.0 - v / peak * (HEIGHT / 2.0 - 16.0);
    let mut line = String::new();
    if samples.len() > 2 * WIDTH {
        for x in 0..WIDTH {
            let from = x * samples.len() / WIDTH;
            let to = (x + 1) * samples.len() / WIDTH;
            let column = &samples[from..to];
            let low = column.iter().copied().fold(f32::MAX, f32::min);
            let high = column.iter().copied().fold(f32::MIN, f32::max);
            let _ = write!(line, "M{x} {:.1}V{:.1}", y(low), y(high) - 0.5);
        }
    } else {
        for (i, &v) in samples.iter().enumerate() {
            let x = i as f32 * (WIDTH - 1) as f32 / (samples.len() - 1) as f32;
            let _ = write!(line, "{}{x:.1} {:.1}", if i == 0 { "M" } else { "L" }, y(v));
        }
    }
    let seconds = samples.len() as f32 / RATE as f32;
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{HEIGHT}\" \
         viewBox=\"0 0 {WIDTH} {HEIGHT}\">\
         <rect width=\"{WIDTH}\" height=\"{HEIGHT}\" fill=\"#f6f4f0\"/>\
         <path d=\"M0 {middle}H{WIDTH}\" stroke=\"#b8b2a8\"/>\
         <path d=\"{line}\" stroke=\"#8a3d1c\" fill=\"none\" stroke-width=\"1\"/>\
         <text x=\"6\" y=\"13\" font-family=\"DejaVu Sans\" font-size=\"11\">{title}</text>\
         <text x=\"{right}\" y=\"{bottom}\" font-family=\"DejaVu Sans\" font-size=\"11\" \
         text-anchor=\"end\">{time:.0} ms, pico {peak:.2}</text></svg>\n",
        middle = HEIGHT / 2.0,
        right = WIDTH - 6,
        bottom = HEIGHT - 4.0,
        time = seconds * 1000.0,
    );
    fs::write(path, svg)
}

fn left(sound: &[[f32; 2]]) -> Vec<f32> {
    sound.iter().map(|f| f[0]).collect()
}

fn report(name: &str, sound: &[[f32; 2]]) {
    let all: Vec<f32> = sound.iter().flatten().copied().collect();
    let peak = all.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let rms = (all.iter().map(|v| v * v).sum::<f32>() / all.len() as f32).sqrt();
    println!(
        "{name:14} peak {peak:.3}  rms {:6.1} dB",
        20.0 * rms.max(1e-9).log10()
    );
}

/// The track from just before the joint to just after it.
fn joint(track: &MusicTrack, samples: usize) -> Vec<f32> {
    let mut player = MusicPlayer::at((track.frames() - samples / 2) as f64);
    (0..samples)
        .map(|_| player.next(track, track.rate as f32, true)[0])
        .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(ROOT);
    let wav = root.join("target/sounds");
    let images = root.join("modules/003-station-sounds/images");
    fs::create_dir_all(&wav)?;
    fs::create_dir_all(&images)?;

    let ahead = Some(Vec2::new(2.0, 0.0));
    let sounds: [(&str, &str, Vec<[f32; 2]>); 8] = [
        (
            "footstep",
            "passo",
            alone(0.18, |m| {
                play(m, SoundKind::Footstep { left: true }, None, 0, 7)
            }),
        ),
        (
            "crackle",
            "faísca",
            alone(0.35, |m| {
                play(m, SoundKind::Spark { seconds: 0.3 }, ahead, 0, 7)
            }),
        ),
        (
            "creak",
            "rangido",
            alone(1.5, |m| play(m, SoundKind::Creak, ahead, 0, 7)),
        ),
        (
            "scratch",
            "arranhão",
            alone(1.6, |m| {
                play(m, SoundKind::Scratch, Some(Vec2::new(9.0, 3.0)), 2, 7)
            }),
        ),
        ("hum", "zumbido da estação", {
            let all = ambient(4.0, |a| a.hum = 1.0);
            all[all.len() / 2..].to_vec()
        }),
        (
            "buzz",
            "lâmpada falhando",
            ambient(0.5, |a| {
                a.buzz[0] = Some(Buzz {
                    lamp: 0,
                    position: Vec2::new(2.0, 0.0),
                    level: 1.0,
                    walls: 0,
                })
            }),
        ),
        (
            "breathing",
            "respiração (uma vez, calma)",
            ambient(4.5, |a| {
                a.breathing = Breathing {
                    period_seconds: 4.5,
                    level: 0.12,
                }
            }),
        ),
        (
            "roar",
            "rugido da destruição",
            ambient(2.0, |a| a.roar = 1.0),
        ),
    ];
    for (name, title, sound) in &sounds {
        write_wav(&wav.join(format!("{name}.wav")), sound)?;
        // The lasting low sounds are shown close up.
        let shown = match *name {
            "hum" => 4800,
            "buzz" => 2400,
            _ => sound.len(),
        };
        waveform(
            &images.join(format!("wave-{name}.svg")),
            &left(&sound[..shown]),
            title,
        )?;
        report(name, sound);
    }

    biobot_sounds(&wav)?;

    // Twenty seconds as a player might hear them.
    let bytes = fs::read(root.join("assets/music/station-x.mp3"))?;
    let track = decode(bytes.clone(), true)?;
    let slot = MusicSlot::default();
    let _ = slot.set(Some(track.clone()));
    let mut mixer = Mixer::new(RATE, slot);
    let mut scene = Vec::new();
    let mut frame = quiet();
    frame.ambience.hum = 1.0;
    frame.ambience.breathing = Breathing {
        period_seconds: 4.5,
        level: 0.12,
    };
    for half in 0..40u32 {
        mixer.command(Command::Frame(frame));
        if (8..24).contains(&half) {
            let left = half % 2 == 0;
            play(&mut mixer, SoundKind::Footstep { left }, None, 0, half);
        }
        match half {
            6 => play(
                &mut mixer,
                SoundKind::Creak,
                Some(Vec2::new(1.0, 4.0)),
                0,
                3,
            ),
            14 => play(
                &mut mixer,
                SoundKind::Spark { seconds: 0.4 },
                Some(Vec2::new(0.0, -3.0)),
                0,
                5,
            ),
            30 => play(
                &mut mixer,
                SoundKind::Scratch,
                Some(Vec2::new(10.0, 6.0)),
                2,
                9,
            ),
            _ => {}
        }
        scene.extend(render(&mut mixer, 0.5));
    }
    write_wav(&wav.join("scene.wav"), &scene)?;
    report("scene", &scene);

    // The joint of the loop, with and without the encoder's padding.
    let padded = decode(bytes, false)?;
    waveform(
        &images.join("joint-gapless.svg"),
        &joint(&track, 3000),
        "emenda sem o enchimento do codificador",
    )?;
    waveform(
        &images.join("joint-padded.svg"),
        &joint(&padded, 3000),
        "emenda com o enchimento: um buraco",
    )?;
    let around: Vec<[f32; 2]> = {
        let mut player = MusicPlayer::at((track.frames() - 3 * RATE as usize) as f64);
        (0..6 * RATE)
            .map(|_| player.next(&track, RATE as f32, true))
            .collect()
    };
    write_wav(&wav.join("loop-joint.wav"), &around)?;
    report("loop-joint", &around);

    let silent = |t: &MusicTrack| {
        (0..t.frames())
            .take_while(|&i| t.frame(i).iter().all(|v| v.abs() < 1e-4))
            .count()
    };
    println!(
        "track {} frames, padded {} frames, silent start {} and {}",
        track.frames(),
        padded.frames(),
        silent(&track),
        silent(&padded)
    );
    Ok(())
}
