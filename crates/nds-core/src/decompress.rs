// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2011 Dave Murphy (WinterMute)
//! Decompression of the formats that the BIOS knows.
//!
//! The source is any iterator over bytes, so that data can come from a file. Unlike the BIOS,
//! this stops at the end of the destination and notices broken data.

/// Takes the decompressed bytes.
pub trait Output {
    /// Adds a byte. Returns `false` if there is no space left.
    fn push(&mut self, byte: u8) -> bool;

    /// Byte that was added `distance` bytes ago, or `None` if there are not as many. 1 is the
    /// last one.
    fn recent(&self, distance: usize) -> Option<u8>;
}

/// Bytes in main memory.
pub struct Buffer<'a> {
    bytes: &'a mut [u8],
    len: usize,
}

impl<'a> Buffer<'a> {
    pub const fn new(bytes: &'a mut [u8]) -> Self {
        Self { bytes, len: 0 }
    }

    /// The bytes so far.
    pub fn written(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl Output for Buffer<'_> {
    fn push(&mut self, byte: u8) -> bool {
        let Some(slot) = self.bytes.get_mut(self.len) else { return false };
        *slot = byte;
        self.len += 1;
        true
    }

    fn recent(&self, distance: usize) -> Option<u8> {
        self.bytes.get(self.len.checked_sub(distance)?).copied()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DecompressError {
    /// The first byte does not name a known format.
    UnknownFormat(u8),
    /// The data ends too early.
    Truncated,
    /// The data refers to bytes that do not exist.
    BadReference,
    /// The destination is too small.
    NoSpace,
}

impl core::fmt::Display for DecompressError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownFormat(format) => write!(f, "unknown compression format {format:#04x}"),
            Self::Truncated => f.write_str("the compressed data ends too early"),
            Self::BadReference => f.write_str("the compressed data is broken"),
            Self::NoSpace => f.write_str("the decompressed data does not fit"),
        }
    }
}

impl core::error::Error for DecompressError {}

struct Source<I>(I);

impl<I: Iterator<Item = u8>> Source<I> {
    fn byte(&mut self) -> Result<u8, DecompressError> {
        self.0.next().ok_or(DecompressError::Truncated)
    }

    fn word(&mut self) -> Result<u32, DecompressError> {
        Ok(u32::from_le_bytes([self.byte()?, self.byte()?, self.byte()?, self.byte()?]))
    }
}

/// Decompresses LZ77, Huffman or run length encoded data and returns its size.
///
/// The first word has the format and the size.
#[doc(alias("decompressStream", "DecompressType"))]
pub fn decompress(
    source: impl IntoIterator<Item = u8>,
    out: &mut impl Output,
) -> Result<usize, DecompressError> {
    let mut source = Source(source.into_iter());
    let header = source.word()?;
    let len = (header >> 8) as usize;
    match header as u8 {
        0x10 => lz77(&mut source, out, len),
        0x24 => huffman(&mut source, out, len, 4),
        0x28 => huffman(&mut source, out, len, 8),
        0x30 => run_length(&mut source, out, len),
        format => Err(DecompressError::UnknownFormat(format)),
    }?;
    Ok(len)
}

fn push(out: &mut impl Output, byte: u8) -> Result<(), DecompressError> {
    if out.push(byte) { Ok(()) } else { Err(DecompressError::NoSpace) }
}

fn lz77(
    source: &mut Source<impl Iterator<Item = u8>>,
    out: &mut impl Output,
    len: usize,
) -> Result<(), DecompressError> {
    let mut left = len;
    while left > 0 {
        let mut flags = source.byte()?;
        for _ in 0..8 {
            if left == 0 {
                break;
            }
            if flags & 0x80 == 0 {
                push(out, source.byte()?)?;
                left -= 1;
            } else {
                let (high, low) = (source.byte()?, source.byte()?);
                let distance = usize::from(high & 15) << 8 | usize::from(low);
                for _ in 0..(usize::from(high >> 4) + 3).min(left) {
                    let byte = out.recent(distance + 1).ok_or(DecompressError::BadReference)?;
                    push(out, byte)?;
                    left -= 1;
                }
            }
            flags <<= 1;
        }
    }
    Ok(())
}

fn run_length(
    source: &mut Source<impl Iterator<Item = u8>>,
    out: &mut impl Output,
    len: usize,
) -> Result<(), DecompressError> {
    let mut left = len;
    while left > 0 {
        let flag = source.byte()?;
        let count = usize::from(flag & 0x7f);
        if flag & 0x80 != 0 {
            let count = (count + 3).min(left);
            let byte = source.byte()?;
            for _ in 0..count {
                push(out, byte)?;
            }
            left -= count;
        } else {
            let count = (count + 1).min(left);
            for _ in 0..count {
                push(out, source.byte()?)?;
            }
            left -= count;
        }
    }
    Ok(())
}

/// The nodes of the tree are bytes. The low bits say how far the pair of children is away, and the
/// two highest ones which of them are values.
fn huffman(
    source: &mut Source<impl Iterator<Item = u8>>,
    out: &mut impl Output,
    len: usize,
    bits: u32,
) -> Result<(), DecompressError> {
    const ROOT: usize = 1;
    let mut tree = [0; 512];
    tree[0] = source.byte()?;
    let tree_len = (usize::from(tree[0]) + 1) * 2;
    for node in &mut tree[1..tree_len] {
        *node = source.byte()?;
    }

    let mut left = len;
    let mut node = ROOT;
    // Values with 4 bits form bytes, starting with the low half.
    let (mut byte, mut filled) = (0, 0);
    while left > 0 {
        let word = source.word()?;
        for i in (0..32).rev() {
            let right = (word >> i & 1) as usize;
            let child = (node & !1) + usize::from(tree[node] & 0x3f) * 2 + 2 + right;
            let is_value = tree[node] << right & 0x80 != 0;
            let value = *tree[..tree_len].get(child).ok_or(DecompressError::BadReference)?;
            if !is_value {
                node = child;
                continue;
            }
            node = ROOT;
            byte |= value << filled;
            filled += bits;
            if filled == 8 {
                push(out, byte)?;
                (byte, filled) = (0, 0);
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
