//! Plots for the handout, drawn from the functions the game really uses.
//!
//! `cargo run --release -p app --example curves` writes SVG files into
//! the `images/` folders of Modules 4 and 5.

use std::fmt::Write;

use game_core::breaking::{
    break_up_glow, break_up_shake, creak_range, glow_for, shake_for, LAST_SECONDS,
};
use game_core::countdown::margin;
use game_core::viewmodel::{pose, Pose};
use game_core::{Game, MazeSize, DESTRUCTION_SECONDS};

const FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../modules/004-countdown/images"
);
const GUN_FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../modules/005-ray-gun/images"
);
const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 320.0;
/// Room around the plot for the numbers and the legend.
const LEFT: f32 = 56.0;
const RIGHT: f32 = 16.0;
const TOP: f32 = 36.0;
const BOTTOM: f32 = 44.0;
const COLOURS: [&str; 3] = ["#1f5fa8", "#c4461c", "#3a7d44"];

struct Plot {
    name: &'static str,
    x_label: &'static str,
    x: (f32, f32),
    y: (f32, f32),
    x_marks: Vec<f32>,
    y_marks: Vec<f32>,
    lines: Vec<(&'static str, Vec<(f32, f32)>)>,
}

impl Plot {
    fn place(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let across = (x - self.x.0) / (self.x.1 - self.x.0);
        let up = (y - self.y.0) / (self.y.1 - self.y.0);
        (
            LEFT + across * (WIDTH - LEFT - RIGHT),
            HEIGHT - BOTTOM - up * (HEIGHT - TOP - BOTTOM),
        )
    }

    fn svg(&self) -> String {
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" \
             font-family=\"DejaVu Sans, sans-serif\" font-size=\"12\">\n"
        );
        let line = |out: &mut String, a: (f32, f32), b: (f32, f32)| {
            let _ = writeln!(
                out,
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#ddd\"/>",
                a.0, a.1, b.0, b.1
            );
        };
        let text = |out: &mut String, (x, y): (f32, f32), anchor: &str, words: &str| {
            let _ = writeln!(
                out,
                "<text x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\">{words}</text>"
            );
        };
        for &mark in &self.x_marks {
            let (x, bottom) = self.place((mark, self.y.0));
            line(&mut out, (x, bottom), (x, TOP));
            text(&mut out, (x, bottom + 16.0), "middle", &mark.to_string());
        }
        for &mark in &self.y_marks {
            let (left, y) = self.place((self.x.0, mark));
            line(&mut out, (left, y), (WIDTH - RIGHT, y));
            text(&mut out, (left - 6.0, y + 4.0), "end", &mark.to_string());
        }
        text(
            &mut out,
            ((LEFT + WIDTH - RIGHT) / 2.0, HEIGHT - 8.0),
            "middle",
            self.x_label,
        );
        for (i, (name, points)) in self.lines.iter().enumerate() {
            let colour = COLOURS[i % COLOURS.len()];
            let path: Vec<String> = points
                .iter()
                .map(|&p| {
                    let (x, y) = self.place(p);
                    format!("{x:.1},{y:.1}")
                })
                .collect();
            let _ = writeln!(
                out,
                "<polyline fill=\"none\" stroke=\"{colour}\" stroke-width=\"2\" points=\"{}\"/>",
                path.join(" ")
            );
            let x = LEFT + i as f32 * 190.0;
            let _ = writeln!(
                out,
                "<rect x=\"{x}\" y=\"12\" width=\"16\" height=\"4\" fill=\"{colour}\"/>"
            );
            text(&mut out, (x + 22.0, 18.0), "start", name);
        }
        out.push_str("</svg>\n");
        out
    }

    fn write(&self, folder: &str) -> std::io::Result<()> {
        let path = format!("{folder}/{}.svg", self.name);
        std::fs::write(&path, self.svg())?;
        println!("{path}");
        Ok(())
    }
}

/// Shortest, mean and longest countdown of 300 mazes, for each size.
fn countdowns() -> Plot {
    let mut lines = vec![
        ("menor", Vec::new()),
        ("média", Vec::new()),
        ("maior", Vec::new()),
    ];
    for tiles in (5..=101).step_by(4) {
        let Ok(size) = MazeSize::new(tiles) else {
            continue;
        };
        let seconds: Vec<u32> = (0..300)
            .map(|seed| Game::new(seed, size).total_seconds())
            .collect();
        let x = tiles as f32;
        let minutes = |s: u32| s as f32 / 60.0;
        lines[0]
            .1
            .push((x, minutes(seconds.iter().copied().min().unwrap_or(0))));
        let mean = seconds.iter().sum::<u32>() / seconds.len() as u32;
        lines[1].1.push((x, minutes(mean)));
        lines[2]
            .1
            .push((x, minutes(seconds.iter().copied().max().unwrap_or(0))));
    }
    Plot {
        name: "countdown",
        x_label: "lado do labirinto (blocos) — tempo em minutos",
        x: (5.0, 101.0),
        y: (0.0, 70.0),
        x_marks: vec![5.0, 21.0, 41.0, 61.0, 81.0, 101.0],
        y_marks: vec![0.0, 15.0, 30.0, 45.0, 60.0],
        lines,
    }
}

