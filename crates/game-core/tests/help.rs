//! The help screen: both languages, page by page.

use game_core::help::{layout, pages, Block, Line, HELP_COLUMNS, HELP_ROWS, KEY_COLUMN};
use game_core::{Lang, KEYS};

const FILES: [&str; 2] = [
    include_str!("../src/help/pt.txt"),
    include_str!("../src/help/en.txt"),
];

fn plain(page: &game_core::help::Page) -> String {
    let mut text = page.title.clone();
    for block in &page.blocks {
        text.push('\n');
        match block {
            Block::Paragraph(t) | Block::Item(t) => text.push_str(t),
            Block::Heading(t) => text.push_str(t),
            Block::Key { key, does } => text.push_str(&format!("{key} {does}")),
        }
    }
    text
}

#[test]
fn both_languages_have_the_same_titled_pages() {
    let (pt, en) = (pages(Lang::Pt), pages(Lang::En));
    assert_eq!(pt.len(), 7);
    assert_eq!(en.len(), 7);
    for (a, b) in pt.iter().zip(&en) {
        assert!(!a.title.is_empty() && !b.title.is_empty());
        assert!(!a.blocks.is_empty() && !b.blocks.is_empty());
        assert_ne!(a.title, b.title.to_string() + "?");
    }
}

#[test]
fn every_page_fits_the_panel() {
    for lang in [Lang::Pt, Lang::En] {
        for page in pages(lang) {
            let lines = layout(&page, HELP_COLUMNS, HELP_ROWS)
                .unwrap_or_else(|e| panic!("{lang:?} {:?}: {e:?}", page.title));
            assert!(page.title.chars().count() * 2 <= HELP_COLUMNS);
            for line in lines {
                let width = match &line {
                    Line::Blank => 0,
                    Line::Heading(t) => t.chars().count(),
                    Line::Text { indent, text } => indent + text.chars().count(),
                    Line::Key { key, does } => {
                        assert!(key.chars().count() < KEY_COLUMN, "{key}");
                        KEY_COLUMN + does.chars().count()
                    }
                };
                assert!(width <= HELP_COLUMNS, "{line:?}");
            }
        }
    }
}

#[test]
fn a_page_too_tall_says_so() {
    let page = &pages(Lang::En)[0];
    let error = layout(page, 20, 5).unwrap_err();
    assert_eq!(error.rows, 5);
    assert!(error.needed > 5);
}

#[test]
fn every_number_comes_from_the_game() {
    for file in FILES {
        // Without the placeholders and the names of the function keys, the
        // file holds no digit at all.
        let mut rest = String::new();
        let mut inside = false;
        for c in file.chars() {
            match c {
                '{' => inside = true,
                '}' => inside = false,
                c if !inside => rest.push(c),
                _ => {}
            }
        }
        for key in ["F1", "F2", "F3", "F4"] {
            rest = rest.replace(key, "");
        }
        assert!(!rest.chars().any(|c| c.is_ascii_digit()), "{rest}");
    }
    for lang in [Lang::Pt, Lang::En] {
        for page in pages(lang) {
            let text = plain(&page);
            assert!(!text.contains(['{', '}']), "{text}");
        }
    }
}

#[test]
fn the_numbers_are_those_of_the_game() {
    let en = pages(Lang::En);
    let tools = plain(&en[4]);
    assert!(tools.contains("holds 6 charges") && tools.contains("carry 7"));
    let map = plain(&en[5]);
    assert!(map.contains("from 2 to 6 seconds") && map.contains("for 10 seconds"));
    assert!(map.contains("take 3 charges, up to 6"));
    assert!(plain(&en[1]).contains("4 tiles wider, up to 101"));
    assert!(plain(&en[3]).contains("7 seconds"));
    assert!(plain(&en[6]).contains("last 60 seconds"));
}

#[test]
fn each_topic_is_on_its_page() {
    let topics: [(Lang, [&[&str]; 7]); 2] = [
        (
            Lang::En,
            [
                &[
                    "ORBIT ERROR",
                    "atmosphere",
                    "non-human",
                    "shuttle",
                    "commander",
                ],
                &["red lamp", "countdown", "lantern", "map", "bigger maze"],
                &["F3", "glow stick"],
                &[
                    "biobots",
                    "WORMS",
                    "GOO BLOBS",
                    "head",
                    "stand still",
                    "bolt",
                    "F3",
                ],
                &["RAY GUN", "GLOW STICKS", "LANTERN", "crosshair"],
                &["F2", "blotches", "blinking light", "E to take"],
                &["red", "creaks", "gives up", "best", "music"],
            ],
        ),
        (
            Lang::Pt,
            [
                &[
                    "ORBIT ERROR",
                    "atmosfera",
                    "não humanas",
                    "nave de emergência",
                    "comandante",
                ],
                &[
                    "lâmpada vermelha",
                    "contagem",
                    "lanterna",
                    "mapa",
                    "labirinto maior",
                ],
                &["F3", "bastão"],
                &[
                    "biobots", "VERMES", "BOLHAS", "cabeça", "parado", "raio", "F3",
                ],
                &["PISTOLA", "BASTÕES", "LANTERNA", "mira"],
                &["F2", "manchas", "luz piscando", "aperte E"],
                &["vermelhos", "range", "desiste", "melhor", "música"],
            ],
        ),
    ];
    for (lang, wanted) in topics {
        for (page, words) in pages(lang).iter().zip(wanted) {
            let text = plain(page);
            for word in words {
                assert!(text.contains(word), "{lang:?} {:?}: {word}", page.title);
            }
            assert!(!text.to_lowercase().contains("aliens appear"));
        }
    }
}

#[test]
fn the_key_page_is_built_from_the_table() {
    for lang in [Lang::Pt, Lang::En] {
        let page = &pages(lang)[2];
        let keys: Vec<_> = page
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Key { key, .. } => Some(*key),
                _ => None,
            })
            .collect();
        assert_eq!(keys.len(), KEYS.len());
        for row in KEYS {
            assert!(keys.contains(&row.key), "{}", row.key);
        }
    }
}
