// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Jaeden Amero, 2007 Jason Rogers (dovoto)
//! Attributes of sprites, and the memory for their graphics.

use crate::{
    background::rotate_scale, fixed::Fx8, space::Space, trig::Angle, video::DisplayControl,
};
use core::ops::Range;

#[doc(alias = "SPRITE_COUNT")]
pub const SPRITES: usize = 128;
#[doc(alias = "MATRIX_COUNT")]
pub const MATRICES: usize = 32;

/// How a sprite is combined with what is behind it.
#[doc(alias = "ObjBlendMode")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
#[repr(u8)]
pub enum SpriteMode {
    #[doc(alias("OBJMODE_NORMAL", "ATTR0_TYPE_NORMAL"))]
    #[default]
    Normal = 0,
    #[doc(alias("OBJMODE_BLENDED", "ATTR0_TYPE_BLENDED"))]
    Blended = 1,
    /// Not drawn. Its pixels form a window.
    #[doc(alias("OBJMODE_WINDOWED", "ATTR0_TYPE_WINDOWED"))]
    Window = 2,
}

#[doc(alias = "ObjShape")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Shape {
    #[doc(alias("OBJSHAPE_SQUARE", "ATTR0_SQUARE"))]
    Square = 0,
    #[doc(alias("OBJSHAPE_WIDE", "ATTR0_WIDE"))]
    Wide = 1,
    #[doc(alias("OBJSHAPE_TALL", "ATTR0_TALL"))]
    Tall = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum SpriteSize {
    #[doc(alias = "SpriteSize_8x8")]
    S8x8,
    #[doc(alias = "SpriteSize_16x16")]
    S16x16,
    #[doc(alias = "SpriteSize_32x32")]
    S32x32,
    #[doc(alias = "SpriteSize_64x64")]
    S64x64,
    #[doc(alias = "SpriteSize_16x8")]
    S16x8,
    #[doc(alias = "SpriteSize_32x8")]
    S32x8,
    #[doc(alias = "SpriteSize_32x16")]
    S32x16,
    #[doc(alias = "SpriteSize_64x32")]
    S64x32,
    #[doc(alias = "SpriteSize_8x16")]
    S8x16,
    #[doc(alias = "SpriteSize_8x32")]
    S8x32,
    #[doc(alias = "SpriteSize_16x32")]
    S16x32,
    #[doc(alias = "SpriteSize_32x64")]
    S32x64,
}

impl SpriteSize {
    #[doc(alias = "SPRITE_SIZE_SHAPE")]
    pub const fn shape(self) -> Shape {
        match self as u8 / 4 {
            0 => Shape::Square,
            1 => Shape::Wide,
            _ => Shape::Tall,
        }
    }

    /// Number of the size among those with the same [`Shape`].
    #[doc(alias(
        "SPRITE_SIZE_SIZE",
        "ObjSize",
        "OBJSIZE_8",
        "OBJSIZE_16",
        "OBJSIZE_32",
        "OBJSIZE_64"
    ))]
    pub const fn index(self) -> u16 {
        self as u16 % 4
    }

    /// Width and height.
    pub const fn dimensions(self) -> (u32, u32) {
        let square = 8 << self.index();
        let (long, short) = [(16, 8), (32, 8), (32, 16), (64, 32)][self.index() as usize];
        match self.shape() {
            Shape::Square => (square, square),
            Shape::Wide => (long, short),
            Shape::Tall => (short, long),
        }
    }

    #[doc(alias = "SPRITE_SIZE_PIXELS")]
    pub const fn pixels(self) -> u32 {
        let (width, height) = self.dimensions();
        width * height
    }
}

#[doc(alias("SpriteColorFormat", "ObjColMode"))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum SpriteFormat {
    #[doc(alias("SpriteColorFormat_16Color", "OBJCOLOR_16", "ATTR0_COLOR_16"))]
    Colors16,
    #[doc(alias("SpriteColorFormat_256Color", "OBJCOLOR_256", "ATTR0_COLOR_256"))]
    Colors256,
    /// A [`Color`](crate::color::Color) per pixel. Only opaque ones are visible.
    #[doc(alias("SpriteColorFormat_Bmp", "OBJMODE_BITMAP", "ATTR0_BMP"))]
    Bitmap,
}

impl SpriteFormat {
    /// Bytes for this many pixels.
    pub const fn bytes(self, pixels: u32) -> u32 {
        match self {
            Self::Colors16 => pixels / 2,
            Self::Colors256 => pixels,
            Self::Bitmap => pixels * 2,
        }
    }
}

