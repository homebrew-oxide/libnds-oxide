// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2008 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! The two display engines.

use crate::vram::{Bank, BankA, BankB, BankC, BankD, VramCell};
use calico::{
    IrqCell,
    cpu::IrqGuard,
    regs::{REG_DISPCNT_A, REG_DISPCNT_B, REG_MASTER_BRIGHT_A, REG_MASTER_BRIGHT_B, Reg, gfx},
};
use nds_core::color::Color;
use nds_hw::{regs, video};

pub use nds_core::video::*;

#[doc(alias = "SCREEN_WIDTH")]
pub use calico::abi::lcd::LCD_WIDTH;

#[doc(alias = "SCREEN_HEIGHT")]
pub use calico::abi::lcd::LCD_HEIGHT;

/// Display engine. Each one shows its picture on one of the screens.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(usize)]
pub enum Engine {
    /// The only one that can show 3D graphics.
    Main = 0,
    Sub = 1,
}

/// The mosaic registers cannot be read.
static MOSAIC: IrqCell<[u16; 2]> = IrqCell::new([0; 2]);

impl Engine {
    const fn control(self) -> Reg<u32> {
        match self {
            Self::Main => REG_DISPCNT_A,
            Self::Sub => REG_DISPCNT_B,
        }
    }

    pub(crate) const fn reg(self, offset: u32) -> Reg<u16> {
        gfx(self as usize, offset)
    }

    /// Selects what the engine shows. This turns off everything that is not in `extra`.
    #[doc(alias("videoSetMode", "videoSetModeSub"))]
    pub fn set_mode(self, mode: VideoMode, extra: DisplayControl) {
        self.control().write(mode as u32 | extra.bits());
    }

    /// Number of the background mode, between 0 and 6.
    #[doc(alias("videoGetMode", "videoGetModeSub"))]
    pub fn background_mode(self) -> u32 {
        self.control().read() & 7
    }

    /// The whole control register, whose lowest bits belong to the [`VideoMode`].
    pub fn display_control(self) -> DisplayControl {
        DisplayControl::from_bits_retain(self.control().read())
    }

    #[doc(alias = "video3DEnabled")]
    pub fn is_3d_enabled(self) -> bool {
        self.display_control().contains(DisplayControl::ENABLE_3D)
    }

    pub(crate) fn change(self, remove: DisplayControl, add: DisplayControl) {
        let _guard = IrqGuard::new();
        self.control().write((self.control().read() & !remove.bits()) | add.bits());
    }

    /// Shows backgrounds or sprites, turns on windows (see [`Windows::display_bits`]) or uses
    /// extended palettes.
    #[doc(alias("videoBgEnable", "videoBgEnableSub", "oamEnable"))]
    #[doc(alias("windowEnable", "windowEnableSub", "bgExtPaletteEnable", "bgExtPaletteEnableSub"))]
    pub fn enable(self, bits: DisplayControl) {
        self.change(DisplayControl::empty(), bits);
    }

    #[doc(alias("videoBgDisable", "videoBgDisableSub", "oamDisable"))]
    #[doc(alias("windowDisable", "windowDisableSub"))]
    #[doc(alias("bgExtPaletteDisable", "bgExtPaletteDisableSub"))]
    pub fn disable(self, bits: DisplayControl) {
        self.change(bits, DisplayControl::empty());
    }

    /// Fades the screen: -16 is black, 0 normal and 16 white.
    #[doc(alias("setBrightness", "REG_MASTER_BRIGHT", "REG_MASTER_BRIGHT_SUB"))]
    pub fn set_brightness(self, level: i32) {
        let register = match self {
            Self::Main => REG_MASTER_BRIGHT_A,
            Self::Sub => REG_MASTER_BRIGHT_B,
        };
        register.write(brightness(level));
    }

