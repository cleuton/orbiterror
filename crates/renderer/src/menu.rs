//! The menu, drawn on the overlay over the title picture. The game's name is
//! part of that picture, so the menu keeps out of the rows that hold it.

use game_core::MenuText;

use crate::overlay::{text_width, Canvas, Colour, CANVAS_HEIGHT, CANVAS_WIDTH};

// snippet: title-band
/// The part of the title picture, from top to bottom, that holds the name of
/// the game, as fractions of its height.
pub const TITLE_BAND: (f32, f32) = (0.38, 0.75);

/// The two dark panels as `[x, y, width, height]` on the canvas: one above the
/// title and one below it.
pub const MENU_PANELS: [[i32; 4]; 2] = [[100, 8, 440, 122], [8, 276, 624, 80]];
// end snippet: title-band

const PANEL: Colour = [0, 0, 0, 175];
const ACTION: Colour = [255, 196, 80, 255];
const TEXT: Colour = [225, 232, 205, 255];
const QUIET: Colour = [165, 170, 150, 255];
/// Where the second column of keys starts, and how far the explanations sit
/// from their key.
const COLUMNS: [i32; 2] = [20, 330];
/// The first column holds the long name of the fire keys.
const KEY_WIDTHS: [i32; 2] = [114, 54];
/// The same for the actions, which are written twice as large.
const ACTION_KEY_WIDTH: i32 = 84;
/// Space between two of the links under the actions.
const LINK_GAP: i32 = 36;
/// Rows of keys are this far apart.
const SHORTCUT_PITCH: i32 = 9;

impl Canvas {
    // snippet: menu-draw
    /// Draws the menu. `title_fallback` writes the name of the game where the
    /// picture would have shown it.
    pub fn draw_menu(&mut self, text: &MenuText, title_fallback: bool) {
        for [x, y, width, height] in MENU_PANELS {
            self.fill_rect(x, y, width, height, PANEL);
        }

        // The actions stand in two columns, keys and what they do, and the
        // block as a whole is centred.
        let parts: Vec<_> = text
            .actions
            .iter()
            .map(|a| a.split_once("  ").unwrap_or((a, "")))
            .collect();
        let widest = parts.iter().map(|p| text_width(p.1, 2)).max().unwrap_or(0);
        let left = (CANVAS_WIDTH as i32 - ACTION_KEY_WIDTH - widest) / 2;
        let mut y = MENU_PANELS[0][1] + 8;
        for (key, does) in parts {
            self.text(left, y, 2, ACTION, key);
            self.text(left + ACTION_KEY_WIDTH, y, 2, TEXT, does);
            y += 18;
        }
        self.draw_links(y, &text.links);
        y += 18;
        self.centred(y + 4, 2, TEXT, &text.size_line);
        self.centred(MENU_PANELS[0][1] + 108, 1, QUIET, &text.best_line);

        let top = MENU_PANELS[1][1] + 6;
        let rows = text.shortcuts.len().div_ceil(2);
        for (i, shortcut) in text.shortcuts.iter().enumerate() {
            let (key, does) = shortcut.split_once("  ").unwrap_or((shortcut, ""));
            let x = COLUMNS[i / rows];
            let y = top + (i % rows) as i32 * SHORTCUT_PITCH;
            self.text(x, y, 1, ACTION, key);
            self.text(x + KEY_WIDTHS[i / rows], y, 1, TEXT, does);
        }
        let bottom = MENU_PANELS[1][1] + MENU_PANELS[1][3] - 12;
        self.centred(bottom, 1, TEXT, text.author);
        let right = CANVAS_WIDTH as i32 - 16 - text_width(&text.version, 1);
        self.text(right, bottom, 1, QUIET, &text.version);

        if title_fallback {
            let middle = (TITLE_BAND.0 + TITLE_BAND.1) / 2.0 * CANVAS_HEIGHT as f32;
            self.centred(middle as i32 - 14, 4, ACTION, "orbiterror.com");
        }
    }
    // end snippet: menu-draw

    // snippet: menu-links
    /// Help, the other language and quitting, side by side on one line: the
    /// panel has no room to give each its own.
    fn draw_links(&mut self, y: i32, links: &[String]) {
        let parts: Vec<_> = links
            .iter()
            .map(|link| link.split_once("  ").unwrap_or((link, "")))
            .collect();
        // Each is its key, one space and what it does.
        let width = |(key, does): &(&str, &str)| text_width(key, 2) + 14 + text_width(does, 2);
        let total: i32 = parts.iter().map(width).sum::<i32>() + LINK_GAP * (parts.len() as i32 - 1);
        let mut x = (CANVAS_WIDTH as i32 - total) / 2;
        for part in &parts {
            self.text(x, y, 2, ACTION, part.0);
            self.text(x + text_width(part.0, 2) + 14, y, 2, TEXT, part.1);
            x += width(part) + LINK_GAP;
        }
    }
    // end snippet: menu-links
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::present::letterbox;
    use game_core::{menu_text, Lang, MazeSize, MenuInfo};

    /// The menu with the longest words and numbers.
    fn longest(lang: Lang) -> MenuText {
        menu_text(&MenuInfo {
            paused_size: Some(MazeSize::new(99).unwrap()),
            next_size: MazeSize::new(101).unwrap(),
            best: Some(4_000_000),
            version: "0.7.0",
            lang,
        })
    }

