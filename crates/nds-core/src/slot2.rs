// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2014 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Cartridges for the slot of the GBA.

/// Start of a GBA cartridge.
#[doc(alias("sGBAHeader", "tGBAHeader"))]
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct GbaHeader {
    /// Instruction that jumps to the program
    pub entry_point: u32,
    pub logo: [u8; 156],
    pub title: [u8; 12],
    pub game_code: [u8; 4],
    pub maker_code: u16,
    /// Always [`Self::MAGIC`]
    pub is96h: u8,
    /// Console that the game needs
    pub unit_code: u8,
    pub device_code: u8,
    pub unused: [u8; 7],
    pub version: u8,
    /// Complement of the sum of the header
    pub complement: u8,
    pub checksum: u16,
}
const _: () = assert!(size_of::<GbaHeader>() == 0xc0);
const _: () = assert!(core::mem::offset_of!(GbaHeader, game_code) == 0xac);
const _: () = assert!(core::mem::offset_of!(GbaHeader, is96h) == 0xb2);

impl GbaHeader {
    /// Value of [`is96h`](Self::is96h) in every game.
    pub const MAGIC: u8 = 0x96;
    /// Offset of [`is96h`](Self::is96h).
    pub const MAGIC_OFFSET: usize = core::mem::offset_of!(Self, is96h);
    pub const GAME_CODE_OFFSET: usize = core::mem::offset_of!(Self, game_code);
}

/// Accessories for the slot. They are known by the first halfword that is read from them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u16)]
pub enum Accessory {
    RumblePak = 0xfffd,
    GuitarGrip = 0xf9ff,
    Piano = 0xe7ff,
    Paddle = 0xefff,
}

impl Accessory {
    /// Finds out what is in the slot. `magic` is the byte at [`GbaHeader::MAGIC_OFFSET`].
    pub const fn detect(first_halfword: u16, magic: u8) -> Option<Self> {
        if magic == GbaHeader::MAGIC {
            return None;
        }
        Some(match first_halfword {
            0xfffd => Self::RumblePak,
            0xf9ff => Self::GuitarGrip,
            0xe7ff => Self::Piano,
            0xefff => Self::Paddle,
            _ => return None,
        })
    }
}

/// Game codes of games that can rumble.
pub const RUMBLE_GAME: [u8; 4] = *b"RZWE";

/// Buttons of the guitar grip.
#[doc(alias("GUITARGRIP_GREEN", "GUITARGRIP_RED", "GUITARGRIP_YELLOW", "GUITARGRIP_BLUE"))]
pub mod guitar {
    pub const GREEN: u16 = 1 << 6;
    pub const RED: u16 = 1 << 5;
    pub const YELLOW: u16 = 1 << 4;
    pub const BLUE: u16 = 1 << 3;
}

/// Keys of the piano, from the lower to the higher C.
#[doc(alias("PIANO_C", "PIANO_CS", "PIANO_D", "PIANO_DS", "PIANO_E", "PIANO_F", "PIANO_FS"))]
#[doc(alias("PIANO_G", "PIANO_GS", "PIANO_A", "PIANO_AS", "PIANO_B", "PIANO_C2"))]
pub mod piano {
    pub const C: u16 = 1 << 0;
    pub const C_SHARP: u16 = 1 << 1;
    pub const D: u16 = 1 << 2;
    pub const D_SHARP: u16 = 1 << 3;
    pub const E: u16 = 1 << 4;
    pub const F: u16 = 1 << 5;
    pub const F_SHARP: u16 = 1 << 6;
    pub const G: u16 = 1 << 7;
    pub const G_SHARP: u16 = 1 << 8;
    pub const A: u16 = 1 << 9;
    pub const A_SHARP: u16 = 1 << 10;
    pub const B: u16 = 1 << 13;
    pub const HIGH_C: u16 = 1 << 14;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_accessories() {
        for accessory in
            [Accessory::RumblePak, Accessory::GuitarGrip, Accessory::Piano, Accessory::Paddle]
        {
            assert_eq!(Accessory::detect(accessory as u16, 0xff), Some(accessory));
            assert_eq!(Accessory::detect(accessory as u16, 0x96), None);
        }
        assert_eq!(Accessory::detect(0xffff, 0xff), None);
    }
}
