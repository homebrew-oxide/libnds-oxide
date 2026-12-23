// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Text on a map of tiles, with the usual escape sequences.
//!
//! | Sequence | Effect |
//! | --- | --- |
//! | `ESC[nA` to `ESC[nD` | moves the cursor up, down, right or left |
//! | `ESC[y;xH`, `ESC[y;xf` | moves the cursor to a position, counted from 0 |
//! | `ESC[0J`, `ESC[1J`, `ESC[2J` | clears the text after the cursor, before it, or all of it |
//! | `ESC[0K`, `ESC[1K`, `ESC[2K` | does the same within the line |
//! | `ESC[s`, `ESC[u` | saves and restores the cursor |
//! | `ESC[30m` to `ESC[37m` | selects a color. With `;1` before the `m`, it is bright |
//! | `ESC[39m` | selects bright white |

mod font;

use crate::{background::TileEntry, color::Color};

pub use font::DEFAULT_FONT;

/// Map of tiles to print to.
pub trait TileMap {
    fn get(&self, index: usize) -> TileEntry;
    fn set(&mut self, index: usize, entry: TileEntry);
}

/// Part of the map that text uses, in tiles.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Window {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Text,
    Escape,
    /// The numbers so far, how many there are, and whether the last one has digits
    Sequence {
        params: [Option<u16>; 2],
        index: usize,
    },
}

/// Decides for each character whether it was handled. Otherwise, it is printed.
#[doc(alias = "ConsolePrint")]
pub type PrintHook = fn(&mut Terminal, u8) -> bool;

/// Cursor and settings of a console.
#[doc(alias = "PrintConsole")]
#[derive(Clone, Debug)]
pub struct Terminal {
    window: Window,
    /// Tiles per row of the map
    stride: usize,
    cursor: (usize, usize),
    saved_cursor: (usize, usize),
    state: State,
    pub tab_size: usize,
    /// Tile of the first character of the font
    pub first_tile: u16,
    /// Code of the first character of the font
    #[doc(alias = "asciiOffset")]
    pub first_char: u16,
    /// Palette of the text that follows
    #[doc(alias = "fontCurPal")]
    pub palette: u8,
    pub hook: Option<PrintHook>,
}

impl Terminal {
    /// Console on a map with 32 tiles per row.
    #[doc(alias = "consoleGetDefault")]
    pub const fn new() -> Self {
        Self {
            window: Window { x: 0, y: 0, width: 32, height: 24 },
            stride: 32,
            cursor: (0, 0),
            saved_cursor: (0, 0),
            state: State::Text,
            tab_size: 3,
            first_tile: 0,
            first_char: 0,
            palette: 15,
            hook: None,
        }
    }

    pub const fn window(&self) -> Window {
        self.window
    }

    /// Restricts text to a part of the map and moves the cursor to its start.
    ///
    /// # Panics
    ///
    /// Panics if the window is empty or wider than the map.
    #[doc(alias = "consoleSetWindow")]
    pub const fn set_window(&mut self, window: Window) {
        assert!(window.width > 0 && window.height > 0);
        assert!(window.x + window.width <= self.stride);
        self.window = window;
        self.cursor = (0, 0);
    }

    /// Sets the tiles per row of the map, which are 32 except for large maps that can be rotated.
    ///
    /// # Panics
    ///
    /// Panics if the window is wider.
    #[doc(alias = "consoleWidth")]
    pub const fn set_map_width(&mut self, width: usize) {
        assert!(self.window.x + self.window.width <= width);
        self.stride = width;
    }

    /// Column and row, relative to the window.
    pub const fn cursor(&self) -> (usize, usize) {
        self.cursor
    }

    /// Positions outside of the window are moved to its edge.
    pub fn set_cursor(&mut self, column: usize, row: usize) {
        self.cursor = (column.min(self.window.width - 1), row.min(self.window.height - 1));
    }

    fn index(&self, column: usize, row: usize) -> usize {
        self.window.x + column + (self.window.y + row) * self.stride
    }

    fn blank(&self) -> TileEntry {
        self.tile(b' ')
    }

    fn tile(&self, char: u8) -> TileEntry {
        let tile = (u16::from(char) + self.first_tile).wrapping_sub(self.first_char);
        TileEntry::new(tile)
    }

    fn put(&self, map: &mut impl TileMap, char: u8) {
        let index = self.index(self.cursor.0, self.cursor.1);
        map.set(index, self.tile(char).palette(self.palette));
    }

    fn next_row(&mut self, map: &mut impl TileMap) {
        let last = self.window.height - 1;
        if self.cursor.1 < last {
            self.cursor.1 += 1;
            return;
        }
        for row in 0..last {
            for column in 0..self.window.width {
                let below = map.get(self.index(column, row + 1));
                map.set(self.index(column, row), below);
            }
        }
        for column in 0..self.window.width {
            map.set(self.index(column, last), self.blank());
        }
    }

