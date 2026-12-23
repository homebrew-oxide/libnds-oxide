// SPDX-License-Identifier: Zlib
//! Registers of the serial port, a remnant of the GBA.

use calico_hw::regs::Reg;

macro_rules! regs {
    ($($(#[$meta:meta])* $name:ident: $ty:ty = $offset:expr;)*) => {
        $(
            $(#[$meta])*
            // SAFETY: the port only shifts bits in and out of these registers.
            pub const $name: Reg<$ty> = unsafe { Reg::at($offset) };
        )*
    };
}

regs! {
    REG_SIOCNT: u16 = 0x128;
    SIO_DATA8: u8 = 0x12a;
    SIO_DATA32: u32 = 0x120;
    /// Value for the other consoles
    SIO_MULTI_SEND: u16 = 0x12a;
}

/// What each of up to four consoles sent.
#[doc(alias("SIO_MULTI_0", "SIO_MULTI_1", "SIO_MULTI_2", "SIO_MULTI_3"))]
pub const fn sio_multi(console: usize) -> Reg<u16> {
    assert!(console < 4);
    // SAFETY: the port only writes to these registers.
    unsafe { Reg::at(0x120 + 2 * console as u32) }
}
