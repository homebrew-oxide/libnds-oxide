// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2007 Jason Rogers (dovoto)
//! Formats of backgrounds, and how they are moved, scaled and turned.

use crate::{fixed::Fx8, trig::Angle};
use bitflags::bitflags;

/// Size of a background with text tiles, in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum TextSize {
    #[doc(alias("BgSize_T_256x256", "BG_32x32"))]
    S256x256 = 0,
    #[doc(alias("BgSize_T_512x256", "BG_64x32"))]
    S512x256 = 1,
    #[doc(alias("BgSize_T_256x512", "BG_32x64"))]
    S256x512 = 2,
    #[doc(alias("BgSize_T_512x512", "BG_64x64"))]
    S512x512 = 3,
}

/// Size of a background with tiles that can be turned, in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum AffineSize {
    #[doc(alias("BgSize_R_128x128", "BgSize_ER_128x128", "BG_RS_16x16"))]
    S128x128 = 0,
    #[doc(alias("BgSize_R_256x256", "BgSize_ER_256x256", "BG_RS_32x32"))]
    S256x256 = 1,
    #[doc(alias("BgSize_R_512x512", "BgSize_ER_512x512", "BG_RS_64x64"))]
    S512x512 = 2,
    #[doc(alias("BgSize_R_1024x1024", "BgSize_ER_1024x1024", "BG_RS_128x128"))]
    S1024x1024 = 3,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum BitmapSize {
    #[doc(alias("BgSize_B8_128x128", "BgSize_B16_128x128", "BG_BMP8_128x128", "BG_BMP16_128x128"))]
    S128x128 = 0,
    #[doc(alias("BgSize_B8_256x256", "BgSize_B16_256x256", "BG_BMP8_256x256", "BG_BMP16_256x256"))]
    S256x256 = 1,
    #[doc(alias("BgSize_B8_512x256", "BgSize_B16_512x256", "BG_BMP8_512x256", "BG_BMP16_512x256"))]
    S512x256 = 2,
    #[doc(alias("BgSize_B8_512x512", "BgSize_B16_512x512", "BG_BMP8_512x512", "BG_BMP16_512x512"))]
    S512x512 = 3,
}

/// Size of the bitmap that video mode 6 shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum LargeBitmapSize {
    #[doc(alias("BgSize_B8_512x1024", "BG_BMP8_512x1024"))]
    S512x1024 = 0,
    #[doc(alias("BgSize_B8_1024x512", "BG_BMP8_1024x512"))]
    S1024x512 = 1,
}

/// What a background is made of.
#[doc(alias("BgType", "BgSize"))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BgFormat {
    /// Tiles with 16 colors from any palette. The map has a [`TileEntry`] for each.
    #[doc(alias = "BgType_Text4bpp")]
    Text4bpp(TextSize),
    /// Tiles with 256 colors. The map has a [`TileEntry`] for each.
    #[doc(alias = "BgType_Text8bpp")]
    Text8bpp(TextSize),
    /// Tiles with 256 colors. The map has a byte for each.
    #[doc(alias("BgType_Rotation", "TileMapEntry8"))]
    Rotation(AffineSize),
    /// Tiles with 256 colors. The map has a [`TileEntry`] for each.
    #[doc(alias = "BgType_ExRotation")]
    ExtendedRotation(AffineSize),
    /// A byte per pixel
    #[doc(alias = "BgType_Bmp8")]
    Bitmap8(BitmapSize),
    /// A [`Color`](crate::color::Color) per pixel. Only opaque ones are visible.
    #[doc(alias = "BgType_Bmp16")]
    Bitmap16(BitmapSize),
    /// A byte per pixel, in video mode 6
    LargeBitmap8(LargeBitmapSize),
}