    /// Prints a character without looking for escape sequences.
    #[doc(alias = "consolePrintChar")]
    pub fn print_char(&mut self, map: &mut impl TileMap, char: u8) {
        if char == 0 || self.hook.is_some_and(|hook| hook(self, char)) {
            return;
        }
        // The cursor stays behind the last column until something is printed there.
        if self.cursor.0 >= self.window.width {
            self.cursor.0 = 0;
            self.next_row(map);
        }
        match char {
            b'\x08' => {
                if self.cursor.0 > 0 {
                    self.cursor.0 -= 1;
                } else if self.cursor.1 > 0 {
                    self.cursor = (self.window.width - 1, self.cursor.1 - 1);
                }
                self.put(map, b' ');
            }
            b'\t' => {
                let tab = self.tab_size.max(1);
                let column = self.cursor.0 + tab - self.cursor.0 % tab;
                self.cursor.0 = column.min(self.window.width);
            }
            b'\n' => {
                self.next_row(map);
                self.cursor.0 = 0;
            }
            b'\r' => self.cursor.0 = 0,
            _ => {
                self.put(map, char);
                self.cursor.0 += 1;
            }
        }
    }

    /// Prints text and follows its escape sequences, which may be split between calls.
    pub fn print(&mut self, map: &mut impl TileMap, text: &[u8]) {
        for &char in text {
            match self.state {
                State::Text if char == 0x1b => self.state = State::Escape,
                State::Text => self.print_char(map, char),
                State::Escape if char == b'[' => {
                    self.state = State::Sequence { params: [None; 2], index: 0 };
                }
                State::Escape => {
                    self.print_char(map, 0x1b);
                    if char != 0x1b {
                        self.state = State::Text;
                        self.print_char(map, char);
                    }
                }
                State::Sequence { mut params, index } => match char {
                    b'0'..=b'9' => {
                        if let Some(param) = params.get_mut(index) {
                            let digit = u16::from(char - b'0');
                            let value = param.unwrap_or(0).saturating_mul(10).saturating_add(digit);
                            *param = Some(value);
                        }
                        self.state = State::Sequence { params, index };
                    }
                    b';' => self.state = State::Sequence { params, index: index + 1 },
                    b'@'..=b'~' => {
                        self.state = State::Text;
                        self.execute(map, char, params);
                    }
                    _ => {}
                },
            }
        }
    }

