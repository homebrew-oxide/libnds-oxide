// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Copies and fills by DMA, with the cache taken care of.
//!
//! DMA cannot reach the tightly coupled memory, which includes the stack of the main thread. The
//! functions use the processor for such memory.

use crate::video::{Unit, VramCell};
use calico_abi::dma::*;
use calico_hw::{
    cache,
    cpu::IrqGuard,
    dma::{self, DmaMode, DmaTiming},
    mem::is_shared,
    regs::{REG_NTRCARD_FIFO, REG_NTRCARD_ROMCNT},
};
use core::ops::Range;

/// One of the four DMA channels. Lower ones have a higher priority.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(usize)]
pub enum Channel {
    Dma0,
    Dma1,
    Dma2,
    Dma3,
}

impl Channel {
    pub const ALL: [Self; 4] = [Self::Dma0, Self::Dma1, Self::Dma2, Self::Dma3];

    #[doc(alias = "dmaBusy")]
    pub fn is_busy(self) -> bool {
        dma::is_busy(self as usize)
    }

    pub fn wait(self) {
        dma::busy_wait(self as usize);
    }
}

const LINE: usize = 32;
/// Longest transfer. The register would take 0 for one more.
const MAX_UNITS: usize = arm9::DMA_WCOUNT_MASK as usize;

mod private {
    use super::*;

    pub trait Source<T>: Copy {
        fn len(self) -> usize;
        fn get(self, index: usize) -> T;
        /// Address of the first unit after making the data visible for DMA, if that is possible.
        fn prepare(self) -> Option<u32>;
    }

    pub trait Target<T> {
        fn len(&self) -> usize;
        /// Part that DMA can write, made of whole cache lines.
        fn reachable(&self) -> Range<usize>;
        fn set(&mut self, index: usize, value: T);
        /// Drops cached data of the part returned by `reachable`, and returns the address of the
        /// first unit.
        fn prepare(&mut self) -> *mut T;
    }
}

/// Data that can be copied: `&[T]` or `&[VramCell<T>]`.
pub trait Source<T>: private::Source<T> {}
impl<T: Unit> Source<T> for &[T] {}
impl<T: Unit> Source<T> for &[VramCell<T>] {}

/// Where a copy can go: `&mut [T]` or `&[VramCell<T>]`.
pub trait Target<T>: private::Target<T> {}
impl<T: Unit> Target<T> for &mut [T] {}
impl<T: Unit> Target<T> for &[VramCell<T>] {}

impl<T: Unit> private::Source<T> for &[T] {
    fn len(self) -> usize {
        <[T]>::len(self)
    }

    fn get(self, index: usize) -> T {
        self[index]
    }

    fn prepare(self) -> Option<u32> {
        is_shared(self.as_ptr()).then(|| {
            cache::dcache_flush(self.as_ptr(), size_of_val(self));
            self.as_ptr() as usize as u32
        })
    }
}

impl<T: Unit> private::Source<T> for &[VramCell<T>] {
    fn len(self) -> usize {
        <[_]>::len(self)
    }

    fn get(self, index: usize) -> T {
        self[index].get()
    }

    fn prepare(self) -> Option<u32> {
        Some(self.as_ptr() as usize as u32)
    }
}

impl<T: Unit> private::Target<T> for &mut [T] {
    fn len(&self) -> usize {
        <[T]>::len(self)
    }

    fn reachable(&self) -> Range<usize> {
        if !is_shared(self.as_ptr()) {
            return 0..0;
        }
        let len = <[T]>::len(self);
        let start = self.as_ptr().align_offset(LINE).min(len);
        let units = LINE / size_of::<T>();
        start..start + (len - start) / units * units
    }

    fn set(&mut self, index: usize, value: T) {
        self[index] = value;
    }

    fn prepare(&mut self) -> *mut T {
        let part = &self[private::Target::reachable(self)];
        // SAFETY: these are whole lines of memory that is borrowed here and about to be replaced,
        // so nobody misses what was not written back.
        unsafe { cache::dcache_invalidate(part.as_ptr().cast(), size_of_val(part)) };
        self.as_mut_ptr()
    }
}

