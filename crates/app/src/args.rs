//! The command line, read by hand: a few options do not need a library.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use game_core::{text, KeyWhen, Lang, MazeSize, KEYS};

const OPTIONS: &str = "\
Usage: orbiterror [options]

  --seed <number>        maze for the first run (random if not given)
  --size <tiles>         starting size: tiles per side, odd, 5 to 101 (default 21)
  --sensitivity <value>  mouse speed, above 0 up to 10 (default 1.0)
  --resolution <w>x<h>   internal image, 64x36 to 3840x2160 (default 640x360)
  --countdown <seconds>  time before the station burns up, 1 to 86400 (default: from the maze)
  --best-times <path>    file for the best times (default: in your data folder)
  --no-biobots           an empty station: no worms and no goo blobs
  --no-cutscene          start on the menu, without the opening film
  --lang <pt|en>         language of the menu and help this time (default: the one saved)
  --debug-map            F2 shows the whole map at once, with no loading and no blotches
  --version              print the version
  --help                 print this text
";

// snippet: usage
/// The help text. The keys come from the same table the menu is written from.
pub fn usage() -> String {
    let mut usage = OPTIONS.to_string();
    for (title, when) in [
        ("In the menu", KeyWhen::Menu),
        ("In a run", KeyWhen::Run),
        ("Everywhere", KeyWhen::Always),
        ("In the help", KeyWhen::Help),
    ] {
        usage.push_str(&format!("\n{title}:\n"));
        for key in KEYS.iter().filter(|key| key.when == when) {
            // The command line speaks English, whatever the menu speaks.
            let does = text::text(key.does, Lang::En);
            usage.push_str(&format!("  {:<18}  {does}\n", key.key));
        }
    }
    usage
}
// end snippet: usage

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub seed: Option<u64>,
    pub size: MazeSize,
    pub sensitivity: f32,
    pub resolution: (u32, u32),
    /// Replaces the countdown that the maze gives.
    pub countdown: Option<u32>,
    /// F2 works as it did in Module 1: instant, whole, toggled.
    pub debug_map: bool,
    /// Runs with nothing alive in the station.
    pub no_biobots: bool,
    /// Replaces the file in the user's data folder.
    pub best_times: Option<PathBuf>,
    /// Starts on the menu.
    pub no_cutscene: bool,
    /// Replaces the saved language, for this time only.
    pub lang: Option<Lang>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seed: None,
            size: MazeSize::default(),
            sensitivity: 1.0,
            resolution: (640, 360),
            countdown: None,
            debug_map: false,
            no_biobots: false,
            best_times: None,
            no_cutscene: false,
            lang: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Run(Config),
    Version,
    Help,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ArgError {
    Unknown(String),
    MissingValue(&'static str),
    Invalid {
        option: &'static str,
        value: String,
        allowed: &'static str,
    },
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(option) => {
                write!(f, "unknown option {option:?} (try --help)")
            }
            Self::MissingValue(option) => write!(f, "{option}: a value is missing"),
            Self::Invalid {
                option,
                value,
                allowed,
            } => write!(f, "{option}: {value:?} is not {allowed}"),
        }
    }
}

/// Reads the arguments that follow the program name.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, ArgError> {
    let mut args = args.into_iter().map(|a| a.to_string_lossy().into_owned());
    let mut config = Config::default();

    while let Some(option) = args.next() {
        let mut value = |name| args.next().ok_or(ArgError::MissingValue(name));
        match option.as_str() {
            "--version" => return Ok(Command::Version),
            "--help" => return Ok(Command::Help),
            "--seed" => {
                config.seed = Some(read(
                    "--seed",
                    value("--seed")?,
                    "a whole number from 0 to 18446744073709551615",
                    |text| text.parse().ok(),
                )?);
            }
            "--size" => {
                config.size = read(
                    "--size",
                    value("--size")?,
                    "an odd number from 5 to 101",
                    |text| MazeSize::new(text.parse().ok()?).ok(),
                )?;
            }
            "--sensitivity" => {
                config.sensitivity = read(
                    "--sensitivity",
                    value("--sensitivity")?,
                    "a number above 0 and at most 10",
                    |text| text.parse().ok().filter(|&s: &f32| s > 0.0 && s <= 10.0),
                )?;
            }
            "--resolution" => {
                config.resolution = read(
                    "--resolution",
                    value("--resolution")?,
                    "a size like 640x360, from 64x36 to 3840x2160",
                    resolution,
                )?;
            }
            "--countdown" => {
                config.countdown = Some(read(
                    "--countdown",
                    value("--countdown")?,
                    "a whole number of seconds from 1 to 86400",
                    |text| text.parse().ok().filter(|s| (1..=86_400).contains(s)),
                )?);
            }
            "--debug-map" => config.debug_map = true,
            "--no-biobots" => config.no_biobots = true,
            "--no-cutscene" => config.no_cutscene = true,
            "--lang" => {
                config.lang = Some(read(
                    "--lang",
                    value("--lang")?,
                    "pt or en",
                    Lang::from_code,
                )?);
            }
            "--best-times" => {
                config.best_times = Some(value("--best-times")?.into());
            }
            _ => return Err(ArgError::Unknown(option)),
        }
    }
    Ok(Command::Run(config))
}

