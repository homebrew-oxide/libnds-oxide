// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Division, square roots and vectors.

use crate::fixed::Fx32;

#[doc(alias = "GLvector")]
pub type Vec3 = [Fx32; 3];

/// Something that divides and calculates square roots: [`Software`], or the hardware of the ARM9.
///
/// Dividing by 0 does not fail. The quotient is then 1 for negative numerators and -1 for others,
/// and the remainder is the numerator.
pub trait MathUnit {
    /// Quotient and remainder, cut to 32 bits.
    fn div_rem_64(&mut self, num: i64, den: i32) -> (i32, i32);

    fn sqrt_u64(&mut self, value: u64) -> u32;

    #[inline]
    fn div_fx(&mut self, num: Fx32, den: Fx32) -> Fx32 {
        Fx32::from_raw(self.div_rem_64(i64::from(num.raw()) << 12, den.raw()).0)
    }

    #[inline]
    fn sqrt_fx(&mut self, value: Fx32) -> Fx32 {
        Fx32::from_raw(self.sqrt_u64((i64::from(value.raw()) << 12) as u64) as i32)
    }

    /// Scales a vector to length 1.
    #[doc(alias = "normalizef32")]
    fn normalize(&mut self, v: Vec3) -> Vec3 {
        let length = self.sqrt_fx(dot(&v, &v));
        v.map(|x| self.div_fx(x, length))
    }
}

/// Calculates like the hardware on any processor.
#[derive(Clone, Copy, Default, Debug)]
pub struct Software;

impl MathUnit for Software {
    fn div_rem_64(&mut self, num: i64, den: i32) -> (i32, i32) {
        if den == 0 {
            return (if num < 0 { 1 } else { -1 }, num as i32);
        }
        let den = i64::from(den);
        (num.wrapping_div(den) as i32, num.wrapping_rem(den) as i32)
    }

    fn sqrt_u64(&mut self, value: u64) -> u32 {
        value.isqrt() as u32
    }
}

#[doc(alias = "dotf32")]
pub fn dot(a: &Vec3, b: &Vec3) -> Fx32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[doc(alias = "crossf32")]
pub fn cross(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[1] * b[2] - b[1] * a[2], a[2] * b[0] - b[2] * a[0], a[0] * b[1] - b[0] * a[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec(v: [f32; 3]) -> Vec3 {
        v.map(Fx32::from_f32)
    }

    #[test]
    fn divides_like_the_hardware() {
        assert_eq!(Software.div_rem_64(-7, 2), (-3, -1));
        assert_eq!(Software.div_rem_64(5, 0), (-1, 5));
        assert_eq!(Software.div_rem_64(-5, 0), (1, -5));
        assert_eq!(Software.div_fx(Fx32::ONE, Fx32::from_int(3)).raw(), 1365);
        assert_eq!(Software.sqrt_fx(Fx32::from_int(2)).raw(), 5792);
    }

    #[test]
    fn calculates_with_vectors() {
        let (x, y) = (vec([1.0, 0.0, 0.0]), vec([0.0, 1.0, 0.0]));
        assert_eq!(cross(&x, &y), vec([0.0, 0.0, 1.0]));
        assert_eq!(dot(&vec([1.0, 2.0, 3.0]), &vec([4.0, -5.0, 0.5])), Fx32::from_f32(-4.5));
        assert_eq!(Software.normalize(vec([0.0, -3.0, 4.0])).map(Fx32::raw), [0, -2457, 3276]);
    }
}
