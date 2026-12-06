//! The help screen, drawn on the overlay over the title picture. It is a
//! reading screen, so unlike the menu it may cover the name of the game.

use game_core::help::{Line, HELP_COLUMNS, HELP_ROWS, KEY_COLUMN};

use crate::font::GLYPH_WIDTH;
use crate::overlay::{text_width, Canvas, Colour, CANVAS_WIDTH};

/// The panel as `[x, y, width, height]` on the canvas.
pub const HELP_PANEL: [i32; 4] = [16, 8, 608, 344];

const PANEL: Colour = [0, 0, 0, 215];
const TITLE: Colour = [255, 196, 80, 255];
const TEXT: Colour = [225, 232, 205, 255];
const QUIET: Colour = [165, 170, 150, 255];
const LEFT: i32 = 40;
const FIRST_ROW: i32 = 38;
const PITCH: i32 = 10;
const FOOTER: i32 = 338;
/// One character and the space after it.
const ADVANCE: i32 = GLYPH_WIDTH + 1;

impl Canvas {
    // snippet: help-draw
    /// Draws one page that `game-core` has already cut into lines.
    pub fn draw_help(&mut self, title: &str, lines: &[Line], counter: &str, footer: &str) {
        let [x, y, width, height] = HELP_PANEL;
        self.fill_rect(x, y, width, height, PANEL);
        self.text(LEFT, 16, 2, TITLE, title);
        for (row, line) in lines.iter().take(HELP_ROWS).enumerate() {
            let y = FIRST_ROW + row as i32 * PITCH;
            match line {
                Line::Blank => {}
                Line::Heading(text) => self.text(LEFT, y, 1, TITLE, text),
                Line::Text { indent, text } => {
                    self.text(LEFT + *indent as i32 * ADVANCE, y, 1, TEXT, text);
                }
                Line::Key { key, does } => {
                    self.text(LEFT, y, 1, TITLE, key);
                    self.text(LEFT + KEY_COLUMN as i32 * ADVANCE, y, 1, TEXT, does);
                }
            }
        }
        self.text(LEFT, FOOTER, 1, QUIET, footer);
        let right = CANVAS_WIDTH as i32 - LEFT - text_width(counter, 1);
        self.text(right, FOOTER, 1, TEXT, counter);
    }
    // end snippet: help-draw
}

// The panel must hold the page that `game-core` lays out.
const _: () = {
    assert!(LEFT + HELP_COLUMNS as i32 * ADVANCE <= HELP_PANEL[0] + HELP_PANEL[2]);
    assert!(FIRST_ROW + HELP_ROWS as i32 * PITCH < FOOTER);
    assert!(FOOTER + 7 < HELP_PANEL[1] + HELP_PANEL[3]);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::CANVAS_HEIGHT;
    use game_core::help::{layout, pages};
    use game_core::text::page_counter;
    use game_core::{text, Key, Lang};

    #[test]
    fn every_page_stays_inside_its_panel() {
        let [px, py, w, h] = HELP_PANEL;
        let mut canvas = Canvas::default();
        for lang in [Lang::Pt, Lang::En] {
            let pages = pages(lang);
            for (i, page) in pages.iter().enumerate() {
                let lines = layout(page, HELP_COLUMNS, HELP_ROWS).unwrap();
                canvas.clear();
                canvas.draw_help(
                    &page.title,
                    &lines,
                    &page_counter(i, pages.len()),
                    text(Key::HelpFooter, lang),
                );
                for y in 0..CANVAS_HEIGHT as i32 {
                    for x in 0..CANVAS_WIDTH as i32 {
                        if canvas.pixel(x as u32, y as u32) != [0; 4] {
                            assert!((px..px + w).contains(&x) && (py..py + h).contains(&y));
                        }
                    }
                }
                assert!(text_width(&page.title, 2) <= w - 2 * (LEFT - px));
            }
        }
    }
}
