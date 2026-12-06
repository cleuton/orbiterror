//! No letter of the menu or the help may come out as a question mark.

use game_core::help::{layout, pages, Line, HELP_COLUMNS, HELP_ROWS};
use game_core::text::{best_line, page_counter, size_line};
use game_core::{menu_text, text, Key, Lang, MazeSize, MenuInfo, KEYS};
use renderer::font::glyph;

fn check(what: &str) {
    for c in what.chars() {
        assert!(c == '?' || glyph(c) != glyph('?'), "{c:?} in {what:?}");
    }
}

#[test]
fn every_text_of_both_languages_has_its_letters() {
    let size = |tiles| MazeSize::new(tiles).unwrap();
    for lang in [Lang::Pt, Lang::En] {
        for &key in Key::ALL {
            check(text(key, lang));
        }
        for key in KEYS {
            check(key.key);
        }
        for paused in [None, Some(size(21))] {
            for next in [21, 101] {
                for best in [None, Some(8342)] {
                    check(&size_line(lang, paused, size(next)));
                    check(&best_line(lang, best));
                    let menu = menu_text(&MenuInfo {
                        paused_size: paused,
                        next_size: size(next),
                        best,
                        version: "0.7.0",
                        lang,
                    });
                    menu.actions
                        .iter()
                        .chain(&menu.links)
                        .chain(&menu.shortcuts)
                        .chain([&menu.size_line, &menu.best_line, &menu.version])
                        .for_each(|line| check(line));
                    check(menu.author);
                }
            }
        }
        let pages = pages(lang);
        for (i, page) in pages.iter().enumerate() {
            check(&page.title);
            check(&page_counter(i, pages.len()));
            for line in layout(page, HELP_COLUMNS, HELP_ROWS).unwrap() {
                match line {
                    Line::Blank => {}
                    Line::Heading(t) | Line::Text { text: t, .. } => check(&t),
                    Line::Key { key, does } => {
                        check(&key);
                        check(&does);
                    }
                }
            }
        }
    }
}