fn read<T>(
    option: &'static str,
    value: String,
    allowed: &'static str,
    convert: impl Fn(&str) -> Option<T>,
) -> Result<T, ArgError> {
    convert(&value).ok_or(ArgError::Invalid {
        option,
        value,
        allowed,
    })
}

fn resolution(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    let (width, height) = (width.parse().ok()?, height.parse().ok()?);
    ((64..=3840).contains(&width) && (36..=2160).contains(&height)).then_some((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(line: &str) -> Result<Command, ArgError> {
        parse(line.split_whitespace().map(OsString::from))
    }

    fn config(line: &str) -> Config {
        match run(line) {
            Ok(Command::Run(config)) => config,
            other => panic!("{line}: {other:?}"),
        }
    }

    fn rejects(line: &str, option: &str) {
        let message = run(line).expect_err(line).to_string();
        assert!(message.contains(option), "{line}: {message}");
    }

    #[test]
    fn defaults() {
        assert_eq!(config(""), Config::default());
        assert_eq!(Config::default().size.tiles(), 21);
    }

    #[test]
    fn each_option() {
        assert_eq!(config("--seed 42").seed, Some(42));
        assert_eq!(config("--seed 18446744073709551615").seed, Some(u64::MAX));
        assert_eq!(config("--size 101").size.tiles(), 101);
        assert_eq!(config("--sensitivity 2.5").sensitivity, 2.5);
        assert_eq!(config("--resolution 1280x720").resolution, (1280, 720));
        assert_eq!(config("--countdown 5").countdown, Some(5));
        assert_eq!(config("--countdown 86400").countdown, Some(86_400));
        assert!(config("--debug-map").debug_map);
        assert!(config("--no-biobots").no_biobots);
        assert!(!config("").no_biobots);
    }

    #[test]
    fn countdown_and_map_defaults() {
        let config = Config::default();
        assert_eq!(config.countdown, None);
        assert!(!config.debug_map);
    }

    #[test]
    fn bad_countdown() {
        rejects("--countdown 0", "--countdown");
        rejects("--countdown -5", "--countdown");
        rejects("--countdown abc", "--countdown");
        rejects("--countdown 86401", "--countdown");
        rejects("--countdown 1.5", "--countdown");
        rejects("--countdown", "--countdown");
    }

    #[test]
    fn version_and_help() {
        assert_eq!(run("--version"), Ok(Command::Version));
        assert_eq!(run("--help"), Ok(Command::Help));
    }

    #[test]
    fn bad_seed() {
        assert_eq!(
            run("--seed abc").unwrap_err().to_string(),
            "--seed: \"abc\" is not a whole number from 0 to 18446744073709551615"
        );
        rejects("--seed -1", "--seed");
        rejects("--seed 18446744073709551616", "--seed");
        rejects("--seed", "--seed");
    }

    #[test]
    fn bad_size() {
        for line in ["--size 20", "--size 3", "--size 103", "--size x", "--size"] {
            rejects(line, "--size");
        }
    }

    #[test]
    fn bad_sensitivity() {
        for value in ["0", "-1", "11", "NaN", "inf", "fast"] {
            rejects(&format!("--sensitivity {value}"), "--sensitivity");
        }
    }

    #[test]
    fn bad_resolution() {
        for value in ["640", "63x360", "640x35", "3841x720", "640x2161", "axb"] {
            rejects(&format!("--resolution {value}"), "--resolution");
        }
    }

    #[test]
    fn the_help_lists_every_key_and_option() {
        let usage = usage();
        for key in KEYS {
            let does = text::text(key.does, Lang::En);
            let line = format!("  {:<18}  {does}", key.key);
            assert!(usage.contains(&line), "{line}");
        }
        for option in [
            "--seed",
            "--size",
            "--countdown",
            "--best-times",
            "--no-biobots",
            "--no-cutscene",
            "--lang",
        ] {
            assert!(usage.contains(option));
        }
    }

    #[test]
    fn best_times_file() {
        assert_eq!(Config::default().best_times, None);
        assert_eq!(
            config("--best-times /tmp/best.txt").best_times,
            Some("/tmp/best.txt".into())
        );
        rejects("--best-times", "--best-times");
    }

    #[test]
    fn film_and_language() {
        assert!(!config("").no_cutscene);
        assert!(config("--no-cutscene").no_cutscene);
        assert_eq!(config("").lang, None);
        assert_eq!(config("--lang pt").lang, Some(Lang::Pt));
        assert_eq!(config("--lang en").lang, Some(Lang::En));
        rejects("--lang fr", "--lang");
        rejects("--lang", "--lang");
    }

    #[test]
    fn unknown_option() {
        rejects("--speed 3", "--speed");
    }
}