    fn execute(&mut self, map: &mut impl TileMap, command: u8, params: [Option<u16>; 2]) {
        let (column, row) = self.cursor;
        let count = usize::from(params[0].unwrap_or(1));
        let Window { width, height, .. } = self.window;
        match command {
            b'A' => self.cursor.1 = row.saturating_sub(count),
            b'B' => self.cursor.1 = (row + count).min(height - 1),
            b'C' => self.set_cursor(column + count, row),
            b'D' => self.cursor.0 = column.saturating_sub(count),
            b'H' | b'f' => match params.map(|param| param.map(usize::from)) {
                [None, None] => self.cursor = (0, 0),
                [new_row, new_column] => {
                    self.set_cursor(new_column.unwrap_or(column), new_row.unwrap_or(row));
                }
            },
            b'J' => {
                let position = row * width + column;
                match params[0] {
                    None | Some(0) => self.erase(map, position..width * height),
                    Some(1) => self.erase(map, 0..position),
                    Some(2) => {
                        self.erase(map, 0..width * height);
                        self.cursor = (0, 0);
                    }
                    _ => {}
                }
            }
            b'K' => {
                let start = row * width;
                match params[0] {
                    Some(1) => self.erase(map, start..start + column),
                    Some(2) => self.erase(map, start..start + width),
                    _ => self.erase(map, start + column..start + width),
                }
            }
            b's' => self.saved_cursor = self.cursor,
            b'u' => {
                let (column, row) = self.saved_cursor;
                self.cursor = (column.min(width), row.min(height - 1));
            }
            b'm' => {
                let bright = params[1].is_some_and(|param| param != 0);
                match params[0] {
                    Some(39) => self.palette = 15,
                    // Start of a color with more than one number
                    Some(38) if bright => {}
                    Some(color @ 30..=37) if bright => self.palette = color as u8 - 30 + 8,
                    Some(color @ 30..=38) => self.palette = color as u8 - 30,
                    Some(color @ 40..=47) => self.palette = color as u8 - 40 + 8,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Prints spaces over tiles, counted row by row.
    fn erase(&mut self, map: &mut impl TileMap, tiles: core::ops::Range<usize>) {
        let cursor = self.cursor;
        for i in tiles {
            self.cursor = (i % self.window.width, i / self.window.width);
            if !self.hook.is_some_and(|hook| hook(self, b' ')) {
                self.put(map, b' ');
            }
        }
        self.cursor = cursor;
    }

    /// Clears the window and moves the cursor to its start.
    #[doc(alias = "consoleClear")]
    pub fn clear(&mut self, map: &mut impl TileMap) {
        self.erase(map, 0..self.window.width * self.window.height);
        self.cursor = (0, 0);
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

/// Graphics of a font.
///
/// The fonts with a single color use the last color of a palette, so that escape sequences can
/// select the color.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontTiles<'a> {
    /// A bit per pixel
    Bits1(&'a [[u8; 8]]),
    /// Four bits per pixel. All pixels that are not 0 get the same color.
    Bits4Single(&'a [[u16; 16]]),
    /// Four bits per pixel, with the colors for palette `palette`
    Bits4 {
        tiles: &'a [[u16; 16]],
        colors: &'a [Color],
        palette: u8,
    },
    /// Four bits per pixel that become 8. All pixels that are not 0 get the same color.
    Bits8Single(&'a [[u16; 16]]),
    Bits8 {
        tiles: &'a [[u16; 32]],
        colors: &'a [Color],
    },
}

/// Font of a console.
#[doc(alias = "ConsoleFont")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Font<'a> {
    pub tiles: FontTiles<'a>,
    /// Code of the first character
    pub first_char: u16,
}

impl Font<'static> {
    pub const DEFAULT: Self = Self { tiles: FontTiles::Bits1(&DEFAULT_FONT), first_char: 0 };
}

/// Colors 30 to 37, then bright ones.
const PALETTE: [Color; 16] = [
    Color::rgb(0, 0, 0),
    Color::rgb(15, 0, 0),
    Color::rgb(0, 15, 0),
    Color::rgb(15, 15, 0),
    Color::rgb(0, 0, 15),
    Color::rgb(15, 0, 15),
    Color::rgb(0, 15, 15),
    Color::rgb(24, 24, 24),
    Color::rgb(15, 15, 15),
    Color::rgb(31, 0, 0),
    Color::rgb(0, 31, 0),
    Color::rgb(31, 31, 0),
    Color::rgb(0, 0, 31),
    Color::rgb(31, 0, 31),
    Color::rgb(0, 31, 31),
    Color::rgb(31, 31, 31),
];

impl FontTiles<'_> {
    /// Bytes of a tile in video memory.
    pub const fn tile_len(&self) -> usize {
        match self {
            Self::Bits1(_) | Self::Bits4Single(_) | Self::Bits4 { .. } => 32,
            Self::Bits8Single(_) | Self::Bits8 { .. } => 64,
        }
    }

    /// Number of tiles.
    pub const fn len(&self) -> usize {
        match self {
            Self::Bits1(tiles) => tiles.len(),
            Self::Bits4Single(tiles) | Self::Bits8Single(tiles) | Self::Bits4 { tiles, .. } => {
                tiles.len()
            }
            Self::Bits8 { tiles, .. } => tiles.len(),
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Palette to start with.
    pub const fn palette(&self) -> u8 {
        match self {
            Self::Bits1(_) | Self::Bits4Single(_) => 15,
            Self::Bits4 { palette, .. } => *palette,
            Self::Bits8Single(_) | Self::Bits8 { .. } => 0,
        }
    }

    /// Calls `write` with the tiles in the format of the video memory, 16 bits at a time.
    pub fn write_tiles(&self, mut write: impl FnMut(u16)) {
        /// Sets all bits of the fields that are not 0.
        fn fill(value: u16, field: u16) -> u16 {
            (0..4).filter(|i| value >> (4 * i) & field != 0).fold(0, |v, i| v | 15 << (4 * i))
        }
        match *self {
            Self::Bits1(tiles) => {
                for row in tiles.as_flattened() {
                    for bits in [row & 15, row >> 4] {
                        write(
                            (0..4).fold(0, |v, i| v | ((u16::from(bits) >> i & 1) * 15) << (4 * i)),
                        );
                    }
                }
            }
            Self::Bits4Single(tiles) => {
                tiles.as_flattened().iter().for_each(|&pixels| write(fill(pixels, 15)));
            }
            Self::Bits4 { tiles, .. } => tiles.as_flattened().iter().copied().for_each(write),
            Self::Bits8Single(tiles) => {
                for &pixels in tiles.as_flattened() {
                    let pixels = fill(pixels, 15).to_le_bytes();
                    for pair in pixels {
                        write(u16::from_le_bytes([pair & 15, pair >> 4].map(|p| p * 17)));
                    }
                }
            }
            Self::Bits8 { tiles, .. } => tiles.as_flattened().iter().copied().for_each(write),
        }
    }

    /// Calls `write` with the colors that the font needs and their numbers.
    pub fn write_colors(&self, mut write: impl FnMut(usize, Color)) {
        match *self {
            Self::Bits1(_) | Self::Bits4Single(_) => {
                for (i, color) in PALETTE.into_iter().enumerate() {
                    write(i * 16 + 15, color);
                }
            }
            Self::Bits8Single(_) => write(255, Color::WHITE),
            Self::Bits4 { colors, palette, .. } => {
                for (i, &color) in colors.iter().take(16).enumerate() {
                    write(usize::from(palette & 15) * 16 + i, color);
                }
            }
            Self::Bits8 { colors, .. } => {
                for (i, &color) in colors.iter().take(256).enumerate() {
                    write(i, color);
                }
            }
        }
        write(0, Color::BLACK);
    }
}

#[cfg(test)]
mod tests;
