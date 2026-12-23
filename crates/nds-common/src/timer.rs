// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2008 Dave Murphy (WinterMute)
//! The two timers that calico leaves to the program.

use calico::{
    IrqCell,
    abi::{
        irq::irq_timer,
        timer::{TIMER_BASE_FREQ, TIMER_ENABLE, TIMER_ENABLE_IRQ},
    },
    irq::{self, Handler},
    regs::{timer_control, timer_count},
    tick,
};

/// Bus clocks per tick of a timer.
#[doc(alias("TIMER_DIV_1", "TIMER_DIV_64", "TIMER_DIV_256", "TIMER_DIV_1024"))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
#[repr(u16)]
pub enum ClockDivider {
    #[doc(alias = "ClockDivider_1")]
    #[default]
    Div1 = 0,
    #[doc(alias = "ClockDivider_64")]
    Div64 = 1,
    #[doc(alias = "ClockDivider_256")]
    Div256 = 2,
    #[doc(alias = "ClockDivider_1024")]
    Div1024 = 3,
}

impl ClockDivider {
    /// Start value of a timer that overflows `frequency` times per second.
    ///
    /// The slowest frequencies are 512 Hz without a divider, then 8 Hz, 2 Hz and 1 Hz.
    ///
    /// # Panics
    ///
    /// Panics if the frequency is 0.
    #[doc(alias("TIMER_FREQ", "TIMER_FREQ_64", "TIMER_FREQ_256", "TIMER_FREQ_1024"))]
    #[doc(alias("timerFreqToTicks_1", "timerFreqToTicks_64"))]
    #[doc(alias("timerFreqToTicks_256", "timerFreqToTicks_1024"))]
    pub const fn start_value(self, frequency: u32) -> u16 {
        let shift = [0, 6, 8, 10][self as usize];
        ((TIMER_BASE_FREQ >> shift) / frequency).wrapping_neg() as u16
    }
}

/// Hardware timer. calico uses the other two for ticks and streams.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(usize)]
pub enum Timer {
    Timer0 = 0,
    Timer1 = 1,
}

/// Counters at the last call of [`Timer::elapsed`]
static LAST: IrqCell<[u16; 2]> = IrqCell::new([0; 2]);

impl Timer {
    /// Counts up from `start`, and again from there after each overflow. The interrupt handler
    /// `callback` runs then.
    #[doc(alias = "timerStart")]
    pub fn start(self, divider: ClockDivider, start: u16, callback: Option<Handler>) {
        let id = self as usize;
        timer_control(id).write(0);
        timer_count(id).write(start);
        let mut control = divider as u16 | TIMER_ENABLE as u16;
        if let Some(callback) = callback {
            let mask = irq_timer(id as u32);
            irq::set(mask, callback);
            irq::enable(mask);
            control |= TIMER_ENABLE_IRQ as u16;
        }
        timer_control(id).write(control);
    }

    /// The counter.
    #[doc(alias("timerTick", "TIMER_DATA"))]
    pub fn count(self) -> u16 {
        timer_count(self as usize).read()
    }

    /// Ticks since the last call, or since the counter was 0. This is wrong if the timer started
    /// from another value than 0 and overflowed, or overflowed more than once.
    #[doc(alias = "timerElapsed")]
    pub fn elapsed(self) -> u16 {
        let now = self.count();
        LAST.with(|last| now.wrapping_sub(core::mem::replace(&mut last[self as usize], now)))
    }

    fn take_elapsed(self) -> u16 {
        let elapsed = self.elapsed();
        LAST.with(|last| last[self as usize] = 0);
        elapsed
    }

    /// Stops counting and returns [`Self::elapsed`].
    #[doc(alias = "timerPause")]
    pub fn pause(self) -> u16 {
        timer_control(self as usize).modify(|control| control & !(TIMER_ENABLE as u16));
        self.take_elapsed()
    }

    /// Continues after [`Self::pause`]. The hardware counts from the start value again.
    #[doc(alias = "timerUnpause")]
    pub fn unpause(self) {
        timer_control(self as usize).modify(|control| control | TIMER_ENABLE as u16);
    }

    /// Turns the timer off and returns [`Self::elapsed`].
    #[doc(alias = "timerStop")]
    pub fn stop(self) -> u16 {
        timer_control(self as usize).write(0);
        self.take_elapsed()
    }
}

/// Measures time in bus clocks, with a resolution of 64.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stopwatch {
    start: u64,
}

impl Stopwatch {
    #[doc(alias = "cpuStartTiming")]
    pub fn start() -> Self {
        tick::init();
        Self { start: tick::count() }
    }

    /// Bus clocks since the start. This wraps after two minutes.
    #[doc(alias("cpuGetTiming", "cpuEndTiming"))]
    pub fn elapsed(&self) -> u32 {
        (tick::count() - self.start) as u32 * 64
    }
}

/// Converts bus clocks to microseconds.
#[doc(alias = "timerTicks2usec")]
pub const fn clocks_to_us(clocks: u32) -> u32 {
    (clocks as u64 * 1_000_000 / TIMER_BASE_FREQ as u64) as u32
}

/// Converts bus clocks to milliseconds.
#[doc(alias = "timerTicks2msec")]
pub const fn clocks_to_ms(clocks: u32) -> u32 {
    (clocks as u64 * 1000 / TIMER_BASE_FREQ as u64) as u32
}