bitflags! {
    /// Control register of a background.
    #[doc(alias = "BackgroundControl")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct BgControl: u16 {
        #[doc(alias("BG_MOSAIC_ON", "BG_MOSAIC_OFF"))]
        const MOSAIC = 1 << 6;
        /// Set for tiles with 256 colors and for bitmaps
        #[doc(alias("BG_COLOR_256", "BG_COLOR_16"))]
        const COLORS_256 = 1 << 7;
        /// Repeats backgrounds that can be turned
        #[doc(alias("BG_WRAP_ON", "BG_WRAP_OFF"))]
        const WRAP = 1 << 13;
        /// Lets background 0 use the extended palettes of 2, and 1 those of 3
        #[doc(alias("BG_PALETTE_SLOT0", "BG_PALETTE_SLOT1", "BG_PALETTE_SLOT2", "BG_PALETTE_SLOT3"))]
        const ALTERNATE_PALETTE = 1 << 13;
        const PRIORITY = 3;
        const TILE_BASE = 15 << 2;
        const MAP_BASE = 31 << 8;
        const SIZE = 3 << 14;
        const _ = !0;
    }
}

impl BgControl {
    /// Backgrounds with priority 0 are in front of the others.
    #[doc(alias(
        "BG_PRIORITY",
        "BG_PRIORITY_0",
        "BG_PRIORITY_1",
        "BG_PRIORITY_2",
        "BG_PRIORITY_3"
    ))]
    pub const fn priority(n: u8) -> Self {
        Self::from_bits_retain(n as u16 & 3)
    }

    /// Position of the tiles as a multiple of [`TILE_BLOCK`].
    #[doc(alias = "BG_TILE_BASE")]
    pub const fn tile_base(n: u8) -> Self {
        Self::from_bits_retain((n as u16 & 15) << 2)
    }

    /// Position of the map as a multiple of [`MAP_BLOCK`], or of a bitmap as a multiple of
    /// [`BITMAP_BLOCK`].
    #[doc(alias("BG_MAP_BASE", "BG_BMP_BASE"))]
    pub const fn map_base(n: u8) -> Self {
        Self::from_bits_retain((n as u16 & 31) << 8)
    }

    /// Replaces the bits of a field.
    pub const fn with(self, field: Self, value: Self) -> Self {
        Self::from_bits_retain(self.bits() & !field.bits() | value.bits() & field.bits())
    }
}

/// Bytes between the positions that a map can have.
pub const MAP_BLOCK: u32 = 0x800;
/// Bytes between the positions that tiles can have.
pub const TILE_BLOCK: u32 = 0x4000;
/// Bytes between the positions that a bitmap can have.
pub const BITMAP_BLOCK: u32 = 0x4000;

impl BgFormat {
    /// Bits of the control register that select this format.
    pub const fn control(self) -> BgControl {
        BgControl::from_bits_retain(match self {
            Self::Text4bpp(size) => (size as u16) << 14,
            Self::Text8bpp(size) => (size as u16) << 14 | 1 << 7,
            Self::Rotation(size) | Self::ExtendedRotation(size) => (size as u16) << 14,
            Self::Bitmap8(size) => (size as u16) << 14 | 1 << 7,
            Self::Bitmap16(size) => (size as u16) << 14 | 1 << 7 | 1 << 2,
            Self::LargeBitmap8(size) => (size as u16) << 14,
        })
    }

    pub const fn is_text(self) -> bool {
        matches!(self, Self::Text4bpp(_) | Self::Text8bpp(_))
    }

    pub const fn is_bitmap(self) -> bool {
        matches!(self, Self::Bitmap8(_) | Self::Bitmap16(_) | Self::LargeBitmap8(_))
    }

    /// Width and height in pixels.
    pub const fn pixels(self) -> (u32, u32) {
        match self {
            Self::Text4bpp(size) | Self::Text8bpp(size) => match size {
                TextSize::S256x256 => (256, 256),
                TextSize::S512x256 => (512, 256),
                TextSize::S256x512 => (256, 512),
                TextSize::S512x512 => (512, 512),
            },
            Self::Rotation(size) | Self::ExtendedRotation(size) => {
                let size = 128 << size as u32;
                (size, size)
            }
            Self::Bitmap8(size) | Self::Bitmap16(size) => match size {
                BitmapSize::S128x128 => (128, 128),
                BitmapSize::S256x256 => (256, 256),
                BitmapSize::S512x256 => (512, 256),
                BitmapSize::S512x512 => (512, 512),
            },
            Self::LargeBitmap8(LargeBitmapSize::S512x1024) => (512, 1024),
            Self::LargeBitmap8(LargeBitmapSize::S1024x512) => (1024, 512),
        }
    }