fn margins() -> Plot {
    let points = (5..=101)
        .step_by(2)
        .filter_map(|tiles| MazeSize::new(tiles).ok())
        .map(|size| (size.tiles() as f32, margin(size)))
        .collect();
    Plot {
        name: "margin",
        x_label: "lado do labirinto (blocos)",
        x: (5.0, 101.0),
        y: (0.0, 3.5),
        x_marks: vec![5.0, 21.0, 41.0, 61.0, 81.0, 101.0],
        y_marks: vec![0.0, 1.0, 2.0, 3.0],
        lines: vec![("margem", points)],
    }
}

/// The last minute and the break-up, with the time before the end negative.
fn shake_and_glow() -> Plot {
    let before = |curve: fn(f32) -> f32| {
        (0..=240).map(move |i| {
            let left = LAST_SECONDS + 5.0 - i as f32 * (LAST_SECONDS + 5.0) / 240.0;
            (-left, curve(left))
        })
    };
    let after = |curve: fn(f32) -> f32| {
        (0..=40).map(move |i| {
            let t = i as f32 * DESTRUCTION_SECONDS / 40.0;
            (t, curve(t))
        })
    };
    Plot {
        name: "shake-glow",
        x_label: "segundos em relação ao fim da contagem",
        x: (-65.0, 4.0),
        y: (0.0, 1.05),
        x_marks: vec![-60.0, -45.0, -30.0, -15.0, 0.0],
        y_marks: vec![0.0, 0.35, 0.45, 1.0],
        lines: vec![
            (
                "tremor",
                before(shake_for).chain(after(break_up_shake)).collect(),
            ),
            (
                "brilho de calor",
                before(glow_for).chain(after(break_up_glow)).collect(),
            ),
        ],
    }
}

fn creaks() -> Plot {
    let line = |pick: fn((f32, f32)) -> f32| {
        (0..=130)
            .map(|i| {
                let left = 65.0 - i as f32 * 0.5;
                (-left, pick(creak_range(left)))
            })
            .collect()
    };
    Plot {
        name: "creaks",
        x_label: "segundos em relação ao fim da contagem",
        x: (-65.0, 0.0),
        y: (0.0, 22.0),
        x_marks: vec![-60.0, -45.0, -30.0, -15.0, 0.0],
        y_marks: vec![0.0, 2.0, 6.0, 10.0, 20.0],
        lines: vec![
            ("espera mínima (s)", line(|r| r.0)),
            ("espera máxima (s)", line(|r| r.1)),
        ],
    }
}

/// The hand over two metres of walking, in millimetres.
fn bob() -> Plot {
    let line = |pick: fn(Pose) -> f32| {
        (0..=200)
            .map(|i| {
                let metres = i as f32 / 200.0 * 3.0;
                (metres, pick(pose(0, metres, None)) * 1000.0)
            })
            .collect()
    };
    Plot {
        name: "bob",
        x_label: "metros andados (um passo a cada 1,5 m) — deslocamento em milímetros",
        x: (0.0, 3.0),
        y: (-14.0, 14.0),
        x_marks: vec![0.0, 0.75, 1.5, 2.25, 3.0],
        y_marks: vec![-12.0, -6.0, 0.0, 6.0, 12.0],
        lines: vec![
            ("para o lado", line(|p| p.offset.x)),
            ("para cima", line(|p| p.offset.y)),
        ],
    }
}

/// The kick of one shot, tick by tick.
fn recoil() -> Plot {
    let line = |pick: fn(Pose) -> f32| {
        (0..=12)
            .map(|tick| (tick as f32, pick(pose(0, 0.0, Some(tick)))))
            .collect()
    };
    Plot {
        name: "recoil",
        x_label: "ticks depois do disparo (60 por segundo)",
        x: (0.0, 12.0),
        y: (-0.08, 0.24),
        x_marks: vec![0.0, 3.0, 6.0, 9.0, 12.0],
        y_marks: vec![-0.06, 0.0, 0.1, 0.2],
        lines: vec![
            ("para trás (m)", line(|p| p.offset.z)),
            ("bico para cima (rad)", line(|p| p.pitch)),
        ],
    }
}

fn main() -> std::io::Result<()> {
    std::fs::create_dir_all(FOLDER)?;
    for plot in [countdowns(), margins(), shake_and_glow(), creaks()] {
        plot.write(FOLDER)?;
    }
    std::fs::create_dir_all(GUN_FOLDER)?;
    for plot in [bob(), recoil()] {
        plot.write(GUN_FOLDER)?;
    }
    Ok(())
}
