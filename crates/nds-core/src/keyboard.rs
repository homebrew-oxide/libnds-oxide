// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2007 Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Keyboard on the touch screen.

mod graphics;

use crate::{background::TileEntry, console::TileMap};

pub use graphics::{MAPS, PALETTE, TILES};

#[doc(alias = "Keys")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    /// Letters, digits, punctuation, tabulator, backspace, space, and `\n` for enter
    #[doc(alias("DVK_TAB", "DVK_BACKSPACE", "DVK_SPACE", "DVK_ENTER"))]
    Char(u8),
    #[doc(alias = "DVK_FOLD")]
    Fold,
    #[doc(alias = "DVK_CAPS")]
    Caps,
    #[doc(alias = "DVK_SHIFT")]
    Shift,
    #[doc(alias = "DVK_MENU")]
    Menu,
    #[doc(alias = "DVK_CTRL")]
    Ctrl,
    #[doc(alias = "DVK_UP")]
    Up,
    #[doc(alias = "DVK_RIGHT")]
    Right,
    #[doc(alias = "DVK_DOWN")]
    Down,
    #[doc(alias = "DVK_LEFT")]
    Left,
    #[doc(alias = "DVK_ALT")]
    Alt,
}

impl Key {
    pub const BACKSPACE: Self = Self::Char(8);
    pub const ENTER: Self = Self::Char(b'\n');

    /// Number of the key in upstream's API. It is negative for keys without a character.
    pub const fn code(self) -> i32 {
        match self {
            Self::Char(char) => char as i32,
            Self::Fold => -23,
            Self::Caps => -15,
            Self::Shift => -14,
            Self::Menu => -5,
            Self::Ctrl => -16,
            Self::Up => -17,
            Self::Right => -18,
            Self::Down => -19,
            Self::Left => -20,
            Self::Alt => -26,
        }
    }
}

/// Key at each place of a layout, row by row. Large keys take several places.
type Keys = [Option<Key>; 160];

/// Builds a layout from rows of characters. Bytes from 0x80 on stand for other keys.
const fn keys(rows: [&[u8; 32]; 5]) -> Keys {
    let mut keys = [None; 160];
    let mut i = 0;
    while i < keys.len() {
        keys[i] = match rows[i / 32][i % 32] {
            0x80 => None,
            0x81 => Some(Key::Fold),
            0x82 => Some(Key::Caps),
            0x83 => Some(Key::Shift),
            0x84 => Some(Key::Ctrl),
            0x85 => Some(Key::Alt),
            0x86 => Some(Key::Menu),
            0x87 => Some(Key::Up),
            0x88 => Some(Key::Left),
            0x89 => Some(Key::Down),
            0x8a => Some(Key::Right),
            char => Some(Key::Char(char)),
        };
        i += 1;
    }
    keys
}

const LAST_ROW: &[u8; 32] =
    b"\x84\x84\x84\x84\x84\x85\x85\x85\x85            \x86\x86\x86\x86\x86\x88\x88\x89\x89\x8a\x8a";

static LOWER_KEYS: Keys = keys([
    b"\x81\x81\x8011223344556677889900--==\x08\x08\x08\x08\x08",
    b"\t\t\t\tqqwweerrttyyuuiioopp[[]]\\\\``",
    b"\x82\x82\x82\x82\x82aassddffgghhjjkkll;;''\n\n\n\n\n",
    b"\x83\x83\x83\x83\x83\x83zzxxccvvbbnnmm,,..//\x80\x80\x87\x87\x80\x80",
    LAST_ROW,
]);

static UPPER_KEYS: Keys = keys([
    b"\x81\x81\x80!!@@##$$%%^^&&**(())__++\x08\x08\x08\x08\x08",
    b"\t\t\t\tQQWWEERRTTYYUUIIOOPP{{}}||~~",
    b"\x82\x82\x82\x82\x82AASSDDFFGGHHJJKKLL::\"\"\n\n\n\n\n",
    b"\x83\x83\x83\x83\x83\x83ZZXXCCVVBBNNMM<<>>??\x80\x80\x87\x87\x80\x80",
    LAST_ROW,
]);

