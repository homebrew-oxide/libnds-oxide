// SPDX-License-Identifier: Zlib
//! Library for ARM7 programs on the Nintendo DS and DSi.
//!
//! Most programs only need [`run`], which serves the buttons, the touch screen, sound, storage and
//! wireless for the ARM9. Link them with `-Tds7.ld`:
//!
//! ```ignore
//! #![no_std]
//! #![no_main]
//!
//! nds7::entry!(nds7::run);
//! ```

#![no_std]
#![cfg(all(target_arch = "arm", not(target_feature = "v5te")))]
#![deny(unsafe_code)]

pub mod aes;
pub mod audio;
pub mod codec;
pub mod i2c;
pub mod serial;
pub mod system;

pub use calico;
pub use calico::entry;
pub use nds_common::{bios, card, interrupt, ipc, memory, timer};
pub use nds_core::{color, fixed, trig};

use calico::{
    abi::{irq::IRQ_VBLANK, lcd::DISPSTAT_IE_VBLANK},
    blk,
    cpu::IrqGuard,
    debug::EmulatorOutput,
    env, irq, keypad, lcd, mic, pm, rtc, sound,
    thread::{self, MAIN_PRIO},
    touch, wlmgr,
};
use core::{fmt::Write, panic::PanicInfo};

/// Starts everything that the ARM7 can do for the ARM9, and returns when the program should end.
///
/// # Panics
///
/// Panics if a server already runs.
pub fn run() {
    env::read_nvram_settings();
    keypad::start_ext_server().unwrap();
    lcd::set_irq_mask(DISPSTAT_IE_VBLANK, DISPSTAT_IE_VBLANK);
    irq::enable(IRQ_VBLANK);
    rtc::init();
    rtc::sync_time().unwrap();
    pm::init();
    blk::init();
    touch::init();
    touch::start_server(80, MAIN_PRIO).unwrap();
    sound::start_server(MAIN_PRIO - 0x10).unwrap();
    mic::start_server(MAIN_PRIO - 0x18).unwrap();
    wlmgr::start_server(MAIN_PRIO - 8).unwrap();

    while pm::main_loop() {
        thread::wait_vblank();
    }
}

/// Heap in the memory that the program leaves free.
pub mod heap {
    pub use nds_hw::heap::Allocator;

    #[cfg(feature = "allocator")]
    #[global_allocator]
    pub static ALLOCATOR: Allocator = Allocator::new();
}

/// Prints a panic to the debug output of emulators and stops the ARM7. The feature
/// `panic-handler` makes this the panic handler of the program.
pub fn show_panic(info: &PanicInfo) -> ! {
    let _guard = IrqGuard::new();
    let _ = writeln!(EmulatorOutput, "ARM7 {info}");
    loop {
        calico::bios::halt();
    }
}

#[cfg(feature = "panic-handler")]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    show_panic(info)
}
