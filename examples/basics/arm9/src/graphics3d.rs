// SPDX-License-Identifier: Zlib
//! The 3D engine: matrices, tests, textures, effects and drawing in screen coordinates.

use crate::{
    check,
    graphics2d::{BLUE, Frame, GREEN, GREY, PURPLE, RED, YELLOW, near},
    memory::Banks,
};
use alloc::{vec, vec::Vec};
use nds::{
    color::Color,
    fixed::{Fx32, T16, V10, V16},
    gl::{
        DisplayList, Features, FlushMode, Geometry, Gl, Material, MatrixMode, PolyFormat,
        Primitive, TextureBanks, TextureFormat, TextureId, TextureParams, TextureSize, gl2d,
    },
    matrix::Mat3x3,
    trig::Angle,
    video::{CaptureScreen, DisplayControl, Engine, VideoMode},
    vram::{BankD, SmallSlot},
};

const SOLID: PolyFormat = PolyFormat::alpha(31).union(PolyFormat::CULL_NONE);

pub fn run(banks: Banks) {
    let Banks { a, b, d, e, f, .. } = banks;
    let mut gl = Gl::new(TextureBanks {
        a: Some(a),
        b: Some(b),
        e: Some(e),
        f: Some((f, SmallSlot::Slot4)),
        ..Default::default()
    });
    Engine::Main.set_mode(VideoMode::Mode0With3d, DisplayControl::BG0);
    gl.viewport(0, 0, 255, 191);

    matrices(&mut gl);
    tests(&mut gl);
    drawing(&mut gl, &d);
    textures(&mut gl, &d);
    effects(&mut gl, &d);
    let banks = gl.into_banks();
    canvas(banks, &d);
}

fn raw(values: &[Fx32]) -> impl Iterator<Item = i32> {
    values.iter().map(|value| value.raw())
}

fn matrices(gl: &mut Gl) {
    const ONE: i32 = 1 << 12;
    let translated = [ONE, 0, 0, 0, 0, ONE, 0, 0, 0, 0, ONE, 0, ONE, 2 * ONE, 3 * ONE, ONE];
    let identity = [ONE, 0, 0, 0, 0, ONE, 0, 0, 0, 0, ONE, 0, 0, 0, 0, ONE];

    gl.matrix_mode(MatrixMode::ModelView);
    gl.load_identity();
    gl.translate_f32(1.0, 2.0, 3.0);
    check("translation", raw(&gl.clip_matrix().0).eq(translated));
    gl.push_matrix();
    gl.scale_f32(2.0, 2.0, 2.0);
    let scaled = gl.clip_matrix().0[0].raw() == 2 * ONE;
    gl.pop_matrix(1);
    check("matrix stack", scaled && raw(&gl.clip_matrix().0).eq(translated));
    gl.store_matrix(5);
    gl.load_identity();
    let cleared = raw(&gl.clip_matrix().0).eq(identity);
    gl.restore_matrix(5);
    check("stored matrix", cleared && raw(&gl.clip_matrix().0).eq(translated));
    let position = gl.position_matrix();
    check("position matrix", raw(&position.0).eq(translated));
    gl.matrix_mode(MatrixMode::Projection);
    gl.load_identity();
    gl.scale_f32(2.0, 1.0, 1.0);
    let projection = gl.projection_matrix();
    check("projection matrix", projection.0[0].raw() == 2 * ONE && projection.0[12].raw() == 0);

    gl.matrix_mode(MatrixMode::Projection);
    gl.load_identity();
    gl.matrix_mode(MatrixMode::ModelView);
    gl.load_identity();
    gl.rotate_z(Angle::from_degrees(90));
    let vector = gl.vector_matrix();
    check("vector matrix", vector == Mat3x3::rotate_z(Angle::from_degrees(90)));
    gl.reset_matrix_stack();
    check("matrix reset", raw(&gl.clip_matrix().0).eq(identity));
}

fn v16(values: [f32; 3]) -> [V16; 3] {
    values.map(V16::from_f32)
}

fn tests(gl: &mut Gl) {
    gl.matrix_mode(MatrixMode::ModelView);
    gl.load_identity();
    check("box test inside", gl.box_test(v16([-0.5, -0.5, -0.5]), v16([1.0, 1.0, 1.0])));
    check("box test outside", !gl.box_test(v16([2.0, 2.0, -0.5]), v16([1.0, 1.0, 1.0])));
    gl.translate_f32(0.5, -0.25, 0.125);
    let [x, y, z] = v16([0.25, 0.5, 0.0]);
    let result = gl.position_test(x, y, z);
    check("position test", raw(&result).eq([3072, 1024, 512, 4096]));
    gl.load_identity();
}

