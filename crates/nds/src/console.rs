// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2008 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Text on a background, with the escape sequences of a terminal.
//!
//! ```ignore
//! Engine::Sub.set_mode(VideoMode::Mode0, DisplayControl::empty());
//! console::select(Some(Console::demo(banks.c.sub_background().leak())));
//! println!("Hello \x1b[32mworld");
//! ```

use crate::{
    background::{Background, BgFormat, TextSize, Tiles},
    video::{DisplayControl, Engine, VideoMode},
    vram::{BackgroundRegion, Memory, SubBackground, VramCell},
};
use calico::{IrqCell, debug::EmulatorOutput};
use core::fmt::{self, Write};

pub use nds_core::console::*;

/// Text on a map of tiles.
#[doc(alias = "PrintConsole")]
#[derive(Clone)]
pub struct Console<'v> {
    map: &'v [VramCell<u16>],
    tiles: &'v [VramCell<u16>],
    palette: &'static [VramCell<u16>],
    pub terminal: Terminal,
}

impl<'v> Console<'v> {
    /// Clears a text background and prints to it from then on. Without a font, the program has to
    /// load the tiles and colors.
    ///
    /// # Panics
    ///
    /// Panics if the font does not fit into the memory for the tiles.
    #[doc(alias = "consoleInit")]
    pub fn new<R: BackgroundRegion>(
        background: &Background<'v, R>,
        font: Option<&Font<'_>>,
    ) -> Self {
        let mut console = Self {
            map: background.map(),
            tiles: background.tiles(),
            palette: R::ENGINE.background_palette(),
            terminal: Terminal::new(),
        };
        console.clear();
        if let Some(font) = font {
            console.set_font(font);
        }
        console
    }

    /// Shows a console with the default font on the lower screen.
    ///
    /// This uses background 0, 8 KB of tiles at 48 KB, and a map at 44 KB.
    #[doc(alias = "consoleDemoInit")]
    pub fn demo(memory: Memory<'v, SubBackground>) -> Self {
        Engine::Sub.set_mode(VideoMode::Mode0, DisplayControl::empty());
        let format = BgFormat::Text4bpp(TextSize::S256x256);
        Self::new(&Background::new(memory, 0, format, 22, 3), Some(&Font::DEFAULT))
    }

    /// Loads another font to [`Terminal::first_tile`] and clears the text.
    ///
    /// # Panics
    ///
    /// Panics if the font does not fit into the memory for the tiles.
    #[doc(alias = "consoleSetFont")]
    pub fn set_font(&mut self, font: &Font<'_>) {
        let start = usize::from(self.terminal.first_tile) * font.tiles.tile_len() / 2;
        let len = font.tiles.len() * font.tiles.tile_len() / 2;
        let mut cells = self.tiles[start..][..len].iter();
        font.tiles.write_tiles(|pixels| {
            if let Some(cell) = cells.next() {
                cell.set(pixels);
            }
        });
        font.tiles.write_colors(|index, color| self.palette[index].set(color.0));
        self.terminal.palette = font.tiles.palette();
        self.terminal.first_char = font.first_char;
        self.clear();
    }

    #[doc(alias = "consoleClear")]
    pub fn clear(&mut self) {
        self.terminal.clear(&mut Tiles(self.map));
    }

    /// Prints characters of the font.
    #[doc(alias = "consolePrintChar")]
    pub fn print(&mut self, text: &[u8]) {
        self.terminal.print(&mut Tiles(self.map), text);
    }
}

impl Write for Console<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.print(text.as_bytes());
        Ok(())
    }
}

/// Where the messages of [`eprint!`](crate::eprint) go.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum DebugDevice {
    #[doc(alias = "DebugDevice_NULL")]
    Null,
    /// Debug output of an emulator
    #[doc(alias = "DebugDevice_NOCASH")]
    Emulator,
    #[doc(alias = "DebugDevice_CONSOLE")]
    #[default]
    Console,
}

static CONSOLE: IrqCell<Option<Console<'static>>> = IrqCell::new(None);
static DEBUG_DEVICE: IrqCell<DebugDevice> = IrqCell::new(DebugDevice::Console);

/// Changes the console that [`print!`](crate::print) uses and returns the last one.
#[doc(alias = "consoleSelect")]
pub fn select(console: Option<Console<'static>>) -> Option<Console<'static>> {
    CONSOLE.with(|current| core::mem::replace(current, console))
}

/// Runs a function on the console that [`print!`](crate::print) uses. Interrupts are masked
/// meanwhile.
pub fn with_selected<T>(f: impl FnOnce(&mut Console<'static>) -> T) -> Option<T> {
    CONSOLE.with(|console| console.as_mut().map(f))
}

#[doc(alias = "consoleDebugInit")]
pub fn set_debug_device(device: DebugDevice) {
    DEBUG_DEVICE.with(|current| *current = device);
}

/// Prints to the selected console, or drops the text if there is none.
#[derive(Clone, Copy, Debug)]
pub struct Stdout;

impl Write for Stdout {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        with_selected(|console| console.print(text.as_bytes()));
        Ok(())
    }
}

/// Prints to the selected [`DebugDevice`].
#[derive(Clone, Copy, Debug)]
pub struct Stderr;

impl Write for Stderr {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        match DEBUG_DEVICE.with(|device| *device) {
            DebugDevice::Null => Ok(()),
            DebugDevice::Emulator => EmulatorOutput.write_str(text),
            DebugDevice::Console => Stdout.write_str(text),
        }
    }
}

#[doc(hidden)]
pub fn print(mut output: impl Write, args: fmt::Arguments<'_>) {
    // The outputs do not fail, so an error comes from a value that cannot be formatted.
    let _ = output.write_fmt(args);
}

/// Prints to the [selected console](crate::console::select).
#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        $crate::console::print($crate::console::Stdout, ::core::format_args!($($arg)*))
    };
}

/// Prints a line to the [selected console](crate::console::select).
#[macro_export]
macro_rules! println {
    ($($arg:tt)*) => {{
        $crate::print!($($arg)*);
        $crate::print!("\n");
    }};
}

/// Prints to the [debug device](crate::console::set_debug_device).
#[macro_export]
macro_rules! eprint {
    ($($arg:tt)*) => {
        $crate::console::print($crate::console::Stderr, ::core::format_args!($($arg)*))
    };
}

/// Prints a line to the [debug device](crate::console::set_debug_device).
#[macro_export]
macro_rules! eprintln {
    ($($arg:tt)*) => {{
        $crate::eprint!($($arg)*);
        $crate::eprint!("\n");
    }};
}