    /// Every situation the menu can be in, in both languages.
    fn every_menu() -> Vec<MenuText> {
        let size = |tiles| MazeSize::new(tiles).unwrap();
        let mut menus = Vec::new();
        for lang in [Lang::Pt, Lang::En] {
            for paused_size in [None, Some(size(21)), Some(size(99)), Some(size(101))] {
                for next in [21, 99, 101] {
                    for best in [None, Some(4_000_000)] {
                        menus.push(menu_text(&MenuInfo {
                            paused_size,
                            next_size: size(next),
                            best,
                            version: "0.7.0",
                            lang,
                        }));
                    }
                }
            }
        }
        menus
    }

    #[test]
    fn the_panels_never_touch_the_title_in_any_window() {
        for window in [
            (640, 360),
            (1280, 720),
            (1920, 1200),
            (1280, 960),
            (2560, 1080),
            (720, 1280),
            (2752, 1536),
        ] {
            let canvas = letterbox((CANVAS_WIDTH, CANVAS_HEIGHT), window);
            let picture = letterbox((2752, 1536), window);
            let title = (
                picture[1] + TITLE_BAND.0 * picture[3],
                picture[1] + TITLE_BAND.1 * picture[3],
            );
            let scale = canvas[3] / CANVAS_HEIGHT as f32;
            for [_, y, _, height] in MENU_PANELS {
                let top = canvas[1] + y as f32 * scale;
                let bottom = canvas[1] + (y + height) as f32 * scale;
                assert!(
                    bottom <= title.0 || top >= title.1,
                    "{window:?}: panel {top}..{bottom}, title {title:?}"
                );
            }
        }
    }

    fn inside_a_panel(x: i32, y: i32) -> bool {
        MENU_PANELS
            .iter()
            .any(|&[px, py, w, h]| (px..px + w).contains(&x) && (py..py + h).contains(&y))
    }

    #[test]
    fn nothing_is_written_outside_the_panels() {
        let mut canvas = Canvas::default();
        for text in every_menu() {
            canvas.clear();
            canvas.draw_menu(&text, false);
            for y in 0..CANVAS_HEIGHT {
                for x in 0..CANVAS_WIDTH {
                    if canvas.pixel(x, y) != [0; 4] {
                        assert!(inside_a_panel(x as i32, y as i32), "{x},{y}: {text:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_line_fits_its_panel() {
        for text in every_menu() {
            let width = MENU_PANELS[0][2];
            assert!(
                text_width(&text.size_line, 2) <= width,
                "{}",
                text.size_line
            );
            for action in &text.actions {
                let (_, does) = action.split_once("  ").unwrap();
                assert!(ACTION_KEY_WIDTH + text_width(does, 2) <= width, "{action}");
            }
            let links: i32 = text.links.iter().map(|l| text_width(l, 2)).sum();
            assert!(links + LINK_GAP * 2 <= width, "{:?}", text.links);

            let rows = text.shortcuts.len().div_ceil(2);
            for (i, shortcut) in text.shortcuts.iter().enumerate() {
                let (key, does) = shortcut.split_once("  ").unwrap();
                assert!(text_width(key, 1) < KEY_WIDTHS[i / rows], "{key}");
                let end = COLUMNS[i / rows] + KEY_WIDTHS[i / rows] + text_width(does, 1);
                let limit = if i < rows {
                    COLUMNS[1]
                } else {
                    MENU_PANELS[1][0] + MENU_PANELS[1][2]
                };
                assert!(end < limit, "{shortcut}");
            }
        }
    }

    /// The lines of the top panel keep their order and never run together:
    /// between each two there is at least one empty row.
    #[test]
    fn the_lines_of_the_top_panel_stay_apart() {
        for text in every_menu() {
            let mut canvas = Canvas::default();
            canvas.draw_menu(&text, false);
            let [px, py, w, h] = MENU_PANELS[0];
            let written: Vec<bool> = (py..py + h)
                .map(|y| (px..px + w).any(|x| canvas.pixel(x as u32, y as u32) != PANEL))
                .collect();
            let blocks = written.windows(2).filter(|w| !w[0] && w[1]).count();
            // The actions, the links, the size and the best time.
            assert_eq!(blocks, text.actions.len() + 3, "{text:?}");
        }
    }

    #[test]
    fn no_shortcut_touches_the_author_line() {
        let rows = longest(Lang::Pt).shortcuts.len().div_ceil(2) as i32;
        // A row of small letters is 7 pixels high.
        let last = MENU_PANELS[1][1] + 6 + (rows - 1) * SHORTCUT_PITCH + 7;
        let author = MENU_PANELS[1][1] + MENU_PANELS[1][3] - 12;
        assert!(last < author, "{last} {author}");
    }

    #[test]
    fn without_a_picture_the_name_is_written_in_its_place() {
        let mut canvas = Canvas::default();
        canvas.draw_menu(&longest(Lang::En), true);
        let band = (TITLE_BAND.0 * 360.0) as u32..(TITLE_BAND.1 * 360.0) as u32;
        assert!(band
            .clone()
            .any(|y| (0..CANVAS_WIDTH).any(|x| canvas.pixel(x, y) == ACTION)));
    }
}
