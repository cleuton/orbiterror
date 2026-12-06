//! The main loop: collect input, advance the game, draw it.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use game_core::help::{self, HELP_COLUMNS, HELP_ROWS};
use game_core::text::page_counter;
use game_core::{
    gun_hud, hud, menu_text, stick_hud, text, Effect, Event, FixedStep, Game, GameOptions, Key,
    MapState, MazeSize, MenuInfo, Outcome, RunResult, Screen, Session, Settings, MAX_CHARGES,
};
use renderer::{Backdrop, Canvas, DebugInfo, Gpu, Renderer, View};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::args::Config;
use crate::audio::bridge::SoundBridge;
use crate::audio::decode::decode_mp3;
use crate::audio::mixer::MusicSlot;
use crate::audio::video::VideoSound;
use crate::audio::Command;
use crate::input::Keys;
use crate::platform::{self, AudioOutput};
use crate::records::BestFile;
use crate::settings::SettingsFile;
use crate::splash::{decode_splash, Picture};
use crate::video::player::{Cutscene, Step};

/// Pause before trying again when the window cannot take a frame.
const RETRY: Duration = Duration::from_millis(16);

/// Opens the window and plays until the player quits.
pub fn run(config: Config, started: Instant) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = App::new(config, started);
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.failure.map_or(Ok(()), Err)
}

/// The window and what draws into it.
struct Display {
    window: Arc<Window>,
    renderer: Renderer,
}

/// Frames per second, averaged over half a second so it can be read.
#[derive(Default)]
struct FrameMeter {
    frames: u32,
    seconds: f64,
    fps: f32,
    frame_ms: f32,
}

impl FrameMeter {
    fn add(&mut self, seconds: f64) {
        self.frames += 1;
        self.seconds += seconds;
        if self.seconds >= 0.5 {
            self.fps = (f64::from(self.frames) / self.seconds) as f32;
            self.frame_ms = (self.seconds * 1000.0 / f64::from(self.frames)) as f32;
            self.frames = 0;
            self.seconds = 0.0;
        }
    }
}

struct App {
    config: Config,
    /// Which screen is up, the run behind it and the best times.
    session: Session,
    display: Option<Display>,
    keys: Keys,
    step: FixedStep,
    mouse_grabbed: bool,
    show_debug: bool,
    /// Only used with `--debug-map`: the map as in Module 1.
    show_map: bool,
    dust_on: bool,
    canvas: Canvas,
    /// `None` when there is no sound device: the game then runs silent.
    audio: Option<AudioOutput>,
    sound: SoundBridge,
    /// `--seed`, until the first run has used it.
    first_seed: Option<u64>,
    best_file: BestFile,
    settings_file: SettingsFile,
    /// The opening film, while it is on.
    cutscene: Option<Cutscene>,
    /// The film's sound, until the mixer has let go of it.
    spent_sound: Option<Arc<VideoSound>>,
    /// Escape was already down when the window got the keyboard.
    stale_escape: bool,
    /// The title picture, on its way from the thread that decodes it.
    splash: Option<Receiver<Result<Picture, String>>>,
    /// There will be no picture: the menu writes the title itself.
    splash_failed: bool,
    meter: FrameMeter,
    /// Time of the previous frame; `None` right after a pause.
    last_frame: Option<Instant>,
    /// Program start, until the first frame has been shown.
    starting_since: Option<Instant>,
    /// Why the game could not start.
    failure: Option<String>,
}

