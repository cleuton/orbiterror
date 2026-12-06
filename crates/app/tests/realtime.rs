//! The audio thread must never wait for memory. This counts every allocation
//! and every release made while the mixer works.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::mpsc::sync_channel;
use std::sync::Arc;

use app::audio::mixer::{Mixer, MusicSlot};
use app::audio::music::MusicTrack;
use app::audio::video::VideoSound;
use app::audio::Command;
use common::{quiet, RATE};
use game_core::{Breathing, Buzz, Crawl, DeathCause, GameState, SoundEvent, SoundKind, Vec2};

// snippet: counting-allocator
thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static CALLS: Cell<usize> = const { Cell::new(0) };
}
// end snippet: counting-allocator

struct Counter;

fn count() {
    if COUNTING.get() {
        CALLS.set(CALLS.get() + 1);
    }
}

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        count();
        System.dealloc(pointer, layout);
    }
}

#[global_allocator]
static ALLOCATOR: Counter = Counter;

#[test]
fn receiving_and_rendering_never_touch_the_heap() {
    let slot = MusicSlot::default();
    slot.set(Some(MusicTrack {
        samples: vec![1000; 2000],
        rate: 44_100,
    }))
    .unwrap();
    let mut mixer = Mixer::new(RATE, Arc::clone(&slot));
    let (sender, receiver) = sync_channel::<Command>(256);

    let kinds = [
        SoundKind::Footstep { left: true },
        SoundKind::Spark { seconds: 0.3 },
        SoundKind::Creak,
        SoundKind::Scratch,
        SoundKind::Escaped,
        SoundKind::Destroyed,
        SoundKind::Shot,
        SoundKind::Impact,
        SoundKind::DryClick,
        SoundKind::PickUp,
        SoundKind::Charge { seconds: 0.5 },
        SoundKind::Bolt,
        SoundKind::WormBurst,
        SoundKind::BiobotDeath,
        SoundKind::StickThrow,
        SoundKind::StickBounce,
        SoundKind::StickLight,
        SoundKind::PlayerDeath,
    ];
    let mut buffer = [[0.0f32; 2]; 256];
    for round in 0..1000u32 {
        let mut frame = quiet();
        frame.run = round / 300;
        frame.music_on = round % 100 < 60;
        frame.paused = round % 90 > 60;
        frame.state = if round % 300 > 250 {
            GameState::Destroyed
        } else if round % 300 > 200 {
            GameState::Died {
                cause: DeathCause::Blob,
            }
        } else {
            GameState::Playing
        };
        let crawl = |i: u32| {
            Some(Crawl {
                id: round / 40 + i,
                position: Vec2::new(2.0, i as f32),
                walls: round % 3,
                chasing: round % 7 > 3,
            })
        };
        frame.ambience.worms = [crawl(0), crawl(1)];
        frame.ambience.blobs = [crawl(2), crawl(3)];
        frame.ambience.hum = 1.0;
        frame.ambience.roar = 0.5;
        frame.ambience.breathing = Breathing {
            period_seconds: 2.0,
            level: 0.2,
        };
        for (i, buzz) in frame.ambience.buzz.iter_mut().enumerate() {
            *buzz = Some(Buzz {
                lamp: round / 50 + i as u32,
                position: Vec2::new(2.0, i as f32),
                level: 0.8,
                walls: round % 4,
            });
        }
        sender.try_send(Command::Frame(frame)).unwrap();
        for i in 0..3 {
            sender
                .try_send(Command::Play(SoundEvent {
                    kind: kinds[(round + i) as usize % kinds.len()],
                    position: (round % 2 == 0).then_some(Vec2::new(3.0, 1.0)),
                    walls: i,
                    variation: round * 7 + i,
                }))
                .unwrap();
        }

        COUNTING.set(true);
        while let Ok(command) = receiver.try_recv() {
            mixer.command(command);
        }
        mixer.render(&mut buffer);
        COUNTING.set(false);
    }
    assert_eq!(CALLS.get(), 0, "heap calls on the audio path");

    // The opening film: its sound arrives, plays, is skipped and let go. The
    // program still holds it, so the mixer gives no memory back.
    let sound = VideoSound::new(MusicTrack {
        samples: vec![1000; 4000],
        rate: 44_100,
    });
    for skipped in [false, true] {
        let mut frame = quiet();
        frame.cutscene = true;
        sender.try_send(Command::Frame(frame)).unwrap();
        sender.try_send(Command::Video(Arc::clone(&sound))).unwrap();
        COUNTING.set(true);
        while let Ok(command) = receiver.try_recv() {
            mixer.command(command);
        }
        if skipped {
            mixer.command(Command::Frame(quiet()));
        }
        for _ in 0..40 {
            mixer.render(&mut buffer);
        }
        COUNTING.set(false);
        assert_eq!(Arc::strong_count(&sound), 1);
    }
    assert_eq!(CALLS.get(), 0, "heap calls while the film plays");
}
