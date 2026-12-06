//! Best escape times, one for each maze size, and how they are written as text.
//!
//! The text has one line per size, for example `21 83.42`. Reading and writing
//! the file is the job of the program around this.

use std::collections::BTreeMap;

use crate::maze::MazeSize;

/// Times are kept as whole hundredths of a second, so that writing and reading
/// them back never changes them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BestTimes(BTreeMap<u32, u32>);

/// A run of this many ticks (60 a second), in hundredths of a second.
pub fn hundredths_from_ticks(ticks: u64) -> u32 {
    u32::try_from((ticks * 100 + 30) / 60).unwrap_or(u32::MAX)
}

// snippet: best-line
/// A line such as `21 83.42`, or `None` if it is not one.
fn read_line(line: &str) -> Option<(u32, u32)> {
    let mut words = line.split_whitespace();
    let (size, seconds) = (words.next()?, words.next()?);
    if words.next().is_some() {
        return None;
    }
    let size = MazeSize::new(size.parse().ok()?).ok()?.tiles();
    let hundredths = (seconds.parse::<f64>().ok()? * 100.0).round();
    // This also turns away "NaN", which is not inside any range.
    (1.0..=f64::from(u32::MAX))
        .contains(&hundredths)
        .then_some((size, hundredths as u32))
}
// end snippet: best-line

impl BestTimes {
    // snippet: best-parse
    /// Reads the text, skipping lines that make no sense. Also returns how many
    /// were skipped.
    pub fn parse(text: &str) -> (Self, usize) {
        let mut times = Self::default();
        let mut skipped = 0;
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            match read_line(line) {
                Some((size, hundredths)) => {
                    times.keep_faster(size, hundredths);
                }
                None => skipped += 1,
            }
        }
        (times, skipped)
    }
    // end snippet: best-parse

    // snippet: best-record
    fn keep_faster(&mut self, size: u32, hundredths: u32) -> bool {
        let faster = self.0.get(&size).is_none_or(|&old| hundredths < old);
        if faster {
            self.0.insert(size, hundredths);
        }
        faster
    }

    /// Notes an escape. True if it is a new best for that size.
    pub fn record(&mut self, size: MazeSize, hundredths: u32) -> bool {
        self.keep_faster(size.tiles(), hundredths)
    }
    // end snippet: best-record

    pub fn get(&self, size: MazeSize) -> Option<u32> {
        self.0.get(&size.tiles()).copied()
    }

    // snippet: best-text
    /// The whole table as text, smallest size first.
    pub fn to_text(&self) -> String {
        self.0
            .iter()
            .map(|(size, time)| format!("{size} {}.{:02}\n", time / 100, time % 100))
            .collect()
    }
    // end snippet: best-text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(tiles: u32) -> MazeSize {
        MazeSize::new(tiles).unwrap()
    }

    #[test]
    fn writing_and_reading_back_changes_nothing() {
        let mut times = BestTimes::default();
        assert!(times.record(size(25), 12_005));
        assert!(times.record(size(21), 8_342));
        assert_eq!(times.to_text(), "21 83.42\n25 120.05\n");
        assert_eq!(BestTimes::parse(&times.to_text()), (times, 0));
    }

    #[test]
    fn only_a_faster_time_replaces_the_best() {
        let mut times = BestTimes::default();
        assert!(times.record(size(21), 500));
        assert!(!times.record(size(21), 500));
        assert!(!times.record(size(21), 501));
        assert!(times.record(size(21), 499));
        assert_eq!(times.get(size(21)), Some(499));
        assert_eq!(times.get(size(25)), None);
    }

    #[test]
    fn bad_lines_are_skipped_and_counted() {
        let bad = "21\n20 5.0\n3 5.0\n103 5.0\n21 -4\n21 0\n21 NaN\n21 inf\n21 5 6\nhello\n";
        let (times, skipped) = BestTimes::parse(bad);
        assert_eq!((times, skipped), (BestTimes::default(), 10));
        let (times, skipped) = BestTimes::parse("\n  \n21 9.5\nx\n21 7.25\n21 8\n");
        assert_eq!(skipped, 1);
        assert_eq!(times.get(size(21)), Some(725));
    }

    #[test]
    fn ticks_become_hundredths() {
        assert_eq!(hundredths_from_ticks(60), 100);
        assert_eq!(hundredths_from_ticks(1), 2);
        assert_eq!(hundredths_from_ticks(5005), 8342);
    }
}
