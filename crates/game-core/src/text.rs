//! Every word of the menu and of the help screen, in both languages. The
//! station itself (visor, warnings, end messages) speaks only English and has
//! nothing here.

use crate::maze::MazeSize;
use crate::menu::format_best;

/// The languages of the menu and the help screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    /// Brazilian Portuguese, the language of a first start.
    #[default]
    Pt,
    En,
}

impl Lang {
    pub fn other(self) -> Self {
        match self {
            Self::Pt => Self::En,
            Self::En => Self::Pt,
        }
    }

    /// The short name used on the command line and in the settings file.
    pub fn code(self) -> &'static str {
        match self {
            Self::Pt => "pt",
            Self::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "pt" => Some(Self::Pt),
            "en" => Some(Self::En),
            _ => None,
        }
    }
}

// snippet: string-table
/// One row of the table per text, one column per language. A row cannot be
/// written with a language missing, so a forgotten translation does not
/// compile.
macro_rules! table {
    ($($key:ident: $pt:literal, $en:literal;)*) => {
        /// The name of a text.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Key {
            $($key,)*
        }

        impl Key {
            /// Every key, for the checks that walk the whole table.
            pub const ALL: &[Key] = &[$(Key::$key,)*];
        }

        pub fn text(key: Key, lang: Lang) -> &'static str {
            let (pt, en) = match key {
                $(Key::$key => ($pt, $en),)*
            };
            match lang {
                Lang::Pt => pt,
                Lang::En => en,
            }
        }
    };
}

table! {
    // The actions of the menu.
    Start: "Iniciar", "Start";
    Resume: "Continuar", "Resume";
    GiveUp: "Desistir", "Give up";
    HarderMaze: "Mais difícil: labirinto maior", "Harder: bigger maze";
    LargestMaze: "maior labirinto possível", "largest maze";
    Help: "Ajuda", "Help";
    // The name of the other language, written in that language.
    OtherLanguage: "English", "Português";
    Quit: "Sair", "Quit";
    NoBestYet: "ainda sem melhor tempo", "no best time yet";
    // What each key does.
    DoesStart: "iniciar ou continuar", "start or resume";
    DoesBigger: "mais difícil: labirinto maior", "harder: bigger maze";
    DoesGiveUp: "desistir (partida pausada)", "give up (paused run)";
    DoesHelp: "ajuda", "help";
    DoesLanguage: "idioma", "language";
    DoesMove: "andar", "move";
    DoesRun: "correr", "run";
    DoesLook: "olhar", "look";
    DoesFire: "atirar", "fire";
    DoesThrow: "lançar bastão de luz", "throw glow stick";
    DoesPickUp: "pegar", "pick up";
    DoesMouse: "soltar ou prender o mouse", "release or grab the mouse";
    DoesOverlay: "painel de depuração", "debug overlay";
    DoesMap: "mapa", "map";
    DoesLantern: "lanterna (as bolhas a veem)", "lantern (blobs see it)";
    DoesDust: "poeira", "dust";
    DoesMusic: "ligar ou desligar a música", "music on or off";
    DoesEscape: "menu (na partida) ou sair (no menu)", "menu (in a run) or quit (in the menu)";
    DoesNextPage: "próxima página", "next page";
    DoesPreviousPage: "página anterior", "previous page";
    DoesBack: "voltar ao menu", "back to the menu";
    // The help screen around its pages.
    HelpFooter: "← →  página   H / Esc  voltar", "← →  page   H / Esc  back";
    KeysInMenu: "No menu", "In the menu";
    KeysInRun: "Na partida", "In a run";
    KeysAlways: "Em qualquer lugar", "Everywhere";
    KeysInHelp: "Na ajuda", "In the help";
}
// end snippet: string-table

// snippet: numbered-lines
// Sentences with numbers are written whole for each language: the words of two
// languages do not keep the same order, so they are never glued together.

fn maze(size: MazeSize) -> String {
    let n = size.tiles();
    format!("{n} x {n}")
}

/// The maze of the paused run, if there is one, and of the next new one.
pub fn size_line(lang: Lang, paused: Option<MazeSize>, next: MazeSize) -> String {
    match paused {
        // The paused run keeps its maze; the new size waits for the next one.
        Some(now) if now != next => match lang {
            Lang::Pt => format!("Labirinto {}, próximo {}", maze(now), maze(next)),
            Lang::En => format!("Maze {}, next maze {}", maze(now), maze(next)),
        },
        _ => match lang {
            Lang::Pt => format!("Labirinto {}", maze(next)),
            Lang::En => format!("Maze {}", maze(next)),
        },
    }
}

/// The best time for a size. The figures are the same in both languages, as in
/// the file that keeps them.
pub fn best_line(lang: Lang, best: Option<u32>) -> String {
    match (best, lang) {
        (None, _) => text(Key::NoBestYet, lang).into(),
        (Some(time), Lang::Pt) => format!("melhor tempo {}", format_best(time)),
        (Some(time), Lang::En) => format!("best time {}", format_best(time)),
    }
}

/// The page of the help, counted from one.
pub fn page_counter(page: usize, pages: usize) -> String {
    format!("{} / {pages}", page + 1)
}
// end snippet: numbered-lines

#[cfg(test)]
mod tests {
    use super::*;

    fn size(tiles: u32) -> MazeSize {
        MazeSize::new(tiles).unwrap()
    }

    #[test]
    fn every_key_has_both_languages() {
        for &key in Key::ALL {
            for lang in [Lang::Pt, Lang::En] {
                assert!(!text(key, lang).is_empty(), "{key:?} {lang:?}");
            }
        }
    }

    #[test]
    fn the_other_language_is_named_in_itself() {
        assert_eq!(text(Key::OtherLanguage, Lang::Pt), "English");
        assert_eq!(text(Key::OtherLanguage, Lang::En), "Português");
        assert_eq!(Lang::default(), Lang::Pt);
        for lang in [Lang::Pt, Lang::En] {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
            assert_eq!(lang.other().other(), lang);
        }
    }

    #[test]
    fn lines_with_numbers() {
        let (a, b) = (size(21), size(25));
        assert_eq!(size_line(Lang::Pt, None, a), "Labirinto 21 x 21");
        assert_eq!(
            size_line(Lang::Pt, Some(a), b),
            "Labirinto 21 x 21, próximo 25 x 25"
        );
        assert_eq!(size_line(Lang::En, None, a), "Maze 21 x 21");
        assert_eq!(
            size_line(Lang::En, Some(a), b),
            "Maze 21 x 21, next maze 25 x 25"
        );
        assert_eq!(best_line(Lang::Pt, Some(8342)), "melhor tempo 01:23.42");
        assert_eq!(best_line(Lang::En, Some(8342)), "best time 01:23.42");
        assert_eq!(best_line(Lang::Pt, None), "ainda sem melhor tempo");
        assert_eq!(page_counter(1, 7), "2 / 7");
    }
}