    /// The 256 colors for backgrounds.
    pub const fn background_palette(self) -> &'static [VramCell<u16>] {
        video::background_palette(self as usize)
    }

    /// The 256 colors for sprites.
    pub const fn sprite_palette(self) -> &'static [VramCell<u16>] {
        video::sprite_palette(self as usize)
    }

    /// Changes the color where nothing else is visible.
    #[doc(alias("setBackdropColor", "setBackdropColorSub"))]
    pub fn set_backdrop(self, color: Color) {
        self.background_palette()[0].set(color.0);
    }

    /// Moves the windows [`Windows::RECT0`] and [`Windows::RECT1`]. `right` and `bottom` are not
    /// part of them.
    #[doc(alias("windowSetBounds", "windowSetBoundsSub"))]
    #[doc(alias("WIN0_X0", "WIN0_X1", "WIN0_Y0", "WIN0_Y1", "WIN1_X0", "WIN1_X1", "WIN1_Y0"))]
    #[doc(alias("WIN1_Y1", "SUB_WIN0_X0", "SUB_WIN0_X1", "SUB_WIN0_Y0", "SUB_WIN0_Y1"))]
    #[doc(alias("SUB_WIN1_X0", "SUB_WIN1_X1", "SUB_WIN1_Y0", "SUB_WIN1_Y1"))]
    pub fn set_window_bounds(self, windows: Windows, left: u8, top: u8, right: u8, bottom: u8) {
        for (offset, window) in [(0, Windows::RECT0), (2, Windows::RECT1)] {
            if windows.contains(window) {
                self.reg(0x40 + offset).write(u16::from_be_bytes([left, right]));
                self.reg(0x44 + offset).write(u16::from_be_bytes([top, bottom]));
            }
        }
    }

    /// Shows layers inside windows. [`Layers::BACKDROP`] stands for blending here.
    #[doc(alias("bgWindowEnable", "oamWindowEnable"))]
    pub fn show_in_windows(self, windows: Windows, layers: Layers) {
        let _guard = IrqGuard::new();
        let contents = regs::window_contents(self as usize);
        contents.write(contents.read() | windows.content_bits(layers));
    }

    #[doc(alias("bgWindowDisable", "oamWindowDisable"))]
    pub fn hide_in_windows(self, windows: Windows, layers: Layers) {
        let _guard = IrqGuard::new();
        let contents = regs::window_contents(self as usize);
        contents.write(contents.read() & !windows.content_bits(layers));
    }

    /// Mixes `top` layers with the `bottom` ones behind them, or fades the `top` layers.
    #[doc(alias("REG_BLDCNT", "REG_BLDCNT_SUB"))]
    pub fn set_blend(self, effect: BlendEffect, top: Layers, bottom: Layers) {
        self.reg(0x50).write(blend_control(effect, top, bottom));
    }

    /// Weights of both parts for [`BlendEffect::Alpha`], from 0 to 16.
    #[doc(alias("REG_BLDALPHA", "REG_BLDALPHA_SUB"))]
    pub fn set_blend_weights(self, top: u8, bottom: u8) {
        self.reg(0x52).write(u16::from_le_bytes([top, bottom]));
    }

    /// Strength of the fade effects, from 0 to 16.
    #[doc(alias("REG_BLDY", "REG_BLDY_SUB"))]
    pub fn set_blend_fade(self, level: u8) {
        self.reg(0x54).write(level.into());
    }

    fn set_mosaic(self, shift: u32, width: u8, height: u8) {
        MOSAIC.with(|values| {
            let value = &mut values[self as usize];
            let size = u16::from(width & 15) | u16::from(height & 15) << 4;
            *value = (*value & !(0xff << shift)) | size << shift;
            self.reg(0x4c).write(*value);
        });
    }

    /// Repeats a pixel `width` more times to the right and `height` more times down, for
    /// backgrounds that use the mosaic effect. Both are at most 15.
    #[doc(alias("bgSetMosaic", "bgSetMosaicSub", "REG_MOSAIC", "REG_MOSAIC_SUB"))]
    #[doc(alias("mosaicShadow", "mosaicShadowSub"))]
    pub fn set_background_mosaic(self, width: u8, height: u8) {
        self.set_mosaic(0, width, height);
    }

    /// Like [`Self::set_background_mosaic`] for sprites.
    #[doc(alias("oamSetMosaic", "oamSetMosaicSub"))]
    pub fn set_sprite_mosaic(self, width: u8, height: u8) {
        self.set_mosaic(8, width, height);
    }
}

/// Bank that frame buffer modes show and that captures write to.
pub trait FrameBuffer: Bank {
    /// Mode that shows the bank as a bitmap of opaque colors.
    const MODE: VideoMode;
}

macro_rules! frame_buffers {
    ($($bank:ident $mode:ident)*) => {
        $(
            impl FrameBuffer for $bank {
                const MODE: VideoMode = VideoMode::$mode;
            }
        )*
    };
}

frame_buffers!(BankA FrameBufferA BankB FrameBufferB BankC FrameBufferC BankD FrameBufferD);

/// Copies the next frame of the main engine to a bank.
pub fn start_capture<B: FrameBuffer>(_bank: &B, capture: &Capture) {
    regs::CAPTURE.write(capture.register(B::MODE as u32 >> 18));
}

/// Whether the capture has not finished yet.
pub fn is_capturing() -> bool {
    regs::CAPTURE.read() >> 31 != 0
}

/// Shows two pixels in the mode [`VideoMode::MainMemory`]. Usually, DMA does this.
pub fn push_pixels(pixels: [Color; 2]) {
    regs::DISPLAY_FIFO.write(u32::from(pixels[0].0) | u32::from(pixels[1].0) << 16);
}
