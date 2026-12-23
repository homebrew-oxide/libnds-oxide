// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2007 Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Keyboard on the touch screen.

use crate::{
    background::{Background, BgControl, BgFormat, TextSize, Tiles},
    decompress::decompress_to_vram,
    video::{Engine, LCD_HEIGHT},
    vram::{BackgroundRegion, Memory, SubBackground},
};
use calico::{pm, thread::wait_vblank, touch};
use nds_core::fixed::Fx8;

pub use nds_core::keyboard::*;

/// Scroll position that hides the keyboard below the screen
const HIDDEN: i32 = -(LCD_HEIGHT as i32);

/// Keyboard on a background of the engine that shows the touch screen.
pub struct ScreenKeyboard<'v, R> {
    background: Background<'v, R>,
    pub keyboard: Keyboard<'v>,
    /// Pixels per frame when the keyboard moves in or out. 0 does not animate it.
    #[doc(alias = "scrollSpeed")]
    pub speed: u8,
    visible: bool,
}

fn pen() -> Option<(i32, i32)> {
    touch::read().map(|data| (data.px.into(), data.py.into()))
}

impl<'v, R: BackgroundRegion> ScreenKeyboard<'v, R> {
    /// Uses a text background with 256 * 512 pixels, and hides it. The program has to load the
    /// graphics.
    #[doc(alias = "keyboardInit")]
    pub fn new(background: Background<'v, R>, keyboard: Keyboard<'v>) -> Self {
        background.enable(BgControl::WRAP);
        background.hide();
        keyboard.draw(&mut Tiles(background.map()));
        Self { background, keyboard, speed: 3, visible: false }
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    fn scroll_to(&mut self, y: i32) {
        self.background.placement.scroll = (Fx8::ZERO, Fx8::from_int(y));
        self.background.update();
    }

    /// Moves the keyboard in from below.
    #[doc(alias = "keyboardShow")]
    pub fn show(&mut self) {
        wait_vblank();
        self.visible = true;
        self.scroll_to(HIDDEN);
        self.background.show();
        let end = self.keyboard.scroll();
        if self.speed > 0 {
            for y in (HIDDEN..end).step_by(self.speed.into()) {
                wait_vblank();
                self.scroll_to(y);
            }
        }
        self.scroll_to(end);
    }

    #[doc(alias = "keyboardHide")]
    pub fn hide(&mut self) {
        self.visible = false;
        if self.speed > 0 {
            let start = self.keyboard.scroll();
            for y in (HIDDEN + 1..=start).rev().step_by(self.speed.into()) {
                wait_vblank();
                self.scroll_to(y);
            }
        }
        self.background.hide();
    }

    /// Follows the pen. Call this once per frame.
    pub fn update(&mut self) -> Option<KeyEvent> {
        self.keyboard.update(pen(), &mut Tiles(self.background.map()))
    }

    /// Lets the user type a line and returns how many characters it has. `event` can show them.
    ///
    /// The line includes the `\n` at the end. If it does not fit into the buffer, the next call
    /// returns the rest.
    #[doc(alias = "keyboardRead")]
    pub fn read_line(&mut self, buffer: &mut [u8], mut event: impl FnMut(KeyEvent)) -> usize {
        if !pm::main_loop() {
            return 0;
        }
        let was_visible = self.visible;
        if !was_visible {
            self.show();
        }
        loop {
            if let Some(change) = self.update() {
                event(change);
            }
            wait_vblank();
            if !pm::main_loop() || self.keyboard.has_line() {
                break;
            }
        }
        let len = self.keyboard.read(buffer);
        if !was_visible {
            self.hide();
        }
        len
    }

    /// Waits until the user touches a key. Returns `None` if the program should end.
    #[doc(alias = "keyboardGetChar")]
    pub fn wait_key(&self) -> Option<Key> {
        let mut was_touched = false;
        while pm::main_loop() {
            wait_vblank();
            let pen = pen();
            if let Some((x, y)) = pen
                && !was_touched
                && let Some(key) = self.keyboard.key_at(x, y)
            {
                return Some(key);
            }
            was_touched = pen.is_some();
        }
        None
    }

    /// Collects characters until enter is touched or the buffer is full, and returns how many.
    /// Other keys are ignored.
    #[doc(alias = "keyboardGetString")]
    pub fn read_keys(&self, buffer: &mut [u8]) -> usize {
        let mut len = 0;
        while len < buffer.len() {
            match self.wait_key() {
                None | Some(Key::ENTER) => break,
                Some(Key::Char(char)) => {
                    buffer[len] = char;
                    len += 1;
                }
                Some(_) => {}
            }
        }
        len
    }
}

impl<'v> ScreenKeyboard<'v, SubBackground> {
    /// Default keyboard on background 3 of the lower screen. It fits next to
    /// [`Console::demo`](crate::console::Console::demo).
    ///
    /// The video mode of the engine has to be one where this is a text background. The tiles are
    /// at the start of the memory, and the map at 40 KB.
    #[doc(alias = "keyboardDemoInit")]
    pub fn demo(memory: Memory<'v, SubBackground>) -> Self {
        let format = BgFormat::Text4bpp(TextSize::S256x512);
        let background = Background::new(memory, 3, format, 20, 0);
        for (cell, &color) in Engine::Sub.background_palette().iter().zip(&PALETTE) {
            cell.set(color);
        }
        decompress_to_vram(TILES.iter().copied(), background.tiles())
            .expect("the tiles are valid and there is space for all of them");
        Self::new(background, Keyboard::new())
    }
}