impl App {
    fn new(config: Config, started: Instant) -> Self {
        if let Some(seconds) = config.countdown {
            log::info!("--countdown: every run lasts {seconds} s, whatever the size of the maze");
        }
        let best_file = BestFile::new(
            config
                .best_times
                .clone()
                .or_else(platform::default_best_times_path),
        );
        let settings_file = SettingsFile::new(
            config
                .best_times
                .clone()
                .or_else(platform::default_best_times_path)
                .map(|path| platform::settings_path(&path)),
        );
        let mut session = Session::new(config.size, best_file.load());
        session.set_lang(config.lang.unwrap_or_else(|| settings_file.load().lang));
        let cutscene = (!config.no_cutscene).then(open_cutscene).flatten();
        if cutscene.is_some() {
            session.start_cutscene();
        }
        Self {
            session,
            audio: open_audio(cutscene.is_some()),
            cutscene,
            settings_file,
            spent_sound: None,
            stale_escape: false,
            first_seed: config.seed,
            best_file,
            splash: Some(load_splash()),
            splash_failed: false,
            config,
            display: None,
            keys: Keys::default(),
            step: FixedStep::default(),
            mouse_grabbed: false,
            show_debug: false,
            show_map: false,
            dust_on: true,
            canvas: Canvas::default(),
            sound: SoundBridge::default(),
            meter: FrameMeter::default(),
            last_frame: None,
            starting_since: Some(started),
            failure: None,
        }
    }

    fn open_display(&self, event_loop: &ActiveEventLoop) -> Result<Display, String> {
        let window = event_loop
            .create_window(platform::window_attributes())
            .map_err(|e| format!("cannot open a window: {e}"))?;
        let window = Arc::new(window);
        let size = window.inner_size();
        let gpu =
            Gpu::for_surface(window.clone(), size.width, size.height).map_err(|e| e.to_string())?;
        let (width, height) = self.config.resolution;
        let renderer = Renderer::new(gpu, width, height).map_err(|e| e.to_string())?;
        Ok(Display { window, renderer })
    }

    fn grab(&mut self) {
        if let Some(display) = &self.display {
            self.mouse_grabbed = platform::grab_mouse(&display.window);
        }
    }

    fn release(&mut self) {
        if let Some(display) = &self.display {
            platform::release_mouse(&display.window);
        }
        self.mouse_grabbed = false;
        self.keys.clear();
    }

    fn playing(&self) -> bool {
        self.session.screen() == Screen::Playing
    }

    // snippet: new-run
    /// Builds a station nobody has walked yet, of the chosen size, and starts
    /// the run in it. The countdown and the lamps are built with the maze.
    fn new_run(&mut self, size: MazeSize) {
        let seed = self.first_seed.take().unwrap_or_else(platform::random_seed);
        let game = new_game(seed, size, &self.config);
        if let Some(display) = &mut self.display {
            display.renderer.set_maze(&game.maze);
        }
        self.session.begin(game);
        self.show_map = false;
        // The mixer drops what is left of the old run.
        self.sound.new_run();
        self.enter_run();
    }
    // end snippet: new-run

    // snippet: enter-run
    /// What a new run and a resumed one have in common.
    fn enter_run(&mut self) {
        // Keys pressed in the menu must not move the player.
        self.keys.clear();
        self.grab();
        self.pause_clock();
    }
    // end snippet: enter-run

    /// Stops the clock, so that the time spent hidden is not simulated.
    fn pause_clock(&mut self) {
        self.step.reset();
        self.last_frame = None;
    }

