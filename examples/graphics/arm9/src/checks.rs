// SPDX-License-Identifier: Zlib
//! Compares the results of hardware units with what they should be.

use alloc::{vec, vec::Vec};
use nds::{
    calico::thread,
    card::Card,
    dma::{self, Channel},
    eprintln,
    math::{Hardware, MathUnit, Software, sqrt_32},
    println,
    timer::{ClockDivider, Stopwatch, Timer},
};

/// Bus clocks per frame: 355 dots of 6 clocks in 263 lines.
const FRAME: u32 = 355 * 6 * 263;

pub fn run() {
    report("DMA copy", dma_copies());
    report("DMA fill", dma_fills());
    report("timer", timer_counts());
    report("stopwatch", stopwatch_counts());
    report("division", division_matches());
    report("square root", square_root_matches());
    saved_game();
    eprintln!("libnds-oxide: checks done");
}

fn report(name: &str, passed: bool) {
    let result = if passed { "ok" } else { "FAILED" };
    println!("{name}: {result}");
    eprintln!("libnds-oxide: {name} {result}");
}

/// The range shares cache lines with values that have to stay as they are.
fn dma_copies() -> bool {
    let source: Vec<u16> = (1..=300).collect();
    let mut target = vec![0; 300];
    dma::copy(Channel::Dma3, &source[1..299], &mut target[1..299]);
    target[0] == 0 && target[1..299] == source[1..299] && target[299] == 0
}

fn dma_fills() -> bool {
    let mut target = vec![0; 300];
    dma::fill(Channel::Dma3, 0x1234_5678_u32, &mut target[1..299]);
    target[0] == 0 && target[1..299].iter().all(|&word| word == 0x1234_5678) && target[299] == 0
}

fn is_a_frame(clocks: u32) -> bool {
    clocks.abs_diff(FRAME) < FRAME / 100
}

fn timer_counts() -> bool {
    thread::wait_vblank();
    Timer::Timer0.start(ClockDivider::Div64, 0, None);
    thread::wait_vblank();
    is_a_frame(u32::from(Timer::Timer0.stop()) * 64)
}

fn stopwatch_counts() -> bool {
    thread::wait_vblank();
    let stopwatch = Stopwatch::start();
    thread::wait_vblank();
    is_a_frame(stopwatch.elapsed())
}

fn division_matches() -> bool {
    [(1_000_000_007, 13), (-1_234_567_890, 4567), (7 << 32, -(3 << 12)), (-5, 0), (5, 0)]
        .into_iter()
        .all(|(num, den)| Hardware.div_rem_64(num, den) == Software.div_rem_64(num, den))
}

fn square_root_matches() -> bool {
    [0, 1, 2, 1 << 40, 1_000_000_007 * 1_000_000_007 - 1, u64::MAX]
        .into_iter()
        .all(|value| Hardware.sqrt_u64(value) == Software.sqrt_u64(value))
        && sqrt_32(u32::MAX) == 0xffff
}

fn saved_game() {
    let mut card = match Card::open() {
        Ok(card) => card,
        Err(error) => {
            println!("saved game: {error:?}");
            eprintln!("libnds-oxide: saved game {error:?}");
            return;
        }
    };
    let found = card.saved_game().map(|mut memory| (memory.kind(), memory.size()));
    println!("saved game: {found:?}");
    eprintln!("libnds-oxide: saved game {found:?}");
}
