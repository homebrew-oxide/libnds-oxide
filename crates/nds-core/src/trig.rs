// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Jason Rogers (dovoto)
//! Trigonometry with tables.

use crate::fixed::Fx32;
use core::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// Entries of the tables for a quarter of a circle.
const QUARTER: usize = 128;
/// Bits of an angle between two entries.
const STEP_BITS: u32 = 6;
const STEP: i32 = 1 << STEP_BITS;
/// Close to the tangent of 89 63/64 degrees, in 16.16.
const MAX_TAN: i32 = 400 << 16;

/// Sine and cosine of a quarter circle in steps, from their Taylor series around 0.
const fn sin_cos(index: usize) -> (f64, f64) {
    let x = index as f64 * core::f64::consts::FRAC_PI_2 / QUARTER as f64;
    let (mut sin, mut cos) = (0.0, 0.0);
    let (mut term, mut n) = (1.0, 0);
    while n < 32 {
        match n % 4 {
            0 => cos += term,
            1 => sin += term,
            2 => cos -= term,
            _ => sin -= term,
        }
        n += 1;
        term *= x / n as f64;
    }
    (sin, cos)
}

/// First quarter of the sine wave in 1.15.
pub static SIN_LUT: [u16; QUARTER + 1] = {
    let mut table = [1 << 15; QUARTER + 1];
    let mut i = 0;
    while i < QUARTER {
        table[i] = (sin_cos(i).0 * 32768.0) as u16;
        i += 1;
    }
    table
};

/// Tangent up to a quarter circle in 16.16.
pub static TAN_LUT: [i32; QUARTER + 1] = {
    let mut table = [MAX_TAN; QUARTER + 1];
    let mut i = 0;
    while i < QUARTER {
        let (sin, cos) = sin_cos(i);
        // Upstream's table holds a value slightly below 1 for the eighth of a circle.
        table[i] = (sin / cos * 65536.0 - 1e-6) as i32;
        i += 1;
    }
    table
};

/// Angle in units of 1/32768 of a circle.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
#[repr(transparent)]
pub struct Angle(i16);

impl Angle {
    /// Units of a whole circle.
    #[doc(alias = "DEGREES_IN_CIRCLE")]
    pub const CIRCLE: i32 = 1 << 15;
    pub const ZERO: Self = Self(0);
    pub const QUARTER: Self = Self((Self::CIRCLE / 4) as i16);

    /// Bits above the 16th are lost, which are whole circles.
    pub const fn from_raw(raw: i32) -> Self {
        Self(raw as i16)
    }

    pub const fn raw(self) -> i16 {
        self.0
    }

    #[doc(alias = "degreesToAngle")]
    pub const fn from_degrees(degrees: i32) -> Self {
        Self((degrees * Self::CIRCLE / 360) as i16)
    }

    pub const fn from_degrees_f32(degrees: f32) -> Self {
        Self((degrees as f64 * Self::CIRCLE as f64 / 360.0) as i32 as i16)
    }

    #[doc(alias = "angleToDegrees")]
    pub const fn to_degrees(self) -> i32 {
        self.0 as i32 * 360 / Self::CIRCLE
    }

    /// The same angle between 0 and a whole circle.
    const fn positive(self) -> i32 {
        let raw = self.0 as i32;
        if raw < 0 { raw + Self::CIRCLE } else { raw }
    }

    /// Sine in 20.12, interpolated between the values of the table.
    #[doc(alias = "sinLerp")]
    pub fn sin(self) -> Fx32 {
        let angle = self.positive();
        let (prev, next) = (sin_entry(angle), sin_entry(angle + STEP));
        Fx32::from_raw((prev + (((next - prev) * (angle & (STEP - 1))) >> STEP_BITS)) >> 3)
    }

    #[doc(alias = "cosLerp")]
    pub fn cos(self) -> Fx32 {
        (self + Self::QUARTER).sin()
    }

    /// Tangent in 20.12, at most 400.
    #[doc(alias = "tanLerp")]
    pub fn tan(self) -> Fx32 {
        let angle = self.positive();
        let index = angle >> STEP_BITS & 511;
        let prev = if index == 128 || index == 384 { -MAX_TAN } else { tan_entry(angle) };
        let next = tan_entry(angle + STEP);
        Fx32::from_raw((prev + (((next - prev) * (angle & (STEP - 1))) >> STEP_BITS)) >> 4)
    }

    /// Angle whose sine is `value`, rounded to steps of 1/512 of a circle. Values beyond 1 count
    /// as 1.
    #[doc(alias = "asinLerp")]
    pub fn asin(value: Fx32) -> Self {
        let value = value.raw() as i16;
        let magnitude = u32::from(value.unsigned_abs()) << 3 & 0xffff;
        let angle = if magnitude < STEP as u32 {
            0
        } else if magnitude > u32::from(SIN_LUT[QUARTER]) {
            i32::from(Self::QUARTER.0)
        } else {
            let index = SIN_LUT.partition_point(|entry| u32::from(*entry) <= magnitude) - 1;
            (index as i32) << STEP_BITS
        };
        Self::from_raw(if value < 0 { -angle } else { angle })
    }

    #[doc(alias = "acosLerp")]
    pub fn acos(value: Fx32) -> Self {
        Self::QUARTER - Self::asin(value)
    }
}

fn sin_entry(angle: i32) -> i32 {
    let index = (angle >> STEP_BITS & 511) as usize;
    let entry = index % QUARTER;
    match index / QUARTER {
        0 => i32::from(SIN_LUT[entry]),
        1 => i32::from(SIN_LUT[QUARTER - entry]),
        2 => -i32::from(SIN_LUT[entry]),
        _ => -i32::from(SIN_LUT[QUARTER - entry]),
    }
}

fn tan_entry(angle: i32) -> i32 {
    let index = (angle >> STEP_BITS & 255) as usize;
    if index <= QUARTER { TAN_LUT[index] } else { -TAN_LUT[2 * QUARTER - index] }
}

impl Add for Angle {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0.wrapping_add(other.0))
    }
}

impl Sub for Angle {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0.wrapping_sub(other.0))
    }
}

impl Neg for Angle {
    type Output = Self;
    fn neg(self) -> Self {
        Self(self.0.wrapping_neg())
    }
}

impl AddAssign for Angle {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl SubAssign for Angle {
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}

#[cfg(test)]
mod tests;
