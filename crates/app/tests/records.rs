//! The best-times file, always in a folder of its own under the temporary
//! folder, never in the real one.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use app::platform::{best_times_path, System};
use app::records::BestFile;
use game_core::{BestTimes, MazeSize};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("orbiterror-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn some_times() -> BestTimes {
    let mut times = BestTimes::default();
    times.record(MazeSize::default(), 8342);
    times
}

#[test]
fn saving_makes_the_folder_and_the_next_start_reads_it_back() {
    let folder = Folder::new("save");
    let path = folder.0.join("new").join("deeper").join("best-times.txt");
    let file = BestFile::new(Some(path.clone()));
    assert_eq!(file.load(), BestTimes::default());
    assert!(!path.exists(), "reading must not create the file");
    assert!(file.save(&some_times()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "21 83.42\n");
    assert_eq!(BestFile::new(Some(path)).load(), some_times());
}

#[test]
fn bad_lines_and_bytes_do_not_spoil_the_rest() {
    let folder = Folder::new("bad");
    let path = folder.0.join("best-times.txt");
    std::fs::write(&path, b"garbage\n\xff\xfe\x00\n21 83.42\n20 1\n").unwrap();
    assert_eq!(BestFile::new(Some(path.clone())).load(), some_times());
    std::fs::write(&path, "").unwrap();
    assert_eq!(BestFile::new(Some(path)).load(), BestTimes::default());
}

#[test]
fn a_place_that_cannot_be_written_is_only_reported() {
    let folder = Folder::new("unwritable");
    let blocker = folder.0.join("a-file");
    std::fs::write(&blocker, "x").unwrap();
    // A path below an ordinary file can never be made.
    let file = BestFile::new(Some(blocker.join("best-times.txt")));
    assert_eq!(file.load(), BestTimes::default());
    assert!(!file.save(&some_times()));
    // So is having nowhere at all, and reading a folder.
    assert!(!BestFile::new(None).save(&some_times()));
    assert_eq!(
        BestFile::new(Some(folder.0.clone())).load(),
        BestTimes::default()
    );
}

#[test]
fn each_system_has_its_own_place() {
    let path = |system, vars: &[(&str, &str)]| {
        best_times_path(system, |name| {
            vars.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| OsString::from(v))
        })
    };
    let join = |base: &str, parts: &[&str]| {
        parts
            .iter()
            .fold(Path::new(base).to_path_buf(), |p, part| p.join(part))
    };
    let file = ["orbiterror", "best-times.txt"];
    assert_eq!(
        path(System::Unix, &[("XDG_DATA_HOME", "/x"), ("HOME", "/h")]),
        Some(join("/x", &file))
    );
    for vars in [
        &[("HOME", "/h")][..],
        &[("XDG_DATA_HOME", ""), ("HOME", "/h")][..],
    ] {
        assert_eq!(
            path(System::Unix, vars),
            Some(join(
                "/h",
                &[".local", "share", "orbiterror", "best-times.txt"]
            ))
        );
    }
    assert_eq!(
        path(System::Windows, &[("APPDATA", "C:/data")]),
        Some(join("C:/data", &file))
    );
    assert_eq!(
        path(System::MacOs, &[("HOME", "/h")]),
        Some(join(
            "/h",
            &[
                "Library",
                "Application Support",
                "orbiterror",
                "best-times.txt"
            ]
        ))
    );
    for system in [System::Unix, System::Windows, System::MacOs] {
        assert_eq!(path(system, &[]), None);
        assert_eq!(path(system, &[("HOME", ""), ("APPDATA", "")]), None);
    }
}
