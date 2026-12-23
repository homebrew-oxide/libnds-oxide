// SPDX-License-Identifier: Zlib
//! Clock of the ARM9.

use calico_hw::{cpu::IrqGuard, regs::REG_SCFG_CLK};
use core::arch::global_asm;

// The processor must not fetch code over the bus while its clock changes.
global_asm!(
    ".section .itcm.nds_clock, \"ax\", %progbits",
    ".arm",
    ".balign 4",
    ".global __nds_write_clock",
    ".type __nds_write_clock, %function",
    "__nds_write_clock:",
    "strh r1, [r0]",
    "mov r2, #8",
    "1: subs r2, r2, #1",
    "bge 1b",
    "bx lr",
    ".size __nds_write_clock, . - __nds_write_clock",
);

unsafe extern "C" {
    fn __nds_write_clock(register: u32, value: u32);
}

/// Sets the clock of the ARM9 to 134 MHz (`true`) or 67 MHz, and returns the old setting. Only DSi
/// mode has the faster one.
#[doc(alias = "setCpuClock")]
pub fn set_fast(fast: bool) -> bool {
    let _guard = IrqGuard::new();
    let old = REG_SCFG_CLK.read();
    let new = old & !1 | u16::from(fast);
    if new != old {
        // SAFETY: the function writes a valid value to the register.
        unsafe { __nds_write_clock(REG_SCFG_CLK.addr(), new.into()) };
    }
    old & 1 != 0
}
