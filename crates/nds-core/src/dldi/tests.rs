// SPDX-License-Identifier: Zlib

use super::*;
use alloc::{vec, vec::Vec};
use calico_dev::dldi::{DLDI_MAGIC_STRING, DLDI_MAGIC_VAL};

const OLD: u32 = 0x1000;
const NEW: u32 = 0x0380_0000;

fn put(bytes: &mut [u8], offset: usize, words: &[u32]) {
    for (word, slot) in words.iter().zip(bytes[offset..].as_chunks_mut().0) {
        *slot = word.to_le_bytes();
    }
}

fn words(bytes: &[u8], offset: usize, count: usize) -> Vec<u32> {
    let words = bytes[offset..].as_chunks().0;
    words[..count].iter().map(|word| u32::from_le_bytes(*word)).collect()
}

/// Driver of 1 KB with glue at 0x100, an offset table at 0x110 and variables at 0x3f0.
fn driver(fix_flags: u32) -> Vec<u8> {
    let mut driver = vec![0; 0x400];
    put(&mut driver, 0, &[DLDI_MAGIC_VAL]);
    driver[4..12].copy_from_slice(&DLDI_MAGIC_STRING);
    driver[12..16].copy_from_slice(&[1, 10, fix_flags as u8, 11]);
    let addresses = [0, 0x400, 0x100, 0x108, 0x110, 0x118, 0x3f0, 0x400].map(|v| OLD + v);
    put(&mut driver, 0x40, &addresses);
    put(&mut driver, 0x68, &[OLD + 0x80; 6]);
    // An address in the code, the glue and the offset table each, and a number
    put(&mut driver, 0x80, &[OLD + 0x90]);
    put(&mut driver, 0x100, &[OLD + 0x90, 7]);
    put(&mut driver, 0x110, &[OLD + 0x90, 0x9999_0000]);
    driver[0x3f0..].fill(0xaa);
    driver
}

/// Program with a place for a driver of 2 KB.
fn program() -> Vec<u8> {
    let mut program = vec![0xcc; 0x200];
    let mut stub = driver(0);
    stub[13] = 0;
    put(&mut stub, 0x40, &[NEW, NEW + 0x800]);
    program.extend(stub);
    program.resize(0x200 + 0x800 + 0x100, 0xcc);
    program
}

#[test]
fn replaces_the_driver() {
    let mut program = program();
    assert_eq!(find_driver_area(&program), Some(0x200..0xa00));
    patch_program(&mut program, &driver(DLDI_FIX_GLUE | DLDI_FIX_BSS)).unwrap();
    let area = &program[0x200..0xa00];
    assert_eq!(area[12..16], [1, 10, 10, 11]);
    let addresses = [0, 0x400, 0x100, 0x108, 0x110, 0x118, 0x3f0, 0x400].map(|v| NEW + v);
    assert_eq!(words(area, 0x40, 8), addresses);
    assert_eq!(words(area, 0x68, 6), [NEW + 0x80; 6]);
    assert_eq!(words(area, 0x80, 1), [OLD + 0x90]);
    assert_eq!(words(area, 0x100, 2), [NEW + 0x90, 7]);
    assert_eq!(words(area, 0x110, 2), [OLD + 0x90, 0x9999_0000]);
    assert!(area[0x3f0..0x400].iter().all(|byte| *byte == 0));
    assert!(program[0xa00..].iter().all(|byte| *byte == 0xcc));
}

#[test]
fn relocates_all_words() {
    let mut driver = driver(DLDI_FIX_ALL);
    // The distance is so short that addresses would still be in range if they moved twice.
    relocate_driver(&mut driver, OLD + 0x40).unwrap();
    assert_eq!(words(&driver, 0x40, 2), [OLD + 0x40, OLD + 0x440]);
    assert_eq!(words(&driver, 0x68, 1), [OLD + 0xc0]);
    assert_eq!(words(&driver, 0x80, 1), [OLD + 0xd0]);
    assert_eq!(words(&driver, 0x100, 2), [OLD + 0xd0, 7]);
    assert_eq!(words(&driver, 0x110, 2), [OLD + 0xd0, 0x9999_0000]);
    assert_eq!(driver[0x3f0], 0xaa);
}

#[test]
fn rejects_bad_drivers() {
    let mut program = program();
    assert_eq!(patch_program(&mut program, &[0; 0x400]), Err(PatchError::NotADriver));
    assert_eq!(patch_program(&mut program, &driver(0)[..0x300]), Err(PatchError::NotADriver));
    let mut large = driver(0);
    large[13] = 12;
    assert_eq!(patch_program(&mut program, &large), Err(PatchError::TooLarge));
    assert_eq!(patch_program(&mut [0; 0x1000], &driver(0)), Err(PatchError::NoDriverArea));
    assert_eq!(find_driver_area(&program[..0x900]), None);
    let mut broken = driver(DLDI_FIX_GOT);
    put(&mut broken, 0x54, &[OLD + 0x10_0000]);
    assert_eq!(patch_program(&mut program, &broken), Err(PatchError::BadAddresses));
}
