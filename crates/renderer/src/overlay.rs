//! Text and the map, drawn by the processor into a small image that is laid
//! over the game.

use game_core::menu::format_best;
use game_core::{
    Blotch, DeathCause, GunHud, Hint, Hud, HudColour, Maze, Player, Refill, RunResult, StickHud,
    Tile, Vec2, GLOW_STICKS, MAX_CHARGES, TILE_SIZE,
};

use crate::font::{self, GLYPH_HEIGHT, GLYPH_WIDTH};

pub const CANVAS_WIDTH: u32 = 640;
pub const CANVAS_HEIGHT: u32 = 360;

/// Red, green, blue, opacity.
pub type Colour = [u8; 4];

const TEXT: Colour = [220, 230, 200, 255];
const BLACK: Colour = [0, 0, 0, 255];
const TITLE: Colour = [240, 190, 90, 255];
const PANEL: Colour = [0, 0, 0, 170];
const RED: Colour = [235, 40, 30, 255];
const ORANGE: Colour = [255, 150, 60, 255];
const BLOTCH: Colour = [6, 7, 9, 250];
const MAP_WALL: Colour = [90, 70, 55, 255];
const MAP_FLOOR: Colour = [20, 20, 24, 235];
const MAP_START: Colour = [70, 120, 220, 255];
const MAP_EXIT: Colour = [220, 40, 30, 255];
const MAP_PLAYER: Colour = [250, 220, 60, 255];
const AMBER: Colour = [255, 176, 40, 255];
const RED_DIM: Colour = [165, 42, 30, 255];
const VISOR: Colour = [8, 6, 4, 185];
const BRASS: Colour = [140, 105, 55, 255];
const CROSSHAIR: Colour = [255, 176, 40, 150];
const CELL_DARK: Colour = [60, 42, 18, 255];
const TEAL: Colour = [40, 220, 190, 255];
/// The window of the charge cells, to the right of the clock.
const CELLS_LEFT: i32 = 378;
const CELL_WIDTH: i32 = 7;
const CELL_STEP: i32 = 10;
/// The window of the glow sticks, to the right of the charge cells.
const STICKS_LEFT: i32 = 449;
const STICK_STEP: i32 = 8;
const STICK_CYAN: Colour = [170, 245, 255, 255];
const STICK_DARK: Colour = [30, 46, 52, 255];
/// The warnings of the two windows are written on this row, under them.
const WARNING_ROW: i32 = 30;

/// Rows at the top of the canvas that belong to the helmet visor.
pub const HUD_ROWS: i32 = 28;

// snippet: debug-info
/// Values shown by the debug panel.
#[derive(Clone, Copy, Debug)]
pub struct DebugInfo<'a> {
    pub version: &'a str,
    pub fps: f32,
    pub frame_ms: f32,
    pub seed: u64,
    pub position: Vec2,
    /// Tiles per side of the maze.
    pub maze_size: u32,
    /// What the sound is doing.
    pub audio: &'a str,
    /// Charges, sparks, burn marks and refills.
    pub gun: &'a str,
    /// Worms, blobs, sticks and the time the brains take.
    pub biobots: &'a str,
}
// end snippet: debug-info

pub struct Canvas {
    pixels: Vec<u8>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            pixels: vec![0; (CANVAS_WIDTH * CANVAS_HEIGHT * 4) as usize],
        }
    }
}

