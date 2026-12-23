// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2010 Relminator, http://rel.phatcode.net
//! Lines, boxes and sprites in screen coordinates, drawn by the geometry engine.
//!
//! What is drawn later covers what was drawn before.

use crate::{
    color::Color,
    fixed::{Fx32, T16, V16},
    gx::{Features, Geometry, MatrixMode, PolyFormat, Primitive},
    math::Software,
    matrix::{Bounds, Mat4x4},
    texture::TextureId,
    trig::Angle,
};
use bitflags::bitflags;

bitflags! {
    #[doc(alias = "GL_FLIP_MODE")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct Flip: u8 {
        #[doc(alias = "GL_FLIP_V")]
        const VERTICAL = 1 << 1;
        #[doc(alias = "GL_FLIP_H")]
        const HORIZONTAL = 1 << 2;
    }
}

/// Part of a texture.
#[doc(alias = "glImage")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    pub u: i32,
    pub v: i32,
    pub texture: TextureId,
}

impl Image {
    /// Images from the table of positions and sizes that Texture Packer writes. The program loads
    /// the texture itself.
    #[doc(alias = "glLoadSpriteSet")]
    pub fn from_table(
        texture: TextureId,
        table: &[[u32; 4]],
    ) -> impl ExactSizeIterator<Item = Self> + '_ {
        table.iter().map(move |&[u, v, width, height]| Self {
            width: width as i32,
            height: height as i32,
            u: u as i32,
            v: v as i32,
            texture,
        })
    }

    /// Images of a texture that is divided into tiles of the same size, row by row. The program
    /// loads the texture itself.
    ///
    /// # Panics
    ///
    /// Panics if the width or height of a tile is 0.
    #[doc(alias = "glLoadTileSet")]
    pub fn tiles(
        texture: TextureId,
        (tile_width, tile_height): (i32, i32),
        (width, height): (i32, i32),
    ) -> impl Iterator<Item = Self> {
        let columns = width / tile_width;
        (0..height / tile_height).flat_map(move |y| {
            (0..columns).map(move |x| Self {
                width: tile_width,
                height: tile_height,
                u: x * tile_width,
                v: y * tile_height,
                texture,
            })
        })
    }
}

/// What a [`Canvas`] needs besides commands.
pub trait Target: Geometry {
    #[doc(alias = "glSetActiveTexture")]
    fn bind_texture(&mut self, texture: Option<TextureId>);

    fn set_features(&mut self, enable: Features, disable: Features);
}

/// Draws in screen coordinates until it is dropped.
pub struct Canvas<'a, T: Target> {
    target: &'a mut T,
    depth: i16,
}

/// How a sprite is placed.
struct Placement {
    x: i32,
    y: i32,
    scale: Option<(Fx32, Fx32)>,
    angle: Option<Angle>,
}

impl<'a, T: Target> Canvas<'a, T> {
    /// Saves the matrices and switches to screen coordinates.
    #[doc(alias = "glBegin2D")]
    pub fn new(target: &'a mut T) -> Self {
        for mode in [MatrixMode::Projection, MatrixMode::ModelView] {
            target.matrix_mode(mode);
            target.push_matrix();
        }
        target.set_features(
            Features::BLEND | Features::TEXTURE_2D,
            Features::ANTIALIAS | Features::OUTLINE,
        );
        target.color(Color::WHITE);
        target.poly_format(PolyFormat::alpha(31) | PolyFormat::CULL_NONE);

        target.matrix_mode(MatrixMode::Projection);
        target.load_identity();
        // Coordinates are raw values, because the screen would not fit otherwise.
        let bounds = Bounds {
            left: Fx32::ZERO,
            right: Fx32::from_raw(256),
            bottom: Fx32::from_raw(192),
            top: Fx32::ZERO,
            near: -Fx32::ONE,
            far: Fx32::ONE,
        };
        target.mult_matrix_4x4(&Mat4x4::ortho(&mut Software, &bounds));
        for mode in [MatrixMode::Texture, MatrixMode::ModelView] {
            target.matrix_mode(mode);
            target.load_identity();
        }
        Self { target, depth: 0 }
    }

    /// The geometry commands, for example to change the [`PolyFormat`] or the
    /// [matrix](Geometry::translate) of what follows. The canvas does not undo such changes, but
    /// it restores the matrices when it is dropped.
    pub const fn target(&mut self) -> &mut T {
        self.target
    }

    /// Sends the points of one draw call. The hardware keeps the depth of the first one.
    fn vertex(&mut self, index: usize, (x, y): (i32, i32)) {
        if index == 0 {
            self.target.vertex(raw(x), raw(y), V16::from_raw(self.depth));
        } else {
            self.target.vertex_xy(raw(x), raw(y));
        }
    }

