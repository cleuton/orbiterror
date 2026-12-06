//! The help screen: its text, read from two plain files, and the way that text
//! is laid out in lines for a panel of a given size.

use crate::biobots::MAX_CHASE;
use crate::breaking::LAST_SECONDS;
use crate::gun::{MAX_CHARGES, REFILL_CHARGES};
use crate::keys::{KeyWhen, KEYS};
use crate::map::{LOAD_MAX_TICKS, LOAD_MIN_TICKS, SHOWN_TICKS};
use crate::maze::MazeSize;
use crate::session::SIZE_STEP;
use crate::sticks::GLOW_STICKS;
use crate::text::{text, Key, Lang};
use crate::timestep::STEP_SECONDS;

const PORTUGUESE: &str = include_str!("help/pt.txt");
const ENGLISH: &str = include_str!("help/en.txt");

/// The width of a page, in characters.
pub const HELP_COLUMNS: usize = 92;
/// The height of a page under its title, in lines.
pub const HELP_ROWS: usize = 28;
/// The column where the explanation of a key starts.
pub const KEY_COLUMN: usize = 22;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Paragraph(String),
    /// A line of a list.
    Item(String),
    /// The name of a group of keys.
    Heading(&'static str),
    Key {
        key: &'static str,
        does: &'static str,
    },
}

/// One line as it goes to the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Blank,
    Heading(String),
    Text { indent: usize, text: String },
    Key { key: String, does: String },
}

/// A page that does not fit its panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooTall {
    pub needed: usize,
    pub rows: usize,
}

// snippet: help-placeholders
/// The numbers of the game that the help may quote, by the name written
/// between braces in the text files. The files hold no digits of their own, so
/// the help cannot disagree with the game.
fn numbers() -> [(&'static str, u32); 10] {
    let seconds = |ticks: u32| (f64::from(ticks) * STEP_SECONDS).round() as u32;
    [
        ("charges", u32::from(MAX_CHARGES)),
        ("refill", u32::from(REFILL_CHARGES)),
        ("sticks", u32::from(GLOW_STICKS)),
        ("map_wait_min", seconds(LOAD_MIN_TICKS)),
        ("map_wait_max", seconds(LOAD_MAX_TICKS)),
        ("map_shown", seconds(SHOWN_TICKS)),
        ("last_seconds", LAST_SECONDS as u32),
        ("chase", seconds(MAX_CHASE)),
        ("size_step", SIZE_STEP),
        ("largest", MazeSize::MAX),
    ]
}

fn fill(source: &str) -> String {
    let mut filled = source.to_string();
    for (name, value) in numbers() {
        filled = filled.replace(&format!("{{{name}}}"), &value.to_string());
    }
    filled
}
// end snippet: help-placeholders

// snippet: help-format
/// Pages are separated by `---`. A line starting with `# ` is the title, `- `
/// starts a list item, a blank line ends a paragraph, and `{keys}` stands for
/// the table of keys. There is nothing else to learn.
fn parse(source: &str, lang: Lang) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut page = Page {
        title: String::new(),
        blocks: Vec::new(),
    };
    // True while the next line still belongs to the last paragraph or item.
    let mut open = false;
    for line in fill(source).lines().map(str::trim) {
        if line == "---" {
            pages.push(std::mem::replace(
                &mut page,
                Page {
                    title: String::new(),
                    blocks: Vec::new(),
                },
            ));
            open = false;
        } else if let Some(title) = line.strip_prefix("# ") {
            page.title = title.into();
            open = false;
        } else if let Some(item) = line.strip_prefix("- ") {
            page.blocks.push(Block::Item(item.into()));
            open = true;
        } else if line == "{keys}" {
            page.blocks.extend(key_blocks(lang));
            open = false;
        } else if line.is_empty() {
            open = false;
        } else {
            match page.blocks.last_mut() {
                Some(Block::Paragraph(text) | Block::Item(text)) if open => {
                    text.push(' ');
                    text.push_str(line);
                }
                _ => page.blocks.push(Block::Paragraph(line.into())),
            }
            open = true;
        }
    }
    pages.push(page);
    pages
}
// end snippet: help-format

/// The table of keys, group by group, from the same table the menu uses.
fn key_blocks(lang: Lang) -> Vec<Block> {
    let mut blocks = Vec::new();
    for (title, when) in [
        (Key::KeysInMenu, KeyWhen::Menu),
        (Key::KeysInRun, KeyWhen::Run),
        (Key::KeysAlways, KeyWhen::Always),
        (Key::KeysInHelp, KeyWhen::Help),
    ] {
        blocks.push(Block::Heading(text(title, lang)));
        blocks.extend(KEYS.iter().filter(|k| k.when == when).map(|k| Block::Key {
            key: k.key,
            does: text(k.does, lang),
        }));
    }
    blocks
}

/// The help in one language.
pub fn pages(lang: Lang) -> Vec<Page> {
    match lang {
        Lang::Pt => parse(PORTUGUESE, lang),
        Lang::En => parse(ENGLISH, lang),
    }
}

// snippet: help-wrap
/// Breaks a text at its spaces into lines of at most `width` characters.
/// Characters are counted, not bytes: "ç" takes two bytes and one place.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut length = 0;
    for word in text.split_whitespace() {
        let word_length = word.chars().count();
        if length > 0 && length + 1 + word_length > width {
            lines.push(std::mem::take(&mut line));
            length = 0;
        }
        if length > 0 {
            line.push(' ');
            length += 1;
        }
        line.push_str(word);
        length += word_length;
    }
    if length > 0 {
        lines.push(line);
    }
    lines
}

/// The lines of a page under its title, or how tall it would have been.
/// Blocks are set apart by a blank line, except items of a list and keys of a
/// group.
pub fn layout(page: &Page, columns: usize, rows: usize) -> Result<Vec<Line>, TooTall> {
    let mut lines = Vec::new();
    let mut previous: Option<&Block> = None;
    for block in &page.blocks {
        let joined = matches!(
            (previous, block),
            (Some(Block::Item(_)), Block::Item(_))
                | (
                    Some(Block::Heading(_) | Block::Key { .. }),
                    Block::Key { .. }
                )
        );
        if previous.is_some() && !joined {
            lines.push(Line::Blank);
        }
        match block {
            Block::Paragraph(text) => {
                lines.extend(
                    wrap(text, columns)
                        .into_iter()
                        .map(|text| Line::Text { indent: 0, text }),
                );
            }
            // The mark stands out to the left of the item's lines.
            Block::Item(text) => {
                for (i, text) in wrap(text, columns - 2).into_iter().enumerate() {
                    lines.push(match i {
                        0 => Line::Text {
                            indent: 0,
                            text: format!("· {text}"),
                        },
                        _ => Line::Text { indent: 2, text },
                    });
                }
            }
            Block::Heading(title) => lines.push(Line::Heading((*title).into())),
            Block::Key { key, does } => lines.push(Line::Key {
                key: (*key).into(),
                does: (*does).into(),
            }),
        }
        previous = Some(block);
    }
    if lines.len() > rows {
        return Err(TooTall {
            needed: lines.len(),
            rows,
        });
    }
    Ok(lines)
}
// end snippet: help-wrap