    // snippet: events
    /// Tells the session what the player did, and does what it asks for.
    fn event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        if let Some(effect) = self.session.handle(event) {
            self.apply(event_loop, effect);
        }
    }

    /// The things only the program around the game can do.
    fn apply(&mut self, event_loop: &ActiveEventLoop, effect: Effect) {
        match effect {
            Effect::StartRun(size) => self.new_run(size),
            Effect::Resume => self.enter_run(),
            Effect::Pause | Effect::ShowMenu => {
                self.release();
                self.pause_clock();
            }
            Effect::SaveBestTimes => {
                self.best_file.save(self.session.best());
            }
            Effect::SaveSettings => {
                self.settings_file.save(&Settings {
                    lang: self.session.lang(),
                });
            }
            Effect::EndCutscene => self.end_cutscene(),
            Effect::Quit => event_loop.exit(),
        }
    }
    // end snippet: events

    // snippet: cutscene-frame
    /// One step of the opening film: a new picture, if one is due.
    fn play_cutscene(&mut self, event_loop: &ActiveEventLoop, now: Instant) {
        let (Some(cutscene), Some(display)) = (&mut self.cutscene, &mut self.display) else {
            return;
        };
        let audio = self.audio.as_ref();
        let send = |sound| audio.is_some_and(|a| a.send(Command::Video(sound)));
        let play = audio.map(|_| &send as &dyn Fn(Arc<VideoSound>) -> bool);
        match cutscene.update(now, play) {
            Step::Playing(Some(picture)) => {
                display
                    .renderer
                    .set_splash(picture.width, picture.height, &picture.rgba);
            }
            Step::Playing(None) => {}
            Step::Finished => self.event(event_loop, Event::CutsceneEnded),
        }
    }
    // end snippet: cutscene-frame

    // snippet: cutscene-end
    /// The film is over or was skipped. Dropping it stops its thread.
    fn end_cutscene(&mut self) {
        if let Some(cutscene) = self.cutscene.take() {
            log::info!("{}", cutscene.report());
            self.spent_sound = cutscene.sound().cloned();
        }
        // The title picture takes the place of the last frame.
        if let Some(display) = &mut self.display {
            display.renderer.clear_splash();
        }
        self.pause_clock();
    }

    /// Gives back the memory of the film's sound once nobody else holds it, so
    /// that the audio thread never has to. With the device gone, the audio
    /// thread has stopped asking, and the program may let go at once.
    fn free_spent_sound(&mut self) {
        let lost = self.audio.as_ref().is_none_or(AudioOutput::lost);
        if self
            .spent_sound
            .as_ref()
            .is_some_and(|sound| lost || Arc::strong_count(sound) == 1)
        {
            self.spent_sound = None;
        }
    }
    // end snippet: cutscene-end

    // snippet: keys
    fn key(&mut self, event_loop: &ActiveEventLoop, key: KeyCode, down: bool, repeat: bool) {
        // Asked before the key does anything, so that the press which leaves a
        // screen is not also a shot on the next one.
        let playing = self.playing();
        self.keys.key_event(key, down, repeat, playing);
        if !down || repeat {
            return;
        }
        // Only skipping works while the film is on.
        if self.session.screen() == Screen::Cutscene && key != KeyCode::Escape {
            return;
        }
        match key {
            // What these mean depends on the screen: the session knows.
            KeyCode::Escape => self.event(event_loop, Event::Escape),
            KeyCode::Enter | KeyCode::NumpadEnter => self.event(event_loop, Event::Enter),
            KeyCode::Space => self.event(event_loop, Event::Space),
            KeyCode::KeyG => self.event(event_loop, Event::GiveUp),
            KeyCode::KeyB => self.event(event_loop, Event::Bigger),
            KeyCode::KeyH => self.event(event_loop, Event::Help),
            KeyCode::KeyL => self.event(event_loop, Event::Language),
            KeyCode::ArrowRight | KeyCode::ArrowDown | KeyCode::PageDown => {
                self.event(event_loop, Event::NextPage);
            }
            KeyCode::ArrowLeft | KeyCode::ArrowUp | KeyCode::PageUp => {
                self.event(event_loop, Event::PreviousPage);
            }
            // The music is yours on every screen.
            KeyCode::KeyM => self.sound.toggle_music(),
            // The rest only means something during a run.
            // Tab frees the mouse for other windows while the game goes on.
            KeyCode::Tab if playing && self.mouse_grabbed => self.release(),
            KeyCode::Tab if playing => self.grab(),
            KeyCode::F1 if playing => self.show_debug = !self.show_debug,
            // The map fails on purpose: F2 only asks, and the game decides.
            // `--debug-map` brings back the instant map of Module 1.
            KeyCode::F2 if playing && self.config.debug_map => self.show_map = !self.show_map,
            KeyCode::F2 if playing => {
                if let Some(game) = self.session.game_mut() {
                    game.press_map();
                }
            }
            // F3, the lantern, goes to the game with the movement keys.
            KeyCode::F4 if playing => self.dust_on = !self.dust_on,
            _ => {}
        }
    }
    // end snippet: keys

    // snippet: frame
    /// One frame: simulate the time that passed, then draw.
    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let seconds = self
            .last_frame
            .map_or(0.0, |last| now.duration_since(last).as_secs_f64());
        self.last_frame = Some(now);

        let (ticks, alpha) = self.step.advance(seconds);
        for _ in 0..ticks {
            // In the menu a tick does nothing at all.
            if let Some(effect) = self.session.tick(self.keys.input()) {
                self.apply(event_loop, effect);
            }
            // The first tick of the frame has seen the presses.
            self.keys.consume_presses();
        }
        self.send_sound(alpha);
        // end snippet: frame
        if seconds > 0.0 {
            self.meter.add(seconds);
        }

        if self.session.screen() == Screen::Cutscene {
            self.play_cutscene(event_loop, now);
        }
        // Also in the very frame in which the film has just ended.
        if self.session.screen() != Screen::Cutscene {
            self.upload_splash();
            self.free_spent_sound();
        }
        let overlay_used = self.draw_overlay();

        let Some(display) = &mut self.display else {
            return;
        };
        let view = View {
            alpha,
            dust: self.dust_on,
        };
        // snippet: backdrop
        // The station is traced only while it is on the screen.
        let backdrop = match (self.session.screen(), self.session.game()) {
            (Screen::Cutscene | Screen::Menu | Screen::Help { .. }, _) => Backdrop::Splash,
            (_, Some(game)) if self.session.station_shown() => Backdrop::Traced(game, &view),
            _ => Backdrop::Black,
        };
        // end snippet: backdrop
        let overlay = overlay_used.then_some(&self.canvas);
        if display.renderer.draw(backdrop, overlay) {
            event_loop.set_control_flow(ControlFlow::Poll);
            if let Some(started) = self.starting_since.take() {
                log::info!("first frame after {} ms", started.elapsed().as_millis());
            }
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(now + RETRY));
        }
    }

    // snippet: upload-splash
    /// Hands the title picture to the graphics card once it has been decoded.
    /// The copy in ordinary memory is dropped right after.
    fn upload_splash(&mut self) {
        let (Some(display), Some(receiver)) = (&mut self.display, &self.splash) else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(picture)) => {
                display
                    .renderer
                    .set_splash(picture.width, picture.height, &picture.rgba);
            }
            Ok(Err(reason)) => {
                log::warn!("no title picture: {reason}");
                self.splash_failed = true;
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => self.splash_failed = true,
        }
        self.splash = None;
    }
    // end snippet: upload-splash

    // snippet: send-sound
    /// One batch of messages for the mixer, after the ticks of this frame.
    /// With no device the events are still collected, and thrown away.
    fn send_sound(&mut self, alpha: f32) {
        let paused = self.session.run_held();
        let film = self.session.screen() == Screen::Cutscene;
        let audio = &self.audio;
        let out = |command| {
            if let Some(audio) = audio {
                audio.send(command);
            }
        };
        match self.session.game_mut() {
            _ if film => self.sound.send_cutscene(out),
            Some(game) => self.sound.send(game, alpha, paused, out),
            None => self.sound.send_idle(out),
        }
    }
    // end snippet: send-sound

    /// Fills the canvas for this frame. Returns false if it stayed empty.
    fn draw_overlay(&mut self) -> bool {
        self.canvas.clear();
        match self.session.screen() {
            // Nothing is written over the film.
            Screen::Cutscene => false,
            Screen::Menu => {
                self.draw_menu();
                true
            }
            Screen::Help { page } => {
                self.draw_help(page);
                true
            }
            Screen::Playing => self.draw_run(),
            Screen::Ending { result, .. } => self.draw_ending(&result),
        }
    }

    // snippet: app-menu
    fn draw_menu(&mut self) {
        let next_size = self.session.next_size();
        let text = menu_text(&MenuInfo {
            paused_size: self.session.game().map(|game| game.maze.size()),
            next_size,
            best: self.session.best().get(next_size),
            version: crate::VERSION,
            lang: self.session.lang(),
        });
        self.canvas.draw_menu(&text, self.splash_failed);
    }
    // end snippet: app-menu

    // snippet: app-help
    fn draw_help(&mut self, number: usize) {
        let lang = self.session.lang();
        let pages = help::pages(lang);
        let Some(page) = pages.get(number) else {
            return;
        };
        // The tests check that every page fits.
        let lines = help::layout(page, HELP_COLUMNS, HELP_ROWS).unwrap_or_default();
        self.canvas.draw_help(
            &page.title,
            &lines,
            &page_counter(number, pages.len()),
            text(Key::HelpFooter, lang),
        );
    }
    // end snippet: app-help

    fn draw_ending(&mut self, result: &RunResult) -> bool {
        // While the station breaks up, nothing is drawn over the picture.
        if !self.session.message_shown() {
            return false;
        }
        match result.outcome {
            Outcome::Escaped => self.canvas.draw_escaped(result),
            Outcome::Destroyed => self.canvas.draw_destroyed(),
            Outcome::GaveUp => self.canvas.draw_gave_up(),
            Outcome::Died { cause } => self.canvas.draw_died(cause, result),
        }
        true
    }

    /// The overlay of a run: the map, the visor and the debug panel.
    fn draw_run(&mut self) -> bool {
        let Some(game) = self.session.game() else {
            return false;
        };
        if self.config.debug_map {
            if self.show_map {
                self.canvas
                    .draw_map(&game.maze, &game.player, game.arms().refills.all());
            }
        } else {
            match game.map() {
                MapState::Closed => {}
                MapState::Loading { .. } => self.canvas.draw_loading(),
                MapState::Shown { blotches, .. } => self.canvas.draw_map_blotched(
                    &game.maze,
                    &game.player,
                    game.arms().refills.all(),
                    blotches,
                ),
            }
        }
        // Over the map, so that aiming goes on while reading it.
        self.canvas.draw_crosshair();
        self.canvas.draw_hud(&hud(game.remaining_ticks()));
        let gun = &game.arms().gun;
        self.canvas.draw_gun_hud(&gun_hud(
            gun.charges(),
            gun.empty_ticks(),
            game.refill_in_reach().is_some(),
        ));
        let belt = game.belt();
        self.canvas
            .draw_stick_hud(&stick_hud(belt.left(), belt.empty_ticks()));
        if self.show_debug {
            let audio = self
                .audio
                .as_ref()
                .map_or_else(|| "audio: off".to_string(), AudioOutput::status);
            let arms = game.arms();
            let gun_line = format!(
                "gun {}/{}  parts {}  scorch {}  refills {}/{}",
                arms.gun.charges(),
                MAX_CHARGES,
                arms.effects.particles().len(),
                arms.effects.scorches().len(),
                arms.refills.left(),
                arms.refills.all().len(),
            );
            let biobots = game.biobots();
            let (worms, blobs) = biobots.live();
            let biobot_line = format!(
                "worms {worms}/{}  blobs {blobs}/{}  sticks {}  chasing {}  brain {:.2} ms",
                biobots.worms.len(),
                biobots.blobs.len(),
                belt.left(),
                biobots.chasing(),
                game.brain_micros() as f64 / 1000.0,
            );
            self.canvas.draw_debug(&DebugInfo {
                biobots: &biobot_line,
                gun: &gun_line,
                audio: &audio,
                version: crate::VERSION,
                fps: self.meter.fps,
                frame_ms: self.meter.frame_ms,
                seed: game.maze.seed(),
                position: game.player.position,
                maze_size: game.maze.size().tiles(),
            });
        }
        true
    }
}

