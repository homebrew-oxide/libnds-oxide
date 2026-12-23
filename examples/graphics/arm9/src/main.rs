// SPDX-License-Identifier: Zlib
//! Turns a square with a texture on the upper screen. The lower screen shows stripes made of tiles,
//! a sprite, and the results of the checks.

#![no_std]
#![no_main]

extern crate alloc;

mod checks;

use alloc::vec::Vec;
use nds::{
    background::{Background, BgFormat, TextSize, TileEntry},
    calico::{pm, thread},
    color::Color,
    console::{self, Console, DebugDevice},
    fixed::{Fx8, T16},
    gl::{
        Features, FlushMode, Geometry, Gl, MatrixMode, PolyFormat, Primitive, TextureBanks,
        TextureFormat, TextureParams, TextureSize,
    },
    math::Hardware,
    println,
    sprite::{
        Attributes, Sprite, SpriteFormat, SpriteMapping, SpriteMode, SpriteSize, SpriteTransform,
        Sprites,
    },
    trig::Angle,
    video::{DisplayControl, Engine, VideoMode},
    vram::{Banks, Memory, SubBackground, SubSprites},
};

nds::entry!(main);

const SPRITE: Attributes = Attributes::new(&Sprite {
    x: 96,
    y: 112,
    priority: 0,
    palette: 15,
    size: SpriteSize::S32x32,
    format: SpriteFormat::Bitmap,
    graphics: 0,
    mode: SpriteMode::Normal,
    transform: SpriteTransform::Affine { matrix: 0, double_size: true },
    mosaic: false,
});

fn main() {
    let banks = Banks::take().unwrap();
    let background = banks.c.sub_background().leak();
    console::select(Some(Console::demo(background)));
    console::set_debug_device(DebugDevice::Emulator);
    println!("\x1b[33mlibnds-oxide graphics\x1b[39m\n");

    let mut stripes = stripes(background);
    let mut sprites = sprite(banks.d.sub_sprites().leak());
    let mut gl = scene(TextureBanks { a: Some(banks.a), ..Default::default() });
    checks::run();

    let mut frame = 0;
    while pm::main_loop() {
        draw_square(&mut gl, Angle::from_degrees(frame * 2 % 360));
        stripes.placement.scroll.0 = Fx8::from_int(frame % 8);
        sprites.table.rotate_scale(0, Angle::from_degrees(frame % 360), (Fx8::ONE, Fx8::ONE));

        thread::wait_vblank();
        stripes.update();
        sprites.update();
        frame += 1;
    }
}

/// Fills the lower half of the screen with a tile.
fn stripes(memory: Memory<'static, SubBackground>) -> Background<'static, SubBackground> {
    let background = Background::new(memory, 1, BgFormat::Text4bpp(TextSize::S256x256), 20, 1);
    background.set_priority(3);

    let palette = Engine::Sub.background_palette();
    palette[1].set(Color::rgb(4, 6, 14).0);
    palette[2].set(Color::rgb(8, 12, 24).0);

    let (empty, tile) = background.tiles()[..32].split_at(16);
    for cell in empty {
        cell.set(0);
    }
    for (row, line) in tile.chunks(2).enumerate() {
        let pixels = (0..8).fold(0_u32, |pixels, x| {
            let color = if (x + row) % 8 < 4 { 1 } else { 2 };
            pixels | color << (4 * x)
        });
        line[0].set(pixels as u16);
        line[1].set((pixels >> 16) as u16);
    }
    for (index, cell) in background.map().iter().enumerate() {
        cell.set(TileEntry::new((index / 32 >= 12).into()).0);
    }
    background
}

/// Loads a disc with a hole and shows it.
fn sprite(memory: Memory<'static, SubSprites>) -> Sprites<'static, SubSprites> {
    let mut sprites = Sprites::new(memory, SpriteMapping::LinearBitmap128, false);
    let range = sprites.allocator.allocate(SpriteSize::S32x32, SpriteFormat::Bitmap).unwrap();
    let index = sprites.mapping().index(range.start);
    for (i, cell) in sprites.graphics(range).unwrap().iter().enumerate() {
        let (x, y) = (i as i32 % 32 - 16, i as i32 / 32 - 16);
        let visible = (36..256).contains(&(x * x + y * y));
        let color = if x < 0 { Color::rgb(31, 20, 0) } else { Color::rgb(31, 4, 8) };
        cell.set(if visible { color.opaque().0 } else { 0 });
    }
    sprites.table.set(0, SPRITE);
    sprites.table.update(0, |sprite| {
        sprite.set_graphics(SpriteSize::S32x32, SpriteFormat::Bitmap, index);
    });
    sprites
}

/// Sets up the camera and a texture.
fn scene(banks: TextureBanks) -> Gl {
    Engine::Main.set_mode(VideoMode::Mode0With3d, DisplayControl::BG0);
    let mut gl = Gl::new(banks);
    gl.enable(Features::ANTIALIAS | Features::TEXTURE_2D);
    // Antialiasing needs a background with its own polygon ID.
    gl.set_clear_polygon_id(63);
    gl.viewport(0, 0, 255, 191);
    gl.matrix_mode(MatrixMode::Projection);
    gl.load_identity();
    gl.perspective(&mut Hardware, Angle::from_degrees(70), 256.0 / 192.0, 0.1, 10.0);
    gl.matrix_mode(MatrixMode::ModelView);

    let texels: Vec<u8> = (0..64 * 64)
        .flat_map(|i| {
            let (x, y) = (i % 64, i / 64);
            let blue = if (x / 8 + y / 8) % 2 == 0 { 31 } else { 6 };
            Color::rgb(x as u8 / 2, y as u8 / 2, blue).0.to_le_bytes()
        })
        .collect();
    let texture = gl.create_texture();
    gl.bind_texture(texture);
    let (size, params) = (TextureSize::S64, TextureParams::TEXGEN_TEXCOORD);
    gl.set_image(TextureFormat::Rgb, size, size, params, Some(&texels)).unwrap();
    gl
}

fn draw_square(gl: &mut Gl, angle: Angle) {
    gl.push_matrix();
    gl.translate_f32(0.0, 0.0, -2.5);
    gl.rotate_y(angle);
    gl.poly_format(PolyFormat::alpha(31) | PolyFormat::CULL_NONE);
    gl.color_rgb8(255, 255, 255);
    gl.begin(Primitive::Quads);
    for (x, y, u, v) in
        [(-1.0, 1.0, 0, 0), (-1.0, -1.0, 0, 64), (1.0, -1.0, 64, 64), (1.0, 1.0, 64, 0)]
    {
        gl.tex_coord(T16::from_int(u), T16::from_int(v));
        gl.vertex_f32(x, y, 0.0);
    }
    gl.end();
    gl.pop_matrix(1);
    gl.flush(FlushMode::empty());
}
