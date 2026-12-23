// SPDX-License-Identifier: Zlib
//! Prints text and the position of the pen on the lower screen.

#![no_std]
#![no_main]

use nds::{
    calico::{pm, thread},
    console::{self, Console, DebugDevice},
    eprintln, input, print, println,
    vram::Banks,
};

nds::entry!(main);

fn main() {
    let banks = Banks::take().unwrap();
    console::select(Some(Console::demo(banks.c.sub_background().leak())));
    console::set_debug_device(DebugDevice::Emulator);

    println!("Hello from \x1b[32mlibnds-oxide\x1b[39m\n\nTouch the screen.");
    eprintln!("libnds-oxide: hello from the ARM9");

    while pm::main_loop() {
        thread::wait_vblank();
        match input::touch() {
            Some(pen) => print!("\x1b[5;0HPen at {:3}, {:3}", pen.px, pen.py),
            None => print!("\x1b[5;0H\x1b[2K"),
        }
    }
}
