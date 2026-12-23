// SPDX-License-Identifier: BSD-3-Clause
// SPDX-FileCopyrightText: Copyright (c) 2006 Michael "Chishm" Chisholm
// SPDX-FileCopyrightText: Copyright (c) 2023 fincs
//! Replaces the storage driver of another program before it is started.

use calico_dev::dldi::{DLDI_FIX_ALL, DLDI_FIX_BSS, DLDI_FIX_GLUE, DLDI_FIX_GOT, DldiHeader};
use core::ops::Range;

pub use calico_dev::dldi;

const HEADER_LEN: usize = size_of::<DldiHeader>();

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PatchError {
    /// The data does not start with a driver, or is shorter than the driver says.
    NotADriver,
    /// The program has no place for a driver.
    NoDriverArea,
    /// The driver is larger than the place for it.
    TooLarge,
    /// The addresses in the driver do not make sense.
    BadAddresses,
}

impl core::fmt::Display for PatchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::NotADriver => "the data is not a DLDI driver",
            Self::NoDriverArea => "the program has no place for a DLDI driver",
            Self::TooLarge => "the DLDI driver is too large for the program",
            Self::BadAddresses => "the DLDI driver has broken addresses",
        })
    }
}

impl core::error::Error for PatchError {}

fn header(bytes: &[u8]) -> Option<DldiHeader> {
    DldiHeader::from_bytes(bytes.first_chunk::<HEADER_LEN>()?)
}

/// Finds the place for a driver in a program.
#[doc(alias = "dldiFindDriverArea")]
pub fn find_driver_area(program: &[u8]) -> Option<Range<usize>> {
    (0..program.len()).step_by(4).find_map(|start| {
        let len = 1_usize.checked_shl(header(&program[start..])?.alloc_sz_log2.into())?;
        (program.len() - start >= len).then(|| start..start + len)
    })
}

/// Offsets of words in the header that are addresses.
const ADDRESSES: Range<usize> = 0x40..0x60;
const FUNCTIONS: Range<usize> = 0x68..0x80;

fn relocate_word(driver: &mut [u8], offset: usize, change: impl FnOnce(u32) -> u32) -> Option<()> {
    let word = driver.get_mut(offset..)?.first_chunk_mut::<4>()?;
    *word = change(u32::from_le_bytes(*word)).to_le_bytes();
    Some(())
}

/// Prepares a driver for running at another address.
///
/// The contents are unspecified after an error.
#[doc(alias = "dldiFixDriverAddresses")]
pub fn relocate_driver(driver: &mut [u8], address: u32) -> Result<(), PatchError> {
    let old = header(driver).ok_or(PatchError::NotADriver)?;
    let distance = address.wrapping_sub(old.dldi_start);
    if distance == 0 {
        return Ok(());
    }
    for offset in ADDRESSES.chain(FUNCTIONS).step_by(4) {
        relocate_word(driver, offset, |word| word.wrapping_add(distance));
    }

    let area = address..old.dldi_end.wrapping_add(distance);
    let sections = [
        (DLDI_FIX_ALL, old.dldi_start..old.dldi_end),
        (DLDI_FIX_GLUE, old.glue_start..old.glue_end),
        (DLDI_FIX_GOT, old.got_start..old.got_end),
    ];
    let flags = u32::from(old.fix_flags);
    let offsets = |section: Range<u32>| {
        let start = section.start.checked_sub(old.dldi_start)? as usize;
        let end = section.end.checked_sub(old.dldi_start)? as usize;
        (start <= end && end <= driver.len()).then_some(start..end)
    };
    let bss = offsets(old.bss_start..old.bss_end);
    let sections = sections.map(|(flag, section)| (flag, offsets(section)));
    for (flag, section) in sections {
        // The first flag includes the other sections.
        if flags & flag == 0 || flag != DLDI_FIX_ALL && flags & DLDI_FIX_ALL != 0 {
            continue;
        }
        let section = section.ok_or(PatchError::BadAddresses)?;
        // The addresses in the header are right already.
        for offset in (section.start.max(HEADER_LEN)..section.end).step_by(4) {
            relocate_word(driver, offset, |word| {
                let moved = word.wrapping_add(distance);
                if area.contains(&moved) { moved } else { word }
            });
        }
    }
    if flags & DLDI_FIX_BSS != 0 {
        driver[bss.ok_or(PatchError::BadAddresses)?].fill(0);
    }
    Ok(())
}

/// Puts a driver into the place that [`find_driver_area`] found.
#[doc(alias = "dldiApplyPatch")]
pub fn apply_patch(area: &mut [u8], driver: &[u8]) -> Result<(), PatchError> {
    let old = header(area).ok_or(PatchError::NoDriverArea)?;
    let new = header(driver).ok_or(PatchError::NotADriver)?;
    if new.driver_sz_log2 > old.alloc_sz_log2 {
        return Err(PatchError::TooLarge);
    }
    let len = 1_usize.checked_shl(new.driver_sz_log2.into()).ok_or(PatchError::TooLarge)?;
    let source = driver.get(..len).ok_or(PatchError::NotADriver)?;
    area.get_mut(..len).ok_or(PatchError::TooLarge)?.copy_from_slice(source);
    area[0xf] = old.alloc_sz_log2;
    relocate_driver(area, old.dldi_start)
}

/// Replaces the driver of a program.
#[doc(alias = "dldiPatchBinary")]
pub fn patch_program(program: &mut [u8], driver: &[u8]) -> Result<(), PatchError> {
    let area = find_driver_area(program).ok_or(PatchError::NoDriverArea)?;
    apply_patch(&mut program[area], driver)
}

#[cfg(test)]
mod tests;
