//! Draws the screens of the game without a window, to look at them.
//!
//! `cargo run --release -p app --example screens` writes PPM pictures into
//! `target/screens/`. Without a graphics card it says so and stops.

use std::io::Write;
use std::path::Path;

use app::platform::{find_video, read_splash, read_video};
use app::splash::{decode_splash, Picture};
use app::video::mp4;
use game_core::biobots::{Blob, Kind, Leg, Surface, Worm};
use game_core::help::{self, HELP_COLUMNS, HELP_ROWS};
use game_core::text::page_counter;
use game_core::{
    gun_hud, hud, menu_text, stick_hud, text, BiobotId, DeathCause, Game, GameOptions, Input, Key,
    Lang, Maze, MazeSize, MenuInfo, Outcome, Rng, RunResult, Tile, TilePos, Vec2, TILE_SIZE,
};
use renderer::present::{Layer, Presenter};
use renderer::{Canvas, Gpu, Tracer, View};

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/screens");
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const VIEW: View = View {
    alpha: 1.0,
    dust: true,
};

struct Studio {
    gpu: Gpu,
    picture: Picture,
}

/// What lies under the overlay of one picture.
enum Under<'a> {
    Station(&'a Game),
    /// The same with the lantern switched off.
    Dark(&'a Game),
    Splash,
    /// A frame of the opening film, shown as the title picture is.
    Film(&'a Picture),
    Black,
}

impl Studio {
    fn save(&self, name: &str, window: (u32, u32), under: Under, overlay: Option<&Canvas>) {
        let gpu = &self.gpu;
        let p = match under {
            Under::Film(frame) => frame,
            _ => &self.picture,
        };
        let mut tracer = Tracer::new(gpu, 640, 360);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let layer = match under {
            Under::Station(game) | Under::Dark(game) => {
                let mut seen = game.clone();
                seen.player.lantern_on = matches!(under, Under::Station(_));
                tracer.set_maze(gpu, &game.maze);
                tracer.render(gpu, &mut encoder, &seen, &VIEW);
                Layer::Scene {
                    glow: game.breaking().glow,
                    death: game.death_look(),
                }
            }
            Under::Splash | Under::Film(_) => Layer::Splash,
            Under::Black => Layer::Black,
        };
        let mut presenter = Presenter::new(gpu, FORMAT, tracer.output());
        presenter.set_splash(gpu, p.width, p.height, &p.rgba);
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("screen"),
            size: wgpu::Extent3d {
                width: window.0,
                height: window.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        presenter.render(gpu, &mut encoder, &view, window, layer, overlay);
        gpu.queue.submit([encoder.finish()]);
        match gpu.read_rgba(&target) {
            Ok(rgba) => {
                if let Err(error) = write_ppm(name, window, &rgba) {
                    eprintln!("{name}: {error}");
                }
            }
            Err(error) => eprintln!("{name}: {error}"),
        }
    }
}

fn write_ppm(name: &str, (width, height): (u32, u32), rgba: &[u8]) -> std::io::Result<()> {
    let path = Path::new(FOLDER).join(format!("{name}.ppm"));
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path)?);
    write!(file, "P6\n{width} {height}\n255\n")?;
    for pixel in rgba.chunks(4) {
        file.write_all(&pixel[..3])?;
    }
    println!("{}", path.display());
    Ok(())
}

/// A station with `countdown` seconds on the clock, after `ticks` ticks.
fn station(countdown: u32, ticks: u32) -> Game {
    let mut game = Game::with_options(
        42,
        MazeSize::default(),
        GameOptions {
            countdown_seconds: Some(countdown),
            map_seed: 7,
            sound_seed: 9,
            effects_seed: 9,
            no_biobots: true,
            ..GameOptions::default()
        },
    );
    for _ in 0..ticks {
        game.tick(Input::default());
    }
    game
}

fn menu(paused: bool, lang: Lang) -> Canvas {
    let size = |tiles| MazeSize::new(tiles).unwrap_or_default();
    let mut canvas = Canvas::default();
    canvas.draw_menu(
        &menu_text(&MenuInfo {
            paused_size: paused.then(|| size(21)),
            next_size: size(if paused { 25 } else { 21 }),
            best: (!paused).then_some(8342),
            version: app::VERSION,
            lang,
        }),
        false,
    );
    canvas
}

fn with_hud(game: &Game) -> Canvas {
    let mut canvas = Canvas::default();
    canvas.draw_hud(&hud(game.remaining_ticks()));
    canvas
}

/// Everything the visor shows during a run.
fn with_visor(game: &Game) -> Canvas {
    let mut canvas = Canvas::default();
    canvas.draw_crosshair();
    canvas.draw_hud(&hud(game.remaining_ticks()));
    let gun = &game.arms().gun;
    canvas.draw_gun_hud(&gun_hud(
        gun.charges(),
        gun.empty_ticks(),
        game.refill_in_reach().is_some(),
    ));
    canvas.draw_stick_hud(&stick_hud(game.belt().left(), game.belt().empty_ticks()));
    canvas
}

/// Puts the player at a point of the floor plan, heading `yaw`.
fn place(game: &mut Game, position: Vec2, yaw: f32, pitch: f32) {
    game.player.position = position;
    game.previous_position = position;
    game.player.yaw = yaw;
    game.player.pitch = pitch;
}

fn middle(tile: TilePos) -> Vec2 {
    Vec2::new(tile.x as f32 + 0.5, tile.y as f32 + 0.5) * TILE_SIZE
}

/// Where the player starts, looking down the longer of the two ways.
fn at_start() -> Game {
    let mut game = station(300, 0);
    let open = |dx: i32, dy: i32| {
        (1..40)
            .take_while(|&i| game.maze.tile(1 + dx * i, 1 + dy * i) == Tile::Floor)
            .count()
    };
    let yaw = if open(1, 0) >= open(0, 1) {
        0.0
    } else {
        std::f32::consts::FRAC_PI_2
    };
    place(&mut game, middle(Maze::START), yaw, 0.0);
    game
}

fn wait(game: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        game.tick(Input::default());
    }
}

