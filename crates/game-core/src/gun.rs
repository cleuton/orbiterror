//! The ray gun: how many charges it holds and when the trigger does something.

// snippet: gun-constants
/// Charges the gun holds. A run starts with it full.
pub const MAX_CHARGES: u8 = 6;
/// Charges that one refill gives, never above the full gun.
pub const REFILL_CHARGES: u8 = 3;
/// Ticks between two shots: 0.35 s.
pub const SHOT_COOLDOWN_TICKS: u32 = 21;
/// How long the things that come with a shot last, in ticks.
pub const FLASH_TICKS: u32 = 4;
pub const BEAM_TICKS: u32 = 3;
pub const IMPACT_TICKS: u32 = 6;
pub const RECOIL_TICKS: u32 = 9;
/// How long the visor warns after a dry click.
pub const EMPTY_TICKS: u32 = 60;
// end snippet: gun-constants

/// What one press of the trigger did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Shot,
    /// No charge left: only a click.
    Dry,
    /// The gun is still recharging from the last shot.
    Ignored,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gun {
    charges: u8,
    cooldown: u32,
    since_shot: Option<u32>,
    empty_ticks: u32,
}

impl Default for Gun {
    fn default() -> Self {
        Self {
            charges: MAX_CHARGES,
            cooldown: 0,
            since_shot: None,
            empty_ticks: 0,
        }
    }
}

impl Gun {
    pub fn charges(&self) -> u8 {
        self.charges
    }

    /// Ticks since the last shot: 0 on the tick of the shot itself.
    pub fn since_shot(&self) -> Option<u32> {
        self.since_shot
    }

    /// Ticks the empty warning still has to show.
    pub fn empty_ticks(&self) -> u32 {
        self.empty_ticks
    }

    // snippet: gun-trigger
    /// One tick passes.
    pub fn tick(&mut self) {
        self.cooldown = self.cooldown.saturating_sub(1);
        self.empty_ticks = self.empty_ticks.saturating_sub(1);
        self.since_shot = self.since_shot.map(|ticks| ticks.saturating_add(1));
    }

    /// The trigger was pressed once.
    pub fn pull(&mut self) -> Trigger {
        if self.cooldown > 0 {
            return Trigger::Ignored;
        }
        if self.charges == 0 {
            self.empty_ticks = EMPTY_TICKS;
            return Trigger::Dry;
        }
        self.charges -= 1;
        self.cooldown = SHOT_COOLDOWN_TICKS;
        self.since_shot = Some(0);
        Trigger::Shot
    }

    /// Takes the charges of a refill. A full gun takes nothing.
    pub fn refill(&mut self) -> bool {
        if self.charges >= MAX_CHARGES {
            return false;
        }
        self.charges = (self.charges + REFILL_CHARGES).min(MAX_CHARGES);
        self.empty_ticks = 0;
        true
    }
    // end snippet: gun-trigger
}
