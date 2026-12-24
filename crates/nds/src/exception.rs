// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2024 Dave Murphy (WinterMute), fincs
//! Screens that show crashes and panics.

use crate::{
    console::Console,
    video::Engine,
    vram::{Memory, SubBackground},
};
use calico::{cp15::wait_for_irq, cpu::IrqGuard, debug::EmulatorOutput, thread};
use core::{
    fmt::{self, Write},
    panic::PanicInfo,
};
use nds_core::color::Color;

pub use nds_core::exception::*;
pub use nds_hw::exception::{Handler, read_opcode, read_stack, set_handler};

/// Prints to the lower screen and to an emulator.
struct Screen(Console<'static>);

impl Screen {
    /// Takes the lower screen from whatever uses it.
    fn take() -> Self {
        Engine::Sub.set_brightness(0);
        Self(Console::demo(Memory::<SubBackground>::steal()))
    }
}

impl Write for Screen {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.write_str(text)?;
        EmulatorOutput.write_str(text)
    }
}

/// Shows the registers on the lower screen when the ARM9 crashes.
#[doc(alias = "defaultExceptionHandler")]
#[allow(unsafe_code)]
pub fn show_crashes() {
    // SAFETY: the handler only writes to the screen and waits for nothing.
    unsafe { set_handler(show_crash) };
}

#[allow(unsafe_code)]
fn show_crash(context: &Context, flags: u32) {
    let mut screen = Screen::take();
    Engine::Sub.set_backdrop(Color::rgb(31, 0, 0));
    Engine::Sub.background_palette()[255].set(Color::WHITE.0);

    let report = Report::new(context, flags, |address, thumb| {
        // SAFETY: the address comes from the context of this crash.
        unsafe { nds_hw::exception::read_opcode(address, thumb) }
    });
    // Neither output fails.
    let thread = thread::current().id().index();
    let _ = writeln!(
        screen,
        "{report}thrd: {thread}  tp : {:08X}",
        nds_hw::exception::thread_pointer()
    );
    for row in 0..8 {
        // SAFETY: this is the context of the crash.
        let [(address, a), (_, b)] = [row * 2, row * 2 + 1]
            .map(|offset| unsafe { nds_hw::exception::read_stack(context, offset) });
        let _ = write!(screen, "\n  {address:08X}:  {a:08X} {b:08X}");
    }
}

/// Shows a panic on the lower screen and stops the ARM9. The feature `panic-handler` makes this
/// the panic handler of the program.
#[doc(alias("__sassert", "sassert"))]
pub fn show_panic(info: &PanicInfo) -> ! {
    let _guard = IrqGuard::new();
    let _ = writeln!(EmulatorOutput, "ARM9 {info}");
    let mut screen = Screen::take().0;
    let _ = screen.write_str("\x1b[2J\x1b[42mPanic!\n\x1b[39m");
    if let Some(location) = info.location() {
        let (file, line) = (location.file(), location.line());
        let _ = write!(screen, "File: \n{file}\n\nLine: {line}\n\n");
    }
    let _ = write!(screen, "\x1b[41m{}", info.message());
    loop {
        wait_for_irq();
    }
}

#[cfg(feature = "panic-handler")]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    show_panic(info)
}
