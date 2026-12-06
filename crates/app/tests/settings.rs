//! The settings file, in a folder of its own for each test.

use std::path::PathBuf;

use app::platform::settings_path;
use app::settings::SettingsFile;
use game_core::{Lang, Settings};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("orbiterror-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn it_lives_next_to_the_best_times() {
    let best = PathBuf::from("/data/orbiterror/best-times.txt");
    assert_eq!(
        settings_path(&best),
        PathBuf::from("/data/orbiterror/settings.txt")
    );
    assert_eq!(
        settings_path(&PathBuf::from("times.txt")),
        PathBuf::from("settings.txt")
    );
}

#[test]
fn saved_and_loaded() {
    let folder = folder("settings");
    let file = SettingsFile::new(Some(folder.join("settings.txt")));
    assert_eq!(file.load().lang, Lang::Pt);
    // Loading writes nothing.
    assert!(!folder.exists());
    assert!(file.save(&Settings { lang: Lang::En }));
    assert_eq!(file.load().lang, Lang::En);
    std::fs::write(folder.join("settings.txt"), [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(file.load().lang, Lang::Pt);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn nowhere_to_keep_them_is_not_a_failure() {
    let file = SettingsFile::new(None);
    assert!(!file.save(&Settings { lang: Lang::En }));
    assert_eq!(file.load().lang, Lang::Pt);
}
