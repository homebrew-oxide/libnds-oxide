// SPDX-License-Identifier: Zlib
//! Functions of the whole system.

use calico::{abi::lcd::dispstat_lyc, cpu::IrqGuard, regs::REG_DISPSTAT};

/// Prints to the debug window of an emulator.
#[doc(alias("nocashWrite", "nocashMessage"))]
pub use calico::debug::EmulatorOutput;
/// Lets the power light blink.
#[doc(alias = "ledBlink")]
pub use calico::pm::set_power_led;

/// Bits of the display status register (`DISPSTAT_*`).
#[doc(alias = "DISP_BITS")]
pub use calico::abi::lcd as display_status;

/// Sets the line for the VCOUNT interrupt without turning the interrupt on.
#[doc(alias = "SetYtrigger")]
pub fn set_vcount_line(line: u32) {
    let _guard = IrqGuard::new();
    let mask = calico::abi::lcd::DISPSTAT_LYC_MASK as u16;
    REG_DISPSTAT.modify(|status| status & !mask | dispstat_lyc(line) as u16);
}
