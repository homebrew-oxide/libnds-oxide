// SPDX-License-Identifier: Zlib
//! Heap in the main RAM that the program does not occupy.

use calico_hw::{cell::IrqCell, start::take_heap};
use core::{
    alloc::{GlobalAlloc, Layout},
    ptr,
};
use nds_core::heap::{Heap, Words};

/// The free memory. Only [`Heap`] uses this, which never touches a block that someone has.
struct Memory;

impl Words for Memory {
    fn read(&self, addr: u32) -> u32 {
        // SAFETY: the heap only passes addresses of its free blocks, which it wrote before.
        unsafe { (addr as usize as *const u32).read() }
    }

    fn write(&mut self, addr: u32, value: u32) {
        // SAFETY: the heap only passes addresses of its free blocks.
        unsafe { (addr as usize as *mut u32).write(value) }
    }
}

/// Allocator for `#[global_allocator]`. It takes the heap from calico when it is used first.
///
/// It can be used in interrupt handlers, but takes longer the more free blocks there are.
pub struct Allocator(IrqCell<Heap>);

impl Allocator {
    pub const fn new() -> Self {
        Self(IrqCell::new(Heap::EMPTY))
    }

    fn with<R>(&self, f: impl FnOnce(&mut Heap) -> R) -> R {
        self.0.with(|heap| {
            if heap.range().is_empty()
                && let Some(memory) = take_heap()
            {
                let start = memory.as_mut_ptr() as usize as u32;
                *heap = Heap::new(&mut Memory, start..start + memory.len() as u32);
            }
            f(heap)
        })
    }

    /// Address of the first byte of the heap.
    #[doc(alias = "getHeapStart")]
    pub fn start(&self) -> u32 {
        self.with(|heap| heap.range().start)
    }

    /// End of the part that has been in use so far.
    #[doc(alias = "getHeapEnd")]
    pub fn used_end(&self) -> u32 {
        self.with(|heap| heap.used_end())
    }

    /// Address after the last byte of the heap.
    #[doc(alias = "getHeapLimit")]
    pub fn limit(&self) -> u32 {
        self.with(|heap| heap.range().end)
    }
}

impl Default for Allocator {
    fn default() -> Self {
        Self::new()
    }
}

// SAFETY: blocks are inside the heap, which nothing else uses, and never overlap. No function here
// panics while the heap is in order.
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let (size, align) = (layout.size() as u32, layout.align() as u32);
        let block = self.with(|heap| heap.allocate(&mut Memory, size, align));
        block.map_or(ptr::null_mut(), |addr| addr as usize as *mut u8)
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        self.with(|heap| heap.free(&mut Memory, block as usize as u32, layout.size() as u32));
    }
}
