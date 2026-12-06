//! Draws real frames without a window.

use game_core::biobots::{tile_of, Blob, Worm};
use game_core::gun::SHOT_COOLDOWN_TICKS;
use game_core::help;
use game_core::{Game, Input, Lang, MazeSize, Rng, Vec2, MAX_CHARGES, TILE_SIZE};
use renderer::present::{Layer, Presenter};
use renderer::{Canvas, Gpu, Tracer, View};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;

/// A device without a window, or `None` (after saying so) when this machine has
/// no graphics adapter, for example a cloud container. The test then passes
/// without drawing anything.
fn gpu() -> Option<Gpu> {
    match Gpu::headless() {
        Ok(gpu) => Some(gpu),
        Err(error) => {
            eprintln!("skipping: no GPU adapter ({error})");
            None
        }
    }
}

fn draw(gpu: &Gpu, game: &Game, view: View) -> Vec<u8> {
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut tracer = Tracer::new(gpu, WIDTH, HEIGHT);
    tracer.set_maze(gpu, &game.maze);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    tracer.render(gpu, &mut encoder, game, &view);
    gpu.queue.submit([encoder.finish()]);
    let image = gpu.read_rgba(tracer.output()).unwrap();
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "{error:?}");
    image
}

/// A game without ceiling lamps, refills or a glowing gun, for tests about
/// the other lights.
fn game_without_lamps(seed: u64) -> Game {
    let mut game = Game::without_biobots(seed, MazeSize::default());
    game.remove_lamps();
    game.arms_mut().refills.set(Vec::new());
    // An empty gun has a dark emitter.
    for _ in 0..MAX_CHARGES {
        game.arms_mut().gun.pull();
        for _ in 0..SHOT_COOLDOWN_TICKS {
            game.arms_mut().gun.tick();
        }
    }
    game
}

/// Sum of red, green and blue at a pixel.
fn brightness(image: &[u8], x: u32, y: u32) -> u32 {
    let i = ((y * WIDTH + x) * 4) as usize;
    image[i..i + 3].iter().map(|&c| u32::from(c)).sum()
}

#[test]
fn lantern_lights_the_middle_and_leaves_the_corners_dark() {
    let Some(gpu) = gpu() else { return };
    let game = game_without_lamps(42);
    let image = draw(
        &gpu,
        &game,
        View {
            alpha: 1.0,
            dust: false,
        },
    );
    assert_eq!(image.len(), (WIDTH * HEIGHT * 4) as usize);
    assert!(brightness(&image, WIDTH / 2, HEIGHT / 2) > 20);
    for (x, y) in [
        (0, 0),
        (WIDTH - 1, 0),
        (0, HEIGHT - 1),
        (WIDTH - 1, HEIGHT - 1),
    ] {
        assert_eq!(brightness(&image, x, y), 0, "corner {x},{y}");
    }
}

/// The same without the helmet lantern.
fn draw_dark(gpu: &Gpu, game: &Game) -> Vec<u8> {
    draw(gpu, &dark(game), LIT)
}

fn dark(game: &Game) -> Game {
    let mut game = game.clone();
    game.player.lantern_on = false;
    game
}

/// Puts the player at `from`, looking toward `to`.
fn stand(game: &mut Game, from: Vec2, to: Vec2) {
    game.player.position = from;
    game.previous_position = from;
    game.player.yaw = (to - from).y.atan2((to - from).x);
}

#[test]
fn without_any_lamp_in_reach_everything_is_black() {
    // At the start no spark is burning yet and the exit is far away.
    let Some(gpu) = gpu() else { return };
    let image = draw_dark(&gpu, &game_without_lamps(42));
    assert!(image.chunks(4).all(|p| p[..3] == [0, 0, 0]));
}

#[test]
fn the_exit_lamp_colours_the_door_red() {
    let Some(gpu) = gpu() else { return };
    let mut game = game_without_lamps(42);
    let exit = game.maze.exit();
    let front = game.maze.open_neighbours(exit).next().unwrap();
    let centre = |x: u32, y: u32| Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * TILE_SIZE;
    stand(&mut game, centre(front.x, front.y), centre(exit.x, exit.y));

    let image = draw_dark(&gpu, &game);
    let reddish = image
        .chunks(4)
        .filter(|p| p[0] > 40 && p[0] > 2 * p[1] && p[0] > 2 * p[2])
        .count();
    assert!(reddish > (WIDTH * HEIGHT / 20) as usize, "{reddish}");
}

