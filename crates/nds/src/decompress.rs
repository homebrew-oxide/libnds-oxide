// SPDX-License-Identifier: Zlib
//! Decompression to main memory and video memory.

use crate::vram::VramCell;

pub use nds_core::decompress::*;

/// Collects bytes to halfwords, because video memory does not take single bytes.
struct Cells<'a> {
    cells: &'a [VramCell<u16>],
    len: usize,
    last: u8,
}

impl Output for Cells<'_> {
    fn push(&mut self, byte: u8) -> bool {
        let Some(cell) = self.cells.get(self.len / 2) else { return false };
        if self.len % 2 == 1 {
            cell.set(u16::from_le_bytes([self.last, byte]));
        }
        self.last = byte;
        self.len += 1;
        true
    }

    fn recent(&self, distance: usize) -> Option<u8> {
        if distance == 1 && self.len > 0 {
            return Some(self.last);
        }
        let index = self.len.checked_sub(distance)?;
        self.cells.get(index / 2).map(|cell| cell.get().to_le_bytes()[index % 2])
    }
}

/// Decompresses to video memory and returns the size in bytes.
pub fn decompress_to_vram(
    source: impl IntoIterator<Item = u8>,
    cells: &[VramCell<u16>],
) -> Result<usize, DecompressError> {
    let mut output = Cells { cells, len: 0, last: 0 };
    let len = decompress(source, &mut output)?;
    if len % 2 == 1 {
        output.push(0);
    }
    Ok(len)
}
