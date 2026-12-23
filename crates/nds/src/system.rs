// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2010 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Power, screens, firmware and the clock.

use calico::pm;

pub use nds_common::system::*;

/// Hardware blocks for [`power_on`] (`POWCNT_*`).
#[doc(alias = "PM_Bits")]
pub use calico::abi::pm::arm9 as power;
/// Gives power to blocks from [`power`].
#[doc(alias = "powerOn")]
pub use calico::pm::power_on;

#[doc(alias = "powerOff")]
pub use calico::pm::power_off;

#[doc(alias = "lcdSwap")]
pub use calico::pm::swap_lcds;

/// Selects the screen for the main engine.
#[doc(alias("lcdMainOnTop", "lcdMainOnBottom"))]
pub use calico::pm::set_lcd_layout;

#[doc(alias = "readFirmware")]
pub use calico::pm::read_nvram;

pub use nds_hw::clock::set_fast as set_fast_clock;

/// Turns the console off. The DSi restarts instead.
#[doc(alias = "systemShutDown")]
pub fn shut_down() -> ! {
    pm::clear_jump_target();
    pm::exit(0)
}