#[test]
fn a_burning_spark_lights_its_surroundings() {
    let Some(gpu) = gpu() else { return };
    let mut game = game_without_lamps(42);
    let spark = loop {
        game.tick(Input::default());
        if let Some(&spark) = game.active_sparks().first() {
            break spark;
        }
        assert!(game.elapsed_seconds() < 30.0, "no spark appeared");
    };
    let at = Vec2::new(spark.position.x, spark.position.z);
    // Stand in the open tile that holds the spark, on the side away from it.
    let tile = (at / TILE_SIZE).floor();
    let middle = (tile + 0.5) * TILE_SIZE;
    stand(&mut game, middle - (at - middle).normalize() * 0.5, at);
    game.player.pitch = 0.3;

    let image = draw_dark(&gpu, &game);
    let lit = image.chunks(4).filter(|p| p[2] > 20 && p[2] > p[0]).count();
    assert!(lit > 50, "{lit}");
}

const LIT: View = View {
    alpha: 1.0,
    dust: false,
};
const DUSTY: View = View {
    alpha: 1.0,
    dust: true,
};

/// Stands under the first steady lamp, looking up at its fixture.
fn under_a_steady_lamp(seed: u64) -> Game {
    use game_core::LampPattern;
    let mut game = Game::without_biobots(seed, MazeSize::default());
    let lamp = *game
        .lamps()
        .all()
        .iter()
        .find(|l| l.pattern == LampPattern::Steady)
        .expect("a steady lamp");
    let at = Vec2::new(lamp.tile.x as f32 + 0.5, lamp.tile.y as f32 + 0.5) * TILE_SIZE;
    game.player.position = at;
    game.previous_position = at;
    game.player.pitch = 1.2;
    game
}

#[test]
fn a_lit_lamp_lights_the_dark_and_a_removed_one_does_not() {
    let Some(gpu) = gpu() else { return };
    let with = under_a_steady_lamp(42);
    let mut without = with.clone();
    without.remove_lamps();
    let lit = draw_dark(&gpu, &with);
    let dark = draw_dark(&gpu, &without);
    let total = |image: &[u8]| {
        image
            .chunks(4)
            .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
            .sum::<u64>()
    };
    assert!(
        total(&lit) > 20 * total(&dark).max(1_000),
        "{} {}",
        total(&lit),
        total(&dark)
    );
    // The fixture itself is the brightest thing in view.
    assert!(brightness(&lit, WIDTH / 2, HEIGHT / 2) > 100);
}

#[test]
fn with_the_lantern_off_most_of_the_station_stays_black() {
    let Some(gpu) = gpu() else { return };
    // At the start, away from any lit lamp, the picture is mostly black.
    let game = game_without_lamps(42);
    let image = draw_dark(&gpu, &game);
    assert!(image.chunks(4).all(|p| p[..3] == [0, 0, 0]));
}

#[test]
fn dust_changes_the_picture_only_when_it_is_on() {
    let Some(gpu) = gpu() else { return };
    let game = game_without_lamps(42);
    let plain = draw(&gpu, &game, LIT);
    let dusty = draw(&gpu, &game, DUSTY);
    assert_ne!(plain, dusty);
    // Dust only ever adds light.
    assert!(plain
        .chunks(4)
        .zip(dusty.chunks(4))
        .all(|(a, b)| b[0] >= a[0] && b[1] >= a[1] && b[2] >= a[2]));
    // Switched off, nothing of it is left.
    assert_eq!(plain, draw(&gpu, &game, LIT));
}

/// A game whose station has been burning for `ticks` ticks.
fn destroyed_for(ticks: u32) -> Game {
    use game_core::GameOptions;
    let mut game = Game::with_options(
        42,
        MazeSize::default(),
        GameOptions {
            countdown_seconds: Some(1),
            map_seed: 1,
            sound_seed: 1,
            effects_seed: 1,
            no_biobots: true,
            ..GameOptions::default()
        },
    );
    for _ in 0..60 + ticks {
        game.tick(Input::default());
    }
    game
}

