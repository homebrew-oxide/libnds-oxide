// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2008 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Video memory banks.
//!
//! The nine banks have no fixed purpose. A program takes them once with [`Banks::take`]. Each bank
//! can then be used as plain memory, or a method consumes it and maps it to one of the video
//! engines. The result gives access to the memory of the engine, but only to the part that a bank
//! was mapped to.
//!
//! ```ignore
//! let banks = Banks::take().unwrap();
//! let background = banks.a.main_background(0).join(banks.b.main_background(1));
//! let first_tile = background.memory().cells(0x4000, 32).unwrap();
//! ```

use crate::video::Engine;
use calico::{IrqCell, regs::*};
use core::marker::PhantomData;
use nds_hw::{dma, video};

pub use nds_hw::video::{Unit, VramCell, as_words};

/// Bytes of the smallest unit that can be mapped
const PAGE: u32 = 0x4000;

mod private {
    pub trait Bank {
        const ADDRESS: u32;
        const LEN: u32;
        fn control(value: u8);
    }

    pub trait Unmap {
        fn unmap(&self);
    }

    impl<A: Unmap, B: Unmap> Unmap for (A, B) {
        fn unmap(&self) {
            self.0.unmap();
            self.1.unmap();
        }
    }
}
pub(crate) use private::Bank as BankControl;

/// Bank that belongs to the program and is not mapped to a video engine.
pub trait Bank: private::Bank + private::Unmap {
    /// The memory of the bank.
    fn cells(&self) -> &[VramCell<u16>] {
        video::vram(Self::ADDRESS, Self::LEN as usize / 2)
    }

    /// 256 colors of an extended palette. The first index is the number of a background, if the
    /// bank is going to be used for them.
    #[doc(alias("_palette", "_ext_palette"))]
    #[doc(alias(
        "VRAM_E_EXT_PALETTE",
        "VRAM_F_EXT_PALETTE",
        "VRAM_G_EXT_PALETTE",
        "VRAM_H_EXT_PALETTE"
    ))]
    #[doc(alias("VRAM_F_EXT_SPR_PALETTE", "VRAM_G_EXT_SPR_PALETTE", "VRAM_I_EXT_SPR_PALETTE"))]
    fn palette(&self, background: usize, palette: usize) -> &[VramCell<u16>] {
        &self.cells()[(background * 16 + palette) * 256..][..256]
    }
}

/// Enables a bank. The lowest bits say what it is mapped to.
#[doc(alias = "VRAM_ENABLE")]
const ENABLE: u8 = 0x80;