/// Draws one frame and captures it.
fn frame<'a>(gl: &mut Gl, d: &'a BankD, draw: impl FnOnce(&mut Gl)) -> Frame<'a> {
    draw(gl);
    gl.flush(FlushMode::empty());
    nds::calico::thread::wait_vblank();
    Frame::capture(d)
}

/// A rectangle that covers a part of the screen, with identity matrices.
fn rectangle(gl: &mut Gl, [left, top, right, bottom]: [i32; 4], z: f32) {
    let x = |pixel: i32| V16::from_raw((pixel * 32 - 4096) as i16);
    // 192 rows share a height of 2.
    let y = |pixel: i32| V16::from_raw((4096 - pixel * 8192 / 192) as i16);
    let z = V16::from_f32(z);
    gl.begin(Primitive::Quads);
    for (column, row) in [(left, top), (left, bottom), (right, bottom), (right, top)] {
        gl.vertex(x(column), y(row), z);
    }
    gl.end();
}

fn plain(gl: &mut Gl, color: Color, area: [i32; 4], z: f32) {
    gl.bind_texture(None);
    gl.poly_format(SOLID);
    gl.color(color);
    rectangle(gl, area, z);
}

fn drawing(gl: &mut Gl, d: &BankD) {
    gl.set_clear_color(GREY, 31);
    let shot = frame(gl, d, |gl| {
        plain(gl, RED, [64, 48, 192, 144], 0.0);
        gl.wait();
    });
    check("quad", shot.shows(&[(128, 96, RED), (66, 50, RED), (189, 141, RED), (32, 96, GREY)]));
    let only = frame(gl, d, |gl| plain(gl, GREEN, [64, 48, 192, 144], 0.0));
    check("quad again", only.pixel(128, 96) == GREEN);

    // What is nearer hides the rest, whatever is drawn first.
    let shot = frame(gl, d, |gl| {
        plain(gl, BLUE, [32, 32, 160, 160], -0.5);
        plain(gl, YELLOW, [96, 32, 224, 160], 0.5);
    });
    check("depth", shot.shows(&[(64, 96, BLUE), (128, 96, BLUE), (200, 96, YELLOW)]));

    plain(gl, RED, [0, 0, 64, 64], 0.0);
    plain(gl, RED, [0, 64, 64, 128], 0.0);
    gl.wait();
    let counts = (gl.polygon_count(), gl.vertex_count());
    check("polygon and vertex counts", counts == (2, 8));
    gl.flush(FlushMode::empty());

    let shot = frame(gl, d, |gl| {
        // The lower left quarter.
        gl.viewport(0, 0, 127, 95);
        plain(gl, PURPLE, [0, 0, 256, 192], 0.0);
        gl.viewport(0, 0, 255, 191);
    });
    check("viewport", shot.shows(&[(64, 140, PURPLE), (64, 50, GREY), (190, 140, GREY)]));

    let mut list = DisplayList::new();
    list.begin(Primitive::Quads);
    for (x, y) in [(-0.5, 0.5), (-0.5, -0.5), (0.5, -0.5), (0.5, 0.5)] {
        list.color(YELLOW);
        list.vertex_f32(x, y, 0.0);
    }
    list.end();
    let shot = frame(gl, d, |gl| {
        gl.poly_format(SOLID);
        gl.call_list(&list);
    });
    check("display list", shot.shows(&[(128, 96, YELLOW), (30, 96, GREY)]));

    // Longer than the queue of the geometry engine.
    list.clear();
    list.begin(Primitive::Quads);
    for i in 0..500 {
        list.color(if i == 499 { GREEN } else { RED });
        for (x, y) in [(-0.5, 0.5), (-0.5, -0.5), (0.5, -0.5), (0.5, 0.5)] {
            list.vertex_f32(x, y, -(i as f32) / 1000.0);
        }
    }
    list.end();
    gl.poly_format(SOLID);
    gl.call_list(&list);
    gl.wait();
    let counts = (gl.polygon_count(), gl.vertex_count());
    gl.flush(FlushMode::empty());
    nds::calico::thread::wait_vblank();
    let shot = Frame::capture(d);
    check("long display list", counts == (500, 2000) && shot.pixel(128, 96) == GREEN);

    let clear = frame(gl, d, |_| {});
    check("empty frame", clear.pixel(128, 96) == GREY);
    let shot = Frame::capture_with(d, CaptureScreen::Only3d);
    check("capture of the 3D picture", shot.pixel(5, 5) == GREY);

    gl.set_clear_color(GREY, 31);
    let shot = frame(gl, d, |gl| {
        gl.light(0, Color::WHITE, V10::ZERO, V10::ZERO, V10::from_f32(-1.0));
        gl.set_material(Material::Ambient, Color::BLACK);
        gl.set_material(Material::Diffuse, RED);
        gl.set_material(Material::Specular, Color::BLACK);
        gl.set_material(Material::Emission, Color::BLACK);
        gl.bind_texture(None);
        gl.poly_format(SOLID | PolyFormat::LIGHT0);
        // The polygon format applies from the next list on, and the normal takes the lights.
        gl.begin(Primitive::Quads);
        gl.normal_f32(0.0, 0.0, 1.0);
        rectangle(gl, [64, 48, 128, 144], 0.0);
        gl.begin(Primitive::Quads);
        gl.normal_f32(1.0, 0.0, 0.0);
        rectangle(gl, [128, 48, 192, 144], 0.0);
    });
    // The hardware loses a little on the way from the light to the pixel.
    let [r, g, b] = shot.pixel(96, 96).channels();
    check("light", r >= 29 && g == 0 && b == 0 && shot.pixel(160, 96) == Color::BLACK);
}

