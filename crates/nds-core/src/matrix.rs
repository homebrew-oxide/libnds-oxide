// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Matrices, in the order in which the geometry engine takes their elements.

use crate::{
    fixed::Fx32,
    math::{MathUnit, Vec3, cross, dot},
    trig::Angle,
};

const O: Fx32 = Fx32::ZERO;
const I: Fx32 = Fx32::ONE;

/// Rows of the result of multiplying a row vector.
#[doc(alias = "m4x4")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mat4x4(pub [Fx32; 16]);

/// [`Mat4x4`] whose last column is that of the identity.
#[doc(alias = "m4x3")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mat4x3(pub [Fx32; 12]);

#[doc(alias = "m3x3")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mat3x3(pub [Fx32; 9]);

/// Planes that bound what is visible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bounds {
    pub left: Fx32,
    pub right: Fx32,
    pub bottom: Fx32,
    pub top: Fx32,
    pub near: Fx32,
    pub far: Fx32,
}

impl Bounds {
    pub fn from_f32(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> Self {
        let [left, right, bottom, top, near, far] =
            [left, right, bottom, top, near, far].map(Fx32::from_f32);
        Self { left, right, bottom, top, near, far }
    }
}

impl Mat4x4 {
    pub const IDENTITY: Self = Self([I, O, O, O, O, I, O, O, O, O, I, O, O, O, O, I]);

    /// Projection without perspective.
    #[doc(alias = "glOrthof32")]
    pub fn ortho(unit: &mut impl MathUnit, b: &Bounds) -> Self {
        let (width, height, depth) = (b.right - b.left, b.top - b.bottom, b.far - b.near);
        let two = Fx32::from_int(2);
        let x = unit.div_fx(two, width);
        let y = unit.div_fx(two, height);
        let z = unit.div_fx(-two, depth);
        let dx = -unit.div_fx(b.right + b.left, width);
        let dy = -unit.div_fx(b.top + b.bottom, height);
        let dz = -unit.div_fx(b.far + b.near, depth);
        Self([x, O, O, O, O, y, O, O, O, O, z, O, dx, dy, dz, I])
    }

    /// Projection with perspective, where the side planes meet the near plane at the bounds.
    #[doc(alias = "glFrustumf32")]
    pub fn frustum(unit: &mut impl MathUnit, b: &Bounds) -> Self {
        let (width, height, depth) = (b.right - b.left, b.top - b.bottom, b.far - b.near);
        let x = unit.div_fx(b.near + b.near, width);
        let y = unit.div_fx(b.near + b.near, height);
        let zx = unit.div_fx(b.right + b.left, width);
        let zy = unit.div_fx(b.top + b.bottom, height);
        let zz = -unit.div_fx(b.far + b.near, depth);
        let product = b.far * b.near;
        let dz = -unit.div_fx(product + product, depth);
        Self([x, O, O, O, O, y, O, O, zx, zy, zz, -I, O, O, dz, O])
    }

    /// Projection with perspective, from the vertical field of view and the ratio of width to
    /// height.
    #[doc(alias = "gluPerspectivef32")]
    pub fn perspective(
        unit: &mut impl MathUnit,
        fov_y: Angle,
        aspect: Fx32,
        near: Fx32,
        far: Fx32,
    ) -> Self {
        let top = near * Angle::from_raw(i32::from(fov_y.raw()) >> 1).tan();
        let bottom = -top;
        let (left, right) = (bottom * aspect, top * aspect);
        Self::frustum(unit, &Bounds { left, right, bottom, top, near, far })
    }

    /// Restricts a projection to `width` times `height` pixels around a position on the screen.
    /// Multiply this before the projection. `viewport` is the left, bottom, width and height of
    /// the view.
    ///
    /// # Panics
    ///
    /// Panics if the width or height is 0.
    #[doc(alias = "gluPickMatrix")]
    pub fn pick(x: i32, y: i32, width: i32, height: i32, viewport: [i32; 4]) -> Self {
        let ratio = |a: i32, b: i32| Fx32::from_raw((a << 12) / b);
        let [vx, vy, vw, vh] = viewport;
        let (sx, sy) = (ratio(vw, width), ratio(vh, height));
        let dx = ratio(vw + ((vx - x) << 1), width);
        let dy = ratio(vh + ((vy - y) << 1), height);
        Self([sx, O, O, O, O, sy, O, O, O, O, I, O, dx, dy, O, I])
    }
}

impl Mat4x3 {
    pub const IDENTITY: Self = Self([I, O, O, O, I, O, O, O, I, O, O, O]);

    /// Moves the camera to `eye` and turns it to `target`.
    #[doc(alias = "gluLookAtf32")]
    pub fn look_at(unit: &mut impl MathUnit, eye: Vec3, target: Vec3, up: Vec3) -> Self {
        let back = unit.normalize([eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]]);
        let side = unit.normalize(cross(&up, &back));
        let up = cross(&back, &side);
        let [dx, dy, dz] = [&side, &up, &back].map(|axis| -dot(&eye, axis));
        Self([
            side[0], up[0], back[0], side[1], up[1], back[1], side[2], up[2], back[2], dx, dy, dz,
        ])
    }
}

impl Mat3x3 {
    pub const IDENTITY: Self = Self([I, O, O, O, I, O, O, O, I]);

    pub fn rotate_x(angle: Angle) -> Self {
        let (s, c) = (angle.sin(), angle.cos());
        Self([I, O, O, O, c, s, O, -s, c])
    }

    pub fn rotate_y(angle: Angle) -> Self {
        let (s, c) = (angle.sin(), angle.cos());
        Self([c, O, -s, O, I, O, s, O, c])
    }

    pub fn rotate_z(angle: Angle) -> Self {
        let (s, c) = (angle.sin(), angle.cos());
        Self([c, s, O, -s, c, O, O, O, I])
    }

    /// Rotation around any axis.
    pub fn rotate(unit: &mut impl MathUnit, angle: Angle, axis: Vec3) -> Self {
        let (s, c) = (angle.sin(), angle.cos());
        let rest = I - c;
        let [x, y, z] = unit.normalize(axis);
        // The order of the products decides how they are rounded.
        Self([
            c + rest * (x * x),
            rest * (x * y) + z * s,
            rest * x * z - y * s,
            rest * x * y - z * s,
            c + rest * y * y,
            rest * y * z + x * s,
            rest * x * z + y * s,
            rest * y * z - x * s,
            c + rest * z * z,
        ])
    }
}

#[cfg(test)]
mod tests;