macro_rules! banks {
    ($(
        $(#[$meta:meta])*
        $name:ident($field:ident): $address:literal, $kilobytes:literal KB, $reg:ident;
    )*) => {
        $(
            $(#[$meta])*
            #[derive(Debug)]
            pub struct $name(());

            impl private::Bank for $name {
                const ADDRESS: u32 = $address;
                const LEN: u32 = $kilobytes << 10;

                fn control(value: u8) {
                    $reg.write(value);
                }
            }

            impl private::Unmap for $name {
                fn unmap(&self) {
                    <Self as private::Bank>::control(ENABLE);
                }
            }

            impl Bank for $name {}
        )*

        /// All banks.
        #[doc(alias("vramSetPrimaryBanks", "vramSetBanks_EFG", "VRAM_CR", "s_vramBlock"))]
        #[derive(Debug)]
        pub struct Banks {
            $(pub $field: $name,)*
        }

        impl Banks {
            /// Returns all banks as plain memory. Works once.
            pub fn take() -> Option<Self> {
                if TAKEN.with(|taken| core::mem::replace(taken, true)) {
                    return None;
                }
                let banks = Self { $($field: $name(()),)* };
                $(private::Unmap::unmap(&banks.$field);)*
                Some(banks)
            }
        }
    };
}

banks! {
    /// 128 KB
    #[doc(alias("VRAM_A", "VRAM_A_CR", "VRAM_A_TYPE", "vramSetBankA"))]
    BankA(a): 0x0680_0000, 128 KB, REG_VRAMCNT_A;
    /// 128 KB
    #[doc(alias("VRAM_B", "VRAM_B_CR", "VRAM_B_TYPE", "vramSetBankB"))]
    BankB(b): 0x0682_0000, 128 KB, REG_VRAMCNT_B;
    /// 128 KB
    #[doc(alias("VRAM_C", "VRAM_C_CR", "VRAM_C_TYPE", "vramSetBankC"))]
    BankC(c): 0x0684_0000, 128 KB, REG_VRAMCNT_C;
    /// 128 KB
    #[doc(alias("VRAM_D", "VRAM_D_CR", "VRAM_D_TYPE", "vramSetBankD"))]
    BankD(d): 0x0686_0000, 128 KB, REG_VRAMCNT_D;
    /// 64 KB
    #[doc(alias("VRAM_E", "VRAM_E_CR", "VRAM_E_TYPE", "vramSetBankE"))]
    BankE(e): 0x0688_0000, 64 KB, REG_VRAMCNT_E;
    /// 16 KB
    #[doc(alias("VRAM_F", "VRAM_F_CR", "VRAM_F_TYPE", "vramSetBankF"))]
    BankF(f): 0x0689_0000, 16 KB, REG_VRAMCNT_F;
    /// 16 KB
    #[doc(alias("VRAM_G", "VRAM_G_CR", "VRAM_G_TYPE", "vramSetBankG"))]
    BankG(g): 0x0689_4000, 16 KB, REG_VRAMCNT_G;
    /// 32 KB
    #[doc(alias("VRAM_H", "VRAM_H_CR", "VRAM_H_TYPE", "vramSetBankH"))]
    BankH(h): 0x0689_8000, 32 KB, REG_VRAMCNT_H;
    /// 16 KB
    #[doc(alias("VRAM_I", "VRAM_I_CR", "VRAM_I_TYPE", "vramSetBankI"))]
    BankI(i): 0x068a_0000, 16 KB, REG_VRAMCNT_I;
}

static TAKEN: IrqCell<bool> = IrqCell::new(false);

impl Banks {
    /// Clears the palettes, the sprites and all banks, and gives backgrounds and sprites of both
    /// engines 128 KB each.
    #[doc(alias = "vramDefault")]
    pub fn map_default(self) -> DefaultLayout {
        let clear = |cells: &[VramCell<u16>]| dma::fill(dma::Channel::Dma3, 0, as_words(cells));
        for engine in 0..2 {
            clear(video::background_palette(engine));
            clear(video::sprite_palette(engine));
            clear(video::sprite_attributes(engine));
        }
        for bank in [self.a.cells(), self.b.cells(), self.c.cells(), self.d.cells()] {
            clear(bank);
        }
        for bank in [self.e.cells(), self.f.cells(), self.g.cells(), self.h.cells(), self.i.cells()]
        {
            clear(bank);
        }
        DefaultLayout {
            main_background: self.a.main_background(0),
            main_sprites: self.b.main_sprites(0),
            sub_background: self.c.sub_background(),
            sub_sprites: self.d.sub_sprites(),
            e: self.e,
            f: self.f,
            g: self.g,
            h: self.h,
            i: self.i,
        }
    }
}

/// Result of [`Banks::map_default`].
#[derive(Debug)]
pub struct DefaultLayout {
    pub main_background: Mapped<MainBackground, BankA>,
    pub main_sprites: Mapped<MainSprites, BankB>,
    pub sub_background: Mapped<SubBackground, BankC>,
    pub sub_sprites: Mapped<SubSprites, BankD>,
    pub e: BankE,
    pub f: BankF,
    pub g: BankG,
    pub h: BankH,
    pub i: BankI,
}

/// Memory of a video engine that the program can access.
pub trait Region: Copy {
    #[doc(hidden)]
    const BASE: u32;
    const ENGINE: Engine;
}
/// Memory for tiles, maps and bitmaps of backgrounds.
pub trait BackgroundRegion: Region {}
/// Memory for the graphics of sprites.
pub trait SpriteRegion: Region {}

macro_rules! regions {
    ($($(#[$meta:meta])* $name:ident: $kind:ident, $engine:ident, $base:literal;)*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Copy, Debug)]
            pub enum $name {}

            impl Region for $name {
                const BASE: u32 = $base;
                const ENGINE: Engine = Engine::$engine;
            }

            impl $kind for $name {}
        )*
    };
}

regions! {
    /// Up to 512 KB
    #[doc(alias = "BG_GFX")]
    MainBackground: BackgroundRegion, Main, 0x0600_0000;
    /// Up to 128 KB
    #[doc(alias = "BG_GFX_SUB")]
    SubBackground: BackgroundRegion, Sub, 0x0620_0000;
    /// Up to 256 KB
    #[doc(alias = "SPRITE_GFX")]
    MainSprites: SpriteRegion, Main, 0x0640_0000;
    /// Up to 128 KB
    #[doc(alias = "SPRITE_GFX_SUB")]
    SubSprites: SpriteRegion, Sub, 0x0660_0000;
}

/// Extended palettes of the backgrounds of the main engine. Only the engine can access them.
#[derive(Clone, Copy, Debug)]
pub enum MainBackgroundPalettes {}
#[derive(Clone, Copy, Debug)]
pub enum SubBackgroundPalettes {}
#[derive(Clone, Copy, Debug)]
pub enum MainSpritePalettes {}
#[derive(Clone, Copy, Debug)]
pub enum SubSpritePalettes {}
/// Textures of the 3D engine. Only the engine can access them.
#[derive(Clone, Copy, Debug)]
pub enum Textures {}
#[derive(Clone, Copy, Debug)]
pub enum TexturePalettes {}
/// Work memory of the ARM7.
#[derive(Clone, Copy, Debug)]
pub enum Arm7 {}

/// Banks that are mapped for the purpose `R`.
#[must_use = "the banks stay mapped, and nobody can use them again"]
#[derive(Debug)]
pub struct Mapped<R, B> {
    pages: u32,
    banks: B,
    region: PhantomData<R>,
}

impl<R, B> Mapped<R, B> {
    /// Combines banks that are mapped for the same purpose.
    pub fn join<C>(self, other: Mapped<R, C>) -> Mapped<R, (B, C)> {
        Mapped {
            pages: self.pages | other.pages,
            banks: (self.banks, other.banks),
            region: PhantomData,
        }
    }
}

impl<R, B: private::Unmap> Mapped<R, B> {
    /// Returns the banks as plain memory, with their content.
    #[doc(alias("vramRestorePrimaryBanks", "vramRestoreBanks_EFG"))]
    pub fn unmap(self) -> B {
        self.banks.unmap();
        self.banks
    }
}

impl<R: Region, B> Mapped<R, B> {
    pub const fn memory(&self) -> Memory<'_, R> {
        Memory { pages: self.pages, region: PhantomData }
    }

    /// Keeps the banks mapped for the rest of the program.
    pub fn leak(self) -> Memory<'static, R> {
        Memory { pages: self.pages, region: PhantomData }
    }
}

/// Memory of a video engine, as far as banks are mapped to it. Positions are in bytes.
#[derive(Clone, Copy, Debug)]
pub struct Memory<'v, R> {
    /// Bit for each 16 KB
    pages: u32,
    region: PhantomData<(&'v (), R)>,
}

impl<'v, R: Region> Memory<'v, R> {
    /// Bytes without a gap from a position on.
    pub fn available(self, offset: u32) -> u32 {
        let pages = self.pages.checked_shr(offset / PAGE).unwrap_or(0).trailing_ones();
        (pages * PAGE).saturating_sub(offset % PAGE)
    }

    /// Returns `None` if a part of the range is not mapped or the position is odd.
    pub fn cells(self, offset: u32, len: u32) -> Option<&'v [VramCell<u16>]> {
        let valid = offset.is_multiple_of(2) && self.available(offset) >= len.max(1);
        valid.then(|| video::vram(R::BASE + offset, len as usize / 2))
    }
}