/// Keys and pictures of a layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyMap<'a> {
    /// Key at each place, row by row
    pub keys: &'a [Option<Key>],
    /// Places per row
    pub width: usize,
    /// Map of tiles, 32 per row, while keys are pressed and while they are not
    pub pressed: &'a [u16],
    pub released: &'a [u16],
}

impl KeyMap<'static> {
    #[doc(alias = "lowerCase")]
    pub const LOWER: Self =
        Self { keys: &LOWER_KEYS, width: 32, pressed: &MAPS[3], released: &MAPS[1] };
    #[doc(alias = "capsLock")]
    pub const UPPER: Self =
        Self { keys: &UPPER_KEYS, width: 32, pressed: &MAPS[2], released: &MAPS[0] };
}

impl KeyMap<'_> {
    const fn height(&self) -> usize {
        self.keys.len() / self.width
    }
}

#[doc(alias = "KeyboardState")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Layout {
    #[default]
    Lower,
    Upper,
    Numeric,
    Reduced,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[doc(alias = "KeyChangeCallback")]
pub enum KeyEvent {
    #[doc(alias = "OnKeyPressed")]
    Pressed(Key),
    /// Not reported for shift and caps lock
    #[doc(alias = "OnKeyReleased")]
    Released(Key),
}

/// The last characters that were typed and not read yet.
#[derive(Clone, Debug)]
struct Typed {
    chars: [u8; Self::SIZE],
    /// Where the next character goes
    end: usize,
    len: usize,
}

impl Typed {
    const SIZE: usize = 256;

    const fn push(&mut self, char: u8) {
        self.chars[self.end] = char;
        self.end = (self.end + 1) % Self::SIZE;
        if self.len < Self::SIZE {
            self.len += 1;
        }
    }

    const fn remove_last(&mut self) -> bool {
        if self.len == 0 {
            return false;
        }
        self.end = (self.end + Self::SIZE - 1) % Self::SIZE;
        self.len -= 1;
        true
    }

    const fn take_first(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let char = self.chars[(self.end + Self::SIZE - self.len) % Self::SIZE];
        self.len -= 1;
        Some(char)
    }
}

/// State of a keyboard.
#[derive(Clone, Debug)]
pub struct Keyboard<'a> {
    /// Layouts in the order of [`Layout`]
    pub maps: [Option<KeyMap<'a>>; 4],
    /// Size of a place in pixels
    pub grid: (usize, usize),
    /// Position of the left edge on the screen
    pub left: i32,
    /// Pixels between the keyboard and the bottom of the screen
    #[doc(alias = "offset_y")]
    pub bottom: i32,
    layout: Layout,
    /// Return to the other layout after the next key.
    shifted: bool,
    /// Whether the screen was touched during the last update
    touched: bool,
    pressed: Option<Key>,
    last: Option<Key>,
    typed: Typed,
}

/// Height of the screen in pixels
const SCREEN: i32 = calico_abi::lcd::LCD_HEIGHT as i32;

impl Keyboard<'static> {
    #[doc(alias = "keyboardGetDefault")]
    pub const fn new() -> Self {
        Self {
            maps: [Some(KeyMap::LOWER), Some(KeyMap::UPPER), None, None],
            grid: (8, 16),
            left: 0,
            bottom: 0,
            layout: Layout::Lower,
            shifted: false,
            touched: false,
            pressed: None,
            last: None,
            typed: Typed { chars: [0; Typed::SIZE], end: 0, len: 0 },
        }
    }
}

