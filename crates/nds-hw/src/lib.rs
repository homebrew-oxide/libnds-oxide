// SPDX-License-Identifier: Zlib
//! The only crate of nds that talks to the hardware directly, next to `calico-hw`.
//!
//! It is empty on hosts other than the two processors of the console.

#![no_std]
#![cfg(target_arch = "arm")]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod heap;

#[cfg(target_feature = "v5te")]
pub mod clock;
#[cfg(target_feature = "v5te")]
pub mod dma;
#[cfg(target_feature = "v5te")]
pub mod exception;
#[cfg(target_feature = "v5te")]
pub mod math;
#[cfg(target_feature = "v5te")]
pub mod regs;
#[cfg(not(target_feature = "v5te"))]
pub mod serial;
#[cfg(target_feature = "v5te")]
pub mod slot2;
#[cfg(target_feature = "v5te")]
pub mod video;