// snippet: splash-thread
/// Decodes the title picture on a thread of its own, so that the window does
/// not wait for it.
fn load_splash() -> Receiver<Result<Picture, String>> {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let started = Instant::now();
        let picture = platform::read_splash().and_then(|bytes| decode_splash(&bytes));
        if picture.is_ok() {
            log::info!(
                "title picture ready in {} ms",
                started.elapsed().as_millis()
            );
        }
        // If the game has already closed, nobody is listening.
        let _ = sender.send(picture);
    });
    receiver
}
// end snippet: splash-thread

// snippet: music-thread
/// Opens the sound device and, if there is one, decodes the music on a thread
/// of its own, so that the first picture does not wait for it.
fn open_audio(cutscene: bool) -> Option<AudioOutput> {
    let music = MusicSlot::default();
    let audio = AudioOutput::open(music.clone(), cutscene)?;
    std::thread::spawn(move || {
        let started = Instant::now();
        let track = platform::read_music().and_then(decode_mp3);
        match &track {
            Ok(_) => log::info!("music ready in {} ms", started.elapsed().as_millis()),
            Err(reason) => log::warn!("no music: {reason}"),
        }
        // Only this thread ever fills the slot.
        let _ = music.set(track.ok());
    });
    Some(audio)
}
// end snippet: music-thread

