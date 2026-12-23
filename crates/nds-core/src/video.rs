// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Values of the registers that control the display.

use bitflags::bitflags;

pub use calico_abi::lcd::{LCD_HEIGHT, LCD_WIDTH};

/// What a display engine shows.
///
/// | Mode | Background 0 | 1 | 2 | 3 |
/// | --- | --- | --- | --- | --- |
/// | 0 | text | text | text | text |
/// | 1 | text | text | text | rotation |
/// | 2 | text | text | rotation | rotation |
/// | 3 | text | text | text | extended |
/// | 4 | text | text | rotation | extended |
/// | 5 | text | text | extended | extended |
/// | 6 | 3D | none | large bitmap | none |
///
/// The modes with 3D replace background 0 by the picture of the 3D engine. Like mode 6 and those
/// after them, they are for the main engine only.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u32)]
pub enum VideoMode {
    #[doc(alias = "MODE_0_2D")]
    Mode0 = 0x1_0000,
    #[doc(alias = "MODE_1_2D")]
    Mode1 = 0x1_0001,
    #[doc(alias = "MODE_2_2D")]
    Mode2 = 0x1_0002,
    #[doc(alias = "MODE_3_2D")]
    Mode3 = 0x1_0003,
    #[doc(alias = "MODE_4_2D")]
    Mode4 = 0x1_0004,
    #[doc(alias = "MODE_5_2D")]
    Mode5 = 0x1_0005,
    #[doc(alias = "MODE_6_2D")]
    Mode6 = 0x1_0006,
    #[doc(alias = "MODE_0_3D")]
    Mode0With3d = 0x1_0108,
    #[doc(alias = "MODE_1_3D")]
    Mode1With3d = 0x1_0109,
    #[doc(alias = "MODE_2_3D")]
    Mode2With3d = 0x1_010a,
    #[doc(alias = "MODE_3_3D")]
    Mode3With3d = 0x1_010b,
    #[doc(alias = "MODE_4_3D")]
    Mode4With3d = 0x1_010c,
    #[doc(alias = "MODE_5_3D")]
    Mode5With3d = 0x1_010d,
    #[doc(alias = "MODE_6_3D")]
    Mode6With3d = 0x1_010e,
    /// Pixels that DMA copies from main memory
    #[doc(alias = "MODE_FIFO")]
    MainMemory = 0x3_0000,
    /// Bitmap in VRAM bank A
    #[doc(alias = "MODE_FB0")]
    FrameBufferA = 0x2_0000,
    #[doc(alias = "MODE_FB1")]
    FrameBufferB = 0x6_0000,
    #[doc(alias = "MODE_FB2")]
    FrameBufferC = 0xa_0000,
    #[doc(alias = "MODE_FB3")]
    FrameBufferD = 0xe_0000,
}

