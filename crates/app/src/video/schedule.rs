//! Which frame of the film is due, and what keeps the time. Nothing here
//! reads a clock or a file, so a slow machine can be played out in a test.

/// After this long without the sound moving, the wall clock takes over.
pub const STALL_SECONDS: f64 = 0.5;

// snippet: master-clock
/// The time of the film. The sound is the master: while it moves, the time is
/// what has been heard. With no sound, or when it stops moving, the seconds of
/// the wall clock are added instead.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    time: f64,
    still: f64,
    wall: bool,
}

impl Clock {
    /// `elapsed` is the real time since the last call; `sound` is how much of
    /// the sound has been played, or `None` if there is none to follow.
    pub fn tick(&mut self, elapsed: f64, sound: Option<f64>) -> f64 {
        match sound {
            Some(played) if !self.wall => {
                if played > self.time {
                    self.time = played;
                    self.still = 0.0;
                } else {
                    self.still += elapsed;
                    self.wall = self.still > STALL_SECONDS;
                }
            }
            // Once on the wall clock, it stays there: time never goes back.
            _ => {
                self.wall = true;
                self.time += elapsed;
            }
        }
        self.time
    }
}
// end snippet: master-clock

// snippet: frame-schedule
/// Picks the frame to show. Frames arrive in order, each with its number and
/// the time it is due. When several are overdue only the last is shown, and
/// the others count as dropped.
#[derive(Debug)]
pub struct Schedule<T> {
    /// A frame that has arrived but is not due yet.
    waiting: Option<(usize, f64, T)>,
    /// The number that the next frame would have if none were lost.
    expected: usize,
    pub shown: usize,
    pub dropped: usize,
}

impl<T> Default for Schedule<T> {
    fn default() -> Self {
        Self {
            waiting: None,
            expected: 0,
            shown: 0,
            dropped: 0,
        }
    }
}

impl<T> Schedule<T> {
    pub fn pick(
        &mut self,
        now: f64,
        mut source: impl FnMut() -> Option<(usize, f64, T)>,
    ) -> Option<T> {
        let mut due = None;
        while let Some(frame) = self.waiting.take().or_else(&mut source) {
            if frame.1 > now {
                self.waiting = Some(frame);
                break;
            }
            due = Some(frame);
        }
        let (number, _, picture) = due?;
        self.dropped += number.saturating_sub(self.expected);
        self.expected = number + 1;
        self.shown += 1;
        Some(picture)
    }

    /// At the end of the film: frames that never made it to the screen.
    pub fn finish(&mut self, frames: usize) {
        self.dropped += frames.saturating_sub(self.expected);
        self.expected = frames;
    }
}
// end snippet: frame-schedule

#[cfg(test)]
mod tests {
    use super::*;

    const FPS: f64 = 24.0;

    /// A source that hands over at most `per_call` frames each time the screen
    /// asks, as a slow decoder would.
    fn play(frames: usize, per_call: usize, screen: f64) -> (Vec<usize>, Schedule<usize>) {
        let mut schedule = Schedule::default();
        let mut next = 0;
        let mut shown = Vec::new();
        let mut now = 0.0;
        while now <= frames as f64 / FPS {
            let mut left = per_call;
            let picked = schedule.pick(now, || {
                if next == frames || left == 0 {
                    return None;
                }
                left -= 1;
                next += 1;
                Some((next - 1, (next - 1) as f64 / FPS, next - 1))
            });
            if let Some(frame) = picked {
                // Never early.
                assert!(frame as f64 / FPS <= now + 1e-9);
                // With a quick source, never more than one frame behind.
                if per_call < 8 {
                    assert!(now - (frame as f64 / FPS) < 1.0 / FPS + 1e-9);
                }
                shown.push(frame);
            }
            now += 1.0 / screen;
        }
        schedule.finish(frames);
        (shown, schedule)
    }

    #[test]
    fn a_quick_machine_shows_every_frame_on_time() {
        let (shown, schedule) = play(48, 3, 60.0);
        assert_eq!(shown, (0..48).collect::<Vec<_>>());
        assert_eq!((schedule.shown, schedule.dropped), (48, 0));
    }

    #[test]
    fn a_slow_screen_drops_frames_and_keeps_time() {
        let (shown, schedule) = play(48, 8, 10.0);
        assert!(shown.len() < 25 && shown.windows(2).all(|w| w[0] < w[1]));
        // The last one shown is close to the end: the film did not slow down.
        assert!(*shown.last().unwrap() >= 44);
        assert_eq!(schedule.shown + schedule.dropped, 48);
    }

    #[test]
    fn missing_frames_are_counted() {
        let mut schedule = Schedule::default();
        let mut frames = vec![(5, 0.5, ()), (2, 0.2, ())];
        assert_eq!(schedule.pick(1.0, || frames.pop()), Some(()));
        // Frames 0, 1, 3, 4 never came, and 2 was overtaken by 5.
        assert_eq!((schedule.shown, schedule.dropped), (1, 5));
        schedule.finish(8);
        assert_eq!(schedule.dropped, 7);
    }

    #[test]
    fn the_clock_follows_the_sound() {
        let mut clock = Clock::default();
        assert_eq!(clock.tick(0.1, Some(0.0)), 0.0);
        assert_eq!(clock.tick(0.1, Some(0.05)), 0.05);
        assert_eq!(clock.tick(0.1, Some(0.05)), 0.05);
        assert_eq!(clock.tick(0.1, Some(0.2)), 0.2);
    }

    #[test]
    fn a_sound_that_stops_hands_over_to_the_wall_clock() {
        let mut clock = Clock::default();
        clock.tick(0.1, Some(1.0));
        for _ in 0..6 {
            clock.tick(0.1, Some(1.0));
        }
        let time = clock.tick(0.25, Some(1.0));
        assert!((time - 1.25).abs() < 1e-9, "{time}");
        // The sound coming back late does not move the time back.
        assert!(clock.tick(0.25, Some(1.1)) > time);
    }

    #[test]
    fn with_no_sound_the_wall_clock_counts() {
        let mut clock = Clock::default();
        for _ in 0..10 {
            clock.tick(0.1, None);
        }
        assert!((clock.tick(0.0, None) - 1.0).abs() < 1e-9);
    }
}