fn fire(game: &mut Game) {
    game.tick(Input {
        fire: true,
        ..Input::default()
    });
}

/// Stands `metres` in front of the first refill and looks at it, at a moment
/// when its light is `lit`.
fn before_refill(metres: f32, lit: bool) -> Game {
    let mut game = station(300, 0);
    while game.arms().refills.all()[0].lit(game.animation_tick()) != lit {
        wait(&mut game, 1);
    }
    let refill = game.arms().refills.all()[0];
    let (point, normal) = (refill.point(), refill.normal());
    let position = Vec2::new(point.x, point.z) + Vec2::new(normal.x, normal.z) * metres;
    place(&mut game, position, (-normal.z).atan2(-normal.x), -0.2);
    game
}

/// The pictures of the hand, the gun, its shots and the refills.
fn gun_pictures(studio: &Studio, wide: (u32, u32)) {
    let save = |name: &str, game: &Game| {
        studio.save(name, wide, Under::Station(game), Some(&with_visor(game)));
    };
    let game = at_start();
    save("gun-rest", &game);
    studio.save(
        "gun-dark",
        wide,
        Under::Dark(&game),
        Some(&with_visor(&game)),
    );

    // Pressed against the wall behind the start.
    let mut game = at_start();
    place(
        &mut game,
        Vec2::new(TILE_SIZE + 0.3, TILE_SIZE * 1.5),
        std::f32::consts::PI,
        0.0,
    );
    save("gun-wall", &game);

    // A shot along the corridor: the moment, and later.
    let mut game = at_start();
    game.player.pitch = -0.12;
    fire(&mut game);
    save("shot-0", &game);
    wait(&mut game, 5);
    save("shot-sparks", &game);
    wait(&mut game, 55);
    save("shot-1s", &game);
    wait(&mut game, 120);
    save("shot-3s", &game);

    // A shot at a near wall, off to one side.
    let mut game = at_start();
    game.player.yaw += 0.75;
    fire(&mut game);
    save("near-0", &game);
    wait(&mut game, 8);
    save("near-sparks", &game);
    wait(&mut game, 150);
    save("near-scorch", &game);
    studio.save("near-scorch-dark", wide, Under::Dark(&game), None);

    // Several marks, then the empty gun.
    let mut game = at_start();
    for i in 0..6 {
        game.player.yaw += if i == 3 { 0.35 } else { 0.12 };
        game.player.pitch = -0.25 + 0.09 * i as f32;
        fire(&mut game);
        wait(&mut game, 25);
    }
    wait(&mut game, 100);
    game.player.pitch = -0.1;
    fire(&mut game);
    save("empty", &game);

    save("refill-lit", &before_refill(1.1, true));
    save("refill-dark", &before_refill(1.1, false));
    studio.save(
        "refill-lantern-off",
        wide,
        Under::Dark(&before_refill(1.8, true)),
        None,
    );
    save("refill-near", &before_refill(0.8, true));
    let mut game = before_refill(1.1, true);
    fire(&mut game);
    wait(&mut game, 30);
    save("refill-hint", &game);
    game.tick(Input {
        pick_up: true,
        ..Input::default()
    });
    wait(&mut game, 120);
    let refill = game.arms().refills.all()[0];
    let back = refill.point() + refill.normal() * 1.8;
    let yaw = game.player.yaw;
    place(&mut game, Vec2::new(back.x, back.z), yaw, -0.15);
    save("refill-taken", &game);

    // The break-up, with the hand still in view.
    let game = station(1, 60 + 40);
    studio.save("gun-break-up", wide, Under::Station(&game), None);
}