impl Memory<'static, SubBackground> {
    /// Maps bank C, whatever it is used for, and turns off the other banks that can be there.
    pub(crate) fn steal() -> Self {
        BankH::control(0);
        BankI::control(0);
        BankC(()).sub_background().leak()
    }
}

fn map<R, B: Bank>(bank: B, mode: u8, slot: u8, pages: u32) -> Mapped<R, B> {
    B::control(ENABLE | slot << 3 | mode);
    Mapped { pages, banks: bank, region: PhantomData }
}

macro_rules! large_banks {
    ($($bank:ident)*) => {
        $(
            impl $bank {
                /// Maps the bank to the main engine. Slots 0 to 3 have 128 KB each.
                pub fn main_background(self, slot: u8) -> Mapped<MainBackground, Self> {
                    assert!(slot < 4);
                    map(self, 1, slot, 0xff << (8 * slot))
                }

                /// Maps the bank to the 3D engine. Slots 0 to 3 have 128 KB each.
                pub fn textures(self, slot: u8) -> Mapped<Textures, Self> {
                    assert!(slot < 4);
                    map(self, 3, slot, 0)
                }
            }
        )*
    };
}

large_banks!(BankA BankB BankC BankD);

macro_rules! main_sprite_banks {
    ($($bank:ident)*) => {
        $(
            impl $bank {
                /// Maps the bank to the main engine. Slots 0 and 1 have 128 KB each.
                pub fn main_sprites(self, slot: u8) -> Mapped<MainSprites, Self> {
                    assert!(slot < 2);
                    map(self, 2, slot, 0xff << (8 * slot))
                }
            }
        )*
    };
}