    /// Bytes of the map or bitmap.
    pub const fn map_len(self) -> u32 {
        let (width, height) = self.pixels();
        match self {
            Self::Text4bpp(_) | Self::Text8bpp(_) | Self::ExtendedRotation(_) => {
                width / 8 * (height / 8) * 2
            }
            Self::Rotation(_) => width / 8 * (height / 8),
            Self::Bitmap8(_) | Self::LargeBitmap8(_) => width * height,
            Self::Bitmap16(_) => width * height * 2,
        }
    }

    /// Bytes of a tile, or 0 for bitmaps.
    pub const fn tile_len(self) -> u32 {
        match self {
            Self::Text4bpp(_) => 32,
            Self::Text8bpp(_) | Self::Rotation(_) | Self::ExtendedRotation(_) => 64,
            _ => 0,
        }
    }

    /// Whether a layer of a display engine in this [`VideoMode`](crate::video::VideoMode) number
    /// shows this format.
    #[doc(alias = "bgIsText")]
    pub const fn works_in(self, mode: u32, layer: u32) -> bool {
        let rotates = match (mode, layer) {
            (1, 3) | (2, 2 | 3) | (4, 2) => matches!(self, Self::Rotation(_)),
            (3 | 4, 3) | (5, 2 | 3) => {
                matches!(self, Self::ExtendedRotation(_) | Self::Bitmap8(_) | Self::Bitmap16(_))
            }
            (6, 2) => matches!(self, Self::LargeBitmap8(_)),
            (6, _) => false,
            _ => self.is_text(),
        };
        rotates && layer < 4
    }
}

/// Entry of a map: a tile, and how it looks.
#[doc(alias = "TileMapEntry16")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
#[repr(transparent)]
pub struct TileEntry(pub u16);

impl TileEntry {
    pub const fn new(tile: u16) -> Self {
        Self(tile & 0x3ff)
    }

    #[doc(alias = "TILE_FLIP_H")]
    pub const fn flip_horizontal(self) -> Self {
        Self(self.0 | 1 << 10)
    }

    #[doc(alias = "TILE_FLIP_V")]
    pub const fn flip_vertical(self) -> Self {
        Self(self.0 | 1 << 11)
    }

    #[doc(alias = "TILE_PALETTE")]
    pub const fn palette(self, n: u8) -> Self {
        Self(self.0 & 0xfff | (n as u16 & 15) << 12)
    }
}

/// Position, scale and rotation of a background.
#[doc(alias = "BgState")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Placement {
    pub angle: Angle,
    /// Pixels of the background for each pixel on the screen, so larger values make it smaller.
    pub scale: (Fx8, Fx8),
    /// Point on the background that is shown at the center.
    pub scroll: (Fx8, Fx8),
    /// Point on the screen around which it is turned and scaled.
    pub center: (Fx8, Fx8),
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            angle: Angle::default(),
            scale: (Fx8::ONE, Fx8::ONE),
            scroll: (Fx8::ZERO, Fx8::ZERO),
            center: (Fx8::ZERO, Fx8::ZERO),
        }
    }
}

/// Registers that place a background that can be turned.
#[doc(alias = "bg_transform")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Transform {
    /// Change of X per pixel to the right and per pixel down, then the same for Y
    pub matrix: [i16; 4],
    /// Point that is shown at the top left corner
    pub origin: [i32; 2],
}

impl Placement {
    /// Values of the scroll registers of a text background.
    #[doc(alias = "bg_scroll")]
    pub const fn offsets(&self) -> [u16; 2] {
        [self.scroll.0.to_int() as u16, self.scroll.1.to_int() as u16]
    }

