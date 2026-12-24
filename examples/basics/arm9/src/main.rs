// SPDX-License-Identifier: Zlib
//! Checks the functions of the library. Every check is a line on the lower screen and on the debug
//! port of an emulator, and the last line is `basics: ok` if all of them passed.
//!
//! The program asks for A, X and a touch at the end of the checks.

#![no_std]
#![no_main]
#![feature(thread_local)]

extern crate alloc;

mod graphics2d;
mod graphics3d;
mod memory;
mod system;

use nds::{
    calico::{IrqCell, pm, thread},
    console::{self, Console, DebugDevice},
    eprintln, println,
    vram::Banks,
};

nds::entry!(main);

/// Passed and failed checks.
static COUNTS: IrqCell<[u32; 2]> = IrqCell::new([0; 2]);

fn check(name: &str, passed: bool) {
    COUNTS.with(|counts| counts[usize::from(!passed)] += 1);
    let result = if passed { "ok" } else { "\x1b[31mFAILED\x1b[39m" };
    println!("{name}: {result}");
    let result = if passed { "ok" } else { "FAILED" };
    eprintln!("{name}: {result}");
}

/// Prints something that no check is about.
fn note(args: core::fmt::Arguments) {
    println!("{args}");
    eprintln!("{args}");
}

fn verdict() {
    let [passed, failed] = COUNTS.with(|counts| *counts);
    note(format_args!("{} checks, {failed} failed", passed + failed));
    note(format_args!("basics: {}", if failed == 0 { "ok" } else { "failed" }));
}

fn main() {
    let Banks { a, b, c, d, e, f, g, h, i } = Banks::take().unwrap();
    let sub = c.sub_background().leak();
    console::select(Some(Console::demo(sub)));
    console::set_debug_device(DebugDevice::Emulator);
    note(format_args!("\x1b[33mlibnds-oxide basics\x1b[39m"));

    let banks = memory::run(memory::Banks { a, b, d, e, f, g, h, i });
    let banks = graphics2d::run(banks);
    graphics3d::run(banks);
    system::run(sub);
    // The last check ends in a crash, which prints the verdict.
    system::crash();

    while pm::main_loop() {
        thread::wait_vblank();
    }
}