main_sprite_banks!(BankA BankB);

macro_rules! arm7_banks {
    ($($bank:ident)*) => {
        $(
            impl $bank {
                /// Gives the bank to the ARM7, which sees it at 0x06000000 (slot 0) or
                /// 0x06020000 (slot 1).
                pub fn arm7(self, slot: u8) -> Mapped<Arm7, Self> {
                    assert!(slot < 2);
                    map(self, 2, slot, 0)
                }
            }
        )*
    };
}

arm7_banks!(BankC BankD);

impl BankC {
    pub fn sub_background(self) -> Mapped<SubBackground, Self> {
        map(self, 4, 0, 0xff)
    }
}

impl BankD {
    pub fn sub_sprites(self) -> Mapped<SubSprites, Self> {
        map(self, 4, 0, 0xff)
    }
}

impl BankE {
    pub fn main_background(self) -> Mapped<MainBackground, Self> {
        map(self, 1, 0, 0xf)
    }

    pub fn main_sprites(self) -> Mapped<MainSprites, Self> {
        map(self, 2, 0, 0xf)
    }

    /// Slots 0 to 3 of the texture palettes.
    pub fn texture_palettes(self) -> Mapped<TexturePalettes, Self> {
        map(self, 3, 0, 0)
    }

    /// All extended palettes of the backgrounds, which use the first half of the bank.
    pub fn main_background_palettes(self) -> Mapped<MainBackgroundPalettes, Self> {
        map(self, 4, 0, 0)
    }
}

/// Position of the small banks F and G, in units of 16 KB.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum SmallSlot {
    Slot0 = 0,
    Slot1 = 1,
    Slot4 = 2,
    Slot5 = 3,
}

impl SmallSlot {
    const fn pages(self) -> u32 {
        [1 << 0, 1 << 1, 1 << 4, 1 << 5][self as usize]
    }
}

macro_rules! small_banks {
    ($($bank:ident)*) => {
        $(
            impl $bank {
                pub fn main_background(self, slot: SmallSlot) -> Mapped<MainBackground, Self> {
                    map(self, 1, slot as u8, slot.pages())
                }

                pub fn main_sprites(self, slot: SmallSlot) -> Mapped<MainSprites, Self> {
                    map(self, 2, slot as u8, slot.pages())
                }

                pub fn texture_palettes(self, slot: SmallSlot) -> Mapped<TexturePalettes, Self> {
                    map(self, 3, slot as u8, 0)
                }

                /// Extended palettes of backgrounds 0 and 1, or of 2 and 3 with `second_half`.
                pub fn main_background_palettes(
                    self,
                    second_half: bool,
                ) -> Mapped<MainBackgroundPalettes, Self> {
                    map(self, 4, second_half.into(), 0)
                }

                /// Extended palettes of the sprites, which use the first half of the bank.
                pub fn main_sprite_palettes(self) -> Mapped<MainSpritePalettes, Self> {
                    map(self, 5, 0, 0)
                }
            }
        )*
    };
}

small_banks!(BankF BankG);

impl BankH {
    pub fn sub_background(self) -> Mapped<SubBackground, Self> {
        map(self, 1, 0, 0b11)
    }

    pub fn sub_background_palettes(self) -> Mapped<SubBackgroundPalettes, Self> {
        map(self, 2, 0, 0)
    }
}

impl BankI {
    /// Maps the bank behind bank H, at 32 KB.
    pub fn sub_background(self) -> Mapped<SubBackground, Self> {
        map(self, 1, 0, 0b100)
    }

    pub fn sub_sprites(self) -> Mapped<SubSprites, Self> {
        map(self, 2, 0, 0b1)
    }

    /// Extended palettes of the sprites, which use the first half of the bank.
    pub fn sub_sprite_palettes(self) -> Mapped<SubSpritePalettes, Self> {
        map(self, 3, 0, 0)
    }
}
