// SPDX-License-Identifier: Zlib
//! Library for ARM9 programs on the Nintendo DS.

#![no_std]
#![cfg(all(target_arch = "arm", target_feature = "v5te"))]
#![deny(unsafe_code)]

extern crate alloc;

pub mod background;
pub mod console;
pub mod decompress;
pub mod gl;
pub mod keyboard;
pub mod sprite;
pub mod video;
pub mod vram;
