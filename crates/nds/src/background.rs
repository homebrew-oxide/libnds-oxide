// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2007 Dave Murphy (WinterMute), Jason Rogers (dovoto)
//! Backgrounds.

use crate::{
    video::{DisplayControl, Engine},
    vram::{BackgroundRegion, Memory, VramCell},
};
use calico::{cpu::IrqGuard, regs::Reg};
use nds_hw::regs::background_origin;

pub use nds_core::background::*;

/// One of the four backgrounds of an engine.
#[derive(Clone, Debug)]
pub struct Background<'v, R> {
    layer: u8,
    format: BgFormat,
    memory: Memory<'v, R>,
    /// Takes effect with [`Self::update`].
    #[doc(alias("bgSet", "bgSetRotateScale", "bgSetScale", "bgSetRotate", "bgRotate"))]
    #[doc(alias("bgSetScroll", "bgSetScrollf", "bgScroll", "bgScrollf"))]
    #[doc(alias("bgSetCenter", "bgSetCenterf"))]
    pub placement: Placement,
}

impl<'v, R: BackgroundRegion> Background<'v, R> {
    /// Sets up a background and shows it. The [video mode](Engine::set_mode) has to be set before.
    ///
    /// The map starts at a multiple of [`MAP_BLOCK`] and the tiles at one of [`TILE_BLOCK`].
    /// Bitmaps only have a map, which starts at a multiple of [`BITMAP_BLOCK`].
    ///
    /// # Panics
    ///
    /// Panics if the video mode has no such background, if 3D graphics use its layer, or if its
    /// memory is not mapped.
    #[doc(alias("bgInit", "bgInitSub", "bgInit_call", "bgInitSub_call"))]
    #[doc(alias("REG_BG0CNT", "BGCTRL", "BGCTRL_SUB"))]
    pub fn new(
        memory: Memory<'v, R>,
        layer: u8,
        format: BgFormat,
        map_base: u8,
        tile_base: u8,
    ) -> Self {
        assert!(
            format.works_in(R::ENGINE.background_mode(), layer.into()),
            "the video mode does not support this background"
        );
        assert!(
            layer != 0 || !R::ENGINE.display_control().contains(DisplayControl::ENABLE_3D),
            "3D graphics use this background"
        );
        let background = Self { layer, format, memory, placement: Placement::default() };
        let bases = BgControl::map_base(map_base) | BgControl::tile_base(tile_base);
        let control =
            format.control() | if format.is_bitmap() { bases & BgControl::MAP_BASE } else { bases };
        background.check(control);
        background.register().write(control.bits());
        background.show();
        background.update();
        background
    }

    pub const fn engine(&self) -> Engine {
        R::ENGINE
    }

    pub const fn layer(&self) -> u8 {
        self.layer
    }

    pub const fn format(&self) -> BgFormat {
        self.format
    }

    fn register(&self) -> Reg<u16> {
        R::ENGINE.reg(8 + 2 * u32::from(self.layer))
    }

    pub fn control(&self) -> BgControl {
        BgControl::from_bits_retain(self.register().read())
    }

    fn change(&self, field: BgControl, value: BgControl) {
        let _guard = IrqGuard::new();
        self.register().write(self.control().with(field, value).bits());
    }

    /// Positions of the map and the tiles in bytes.
    fn offsets(&self, control: BgControl) -> (u32, u32) {
        let map = u32::from((control & BgControl::MAP_BASE).bits()) >> 8;
        let tiles = u32::from((control & BgControl::TILE_BASE).bits()) >> 2;
        // Only the main engine has these bits.
        let display = R::ENGINE.display_control().bits();
        match self.format {
            BgFormat::LargeBitmap8(_) => (0, 0),
            _ if self.format.is_bitmap() => (map * BITMAP_BLOCK, 0),
            _ => (
                map * MAP_BLOCK + (display >> 27 & 7) * 0x1_0000,
                tiles * TILE_BLOCK + (display >> 24 & 7) * 0x1_0000,
            ),
        }
    }

    fn check(&self, control: BgControl) {
        let (map, tiles) = self.offsets(control);
        assert!(
            self.memory.available(map) >= self.format.map_len()
                && self.memory.available(tiles) >= self.format.tile_len(),
            "no video memory is mapped to this position"
        );
    }