/// The longest straight stretch of corridor: where it starts, the way it
/// goes, and how many tiles it has.
fn corridor(maze: &Maze) -> (TilePos, (i32, i32), i32) {
    let n = maze.size().tiles() as i32;
    let floor = |x: i32, y: i32| maze.tile(x, y) == Tile::Floor;
    let mut best = (Maze::START, (1, 0), 0);
    for y in 1..n - 1 {
        for x in 1..n - 1 {
            for (dx, dy) in [(1, 0), (0, 1)] {
                let long = (0..n)
                    .take_while(|&i| floor(x + dx * i, y + dy * i))
                    .count() as i32;
                if long > best.2 {
                    let tile = TilePos {
                        x: x as u32,
                        y: y as u32,
                    };
                    best = (tile, (dx, dy), long);
                }
            }
        }
    }
    best
}

/// The player at the end of a long corridor, with a way to name the tiles
/// ahead.
fn in_corridor() -> (Game, impl Fn(i32) -> TilePos) {
    let mut game = station(300, 0);
    let (first, (dx, dy), _) = corridor(&game.maze);
    let tile = move |i: i32| TilePos {
        x: (first.x as i32 + dx * i) as u32,
        y: (first.y as i32 + dy * i) as u32,
    };
    let yaw = (dy as f32).atan2(dx as f32);
    place(&mut game, middle(first), yaw, -0.2);
    (game, tile)
}

/// A worm `ahead` tiles away, coming this way on one surface.
fn with_worm(ahead: i32, surface: Surface) -> Game {
    let (mut game, tile) = in_corridor();
    let (from, to) = (tile(ahead + 1), tile(ahead));
    let mut worm = Worm::new(&game.maze, from, Rng::new(3));
    let leg = |from, to, start| Leg {
        from,
        to,
        surface,
        start,
        zigzag: 0.07,
    };
    worm.legs = [leg(from, to, 0.0), leg(tile(ahead + 2), from, -TILE_SIZE)];
    worm.walker.from = from;
    worm.walker.to = to;
    worm.walker.progress = 0.6;
    worm.walker.odometer = 0.6 * TILE_SIZE;
    worm.walker.previous_odometer = worm.walker.odometer;
    game.biobots_mut().worms.push(worm);
    game
}

