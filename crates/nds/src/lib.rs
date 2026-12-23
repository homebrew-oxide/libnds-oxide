// SPDX-License-Identifier: Zlib
//! Library for ARM9 programs on the Nintendo DS and DSi.
//!
//! It builds on [`calico`], which has threads, interrupts, storage and the start of the program.
//! Link programs with `-Tds9.ld` and start them with [`entry!`]. They need a program for the ARM7
//! as well, such as the one in `nds7`.
//!
//! With the default features, the crate provides the heap and shows panics on the lower screen.

#![no_std]
#![cfg(all(target_arch = "arm", target_feature = "v5te"))]
#![deny(unsafe_code)]

extern crate alloc;

pub mod background;
pub mod cache;
pub mod console;
pub mod decompress;
pub mod exception;
pub mod gl;
pub mod input;
pub mod keyboard;
pub mod slot2;
pub mod sound;
pub mod sprite;
pub mod system;
pub mod video;
pub mod vram;

pub use calico;
pub use calico::{entry, main_stack_size};
pub use nds_common::{bios, card, interrupt, ipc, memory, timer};
pub use nds_core::{color, dldi, fixed, image, matrix, trig};
pub use nds_hw::dma;

/// Vectors, and fixed-point math with the division and square root unit.
pub mod math {
    pub use nds_core::math::*;
    pub use nds_hw::math::*;
}

/// Heap in the main memory that the program leaves free.
pub mod heap {
    pub use nds_hw::heap::Allocator;

    #[cfg(feature = "allocator")]
    #[global_allocator]
    pub static ALLOCATOR: Allocator = Allocator::new();
}