// snippet: escape-held
/// An Escape that was down before the window opened must be let go before it
/// can skip anything. `stale` remembers that one is still down; the answer says
/// whether this event of the key counts.
fn fresh_escape(stale: &mut bool, down: bool) -> bool {
    let fresh = !*stale;
    *stale &= down;
    fresh
}
// end snippet: escape-held

// snippet: cutscene-start
/// Starts reading the film, if there is one.
fn open_cutscene() -> Option<Cutscene> {
    let Some(path) = platform::find_video() else {
        log::info!("no opening film: {} was not found", platform::VIDEO);
        return None;
    };
    Some(Cutscene::start(move || platform::read_video(&path)))
}
// end snippet: cutscene-start

/// A new game: the maze comes from `seed`, and the map gets random numbers of
/// its own that have nothing to do with it.
fn new_game(seed: u64, size: MazeSize, config: &Config) -> Game {
    Game::with_options(
        seed,
        size,
        GameOptions {
            countdown_seconds: config.countdown,
            map_seed: platform::random_seed(),
            sound_seed: platform::random_seed(),
            effects_seed: platform::random_seed(),
            brain_seed: platform::random_seed(),
            no_biobots: config.no_biobots,
            clock: Some(platform::micros),
        },
    )
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.display.is_some() {
            return;
        }
        // The game opens on the menu, with the mouse still free.
        match self.open_display(event_loop) {
            Ok(display) => self.display = Some(display),
            Err(error) => {
                self.failure = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if size.width == 0 || size.height == 0 {
                    self.pause_clock();
                } else if let Some(display) = &mut self.display {
                    display.renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::Occluded(true) => self.pause_clock(),
            // snippet: focus-and-click
            // Looking away opens the menu, which pauses the run.
            WindowEvent::Focused(false) => {
                self.release();
                self.event(event_loop, Event::FocusLost);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                if !self.playing() {
                    self.event(event_loop, Event::Click);
                } else {
                    let grab = match button {
                        MouseButton::Left => self.keys.click(self.mouse_grabbed),
                        MouseButton::Right => self.keys.right_click(self.mouse_grabbed),
                        _ => false,
                    };
                    if grab {
                        self.grab();
                    }
                }
            }
            // end snippet: focus-and-click
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    let down = event.state == ElementState::Pressed;
                    if key == KeyCode::Escape && !fresh_escape(&mut self.stale_escape, down) {
                        return;
                    }
                    self.key(event_loop, key, down, event.repeat);
                }
            }
            // The system reports keys already down as made-up presses.
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: true,
                ..
            } => {
                if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                    self.stale_escape = event.state == ElementState::Pressed;
                }
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            _ => {}
        }
    }

    // snippet: mouse
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            // Without the grab, the mouse belongs to the desktop.
            if self.mouse_grabbed && self.playing() {
                let speed = self.config.sensitivity;
                if let Some(game) = self.session.game_mut() {
                    game.player.look(dx as f32 * speed, dy as f32 * speed);
                }
            }
        }
    }
    // end snippet: mouse

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(display) = &self.display {
            let size = display.window.inner_size();
            if size.width > 0 && size.height > 0 {
                display.window.request_redraw();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_escape_held_since_before_does_not_count() {
        let mut stale = true;
        // The system repeats it, then it is let go: none of this counts.
        assert!(!fresh_escape(&mut stale, true));
        assert!(!fresh_escape(&mut stale, false));
        // A new press does.
        assert!(fresh_escape(&mut stale, true));
        assert!(fresh_escape(&mut stale, false));
    }
}
