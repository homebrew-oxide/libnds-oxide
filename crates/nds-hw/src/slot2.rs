// SPDX-License-Identifier: Zlib
//! Memory of the GBA slot. Accesses only work while this processor owns the slot, see
//! `calico::gbacart`.

use calico_abi::{
    cp15::CP15_PU_ENABLE,
    mm::{MM_CARTRAM, MM_CARTRAM_SZ, MM_CARTROM, MM_CARTROM_SZ},
};
use calico_hw::{cp15, cpu::IrqGuard};

/// The program did not open the slot, or the console has none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotOpen;

impl core::fmt::Display for NotOpen {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str("the GBA slot is not open")
    }
}

impl core::error::Error for NotOpen {}

/// Runs an access while no other thread can close the slot.
fn access<R>(f: impl FnOnce() -> R) -> Result<R, NotOpen> {
    let _guard = IrqGuard::new();
    // calico maps the slot with this region while it is open.
    let region = cp15::region2();
    if region & CP15_PU_ENABLE == 0 || region & !0xfff != MM_CARTROM {
        return Err(NotOpen);
    }
    Ok(f())
}

fn rom(offset: u32) -> *mut u16 {
    assert!(offset < MM_CARTROM_SZ && offset & 1 == 0);
    (MM_CARTROM + offset) as usize as *mut u16
}

fn ram(offset: u32) -> *mut u8 {
    assert!(offset < MM_CARTRAM_SZ);
    (MM_CARTRAM + offset) as usize as *mut u8
}

/// Reads a halfword of the ROM area. `offset` counts bytes.
#[doc(alias("GBA_BUS", "GBAROM"))]
pub fn read_rom(offset: u32) -> Result<u16, NotOpen> {
    let ptr = rom(offset);
    // SAFETY: the address is mapped, and holds no Rust objects.
    access(|| unsafe { ptr.read_volatile() })
}

/// Writes a halfword to the ROM area, where some cartridges have registers or RAM.
pub fn write_rom(offset: u32, value: u16) -> Result<(), NotOpen> {
    let ptr = rom(offset);
    // SAFETY: as in `read_rom`.
    access(|| unsafe { ptr.write_volatile(value) })
}

/// Reads a byte of the RAM area.
#[doc(alias = "SRAM")]
pub fn read_ram(offset: u32) -> Result<u8, NotOpen> {
    let ptr = ram(offset);
    // SAFETY: as in `read_rom`.
    access(|| unsafe { ptr.read_volatile() })
}

/// Writes a byte to the RAM area.
pub fn write_ram(offset: u32, value: u8) -> Result<(), NotOpen> {
    let ptr = ram(offset);
    // SAFETY: as in `read_rom`.
    access(|| unsafe { ptr.write_volatile(value) })
}
