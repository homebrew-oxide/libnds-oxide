// SPDX-License-Identifier: Zlib

use super::*;
use alloc::{vec, vec::Vec};

/// Simulated chip.
struct Chip {
    kind: Kind,
    id: u32,
    status: u8,
    memory: Vec<u8>,
    writable: bool,
    /// How often the chip still says that it is busy
    busy: u8,
}

impl Chip {
    fn new(kind: Kind, id: u32, status: u8, size: usize) -> Self {
        let memory = (0..size).map(|i| (i / 7 + i / 0x800) as u8).collect();
        Self { kind, id, status, memory, writable: false, busy: 0 }
    }

    fn answer(&mut self, bytes: &[u8]) -> u8 {
        let (&command, params) = bytes.split_first().unwrap();
        let tiny = self.kind == Kind::Tiny;
        let address_len = [1, 2, 3][self.kind as usize - 1];
        let high = if tiny { usize::from(command >> 3 & 1) } else { 0 };
        match if tiny { command & !8 } else { command } {
            0x9f => params.len().checked_sub(1).map_or(0xff, |i| self.id.to_be_bytes()[1 + i]),
            0x05 if !params.is_empty() && self.busy > 0 => {
                self.busy -= 1;
                self.status | 1
            }
            0x05 => self.status,
            0x06 => {
                self.writable = true;
                0xff
            }
            0xd8 if params.len() == 3 => {
                assert!(core::mem::take(&mut self.writable));
                let sector = usize::from(params[0]) << 16;
                self.memory[sector..sector + 0x1_0000].fill(0xff);
                self.busy = 3;
                0xff
            }
            command @ (2 | 3) if params.len() > address_len => {
                let (address, data) = params.split_at(address_len);
                let start = address.iter().fold(high, |v, byte| v << 8 | usize::from(*byte));
                let size = self.memory.len();
                if command == 3 {
                    return self.memory[(start + data.len() - 1) % size];
                }
                assert!(self.writable);
                let page = [16, 32, 256][self.kind as usize - 1];
                let offset = (start + data.len() - 1) % page;
                self.memory[(start / page * page + offset) % size] = data[data.len() - 1];
                self.busy = 3;
                0xff
            }
            _ => 0xff,
        }
    }
}

impl Bus for &mut Chip {
    fn select<R>(&mut self, talk: impl FnOnce(&mut dyn FnMut(u8) -> u8) -> R) -> R {
        let mut bytes = Vec::new();
        let result = talk(&mut |byte| {
            bytes.push(byte);
            self.answer(&bytes)
        });
        if bytes[0] & !8 == 2 {
            self.writable = false;
        }
        result
    }
}

fn chips() -> [Chip; 3] {
    [
        Chip::new(Kind::Tiny, 0xff_ffff, 0xf0, 512),
        Chip::new(Kind::Eeprom, 0xff_ffff, 0, 0x2000),
        Chip::new(Kind::Flash, 0x20_4013, 0, 512 * 1024),
    ]
}

#[test]
fn detects_chips() {
    for mut chip in chips() {
        let (kind, size) = (chip.kind, chip.memory.len() as u32);
        assert_eq!(detect(&mut &mut chip), Some(kind));
        assert_eq!(Memory::new(&mut chip, kind).size(), size);
    }
    let mut large = Chip::new(Kind::Eeprom, 0xff_ffff, 0, 0x1_0000);
    assert_eq!(Memory::new(&mut large, Kind::Eeprom).size(), 0x1_0000);
    for (id, status) in [(0xff_ffff, 0xff), (0, 0), (0xff_ffff, 0x12)] {
        assert_eq!(detect(&mut &mut Chip::new(Kind::Flash, id, status, 1)), None);
    }
}

#[test]
fn reads_and_writes_across_pages() {
    for mut chip in chips() {
        let kind = chip.kind;
        let mut expected = chip.memory.clone();
        let mut memory = Memory::new(&mut chip, kind);
        let data: Vec<u8> = (0..300).map(|i| (i * 3) as u8).collect();
        memory.write(0x8d, &data);
        let mut read = vec![0; 310];
        memory.read(0x88, &mut read);
        expected[0x8d..0x8d + 300].copy_from_slice(&data);
        assert_eq!(read, expected[0x88..0x88 + 310]);
        assert_eq!(chip.memory, expected);
    }
}

#[test]
fn erases_flash_only() {
    for mut chip in chips() {
        let before = chip.memory.clone();
        let kind = chip.kind;
        let mut memory = Memory::new(&mut chip, kind);
        memory.erase_sector(0x1_2345);
        let flash = kind == Kind::Flash;
        assert_eq!(chip.memory != before, flash);
        if flash {
            assert_eq!(chip.memory[..0x1_0000], before[..0x1_0000]);
            assert!(chip.memory[0x1_0000..0x2_0000].iter().all(|byte| *byte == 0xff));
            Memory::new(&mut chip, kind).erase();
            assert!(chip.memory.iter().all(|byte| *byte == 0xff));
        }
    }
}