/// How the number in a sprite selects its graphics.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SpriteMapping {
    /// The tiles of a sprite follow each other. Sprites start at multiples of 32 bytes.
    #[doc(alias = "SpriteMapping_1D_32")]
    Linear32,
    #[doc(alias = "SpriteMapping_1D_64")]
    Linear64,
    #[doc(alias = "SpriteMapping_1D_128")]
    Linear128,
    #[doc(alias = "SpriteMapping_1D_256")]
    Linear256,
    /// Tiles are parts of a picture that is 32 tiles wide.
    #[doc(alias = "SpriteMapping_2D")]
    Grid,
    /// Like [`Self::Linear128`], also for bitmaps.
    #[doc(alias = "SpriteMapping_Bmp_1D_128")]
    LinearBitmap128,
    #[doc(alias = "SpriteMapping_Bmp_1D_256")]
    LinearBitmap256,
    /// Bitmaps are parts of a picture that is 128 pixels wide.
    #[doc(alias = "SpriteMapping_Bmp_2D_128")]
    GridBitmap128,
    #[doc(alias = "SpriteMapping_Bmp_2D_256")]
    GridBitmap256,
}

impl SpriteMapping {
    pub const fn display_bits(self) -> DisplayControl {
        type D = DisplayControl;
        match self {
            Self::Linear32 => D::SPRITE_1D,
            Self::Linear64 => D::SPRITE_1D.union(D::SPRITE_1D_SIZE_64),
            Self::Linear128 => D::SPRITE_1D.union(D::SPRITE_1D_SIZE_128),
            Self::Linear256 => D::SPRITE_1D.union(D::SPRITE_1D_SIZE_256),
            Self::LinearBitmap128 => {
                D::SPRITE_1D.union(D::SPRITE_1D_SIZE_128).union(D::SPRITE_1D_BITMAP)
            }
            Self::LinearBitmap256 => D::SPRITE_1D
                .union(D::SPRITE_1D_SIZE_256)
                .union(D::SPRITE_1D_BITMAP)
                .union(D::SPRITE_1D_BITMAP_SIZE_256),
            Self::Grid | Self::GridBitmap128 => D::empty(),
            Self::GridBitmap256 => D::SPRITE_2D_BITMAP_256,
        }
    }

    /// Bytes between the positions where graphics can start.
    pub const fn step(self) -> u32 {
        match self {
            Self::Linear32 | Self::Grid => 32,
            Self::Linear64 => 64,
            Self::Linear128 | Self::LinearBitmap128 | Self::GridBitmap128 => 128,
            Self::Linear256 | Self::LinearBitmap256 | Self::GridBitmap256 => 256,
        }
    }

    /// Number that selects the graphics at an offset in the sprite memory.
    ///
    /// Upstream uses the numbers of [`Self::GridBitmap128`] for tiles in a [`Self::Grid`] too, which
    /// select other tiles than those at the offset.
    #[doc(alias = "oamGfxPtrToOffset")]
    pub const fn index(self, offset: u32) -> u16 {
        // Two bytes per pixel
        let position = offset / 2;
        let index = match self {
            Self::GridBitmap256 => (position % 256 / 8) | (position >> 11 << 5),
            Self::GridBitmap128 => (position % 128 / 8) | (position >> 10 << 4),
            _ => offset / self.step(),
        };
        index as u16 & 0x3ff
    }

    /// Offset in the sprite memory that a number selects, if graphics follow each other.
    #[doc(alias = "oamGetGfxPtr")]
    pub const fn offset(self, index: u16) -> u32 {
        index as u32 * self.step()
    }
}

/// Mirrors a sprite, or turns and scales it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SpriteTransform {
    Flip {
        horizontal: bool,
        vertical: bool,
    },
    /// Uses matrix 0 to 31 of the [`SpriteTable`].
    Affine {
        matrix: u8,
        /// Doubles the area that is drawn, so that the corners of a turned sprite are visible.
        double_size: bool,
    },
}

impl Default for SpriteTransform {
    fn default() -> Self {
        Self::Flip { horizontal: false, vertical: false }
    }
}

/// Description of a sprite.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sprite {
    pub x: i32,
    pub y: i32,
    /// 0 (front) to 3
    #[doc(alias("ObjPriority", "ATTR2_PRIORITY"))]
    pub priority: u8,
    /// Palette, or opacity for bitmaps. A bitmap with 0 is not visible.
    #[doc(alias("ATTR2_PALETTE", "ATTR2_ALPHA"))]
    pub palette: u8,
    pub size: SpriteSize,
    pub format: SpriteFormat,
    /// Number from [`SpriteMapping::index`]
    pub graphics: u16,
    pub mode: SpriteMode,
    pub transform: SpriteTransform,
    pub mosaic: bool,
}