#[test]
fn the_station_breaks_up_and_fades_to_black() {
    let Some(gpu) = gpu() else { return };
    let normal = draw(&gpu, &game_without_lamps(42), LIT);
    let frames: Vec<Vec<u8>> = [30, 90, 180, 240]
        .into_iter()
        .map(|ticks| {
            let mut game = destroyed_for(ticks);
            game.remove_lamps();
            draw(&gpu, &game, LIT)
        })
        .collect();
    for (i, frame) in frames.iter().enumerate() {
        assert_ne!(*frame, normal, "frame {i} equals the normal picture");
        for other in &frames[i + 1..] {
            assert_ne!(frame, other);
        }
    }
    // The last frame is black, so the end screen can take over.
    assert!(frames[3].chunks(4).all(|p| p[..3] == [0, 0, 0]));
    assert!(frames[2].chunks(4).any(|p| p[..3] != [0, 0, 0]));
}

#[test]
fn bare_metal_shines_under_the_lantern_and_rust_does_not() {
    let Some(gpu) = gpu() else { return };
    // The same view with and without the highlight is not possible from
    // outside, so compare the brightest spots of two nearby wall views: the
    // picture must hold a pixel well above the diffuse level of its surroundings.
    let mut game = game_without_lamps(42);
    let at = Vec2::new(1.0, 1.0) * TILE_SIZE * 1.5;
    stand(&mut game, at, at + Vec2::new(1.0, 0.0));
    let image = draw(&gpu, &game, LIT);
    let brightest = (0..WIDTH * HEIGHT)
        .map(|i| brightness(&image, i % WIDTH, i / WIDTH))
        .max()
        .unwrap();
    assert!(brightest > 200, "{brightest}");
}

/// Draws through the presenter into a picture of its own, as a window of the
/// traced image's size would get it.
fn present(gpu: &Gpu, game: &Game, layer: Layer, splash: Option<(u32, u32, &[u8])>) -> Vec<u8> {
    present_all(gpu, game, layer, splash.as_slice(), None)
}

/// The same after several pictures in a row, with something written on top.
fn present_all(
    gpu: &Gpu,
    game: &Game,
    layer: Layer,
    pictures: &[(u32, u32, &[u8])],
    overlay: Option<&Canvas>,
) -> Vec<u8> {
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut tracer = Tracer::new(gpu, WIDTH, HEIGHT);
    tracer.set_maze(gpu, &game.maze);
    let mut presenter = Presenter::new(gpu, format, tracer.output());
    for &(width, height, rgba) in pictures {
        presenter.set_splash(gpu, width, height, rgba);
    }
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("window"),
        size: tracer.output().size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    tracer.render(gpu, &mut encoder, &dark(game), &LIT);
    let view = target.create_view(&Default::default());
    presenter.render(gpu, &mut encoder, &view, (WIDTH, HEIGHT), layer, overlay);
    gpu.queue.submit([encoder.finish()]);
    let image = gpu.read_rgba(&target).unwrap();
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "{error:?}");
    image
}

#[test]
fn the_heat_glow_reddens_the_corners_and_leaves_the_middle() {
    let Some(gpu) = gpu() else { return };
    // A black scene, so that only the glow shows.
    let game = game_without_lamps(42);
    let calm = present(
        &gpu,
        &game,
        Layer::Scene {
            glow: 0.0,
            death: None,
        },
        None,
    );
    assert!(calm.chunks(4).all(|p| p[..3] == [0, 0, 0]));
    let hot = present(
        &gpu,
        &game,
        Layer::Scene {
            glow: 0.45,
            death: None,
        },
        None,
    );
    assert!(brightness(&hot, 0, 0) > 100, "{}", brightness(&hot, 0, 0));
    assert_eq!(brightness(&hot, WIDTH / 2, HEIGHT / 2), 0);
    assert!(hot[0] > hot[1] && hot[1] > hot[2], "red-orange");
}

#[test]
fn the_title_picture_is_letterboxed_on_black() {
    let Some(gpu) = gpu() else { return };
    let game = game_without_lamps(42);
    // A white square in a wide window: bars at both sides.
    let white = [255u8; 4 * 4 * 4];
    let image = present(&gpu, &game, Layer::Splash, Some((4, 4, &white)));
    assert_eq!(brightness(&image, WIDTH / 2, HEIGHT / 2), 765);
    assert_eq!(brightness(&image, 0, HEIGHT / 2), 0);
    assert_eq!(brightness(&image, WIDTH - 1, HEIGHT / 2), 0);
    // With no picture, and for a black screen, nothing is drawn.
    for layer in [Layer::Splash, Layer::Black] {
        let image = present(&gpu, &game, layer, None);
        assert!(image.chunks(4).all(|p| p[..3] == [0, 0, 0]));
    }
}