    /// Draws polygons without a texture.
    fn shape(
        &mut self,
        primitive: Primitive,
        color: Color,
        points: impl IntoIterator<Item = (i32, i32)>,
    ) {
        self.target.bind_texture(None);
        self.target.color(color);
        self.target.begin(primitive);
        for (i, point) in points.into_iter().enumerate() {
            self.vertex(i, point);
        }
        self.finish_shape();
    }

    fn finish_shape(&mut self) {
        self.target.end();
        self.target.color(Color::WHITE);
        self.depth = self.depth.wrapping_add(1);
    }

    /// Draws triangles that are so thin that only their edges are visible.
    fn lines(&mut self, color: Color, lines: &[[(i32, i32); 2]]) {
        self.shape(Primitive::Triangles, color, lines.iter().flat_map(|&[a, b]| [a, b, b]));
    }

    #[doc(alias = "glPutPixel")]
    pub fn pixel(&mut self, x: i32, y: i32, color: Color) {
        self.lines(color, &[[(x, y), (x, y)]]);
    }

    #[doc(alias = "glLine")]
    pub fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: Color) {
        self.lines(color, &[[(x1, y1), (x2 + 1, y2 + 1)]]);
    }

    /// Draws the outline of a box.
    #[doc(alias = "glBox")]
    pub fn frame(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: Color) {
        let (x2, y2) = (x2 + 1, y2 + 1);
        // Without the additional pixel, the lower right corner would be missing.
        self.lines(
            color,
            &[
                [(x1, y1), (x2, y1)],
                [(x2, y1), (x2, y2)],
                [(x2 + 1, y2), (x1, y2)],
                [(x1, y2), (x1, y1)],
            ],
        );
    }

    #[doc(alias = "glBoxFilled")]
    pub fn fill_box(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: Color) {
        self.shape(Primitive::Quads, color, rect(x1, y1, x2 + 1, y2 + 1));
    }

    /// Fills a box with colors for its corners: top left, bottom left, bottom right and top
    /// right.
    #[doc(alias = "glBoxFilledGradient")]
    pub fn fill_box_gradient(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, colors: [Color; 4]) {
        self.gradient(Primitive::Quads, rect(x1, y1, x2 + 1, y2 + 1), colors);
    }

    fn gradient<const N: usize>(
        &mut self,
        primitive: Primitive,
        points: [(i32, i32); N],
        colors: [Color; N],
    ) {
        self.target.bind_texture(None);
        self.target.begin(primitive);
        for (i, (point, color)) in points.into_iter().zip(colors).enumerate() {
            self.target.color(color);
            self.vertex(i, point);
        }
        self.finish_shape();
    }

    /// Draws the outline of a triangle.
    #[doc(alias = "glTriangle")]
    pub fn triangle(&mut self, [a, b, c]: [(i32, i32); 3], color: Color) {
        self.lines(color, &[[a, b], [b, c], [c, a]]);
    }

    #[doc(alias = "glTriangleFilled")]
    pub fn fill_triangle(&mut self, points: [(i32, i32); 3], color: Color) {
        self.shape(Primitive::Triangles, color, points);
    }

    #[doc(alias = "glTriangleFilledGradient")]
    pub fn fill_triangle_gradient(&mut self, points: [(i32, i32); 3], colors: [Color; 3]) {
        self.gradient(Primitive::Triangles, points, colors);
    }

    /// Draws a quad with texture coordinates from left to right and top to bottom.
    fn textured_quad(&mut self, quad: [(i32, i32); 4], [u1, u2]: [i32; 2], [v1, v2]: [i32; 2]) {
        self.target.begin(Primitive::Quads);
        let texels = [(u1, v1), (u1, v2), (u2, v2), (u2, v1)];
        for (i, ((u, v), point)) in texels.into_iter().zip(quad).enumerate() {
            let texel = |v: i32| T16::from_raw((v << 4) as i16);
            self.target.tex_coord(texel(u), texel(v));
            self.vertex(i, point);
        }
        self.target.end();
    }

    #[doc(alias = "glSprite")]
    pub fn sprite(&mut self, x: i32, y: i32, flip: Flip, image: &Image) {
        self.target.bind_texture(Some(image.texture));
        let quad = rect(x, y, x + image.width, y + image.height);
        self.textured_quad(
            quad,
            span(image.u, image.width, image.width, flip.contains(Flip::HORIZONTAL)),
            span(image.v, image.height, image.height, flip.contains(Flip::VERTICAL)),
        );
        self.depth = self.depth.wrapping_add(1);
    }

    /// Draws a sprite whose top left corner is at the position.
    #[doc(alias("glSpriteScale", "glSpriteScaleXY"))]
    pub fn sprite_scaled(
        &mut self,
        x: i32,
        y: i32,
        scale: (Fx32, Fx32),
        flip: Flip,
        image: &Image,
    ) {
        let quad = rect(0, 0, image.width, image.height);
        self.placed(Placement { x, y, scale: Some(scale), angle: None }, quad, flip, image);
    }

    /// Draws a sprite whose center is at the position.
    #[doc(alias = "glSpriteRotate")]
    pub fn sprite_rotated(&mut self, x: i32, y: i32, angle: Angle, flip: Flip, image: &Image) {
        let quad = centered(image);
        self.placed(Placement { x, y, scale: None, angle: Some(angle) }, quad, flip, image);
    }

    /// Draws a sprite whose center is at the position. It is turned first and scaled then.
    #[doc(alias("glSpriteRotateScale", "glSpriteRotateScaleXY"))]
    pub fn sprite_rotated_scaled(
        &mut self,
        x: i32,
        y: i32,
        angle: Angle,
        scale: (Fx32, Fx32),
        flip: Flip,
        image: &Image,
    ) {
        let placement = Placement { x, y, scale: Some(scale), angle: Some(angle) };
        self.placed(placement, centered(image), flip, image);
    }

    fn placed(&mut self, placement: Placement, quad: [(i32, i32); 4], flip: Flip, image: &Image) {
        self.target.bind_texture(Some(image.texture));
        self.target.push_matrix();
        let Placement { x, y, scale, angle } = placement;
        self.target.translate([Fx32::from_raw(x), Fx32::from_raw(y), Fx32::ZERO]);
        if let Some((x, y)) = scale {
            self.target.scale([x, y, Fx32::ONE]);
        }
        if let Some(angle) = angle {
            self.target.rotate_z(angle);
        }
        let (u, v) = spans(image, flip);
        self.textured_quad(quad, u, v);
        self.target.pop_matrix(1);
        self.depth = self.depth.wrapping_add(1);
    }

    /// Draws a sprite with its middle column stretched to a width.
    #[doc(alias = "glSpriteStretchHorizontal")]
    pub fn sprite_stretched(&mut self, x: i32, y: i32, width: i32, image: &Image) {
        self.target.bind_texture(Some(image.texture));
        let (x2, y2) = (x + width, y + image.height);
        let side = image.width / 2 - 1;
        let (left, right) = (x + side, x2 - side - 1);
        let (u1, u2) = (image.u, image.u + image.width);
        let v = [image.v, image.v + image.height];
        self.textured_quad(rect(x, y, left, y2), [u1, u1 + side], v);
        self.textured_quad(rect(left, y, right, y2), [u1 + side, u1 + side], v);
        self.textured_quad(rect(right, y, x2, y2), [u1 + side, u2], v);
        self.depth = self.depth.wrapping_add(1);
    }

    /// Draws a sprite between any corners: top left, bottom left, bottom right and top right.
    /// `offset` moves the image on the texture.
    #[doc(alias = "glSpriteOnQuad")]
    pub fn sprite_on_quad(
        &mut self,
        corners: [(i32, i32); 4],
        offset: (i32, i32),
        flip: Flip,
        image: &Image,
    ) {
        self.target.bind_texture(Some(image.texture));
        let (u, v) = spans(image, flip);
        self.textured_quad(corners, u.map(|u| u + offset.0), v.map(|v| v + offset.1));
        self.depth = self.depth.wrapping_add(1);
    }
}

