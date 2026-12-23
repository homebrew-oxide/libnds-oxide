// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2010 Dave Murphy (WinterMute), Michael Noland (joat), Jason Rogers (dovoto)
//! Accessories for the GBA slot of the DS and DS Lite.
//!
//! Claim the slot with `calico::gbacart::open` first. Without that, nothing is found.

use calico::{
    abi::gbacart::{GBA_PHI_4_19, GBA_PHI_MASK, GBA_WAIT_SRAM_18, GBA_WAIT_SRAM_MASK},
    gbacart,
    keypad::Keypad,
};

pub use nds_core::slot2::*;
pub use nds_hw::slot2::*;

/// Finds out what is in the slot.
pub fn detect() -> Option<Accessory> {
    let magic = read_rom(GbaHeader::MAGIC_OFFSET as u32).ok()? as u8;
    Accessory::detect(read_rom(0).ok()?, magic)
}

fn is_rumble_game() -> bool {
    let [a, b, c, d] = RUMBLE_GAME;
    let offset = GbaHeader::GAME_CODE_OFFSET as u32;
    read_rom(GbaHeader::MAGIC_OFFSET as u32).is_ok_and(|v| v as u8 == GbaHeader::MAGIC)
        && read_rom(offset) == Ok(u16::from_le_bytes([a, b]))
        && read_rom(offset + 2) == Ok(u16::from_le_bytes([c, d]))
}

/// Motor of the Rumble Pak, or of a game that has one.
#[doc(alias = "RUMBLE_TYPE")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rumble {
    #[doc(alias = "RUMBLE")]
    Pak,
    #[doc(alias = "WARIOWARE")]
    Game,
}

impl Rumble {
    #[doc(alias = "rumbleIsInserted")]
    pub fn find() -> Option<Self> {
        if is_rumble_game() {
            // Lets the program control the motor.
            write_rom(0xc6, 8).ok()?;
            return Some(Self::Game);
        }
        (detect() == Some(Accessory::RumblePak)).then_some(Self::Pak)
    }

    /// Moves the motor to one of its two positions. It rumbles while the position changes.
    #[doc(alias("rumbleSet", "RUMBLE_PAK", "WARIOWARE_PAK"))]
    pub fn set(self, position: bool) -> Result<(), NotOpen> {
        match self {
            Self::Pak => write_rom(0x1000, u16::from(position) << 1),
            Self::Game => write_rom(0xc4, u16::from(position) << 3),
        }
    }
}

/// Guitar grip with the buttons in [`guitar`].
#[derive(Clone, Copy, Debug)]
pub struct GuitarGrip {
    /// State of the buttons at the last two calls of [`Self::scan`]
    #[doc(alias("guitarGripKeysHeld", "guitarGripKeysDown", "guitarGripKeysUp"))]
    pub buttons: Keypad,
}

impl GuitarGrip {
    #[doc(alias = "guitarGripIsInserted")]
    pub fn find() -> Option<Self> {
        (detect() == Some(Accessory::GuitarGrip)).then_some(Self { buttons: Keypad::new() })
    }

    #[doc(alias = "guitarGripScanKeys")]
    pub fn scan(&mut self) -> Result<(), NotOpen> {
        self.buttons.update((!read_ram(0)?).into());
        Ok(())
    }
}

/// Piano with the keys in [`piano`].
#[derive(Clone, Copy, Debug)]
pub struct Piano {
    /// State of the keys at the last two calls of [`Self::scan`]
    #[doc(alias("pianoKeysHeld", "pianoKeysDown", "pianoKeysUp"))]
    pub keys: Keypad,
}

impl Piano {
    #[doc(alias = "pianoIsInserted")]
    pub fn find() -> Option<Self> {
        (detect() == Some(Accessory::Piano)).then_some(Self { keys: Keypad::new() })
    }

    #[doc(alias("pianoScanKeys", "PIANO_PAK"))]
    pub fn scan(&mut self) -> Result<(), NotOpen> {
        self.keys.update(!read_rom(0x1ff_fffe)?);
        Ok(())
    }
}

/// Paddle with a wheel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Paddle(());

impl Paddle {
    #[doc(alias = "paddleIsInserted")]
    pub fn find() -> Option<Self> {
        (detect() == Some(Accessory::Paddle)).then_some(Self(()))
    }

    /// Position of the wheel. It has 12 bits and wraps.
    #[doc(alias = "paddleRead")]
    pub fn read(self) -> Result<u16, NotOpen> {
        // The paddle needs slow accesses and a clock.
        gbacart::set_timing(GBA_WAIT_SRAM_MASK | GBA_PHI_MASK, GBA_WAIT_SRAM_18 | GBA_PHI_4_19);
        Ok(u16::from_le_bytes([read_ram(0)?, read_ram(1)?]))
    }

    /// Makes the current position 0.
    #[doc(alias = "paddleReset")]
    pub fn reset(self) -> Result<(), NotOpen> {
        write_ram(0, 0)
    }
}