fn with_blob(ahead: i32) -> Game {
    let (mut game, tile) = in_corridor();
    let blob = Blob::new(&game.maze, tile(ahead), Rng::new(5));
    game.biobots_mut().blobs.push(blob);
    game.player.pitch = 0.0;
    game
}

/// Steps to one side and turns back to the same spot, to see a worm along
/// its length.
fn from_the_side(game: &mut Game, metres: f32, distance: f32) {
    let ahead = game.player.heading();
    let side = Vec2::new(-ahead.y, ahead.x);
    let position = game.player.position + side * metres;
    let yaw = game.player.yaw - (metres / distance).atan();
    let pitch = game.player.pitch;
    place(game, position, yaw, pitch);
}

/// What Module 6 brought: the biobots, the sticks, the bolt and the death.
fn alien_pictures(studio: &Studio, wide: (u32, u32)) {
    let save = |name: &str, game: &Game| {
        studio.save(name, wide, Under::Station(game), Some(&with_visor(game)));
    };
    let dark = |name: &str, game: &Game| {
        studio.save(name, wide, Under::Dark(game), Some(&with_visor(game)));
    };
    for (name, surface, pitch) in [
        ("worm-floor", Surface::Floor, -0.38),
        ("worm-wall", Surface::Wall(0), -0.1),
        ("worm-ceiling", Surface::Ceiling, 0.25),
    ] {
        let mut game = with_worm(1, surface);
        // A wall on the side of this corridor.
        if matches!(surface, Surface::Wall(_)) {
            let (_, (dx, _), _) = corridor(&game.maze);
            game.biobots_mut().worms[0].legs[0].surface = Surface::Wall(usize::from(dx != 0));
            game.biobots_mut().worms[0].legs[1].surface = Surface::Wall(usize::from(dx != 0));
        }
        game.player.pitch = pitch;
        from_the_side(&mut game, 0.6, 2.2);
        save(name, &game);
        dark(&format!("{name}-dark"), &game);
    }
    let mut game = with_worm(0, Surface::Floor);
    game.player.pitch = -0.7;
    save("worm-near", &game);

    // A shot into a worm: the goo.
    let mut game = with_worm(1, Surface::Floor);
    game.player.pitch = -0.5;
    game.player.yaw += 0.02;
    fire(&mut game);
    wait(&mut game, 4);
    save("worm-shot", &game);

    // Both dead: a third of a second after the shot, still faintly glowing.
    for (name, kind, mut game) in [
        ("worm-dead", Kind::Worm, with_worm(0, Surface::Floor)),
        ("blob-dead", Kind::Blob, with_blob(1)),
    ] {
        let tick = game.animation_tick();
        game.biobots_mut().kill(BiobotId { kind, index: 0 }, tick);
        wait(&mut game, 20);
        if kind == Kind::Worm {
            game.player.pitch = -0.7;
        }
        save(name, &game);
    }

    let game = with_blob(1);
    save("blob", &game);
    dark("blob-dark", &game);
    let game = with_blob(0);
    let mut near = game.clone();
    let (_, (dx, dy), _) = corridor(&near.maze);
    let back = near.player.position - Vec2::new(dx as f32, dy as f32) * 0.8;
    let yaw = near.player.yaw;
    place(&mut near, back, yaw, 0.1);
    save("blob-near", &near);

    // Let a blob come and warn, then step back so that the bolt misses.
    let mut game = with_blob(2);
    let (_, tile) = in_corridor();
    let yaw = game.player.yaw;
    place(&mut game, middle(tile(1)), yaw, 0.0);
    for _ in 0..600 {
        if game
            .biobots()
            .telegraphs(game.animation_tick())
            .iter()
            .any(|&(_, charge)| charge > 0.85)
        {
            break;
        }
        wait(&mut game, 1);
    }
    save("blob-charge", &game);
    dark("blob-charge-dark", &game);
    let yaw = game.player.yaw;
    place(&mut game, middle(tile(0)), yaw, 0.0);
    for _ in 0..90 {
        if !game.biobots().bolts().is_empty() {
            break;
        }
        wait(&mut game, 1);
    }
    save("bolt", &game);

    // Sticks flying and lying.
    let (mut game, _) = in_corridor();
    game.player.pitch = -0.1;
    let throw = |game: &mut Game| {
        game.tick(Input {
            throw: true,
            ..Input::default()
        });
    };
    throw(&mut game);
    wait(&mut game, 8);
    save("stick-flying", &game);
    wait(&mut game, 35);
    game.player.yaw += 0.12;
    throw(&mut game);
    wait(&mut game, 60);
    game.player.pitch = -0.3;
    save("sticks", &game);
    dark("sticks-dark", &game);

    // The belt emptied and the gun too.
    let (mut game, _) = in_corridor();
    for _ in 0..8 {
        throw(&mut game);
        wait(&mut game, 31);
    }
    for _ in 0..7 {
        fire(&mut game);
        wait(&mut game, 25);
    }
    throw(&mut game);
    fire(&mut game);
    save("empty-both", &game);

    // The two deaths, from the first flash to the end.
    for (cause, mut game) in [
        ("worm", with_worm(0, Surface::Floor)),
        ("blob", with_blob(0)),
    ] {
        let position = game.player.position;
        let yaw = game.player.yaw;
        if cause == "worm" {
            let tile = game_core::biobots::tile_of(position);
            let worm = Worm::new(&game.maze, tile, Rng::new(3));
            game.biobots_mut().worms = vec![worm];
        } else {
            game.biobots_mut().blobs[0].walker.progress = 0.0;
            let tile = game_core::biobots::tile_of(position);
            let blob = Blob::new(&game.maze, tile, Rng::new(5));
            game.biobots_mut().blobs = vec![blob];
        }
        place(&mut game, position, yaw, 0.0);
        wait(&mut game, 1);
        if game.death_look().is_none() {
            println!("{cause}: nobody died");
        }
        for (step, ticks) in [0, 12, 50, 45, 40].into_iter().enumerate() {
            wait(&mut game, ticks);
            studio.save(
                &format!("death-{cause}-{step}"),
                wide,
                Under::Station(&game),
                None,
            );
        }
    }
    for (name, cause, best) in [
        ("end-worm", DeathCause::Worm, None),
        ("end-blob", DeathCause::Blob, Some(8340)),
    ] {
        let mut canvas = Canvas::default();
        let result = RunResult {
            outcome: Outcome::Died { cause },
            run_seconds: 83.4,
            remaining_seconds: 217,
            best,
            new_best: false,
        };
        canvas.draw_died(cause, &result);
        studio.save(name, wide, Under::Black, Some(&canvas));
    }
}