bitflags! {
    /// Control register of a display engine, without the [`VideoMode`].
    #[doc(alias = "REG_DISPCNT")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct DisplayControl: u32 {
        const ENABLE_3D = 1 << 3;
        #[doc(alias("DISPLAY_SPR_1D", "DISPLAY_SPR_1D_LAYOUT"))]
        const SPRITE_1D = 1 << 4;
        #[doc(alias = "DISPLAY_SPR_2D")]
        const SPRITE_2D = 0 << 4;
        #[doc(alias = "DISPLAY_SPR_2D_BMP_128")]
        const SPRITE_2D_BITMAP_128 = 0 << 4;
        #[doc(alias = "DISPLAY_SPR_2D_BMP_256")]
        const SPRITE_2D_BITMAP_256 = 2 << 4;
        #[doc(alias = "DISPLAY_SPR_1D_BMP")]
        const SPRITE_1D_BITMAP = 4 << 4;
        #[doc(alias = "DISPLAY_SCREEN_OFF")]
        const SCREEN_OFF = 1 << 7;
        #[doc(alias = "DISPLAY_BG0_ACTIVE")]
        const BG0 = 1 << 8;
        #[doc(alias = "DISPLAY_BG1_ACTIVE")]
        const BG1 = 1 << 9;
        #[doc(alias = "DISPLAY_BG2_ACTIVE")]
        const BG2 = 1 << 10;
        #[doc(alias = "DISPLAY_BG3_ACTIVE")]
        const BG3 = 1 << 11;
        #[doc(alias = "DISPLAY_SPR_ACTIVE")]
        const SPRITES = 1 << 12;
        #[doc(alias = "DISPLAY_WIN0_ON")]
        const WINDOW0 = 1 << 13;
        #[doc(alias = "DISPLAY_WIN1_ON")]
        const WINDOW1 = 1 << 14;
        #[doc(alias = "DISPLAY_SPR_WIN_ON")]
        const SPRITE_WINDOW = 1 << 15;
        #[doc(alias = "DISPLAY_SPR_1D_SIZE_32")]
        const SPRITE_1D_SIZE_32 = 0 << 20;
        #[doc(alias = "DISPLAY_SPR_1D_SIZE_64")]
        const SPRITE_1D_SIZE_64 = 1 << 20;
        #[doc(alias = "DISPLAY_SPR_1D_SIZE_128")]
        const SPRITE_1D_SIZE_128 = 2 << 20;
        #[doc(alias = "DISPLAY_SPR_1D_SIZE_256")]
        const SPRITE_1D_SIZE_256 = 3 << 20;
        #[doc(alias = "DISPLAY_SPR_1D_BMP_SIZE_128")]
        const SPRITE_1D_BITMAP_SIZE_128 = 0 << 22;
        #[doc(alias = "DISPLAY_SPR_1D_BMP_SIZE_256")]
        const SPRITE_1D_BITMAP_SIZE_256 = 1 << 22;
        /// Allows access to sprites during horizontal blanks. Fewer sprites fit on a line then.
        #[doc(alias = "DISPLAY_SPR_HBLANK")]
        const SPRITE_HBLANK = 1 << 23;
        #[doc(alias = "DISPLAY_BG_EXT_PALETTE")]
        const BG_EXT_PALETTE = 1 << 30;
        #[doc(alias = "DISPLAY_SPR_EXT_PALETTE")]
        const SPRITE_EXT_PALETTE = 1 << 31;
        /// Everything that decides how sprites are stored
        #[doc(alias = "DISPLAY_SPRITE_ATTR_MASK")]
        const SPRITE_ATTRIBUTES = 7 << 4 | 7 << 20 | 1 << 31;
        const _ = !0;
    }

    /// Things that pixels come from.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct Layers: u8 {
        #[doc(alias("BLEND_SRC_BG0", "BLEND_DST_BG0"))]
        const BG0 = 1 << 0;
        #[doc(alias("BLEND_SRC_BG1", "BLEND_DST_BG1"))]
        const BG1 = 1 << 1;
        #[doc(alias("BLEND_SRC_BG2", "BLEND_DST_BG2"))]
        const BG2 = 1 << 2;
        #[doc(alias("BLEND_SRC_BG3", "BLEND_DST_BG3"))]
        const BG3 = 1 << 3;
        #[doc(alias("BLEND_SRC_SPRITE", "BLEND_DST_SPRITE"))]
        const SPRITES = 1 << 4;
        /// Color where nothing else is
        #[doc(alias("BLEND_SRC_BACKDROP", "BLEND_DST_BACKDROP"))]
        const BACKDROP = 1 << 5;
    }

    /// Parts of the screen that can show different layers.
    #[doc(alias = "WINDOW")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct Windows: u8 {
        #[doc(alias = "WINDOW_0")]
        const RECT0 = 1 << 0;
        #[doc(alias = "WINDOW_1")]
        const RECT1 = 1 << 1;
        /// Outside of all windows
        #[doc(alias = "WINDOW_OUT")]
        const OUTSIDE = 1 << 2;
        /// Pixels of sprites in window mode
        #[doc(alias = "WINDOW_OBJ")]
        const SPRITES = 1 << 3;
    }
}

impl DisplayControl {
    /// Moves the tiles of all backgrounds of the main engine by up to 7 times 64 KB.
    #[doc(alias = "DISPLAY_CHAR_BASE")]
    pub const fn tile_offset(n: u32) -> Self {
        Self::from_bits_retain((n & 7) << 24)
    }

    /// Moves the maps of all backgrounds of the main engine by up to 7 times 64 KB.
    #[doc(alias = "DISPLAY_SCREEN_BASE")]
    pub const fn map_offset(n: u32) -> Self {
        Self::from_bits_retain((n & 7) << 27)
    }

    /// Background 0 to 3.
    pub const fn background(layer: u32) -> Self {
        Self::from_bits_retain(1 << (8 + (layer & 3)))
    }
}

impl Windows {
    /// Bits that turn these windows on. The outside has none.
    pub const fn display_bits(self) -> DisplayControl {
        let bits = self.bits() as u32;
        DisplayControl::from_bits_retain((bits & 3) << 13 | (bits >> 3 & 1) << 15)
    }

