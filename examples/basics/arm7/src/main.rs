// SPDX-License-Identifier: Zlib
//! Serves the ARM9 and answers questions about this processor.

#![no_std]
#![no_main]
#![feature(thread_local)]

use core::cell::Cell;
use nds7::calico::{
    pxi,
    sync::Mailbox,
    thread::{self, MAIN_PRIO, Stack},
};

nds7::entry!(main);

static SERVER_STACK: Stack<2048> = Stack::new();
static WORKER_STACK: Stack<1024> = Stack::new();
static REQUESTS: Mailbox<8> = Mailbox::new();

#[thread_local]
static WORD: Cell<u32> = Cell::new(0x1234_5678);
#[thread_local]
static LONG: Cell<u64> = Cell::new(0x0102_0304_0506_0708);
#[thread_local]
static ZERO: Cell<u32> = Cell::new(0);

/// Checks that this thread starts with the initial values and keeps its own.
fn own_data(number: u32) -> bool {
    let fresh = WORD.get() == 0x1234_5678 && LONG.get() == 0x0102_0304_0506_0708 && ZERO.get() == 0;
    WORD.set(number);
    LONG.set(u64::from(number) << 32);
    ZERO.set(!number);
    thread::sleep_us(2000);
    fresh && WORD.get() == number && LONG.get() == u64::from(number) << 32 && ZERO.get() == !number
}

/// Adds up 16 halfwords of bank D, which the ARM9 gave to this processor, and writes 16 behind them.
fn video_memory() -> u32 {
    let cells = 0x0602_0000 as *mut u16;
    let mut sum = 0;
    for i in 0..16 {
        // SAFETY: the ARM9 mapped bank D to this address and waits for the answer.
        sum += u32::from(unsafe { cells.add(i).read_volatile() });
        let value = 15_u16.wrapping_add((i as u16).wrapping_mul(31));
        // SAFETY: as above.
        unsafe { cells.add(16 + i).write_volatile(value) };
    }
    sum
}

fn serve() -> i32 {
    loop {
        let answer = match REQUESTS.recv() {
            0 => {
                let worker = thread::spawn(&WORKER_STACK, MAIN_PRIO - 2, || own_data(2).into());
                let own = own_data(1);
                u32::from(own && worker.is_ok_and(|worker| worker.join() == 1))
            }
            1 => video_memory(),
            2 => u32::from(nds7::bios::sqrt(core::hint::black_box(1_000_000))),
            _ => nds7::system::read_power_register(nds7::system::PmicRegister::Control).into(),
        };
        pxi::reply(pxi::Channel::User0, answer);
    }
}

fn main() {
    let _server = thread::spawn(&SERVER_STACK, MAIN_PRIO - 1, serve).unwrap();
    pxi::set_mailbox(pxi::Channel::User0, &REQUESTS);
    nds7::run();
}
