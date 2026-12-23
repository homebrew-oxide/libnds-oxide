// SPDX-License-Identifier: Zlib
//! Bookkeeping of a heap.
//!
//! Free blocks form a list in order of their addresses. Their size and the address of the next one
//! are stored in the blocks themselves, so the heap needs no memory of its own.

use core::ops::Range;

/// Access to the memory of the heap by address.
pub trait Words {
    fn read(&self, addr: u32) -> u32;
    fn write(&mut self, addr: u32, value: u32);
}

/// Smallest block, and alignment of all blocks.
pub const GRANULE: u32 = 8;

/// Start of a free block, as long as it is in the list.
#[derive(Clone, Copy)]
struct Block {
    addr: u32,
    size: u32,
    /// 0 for the last one
    next: u32,
}

impl Block {
    fn read(words: &impl Words, addr: u32) -> Option<Self> {
        (addr != 0).then(|| Self { addr, size: words.read(addr), next: words.read(addr + 4) })
    }

    fn write(self, words: &mut impl Words) {
        words.write(self.addr, self.size);
        words.write(self.addr + 4, self.next);
    }

    const fn end(self) -> u32 {
        self.addr + self.size
    }
}

#[derive(Debug)]
pub struct Heap {
    first: u32,
    range: Range<u32>,
    used_end: u32,
}

impl Heap {
    /// Heap without memory.
    pub const EMPTY: Self = Self { first: 0, range: 0..0, used_end: 0 };

    /// Uses the memory in `range`, which must not start at 0.
    pub fn new(words: &mut impl Words, range: Range<u32>) -> Self {
        let start = range.start.next_multiple_of(GRANULE);
        let end = range.end & !(GRANULE - 1);
        if start >= end {
            return Self::EMPTY;
        }
        Block { addr: start, size: end - start, next: 0 }.write(words);
        Self { first: start, range: start..end, used_end: start }
    }

    /// Everything that belongs to the heap.
    pub fn range(&self) -> Range<u32> {
        self.range.clone()
    }

    /// End of the part that has been in use so far.
    pub const fn used_end(&self) -> u32 {
        self.used_end
    }

    /// Makes `before` point to `next`, or the start of the list if there is none.
    fn link(&mut self, words: &mut impl Words, before: Option<Block>, next: u32) {
        match before {
            Some(block) => words.write(block.addr + 4, next),
            None => self.first = next,
        }
    }

    const fn block_size(size: u32) -> Option<u32> {
        size.checked_next_multiple_of(GRANULE)
    }

    /// Returns the address of a free block. `align` is a power of two, and `size` is not 0.
    pub fn allocate(&mut self, words: &mut impl Words, size: u32, align: u32) -> Option<u32> {
        let size = Self::block_size(size)?;
        let align = align.max(GRANULE);
        let mut before = None;
        let mut current = Block::read(words, self.first);
        while let Some(block) = current {
            if let Some(start) = block.addr.checked_next_multiple_of(align)
                && let Some(end) = start.checked_add(size)
                && end <= block.end()
            {
                let mut next = block.next;
                if end < block.end() {
                    Block { addr: end, size: block.end() - end, next }.write(words);
                    next = end;
                }
                if start > block.addr {
                    Block { size: start - block.addr, next, ..block }.write(words);
                } else {
                    self.link(words, before, next);
                }
                self.used_end = self.used_end.max(end);
                return Some(start);
            }
            before = current;
            current = Block::read(words, block.next);
        }
        None
    }

