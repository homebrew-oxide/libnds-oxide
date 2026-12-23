// SPDX-License-Identifier: Zlib
//! Division and square root unit of the ARM9.
//!
//! The unit can do one calculation at a time, so interrupts wait while it is in use.

use calico_abi::io::arm9::*;
use calico_hw::{cpu::IrqGuard, regs::Reg};
use nds_core::math::MathUnit;

macro_rules! regs {
    ($($(#[$meta:meta])* $name:ident: $ty:ty = $offset:expr;)*) => {
        $(
            $(#[$meta])*
            // SAFETY: the unit only calculates.
            const $name: Reg<$ty> = unsafe { Reg::at($offset) };
        )*
    };
}

regs! {
    DIV_CONTROL: u16 = IO_DIVCNT;
    DIV_NUMERATOR: i64 = IO_DIV_NUMER;
    DIV_NUMERATOR_LOW: i32 = IO_DIV_NUMER;
    DIV_DENOMINATOR: i64 = IO_DIV_DENOM;
    DIV_QUOTIENT: i64 = IO_DIV_QUOT;
    DIV_REMAINDER: i64 = IO_DIV_REM;
    SQRT_CONTROL: u16 = IO_SQRTCNT;
    SQRT_RESULT: u32 = IO_SQRT_OUT;
    SQRT_VALUE: u64 = IO_SQRT_IN;
    SQRT_VALUE_LOW: u32 = IO_SQRT_IN;
}

const BUSY: u16 = 1 << 15;

fn wait(control: Reg<u16>) {
    while control.read() & BUSY != 0 {}
}

fn divide(mode: u16, write_numerator: impl FnOnce(), denominator: i64) -> (i64, i64) {
    let _guard = IrqGuard::new();
    DIV_CONTROL.write(mode);
    wait(DIV_CONTROL);
    write_numerator();
    // The upper half has to be right as well, or a denominator of 0 is not recognized.
    DIV_DENOMINATOR.write(denominator);
    wait(DIV_CONTROL);
    (DIV_QUOTIENT.read(), DIV_REMAINDER.read())
}

/// Divides and returns the quotient and the remainder.
///
/// Dividing by 0 returns 1 or -1, with the opposite sign of the numerator, and the numerator as the
/// remainder.
#[doc(alias("div32", "mod32"))]
pub fn div_rem_32(numerator: i32, denominator: i32) -> (i32, i32) {
    let write = || DIV_NUMERATOR_LOW.write(numerator);
    let (quotient, remainder) = divide(0, write, denominator.into());
    (quotient as i32, remainder as i32)
}

/// Like [`div_rem_32`], for a larger numerator. The quotient is cut off to 32 bits.
#[doc(alias("div64", "mod64"))]
pub fn div_rem_64(numerator: i64, denominator: i32) -> (i32, i32) {
    let (quotient, remainder) = divide(1, || DIV_NUMERATOR.write(numerator), denominator.into());
    (quotient as i32, remainder as i32)
}

/// Like [`div_rem_32`], with 64 bits everywhere.
#[doc(alias = "DIV_64_64")]
pub fn div_rem_long(numerator: i64, denominator: i64) -> (i64, i64) {
    divide(2, || DIV_NUMERATOR.write(numerator), denominator)
}

fn root(mode: u16, write_value: impl FnOnce()) -> u32 {
    let _guard = IrqGuard::new();
    SQRT_CONTROL.write(mode);
    wait(SQRT_CONTROL);
    write_value();
    wait(SQRT_CONTROL);
    SQRT_RESULT.read()
}

/// Square root, rounded down.
#[doc(alias = "sqrt32")]
pub fn sqrt_32(value: u32) -> u32 {
    root(0, || SQRT_VALUE_LOW.write(value))
}

/// Square root, rounded down.
#[doc(alias = "sqrt64")]
pub fn sqrt_64(value: u64) -> u32 {
    root(1, || SQRT_VALUE.write(value))
}

/// The hardware unit, for the functions that calculate with fixed-point numbers.
///
/// Its `div_fx` and `sqrt_fx` divide and take the root of such numbers.
#[doc(alias("divf32", "sqrtf32"))]
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Hardware;

impl MathUnit for Hardware {
    fn div_rem_64(&mut self, num: i64, den: i32) -> (i32, i32) {
        div_rem_64(num, den)
    }

    fn sqrt_u64(&mut self, value: u64) -> u32 {
        sqrt_64(value)
    }
}