const AFFINE: u16 = 1 << 8;
/// Hides a sprite, or doubles its size if it is affine.
const HIDDEN: u16 = 1 << 9;
const MOSAIC: u16 = 1 << 12;
const FLIP_X: u16 = 1 << 12;
const FLIP_Y: u16 = 1 << 13;

/// Attributes of a sprite in the format of the hardware.
#[doc(alias = "SpriteEntry")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
#[repr(transparent)]
pub struct Attributes(pub [u16; 3]);

impl Attributes {
    #[doc(alias = "ATTR0_DISABLED")]
    pub const HIDDEN: Self = Self([HIDDEN, 0, 0]);

    pub const fn new(sprite: &Sprite) -> Self {
        let mut this = Self([
            (sprite.mode as u16) << 10,
            0,
            (sprite.priority as u16 & 3) << 10 | (sprite.palette as u16 & 15) << 12,
        ]);
        this.set_position(sprite.x, sprite.y);
        this.set_graphics(sprite.size, sprite.format, sprite.graphics);
        this.set_transform(sprite.transform);
        this.set_mosaic(sprite.mosaic);
        this
    }

    const fn replace(&mut self, index: usize, mask: u16, bits: u16) {
        self.0[index] = self.0[index] & !mask | bits & mask;
    }

    pub const fn is_affine(&self) -> bool {
        self.0[0] & AFFINE != 0
    }

    #[doc(alias("oamSetXY", "OBJ_X", "OBJ_Y"))]
    pub const fn set_position(&mut self, x: i32, y: i32) {
        self.replace(0, 0xff, y as u16);
        self.replace(1, 0x1ff, x as u16);
    }

    #[doc(alias = "oamSetPriority")]
    pub const fn set_priority(&mut self, priority: u8) {
        self.replace(2, 3 << 10, (priority as u16) << 10);
    }

    /// Changes the palette, or the opacity of a bitmap.
    #[doc(alias("oamSetPalette", "oamSetAlpha"))]
    pub const fn set_palette(&mut self, palette: u8) {
        self.replace(2, 15 << 12, (palette as u16) << 12);
    }

    #[doc(alias = "oamSetGfx")]
    pub const fn set_graphics(&mut self, size: SpriteSize, format: SpriteFormat, graphics: u16) {
        self.replace(0, 3 << 14, (size.shape() as u16) << 14);
        self.replace(1, 3 << 14, size.index() << 14);
        self.replace(2, 0x3ff, graphics);
        let was_bitmap = self.0[0] >> 10 & 3 == 3;
        match format {
            SpriteFormat::Bitmap => self.replace(0, 1 << 13 | 3 << 10, 3 << 10),
            _ if was_bitmap => self.replace(0, 1 << 13 | 3 << 10, (format as u16) << 13),
            _ => self.replace(0, 1 << 13, (format as u16) << 13),
        }
    }

    /// Mirrors or turns the sprite. An affine sprite is always visible.
    #[doc(alias(
        "oamSetFlip",
        "oamSetAffineIndex",
        "ATTR0_ROTSCALE",
        "ATTR0_ROTSCALE_DOUBLE",
        "ATTR1_ROTDATA"
    ))]
    pub const fn set_transform(&mut self, transform: SpriteTransform) {
        let (mode, bits) = match transform {
            SpriteTransform::Flip { horizontal, vertical } => {
                (0, (horizontal as u16) << 12 | (vertical as u16) << 13)
            }
            SpriteTransform::Affine { matrix, double_size } => {
                (AFFINE | (double_size as u16) << 9, (matrix as u16) << 9)
            }
        };
        // The flag of a hidden sprite means something else while it is affine.
        let keeps_hidden = !self.is_affine() && mode & AFFINE == 0;
        self.replace(0, if keeps_hidden { AFFINE } else { AFFINE | HIDDEN }, mode);
        self.replace(1, 31 << 9 | FLIP_X | FLIP_Y, bits);
    }

    /// Hides or shows a sprite that is not affine. Affine ones cannot be hidden.
    #[doc(alias = "oamSetHidden")]
    pub const fn set_hidden(&mut self, hidden: bool) {
        if !self.is_affine() {
            self.replace(0, HIDDEN, if hidden { HIDDEN } else { 0 });
        }
    }

    #[doc(alias("oamSetMosaicEnabled", "ATTR0_MOSAIC"))]
    pub const fn set_mosaic(&mut self, mosaic: bool) {
        self.replace(0, MOSAIC, if mosaic { MOSAIC } else { 0 });
    }
}

/// Attributes of all sprites and the matrices between them, as the hardware reads them.
#[doc(alias("OAMTable", "OamMemory"))]
#[derive(Clone, PartialEq, Eq, Debug)]
#[repr(C, align(32))]
pub struct SpriteTable {
    /// The last value of each is an element of a matrix.
    entries: [[u16; 4]; SPRITES],
}

