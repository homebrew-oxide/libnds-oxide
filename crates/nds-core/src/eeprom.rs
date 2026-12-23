// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2010 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Memory for saved games in cartridges.

/// Connection to the memory chip.
pub trait Bus {
    /// Selects the chip while `talk` runs. The function it gets sends a byte and returns the one
    /// that arrives at the same time.
    fn select<R>(&mut self, talk: impl FnOnce(&mut dyn FnMut(u8) -> u8) -> R) -> R;
}

impl<B: Bus> Bus for &mut B {
    fn select<R>(&mut self, talk: impl FnOnce(&mut dyn FnMut(u8) -> u8) -> R) -> R {
        (**self).select(talk)
    }
}

/// How the chip is addressed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Kind {
    /// 512 bytes, with 9 bits per address
    Tiny = 1,
    /// EEPROM with 16 bits per address
    Eeprom = 2,
    /// Flash memory with 24 bits per address
    Flash = 3,
}

/// Commands of the memory chips. Not all of them know every command.
pub mod command {
    #[doc(alias = "SPI_EEPROM_WRSR")]
    pub const WRITE_STATUS: u8 = 0x01;
    #[doc(alias = "SPI_EEPROM_PP")]
    pub const WRITE: u8 = 0x02;
    #[doc(alias = "SPI_EEPROM_READ")]
    pub const READ: u8 = 0x03;
    #[doc(alias = "SPI_EEPROM_WRDI")]
    pub const DISABLE_WRITING: u8 = 0x04;
    #[doc(alias = "SPI_EEPROM_RDSR")]
    pub const READ_STATUS: u8 = 0x05;
    #[doc(alias = "SPI_EEPROM_WREN")]
    pub const ENABLE_WRITING: u8 = 0x06;
    /// Erases a page of flash memory and writes it.
    #[doc(alias = "SPI_EEPROM_PW")]
    pub const REPLACE_PAGE: u8 = 0x0a;
    #[doc(alias = "SPI_EEPROM_FAST")]
    pub const READ_FAST: u8 = 0x0b;
    #[doc(alias = "SPI_EEPROM_RDID")]
    pub const READ_ID: u8 = 0x9f;
    #[doc(alias = "SPI_EEPROM_RDP")]
    pub const WAKE_UP: u8 = 0xab;
    #[doc(alias = "SPI_EEPROM_DPD")]
    pub const POWER_DOWN: u8 = 0xb9;
    pub const ERASE_SECTOR: u8 = 0xd8;
}

/// Bytes that [`Memory::erase_sector`] erases.
pub const SECTOR: u32 = 0x1_0000;

/// Sends a [command](command) without parameters and returns the answer.
#[doc(alias = "cardEepromCommand")]
pub fn simple_command(bus: &mut impl Bus, command: u8) -> u8 {
    bus.select(|transfer| {
        transfer(command);
        transfer(0)
    })
}

/// Manufacturer and device number of a flash chip. Others return `0xff_ffff`.
#[doc(alias = "cardEepromReadID")]
pub fn read_id(bus: &mut impl Bus) -> u32 {
    bus.select(|transfer| {
        transfer(command::READ_ID);
        (0..3).fold(0, |id, _| id << 8 | u32::from(transfer(0)))
    })
}

/// Finds out how the chip is addressed. Returns `None` if there is no known one.
#[doc(alias = "cardEepromGetType")]
pub fn detect(bus: &mut impl Bus) -> Option<Kind> {
    match (simple_command(bus, command::READ_STATUS), read_id(bus)) {
        (0xff, 0xff_ffff) | (0, 0) => None,
        (0xf0, 0xff_ffff) => Some(Kind::Tiny),
        (0, 0xff_ffff) => Some(Kind::Eeprom),
        (_, 0xff_ffff) => None,
        _ => Some(Kind::Flash),
    }
}

/// Memory chip of a known kind.
#[derive(Debug)]
pub struct Memory<B> {
    bus: B,
    kind: Kind,
}