    /// Takes back a block. `size` is the one that it was allocated with.
    pub fn free(&mut self, words: &mut impl Words, addr: u32, size: u32) {
        let mut before = None;
        let mut next = Block::read(words, self.first);
        while let Some(block) = next
            && block.addr < addr
        {
            before = next;
            next = Block::read(words, block.next);
        }
        let size = size.next_multiple_of(GRANULE);
        let mut freed = Block { addr, size, next: next.map_or(0, |block| block.addr) };
        if let Some(block) = next
            && block.addr == freed.end()
        {
            freed = Block { size: freed.size + block.size, next: block.next, ..freed };
        }
        match before {
            Some(block) if block.end() == addr => {
                Block { size: block.size + freed.size, next: freed.next, ..block }.write(words);
            }
            _ => {
                freed.write(words);
                self.link(words, before, addr);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    const BASE: u32 = 0x0200_0004;

    /// Checks that the heap only touches memory that is free.
    struct Memory {
        words: Vec<u32>,
        in_use: Vec<bool>,
    }

    impl Memory {
        fn mark(&mut self, addr: u32, size: u32, in_use: bool) {
            let start = (addr - BASE) as usize / 4;
            for word in &mut self.in_use[start..start + size.div_ceil(4) as usize] {
                assert_ne!(*word, in_use);
                *word = in_use;
            }
        }
    }

    impl Words for Memory {
        fn read(&self, addr: u32) -> u32 {
            self.words[(addr - BASE) as usize / 4]
        }

        fn write(&mut self, addr: u32, value: u32) {
            let index = (addr - BASE) as usize / 4;
            assert!(!self.in_use[index]);
            self.words[index] = value;
        }
    }

    fn memory(size: u32) -> (Memory, Heap) {
        let len = size as usize / 4;
        let mut memory = Memory { words: vec![0; len], in_use: vec![false; len] };
        let heap = Heap::new(&mut memory, BASE..BASE + size);
        (memory, heap)
    }

    #[test]
    fn gives_and_takes_blocks() {
        let (mut memory, mut heap) = memory(0x1000);
        assert_eq!(heap.range(), 0x0200_0008..0x0200_1000);
        let a = heap.allocate(&mut memory, 5, 1).unwrap();
        let b = heap.allocate(&mut memory, 32, 32).unwrap();
        let c = heap.allocate(&mut memory, 16, 4).unwrap();
        assert_eq!([a, b, c], [0x0200_0008, 0x0200_0020, 0x0200_0010]);
        assert_eq!(heap.used_end(), 0x0200_0040);
        assert_eq!(heap.allocate(&mut memory, 0xfc1, 1), None);
        assert_eq!(heap.allocate(&mut memory, u32::MAX, 1), None);
        assert_eq!(heap.allocate(&mut memory, 8, 1 << 31), None);
        heap.free(&mut memory, a, 5);
        heap.free(&mut memory, c, 16);
        heap.free(&mut memory, b, 32);
        // Everything is in one piece again.
        assert_eq!(heap.allocate(&mut memory, 0xff8, 8), Some(0x0200_0008));
        assert_eq!(heap.allocate(&mut memory, 1, 1), None);
    }

    #[test]
    fn blocks_never_overlap() {
        let (mut memory, mut heap) = memory(0x4000);
        let mut blocks: Vec<(u32, u32)> = Vec::new();
        let mut random = 1_u32;
        for _ in 0..20_000 {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let number = random >> 12;
            if number % 5 < 3 {
                let (size, align) = (1 + number % 700, 1 << (number / 700 % 8));
                if let Some(addr) = heap.allocate(&mut memory, size, align) {
                    assert_eq!(addr % align, 0);
                    assert!(heap.range().contains(&addr) && addr + size <= heap.range().end);
                    memory.mark(addr, size, true);
                    blocks.push((addr, size));
                }
            } else if !blocks.is_empty() {
                let (addr, size) = blocks.swap_remove(number as usize % blocks.len());
                memory.mark(addr, size, false);
                heap.free(&mut memory, addr, size);
            }
        }
        for (addr, size) in blocks {
            memory.mark(addr, size, false);
            heap.free(&mut memory, addr, size);
        }
        let Range { start, end } = heap.range();
        assert_eq!(heap.allocate(&mut memory, end - start, 8), Some(start));
    }
}
