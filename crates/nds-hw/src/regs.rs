// SPDX-License-Identifier: Zlib
//! Registers that `calico-hw` does not cover.

use calico_abi::io::arm9::*;
use calico_hw::regs::Reg;

macro_rules! regs {
    ($($(#[$meta:meta])* $name:ident: $ty:ty = $offset:expr;)*) => {
        $(
            $(#[$meta])*
            // SAFETY: the 3D engine only reads and writes its own memory.
            pub const $name: Reg<$ty> = unsafe { Reg::at($offset) };
        )*
    };
}

regs! {
    GFX_CONTROL: u16 = IO_DISP3DCNT;
    /// Fewest lines that were ready in advance during the last frame
    #[doc(alias = "GFX_RDLINES_COUNT")]
    GFX_LINES: u32 = 0x320;
    GFX_ALPHA_TEST: u16 = 0x340;
    GFX_CLEAR_COLOR: u32 = 0x350;
    GFX_CLEAR_DEPTH: u16 = 0x354;
    /// Scroll position of the clear image
    #[doc(alias = "GFX_CLRIMAGE_OFFSET")]
    GFX_CLEAR_IMAGE_OFFSET: u16 = 0x356;
    GFX_FOG_COLOR: u32 = 0x358;
    GFX_FOG_OFFSET: u32 = 0x35c;
    /// Takes packed commands and their parameters
    GFX_FIFO: u32 = 0x400;
    GFX_STATUS: u32 = 0x600;
    #[doc(alias = "GFX_POLYGON_RAM_USAGE")]
    GFX_POLYGONS: u16 = 0x604;
    #[doc(alias = "GFX_VERTEX_RAM_USAGE")]
    GFX_VERTICES: u16 = 0x606;
    /// Polygons with less than a pixel are not drawn behind this depth
    GFX_CUTOFF_DEPTH: u16 = 0x610;
}

macro_rules! tables {
    ($($(#[$meta:meta])* $name:ident($i:ident < $count:literal): $ty:ty = $offset:expr;)*) => {
        $(
            $(#[$meta])*
            pub const fn $name($i: usize) -> Reg<$ty> {
                assert!($i < $count);
                // SAFETY: the 3D engine only reads and writes its own memory.
                unsafe { Reg::at($offset) }
            }
        )*
    };
}

tables! {
    /// Outline colors, each for 8 polygon IDs.
    #[doc(alias = "GFX_EDGE_TABLE")]
    gfx_outline(i < 8): u16 = 0x330 + 2 * i as u32;
    #[doc(alias = "GFX_FOG_TABLE")]
    gfx_fog_density(i < 32): u8 = 0x360 + i as u32;
    #[doc(alias = "GFX_TOON_TABLE")]
    gfx_toon(i < 32): u16 = 0x380 + 2 * i as u32;
    /// Transformed vertex: x, y, z, w.
    #[doc(alias("GFX_POS_RESULT", "POINT_RESULT"))]
    gfx_position(i < 4): i32 = 0x620 + 4 * i as u32;
    /// Transformed normal vector.
    #[doc(alias("GFX_VEC_RESULT", "VECTOR_RESULT"))]
    gfx_vector(i < 3): i16 = 0x630 + 2 * i as u32;
    /// Product of the position and projection matrices.
    #[doc(alias = "MATRIX_READ_CLIP")]
    gfx_clip_matrix(i < 16): i32 = 0x640 + 4 * i as u32;
    /// The current vector matrix, which has 3 rows.
    #[doc(alias = "MATRIX_READ_VECTOR")]
    gfx_vector_matrix(i < 9): i32 = 0x680 + 4 * i as u32;
    /// Port that takes the parameters of one geometry command.
    gfx_command(id < 0x80): u32 = 0x400 + 4 * id as u32;
}

/// Reference point of a rotated or scaled background: `layer` 2 or 3, `axis` 0 for x and 1 for y.
pub const fn background_origin(engine: usize, layer: usize, axis: usize) -> Reg<i32> {
    assert!(engine < 2 && (layer == 2 || layer == 3) && axis < 2);
    let offset = io_bg2xx(layer as u32 - 2) + 4 * axis as u32;
    // SAFETY: the 2D engines only read memory.
    unsafe { Reg::at(IO_GFX_B * engine as u32 + offset) }
}

/// Which layers are visible inside (low half) and outside of the windows of a 2D engine.
#[doc(alias("WIN_IN", "WIN_OUT", "SUB_WIN_IN", "SUB_WIN_OUT"))]
pub const fn window_contents(engine: usize) -> Reg<u32> {
    assert!(engine < 2);
    // SAFETY: as in `background_origin`.
    unsafe { Reg::at(IO_GFX_B * engine as u32 + IO_WININ) }
}

/// Copies what the main 2D engine shows to a bank of video memory.
#[doc(alias = "REG_DISPCAPCNT")]
// SAFETY: the unit only writes to video memory, which holds no Rust objects.
pub const CAPTURE: Reg<u32> = unsafe { Reg::at(IO_DISPCAPCNT) };

/// Takes the pixels of the screen, two at a time, when it shows them from main memory.
#[doc(alias = "REG_DISP_MMEM_FIFO")]
// SAFETY: the register only collects pixels.
pub const DISPLAY_FIFO: Reg<u32> = unsafe { Reg::at(IO_DISP_MMEM_FIFO) };

/// Mapping of the VRAM banks E, F and G. The upper byte belongs to the shared WRAM.
#[doc(alias = "VRAM_EFG_CR")]
pub fn vram_efg() -> u32 {
    use calico_hw::regs::{REG_VRAMCNT_EF, REG_VRAMCNT_G};
    u32::from(REG_VRAMCNT_EF.read()) | u32::from(REG_VRAMCNT_G.read()) << 16
}
