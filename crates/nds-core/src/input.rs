// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Christian Auby (DesktopMan), Dave Murphy (WinterMute)
//! Buttons with automatic repetition.

pub use calico_abi::keypad::*;

#[doc(alias = "KEY_LID")]
pub use calico_abi::keypad::KEY_HINGE as KEY_CLOSED;

/// Bit for the touch screen, next to those of the buttons.
pub const KEY_TOUCH: u32 = 1 << 14;

/// Buttons as `KEY_*` bits, compared with the previous time that they were read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Buttons {
    state: Keypad,
    repeated: u16,
    delay: u8,
    interval: u8,
    count: u8,
}

impl Default for Buttons {
    fn default() -> Self {
        Self::new()
    }
}

impl Buttons {
    /// Buttons repeat after 30 updates, and every 15 from then on.
    pub const fn new() -> Self {
        Self { state: Keypad::new(), repeated: 0, delay: 30, interval: 15, count: 30 }
    }

    /// Takes over which buttons are held now.
    pub fn update(&mut self, held: u32) {
        self.state.update(held as u16);
        if self.delay != 0 {
            if self.state.cur != self.state.old {
                self.count = self.delay;
                self.repeated = self.state.down();
            }
            self.count = self.count.wrapping_sub(1);
            if self.count == 0 {
                self.count = self.interval;
                self.repeated = self.state.cur;
            }
        }
    }

    #[doc(alias = "keysHeld")]
    pub const fn held(&self) -> u32 {
        self.state.held() as u32
    }

    /// Buttons that were pressed since the previous update.
    #[doc(alias = "keysDown")]
    pub const fn down(&self) -> u32 {
        self.state.down() as u32
    }

    /// Buttons that were released since the previous update.
    #[doc(alias = "keysUp")]
    pub const fn up(&self) -> u32 {
        self.state.up() as u32
    }

    /// Buttons that were pressed or repeated since the last call.
    #[doc(alias = "keysDownRepeat")]
    pub fn take_repeated(&mut self) -> u32 {
        core::mem::take(&mut self.repeated).into()
    }

    /// Sets how many updates pass until held buttons repeat for the first time, and between the
    /// following times. A delay of 0 switches this off.
    #[doc(alias = "keysSetRepeat")]
    pub fn set_repeat(&mut self, delay: u8, interval: u8) {
        *self = Self { state: self.state, repeated: 0, delay, interval, count: delay };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_held_buttons() {
        let mut buttons = Buttons::new();
        buttons.set_repeat(3, 2);
        let mut seen = alloc::vec::Vec::new();
        for held in [0, 1, 1, 1, 1, 1, 3, 3, 3, 2, 2, 0, 0, 0] {
            buttons.update(held);
            seen.push((buttons.down(), buttons.up(), buttons.take_repeated()));
        }
        let repeated = [0, 1, 0, 1, 0, 1, 2, 0, 3, 0, 0, 0, 0, 0];
        assert!(seen.iter().map(|(_, _, repeated)| *repeated).eq(repeated));
        assert_eq!((seen[1].0, seen[6].0, seen[9].1, seen[11].1), (1, 2, 1, 2));
        assert_eq!((buttons.held(), buttons.take_repeated()), (0, 0));

        buttons.set_repeat(0, 2);
        for _ in 0..300 {
            buttons.update(1);
        }
        assert_eq!((buttons.held(), buttons.take_repeated()), (1, 0));
    }

    #[test]
    fn holds_every_key() {
        let all = KEY_MASK | KEY_MASK_EXT | KEY_TOUCH;
        let mut buttons = Buttons::new();
        buttons.update(all);
        assert_eq!((buttons.held(), buttons.down()), (all, all));
    }

    #[test]
    fn repeats_after_half_a_second() {
        let mut buttons = Buttons::new();
        let updates = (0..80).filter(|_| {
            buttons.update(1);
            buttons.take_repeated() != 0
        });
        assert!(updates.eq([0, 29, 44, 59, 74]));
    }
}
