//! Which movement keys are held down, and which presses wait for a tick.

use game_core::Input;
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, Default)]
pub struct Keys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    left_shift: bool,
    right_shift: bool,
    /// Presses that no tick has seen yet.
    fire: bool,
    pick_up: bool,
    throw: bool,
    toggle_lantern: bool,
}

impl Keys {
    /// Records a key going down or up. Other keys are ignored.
    pub fn set(&mut self, key: KeyCode, down: bool) {
        let held = match key {
            KeyCode::KeyW => &mut self.forward,
            KeyCode::KeyS => &mut self.back,
            KeyCode::KeyA => &mut self.left,
            KeyCode::KeyD => &mut self.right,
            KeyCode::ShiftLeft => &mut self.left_shift,
            KeyCode::ShiftRight => &mut self.right_shift,
            _ => return,
        };
        *held = down;
    }

    // snippet: presses
    /// A key event. Holding a key moves; pressing Space, E or F3 also counts
    /// once. Auto-repeat and releases are not presses.
    pub fn key_event(&mut self, key: KeyCode, down: bool, repeat: bool, playing: bool) {
        self.set(key, down);
        if down && !repeat && playing {
            match key {
                KeyCode::Space => self.fire = true,
                KeyCode::KeyE => self.pick_up = true,
                KeyCode::F3 => self.toggle_lantern = true,
                _ => {}
            }
        }
    }

    /// A left click during a run. With the mouse grabbed it is a shot. With the
    /// mouse free it only asks to grab it, and returns true.
    pub fn click(&mut self, grabbed: bool) -> bool {
        if grabbed {
            self.fire = true;
        }
        !grabbed
    }

    /// A right click during a run, by the same rule: it throws a glow stick,
    /// or only grabs the mouse.
    pub fn right_click(&mut self, grabbed: bool) -> bool {
        if grabbed {
            self.throw = true;
        }
        !grabbed
    }

    /// A tick has seen the presses: they must not count again.
    pub fn consume_presses(&mut self) {
        self.fire = false;
        self.pick_up = false;
        self.throw = false;
        self.toggle_lantern = false;
    }
    // end snippet: presses

    /// Releases everything. Needed when the window loses focus, because the
    /// matching key releases will never arrive.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    // snippet: keys-input
    pub fn input(&self) -> Input {
        let axis = |plus: bool, minus: bool| f32::from(i8::from(plus) - i8::from(minus));
        Input {
            forward: axis(self.forward, self.back),
            strafe: axis(self.right, self.left),
            run: self.left_shift || self.right_shift,
            fire: self.fire,
            pick_up: self.pick_up,
            throw: self.throw,
            toggle_lantern: self.toggle_lantern,
        }
    }
    // end snippet: keys-input
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_movement() {
        let mut keys = Keys::default();
        keys.set(KeyCode::KeyW, true);
        keys.set(KeyCode::KeyA, true);
        keys.set(KeyCode::ShiftRight, true);
        assert_eq!(
            keys.input(),
            Input {
                forward: 1.0,
                strafe: -1.0,
                run: true,
                ..Input::default()
            }
        );
        keys.set(KeyCode::KeyS, true);
        keys.set(KeyCode::KeyD, true);
        assert_eq!(keys.input().forward, 0.0);
        assert_eq!(keys.input().strafe, 0.0);
    }

    /// What the ticks of a few frames see, the way the main loop feeds them.
    fn shots_seen(keys: &mut Keys, ticks_per_frame: &[u32]) -> u32 {
        let mut shots = 0;
        for &ticks in ticks_per_frame {
            for _ in 0..ticks {
                shots += u32::from(keys.input().fire);
                keys.consume_presses();
            }
        }
        shots
    }

    #[test]
    fn one_press_is_one_shot_however_long_the_key_is_held() {
        let mut keys = Keys::default();
        keys.key_event(KeyCode::Space, true, false, true);
        for _ in 0..30 {
            keys.key_event(KeyCode::Space, true, true, true);
        }
        assert_eq!(shots_seen(&mut keys, &[3, 3, 3]), 1);
        keys.key_event(KeyCode::Space, false, false, true);
        assert_eq!(shots_seen(&mut keys, &[3]), 0);
    }

    #[test]
    fn a_press_waits_for_a_frame_that_has_a_tick() {
        let mut keys = Keys::default();
        assert!(!keys.click(true));
        assert_eq!(shots_seen(&mut keys, &[0, 0]), 0);
        assert_eq!(shots_seen(&mut keys, &[2]), 1);
    }

    #[test]
    fn a_click_that_grabs_the_mouse_does_not_fire() {
        let mut keys = Keys::default();
        assert!(keys.click(false));
        assert_eq!(keys.input(), Input::default());
    }

    #[test]
    fn presses_outside_a_run_are_not_kept() {
        let mut keys = Keys::default();
        keys.key_event(KeyCode::Space, true, false, false);
        keys.key_event(KeyCode::KeyE, true, false, false);
        assert_eq!(keys.input(), Input::default());
        keys.key_event(KeyCode::KeyE, true, false, true);
        assert!(keys.input().pick_up && !keys.input().fire);
        keys.clear();
        assert_eq!(keys.input(), Input::default());
    }

    #[test]
    fn the_right_button_throws_once_and_a_free_one_only_grabs() {
        let mut keys = Keys::default();
        assert!(keys.right_click(false));
        assert_eq!(keys.input(), Input::default());
        assert!(!keys.right_click(true));
        assert!(keys.input().throw && !keys.input().fire);
        keys.consume_presses();
        assert!(!keys.input().throw);
    }

    #[test]
    fn the_lantern_switch_is_one_press() {
        let mut keys = Keys::default();
        keys.key_event(KeyCode::F3, true, false, false);
        assert!(!keys.input().toggle_lantern);
        keys.key_event(KeyCode::F3, true, false, true);
        assert!(keys.input().toggle_lantern);
        keys.consume_presses();
        keys.key_event(KeyCode::F3, true, true, true);
        keys.key_event(KeyCode::F3, false, false, true);
        assert!(!keys.input().toggle_lantern);
    }

    #[test]
    fn clear_releases_everything() {
        let mut keys = Keys::default();
        keys.set(KeyCode::KeyW, true);
        keys.set(KeyCode::ShiftLeft, true);
        keys.clear();
        assert_eq!(keys.input(), Input::default());
    }
}
