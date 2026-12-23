// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2010 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Direct access to the DS card.
//!
//! `calico::ntrcard` reads the card that the program came from. This module is for programs that
//! talk to other cards or to their memory for saved games.

use calico::{
    abi::ntrcard::*,
    bios::wait_by_loop,
    ntrcard,
    regs::{
        REG_NTRCARD_CNT, REG_NTRCARD_FIFO, REG_NTRCARD_ROMCMD_HI, REG_NTRCARD_ROMCMD_LO,
        REG_NTRCARD_ROMCNT, REG_NTRCARD_SPIDATA,
    },
};

pub use calico::ntrcard::Error;
#[doc(alias("enableSlot1", "disableSlot1"))]
pub use calico::scfg::set_card_power;
pub use nds_core::eeprom;

/// First byte of a command.
pub mod command {
    #[doc(alias = "CARD_CMD_DUMMY")]
    pub const DUMMY: u8 = 0x9f;
    #[doc(alias = "CARD_CMD_HEADER_READ")]
    pub const READ_HEADER: u8 = 0x00;
    #[doc(alias = "CARD_CMD_HEADER_CHIPID")]
    pub const READ_CHIP_ID: u8 = 0x90;
    /// Starts to encrypt commands with KEY1.
    #[doc(alias = "CARD_CMD_ACTIVATE_BF")]
    pub const ACTIVATE_KEY1: u8 = 0x3c;
    /// Starts to encrypt commands and data with KEY2.
    #[doc(alias = "CARD_CMD_ACTIVATE_SEC")]
    pub const ACTIVATE_KEY2: u8 = 0x40;
    #[doc(alias = "CARD_CMD_SECURE_CHIPID")]
    pub const SECURE_READ_CHIP_ID: u8 = 0x10;
    #[doc(alias = "CARD_CMD_SECURE_READ")]
    pub const SECURE_READ: u8 = 0x20;
    #[doc(alias = "CARD_CMD_DISABLE_SEC")]
    pub const DISABLE_KEY2: u8 = 0x60;
    #[doc(alias = "CARD_CMD_DATA_MODE")]
    pub const ENTER_DATA_MODE: u8 = 0xa0;
    #[doc(alias = "CARD_CMD_DATA_READ")]
    pub const READ_DATA: u8 = 0xb7;
    #[doc(alias = "CARD_CMD_DATA_CHIPID")]
    pub const DATA_READ_CHIP_ID: u8 = 0xb8;
}

/// Bits for the settings of a transfer.
pub mod control {
    #[doc(alias = "CARD_BLK_SIZE")]
    pub use calico::abi::ntrcard::ntrcard_romcnt_blk_size as block_size;
    #[doc(alias = "CARD_DELAY1")]
    pub use calico::abi::ntrcard::ntrcard_romcnt_gap1_len as delay1;
    #[doc(alias = "CARD_DELAY2")]
    pub use calico::abi::ntrcard::ntrcard_romcnt_gap2_len as delay2;
    pub use calico::abi::ntrcard::{
        NTRCARD_ROMCNT_BUSY, NTRCARD_ROMCNT_CLK_DIV_8, NTRCARD_ROMCNT_CLK_GAP_ON,
        NTRCARD_ROMCNT_DATA_READY, NTRCARD_ROMCNT_ENCR_CMD, NTRCARD_ROMCNT_ENCR_DATA,
        NTRCARD_ROMCNT_ENCR_ENABLE, NTRCARD_ROMCNT_NO_RESET, NTRCARD_ROMCNT_SEED_APPLY,
        NTRCARD_ROMCNT_START, NTRCARD_ROMCNT_WRITE,
    };
}

const ACTIVATE: u32 = NTRCARD_ROMCNT_START | NTRCARD_ROMCNT_NO_RESET;

/// The slot, while this processor owns it.
#[derive(Debug)]
pub struct Card(());

/// Builds a command with a parameter, in the order in which the card gets the bytes.
#[doc(alias = "cardParamCommand")]
pub const fn command_with_parameter(command: u8, parameter: u32) -> [u8; 8] {
    let [a, b, c, d] = parameter.to_be_bytes();
    [command, a, b, c, d, 0, 0, 0]
}

fn wait_until_idle() {
    while REG_NTRCARD_ROMCNT.read() & NTRCARD_ROMCNT_BUSY != 0 {}
}

impl Card {
    /// Claims the slot. `calico::ntrcard` does not know about commands that are sent here, so call
    /// `calico::ntrcard::clear_state` before using it again.
    pub fn open() -> Result<Self, Error> {
        ntrcard::open()?;
        Ok(Self(()))
    }