impl<T: Unit> private::Target<T> for &[VramCell<T>] {
    fn len(&self) -> usize {
        <[_]>::len(self)
    }

    fn reachable(&self) -> Range<usize> {
        0..<[_]>::len(self)
    }

    fn set(&mut self, index: usize, value: T) {
        self[index].set(value);
    }

    fn prepare(&mut self) -> *mut T {
        self.first().map_or(core::ptr::null_mut(), VramCell::as_ptr)
    }
}

#[derive(Clone, Copy)]
enum From {
    Memory(u32),
    Value(u32),
}

/// Waits until the channel is free and starts a transfer of units from `from` to `dst`.
///
/// # Safety
///
/// The source and target have to be valid for `count` units until the channel is not busy any more.
unsafe fn start<T: Unit>(channel: Channel, from: From, dst: *mut T, count: usize) {
    let channel = channel as usize;
    let unit = if size_of::<T>() == 4 { DMA_UNIT_32 } else { DMA_UNIT_16 };
    loop {
        // Someone else could use the channel between the writes to its registers.
        let _guard = IrqGuard::new();
        if dma::is_busy(channel) {
            continue;
        }
        let (mode, src) = match from {
            From::Memory(addr) => (DmaMode::Increment, addr),
            From::Value(value) => {
                let fill = dma::fill_value(channel);
                // SAFETY: the register belongs to the channel, which is free.
                unsafe { fill.write_volatile(value) };
                (DmaMode::Fixed, fill as usize as u32)
            }
        };
        let flags = dma_mode_src(mode as u32) | unit | DMA_START;
        // SAFETY: the caller provides valid memory, and `count` is not 0 and fits the register.
        unsafe { dma::start(channel, dst as usize as u32, src, count, flags) };
        return;
    }
}

/// # Safety
///
/// `from` has to be valid for all units of the target. The caller has to keep both borrowed until
/// the channel is not busy any more.
unsafe fn transfer<T: Unit>(
    channel: Channel,
    from: Option<From>,
    mut target: impl Target<T>,
    value: impl Fn(usize) -> T,
) {
    let part = if from.is_some() { target.reachable() } else { 0..0 };
    for index in (0..part.start).chain(part.end..target.len()) {
        target.set(index, value(index));
    }
    let Some(from) = from else { return };
    if part.is_empty() {
        return;
    }
    let dst = target.prepare();
    let mut next = part.start;
    while next < part.end {
        let count = (part.end - next).min(MAX_UNITS);
        let from = match from {
            From::Memory(addr) => From::Memory(addr + (next * size_of::<T>()) as u32),
            value => value,
        };
        // SAFETY: the units are part of the source and the target.
        unsafe { start(channel, from, dst.wrapping_add(next), count) };
        next += count;
    }
}

/// Copies data and runs `meanwhile` at the same time. Returns when both are done.
///
/// # Panics
///
/// Panics if source and target do not have the same length.
#[doc(alias("dmaCopyWordsAsynch", "dmaCopyHalfWordsAsynch", "dmaCopyAsynch"))]
pub fn copy_during<T: Unit, R>(
    channel: Channel,
    source: impl Source<T>,
    target: impl Target<T>,
    meanwhile: impl FnOnce() -> R,
) -> R {
    assert_eq!(source.len(), target.len());
    // SAFETY: this function keeps both borrowed until the transfer is over.
    unsafe {
        transfer(channel, source.prepare().map(From::Memory), target, |index| source.get(index))
    };
    let result = meanwhile();
    channel.wait();
    result
}

/// Copies data.
///
/// # Panics
///
/// Panics if source and target do not have the same length.
#[doc(alias("dmaCopyWords", "dmaCopyHalfWords", "dmaCopy"))]
pub fn copy<T: Unit>(channel: Channel, source: impl Source<T>, target: impl Target<T>) {
    copy_during(channel, source, target, || ());
}

