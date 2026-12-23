// SPDX-License-Identifier: Zlib

use super::*;

#[derive(Default)]
struct Log(Vec<(Command, Vec<u32>)>);

impl Geometry for Log {
    fn command(&mut self, command: Command, params: &[u32]) {
        assert_eq!(params.len(), command.params());
        self.0.push((command, params.to_vec()));
    }
}

fn log(draw: impl FnOnce(&mut Log)) -> Vec<(Command, Vec<u32>)> {
    let mut log = Log::default();
    draw(&mut log);
    log.0
}

// Expected parameters come from upstream's functions.

#[test]
fn packs_parameters_like_upstream() {
    let calls = log(|gx| {
        gx.vertex_f32(-1.5, 2.25, -0.125);
        gx.normal_f32(1.0, -0.5, 0.3);
        gx.color_f32(1.0, 0.5, 0.1);
        gx.viewport(10, 20, 255, 191);
    });
    let expected = [
        (Command::Vertex16, vec![604_039_168, -512_i32 as u16 as u32]),
        (Command::Normal, vec![161_219_071]),
        (Command::Color, vec![3583]),
        (Command::Viewport, vec![-1_073_802_230_i32 as u32]),
    ];
    assert_eq!(calls, expected);
}

#[test]
fn sets_up_lights() {
    let color = Color::rgb(31, 0, 5);
    let calls =
        log(|gx| gx.light(2, color, V10::from_f32(-0.6), V10::from_f32(1.0), V10::from_f32(0.25)));
    let expected = [
        (Command::LightVector, vec![-2_012_741_939_i32 as u32]),
        (Command::LightColor, vec![-2_147_478_497_i32 as u32]),
    ];
    assert_eq!(calls, expected);
}

#[test]
fn fills_the_shininess_table() {
    let calls = log(|gx| gx.linear_shininess());
    assert_eq!(calls[0].1[0], 100_925_952);
    assert_eq!(calls[0].1[31], -16_975_112_i32 as u32);
}

#[test]
fn remembers_the_other_material_color() {
    let mut colors = MaterialColors::new();
    let calls = log(|gx| {
        colors.set(gx, Material::Diffuse, Color(0x1111));
        colors.set(gx, Material::Ambient, Color(0x2222));
        colors.set(gx, Material::Specular, Color(0x3333));
        colors.set(gx, Material::Emission, Color(0x4444));
        colors.set(gx, Material::AmbientAndDiffuse, Color(0x5555));
    });
    let pairs: Vec<_> = calls.chunks(2).map(|pair| (pair[0].1[0], pair[1].1[0])).collect();
    let expected = [
        (0x0000_1111, 0),
        (0x2222_1111, 0),
        (0x2222_1111, 0x0000_3333),
        (0x2222_1111, 0x4444_3333),
        (0x5555_5555, 0x4444_3333),
    ];
    assert_eq!(pairs, expected);
}

#[test]
fn records_packed_lists() {
    let mut list = DisplayList::new();
    assert!(list.as_words().is_empty());
    list.push_matrix();
    list.begin(Primitive::Quads);
    list.vertex(V16::ONE, V16::ZERO, V16::ONE);
    list.end();
    list.pop_matrix(1);
    let first =
        Command::pack([Command::PushMatrix, Command::Begin, Command::Vertex16, Command::End]);
    assert_eq!(list.as_words(), [6, first, 1, 0x1000, 0x1000, 0x12, 1]);
    list.clear();
    assert!(list.is_empty());
}