    /// Sets the command for the next transfer.
    #[doc(alias("cardWriteCommand", "REG_CARD_COMMAND"))]
    pub fn write_command(&mut self, command: [u8; 8]) {
        let spi = REG_NTRCARD_CNT.read() & 0xff;
        REG_NTRCARD_CNT.write(spi | (NTRCARD_CNT_ENABLE | NTRCARD_CNT_TX_IE) as u16);
        let [a, b, c, d, e, f, g, h] = command;
        REG_NTRCARD_ROMCMD_HI.write(u32::from_le_bytes([a, b, c, d]));
        REG_NTRCARD_ROMCMD_LO.write(u32::from_le_bytes([e, f, g, h]));
    }

    /// Sends a command and passes on the words of the answer.
    fn transfer(&mut self, command: [u8; 8], control: u32, mut word: impl FnMut(u32)) {
        self.write_command(command);
        REG_NTRCARD_ROMCNT.write(control);
        loop {
            let status = REG_NTRCARD_ROMCNT.read();
            if status & NTRCARD_ROMCNT_DATA_READY != 0 {
                word(REG_NTRCARD_FIFO.read());
            }
            if status & NTRCARD_ROMCNT_BUSY == 0 {
                break;
            }
        }
    }

    /// Sends a command and stores the answer. What does not fit is dropped. `control` needs
    /// [`NTRCARD_ROMCNT_START`] and a block size.
    #[doc(alias = "cardPolledTransfer")]
    pub fn read(&mut self, command: [u8; 8], control: u32, destination: &mut [u32]) {
        let mut slots = destination.iter_mut();
        self.transfer(command, control, |word| {
            if let Some(slot) = slots.next() {
                *slot = word;
            }
        });
    }

    /// Sends a command whose answer is a single word.
    #[doc(alias = "cardWriteAndRead")]
    pub fn read_word(&mut self, command: [u8; 8], control: u32) -> u32 {
        let mut answer = 0;
        let control = control | ACTIVATE | ntrcard_romcnt_blk_size(7);
        self.transfer(command, control, |word| answer = word);
        answer
    }

    #[doc(alias = "cardReadID")]
    pub fn read_chip_id(&mut self, control: u32) -> NtrChipId {
        NtrChipId(self.read_word(command_with_parameter(command::READ_CHIP_ID, 0), control))
    }

    /// Sends the first command that a card needs after it gets power.
    #[doc(alias = "cardReset")]
    pub fn reset(&mut self) {
        let control = ACTIVATE
            | NTRCARD_ROMCNT_CLK_DIV_8
            | ntrcard_romcnt_blk_size(5)
            | ntrcard_romcnt_gap2_len(0x18);
        self.transfer(command_with_parameter(command::DUMMY, 0), control, |_| ());
    }

    /// Resets the card and reads its header.
    #[doc(alias = "cardReadHeader")]
    pub fn read_header(&mut self) -> [u32; 128] {
        REG_NTRCARD_ROMCNT.write(0);
        REG_NTRCARD_CNT.modify(|control| control & 0xff);
        wait_by_loop(167_550);
        REG_NTRCARD_CNT
            .modify(|control| control & 0xff | (NTRCARD_CNT_ENABLE | NTRCARD_CNT_TX_IE) as u16);
        REG_NTRCARD_ROMCNT.write(NTRCARD_ROMCNT_NO_RESET | NTRCARD_ROMCNT_SEED_APPLY);
        wait_until_idle();
        self.reset();
        wait_until_idle();
        let control = ACTIVATE
            | NTRCARD_ROMCNT_CLK_DIV_8
            | ntrcard_romcnt_blk_size(1)
            | ntrcard_romcnt_gap1_len(0x1fff)
            | ntrcard_romcnt_gap2_len(0x3f);
        let mut header = [0; 128];
        self.read(command_with_parameter(command::READ_HEADER, 0), control, &mut header);
        header
    }

    /// Finds the memory for saved games. Returns `None` if there is no known one.
    pub fn saved_game(&mut self) -> Option<eeprom::Memory<&mut Self>> {
        let kind = eeprom::detect(self)?;
        Some(eeprom::Memory::new(self, kind))
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        ntrcard::close();
    }
}

#[doc(alias("eepromWaitBusy", "CARD_SPI_BUSY"))]
fn wait_spi() {
    while u32::from(REG_NTRCARD_CNT.read()) & NTRCARD_CNT_SPI_BUSY != 0 {}
}

/// Talks to the memory for saved games.
impl eeprom::Bus for Card {
    fn select<R>(&mut self, talk: impl FnOnce(&mut dyn FnMut(u8) -> u8) -> R) -> R {
        let hold = NTRCARD_CNT_SPI_HOLD as u16;
        REG_NTRCARD_CNT.write((NTRCARD_CNT_ENABLE | NTRCARD_CNT_MODE_SPI) as u16 | hold);
        let result = talk(&mut |byte| {
            REG_NTRCARD_SPIDATA.write(byte.into());
            wait_spi();
            REG_NTRCARD_SPIDATA.read() as u8
        });
        REG_NTRCARD_CNT.write(hold);
        result
    }
}
