// SPDX-License-Identifier: Zlib

use super::*;
use crate::math::Software;

fn fx(v: f32) -> Fx32 {
    Fx32::from_f32(v)
}

fn raw<const N: usize>(m: [Fx32; N]) -> [i32; N] {
    m.map(Fx32::raw)
}

// Expected values come from upstream's functions.

#[test]
fn projections_match_upstream() {
    let bounds = |near| Bounds::from_f32(-1.5, 2.0, -1.0, 3.0, near, 100.0);
    assert_eq!(
        raw(Mat4x4::ortho(&mut Software, &bounds(0.1)).0),
        [2340, 0, 0, 0, 0, 2048, 0, 0, 0, 0, -82, 0, -585, -2048, -4104, 4096]
    );
    assert_eq!(
        raw(Mat4x4::frustum(&mut Software, &bounds(0.5)).0),
        [1170, 0, 0, 0, 0, 1024, 0, 0, 585, 2048, -4137, -4096, 0, 0, -4116, 0]
    );
    let fov = Angle::from_degrees_f32(70.0);
    assert_eq!(
        raw(Mat4x4::perspective(&mut Software, fov, fx(256.0 / 192.0), fx(0.1), fx(40.0)).0),
        [4391, 0, 0, 0, 0, 5857, 0, 0, -5, 0, -4116, -4096, 0, 0, -820, 0]
    );
    assert_eq!(
        raw(Mat4x4::pick(100, -20, 4, 3, [0, 0, 255, 191]).0),
        [261120, 0, 0, 0, 0, 260778, 0, 0, 0, 0, 4096, 0, 56320, 315392, 0, 4096]
    );
}

#[test]
fn look_at_matches_upstream() {
    let eye = [fx(1.0), fx(2.5), fx(-3.0)];
    let target = [fx(0.25), fx(0.0), fx(1.0)];
    let up = [fx(0.0), fx(1.0), fx(0.1)];
    assert_eq!(
        raw(Mat4x3::look_at(&mut Software, eye, target, up).0),
        [-4033, -314, 643, 70, 3489, 2143, -712, 2121, -3430, 1722, -2045, -16290]
    );
}

#[test]
fn rotations_match_upstream() {
    let axis = [fx(1.0), fx(-2.0), fx(0.5)];
    assert_eq!(
        raw(Mat3x3::rotate(&mut Software, Angle::from_raw(5000), axis).0),
        [2684, 66, 3091, -1394, 3681, 1130, -2761, -1794, 2435]
    );
    assert_eq!(
        raw(Mat3x3::rotate_x(Angle::from_raw(-3000)).0),
        [4096, 0, 0, 0, 3436, -2229, 0, 2229, 3436]
    );
    assert_eq!(
        raw(Mat3x3::rotate_y(Angle::from_raw(9000)).0),
        [-633, 0, -4046, 0, 4096, 0, 4046, 0, -633]
    );
    assert_eq!(
        raw(Mat3x3::rotate_z(Angle::from_raw(20000)).0),
        [-3151, -2618, 0, 2618, -3151, 0, 0, 0, 4096]
    );
}
