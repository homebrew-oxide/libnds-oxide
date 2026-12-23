// SPDX-License-Identifier: Zlib

use super::*;
use crate::{gx::Command, test_util::fnv, texture::TextureTable};
use alloc::vec::Vec;

/// Lists the parameters of commands, and the whole position of each vertex.
#[derive(Default)]
struct Log {
    values: Vec<i32>,
    z: i32,
    bound: Option<TextureId>,
}

impl Geometry for Log {
    fn command(&mut self, command: Command, params: &[u32]) {
        if params.is_empty() {
            self.values.push(command as i32);
        }
        self.values.extend(params.iter().map(|&param| param as i32));
        match command {
            Command::Vertex16 => self.z = params[1] as i32,
            Command::VertexXy => self.values.push(self.z),
            _ => {}
        }
    }
}

impl Target for Log {
    fn bind_texture(&mut self, texture: Option<TextureId>) {
        if self.bound != texture {
            self.values.push(texture.map_or(0, |id| i32::from(id.number())));
            self.bound = texture;
        }
    }

    fn set_features(&mut self, _: Features, _: Features) {}
}

#[test]
fn draws_like_upstream() {
    let mut table = TextureTable::new([], [0, 0]);
    let mut texture = || table.create().unwrap();
    let a = Image { width: 33, height: 17, u: 5, v: 9, texture: texture() };
    let b = Image { width: 16, height: 16, u: 48, v: 32, texture: texture() };
    let fx = Fx32::from_raw;
    let angle = Angle::from_raw;
    let triangle = [(1, 2), (30, 40), (5, 60)];

    let mut log = Log::default();
    let mut canvas = Canvas::new(&mut log);
    canvas.pixel(3, 4, Color(0x1234));
    canvas.line(-5, 6, 300, -70, Color(0x7c1f));
    canvas.frame(10, 20, 100, 50, Color(0x3e0));
    canvas.fill_box(1, 2, 3, 4, Color(0x8001));
    canvas.fill_box_gradient(5, 6, 70, 80, [1, 2, 3, 4].map(Color));
    canvas.triangle(triangle, Color(0x1f));
    canvas.fill_triangle(triangle, Color(0x1f));
    canvas.fill_triangle_gradient(triangle, [7, 8, 9].map(Color));
    for flip in [Flip::empty(), Flip::VERTICAL, Flip::HORIZONTAL, Flip::all()] {
        canvas.sprite(20, -30, flip, &a);
        canvas.sprite_scaled(7, 8, (fx(6000), fx(6000)), flip, &b);
        canvas.sprite_scaled(7, 8, (fx(-6000), fx(300)), flip, &a);
        canvas.sprite_rotated(100, 90, angle(5000), flip, &a);
        canvas.sprite_rotated_scaled(100, 90, angle(-9000), (fx(2048), fx(2048)), flip, &b);
        canvas.sprite_rotated_scaled(1, 9, angle(12345), (fx(2048), fx(8000)), flip, &a);
        canvas.sprite_on_quad([(1, 2), (3, 40), (50, 60), (70, 8)], (3, -4), flip, &b);
    }
    canvas.sprite_stretched(10, 20, 90, &a);
    canvas.sprite_stretched(10, 20, 90, &b);
    drop(canvas);
    assert_eq!(fnv(log.values), 0x6a85_4c86);
}

#[test]
fn allows_commands_between_the_shapes() {
    let mut log = Log::default();
    let mut canvas = Canvas::new(&mut log);
    canvas.target().values.clear();
    let format = PolyFormat::alpha(15) | PolyFormat::CULL_NONE | PolyFormat::id(3);
    canvas.target().poly_format(format);
    canvas.pixel(3, 4, Color(0x1234));
    drop(canvas);
    assert_eq!((log.values[0], log.values[1]), (format.bits() as i32, 0x1234));
}

#[test]
fn divides_textures_into_images() {
    let mut table = TextureTable::new([], [0, 0]);
    let texture = table.create().unwrap();
    let image = |u, v, width, height| Image { width, height, u, v, texture };
    let tiles: Vec<_> = Image::tiles(texture, (16, 8), (40, 16)).collect();
    assert_eq!(tiles, [(0, 0), (16, 0), (0, 8), (16, 8)].map(|(u, v)| image(u, v, 16, 8)));
    let images: Vec<_> = Image::from_table(texture, &[[1, 2, 3, 4], [5, 6, 7, 8]]).collect();
    assert_eq!(images, [image(1, 2, 3, 4), image(5, 6, 7, 8)]);
}