    /// Map of tiles, or pixels of a bitmap.
    ///
    /// # Panics
    ///
    /// Panics if the offsets in the display control register were moved to memory that is not
    /// mapped.
    #[doc(alias("bgGetMapPtr", "BG_MAP_RAM", "BG_MAP_RAM_SUB", "SCREEN_BASE_BLOCK"))]
    #[doc(alias("SCREEN_BASE_BLOCK_SUB", "BG_BMP_RAM", "BG_BMP_RAM_SUB"))]
    pub fn map(&self) -> &'v [VramCell<u16>] {
        let (map, _) = self.offsets(self.control());
        self.memory.cells(map, self.format.map_len()).expect("the map is not in mapped memory")
    }

    /// Tiles, as many as a map can use and as are mapped. Empty for bitmaps.
    #[doc(alias("bgGetGfxPtr", "BG_TILE_RAM", "BG_TILE_RAM_SUB", "CHAR_BASE_BLOCK"))]
    #[doc(alias = "CHAR_BASE_BLOCK_SUB")]
    pub fn tiles(&self) -> &'v [VramCell<u16>] {
        let (_, tiles) = self.offsets(self.control());
        let count = if matches!(self.format, BgFormat::Rotation(_)) { 256 } else { 1024 };
        let len = (count * self.format.tile_len()).min(self.memory.available(tiles));
        self.memory.cells(tiles, len).unwrap_or(&[])
    }

    /// Applies [`Self::placement`].
    #[doc(alias = "bgUpdate")]
    pub fn update(&self) {
        if self.format.is_text() {
            let offset = 0x10 + 4 * u32::from(self.layer);
            let [x, y] = self.placement.offsets();
            R::ENGINE.reg(offset).write(x);
            R::ENGINE.reg(offset + 2).write(y);
        } else {
            self.set_transform(&self.placement.transform());
        }
    }

    /// Writes the matrix and the origin directly. The next [`Self::update`] replaces them.
    ///
    /// # Panics
    ///
    /// Panics for text backgrounds, which cannot be turned.
    #[doc(alias = "bgSetAffineMatrixScroll")]
    pub fn set_transform(&self, transform: &Transform) {
        assert!(!self.format.is_text());
        let layer = usize::from(self.layer);
        for (i, element) in (0..).step_by(2).zip(transform.matrix) {
            R::ENGINE.reg(0x20 + 0x10 * (layer as u32 - 2) + i).write(element as u16);
        }
        for (axis, origin) in transform.origin.into_iter().enumerate() {
            background_origin(R::ENGINE as usize, layer, axis).write(origin);
        }
    }

    #[doc(alias = "bgShow")]
    pub fn show(&self) {
        R::ENGINE.enable(DisplayControl::background(self.layer.into()));
    }

    #[doc(alias = "bgHide")]
    pub fn hide(&self) {
        R::ENGINE.disable(DisplayControl::background(self.layer.into()));
    }

    /// Sets [`BgControl::MOSAIC`], [`BgControl::WRAP`], or [`BgControl::ALTERNATE_PALETTE`]. Other
    /// bits have their own functions.
    #[doc(alias("bgSetControlBits", "bgWrapOn", "bgMosaicEnable"))]
    pub fn enable(&self, bits: BgControl) {
        self.change(bits & (BgControl::MOSAIC | BgControl::WRAP), BgControl::all());
    }

    #[doc(alias("bgClearControlBits", "bgWrapOff", "bgMosaicDisable"))]
    pub fn disable(&self, bits: BgControl) {
        self.change(bits & (BgControl::MOSAIC | BgControl::WRAP), BgControl::empty());
    }

    /// Lower numbers are in front.
    #[doc(alias = "bgSetPriority")]
    pub fn set_priority(&self, priority: u8) {
        self.change(BgControl::PRIORITY, BgControl::priority(priority));
    }

    #[doc(alias = "bgGetPriority")]
    pub fn priority(&self) -> u8 {
        (self.control() & BgControl::PRIORITY).bits() as u8
    }

    fn move_to(&self, field: BgControl, value: BgControl) {
        self.check(self.control().with(field, value));
        self.change(field, value);
    }

    /// Shows another map or bitmap.
    ///
    /// # Panics
    ///
    /// Panics if its memory is not mapped.
    #[doc(alias = "bgSetMapBase")]
    pub fn set_map_base(&self, base: u8) {
        self.move_to(BgControl::MAP_BASE, BgControl::map_base(base));
    }

    #[doc(alias = "bgGetMapBase")]
    pub fn map_base(&self) -> u8 {
        ((self.control() & BgControl::MAP_BASE).bits() >> 8) as u8
    }

    /// Uses other tiles.
    ///
    /// # Panics
    ///
    /// Panics for bitmaps, and if the memory is not mapped.
    #[doc(alias = "bgSetTileBase")]
    pub fn set_tile_base(&self, base: u8) {
        assert!(!self.format.is_bitmap());
        self.move_to(BgControl::TILE_BASE, BgControl::tile_base(base));
    }

    #[doc(alias = "bgGetTileBase")]
    pub fn tile_base(&self) -> u8 {
        ((self.control() & BgControl::TILE_BASE).bits() >> 2) as u8
    }
}

/// Map of a console or keyboard.
pub(crate) struct Tiles<'v>(pub &'v [VramCell<u16>]);

impl nds_core::console::TileMap for Tiles<'_> {
    fn get(&self, index: usize) -> TileEntry {
        TileEntry(self.0[index].get())
    }

    fn set(&mut self, index: usize, entry: TileEntry) {
        self.0[index].set(entry.0);
    }
}
