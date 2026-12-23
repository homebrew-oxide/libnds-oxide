// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Jason Rogers (dovoto), Michael Noland (joat)
//! Fixed-point numbers in the formats of the hardware.

use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

macro_rules! fixed {
    ($(
        $(#[$meta:meta])*
        $name:ident($raw:ty), $bits:literal;
        $(#[$from_int:meta])* from, $(#[$to_int:meta])* |$value:ident| $integer:expr;
    )*) => {
        $(
            $(#[$meta])*
            #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
            #[repr(transparent)]
            pub struct $name($raw);

            impl $name {
                pub const FRACTION_BITS: u32 = $bits;
                pub const ZERO: Self = Self(0);
                pub const ONE: Self = Self(1 << $bits);

                pub const fn from_raw(raw: $raw) -> Self {
                    Self(raw)
                }

                pub const fn raw(self) -> $raw {
                    self.0
                }

                /// Bits that do not fit are lost.
                $(#[$from_int])*
                pub const fn from_int(value: i32) -> Self {
                    Self((value << $bits) as $raw)
                }

                /// The integer part.
                $(#[$to_int])*
                pub const fn to_int(self) -> i32 {
                    let $value = self.0 as i32;
                    $integer
                }

                pub const fn to_f32(self) -> f32 {
                    self.0 as f32 / (1 << $bits) as f32
                }
            }

            impl Add for $name {
                type Output = Self;
                #[inline]
                fn add(self, other: Self) -> Self {
                    Self(self.0.wrapping_add(other.0))
                }
            }

            impl Sub for $name {
                type Output = Self;
                #[inline]
                fn sub(self, other: Self) -> Self {
                    Self(self.0.wrapping_sub(other.0))
                }
            }

            impl AddAssign for $name {
                #[inline]
                fn add_assign(&mut self, other: Self) {
                    *self = *self + other;
                }
            }

            impl SubAssign for $name {
                #[inline]
                fn sub_assign(&mut self, other: Self) {
                    *self = *self - other;
                }
            }
        )*
    };
}

fixed! {
    /// 20.12, what matrices are made of. Upstream calls this format `f32`.
    Fx32(i32), 12; #[doc(alias = "inttof32")] from, #[doc(alias = "f32toint")] |v| v / (1 << 12);
    /// 24.8, for the position and scale of backgrounds and sprites.
    Fx8(i32), 8; from, |v| v >> 8;
    /// 4.12, for the coordinates of vertices.
    #[doc(alias = "v16")]
    V16(i16), 12; #[doc(alias = "inttov16")] from, #[doc(alias = "v16toint")] |v| v >> 12;
    /// 12.4, for texture coordinates in texels.
    #[doc(alias = "t16")]
    T16(i16), 4; #[doc(alias = "inttot16")] from, #[doc(alias = "t16toint")] |v| v >> 4;
    /// 12.3, for depths.
    #[doc(alias = "fixed12d3")]
    Depth(u16), 3; #[doc(alias = "intto12d3")] from, |v| v >> 3;
    /// 1.9, for the components of normals and light directions.
    #[doc(alias = "v10")]
    V10(i16), 9; #[doc(alias = "inttov10")] from, #[doc(alias = "v10toint")] |v| v >> 9;
}

impl Fx8 {
    pub const fn from_f32(value: f32) -> Self {
        Self((value * 256.0) as i32)
    }
}

impl Fx32 {
    #[doc(alias = "floattof32")]
    pub const fn from_f32(value: f32) -> Self {
        Self((value * 4096.0) as i32)
    }

    /// Texture coordinate, without the bits that do not fit.
    #[doc(alias = "f32tot16")]
    pub const fn to_t16(self) -> T16 {
        T16((self.0 >> 8) as i16)
    }

    #[doc(alias = "f32tov16")]
    pub const fn to_v16(self) -> V16 {
        V16(self.0 as i16)
    }

    #[doc(alias = "f32tov10")]
    pub const fn to_v10(self) -> V10 {
        V10((self.0 >> 3) as i16)
    }
}

impl V16 {
    #[doc(alias = "floattov16")]
    pub const fn from_f32(value: f32) -> Self {
        Self((value * 4096.0) as i32 as i16)
    }
}

impl T16 {
    #[doc(alias = "floattot16")]
    pub const fn from_f32(value: f32) -> Self {
        Self((value * 16.0) as i32 as i16)
    }
}

impl Depth {
    #[doc(alias = "floatto12d3")]
    pub const fn from_f32(value: f32) -> Self {
        Self((value * 8.0) as i32 as u16)
    }

    /// The farthest depth.
    #[doc(alias = "GL_MAX_DEPTH")]
    pub const MAX: Self = Self(0x7fff);
}

impl V10 {
    /// The largest value, which stands for 1.
    pub const MAX: Self = Self(0x1ff);

    /// Values close to 1 become [`Self::MAX`], because 1 itself does not fit.
    #[doc(alias = "floattov10")]
    pub const fn from_f32(value: f32) -> Self {
        if value >= 0.998 { Self::MAX } else { Self((value * 512.0) as i32 as i16) }
    }
}

impl From<V16> for Fx32 {
    fn from(value: V16) -> Self {
        Self(value.0.into())
    }
}

impl Neg for Fx32 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self(self.0.wrapping_neg())
    }
}

/// Rounds towards negative infinity.
impl Mul for Fx32 {
    type Output = Self;
    #[doc(alias = "mulf32")]
    #[inline]
    fn mul(self, other: Self) -> Self {
        Self(((i64::from(self.0) * i64::from(other.0)) >> 12) as i32)
    }
}

/// Divides in software. `nds::math` has a faster division for the ARM9.
impl Div for Fx32 {
    type Output = Self;
    /// # Panics
    ///
    /// Panics if `other` is 0.
    fn div(self, other: Self) -> Self {
        Self(((i64::from(self.0) << 12) / i64::from(other.0)) as i32)
    }
}

/// The integer part of a number with `bits` fractional bits.
#[doc(alias = "fixedToInt")]
pub const fn fixed_to_int(value: i32, bits: u32) -> i32 {
    value >> bits
}

#[doc(alias = "intToFixed")]
pub const fn int_to_fixed(value: i32, bits: u32) -> i32 {
    value << bits
}

#[doc(alias = "floatToFixed")]
pub const fn float_to_fixed(value: f32, bits: u32) -> i32 {
    (value * (1 << bits) as f32) as i32
}

#[doc(alias = "fixedToFloat")]
pub const fn fixed_to_float(value: i32, bits: u32) -> f32 {
    value as f32 / (1 << bits) as f32
}

/// Clears the fractional bits.
#[doc(alias = "floorFixed")]
pub const fn floor_fixed(value: i32, bits: u32) -> i32 {
    value & !((1 << bits) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts() {
        assert_eq!(Fx32::from_f32(-1.5).raw(), -0x1800);
        assert_eq!(Fx32::from_raw(-0x1800).to_f32(), -1.5);
        assert_eq!(Fx32::from_f32(3.75).to_t16(), T16::from_f32(3.75));
        assert_eq!(Fx32::from_f32(0.5).to_v10().raw(), 0x100);
        assert_eq!(V10::from_f32(1.0), V10::MAX);
        assert_eq!(V10::from_f32(0.998), V10::MAX);
        assert_eq!(V10::from_f32(0.997_999_9).raw(), 510);
        assert_eq!(V10::from_f32(-1.0).raw(), -0x200);
        assert_eq!(Depth::from_f32(2.5).raw(), 20);
        assert_eq!(V16::from_int(-3).to_int(), -3);
        assert_eq!((V16::from_f32(-0.5).to_int(), Fx32::from_f32(-0.5).to_int()), (-1, 0));
        assert_eq!(floor_fixed(-0x1801, 12), -0x2000);
    }

    #[test]
    fn calculates() {
        let (a, b) = (Fx32::from_f32(-2.25), Fx32::from_f32(1.5));
        assert_eq!((a * b).to_f32(), -3.375);
        assert_eq!((a / b).to_f32(), -1.5);
        assert_eq!((Fx32::from_raw(-1) * Fx32::from_raw(1)).raw(), -1);
        assert_eq!((-a - b + a).to_f32(), -1.5);
    }
}