const COLORS: [Color; 4] = [RED, GREEN, BLUE, YELLOW];
/// Middle of each quarter of the screen.
const QUARTERS: [(usize, usize); 4] = [(64, 48), (192, 48), (64, 144), (192, 144)];

/// Which quarter of an 8 by 8 texture a texel belongs to.
fn quarter(texel: usize) -> usize {
    usize::from(texel / 8 >= 4) * 2 + usize::from(texel % 8 >= 4)
}

/// Data of an 8 by 8 texture with `bits` per texel.
fn packed(bits: usize, value: impl Fn(usize) -> u8) -> Vec<u8> {
    let mut data = vec![0; 64 * bits / 8];
    for texel in 0..64 {
        data[texel * bits / 8] |= value(texel) << (texel * bits % 8);
    }
    data
}

fn upload(
    gl: &mut Gl,
    format: TextureFormat,
    data: &[u8],
    palette: &[Color],
    params: TextureParams,
) -> TextureId {
    let texture = gl.create_texture().unwrap();
    gl.bind_texture(Some(texture));
    gl.set_image(format, TextureSize::S8, TextureSize::S8, params, Some(data)).unwrap();
    if !palette.is_empty() {
        gl.set_palette(palette).unwrap();
    }
    texture
}

/// Draws a texture on the whole screen.
fn show<'a>(gl: &mut Gl, d: &'a BankD, texture: TextureId) -> Frame<'a> {
    frame(gl, d, |gl| {
        gl.bind_texture(Some(texture));
        gl.poly_format(SOLID);
        gl.color(Color::WHITE);
        gl.begin(Primitive::Quads);
        for (x, y, u, v) in [(-1, 1, 0, 0), (-1, -1, 0, 8), (1, -1, 8, 8), (1, 1, 8, 0)] {
            gl.tex_coord(T16::from_int(u), T16::from_int(v));
            gl.vertex(V16::from_int(x), V16::from_int(y), V16::ZERO);
        }
        gl.end();
    })
}

fn quarters(shot: Frame, colors: [Color; 4]) -> bool {
    QUARTERS.iter().zip(colors).all(|(&(x, y), color)| near(shot.pixel(x, y), color))
}