/// What Module 7 brought: the menu and the help in two languages, the letters
/// with accents and a frame of the opening film.
fn briefing_pictures(studio: &Studio, wide: (u32, u32)) {
    for lang in [Lang::Pt, Lang::En] {
        let code = lang.code();
        let save = |name: &str, window, paused| {
            let name = format!("{name}-{code}");
            studio.save(&name, window, Under::Splash, Some(&menu(paused, lang)));
        };
        save("menu", wide, false);
        save("menu-paused", wide, true);
        save("menu-4x3", (960, 720), true);
        save("menu-small", (640, 360), true);

        let pages = help::pages(lang);
        for (number, page) in pages.iter().enumerate() {
            let mut canvas = Canvas::default();
            canvas.draw_help(
                &page.title,
                &help::layout(page, HELP_COLUMNS, HELP_ROWS).unwrap_or_default(),
                &page_counter(number, pages.len()),
                text(Key::HelpFooter, lang),
            );
            let name = format!("help-{code}-{}", number + 1);
            studio.save(&name, wide, Under::Splash, Some(&canvas));
        }
    }

    // Every new letter, large, with lines above and below to see that the
    // marks touch neither.
    let mut canvas = Canvas::default();
    canvas.draw_help(
        "áàâãéêíóôõúüç ÁÀÂÃÉÊÍÓÔÕÚÜÇ",
        &[
            "AEIOU aeiou C c Estação Última Ação",
            "á à â ã é ê í ó ô õ ú ü ç",
            "Á À Â Ã É Ê Í Ó Ô Õ Ú Ü Ç",
            "ÇÁÉÍÓÚ çáéíóú ← → ↑ ↓ · º ª ? !",
            "AEIOU aeiou C c",
        ]
        .map(|line| help::Line::Text {
            indent: 0,
            text: line.into(),
        }),
        "1 / 1",
        "ÀS VEZES É ÓTIMO",
    );
    studio.save("letters", wide, Under::Black, Some(&canvas));

    match film_frame(5.0) {
        Ok(picture) => studio.save("film-frame", (960, 720), Under::Film(&picture), None),
        Err(reason) => println!("no frame of the film: {reason}"),
    }
}

