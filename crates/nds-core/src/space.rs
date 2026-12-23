// SPDX-License-Identifier: Zlib

use alloc::vec::Vec;
use core::ops::Range;

/// Hands out the lowest free address that fits.
#[doc(alias("s_vramBlock", "s_SingleBlock"))]
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Space {
    /// Free ranges in ascending order that do not touch.
    free: Vec<Range<u32>>,
}

impl Space {
    pub fn new(range: Range<u32>) -> Self {
        Self { free: Vec::from([range]) }
    }

    pub fn free_ranges(&self) -> &[Range<u32>] {
        &self.free
    }

    /// First fitting address from `addr` on that is in none of the ranges in `excluded`.
    pub fn find(
        &self,
        mut addr: u32,
        size: u32,
        align: u32,
        excluded: impl Iterator<Item = Range<u32>> + Clone,
    ) -> Option<u32> {
        loop {
            addr = addr.next_multiple_of(align);
            let block = self.free.iter().find(|block| block.end > addr)?;
            if addr < block.start {
                addr = block.start;
            } else if block.end - addr < size {
                addr = block.end;
            } else {
                let overlap =
                    excluded.clone().find(|range| range.start < addr + size && addr < range.end);
                match overlap {
                    Some(range) => addr = range.end,
                    None => return Some(addr),
                }
            }
        }
    }

    /// Takes a range that [`Self::find`] found.
    pub fn take(&mut self, addr: u32, size: u32) -> Range<u32> {
        let taken = addr..addr + size;
        let index = self.free.partition_point(|block| block.end <= addr);
        let block = self.free[index].clone();
        let rest = [block.start..taken.start, taken.end..block.end];
        self.free.splice(index..=index, rest.into_iter().filter(|r| !r.is_empty()));
        taken
    }

    pub fn release(&mut self, range: Range<u32>) {
        if range.is_empty() {
            return;
        }
        let index = self.free.partition_point(|block| block.end < range.start);
        let mut merged = range;
        let mut end = index;
        while let Some(block) = self.free.get(end).filter(|block| block.start <= merged.end) {
            merged = merged.start.min(block.start)..merged.end.max(block.end);
            end += 1;
        }
        self.free.splice(index..end, [merged]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::iter;

    #[test]
    fn hands_out_the_lowest_address() {
        let mut space = Space::new(0x100..0x1000);
        let first = space.take(0x100, 0x80);
        let second = space.find(0, 0x100, 0x100, iter::empty()).unwrap();
        assert_eq!(second, 0x200);
        let second = space.take(second, 0x100);
        assert_eq!(space.free_ranges(), [0x180..0x200, 0x300..0x1000]);
        assert_eq!(space.find(0, 0x80, 8, iter::empty()), Some(0x180));
        assert_eq!(space.find(0, 0x100, 8, iter::empty()), Some(0x300));
        assert_eq!(space.find(0, 0x100, 8, iter::once(0x340..0x400)), Some(0x400));
        assert_eq!(space.find(0, 0xd01, 8, iter::empty()), None);
        space.release(first);
        assert_eq!(space.free_ranges(), [0x100..0x200, 0x300..0x1000]);
        space.release(second);
        assert_eq!(space.free_ranges(), core::slice::from_ref(&(0x100..0x1000)));
    }
}
