// SPDX-License-Identifier: Zlib

use super::*;
use crate::test_util::fnv;
use alloc::{string::String, vec, vec::Vec};

struct Map(Vec<TileEntry>);

impl TileMap for Map {
    fn get(&self, index: usize) -> TileEntry {
        self.0[index]
    }

    fn set(&mut self, index: usize, entry: TileEntry) {
        self.0[index] = entry;
    }
}

struct Console {
    terminal: Terminal,
    map: Map,
}

impl Console {
    fn new(width: usize, height: usize) -> Self {
        let mut terminal = Terminal::new();
        terminal.set_window(Window { x: 1, y: 1, width, height });
        let mut map = Map(vec![TileEntry(b'#'.into()); 32 * 24]);
        terminal.clear(&mut map);
        Self { terminal, map }
    }

    fn print(&mut self, text: &str) -> &mut Self {
        self.terminal.print(&mut self.map, text.as_bytes());
        self
    }

    /// The window and one tile around it.
    fn screen(&self) -> Vec<String> {
        let Window { width, height, .. } = self.terminal.window();
        let char = |entry: &TileEntry| char::from(entry.0 as u8);
        let rows = self.map.0.chunks(32).take(height + 2);
        rows.map(|row| row[..width + 2].iter().map(char).collect()).collect()
    }
}

#[test]
fn wraps_and_scrolls_within_the_window() {
    let mut console = Console::new(4, 3);
    assert_eq!(console.print("abcd").terminal.cursor(), (4, 0));
    console.print("e\nf\t\n");
    assert_eq!(console.screen(), ["######", "#e   #", "#f   #", "#    #", "######"]);
    // The new row has no color.
    assert_eq!(console.map.get(3 * 32 + 1).0, b' '.into());
    console.print("xy\rz\x08!");
    assert_eq!(console.screen(), ["######", "#e   #", "#f   #", "#!y  #", "######"]);
    // A full row wraps before the line break adds another one.
    console.print("\rabcd\n");
    assert_eq!(console.screen(), ["######", "#abcd#", "#    #", "#    #", "######"]);
}

#[test]
fn backspace_goes_to_the_previous_row() {
    let mut console = Console::new(4, 3);
    console.print("abcde\x08\x08");
    assert_eq!(console.screen()[1..3], ["#abc #", "#    #"]);
    assert_eq!(console.terminal.cursor(), (3, 0));
}

#[test]
fn moves_the_cursor() {
    let mut console = Console::new(10, 5);
    let mut cursor = |text| console.print(text).terminal.cursor();
    assert_eq!(cursor("\x1b[2;3H"), (3, 2));
    assert_eq!(cursor("\x1b[A\x1b[2C"), (5, 1));
    assert_eq!(cursor("\x1b[s\x1b[9B\x1b[99C"), (9, 4));
    assert_eq!(cursor("\x1b[u"), (5, 1));
    assert_eq!(cursor("\x1b[9D\x1b[9A"), (0, 0));
    assert_eq!(cursor("\x1b[700;70000f"), (9, 4));
    assert_eq!(cursor("\x1b[1H"), (9, 1));
    // The cursor can stay behind the last column.
    assert_eq!(cursor("\r0123456789\x1b[B"), (10, 2));
    assert_eq!(cursor("\x1b[s\x1b[H\x1b[u"), (10, 2));
    assert_eq!(cursor("\x1b[2;9H\t"), (10, 2));
    assert_eq!(cursor("\x1b[H"), (0, 0));
    // An escape character without a bracket is printed.
    assert_eq!(cursor("\x1b\x1b[2C"), (3, 0));
}

#[test]
fn clears_parts_of_the_screen() {
    let filled = || {
        let mut console = Console::new(3, 3);
        console.print("abcdefghi\x1b[1;1H");
        console
    };
    let cleared = |sequence| {
        let mut console = filled();
        console.print(sequence);
        console.screen()[1..4].iter().map(|row| row[1..4].into()).collect::<Vec<String>>()
    };
    assert_eq!(cleared("\x1b[J"), ["abc", "d  ", "   "]);
    assert_eq!(cleared("\x1b[0J"), ["abc", "d  ", "   "]);
    assert_eq!(cleared("\x1b[1J"), ["   ", " ef", "ghi"]);
    assert_eq!(cleared("\x1b[2J"), ["   ", "   ", "   "]);
    assert_eq!(cleared("\x1b[K"), ["abc", "d  ", "ghi"]);
    assert_eq!(cleared("\x1b[1K"), ["abc", " ef", "ghi"]);
    assert_eq!(cleared("\x1b[2K"), ["abc", "   ", "ghi"]);
}

