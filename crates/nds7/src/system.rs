// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2010 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Power management.

use calico::{pmic, spi};

pub use calico::abi::pmic::*;
pub use nds_common::system::*;

#[doc(alias = "REG_CONSOLEID")]
pub use calico::regs::REG_OTP_CID;

#[doc(alias = "ARM7_power")]
pub use calico::abi::pmic::PmicRegister;

/// Gives power to blocks from `calico::abi::pm::arm7` (`POWCNT_*`).
#[doc(alias = "powerOn")]
pub use calico::pm::power_on;

#[doc(alias = "powerOff")]
pub use calico::pm::power_off;

/// Settings of the light behind the screens of a DS Lite, for [`PmicRegister::BacklightLevel`].
#[doc(alias = "BACKLIGHT_LEVELS")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum BacklightLevel {
    #[doc(alias = "BACKLIGHT_LOW")]
    Low = 0,
    #[doc(alias = "BACKLIGHT_MED")]
    Medium = 1,
    #[doc(alias = "BACKLIGHT_HIGH")]
    High = 2,
    #[doc(alias = "BACKLIGHT_MAX")]
    Max = 3,
}

/// Bits of [`PmicRegister::Control`] that select how the power light blinks, from 0 to 3.
#[doc(alias = "PM_LED_CONTROL")]
pub const fn led_control(mode: u8) -> u8 {
    (mode & 3) << 4
}

#[doc(alias = "writePowerManagement")]
pub fn write_power_register(register: PmicRegister, value: u8) {
    pmic::write(&mut spi::lock(), register, value);
}

#[doc(alias = "readPowerManagement")]
pub fn read_power_register(register: PmicRegister) -> u8 {
    pmic::read(&mut spi::lock(), register)
}
