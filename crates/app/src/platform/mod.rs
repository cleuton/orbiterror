//! Everything that differs between the places the game can run. The rest of
//! the code only calls what is listed here.

mod audio;
mod desktop;
mod files;

pub use audio::AudioOutput;
pub use desktop::{
    find_video, grab_mouse, micros, random_seed, read_music, read_video, release_mouse,
    window_attributes, VIDEO,
};
pub use files::{
    best_times_path, default_best_times_path, read_splash, read_text, settings_path, write_text,
    System,
};
