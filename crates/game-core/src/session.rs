//! The screens of the game and the way from one to the next. The menu is the
//! hub: the game starts there and every run ends back there.
//!
//! Nothing here opens a window or makes random seeds. The session is told what
//! happened and answers with what the program around it should do.

use crate::best::{hundredths_from_ticks, BestTimes};
use crate::death::DeathCause;
use crate::game::{Game, GameState};
use crate::help;
use crate::maze::MazeSize;
use crate::player::Input;
use crate::text::Lang;
use crate::timestep::STEP_SECONDS;

// snippet: message-times
/// The end message ignores keys for this long, so that a key held during play
/// does not skip it.
pub const GUARD_TICKS: u32 = 60;
/// After this long the menu comes back by itself.
pub const TIMEOUT_TICKS: u32 = 480;
// end snippet: message-times
/// Each press of the key makes the next maze this many tiles wider.
pub const SIZE_STEP: u32 = 4;

// snippet: screen
/// What is on the screen. A paused run is the menu with a game behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Screen {
    /// The film shown when the game is launched.
    Cutscene,
    Menu,
    /// The briefing, read from the menu.
    Help {
        page: usize,
    },
    Playing,
    /// The run is over: the break-up, if there is one, and then the message.
    Ending {
        message_ticks: u32,
        result: RunResult,
    },
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Escaped,
    Destroyed,
    GaveUp,
    /// A worm or a blob got the astronaut.
    Died {
        cause: DeathCause,
    },
}

/// What the end message tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunResult {
    pub outcome: Outcome,
    /// Time played, without the time spent in the menu.
    pub run_seconds: f64,
    /// Whole seconds that were left on the countdown.
    pub remaining_seconds: u32,
    /// Best time for this size, in hundredths of a second.
    pub best: Option<u32>,
    pub new_best: bool,
}
// end snippet: screen

// snippet: event-effect
/// Something the player or the window did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Enter,
    Space,
    Escape,
    GiveUp,
    Bigger,
    /// A mouse button.
    Click,
    FocusLost,
    /// Open or leave the help screen.
    Help,
    /// Switch between the two languages.
    Language,
    NextPage,
    PreviousPage,
    /// The film is over, or there is none to show after all.
    CutsceneEnded,
}

/// Something the program around the session has to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Make a new game of this size and hand it to `begin`.
    StartRun(MazeSize),
    /// Back into the paused run.
    Resume,
    /// The run is now paused behind the menu.
    Pause,
    /// The run is over and gone.
    ShowMenu,
    SaveBestTimes,
    /// The film is over: its sound and its memory can go.
    EndCutscene,
    SaveSettings,
    Quit,
}
// end snippet: event-effect

#[derive(Clone, Debug)]
pub struct Session {
    screen: Screen,
    next_size: MazeSize,
    run: Option<Game>,
    best: BestTimes,
    /// The language of the menu and the help.
    lang: Lang,
    /// How many pages the help has, in Portuguese and in English.
    help_pages: [usize; 2],
}

