// SPDX-License-Identifier: Zlib
//! The parts of `nds` and `nds7` that are the same on both processors.

#![no_std]
#![cfg(target_arch = "arm")]
#![deny(unsafe_code)]

pub mod bios;
pub mod card;
pub mod interrupt;
pub mod ipc;
pub mod memory;
pub mod system;
pub mod timer;