impl Canvas {
    /// RGBA bytes, row by row.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Makes the whole canvas transparent.
    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }

    pub fn pixel(&self, x: u32, y: u32) -> Colour {
        let i = ((y * CANVAS_WIDTH + x) * 4) as usize;
        [0, 1, 2, 3].map(|c| self.pixels[i + c])
    }

    /// Replaces a rectangle of pixels. Parts outside the canvas are dropped.
    pub fn fill_rect(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Colour) {
        let columns = x.max(0)..(x + width).min(CANVAS_WIDTH as i32);
        for row in y.max(0)..(y + height).min(CANVAS_HEIGHT as i32) {
            for column in columns.clone() {
                let i = (row as u32 * CANVAS_WIDTH + column as u32) as usize * 4;
                self.pixels[i..i + 4].copy_from_slice(&colour);
            }
        }
    }

    // snippet: text
    /// Writes one line of text with its top left corner at `x`, `y`.
    pub fn text(&mut self, x: i32, y: i32, scale: i32, colour: Colour, text: &str) {
        let mut left = x;
        for character in text.chars() {
            let columns = font::glyph(character);
            for (column, bits) in columns.iter().enumerate() {
                for row in 0..GLYPH_HEIGHT {
                    if bits & (1 << row) != 0 {
                        self.fill_rect(
                            left + column as i32 * scale,
                            y + row * scale,
                            scale,
                            scale,
                            colour,
                        );
                    }
                }
            }
            left += (GLYPH_WIDTH + 1) * scale;
        }
    }
    // end snippet: text

    // snippet: debug-panel
    pub fn draw_debug(&mut self, info: &DebugInfo) {
        let lines = [
            format!("orbiterror.com {}", info.version),
            format!("FPS {:.0}  frame {:.1} ms", info.fps, info.frame_ms),
            format!("seed {}", info.seed),
            format!("position {:.1}, {:.1}", info.position.x, info.position.y),
            format!("maze {0} x {0}", info.maze_size),
            info.audio.to_string(),
            info.gun.to_string(),
            info.biobots.to_string(),
        ];
        let widest = lines.iter().map(|l| text_width(l, 1)).max().unwrap_or(0);
        self.fill_rect(4, 4, widest + 8, lines.len() as i32 * 10 + 6, PANEL);
        for (i, line) in lines.iter().enumerate() {
            self.text(8, 8 + i as i32 * 10, 1, TEXT, line);
        }
    }
    // end snippet: debug-panel

    // snippet: escaped-screen
    /// The message after the shuttle has left.
    pub fn draw_escaped(&mut self, result: &RunResult) {
        let mut lines = vec![
            format!("time {}", format_time(result.run_seconds)),
            format!("time left {}", format_clock(result.remaining_seconds)),
        ];
        if result.new_best {
            lines.push("new best time".into());
        } else if let Some(best) = result.best {
            lines.push(format!("best time {}", format_best(best)));
        }
        self.draw_end(TITLE, "Shuttle launched \u{2013} you escaped", &lines);
    }
    // end snippet: escaped-screen

    // snippet: destroyed-screen
    /// The message after the station has burned up.
    pub fn draw_destroyed(&mut self) {
        self.draw_end(ORANGE, "Orbit lost \u{2013} the station burned up", &[]);
    }
    // end snippet: destroyed-screen

    /// The message after the player left the run.
    pub fn draw_gave_up(&mut self) {
        self.draw_end(
            ORANGE,
            "You gave up \u{2013} the station burns without you",
            &[],
        );
    }

    // snippet: end-screen
    // snippet: died-screen
    /// The message after a biobot got the astronaut. A death never counts as
    /// a best time.
    pub fn draw_died(&mut self, cause: DeathCause, result: &RunResult) {
        let title = match cause {
            DeathCause::Worm => "KILLED BY A WORM",
            DeathCause::Blob => "KILLED BY A GOO BLOB",
        };
        let played = (result.run_seconds * 100.0).round() as u32;
        let lines = [
            format!("time {}", format_best(played)),
            result.best.map_or_else(
                || "no best time yet".into(),
                |best| format!("best time {}", format_best(best)),
            ),
        ];
        self.draw_end(RED, title, &lines);
    }
    // end snippet: died-screen

    /// Every end of a run: black, one title, a few lines, and the way back.
    fn draw_end(&mut self, colour: Colour, title: &str, lines: &[String]) {
        self.fill_rect(0, 0, CANVAS_WIDTH as i32, CANVAS_HEIGHT as i32, BLACK);
        // A long title is written smaller rather than cut off.
        let scale = if text_width(title, 3) <= CANVAS_WIDTH as i32 {
            3
        } else {
            2
        };
        self.centred(110, scale, colour, title);
        for (i, line) in lines.iter().enumerate() {
            self.centred(160 + i as i32 * 25, 2, TEXT, line);
        }
        self.centred(260, 2, TEXT, "Enter: menu");
    }
    // end snippet: end-screen

    // snippet: hud-draw
    /// The helmet visor: a dark instrument window at the top with the time
    /// left in it.
    pub fn draw_hud(&mut self, hud: &Hud) {
        let colour = match hud.colour {
            HudColour::Amber => AMBER,
            HudColour::RedLit => RED,
            HudColour::RedDim => RED_DIM,
        };
        let width = text_width(&hud.text, 2) + 28;
        let (left, top, height) = ((CANVAS_WIDTH as i32 - width) / 2, 3, HUD_ROWS - 4);
        // A brass rim, the glass inside it, and a rivet on each side.
        self.fill_rect(left, top, width, height, BRASS);
        self.fill_rect(left + 1, top + 1, width - 2, height - 2, VISOR);
        for x in [left + 4, left + width - 7] {
            self.fill_rect(x, top + height / 2 - 1, 3, 3, BRASS);
        }
        self.centred(top + 5, 2, colour, &hud.text);
    }
    // end snippet: hud-draw

    // snippet: crosshair
    /// A dot and four short ticks in the middle of the picture, where a shot
    /// goes. The dot is 2 pixels wide so that it can be exactly centred.
    pub fn draw_crosshair(&mut self) {
        let (x, y) = (CANVAS_WIDTH as i32 / 2, CANVAS_HEIGHT as i32 / 2);
        self.fill_rect(x - 1, y - 1, 2, 2, CROSSHAIR);
        // Three pixels of nothing, then three pixels of tick, on each side.
        self.fill_rect(x - 7, y - 1, 3, 2, CROSSHAIR);
        self.fill_rect(x + 4, y - 1, 3, 2, CROSSHAIR);
        self.fill_rect(x - 1, y - 7, 2, 3, CROSSHAIR);
        self.fill_rect(x - 1, y + 4, 2, 3, CROSSHAIR);
    }
    // end snippet: crosshair

    // snippet: gun-hud-draw
    /// The charge cells beside the clock, the empty warning, and the hint
    /// under the crosshair.
    pub fn draw_gun_hud(&mut self, gun: &GunHud) {
        let (top, height) = (3, HUD_ROWS - 4);
        let width = i32::from(MAX_CHARGES) * CELL_STEP + 7;
        self.fill_rect(CELLS_LEFT, top, width, height, BRASS);
        self.fill_rect(CELLS_LEFT + 1, top + 1, width - 2, height - 2, VISOR);
        for cell in 0..MAX_CHARGES {
            let colour = if cell < gun.cells { AMBER } else { CELL_DARK };
            let x = CELLS_LEFT + 5 + i32::from(cell) * CELL_STEP;
            self.fill_rect(x, top + 5, CELL_WIDTH, height - 10, colour);
        }
        if let Some(bright) = gun.empty {
            let colour = if bright { RED } else { RED_DIM };
            self.text(CELLS_LEFT, WARNING_ROW, 2, colour, "EMPTY");
        }
        if let Some(hint) = gun.hint {
            let (text, colour) = match hint {
                Hint::PickUp => ("E: pick up", TEXT),
                Hint::Full => ("charge full", AMBER),
            };
            let y = CANVAS_HEIGHT as i32 / 2 + 16;
            let wide = text_width(text, 1);
            let x = (CANVAS_WIDTH as i32 - wide) / 2;
            self.fill_rect(x - 4, y - 3, wide + 8, 13, PANEL);
            self.text(x, y, 1, colour, text);
        }
    }
    // end snippet: gun-hud-draw

    // snippet: stick-hud-draw
    /// The glow sticks in the belt: a slanted mark each, dark once thrown.
    pub fn draw_stick_hud(&mut self, sticks: &StickHud) {
        let (top, height) = (3, HUD_ROWS - 4);
        let width = i32::from(GLOW_STICKS) * STICK_STEP + 7;
        self.fill_rect(STICKS_LEFT, top, width, height, BRASS);
        self.fill_rect(STICKS_LEFT + 1, top + 1, width - 2, height - 2, VISOR);
        for stick in 0..GLOW_STICKS {
            let colour = if stick < sticks.marks {
                STICK_CYAN
            } else {
                STICK_DARK
            };
            let x = STICKS_LEFT + 4 + i32::from(stick) * STICK_STEP;
            // Leaning to the right, one pixel across for every four up.
            for row in 0..height - 10 {
                let lean = (height - 11 - row) / 4;
                self.fill_rect(x + lean, top + 5 + row, 3, 1, colour);
            }
        }
        if sticks.empty {
            self.text(STICKS_LEFT, WARNING_ROW, 2, RED, "NO STICKS");
        }
    }
    // end snippet: stick-hud-draw

    // snippet: loading-screen
    /// What the helmet says while the map waits for energy. No part of the
    /// map is drawn.
    pub fn draw_loading(&mut self) {
        let text = "Energy low... Waiting to load map again...";
        let x = (CANVAS_WIDTH as i32 - text_width(text, 1)) / 2;
        self.fill_rect(
            x - 6,
            CANVAS_HEIGHT as i32 / 2 - 8,
            text_width(text, 1) + 12,
            22,
            PANEL,
        );
        self.text(x, CANVAS_HEIGHT as i32 / 2, 1, RED, text);
    }
    // end snippet: loading-screen

    pub(crate) fn centred(&mut self, y: i32, scale: i32, colour: Colour, text: &str) {
        let x = (CANVAS_WIDTH as i32 - text_width(text, scale)) / 2;
        self.text(x, y, scale, colour, text);
    }

    /// A top down view of the whole maze, centred on the canvas.
    pub fn draw_map(&mut self, maze: &Maze, player: &Player, refills: &[Refill]) {
        self.draw_map_blotched(maze, player, refills, &[]);
    }

    /// The map as above, with damaged patches over it.
    pub fn draw_map_blotched(
        &mut self,
        maze: &Maze,
        player: &Player,
        refills: &[Refill],
        blotches: &[Blotch],
    ) {
        let n = maze.size().tiles() as i32;
        // The visor keeps the top rows for itself.
        let room = CANVAS_HEIGHT as i32 - HUD_ROWS;
        let scale = (room - 16) / n;
        let side = n * scale;
        let left = (CANVAS_WIDTH as i32 - side) / 2;
        let top = HUD_ROWS + (room - side) / 2;
        self.fill_rect(left - 4, top - 4, side + 8, side + 8, PANEL);

        for y in 0..n {
            for x in 0..n {
                let colour = match maze.tile(x, y) {
                    Tile::Wall(_) => MAP_WALL,
                    Tile::Exit => MAP_EXIT,
                    Tile::Floor if (x, y) == (1, 1) => MAP_START,
                    Tile::Floor => MAP_FLOOR,
                };
                self.fill_rect(left + x * scale, top + y * scale, scale, scale, colour);
            }
        }

        // snippet: map-refills
        // A refill not yet taken: a line along the wall face where it hangs,
        // on the side of the wall tile.
        let thick = (scale / 4).max(1);
        for refill in refills.iter().filter(|refill| !refill.taken) {
            let normal = refill.normal();
            let x = left + refill.floor.x as i32 * scale;
            let y = top + refill.floor.y as i32 * scale;
            let (x, y, w, h) = if normal.z > 0.5 {
                (x, y - thick, scale, thick)
            } else if normal.z < -0.5 {
                (x, y + scale, scale, thick)
            } else if normal.x > 0.5 {
                (x - thick, y, thick, scale)
            } else {
                (x + scale, y, thick, scale)
            };
            self.fill_rect(x, y, w, h, TEAL);
        }
        // end snippet: map-refills

        // The player: a dot with a short line showing the heading.
        let centre = player.position / TILE_SIZE * scale as f32;
        let dot = (scale / 2).max(3);
        let place = |point: Vec2| (left + point.x as i32, top + point.y as i32);
        let (x, y) = place(centre);
        self.fill_rect(x - dot / 2, y - dot / 2, dot, dot, MAP_PLAYER);
        for step in 0..=(scale + 4) {
            let (x, y) = place(centre + player.heading() * step as f32);
            self.fill_rect(x, y, 1, 1, MAP_PLAYER);
        }
        // The damage covers everything, the player's dot included.
        self.draw_blotches(blotches, left, top, side);
    }

    // snippet: blotch-draw
    /// Paints the blotches over the map square that starts at `left`, `top`
    /// and is `side` pixels wide. The colour is dark with a little grain, like
    /// a failing display.
    fn draw_blotches(&mut self, blotches: &[Blotch], left: i32, top: i32, side: i32) {
        if blotches.is_empty() {
            return;
        }
        for row in 0..side {
            for column in 0..side {
                let point = Vec2::new(
                    (column as f32 + 0.5) / side as f32,
                    (row as f32 + 0.5) / side as f32,
                );
                if blotches.iter().any(|b| b.contains(point)) {
                    // A cheap repeatable grain from the pixel position.
                    let grain = ((column * 7 + row * 13) % 5) as u8;
                    let colour = [
                        BLOTCH[0] + grain,
                        BLOTCH[1] + grain,
                        BLOTCH[2] + grain,
                        BLOTCH[3],
                    ];
                    self.fill_rect(left + column, top + row, 1, 1, colour);
                }
            }
        }
    }
    // end snippet: blotch-draw
}