fn textures(gl: &mut Gl, d: &BankD) {
    use TextureFormat as F;
    gl.enable(Features::TEXTURE_2D | Features::BLEND);
    let none = TextureParams::TEXGEN_OFF;

    let colors =
        |opaque: u16| (0..64).flat_map(move |t| (COLORS[quarter(t)].0 | opaque).to_le_bytes());
    // Without the opacity bit, the library sets it.
    let data: Vec<u8> = colors(0).collect();
    let texture = upload(gl, F::Rgb, &data, &[], none);
    check("RGB texture", quarters(show(gl, d, texture), COLORS));

    let mut data: Vec<u8> = colors(Color::OPAQUE).collect();
    // The upper left quarter is transparent.
    for texel in (0..64).filter(|&t| quarter(t) == 0) {
        data[2 * texel + 1] &= 0x7f;
    }
    let texture = upload(gl, F::Rgba, &data, &[], none);
    check("RGBA texture", quarters(show(gl, d, texture), [GREY, GREEN, BLUE, YELLOW]));

    // The palettes follow each other, so every alignment is needed once.
    let mut palettes = Vec::new();
    for (name, format, bits) in [
        ("4 color texture", F::Palette4, 2),
        ("16 color texture", F::Palette16, 4),
        ("256 color texture", F::Palette256, 8),
        ("4 color texture again", F::Palette4, 2),
    ] {
        let data = packed(bits, |t| quarter(t) as u8);
        let texture = upload(gl, format, &data, &COLORS, none);
        check(name, quarters(show(gl, d, texture), COLORS));
        palettes.push(texture);
    }
    check(
        "earlier palettes",
        palettes.iter().all(|&texture| quarters(show(gl, d, texture), COLORS)),
    );

    let data = packed(8, |t| 7 << 5 | quarter(t) as u8);
    let texture = upload(gl, F::A3I5, &data, &COLORS, none);
    check("A3I5 texture", quarters(show(gl, d, texture), COLORS));
    let data = packed(8, |t| 31 << 3 | quarter(t) as u8);
    let texture = upload(gl, F::A5I3, &data, &COLORS, none);
    check("A5I3 texture", quarters(show(gl, d, texture), COLORS));

    let data = packed(8, |t| quarter(t) as u8);
    let params = TextureParams::COLOR0_TRANSPARENT;
    let texture = upload(gl, F::Palette256, &data, &COLORS, params);
    check("transparent color 0", quarters(show(gl, d, texture), [GREY, GREEN, BLUE, YELLOW]));

    // 4 blocks of 4 by 4 texels, each with one of the 4 colors, then their settings.
    let mut data: Vec<u8> = (0..4_u8).flat_map(|block| [block * 0x55; 4]).collect();
    data.extend([0, 0x80].repeat(4));
    let texture = upload(gl, F::Compressed, &data, &COLORS, none);
    check("compressed texture", quarters(show(gl, d, texture), COLORS));

    let data = packed(8, |t| quarter(t) as u8);
    let texture = upload(gl, F::Palette256, &data, &COLORS, none);
    let updated = gl.update_palette(1, &[PURPLE]);
    let shot = show(gl, d, texture);
    check("palette update", updated && quarters(shot, [RED, PURPLE, BLUE, YELLOW]));
    let other = upload(gl, F::Palette256, &data, &[], none);
    gl.share_palette(texture);
    check("shared palette", quarters(show(gl, d, other), [RED, PURPLE, BLUE, YELLOW]));

    let before = gl.textures().image(texture).map(|image| image.data.start);
    gl.delete_texture(texture);
    let new = upload(gl, F::Palette256, &data, &COLORS, none);
    let after = gl.textures().image(new).map(|image| image.data.start);
    check("reused texture memory", before == after && quarters(show(gl, d, new), COLORS));

    let shot = frame(gl, d, |gl| {
        gl.bind_texture(Some(new));
        gl.poly_format(SOLID);
        gl.color(Color::WHITE);
        gl.begin(Primitive::Quads);
        for (x, y, u, v) in
            [(-1, 1, 0.0, 0.0), (-1, -1, 0.0, 1.0), (1, -1, 1.0, 1.0), (1, 1, 1.0, 0.0)]
        {
            gl.tex_coord_scaled(Fx32::from_f32(u), Fx32::from_f32(v));
            gl.vertex(V16::from_int(x), V16::from_int(y), V16::ZERO);
        }
        gl.end();
    });
    check("scaled texture coordinates", quarters(shot, COLORS));
    gl.reset_textures();
    gl.disable(Features::TEXTURE_2D);
}

