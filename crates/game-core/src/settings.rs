//! The settings kept between starts, as text. Reading and writing the file is
//! the business of the program around the game.

use crate::text::Lang;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub lang: Lang,
}

// snippet: settings-parse
impl Settings {
    /// Reads one setting per line. Lines it does not know are left alone, so
    /// that a later version can add settings. The second value is true when
    /// the language line is there but cannot be understood.
    pub fn parse(text: &str) -> (Self, bool) {
        let mut settings = Self::default();
        let mut bad = false;
        for line in text.lines() {
            let mut words = line.split_whitespace();
            if words.next() != Some("language") {
                continue;
            }
            match (words.next().and_then(Lang::from_code), words.next()) {
                (Some(lang), None) => settings.lang = lang,
                _ => bad = true,
            }
        }
        (settings, bad)
    }

    pub fn to_text(&self) -> String {
        format!("language {}\n", self.lang.code())
    }
}
// end snippet: settings-parse

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_and_read_back() {
        for lang in [Lang::Pt, Lang::En] {
            let settings = Settings { lang };
            assert_eq!(Settings::parse(&settings.to_text()), (settings, false));
        }
        assert_eq!(Settings { lang: Lang::En }.to_text(), "language en\n");
    }

    #[test]
    fn anything_else_means_portuguese() {
        for text in ["", "volume 3\n", "\u{fffd}\u{fffd}"] {
            assert_eq!(
                Settings::parse(text),
                (Settings::default(), false),
                "{text}"
            );
        }
        for text in ["language\n", "language fr\n", "language en us\n"] {
            assert_eq!(Settings::parse(text), (Settings::default(), true), "{text}");
        }
    }

    #[test]
    fn unknown_lines_are_ignored() {
        let (settings, bad) = Settings::parse("volume 3\r\n  language  en \r\nfuture\n");
        assert_eq!((settings.lang, bad), (Lang::En, false));
    }
}
