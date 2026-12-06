//! What the helmet visor shows: the time left before the station burns up,
//! the state of the gun and the glow sticks left.

use crate::gun::{EMPTY_TICKS, MAX_CHARGES};

/// Colour of the figures in the visor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudColour {
    /// A minute or more is left.
    Amber,
    /// Less than a minute: red, blinking between these two.
    RedLit,
    RedDim,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hud {
    /// Minutes and seconds, as in `1:05`.
    pub text: String,
    pub colour: HudColour,
}

/// Half a blink, in ticks: two blinks a second.
const BLINK_TICKS: u32 = 15;
/// Below this many seconds shown, the figures turn red.
const WARNING_SECONDS: u32 = 60;

// snippet: hud
/// The visor for this many ticks left. Seconds are rounded up, so `0:00` only
/// shows when the time is really over.
pub fn hud(remaining_ticks: u32) -> Hud {
    let seconds = remaining_ticks.div_ceil(60);
    let colour = if seconds >= WARNING_SECONDS {
        HudColour::Amber
    } else if (remaining_ticks / BLINK_TICKS) % 2 == 1 {
        HudColour::RedLit
    } else {
        HudColour::RedDim
    };
    Hud {
        text: format!("{}:{:02}", seconds / 60, seconds % 60),
        colour,
    }
}
// end snippet: hud

/// What the visor says near a refill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    PickUp,
    /// A refill is in reach, but the gun is full.
    Full,
}

/// What the visor shows about the gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GunHud {
    /// Lit cells, one for each charge.
    pub cells: u8,
    /// The empty warning: `Some(true)` in the bright half of its blink.
    pub empty: Option<bool>,
    pub hint: Option<Hint>,
}

/// What the visor shows about the glow sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StickHud {
    /// Lit marks, one for each stick left.
    pub marks: u8,
    /// A throw with an empty belt: the warning.
    pub empty: bool,
}

// snippet: stick-hud
pub fn stick_hud(left: u8, empty_ticks: u32) -> StickHud {
    StickHud {
        marks: left,
        empty: empty_ticks > 0,
    }
}
// end snippet: stick-hud

// snippet: gun-hud
pub fn gun_hud(charges: u8, empty_ticks: u32, refill_in_reach: bool) -> GunHud {
    GunHud {
        cells: charges,
        empty: (empty_ticks > 0).then(|| {
            ((EMPTY_TICKS - empty_ticks.min(EMPTY_TICKS)) / BLINK_TICKS).is_multiple_of(2)
        }),
        hint: refill_in_reach.then_some(if charges >= MAX_CHARGES {
            Hint::Full
        } else {
            Hint::PickUp
        }),
    }
}
// end snippet: gun-hud

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_for_each_charge() {
        for charges in 0..=6 {
            assert_eq!(gun_hud(charges, 0, false).cells, charges);
        }
    }

    #[test]
    fn the_empty_warning_blinks_for_a_second() {
        assert_eq!(gun_hud(0, 0, false).empty, None);
        let states: Vec<_> = (1..=EMPTY_TICKS)
            .rev()
            .map(|ticks| gun_hud(0, ticks, false).empty.unwrap())
            .collect();
        assert_eq!(states.len(), 60);
        assert!(states[0]);
        assert_eq!(states.windows(2).filter(|w| w[0] != w[1]).count(), 3);
    }

    #[test]
    fn the_hint_depends_on_the_reach_and_the_charges() {
        assert_eq!(gun_hud(2, 0, true).hint, Some(Hint::PickUp));
        assert_eq!(gun_hud(6, 0, true).hint, Some(Hint::Full));
        assert_eq!(gun_hud(2, 0, false).hint, None);
    }

    #[test]
    fn minutes_and_seconds() {
        for (seconds, text) in [
            (0, "0:00"),
            (59, "0:59"),
            (60, "1:00"),
            (899, "14:59"),
            (3600, "60:00"),
            (4230, "70:30"),
        ] {
            assert_eq!(hud(seconds * 60).text, text);
        }
    }

    #[test]
    fn a_part_of_a_second_counts_as_a_whole_one() {
        assert_eq!(hud(1).text, "0:01");
        assert_eq!(hud(61).text, "0:02");
    }

    #[test]
    fn amber_down_to_one_minute_then_red() {
        assert_eq!(hud(3600).colour, HudColour::Amber);
        assert_eq!(hud(3541).colour, HudColour::Amber);
        assert_eq!(hud(3540).text, "0:59");
        assert_ne!(hud(3540).colour, HudColour::Amber);
    }

    #[test]
    fn red_blinks_twice_a_second() {
        let colours: Vec<_> = (0..120).map(|t| hud(t).colour).collect();
        for half in colours.chunks(15) {
            assert!(half.iter().all(|&c| c == half[0]));
        }
        let changes = colours.windows(2).filter(|w| w[0] != w[1]).count();
        assert_eq!(changes, 7);
    }
}