    /// Values of the registers of other backgrounds.
    pub fn transform(&self) -> Transform {
        let matrix = rotate_scale(self.angle, self.scale);
        let [a, b, c, d] = matrix;
        let (x, y) = (self.center.0.raw(), self.center.1.raw());
        let shift = |p: i32, q: i32| (p.wrapping_mul(x)).wrapping_add(q.wrapping_mul(y)) >> 8;
        Transform {
            matrix: matrix.map(|v| v as i16),
            origin: [
                self.scroll.0.raw().wrapping_sub(shift(a, b)),
                self.scroll.1.raw().wrapping_sub(shift(c, d)),
            ],
        }
    }
}

/// Matrix from the screen to a background or sprite.
pub(crate) fn rotate_scale(angle: Angle, scale: (Fx8, Fx8)) -> [i32; 4] {
    let (sin, cos) = (angle.sin().raw(), angle.cos().raw());
    let product = |v: i32, scale: Fx8| v.wrapping_mul(scale.raw()) >> 12;
    [product(cos, scale.0), product(-sin, scale.0), product(sin, scale.1), product(cos, scale.1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_size_in_memory() {
        let format = BgFormat::Text8bpp(TextSize::S512x256);
        assert_eq!((format.map_len(), format.tile_len()), (0x1000, 64));
        assert_eq!(BgFormat::Rotation(AffineSize::S1024x1024).map_len(), 0x4000);
        assert_eq!(BgFormat::ExtendedRotation(AffineSize::S128x128).map_len(), 0x200);
        assert_eq!(BgFormat::Bitmap16(BitmapSize::S256x256).map_len(), 0x2_0000);
        assert_eq!(BgFormat::LargeBitmap8(LargeBitmapSize::S512x1024).map_len(), 0x8_0000);
    }

    #[test]
    fn packs_the_control_register() {
        let bits = |format: BgFormat| format.control().bits();
        assert_eq!(bits(BgFormat::Text4bpp(TextSize::S256x512)), 0x8000);
        assert_eq!(bits(BgFormat::Text8bpp(TextSize::S256x256)), 0x0080);
        assert_eq!(bits(BgFormat::Bitmap8(BitmapSize::S512x512)), 0xc080);
        assert_eq!(bits(BgFormat::Bitmap16(BitmapSize::S256x256)), 0x4084);
        assert_eq!(bits(BgFormat::LargeBitmap8(LargeBitmapSize::S1024x512)), 0x4000);
        let control = BgControl::map_base(31) | BgControl::tile_base(3) | BgControl::priority(2);
        assert_eq!(control.bits(), 0x1f0e);
        let moved = control.with(BgControl::MAP_BASE, BgControl::map_base(4));
        assert_eq!(moved.bits(), 0x040e);
    }

    #[test]
    fn checks_the_video_mode() {
        let text = BgFormat::Text4bpp(TextSize::S256x256);
        let rotation = BgFormat::Rotation(AffineSize::S128x128);
        let bitmap = BgFormat::Bitmap8(BitmapSize::S128x128);
        let modes = |format: BgFormat, layer| -> [bool; 7] {
            core::array::from_fn(|mode| format.works_in(mode as u32, layer))
        };
        assert_eq!(modes(text, 0), [true, true, true, true, true, true, false]);
        assert_eq!(modes(text, 2), [true, true, false, true, false, false, false]);
        assert_eq!(modes(rotation, 2), [false, false, true, false, true, false, false]);
        assert_eq!(modes(bitmap, 3), [false, false, false, true, true, true, false]);
        assert!(!text.works_in(0, 4));
    }

    // Expected values come from upstream's `bgUpdate`.
    #[test]
    fn places_like_upstream() {
        let raw = Fx8::from_raw;
        let placement = Placement {
            angle: Angle::from_raw(5000),
            scale: (raw(300), raw(-200)),
            scroll: (raw(0x1234), raw(-0x567)),
            center: (raw(128 << 8), raw(96 << 8)),
        };
        assert_eq!(placement.offsets(), [0x12, 0xfffa]);
        let transform = placement.transform();
        assert_eq!(transform.matrix, [172, -246, -164, -115]);
        assert_eq!(transform.origin, [6260, 30649]);
        assert_eq!(Placement::default().transform().matrix, [256, 0, 0, 256]);
        assert_eq!(TileEntry::new(5).flip_horizontal().palette(3).0, 0x3405);
    }
}
