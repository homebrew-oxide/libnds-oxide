// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2010 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Buttons and the touch screen.

use calico::{keypad, touch};

pub use nds_core::input::*;

/// Position of the pen on the touch screen.
#[doc(alias = "touchPosition")]
pub use calico::touch::TouchData;
/// Where the pen touches the screen, if it does.
pub use calico::touch::read as touch;

/// Buttons that are down right now, with [`KEY_TOUCH`] while the pen touches the screen.
#[doc(alias = "keysCurrent")]
pub fn current() -> u32 {
    let touched = if touch::read().is_some() { KEY_TOUCH } else { 0 };
    u32::from(keypad::state()) | touched
}

/// Reads the buttons. Call this once per frame.
#[doc(alias = "scanKeys")]
pub fn scan(buttons: &mut Buttons) {
    buttons.update(current());
}
