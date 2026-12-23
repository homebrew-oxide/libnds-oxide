// SPDX-License-Identifier: Zlib

use super::*;
use crate::{
    decompress::{Buffer, decompress},
    test_util::fnv_bytes,
};
use alloc::{vec, vec::Vec};

struct Map(Vec<TileEntry>);

impl TileMap for Map {
    fn get(&self, index: usize) -> TileEntry {
        self.0[index]
    }

    fn set(&mut self, index: usize, entry: TileEntry) {
        self.0[index] = entry;
    }
}

impl Map {
    fn new() -> Self {
        Self(vec![TileEntry::default(); 32 * 64])
    }

    fn shows(&self, map: &[u16]) -> bool {
        self.0.iter().zip(map).all(|(a, b)| a.0 == *b)
    }
}

/// Middle of a place on the default keyboard.
fn place(column: i32, row: i32) -> Option<(i32, i32)> {
    Some((column * 8 + 4, 112 + row * 16 + 8))
}

fn tap(keyboard: &mut Keyboard, map: &mut Map, column: i32, row: i32) -> [Option<KeyEvent>; 2] {
    [keyboard.update(place(column, row), map), keyboard.update(None, map)]
}

#[test]
fn finds_keys() {
    let keyboard = Keyboard::new();
    assert_eq!(keyboard.scroll(), -112);
    let key = |column, row| place(column, row).and_then(|(x, y)| keyboard.key_at(x, y));
    assert_eq!(key(0, 0), Some(Key::Fold));
    assert_eq!(key(2, 0), None);
    assert_eq!(key(3, 0), Some(Key::Char(b'1')));
    assert_eq!(key(31, 0), Some(Key::BACKSPACE));
    assert_eq!(key(31, 1), Some(Key::Char(b'`')));
    assert_eq!(key(5, 2), Some(Key::Char(b'a')));
    assert_eq!(key(31, 2), Some(Key::ENTER));
    assert_eq!(key(28, 3), Some(Key::Up));
    assert_eq!(key(20, 4), Some(Key::Char(b' ')));
    assert_eq!(key(31, 4), Some(Key::Right));
    assert_eq!(keyboard.key_at(10, 111), None);
    assert_eq!(keyboard.key_at(256, 120), None);
    assert_eq!(keyboard.key_at(-1, 120), None);
    assert_eq!(keyboard.key_at(10, 192), None);
}

#[test]
fn both_layouts_have_the_same_keys() {
    for (lower, upper) in LOWER_KEYS.iter().zip(&UPPER_KEYS) {
        match (lower, upper) {
            (Some(Key::Char(lower)), Some(Key::Char(upper))) => {
                assert!(lower == upper || lower.is_ascii_graphic() && upper.is_ascii_graphic());
            }
            (lower, upper) => assert_eq!(lower, upper),
        }
    }
}

#[test]
fn shift_changes_one_key_and_caps_all() {
    let mut keyboard = Keyboard::new();
    let map = &mut Map::new();
    keyboard.draw(map);
    assert!(map.shows(&MAPS[1]));

    let pressed = keyboard.update(place(5, 2), map);
    assert_eq!(pressed, Some(KeyEvent::Pressed(Key::Char(b'a'))));
    assert_eq!(map.get(4 * 32 + 5).0, MAPS[3][4 * 32 + 5]);
    // Moving the pen changes nothing.
    assert_eq!(keyboard.update(place(9, 2), map), None);
    assert_eq!(keyboard.update(None, map), Some(KeyEvent::Released(Key::Char(b'a'))));
    assert!(map.shows(&MAPS[1]));

    assert_eq!(tap(&mut keyboard, map, 0, 3), [Some(KeyEvent::Pressed(Key::Shift)), None]);
    assert!(map.shows(&MAPS[0]));
    tap(&mut keyboard, map, 5, 2);
    assert_eq!(keyboard.layout(), Layout::Lower);
    tap(&mut keyboard, map, 0, 2);
    tap(&mut keyboard, map, 5, 2);
    tap(&mut keyboard, map, 5, 2);
    assert_eq!(keyboard.layout(), Layout::Upper);
    let mut typed = [0; 9];
    assert_eq!(keyboard.read(&mut typed), 4);
    assert_eq!(&typed[..4], b"aAAA");
}

#[test]
fn collects_lines() {
    let mut keyboard = Keyboard::new();
    let map = &mut Map::new();
    tap(&mut keyboard, map, 31, 0);
    for column in [3, 5, 31, 7] {
        tap(&mut keyboard, map, column, 0);
        assert!(!keyboard.has_line());
    }
    tap(&mut keyboard, map, 31, 2);
    assert!(keyboard.has_line());
    let mut typed = [0; 2];
    assert_eq!((keyboard.read(&mut typed), typed), (2, *b"13"));
    assert_eq!((keyboard.read(&mut typed), typed[0]), (1, b'\n'));
    assert!(!keyboard.has_typed());

    // The oldest characters are lost when too many are typed.
    for i in 0..258 {
        tap(&mut keyboard, map, if i < 3 { 3 } else { 5 }, 0);
    }
    assert!(keyboard.has_line());
    let mut typed = [0; 300];
    assert_eq!(keyboard.read(&mut typed), 256);
    assert_eq!(&typed[..2], b"12");
}

#[test]
fn decompresses_the_pictures() {
    let mut tiles = vec![0; 0x8000];
    let mut out = Buffer::new(&mut tiles);
    assert_eq!(decompress(TILES, &mut out), Ok(27_424));
    assert_eq!(fnv_bytes(out.written().iter().copied()), 0x4dd8_bb84);
}