impl<B: Bus> Memory<B> {
    pub const fn new(bus: B, kind: Kind) -> Self {
        Self { bus, kind }
    }

    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// Size in bytes.
    ///
    /// The size of an EEPROM is found by looking for the address where its contents repeat. If
    /// the same 4 bytes are at a multiple of 8 KB by chance, the result is too small.
    #[doc(alias = "cardEepromGetSize")]
    pub fn size(&mut self) -> u32 {
        match self.kind {
            Kind::Tiny => 512,
            Kind::Eeprom => {
                let mut first = [0; 4];
                self.read(0, &mut first);
                let mut size = 0x2000;
                while size < 0x1_0000 {
                    let mut other = [0; 4];
                    self.read(size, &mut other);
                    if other == first {
                        break;
                    }
                    size += 0x2000;
                }
                size
            }
            Kind::Flash => match read_id(&mut self.bus) {
                // ST
                0x20_4014 => 1024 * 1024,
                0x20_4013 | 0x20_8013 => 512 * 1024,
                0x20_2017 => 8 * 1024 * 1024,
                // Sanyo
                0x62_1100 => 512 * 1024,
                // Macronix
                0xc2_2211 => 128 * 1024,
                _ => 256 * 1024,
            },
        }
    }

    /// Sends a command with an address.
    fn start(kind: Kind, transfer: &mut dyn FnMut(u8) -> u8, command: u8, address: u32) {
        let [low, middle, high, _] = address.to_le_bytes();
        match kind {
            Kind::Tiny => {
                transfer(command | (middle & 1) << 3);
            }
            Kind::Eeprom => {
                transfer(command);
                transfer(middle);
            }
            Kind::Flash => {
                transfer(command);
                transfer(high);
                transfer(middle);
            }
        }
        transfer(low);
    }

    #[doc(alias = "cardReadEeprom")]
    pub fn read(&mut self, address: u32, buffer: &mut [u8]) {
        let kind = self.kind;
        self.bus.select(|transfer| {
            Self::start(kind, transfer, command::READ, address);
            buffer.fill_with(|| transfer(0));
        });
    }

    fn enable_writing(&mut self) {
        self.bus.select(|transfer| {
            transfer(command::ENABLE_WRITING);
        });
    }

    fn wait(&mut self) {
        self.bus.select(|transfer| {
            transfer(command::READ_STATUS);
            while transfer(0) & 1 != 0 {}
        });
    }

    /// Writes data. Flash memory can only be written after it was erased.
    #[doc(alias = "cardWriteEeprom")]
    pub fn write(&mut self, mut address: u32, mut data: &[u8]) {
        let kind = self.kind;
        let page = match kind {
            Kind::Tiny => 16,
            Kind::Eeprom => 32,
            Kind::Flash => 256,
        };
        while !data.is_empty() {
            // The chip would continue at the start of the page after its end.
            let len = (page - address % page).min(data.len() as u32);
            let (now, rest) = data.split_at(len as usize);
            self.enable_writing();
            self.bus.select(|transfer| {
                Self::start(kind, transfer, command::WRITE, address);
                for &byte in now {
                    transfer(byte);
                }
            });
            self.wait();
            address += len;
            data = rest;
        }
    }

    /// Erases the [`SECTOR`] of a flash memory that holds an address. Does nothing for others.
    #[doc(alias = "cardEepromSectorErase")]
    pub fn erase_sector(&mut self, address: u32) {
        if self.kind == Kind::Flash {
            self.enable_writing();
            self.bus.select(|transfer| {
                Self::start(Kind::Flash, transfer, command::ERASE_SECTOR, address);
            });
            self.wait();
        }
    }

    /// Erases a flash memory. Does nothing for others.
    #[doc(alias = "cardEepromChipErase")]
    pub fn erase(&mut self) {
        if self.kind == Kind::Flash {
            for sector in (0..self.size()).step_by(SECTOR as usize) {
                self.erase_sector(sector);
            }
        }
    }
}

#[cfg(test)]
mod tests;