#[test]
fn selects_colors() {
    let mut console = Console::new(10, 2);
    let mut palette = |text| console.print(text).terminal.palette;
    assert_eq!(palette(""), 15);
    assert_eq!(palette("\x1b[31m"), 1);
    assert_eq!(palette("\x1b[31;1m"), 9);
    assert_eq!(palette("\x1b[30;0m"), 0);
    assert_eq!(palette("\x1b[44m"), 12);
    assert_eq!(palette("\x1b[0m"), 12);
    assert_eq!(palette("\x1b[39m"), 15);
    // Colors with several numbers are not supported.
    assert_eq!(palette("\x1b[38;5;196m"), 15);
    assert_eq!(palette("\x1b[38m"), 8);
    console.print("\x1b[32mA");
    assert_eq!(console.map.get(33).0, 0x2041);
}

#[test]
fn follows_split_sequences() {
    let mut console = Console::new(10, 2);
    for part in ["\x1b", "[", "1", ";", "4", "H", "x\x1b", "y"] {
        console.print(part);
    }
    assert_eq!(console.screen()[2], "#    x\x1by   #");
    // Unknown sequences end with a letter.
    console.print("\x1b[Hab\x1b[5qcd");
    assert_eq!(console.screen()[1], "#abcd      #");
}

#[test]
fn hooks_can_replace_characters() {
    let mut console = Console::new(4, 2);
    console.terminal.hook = Some(|terminal, char| {
        terminal.tab_size += 1;
        char == b'b'
    });
    console.terminal.first_tile = 0x100;
    console.terminal.first_char = 32;
    console.print("abc");
    assert_eq!(console.terminal.tab_size, 6);
    let tile = |char: u8| 0xf100 + u16::from(char) - 32;
    assert_eq!([33, 34].map(|i| console.map.get(i).0), [tile(b'a'), tile(b'c')]);
}

#[test]
fn hooks_see_what_is_cleared() {
    let mut console = Console::new(4, 2);
    console.print("abcdefgh\x1b[0;2H");
    // Keeps the last column.
    console.terminal.hook = Some(|terminal, char| char == b' ' && terminal.cursor().0 == 3);
    console.print("\x1b[J");
    assert_eq!(console.screen()[1..3], ["#ab d#", "#   h#"]);
    assert_eq!(console.terminal.cursor(), (2, 0));
}

#[test]
fn prints_to_wide_maps() {
    let mut terminal = Terminal::new();
    let mut map = Map(vec![TileEntry::default(); 64 * 32]);
    terminal.set_map_width(64);
    terminal.set_window(Window { x: 40, y: 1, width: 20, height: 2 });
    terminal.print(&mut map, b"a\nb");
    assert_eq!([64 + 40, 2 * 64 + 40].map(|i| map.get(i).0 as u8), *b"ab");
}

fn tiles(font: FontTiles) -> Vec<u16> {
    let mut tiles = Vec::new();
    font.write_tiles(|v| tiles.push(v));
    assert_eq!(tiles.len() * 2, font.len() * font.tile_len());
    tiles
}

#[test]
fn converts_fonts() {
    // Checksum of what upstream writes for its font
    assert_eq!(fnv(tiles(Font::DEFAULT.tiles).into_iter().map(i32::from)), 0x006a_6be1);

    let tile = [0x1203, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x8000];
    let single = tiles(FontTiles::Bits4Single(&[tile]));
    assert_eq!((single[0], single[15]), (0xff0f, 0xf000));
    let wide = tiles(FontTiles::Bits8Single(&[tile]));
    assert_eq!((wide[0], wide[1], wide[31]), (0x00ff, 0xffff, 0xff00));

    let mut colors = Vec::new();
    Font::DEFAULT.tiles.write_colors(|i, color| colors.push((i, color.0)));
    assert_eq!((colors[1], colors[15], colors[16]), ((31, 15), (255, 0x7fff), (0, 0)));
}