impl<T: Target> Drop for Canvas<'_, T> {
    #[doc(alias = "glEnd2D")]
    fn drop(&mut self) {
        for mode in [MatrixMode::Projection, MatrixMode::ModelView] {
            self.target.matrix_mode(mode);
            self.target.pop_matrix(1);
        }
    }
}

fn raw(v: i32) -> V16 {
    V16::from_raw(v as i16)
}

fn rect(x1: i32, y1: i32, x2: i32, y2: i32) -> [(i32, i32); 4] {
    [(x1, y1), (x1, y2), (x2, y2), (x2, y1)]
}

/// Quad around the origin. Odd sizes are rounded up.
fn centered(image: &Image) -> [(i32, i32); 4] {
    let x = (image.width + (image.width & 1)) / 2;
    let y = (image.height + (image.height & 1)) / 2;
    rect(-x, -y, x, y)
}

/// First and last texel. `end` is the last one of an image that is not flipped.
fn span(start: i32, len: i32, end: i32, flip: bool) -> [i32; 2] {
    if flip { [start + len - 1, start] } else { [start, start + end] }
}

/// Texels of an image that is not drawn in its original size. The last ones are the edges then.
fn spans(image: &Image, flip: Flip) -> ([i32; 2], [i32; 2]) {
    (
        span(image.u, image.width, image.width - 1, flip.contains(Flip::HORIZONTAL)),
        span(image.v, image.height, image.height - 1, flip.contains(Flip::VERTICAL)),
    )
}

#[cfg(test)]
mod tests;