    /// Bits that show the layers in these windows, for the registers with the content of the
    /// windows as one word. [`Layers::BACKDROP`] stands for blending here.
    pub fn content_bits(self, layers: Layers) -> u32 {
        self.iter_names().fold(0, |mask, (_, window)| {
            mask | u32::from(layers.bits()) << (8 * window.bits().trailing_zeros())
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
#[repr(u8)]
pub enum BlendEffect {
    #[doc(alias = "BLEND_NONE")]
    #[default]
    None = 0,
    #[doc(alias = "BLEND_ALPHA")]
    Alpha = 1,
    #[doc(alias = "BLEND_FADE_WHITE")]
    FadeWhite = 2,
    #[doc(alias = "BLEND_FADE_BLACK")]
    FadeBlack = 3,
}

/// Value of the blend control register: `top` layers are mixed with the `bottom` ones below.
pub const fn blend_control(effect: BlendEffect, top: Layers, bottom: Layers) -> u16 {
    (effect as u16) << 6 | top.bits() as u16 | (bottom.bits() as u16) << 8
}

/// Value of the brightness register for a level from -16 (black) to 16 (white).
pub const fn brightness(level: i32) -> u16 {
    let mode = if level < 0 { 2 } else { 1 };
    let level = level.unsigned_abs();
    mode << 14 | if level > 16 { 16 } else { level as u16 }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum CaptureSize {
    #[doc(alias = "DCAP_SIZE_128x128")]
    S128x128 = 0,
    #[doc(alias = "DCAP_SIZE_256x64")]
    S256x64 = 1,
    #[doc(alias = "DCAP_SIZE_256x128")]
    S256x128 = 2,
    #[doc(alias = "DCAP_SIZE_256x192")]
    S256x192 = 3,
}

impl CaptureSize {
    /// Bytes that are written.
    pub const fn bytes(self) -> u32 {
        [0x8000, 0x8000, 0x1_0000, 0x1_8000][self as usize]
    }
}

/// First source of a capture.
#[doc(alias = "DCAP_SRC_A")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum CaptureScreen {
    /// What the main engine shows
    #[doc(alias = "DCAP_SRC_A_COMPOSITED")]
    Composited = 0,
    #[doc(alias = "DCAP_SRC_A_3DONLY")]
    Only3d = 1,
}

/// Second source of a capture.
#[doc(alias = "DCAP_SRC_B")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum CaptureMemory {
    /// The bank that the main engine shows in a frame buffer mode, from this many times 32 KB on
    #[doc(alias("DCAP_SRC_B_VRAM", "DCAP_SRC_ADDR"))]
    Vram { offset: u8 } = 0,
    /// Pixels that DMA copies from main memory
    #[doc(alias = "DCAP_SRC_B_DISPFIFO")]
    MainMemory = 1,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CaptureSource {
    #[doc(alias = "DCAP_MODE_A")]
    Screen(CaptureScreen),
    #[doc(alias = "DCAP_MODE_B")]
    Memory(CaptureMemory),
    /// Mixes both. The weights are between 0 and 16.
    #[doc(alias("DCAP_MODE_BLEND", "DCAP_A", "DCAP_B"))]
    Blend { screen: CaptureScreen, screen_weight: u8, memory: CaptureMemory, memory_weight: u8 },
}

/// Copies the next frame to VRAM.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Capture {
    pub source: CaptureSource,
    pub size: CaptureSize,
    /// Position in the bank, as a multiple of 32 KB
    pub offset: u8,
}

impl Capture {
    /// Value of the capture register that writes to bank A to D (0 to 3) and starts.
    #[doc(alias("DCAP_BANK", "DCAP_OFFSET", "DCAP_SIZE", "DCAP_SRC", "DCAP_MODE", "DCAP_ENABLE"))]
    pub const fn register(&self, bank: u32) -> u32 {
        const fn screen_bits(source: CaptureScreen) -> u32 {
            (source as u32) << 24
        }
        const fn memory_bits(source: CaptureMemory) -> u32 {
            match source {
                CaptureMemory::Vram { offset } => (offset as u32 & 3) << 26,
                CaptureMemory::MainMemory => 1 << 25,
            }
        }
        let source = match self.source {
            CaptureSource::Screen(screen) => screen_bits(screen),
            CaptureSource::Memory(memory) => 1 << 29 | memory_bits(memory),
            CaptureSource::Blend { screen, screen_weight, memory, memory_weight } => {
                2 << 29
                    | screen_bits(screen)
                    | memory_bits(memory)
                    | screen_weight as u32 & 31
                    | (memory_weight as u32 & 31) << 8
            }
        };
        1 << 31
            | source
            | (self.size as u32) << 20
            | (self.offset as u32 & 3) << 18
            | (bank & 3) << 16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_window_bits() {
        let windows = Windows::RECT1 | Windows::SPRITES;
        assert_eq!(windows.display_bits(), DisplayControl::WINDOW1 | DisplayControl::SPRITE_WINDOW);
        assert_eq!(windows.content_bits(Layers::BG2), 1 << 10 | 1 << 26);
        assert_eq!(Windows::all().content_bits(Layers::SPRITES), 0x1010_1010);
        assert_eq!(Windows::OUTSIDE.display_bits(), DisplayControl::empty());
    }

    #[test]
    fn limits_the_brightness() {
        assert_eq!(brightness(0), 0x4000);
        assert_eq!(brightness(5), 0x4005);
        assert_eq!(brightness(-3), 0x8003);
        assert_eq!(brightness(-200), 0x8010);
    }

    #[test]
    fn packs_capture_settings() {
        let screen = CaptureSource::Screen(CaptureScreen::Only3d);
        let capture = Capture { source: screen, size: CaptureSize::S256x192, offset: 0 };
        assert_eq!(capture.register(3), 0x8133_0000);
        let blend = CaptureSource::Blend {
            screen: CaptureScreen::Composited,
            screen_weight: 9,
            memory: CaptureMemory::Vram { offset: 2 },
            memory_weight: 7,
        };
        let capture = Capture { source: blend, size: CaptureSize::S128x128, offset: 1 };
        assert_eq!(capture.register(1), 0xc805_0709);
        let effect = blend_control(BlendEffect::Alpha, Layers::BG0, Layers::BACKDROP);
        assert_eq!(effect, 0x2041);
    }
}
