// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2007 Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Sprites.

use crate::{
    video::{DisplayControl, Engine},
    vram::{Memory, SpriteRegion, VramCell},
};
use calico::thread::wait_vblank;
use core::ops::Range;
use nds_hw::{dma, video};

pub use nds_core::sprite::*;

/// The sprites of an engine.
#[doc(alias("oamMain", "oamSub"))]
pub struct Sprites<'v, R> {
    memory: Memory<'v, R>,
    mapping: SpriteMapping,
    /// Copy of the attributes. The screen shows them after [`Self::update`].
    pub table: SpriteTable,
    /// Memory that is still free
    pub allocator: GraphicsAllocator,
}

impl<'v, R: SpriteRegion> Sprites<'v, R> {
    /// Hides all sprites and turns them on.
    ///
    /// # Panics
    ///
    /// Panics if the start of the sprite memory is not mapped.
    #[doc(alias = "oamInit")]
    pub fn new(memory: Memory<'v, R>, mapping: SpriteMapping, extended_palettes: bool) -> Self {
        let available = memory.available(0);
        assert!(available > 0, "no video memory is mapped to the sprites");
        let sprites = Self {
            memory,
            mapping,
            table: SpriteTable::new(),
            allocator: GraphicsAllocator::new(mapping, available),
        };
        wait_vblank();
        sprites.update();
        let mut bits = DisplayControl::SPRITES | mapping.display_bits();
        bits.set(DisplayControl::SPRITE_EXT_PALETTE, extended_palettes);
        R::ENGINE.change(DisplayControl::SPRITE_ATTRIBUTES, bits);
        sprites
    }

    pub const fn engine(&self) -> Engine {
        R::ENGINE
    }

    pub const fn mapping(&self) -> SpriteMapping {
        self.mapping
    }

    /// Shows the changes to the table. Do this during a vertical blank.
    #[doc(alias = "oamUpdate")]
    pub fn update(&self) {
        let halfwords = self.table.as_halfwords().as_flattened();
        dma::copy(dma::Channel::Dma3, halfwords, video::sprite_attributes(R::ENGINE as usize));
    }

    /// Reserves graphics memory for a sprite. The position in bytes goes to
    /// [`SpriteMapping::index`] and [`Self::graphics`].
    pub fn allocate(&mut self, size: SpriteSize, format: SpriteFormat) -> Option<Range<u32>> {
        self.allocator.allocate(size, format)
    }

    /// Graphics memory at a position in bytes.
    pub fn graphics(&self, range: Range<u32>) -> Option<&'v [VramCell<u16>]> {
        self.memory.cells(range.start, range.end.checked_sub(range.start)?)
    }
}
