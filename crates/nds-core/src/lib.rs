// SPDX-License-Identifier: Zlib
//! The parts of the library that do not touch the hardware.
//!
//! Everything here works on any host. The `nds` crate connects it to the console.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod background;
pub mod color;
pub mod console;
pub mod decompress;
pub mod dldi;
pub mod eeprom;
pub mod exception;
pub mod fixed;
pub mod gl2d;
pub mod gx;
pub mod heap;
pub mod image;
pub mod input;
pub mod keyboard;
pub mod math;
pub mod matrix;
pub mod slot2;
mod space;
pub mod sprite;
pub mod texture;
pub mod trig;
pub mod video;

#[cfg(test)]
mod test_util {
    /// FNV-1a hash of the values as little-endian words.
    pub fn fnv(values: impl IntoIterator<Item = i32>) -> u32 {
        fnv_bytes(values.into_iter().flat_map(i32::to_le_bytes))
    }

    pub fn fnv_bytes(bytes: impl IntoIterator<Item = u8>) -> u32 {
        bytes
            .into_iter()
            .fold(0x811c_9dc5, |h, byte| (h ^ u32::from(byte)).wrapping_mul(0x0100_0193))
    }
}
