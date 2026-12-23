// SPDX-License-Identifier: Zlib
//! Rotates a triangle with the 3D engine.

#![no_std]
#![no_main]

use nds::{
    calico::{pm, thread},
    gl::{Features, FlushMode, Geometry, Gl, MatrixMode, PolyFormat, Primitive, TextureBanks},
    math::Hardware,
    trig::Angle,
    video::{DisplayControl, Engine, VideoMode},
};

nds::entry!(main);

fn main() {
    Engine::Main.set_mode(VideoMode::Mode0With3d, DisplayControl::BG0);

    let mut gl = Gl::new(TextureBanks::default());
    gl.enable(Features::ANTIALIAS);
    // Antialiasing needs a background with its own polygon ID.
    gl.set_clear_polygon_id(63);
    gl.viewport(0, 0, 255, 191);
    gl.matrix_mode(MatrixMode::Projection);
    gl.load_identity();
    gl.perspective(&mut Hardware, Angle::from_degrees(70), 256.0 / 192.0, 0.1, 10.0);
    gl.matrix_mode(MatrixMode::ModelView);

    let mut degrees = 0;
    while pm::main_loop() {
        gl.push_matrix();
        gl.translate_f32(0.0, 0.0, -2.0);
        gl.rotate_y(Angle::from_degrees(degrees));
        gl.poly_format(PolyFormat::alpha(31) | PolyFormat::CULL_NONE);

        gl.begin(Primitive::Triangles);
        gl.color_rgb8(255, 0, 0);
        gl.vertex_f32(-1.0, -1.0, 0.0);
        gl.color_rgb8(0, 255, 0);
        gl.vertex_f32(1.0, -1.0, 0.0);
        gl.color_rgb8(0, 0, 255);
        gl.vertex_f32(0.0, 1.0, 0.0);
        gl.end();
        gl.pop_matrix(1);

        gl.flush(FlushMode::empty());
        thread::wait_vblank();
        degrees = (degrees + 2) % 360;
    }
}