fn effects(gl: &mut Gl, d: &BankD) {
    gl.enable(Features::BLEND);
    let shot = frame(gl, d, |gl| {
        plain(gl, BLUE, [32, 32, 224, 160], 0.0);
        gl.poly_format(PolyFormat::alpha(15) | PolyFormat::CULL_NONE | PolyFormat::id(1));
        gl.color(RED);
        rectangle(gl, [96, 64, 160, 128], -0.5);
    });
    check("translucent polygon", near(shot.pixel(128, 96), Color::rgb(15, 0, 15)));

    gl.enable(Features::ALPHA_TEST);
    gl.set_alpha_threshold(20);
    let shot = frame(gl, d, |gl| {
        gl.bind_texture(None);
        gl.poly_format(PolyFormat::alpha(15) | PolyFormat::CULL_NONE);
        gl.color(RED);
        rectangle(gl, [96, 64, 160, 128], 0.5);
    });
    check("alpha test", shot.pixel(128, 96) == GREY);
    gl.disable(Features::ALPHA_TEST);

    let mut table = [Color::BLACK; 32];
    table[31] = BLUE;
    table[8] = GREEN;
    gl.set_toon_table(&table);
    let toon = |gl: &mut Gl| {
        gl.bind_texture(None);
        gl.poly_format(SOLID | PolyFormat::TOON_HIGHLIGHT);
        gl.color(Color::rgb(31, 0, 0));
        rectangle(gl, [64, 48, 128, 144], 0.0);
        gl.color(Color::rgb(8, 31, 31));
        rectangle(gl, [128, 48, 192, 144], 0.0);
    };
    let shot = frame(gl, d, toon);
    check("toon shading", shot.shows(&[(96, 96, BLUE), (160, 96, GREEN)]));
    gl.set_toon_colors(0..=31, PURPLE);
    check("toon color range", frame(gl, d, toon).shows(&[(96, 96, PURPLE), (160, 96, PURPLE)]));

    gl.enable(Features::OUTLINE);
    gl.set_outline_color(0, GREEN);
    let shot = frame(gl, d, |gl| {
        gl.bind_texture(None);
        gl.poly_format(SOLID | PolyFormat::id(1));
        gl.color(RED);
        rectangle(gl, [64, 48, 192, 144], 0.0);
    });
    check("outline", shot.shows(&[(64, 96, GREEN), (128, 96, RED), (66, 96, RED)]));
    gl.disable(Features::OUTLINE);

    gl.enable(Features::FOG);
    gl.set_fog_color(GREEN, 31);
    gl.set_fog_shift(0);
    gl.set_fog_offset(0);
    for i in 0..32 {
        gl.set_fog_density(i, 127);
    }
    let shot = frame(gl, d, |gl| {
        gl.bind_texture(None);
        gl.color(RED);
        gl.poly_format(SOLID | PolyFormat::FOG);
        rectangle(gl, [32, 48, 128, 144], 0.0);
        gl.poly_format(SOLID);
        rectangle(gl, [128, 48, 224, 144], 0.0);
    });
    check("fog", near(shot.pixel(80, 96), GREEN) && shot.pixel(180, 96) == RED);
    gl.disable(Features::FOG);
}

/// Drawing in screen coordinates.
fn canvas(banks: TextureBanks, d: &BankD) {
    let mut gl = Gl::new_2d(banks);
    gl.disable(Features::ANTIALIAS);
    gl.set_clear_color(GREY, 31);
    let data = packed(8, |t| quarter(t) as u8);
    let texture =
        upload(&mut gl, TextureFormat::Palette256, &data, &COLORS, TextureParams::empty());
    let image = gl2d::Image { width: 8, height: 8, u: 0, v: 0, texture };
    let shot = frame(&mut gl, d, |gl| {
        let mut canvas = gl2d::Canvas::new(gl);
        canvas.fill_box(10, 10, 20, 20, RED);
        canvas.frame(30, 10, 50, 30, GREEN);
        canvas.line(60, 10, 80, 10, BLUE);
        canvas.pixel(90, 10, YELLOW);
        canvas.sprite(100, 100, gl2d::Flip::empty(), &image);
    });
    check(
        "2D box",
        shot.shows(&[(10, 10, RED), (20, 20, RED), (21, 10, GREY), (10, 21, GREY), (9, 9, GREY)]),
    );
    check(
        "2D frame",
        // The hardware draws the right and the lower side one pixel further out.
        shot.shows(&[
            (30, 10, GREEN),
            (30, 20, GREEN),
            (51, 20, GREEN),
            (40, 31, GREEN),
            (40, 20, GREY),
        ]),
    );
    check("2D line and pixel", shot.shows(&[(60, 10, BLUE), (80, 10, BLUE), (90, 10, YELLOW)]));
    check(
        "2D sprite",
        shot.shows(&[(100, 100, RED), (107, 100, GREEN), (100, 107, BLUE), (107, 107, YELLOW)]),
    );
}