impl Default for Keyboard<'static> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Keyboard<'a> {
    fn map(&self) -> Option<&KeyMap<'a>> {
        self.maps[self.layout as usize].as_ref()
    }

    /// Vertical scroll position that shows the keyboard in its place.
    pub fn scroll(&self) -> i32 {
        self.map().map_or(0, |map| (map.height() * self.grid.1) as i32) + self.bottom - SCREEN
    }

    pub const fn layout(&self) -> Layout {
        self.layout
    }

    /// Changes the layout and draws it.
    pub fn set_layout(&mut self, layout: Layout, tiles: &mut impl TileMap) {
        self.layout = layout;
        self.draw(tiles);
    }

    /// Draws all keys.
    pub fn draw(&self, tiles: &mut impl TileMap) {
        let Some(map) = self.map() else { return };
        for (i, &tile) in map.released.iter().enumerate() {
            tiles.set(i, TileEntry(tile));
        }
    }

    #[doc(alias = "keyboardShiftState")]
    fn switch_case(&mut self, tiles: &mut impl TileMap) {
        let other = if self.layout == Layout::Upper { Layout::Lower } else { Layout::Upper };
        self.set_layout(other, tiles);
    }

    #[doc(alias = "swapKeyGfx")]
    fn draw_key(&self, key: Key, pressed: bool, tiles: &mut impl TileMap) {
        let Some(map) = self.map() else { return };
        let source = if pressed { map.pressed } else { map.released };
        let (width, height) = (self.grid.0 / 8, self.grid.1 / 8);
        let places = map.keys.iter().enumerate().filter(|(_, place)| **place == Some(key));
        for (place, _) in places {
            let (column, row) = (place % map.width * width, place / map.width * height);
            for y in row..row + height {
                for i in y * 32 + column..y * 32 + column + width {
                    if let Some(&tile) = source.get(i) {
                        tiles.set(i, TileEntry(tile));
                    }
                }
            }
        }
    }

    /// Key at a position on the screen.
    #[doc(alias = "keyboardGetKey")]
    pub fn key_at(&self, x: i32, y: i32) -> Option<Key> {
        let map = self.map()?;
        let x = usize::try_from(x - self.left).ok()? / self.grid.0;
        let y = usize::try_from(y + self.scroll()).ok()? / self.grid.1;
        if x >= map.width {
            return None;
        }
        *map.keys.get(y * map.width + x)?
    }

    /// Key that the pen has just touched. This draws nothing and does not count as typing.
    pub fn touched_key(&mut self, touch: Option<(i32, i32)>) -> Option<Key> {
        let was_touched = core::mem::replace(&mut self.touched, touch.is_some());
        let (x, y) = touch.filter(|_| !was_touched)?;
        self.key_at(x, y)
    }

    /// Like [`Self::update`], but does not report a backspace that has nothing to remove.
    pub fn update_line(
        &mut self,
        touch: Option<(i32, i32)>,
        tiles: &mut impl TileMap,
    ) -> Option<KeyEvent> {
        let had_typed = self.has_typed();
        let event = self.update(touch, tiles);
        event.filter(|event| had_typed || *event != KeyEvent::Pressed(Key::BACKSPACE))
    }

    /// Follows the pen, whose position is `touch`, and draws keys that change.
    #[doc(alias = "keyboardUpdate")]
    pub fn update(
        &mut self,
        touch: Option<(i32, i32)>,
        tiles: &mut impl TileMap,
    ) -> Option<KeyEvent> {
        let was_touched = core::mem::replace(&mut self.touched, touch.is_some());
        match (self.pressed, touch) {
            (Some(key), None) => {
                self.pressed = None;
                self.draw_key(key, false, tiles);
                match key {
                    Key::Caps => self.switch_case(tiles),
                    Key::Shift => {
                        self.switch_case(tiles);
                        self.shifted = !self.shifted;
                    }
                    _ => {
                        if self.shifted {
                            self.switch_case(tiles);
                            self.shifted = false;
                        }
                        return Some(KeyEvent::Released(key));
                    }
                }
                None
            }
            (None, Some((x, y))) if !was_touched => {
                let key = self.key_at(x, y)?;
                self.pressed = Some(key);
                self.last = Some(key);
                self.draw_key(key, true, tiles);
                match key {
                    Key::BACKSPACE => {
                        self.typed.remove_last();
                    }
                    Key::Char(char) => self.typed.push(char),
                    _ => {}
                }
                Some(KeyEvent::Pressed(key))
            }
            _ => None,
        }
    }

    /// Whether a line is complete, or no more characters fit.
    pub fn has_line(&self) -> bool {
        self.typed.len == Typed::SIZE || self.typed.len > 0 && self.last == Some(Key::ENTER)
    }

    /// Whether characters were typed that nobody read yet.
    pub const fn has_typed(&self) -> bool {
        self.typed.len > 0
    }

    /// Takes characters that were typed. Returns how many.
    pub fn read(&mut self, buffer: &mut [u8]) -> usize {
        let mut count = 0;
        for slot in buffer {
            let Some(char) = self.typed.take_first() else { break };
            *slot = char;
            count += 1;
        }
        count
    }
}

#[cfg(test)]
mod tests;