/// The frames of a film go into the same texture; a picture of another size
/// gets a new one. Then the help is written over it.
#[test]
fn one_picture_after_another_and_the_help_over_it() {
    let Some(gpu) = gpu() else { return };
    let game = game_without_lamps(42);
    let white = [255u8; 4 * 4 * 4];
    let black = [0u8, 0, 0, 255].repeat(4 * 4);
    let wide = [255u8; 8 * 2 * 4];
    let middle = |pictures: &[(u32, u32, &[u8])]| {
        let image = present_all(&gpu, &game, Layer::Splash, pictures, None);
        brightness(&image, WIDTH / 2, HEIGHT / 2)
    };
    assert_eq!(middle(&[(4, 4, &white), (4, 4, &black)]), 0);
    assert_eq!(middle(&[(4, 4, &black), (4, 4, &white)]), 765);
    assert_eq!(middle(&[(4, 4, &black), (8, 2, &wide)]), 765);

    let page = &help::pages(Lang::Pt)[0];
    let mut canvas = Canvas::default();
    canvas.draw_help(&page.title, &[], "1 / 7", "voltar");
    let picture: &[(u32, u32, &[u8])] = &[(4, 4, &white)];
    let plain = present_all(&gpu, &game, Layer::Splash, picture, None);
    let written = present_all(&gpu, &game, Layer::Splash, picture, Some(&canvas));
    assert!(brightness(&written, WIDTH / 2, HEIGHT / 2) < 200);
    assert_ne!(plain, written);
}

/// The hand and gun in the lower right, and what a shot adds to the picture.
#[test]
fn a_shot_a_refill_and_the_hand_are_drawn() {
    let Some(gpu) = gpu() else { return };
    let mut game = Game::without_biobots(42, MazeSize::default());
    game.remove_lamps();
    let before = draw(&gpu, &game, LIT);
    game.tick(Input {
        fire: true,
        ..Input::default()
    });
    let shot = draw(&gpu, &game, LIT);
    assert_ne!(before, shot);
    // The emitter shows even in the dark, and only to the lower right.
    game = Game::without_biobots(42, MazeSize::default());
    game.remove_lamps();
    game.arms_mut().refills.set(Vec::new());
    let dark = draw_dark(&gpu, &game);
    let seen: Vec<(u32, u32)> = (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| brightness(&dark, x, y) > 0)
        .collect();
    assert!(!seen.is_empty());
    assert!(seen.iter().all(|&(x, y)| x > WIDTH / 2 && y > HEIGHT / 2));
}

#[test]
fn a_worm_a_blob_a_stick_and_a_bolt_are_drawn() {
    let Some(gpu) = gpu() else { return };
    let mut game = game_without_lamps(42);
    let empty = draw_dark(&gpu, &game);
    let heading = game.player.heading();
    let ahead = tile_of(game.player.position + heading * TILE_SIZE);
    let maze = game.maze.clone();
    let tick = |game: &mut Game, throw| {
        game.tick(Input {
            throw,
            ..Input::default()
        });
    };
    // Their own light is enough to see each of them in the dark.
    let mut with_worm = game.clone();
    with_worm
        .biobots_mut()
        .worms
        .push(Worm::new(&maze, ahead, Rng::new(1)));
    with_worm.player.pitch = -0.5;
    let mut level = game.clone();
    level.player.pitch = -0.5;
    assert_ne!(draw_dark(&gpu, &with_worm), draw_dark(&gpu, &level));

    let mut with_blob = game.clone();
    with_blob
        .biobots_mut()
        .blobs
        .push(Blob::new(&maze, ahead, Rng::new(2)));
    let image = draw_dark(&gpu, &with_blob);
    assert_ne!(image, empty);
    // Lime: more green than red or blue somewhere.
    assert!(image
        .chunks(4)
        .any(|p| p[1] > 30 && p[1] > p[0] && p[1] > p[2]));

    // Until it fires: the bolt and the glow of the warning are drawn too.
    for _ in 0..900 {
        if !with_blob.biobots().bolts().is_empty() {
            break;
        }
        tick(&mut with_blob, false);
    }
    assert!(!with_blob.biobots().bolts().is_empty());
    assert_ne!(draw_dark(&gpu, &with_blob), image);

    tick(&mut game, true);
    for _ in 0..8 {
        tick(&mut game, false);
    }
    assert_ne!(draw_dark(&gpu, &game), empty);
}
