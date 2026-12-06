//! A small random number source that gives the same sequence on every platform.

use rand_chacha::rand_core::{Rng as _, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Seeded generator. Only `next_u32` is taken from the library, so that every
/// other helper is ours and cannot change when a dependency is updated.
#[derive(Clone, Debug)]
pub struct Rng(ChaCha8Rng);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(ChaCha8Rng::seed_from_u64(seed))
    }

    /// An independent sequence for the same seed. Stream 0 is what `new` gives.
    pub fn with_stream(seed: u64, stream: u64) -> Self {
        let mut inner = ChaCha8Rng::seed_from_u64(seed);
        inner.set_stream(stream);
        Self(inner)
    }

    pub fn next_u32(&mut self) -> u32 {
        self.0.next_u32()
    }

    // snippet: below
    /// A number in `0..n`, with every value equally likely.
    ///
    /// The product `x * n` spreads `x` over `n` buckets held in the high half.
    /// A few low products would make some buckets larger, so they are rejected.
    pub fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0, "below(0) has no possible result");
        let threshold = n.wrapping_neg() % n;
        loop {
            let product = u64::from(self.next_u32()) * u64::from(n);
            if product as u32 >= threshold {
                return (product >> 32) as u32;
            }
        }
    }
    // end snippet: below

    /// A number in `lo..hi`.
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        // 24 random bits fill the precision of an f32.
        let unit = (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32;
        lo + (hi - lo) * unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_repeats() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn streams_differ() {
        let (mut a, mut b) = (Rng::new(7), Rng::with_stream(7, 1));
        assert!((0..8).any(|_| a.next_u32() != b.next_u32()));
    }

    #[test]
    fn below_stays_in_range_and_reaches_every_value() {
        let mut rng = Rng::new(1);
        let mut seen = [false; 5];
        for _ in 0..1000 {
            seen[rng.below(5) as usize] = true;
        }
        assert_eq!(seen, [true; 5]);
        assert_eq!(rng.below(1), 0);
    }

    #[test]
    #[should_panic]
    fn below_zero_panics() {
        Rng::new(1).below(0);
    }

    #[test]
    fn range_f32_stays_in_range() {
        let mut rng = Rng::new(2);
        for _ in 0..1000 {
            let x = rng.range_f32(2.0, 8.0);
            assert!((2.0..8.0).contains(&x));
        }
    }
}
