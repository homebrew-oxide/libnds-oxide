// SPDX-License-Identifier: Zlib
//! Video memory, palettes and sprite attributes.

use calico_abi::mm::arm9::{MM_OBJRAM, MM_PALRAM, MM_VRAM_BG_A};
use core::cell::UnsafeCell;

mod private {
    pub trait Sealed {}
    impl Sealed for u16 {}
    impl Sealed for u32 {}
}

/// Units that video memory can be written with. It ignores or garbles writes of single bytes.
pub trait Unit: Copy + Into<u32> + private::Sealed + 'static {}
impl Unit for u16 {}
impl Unit for u32 {}

/// Unit of memory that the video hardware uses.
///
/// Reads and writes are always done as a whole. The hardware can change the value at any time, and
/// it reads as anything while no memory is mapped there.
#[repr(transparent)]
pub struct VramCell<T>(UnsafeCell<T>);

// SAFETY: the memory is outside of what the compiler knows about, and every access is a single
// instruction, so other threads and interrupts cannot see half of a value.
unsafe impl<T: Unit> Sync for VramCell<T> {}

impl<T: Unit> VramCell<T> {
    #[inline(always)]
    pub fn get(&self) -> T {
        // SAFETY: cells only exist in video memory, where each bit pattern is a value.
        unsafe { self.0.get().read_volatile() }
    }

    #[inline(always)]
    pub fn set(&self, value: T) {
        // SAFETY: as in `get`.
        unsafe { self.0.get().write_volatile(value) }
    }

    pub(crate) fn as_ptr(&self) -> *mut T {
        self.0.get()
    }
}

/// Combines halfwords to words, which are faster to access.
///
/// # Panics
///
/// Panics if the cells do not start and end at a multiple of 4 bytes.
pub fn as_words(cells: &[VramCell<u16>]) -> &[VramCell<u32>] {
    // SAFETY: both kinds of cells allow any value, and words cover exactly the same memory.
    let (before, words, after) = unsafe { cells.align_to() };
    assert!(before.is_empty() && after.is_empty(), "the cells are not aligned to words");
    words
}

/// # Safety
///
/// The range has to be inside palette, video or sprite memory, and aligned to 2 bytes.
const unsafe fn cells(addr: u32, len: usize) -> &'static [VramCell<u16>] {
    // SAFETY: these regions hold no Rust objects, and always answer reads and writes.
    unsafe { core::slice::from_raw_parts(addr as usize as *const VramCell<u16>, len) }
}

const VRAM_END: u32 = 0x0700_0000;

/// Halfwords of the video memory region. What they show depends on how the banks are mapped.
///
/// # Panics
///
/// Panics if the range is not inside the region, or not aligned to 2 bytes.
pub fn vram(addr: u32, len: usize) -> &'static [VramCell<u16>] {
    assert!((MM_VRAM_BG_A..=VRAM_END).contains(&addr) && addr & 1 == 0);
    assert!(len <= (VRAM_END - addr) as usize / 2);
    // SAFETY: the range was just checked.
    unsafe { cells(addr, len) }
}

/// The 256 colors for the backgrounds of a 2D engine (0 or 1).
#[doc(alias("BG_PALETTE", "BG_PALETTE_SUB"))]
pub const fn background_palette(engine: usize) -> &'static [VramCell<u16>] {
    assert!(engine < 2);
    // SAFETY: each engine has 1 KB of palette memory.
    unsafe { cells(MM_PALRAM + 0x400 * engine as u32, 256) }
}

/// The 256 colors for the sprites of a 2D engine (0 or 1).
#[doc(alias("SPRITE_PALETTE", "SPRITE_PALETTE_SUB"))]
pub const fn sprite_palette(engine: usize) -> &'static [VramCell<u16>] {
    assert!(engine < 2);
    // SAFETY: as in `background_palette`.
    unsafe { cells(MM_PALRAM + 0x200 + 0x400 * engine as u32, 256) }
}

/// Attributes and matrices of the sprites of a 2D engine (0 or 1).
#[doc(alias("OAM", "OAM_SUB"))]
pub const fn sprite_attributes(engine: usize) -> &'static [VramCell<u16>] {
    assert!(engine < 2);
    // SAFETY: each engine has 1 KB of sprite memory.
    unsafe { cells(MM_OBJRAM + 0x400 * engine as u32, 512) }
}