/// Minutes, seconds and tenths, as in `2:05.3`.
pub fn format_time(seconds: f64) -> String {
    // Rounding once, in tenths, avoids results such as `0:60.0`.
    let tenths = (seconds * 10.0).round() as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// Minutes and seconds, as in `01:50`.
pub fn format_clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// Width in pixels of a line of text.
pub fn text_width(text: &str, scale: i32) -> i32 {
    (text.chars().count() as i32 * (GLYPH_WIDTH + 1) - 1).max(0) * scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::MazeSize;

    #[test]
    fn rectangles_are_clipped() {
        let mut canvas = Canvas::default();
        canvas.fill_rect(-10, -10, 5000, 5000, TEXT);
        assert_eq!(canvas.pixel(0, 0), TEXT);
        assert_eq!(canvas.pixel(CANVAS_WIDTH - 1, CANVAS_HEIGHT - 1), TEXT);
        canvas.clear();
        assert!(canvas.pixels().iter().all(|&b| b == 0));
    }

    #[test]
    fn text_marks_pixels() {
        let mut canvas = Canvas::default();
        canvas.text(0, 0, 2, TEXT, "I");
        // The upright of a capital I is in the middle column.
        assert_eq!(canvas.pixel(4, 6), TEXT);
        assert_eq!(canvas.pixel(0, 6), [0; 4]);
        assert_eq!(text_width("ab", 1), 11);
    }

    #[test]
    fn debug_panel_draws() {
        let mut canvas = Canvas::default();
        canvas.draw_debug(&DebugInfo {
            version: "0.1.0",
            fps: 60.0,
            frame_ms: 16.6,
            seed: u64::MAX,
            position: Vec2::new(3.0, 3.0),
            maze_size: 21,
            audio: "audio: off",
            gun: "gun 4/6  parts 17  scorch 9  refills 3/4",
            biobots: "worms 1/2  blobs 2/2  sticks 5  chasing 1  brain 0.04 ms",
        });
        assert_eq!(canvas.pixel(5, 5), PANEL);
        assert!((0..200).any(|x| canvas.pixel(x, 11) == TEXT));
    }

    #[test]
    fn time_reads_as_minutes_seconds_and_tenths() {
        assert_eq!(format_time(0.0), "0:00.0");
        assert_eq!(format_time(9.44), "0:09.4");
        assert_eq!(format_time(59.96), "1:00.0");
        assert_eq!(format_time(125.3), "2:05.3");
        assert_eq!(format_time(3600.0), "60:00.0");
    }

    fn result(new_best: bool) -> RunResult {
        RunResult {
            outcome: game_core::Outcome::Escaped,
            run_seconds: 83.4,
            remaining_seconds: 26,
            best: Some(8340),
            new_best,
        }
    }

    /// Title, its scale, its colour and how to draw the screen.
    type EndScreen = (&'static str, i32, Colour, fn(&mut Canvas));

    #[test]
    fn end_screens_are_opaque_and_their_titles_fit() {
        let screens: [EndScreen; 4] = [
            ("Shuttle launched \u{2013} you escaped", 3, TITLE, |c| {
                c.draw_escaped(&result(false))
            }),
            ("Shuttle launched \u{2013} you escaped", 3, TITLE, |c| {
                c.draw_escaped(&result(true))
            }),
            (
                "Orbit lost \u{2013} the station burned up",
                3,
                ORANGE,
                Canvas::draw_destroyed,
            ),
            (
                "You gave up \u{2013} the station burns without you",
                2,
                ORANGE,
                Canvas::draw_gave_up,
            ),
        ];
        for (title, scale, colour, draw) in screens {
            assert!(text_width(title, scale) <= CANVAS_WIDTH as i32, "{title}");
            let mut canvas = Canvas::default();
            draw(&mut canvas);
            assert!(canvas.pixels().chunks(4).all(|p| p[3] == 255));
            assert!(canvas.pixels().chunks(4).any(|p| p == colour));
            // The way back is written at the bottom.
            assert!((0..CANVAS_WIDTH).any(|x| canvas.pixel(x, 260) == TEXT));
        }
    }

    #[test]
    fn the_visor_stays_in_its_rows_and_shows_its_colour() {
        for (colour, wanted) in [
            (HudColour::Amber, AMBER),
            (HudColour::RedLit, RED),
            (HudColour::RedDim, RED_DIM),
        ] {
            let mut canvas = Canvas::default();
            canvas.draw_hud(&Hud {
                text: "70:30".into(),
                colour,
            });
            assert!(canvas.pixels().chunks(4).any(|p| p == wanted));
            for y in 0..CANVAS_HEIGHT {
                for x in 0..CANVAS_WIDTH {
                    if canvas.pixel(x, y) != [0; 4] {
                        assert!((y as i32) < HUD_ROWS && (270..370).contains(&x), "{x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_map_leaves_the_visor_free() {
        for size in [5, 21, 101] {
            let maze = Maze::generate(9, MazeSize::new(size).unwrap());
            let mut canvas = Canvas::default();
            canvas.draw_map(&maze, &Player::at_start(&maze), &[]);
            for y in 0..HUD_ROWS as u32 {
                assert!((0..CANVAS_WIDTH).all(|x| canvas.pixel(x, y) == [0; 4]));
            }
        }
    }

    #[test]
    fn map_fits_every_size() {
        for size in [5, 21, 101] {
            let maze = Maze::generate(9, MazeSize::new(size).unwrap());
            let mut canvas = Canvas::default();
            canvas.draw_map(&maze, &Player::at_start(&maze), &[]);
            for colour in [MAP_WALL, MAP_EXIT, MAP_PLAYER] {
                let found = canvas.pixels().chunks(4).any(|p| p == colour);
                assert!(found, "size {size}, colour {colour:?}");
            }
        }
    }

    #[test]
    fn the_clock_reads_minutes_and_seconds() {
        assert_eq!(format_clock(0), "00:00");
        assert_eq!(format_clock(110), "01:50");
        assert_eq!(format_clock(900), "15:00");
    }

    #[test]
    fn loading_shows_red_text_and_no_map() {
        let mut canvas = Canvas::default();
        canvas.draw_loading();
        assert!(canvas.pixels().chunks(4).any(|p| p == RED));
        for colour in [MAP_WALL, MAP_EXIT, MAP_PLAYER, MAP_FLOOR] {
            assert!(!canvas.pixels().chunks(4).any(|p| p == colour));
        }
    }

    #[test]
    fn blotches_cover_the_map_and_differ_between_sets() {
        let maze = Maze::generate(9, MazeSize::new(21).unwrap());
        let player = Player::at_start(&maze);
        let mut rng = game_core::rng::Rng::new(4);
        let first = game_core::map::new_blotches(&mut rng);
        let second = game_core::map::new_blotches(&mut rng);
        let draw = |blotches: &[Blotch]| {
            let mut canvas = Canvas::default();
            canvas.draw_map_blotched(&maze, &player, &[], blotches);
            canvas.pixels().to_vec()
        };
        let plain = draw(&[]);
        let (a, b) = (draw(&first), draw(&second));
        assert_ne!(plain, a);
        assert_ne!(a, b);
        // With no blotches the map is the Module 1 map.
        let mut canvas = Canvas::default();
        canvas.draw_map(&maze, &player, &[]);
        assert_eq!(canvas.pixels(), plain.as_slice());
        // Blotch pixels are dark and opaque.
        assert!(a
            .chunks(4)
            .any(|p| p[..3].iter().all(|&c| c < 20) && p[3] == 250));
    }

    fn drawn(canvas: &Canvas) -> Vec<(i32, i32)> {
        (0..CANVAS_HEIGHT)
            .flat_map(|y| (0..CANVAS_WIDTH).map(move |x| (x, y)))
            .filter(|&(x, y)| canvas.pixel(x, y) != [0; 4])
            .map(|(x, y)| (x as i32, y as i32))
            .collect()
    }

    #[test]
    fn the_crosshair_is_small_and_exactly_in_the_middle() {
        let mut canvas = Canvas::default();
        canvas.draw_crosshair();
        let pixels = drawn(&canvas);
        assert_eq!(pixels.len(), 4 + 4 * 6);
        for &(x, y) in &pixels {
            // Mirrored left to right, top to bottom, and across the diagonal.
            assert!(pixels.contains(&(639 - x, y)));
            assert!(pixels.contains(&(x, 359 - y)));
            assert!(pixels.contains(&(y + 140, x - 140)));
            assert!((x - 320).abs() <= 7 && (y - 180).abs() <= 7);
        }
    }

    #[test]
    fn a_lit_cell_for_each_charge_inside_the_visor() {
        for charges in 0..=MAX_CHARGES {
            let mut canvas = Canvas::default();
            canvas.draw_gun_hud(&GunHud {
                cells: charges,
                empty: (charges == 0).then_some(true),
                hint: None,
            });
            let lit = canvas.pixels().chunks(4).filter(|&p| p == AMBER).count();
            assert_eq!(lit, usize::from(charges) * 7 * 14);
            assert_eq!(canvas.pixels().chunks(4).any(|p| p == RED), charges == 0);
            // The window in the visor rows, the warning in a row under it.
            assert!(drawn(&canvas)
                .iter()
                .all(|&(x, y)| y < WARNING_ROW + 14 && (370..STICKS_LEFT).contains(&x)));
        }
    }

    #[test]
    fn a_lit_mark_for_each_stick_and_a_warning_when_there_is_none() {
        let count = |marks, empty| {
            let mut canvas = Canvas::default();
            canvas.draw_stick_hud(&StickHud { marks, empty });
            assert!(drawn(&canvas)
                .iter()
                .all(|&(x, y)| x >= STICKS_LEFT && y < WARNING_ROW + 14));
            let of = |colour| canvas.pixels().chunks(4).filter(|&p| p == colour).count();
            (of(STICK_CYAN), of(RED))
        };
        let one = count(1, false).0;
        for marks in 0..=GLOW_STICKS {
            assert_eq!(count(marks, false), (usize::from(marks) * one, 0));
        }
        assert!(count(0, true).1 > 0);
        // Neither warning runs into the other, nor off the canvas.
        assert!(CELLS_LEFT + text_width("EMPTY", 2) < STICKS_LEFT);
        assert!(STICKS_LEFT + text_width("NO STICKS", 2) <= CANVAS_WIDTH as i32);
    }

    #[test]
    fn the_death_screen_says_what_killed_and_never_a_new_best() {
        for (cause, best) in [(DeathCause::Worm, None), (DeathCause::Blob, Some(8340))] {
            let mut canvas = Canvas::default();
            let mut told = result(false);
            told.outcome = game_core::Outcome::Died { cause };
            told.best = best;
            canvas.draw_died(cause, &told);
            assert!(canvas.pixels().chunks(4).all(|p| p[3] == 255));
            assert!(canvas.pixels().chunks(4).any(|p| p == RED));
            assert!((0..CANVAS_WIDTH).any(|x| canvas.pixel(x, 260) == TEXT));
        }
        assert!(text_width("KILLED BY A GOO BLOB", 3) <= CANVAS_WIDTH as i32);
    }

    #[test]
    fn the_hint_is_under_the_crosshair() {
        for hint in [Hint::PickUp, Hint::Full] {
            let mut canvas = Canvas::default();
            canvas.draw_gun_hud(&GunHud {
                cells: 6,
                empty: None,
                hint: Some(hint),
            });
            let below: Vec<_> = drawn(&canvas)
                .into_iter()
                .filter(|&(_, y)| y >= HUD_ROWS)
                .collect();
            assert!(!below.is_empty());
            assert!(below
                .iter()
                .all(|&(x, y)| (190..210).contains(&y) && (270..370).contains(&x)));
        }
    }

    #[test]
    fn the_map_marks_each_refill_left_on_its_wall() {
        for size in [5, 21, 101] {
            let maze = Maze::generate(9, MazeSize::new(size).unwrap());
            let player = Player::at_start(&maze);
            let mut all = game_core::Refills::place(&maze).all().to_vec();
            let teal = |refills: &[Refill], blotches: &[Blotch]| {
                let mut canvas = Canvas::default();
                canvas.draw_map_blotched(&maze, &player, refills, blotches);
                canvas.pixels().chunks(4).filter(|&p| p == TEAL).count()
            };
            assert!(teal(&all, &[]) > 0, "size {size}");
            let one = teal(&all[..1], &[]);
            assert!(one > 0);
            all[0].taken = true;
            assert_eq!(teal(&all[..1], &[]), 0);
            // Damage covers the marks too.
            let everywhere = Blotch {
                centre: Vec2::splat(0.5),
                radii: Vec2::splat(2.0),
                rotation: 0.0,
                noise_seed: 0,
                bend: 0.0,
            };
            assert_eq!(teal(&all, &[everywhere]), 0);
        }
    }
}