/// Copies bytes, such as an embedded file, to video memory. This is fastest if both are aligned to
/// 4 bytes and the length is a multiple of 4.
///
/// # Panics
///
/// Panics if source and target do not have the same length.
pub fn copy_bytes(channel: Channel, source: &[u8], target: &[VramCell<u16>]) {
    assert_eq!(source.len(), size_of_val(target));
    // SAFETY: all bit patterns are valid words.
    let (before, words, after) = unsafe { source.align_to::<u32>() };
    // SAFETY: both kinds of cells allow any value, and words cover exactly the same memory.
    let cells = unsafe { target.align_to::<VramCell<u32>>() };
    if before.is_empty() && after.is_empty() && cells.0.is_empty() && cells.2.is_empty() {
        copy(channel, words, cells.1);
        return;
    }
    for (cell, pair) in target.iter().zip(source.as_chunks().0) {
        cell.set(u16::from_le_bytes(*pair));
    }
}

/// Fills memory with a value.
#[doc(alias("dmaFillWords", "dmaFillHalfWords"))]
pub fn fill<T: Unit>(channel: Channel, value: T, target: impl Target<T>) {
    // SAFETY: the target stays borrowed until the transfer is over.
    unsafe { transfer(channel, Some(From::Value(value.into())), target, |_| value) };
    channel.wait();
}

/// Sends packed commands to the 3D engine. This waits until it has taken them all.
///
/// The engine has to be on, or this never ends.
#[doc(alias = "DMA_FIFO")]
pub fn send_geometry(commands: &[u32]) {
    let channel = Channel::Dma0 as usize;
    let Some(src) = private::Source::prepare(commands) else {
        for &word in commands {
            crate::regs::GFX_FIFO.write(word);
        }
        return;
    };
    for (index, part) in commands.chunks(MAX_UNITS).enumerate() {
        let src = src + (index * MAX_UNITS * 4) as u32;
        let flags = dma_mode_dst(DmaMode::Fixed as u32)
            | DMA_UNIT_32
            | dma::timing(DmaTiming::Fifo3d)
            | DMA_START;
        loop {
            // The FIFO loses data if another channel is active when this one starts.
            let _guard = IrqGuard::new();
            if Channel::ALL.into_iter().any(Channel::is_busy) {
                continue;
            }
            // SAFETY: the words stay borrowed until the transfer is over, and only go to the 3D
            // engine.
            unsafe { dma::start(channel, crate::regs::GFX_FIFO.addr(), src, part.len(), flags) };
            break;
        }
        dma::busy_wait(channel);
    }
}

/// Lets the DS card send its answer to memory. `control` goes to the control register of the
/// card and starts the command that was set before.
///
/// Call [`stop`] after the card is done.
///
/// # Safety
///
/// `target` has to be aligned to 4 bytes, and reserved for as many words as the block size in
/// `control` until the card is done. It must not be in tightly coupled memory, and the caller has to
/// drop its cache lines before reading. Nothing else may send commands to the card meanwhile.
#[doc(alias("cardStartTransfer", "DMA_START_CARD"))]
pub unsafe fn start_card_transfer(channel: Channel, control: u32, target: *mut u32) {
    channel.wait();
    let flags = dma_mode_src(DmaMode::Fixed as u32)
        | DMA_MODE_REPEAT
        | DMA_UNIT_32
        | dma::timing(DmaTiming::Slot1)
        | DMA_START;
    let (src, dst) = (REG_NTRCARD_FIFO.addr(), target as usize as u32);
    // SAFETY: the caller upholds the requirements.
    unsafe { dma::start(channel as usize, dst, src, 1, flags) };
    REG_NTRCARD_ROMCNT.write(control);
}

/// Ends a transfer that repeats.
pub fn stop(channel: Channel) {
    // SAFETY: this only ends a transfer.
    unsafe { dma::control_flags(channel as usize) }.write(0);
}
