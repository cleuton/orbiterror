//! The words of the menu, for each situation it can be in.

use crate::keys::{KeyWhen, KEYS};
use crate::maze::MazeSize;
use crate::text::{best_line, size_line, text, Key, Lang};

pub const AUTHOR_LINE: &str = "(c) 2026 cleutonsampaio.com";

/// What the menu needs to know.
#[derive(Clone, Copy, Debug)]
pub struct MenuInfo<'a> {
    /// Size of the paused run's maze; `None` when there is no run.
    pub paused_size: Option<MazeSize>,
    /// Size of the next new maze.
    pub next_size: MazeSize,
    /// Best time for `next_size`, in hundredths of a second.
    pub best: Option<u32>,
    pub version: &'a str,
    pub lang: Lang,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuText {
    pub actions: Vec<String>,
    /// Help, the other language and quitting: shown side by side.
    pub links: Vec<String>,
    pub size_line: String,
    pub best_line: String,
    /// The keys that act during a run, and those that act everywhere.
    pub shortcuts: Vec<String>,
    pub author: &'static str,
    pub version: String,
}

/// Minutes, seconds and hundredths, as in `01:23.40`.
pub fn format_best(hundredths: u32) -> String {
    format!(
        "{:02}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

// snippet: menu-text
pub fn menu_text(info: &MenuInfo) -> MenuText {
    let lang = info.lang;
    // A key, two spaces and what it does: the drawing splits them again.
    let line = |key: &str, does: Key| format!("{key}  {}", text(does, lang));
    let paused = info.paused_size.is_some();
    let mut actions = vec![line("Enter", if paused { Key::Resume } else { Key::Start })];
    if paused {
        actions.push(line("G", Key::GiveUp));
    }
    actions.push(if info.next_size.tiles() < MazeSize::MAX {
        line("B", Key::HarderMaze)
    } else {
        line("B", Key::LargestMaze)
    });

    MenuText {
        actions,
        links: vec![
            line("H", Key::Help),
            line("L", Key::OtherLanguage),
            line("Esc", Key::Quit),
        ],
        size_line: size_line(lang, info.paused_size, info.next_size),
        best_line: best_line(lang, info.best),
        shortcuts: KEYS
            .iter()
            .filter(|k| matches!(k.when, KeyWhen::Run | KeyWhen::Always))
            .map(|k| line(k.key, k.does))
            .collect(),
        author: AUTHOR_LINE,
        version: format!("v{}", info.version),
    }
}
// end snippet: menu-text

#[cfg(test)]
mod tests {
    use super::*;

    fn size(tiles: u32) -> MazeSize {
        MazeSize::new(tiles).unwrap()
    }

    fn all_lines(text: &MenuText) -> String {
        let mut lines = text.actions.clone();
        lines.extend(text.links.clone());
        lines.push(text.size_line.clone());
        lines.push(text.best_line.clone());
        lines.extend(text.shortcuts.clone());
        lines.push(text.author.into());
        lines.push(text.version.clone());
        lines.join("\n")
    }

    fn first_start(lang: Lang) -> MenuText {
        menu_text(&MenuInfo {
            paused_size: None,
            next_size: size(21),
            best: None,
            version: "0.7.0",
            lang,
        })
    }

    #[test]
    fn without_a_run_in_both_languages() {
        let en = first_start(Lang::En);
        assert_eq!(en.actions, ["Enter  Start", "B  Harder: bigger maze"]);
        assert_eq!(en.links, ["H  Help", "L  Português", "Esc  Quit"]);
        assert_eq!(en.size_line, "Maze 21 x 21");
        assert_eq!(en.best_line, "no best time yet");

        let pt = first_start(Lang::Pt);
        assert_eq!(
            pt.actions,
            ["Enter  Iniciar", "B  Mais difícil: labirinto maior"]
        );
        assert_eq!(pt.links, ["H  Ajuda", "L  English", "Esc  Sair"]);
        assert_eq!(pt.size_line, "Labirinto 21 x 21");
        assert_eq!(pt.best_line, "ainda sem melhor tempo");

        for text in [en, pt] {
            assert_eq!(text.author, "(c) 2026 cleutonsampaio.com");
            assert_eq!(text.version, "v0.7.0");
            assert_eq!(text.shortcuts.len(), 13);
        }
    }

    #[test]
    fn every_situation_has_every_line() {
        let sizes = [None, Some(size(21)), Some(size(99)), Some(size(101))];
        for lang in [Lang::Pt, Lang::En] {
            for paused_size in sizes {
                for next in [21, 99, 101] {
                    for best in [None, Some(8340)] {
                        let shown = menu_text(&MenuInfo {
                            paused_size,
                            next_size: size(next),
                            best,
                            version: "0.7.0",
                            lang,
                        });
                        let lines = all_lines(&shown);
                        let has = |key: &str, does: Key| {
                            lines.contains(&format!("{key}  {}", text(does, lang)))
                        };
                        let paused = paused_size.is_some();
                        assert!(has("Enter", if paused { Key::Resume } else { Key::Start }));
                        assert_eq!(has("G", Key::GiveUp), paused);
                        assert_eq!(has("B", Key::LargestMaze), next == 101);
                        assert_eq!(has("B", Key::HarderMaze), next < 101);
                        assert!(has("H", Key::Help) && has("Esc", Key::Quit));
                        assert!(has("L", Key::OtherLanguage));
                        assert!(lines.contains(&size_line(lang, paused_size, size(next))));
                        assert!(lines.contains(&best_line(lang, best)));
                        assert!(lines.contains(AUTHOR_LINE));
                        for key in KEYS {
                            if matches!(key.when, KeyWhen::Run | KeyWhen::Always) {
                                assert!(has(key.key, key.does), "{}", key.key);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_two_languages_share_only_names_and_numbers() {
        let (pt, en) = (first_start(Lang::Pt), first_start(Lang::En));
        for (a, b) in pt
            .actions
            .iter()
            .chain(&pt.links)
            .chain(&pt.shortcuts)
            .chain([&pt.size_line, &pt.best_line])
            .zip(
                en.actions
                    .iter()
                    .chain(&en.links)
                    .chain(&en.shortcuts)
                    .chain([&en.size_line, &en.best_line]),
            )
        {
            assert_ne!(a, b);
        }
    }
}