impl Session {
    /// A session in the menu, with no run, in Portuguese.
    pub fn new(next_size: MazeSize, best: BestTimes) -> Self {
        Self {
            screen: Screen::Menu,
            next_size,
            run: None,
            best,
            lang: Lang::default(),
            help_pages: [Lang::Pt, Lang::En].map(|lang| help::pages(lang).len()),
        }
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// For the language read from the settings, or given on the command line.
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    pub fn help_pages(&self) -> usize {
        self.help_pages[match self.lang {
            Lang::Pt => 0,
            Lang::En => 1,
        }]
    }

    /// Starts with the film instead of the menu. Only before the first run.
    pub fn start_cutscene(&mut self) {
        if self.run.is_none() && self.screen == Screen::Menu {
            self.screen = Screen::Cutscene;
        }
    }

    /// True on every screen where a run, if there is one, waits: nothing of it
    /// moves and nothing of it is heard.
    pub fn run_held(&self) -> bool {
        matches!(
            self.screen,
            Screen::Cutscene | Screen::Menu | Screen::Help { .. }
        )
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// The run being played, paused or ending.
    pub fn game(&self) -> Option<&Game> {
        self.run.as_ref()
    }

    pub fn game_mut(&mut self) -> Option<&mut Game> {
        self.run.as_mut()
    }

    pub fn next_size(&self) -> MazeSize {
        self.next_size
    }

    pub fn best(&self) -> &BestTimes {
        &self.best
    }

    /// Replaces the table, for example with the one read from a file.
    pub fn set_best(&mut self, best: BestTimes) {
        self.best = best;
    }

    /// True once the end message is up: at once, except after the countdown,
    /// when the break-up plays first.
    pub fn message_shown(&self) -> bool {
        match self.screen {
            Screen::Ending { result, .. } => match result.outcome {
                Outcome::Destroyed => self.run.as_ref().is_some_and(Game::destruction_finished),
                Outcome::Died { .. } => self.run.as_ref().is_some_and(Game::death_finished),
                Outcome::Escaped | Outcome::GaveUp => true,
            },
            _ => false,
        }
    }

    // snippet: station-shown
    /// True while the station itself is on the screen: during a run, and while
    /// it breaks up. The hand and the gun are part of that picture.
    pub fn station_shown(&self) -> bool {
        match self.screen {
            Screen::Cutscene | Screen::Menu | Screen::Help { .. } => false,
            Screen::Playing => true,
            Screen::Ending { .. } => !self.message_shown(),
        }
    }

    /// The crosshair belongs to a run in progress.
    pub fn crosshair_shown(&self) -> bool {
        self.screen == Screen::Playing
    }
    // end snippet: station-shown

    /// Takes the new game that `Effect::StartRun` asked for.
    pub fn begin(&mut self, game: Game) {
        self.run = Some(game);
        self.screen = Screen::Playing;
    }

    // snippet: transitions
    /// The whole table of what each screen does with each event. Anything not
    /// listed does nothing.
    pub fn handle(&mut self, event: Event) -> Option<Effect> {
        match (self.screen, event) {
            // Only Escape, or its own end, leaves the film.
            (Screen::Cutscene, Event::Escape | Event::CutsceneEnded) => {
                self.screen = Screen::Menu;
                Some(Effect::EndCutscene)
            }
            (Screen::Menu, Event::Help) => {
                self.screen = Screen::Help { page: 0 };
                None
            }
            (Screen::Menu, Event::Language) => {
                self.lang = self.lang.other();
                Some(Effect::SaveSettings)
            }
            (Screen::Help { page }, Event::NextPage | Event::Enter) => {
                let last = self.help_pages().saturating_sub(1);
                self.screen = Screen::Help {
                    page: (page + 1).min(last),
                };
                None
            }
            (Screen::Help { page }, Event::PreviousPage) => {
                self.screen = Screen::Help {
                    page: page.saturating_sub(1),
                };
                None
            }
            // The same page, in the other language.
            (Screen::Help { .. }, Event::Language) => {
                self.lang = self.lang.other();
                Some(Effect::SaveSettings)
            }
            (Screen::Help { .. }, Event::Escape | Event::Help) => {
                self.screen = Screen::Menu;
                None
            }
            (Screen::Menu, Event::Enter) => match self.run {
                None => Some(Effect::StartRun(self.next_size)),
                Some(_) => {
                    self.screen = Screen::Playing;
                    Some(Effect::Resume)
                }
            },
            (Screen::Menu, Event::GiveUp) => {
                if let Some(game) = &mut self.run {
                    game.give_up();
                    self.end(Outcome::GaveUp, false);
                }
                None
            }
            (Screen::Menu, Event::Bigger) => {
                self.grow();
                None
            }
            (Screen::Menu, Event::Escape) => Some(Effect::Quit),
            (Screen::Playing, Event::Escape | Event::FocusLost) => {
                self.screen = Screen::Menu;
                Some(Effect::Pause)
            }
            (
                Screen::Ending { message_ticks, .. },
                Event::Enter | Event::Space | Event::Escape | Event::Click,
            ) if message_ticks >= GUARD_TICKS => Some(self.close()),
            _ => None,
        }
    }
    // end snippet: transitions

    // snippet: session-tick
    /// One sixtieth of a second. In the menu, in the help and during the film
    /// nothing at all moves.
    pub fn tick(&mut self, input: Input) -> Option<Effect> {
        match self.screen {
            Screen::Cutscene | Screen::Menu | Screen::Help { .. } => None,
            Screen::Playing => {
                let game = self.run.as_mut()?;
                game.tick(input);
                match game.state() {
                    GameState::Playing => None,
                    GameState::Escaped => self.escaped(),
                    GameState::Destroyed => {
                        self.end(Outcome::Destroyed, false);
                        None
                    }
                    GameState::GaveUp => {
                        self.end(Outcome::GaveUp, false);
                        None
                    }
                    GameState::Died { cause } => {
                        self.end(Outcome::Died { cause }, false);
                        None
                    }
                }
            }
            Screen::Ending {
                message_ticks,
                result,
            } => {
                if !self.message_shown() {
                    // Only the break-up or the death still has something to move.
                    self.run.as_mut()?.tick(input);
                    return None;
                }
                let message_ticks = message_ticks + 1;
                if message_ticks >= TIMEOUT_TICKS {
                    return Some(self.close());
                }
                self.screen = Screen::Ending {
                    message_ticks,
                    result,
                };
                None
            }
        }
    }
    // end snippet: session-tick

    // snippet: grow
    /// A bigger maze for the next run, up to the largest one. It never changes
    /// in any other way.
    fn grow(&mut self) {
        let tiles = (self.next_size.tiles() + SIZE_STEP).min(MazeSize::MAX);
        self.next_size = MazeSize::new(tiles).unwrap_or(self.next_size);
    }
    // end snippet: grow

    // snippet: escaped-best
    /// Only an escape counts for the best times.
    fn escaped(&mut self) -> Option<Effect> {
        let game = self.run.as_ref()?;
        let size = game.maze.size();
        let time = hundredths_from_ticks(game.elapsed_ticks());
        let new_best = self.best.record(size, time);
        self.end(Outcome::Escaped, new_best);
        new_best.then_some(Effect::SaveBestTimes)
    }
    // end snippet: escaped-best

    fn end(&mut self, outcome: Outcome, new_best: bool) {
        let Some(game) = &self.run else {
            return;
        };
        self.screen = Screen::Ending {
            message_ticks: 0,
            result: RunResult {
                outcome,
                run_seconds: game.elapsed_ticks() as f64 * STEP_SECONDS,
                remaining_seconds: game.remaining_seconds(),
                best: self.best.get(game.maze.size()),
                new_best,
            },
        };
    }

    /// Leaves the end message: the run is dropped.
    fn close(&mut self) -> Effect {
        self.run = None;
        self.screen = Screen::Menu;
        Effect::ShowMenu
    }
}
