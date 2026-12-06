//! Every key of the game, in one table. The menu, the help screen and the
//! `--help` text are all written from it, so they cannot disagree.

use crate::text::Key;

/// On which screens a key acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyWhen {
    Menu,
    Run,
    Always,
    /// On the help screen.
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyHelp {
    pub key: &'static str,
    /// What it does, as a text of both languages. Key names are not translated.
    pub does: Key,
    pub when: KeyWhen,
}

const fn row(key: &'static str, does: Key, when: KeyWhen) -> KeyHelp {
    KeyHelp { key, does, when }
}

// snippet: key-table
pub const KEYS: &[KeyHelp] = &[
    row("Enter", Key::DoesStart, KeyWhen::Menu),
    row("B", Key::DoesBigger, KeyWhen::Menu),
    row("G", Key::DoesGiveUp, KeyWhen::Menu),
    row("H", Key::DoesHelp, KeyWhen::Menu),
    row("L", Key::DoesLanguage, KeyWhen::Menu),
    row("W A S D", Key::DoesMove, KeyWhen::Run),
    row("Shift", Key::DoesRun, KeyWhen::Run),
    row("Mouse", Key::DoesLook, KeyWhen::Run),
    row("Left mouse / Space", Key::DoesFire, KeyWhen::Run),
    row("Right mouse", Key::DoesThrow, KeyWhen::Run),
    row("E", Key::DoesPickUp, KeyWhen::Run),
    row("Tab", Key::DoesMouse, KeyWhen::Run),
    row("F1", Key::DoesOverlay, KeyWhen::Run),
    row("F2", Key::DoesMap, KeyWhen::Run),
    row("F3", Key::DoesLantern, KeyWhen::Run),
    row("F4", Key::DoesDust, KeyWhen::Run),
    row("M", Key::DoesMusic, KeyWhen::Always),
    row("Esc", Key::DoesEscape, KeyWhen::Always),
    row("→ ↓ PgDn Enter", Key::DoesNextPage, KeyWhen::Help),
    row("← ↑ PgUp", Key::DoesPreviousPage, KeyWhen::Help),
    row("H / Esc", Key::DoesBack, KeyWhen::Help),
];
// end snippet: key-table

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_listed_once() {
        let names: Vec<_> = KEYS.iter().map(|k| k.key).collect();
        let wanted = [
            "Enter",
            "B",
            "G",
            "H",
            "L",
            "W A S D",
            "Shift",
            "Mouse",
            "Left mouse / Space",
            "Right mouse",
            "E",
            "Tab",
            "F1",
            "F2",
            "F3",
            "F4",
            "M",
            "Esc",
            "→ ↓ PgDn Enter",
            "← ↑ PgUp",
            "H / Esc",
        ];
        assert_eq!(names, wanted);
    }
}