impl SpriteTable {
    /// All sprites are hidden, and no matrix changes anything.
    pub const fn new() -> Self {
        let mut entries = [[HIDDEN, 0, 0, 0]; SPRITES];
        let mut i = 0;
        while i < SPRITES {
            entries[i][3] = 1 << 8;
            entries[i + 3][3] = 1 << 8;
            i += 4;
        }
        Self { entries }
    }

    /// # Panics
    ///
    /// Panics if `id` is not below [`SPRITES`].
    #[doc(alias = "oamSet")]
    pub fn set(&mut self, id: usize, attributes: Attributes) {
        self.entries[id][..3].copy_from_slice(&attributes.0);
    }

    /// # Panics
    ///
    /// Panics if `id` is not below [`SPRITES`].
    pub fn get(&self, id: usize) -> Attributes {
        let [a, b, c, _] = self.entries[id];
        Attributes([a, b, c])
    }

    /// Changes some attributes of a sprite.
    ///
    /// # Panics
    ///
    /// Panics if `id` is not below [`SPRITES`].
    pub fn update(&mut self, id: usize, change: impl FnOnce(&mut Attributes)) {
        let mut attributes = self.get(id);
        change(&mut attributes);
        self.set(id, attributes);
    }

    /// Hides sprites. Their position and graphics stay the same.
    ///
    /// # Panics
    ///
    /// Panics if there are no such sprites.
    #[doc(alias("oamClear", "oamClearSprite"))]
    pub fn hide(&mut self, ids: Range<usize>) {
        for entry in &mut self.entries[ids] {
            entry[0] = HIDDEN;
        }
    }

    /// Changes a matrix: the change of X in the graphics per pixel to the right and per pixel down
    /// on the screen, then the change of Y for both.
    ///
    /// # Panics
    ///
    /// Panics if `matrix` is not below [`MATRICES`].
    #[doc(alias("oamAffineTransformation", "SpriteRotation"))]
    pub fn set_matrix(&mut self, matrix: usize, elements: [Fx8; 4]) {
        for (entry, element) in self.entries[matrix * 4..][..4].iter_mut().zip(elements) {
            entry[3] = element.raw() as u16;
        }
    }

    /// Turns sprites that use a matrix counterclockwise and scales them. Larger values make them
    /// smaller.
    ///
    /// # Panics
    ///
    /// Panics if `matrix` is not below [`MATRICES`].
    #[doc(alias = "oamRotateScale")]
    pub fn rotate_scale(&mut self, matrix: usize, angle: Angle, scale: (Fx8, Fx8)) {
        self.set_matrix(matrix, rotate_scale(angle, scale).map(Fx8::from_raw));
    }

    /// The table as the hardware takes it.
    pub const fn as_halfwords(&self) -> &[[u16; 4]; SPRITES] {
        &self.entries
    }
}

impl Default for SpriteTable {
    fn default() -> Self {
        Self::new()
    }
}

/// Finds memory for the graphics of sprites.
#[doc(alias("OamState", "AllocHeader"))]
#[derive(Clone, Debug)]
pub struct GraphicsAllocator {
    /// Free memory as numbers of [`SpriteMapping::step`]
    space: Space,
    step: u32,
    units: u32,
}

impl GraphicsAllocator {
    /// Manages the first `len` bytes of the sprite memory, or what the mapping can reach.
    pub fn new(mapping: SpriteMapping, len: u32) -> Self {
        let step = mapping.step();
        let units = (len / step).min(1024);
        Self { space: Space::new(0..units), step, units }
    }

    /// Offsets in the sprite memory for the graphics of a sprite.
    ///
    /// The tiles or lines of a sprite only follow each other with the linear mappings.
    #[doc(alias = "oamAllocateGfx")]
    pub fn allocate(&mut self, size: SpriteSize, format: SpriteFormat) -> Option<Range<u32>> {
        let units = (format.bytes(size.pixels()) / self.step).max(1);
        let start = self.space.find(0, units, units, core::iter::empty())?;
        let units = self.space.take(start, units);
        Some(units.start * self.step..units.end * self.step)
    }

    /// Takes back what [`Self::allocate`] returned.
    #[doc(alias = "oamFreeGfx")]
    pub fn free(&mut self, graphics: Range<u32>) {
        self.space.release(graphics.start / self.step..graphics.end / self.step);
    }

    #[doc(alias = "oamAllocReset")]
    pub fn reset(&mut self) {
        self.space = Space::new(0..self.units);
    }

    /// Number of parts into which the free memory is divided.
    #[doc(alias = "oamCountFragments")]
    pub fn fragments(&self) -> usize {
        self.space.free_ranges().len()
    }
}

#[cfg(test)]
mod tests;
