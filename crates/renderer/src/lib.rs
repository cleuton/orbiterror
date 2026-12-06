//! Drawing for orbiterror.com: a ray traced maze with a text overlay on top.

pub mod creatures;
pub mod font;
pub mod gpu;
pub mod help;
pub mod menu;
pub mod overlay;
pub mod present;
pub mod tracer;

pub use gpu::{Gpu, GpuError};
pub use overlay::{Canvas, DebugInfo};
pub use tracer::{Tracer, View};

use game_core::{Game, Maze};
use present::{Layer, Presenter};

/// What one frame shows under the overlay.
#[derive(Clone, Copy)]
pub enum Backdrop<'a> {
    /// The station, traced from the player's eyes.
    Traced(&'a Game, &'a View),
    /// The title picture.
    Splash,
    Black,
}

/// Everything needed to draw the game into a window.
pub struct Renderer {
    gpu: Gpu,
    tracer: Tracer,
    presenter: Presenter,
}

impl Renderer {
    /// `width` and `height` are the internal resolution of the traced image.
    pub fn new(gpu: Gpu, width: u32, height: u32) -> Result<Self, GpuError> {
        let format = gpu.surface_format().ok_or(GpuError::NoSurface)?;
        let tracer = Tracer::new(&gpu, width, height);
        let presenter = Presenter::new(&gpu, format, tracer.output());
        Ok(Self {
            gpu,
            tracer,
            presenter,
        })
    }

    pub fn set_maze(&mut self, maze: &Maze) {
        self.tracer.set_maze(&self.gpu, maze);
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.gpu.resize(width, height);
    }

    /// Takes the title picture, four bytes per pixel.
    pub fn set_splash(&mut self, width: u32, height: u32, rgba: &[u8]) {
        self.presenter.set_splash(&self.gpu, width, height, rgba);
    }

    /// Drops the picture, for example the last frame of the opening film.
    pub fn clear_splash(&mut self) {
        self.presenter.clear_splash();
    }

    // snippet: draw
    /// Draws one frame. Returns false when the window could not take a frame,
    /// for example while it is minimised. The station is only traced when it
    /// is on the screen.
    pub fn draw(&mut self, backdrop: Backdrop, overlay: Option<&Canvas>) -> bool {
        let Some(frame) = self.gpu.acquire() else {
            return false;
        };
        let target = frame.texture.create_view(&Default::default());
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let layer = match backdrop {
            Backdrop::Traced(game, view) => {
                self.tracer.render(&self.gpu, &mut encoder, game, view);
                Layer::Scene {
                    glow: game.breaking().glow,
                    death: game.death_look(),
                }
            }
            Backdrop::Splash => Layer::Splash,
            Backdrop::Black => Layer::Black,
        };
        let window = self.gpu.surface_size();
        self.presenter
            .render(&self.gpu, &mut encoder, &target, window, layer, overlay);
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(frame);
        true
    }
    // end snippet: draw
}