/// The frame of the opening film that is on the screen at `seconds`.
fn film_frame(seconds: f64) -> Result<Picture, String> {
    let path = find_video().ok_or("the file is not there")?;
    let bytes = read_video(&path)?;
    let movie = mp4::parse(&bytes).map_err(|e| e.to_string())?;
    let sample = movie
        .video
        .samples
        .iter()
        .rfind(|s| s.time <= seconds)
        .ok_or("the film has no such frame")?;
    decode_splash(&bytes[sample.offset..sample.offset + sample.size])
}

fn main() -> Result<(), String> {
    let gpu = match Gpu::headless() {
        Ok(gpu) => gpu,
        Err(error) => {
            println!("no pictures without a graphics adapter: {error}");
            return Ok(());
        }
    };
    let picture = decode_splash(&read_splash()?)?;
    std::fs::create_dir_all(FOLDER).map_err(|e| e.to_string())?;
    let studio = Studio { gpu, picture };
    let wide = (1280, 720);

    briefing_pictures(&studio, wide);

    for (name, countdown, ticks) in [
        ("hud-5-00", 300, 0),
        // A quarter of a second in, the red figures are in their lit half.
        ("hud-0-59", 59, 15),
        ("hud-0-05", 5, 15),
        ("hud-0-05-dim", 5, 0),
    ] {
        let game = station(countdown, ticks);
        studio.save(name, wide, Under::Station(&game), Some(&with_hud(&game)));
    }
    let game = station(300, 0);
    let mut map = Canvas::default();
    map.draw_map(&game.maze, &game.player, game.arms().refills.all());
    map.draw_crosshair();
    map.draw_hud(&hud(game.remaining_ticks()));
    map.draw_gun_hud(&gun_hud(game.arms().gun.charges(), 0, false));
    studio.save("hud-map", wide, Under::Station(&game), Some(&map));

    // The last seconds, then two and a half seconds after the end.
    let game = station(30, 30 * 60 - 20);
    studio.save("glow", wide, Under::Station(&game), Some(&with_hud(&game)));
    let game = station(1, 60 + 150);
    studio.save("break-up", wide, Under::Station(&game), None);

    gun_pictures(&studio, wide);
    alien_pictures(&studio, wide);

    let result = RunResult {
        outcome: Outcome::Escaped,
        run_seconds: 83.4,
        remaining_seconds: 217,
        best: Some(8340),
        new_best: true,
    };
    for (name, draw) in [("end-escaped", 0), ("end-destroyed", 1), ("end-gave-up", 2)] {
        let mut canvas = Canvas::default();
        match draw {
            0 => canvas.draw_escaped(&result),
            1 => canvas.draw_destroyed(),
            _ => canvas.draw_gave_up(),
        }
        studio.save(name, wide, Under::Black, Some(&canvas));
    }
    Ok(())
}
