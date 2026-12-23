// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Commands of the geometry engine.
//!
//! [`Geometry`] turns drawing calls into commands. The hardware executes them at once, and a
//! [`DisplayList`] records them.

use crate::{
    color::Color,
    fixed::{Fx32, T16, V10, V16},
    math::{MathUnit, Vec3},
    matrix::{Bounds, Mat3x3, Mat4x3, Mat4x4},
    trig::Angle,
};
use alloc::vec::Vec;
use bitflags::bitflags;

/// Command of the geometry engine. The value is its number in a packed list.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Command {
    #[doc(alias = "FIFO_NOP")]
    Nop = 0x00,
    #[doc(alias = "MATRIX_CONTROL")]
    MatrixMode = 0x10,
    #[doc(alias = "MATRIX_PUSH")]
    PushMatrix = 0x11,
    #[doc(alias = "MATRIX_POP")]
    PopMatrix = 0x12,
    #[doc(alias = "MATRIX_STORE")]
    StoreMatrix = 0x13,
    #[doc(alias = "MATRIX_RESTORE")]
    RestoreMatrix = 0x14,
    #[doc(alias = "MATRIX_IDENTITY")]
    LoadIdentity = 0x15,
    #[doc(alias = "MATRIX_LOAD4x4")]
    LoadMatrix4x4 = 0x16,
    #[doc(alias = "MATRIX_LOAD4x3")]
    LoadMatrix4x3 = 0x17,
    #[doc(alias = "MATRIX_MULT4x4")]
    MultMatrix4x4 = 0x18,
    #[doc(alias = "MATRIX_MULT4x3")]
    MultMatrix4x3 = 0x19,
    #[doc(alias = "MATRIX_MULT3x3")]
    MultMatrix3x3 = 0x1a,
    #[doc(alias = "MATRIX_SCALE")]
    Scale = 0x1b,
    #[doc(alias = "MATRIX_TRANSLATE")]
    Translate = 0x1c,
    #[doc(alias("FIFO_COLOR", "GFX_COLOR"))]
    Color = 0x20,
    #[doc(alias("FIFO_NORMAL", "GFX_NORMAL"))]
    Normal = 0x21,
    #[doc(alias("FIFO_TEX_COORD", "GFX_TEX_COORD"))]
    TexCoord = 0x22,
    #[doc(alias("FIFO_VERTEX16", "GFX_VERTEX16"))]
    Vertex16 = 0x23,
    #[doc(alias("FIFO_VERTEX10", "GFX_VERTEX10"))]
    Vertex10 = 0x24,
    #[doc(alias("FIFO_VERTEX_XY", "GFX_VERTEX_XY"))]
    VertexXy = 0x25,
    #[doc(alias("FIFO_VERTEX_XZ", "GFX_VERTEX_XZ"))]
    VertexXz = 0x26,
    #[doc(alias("FIFO_VERTEX_YZ", "GFX_VERTEX_YZ"))]
    VertexYz = 0x27,
    #[doc(alias = "GFX_VERTEX_DIFF")]
    VertexDiff = 0x28,
    #[doc(alias("FIFO_POLY_FORMAT", "GFX_POLY_FORMAT"))]
    PolyFormat = 0x29,
    #[doc(alias("FIFO_TEX_FORMAT", "GFX_TEX_FORMAT"))]
    TexFormat = 0x2a,
    #[doc(alias("FIFO_PAL_FORMAT", "GFX_PAL_FORMAT"))]
    PalFormat = 0x2b,
    #[doc(alias("FIFO_DIFFUSE_AMBIENT", "GFX_DIFFUSE_AMBIENT"))]
    DiffuseAmbient = 0x30,
    #[doc(alias("FIFO_SPECULAR_EMISSION", "GFX_SPECULAR_EMISSION"))]
    SpecularEmission = 0x31,
    #[doc(alias("FIFO_LIGHT_VECTOR", "GFX_LIGHT_VECTOR"))]
    LightVector = 0x32,
    #[doc(alias("FIFO_LIGHT_COLOR", "GFX_LIGHT_COLOR"))]
    LightColor = 0x33,
    #[doc(alias("FIFO_SHININESS", "GFX_SHININESS"))]
    Shininess = 0x34,
    #[doc(alias("FIFO_BEGIN", "GFX_BEGIN"))]
    Begin = 0x40,
    #[doc(alias("FIFO_END", "GFX_END"))]
    End = 0x41,
    #[doc(alias("FIFO_FLUSH", "GFX_FLUSH"))]
    Flush = 0x50,
    #[doc(alias("FIFO_VIEWPORT", "GFX_VIEWPORT"))]
    Viewport = 0x60,
    #[doc(alias = "GFX_BOX_TEST")]
    BoxTest = 0x70,
    #[doc(alias = "GFX_POS_TEST")]
    PosTest = 0x71,
    #[doc(alias = "GFX_VEC_TEST")]
    VecTest = 0x72,
}

impl Command {
    /// Number of words that follow the command.
    pub const fn params(self) -> usize {
        match self {
            Self::Nop | Self::PushMatrix | Self::LoadIdentity | Self::End => 0,
            Self::LoadMatrix4x4 | Self::MultMatrix4x4 => 16,
            Self::LoadMatrix4x3 | Self::MultMatrix4x3 => 12,
            Self::MultMatrix3x3 => 9,
            Self::Scale | Self::Translate | Self::BoxTest => 3,
            Self::Vertex16 | Self::PosTest => 2,
            Self::Shininess => 32,
            _ => 1,
        }
    }

    /// Packs four commands into the word that precedes their parameters.
    #[doc(alias = "FIFO_COMMAND_PACK")]
    pub const fn pack(commands: [Self; 4]) -> u32 {
        let [a, b, c, d] = commands;
        u32::from_le_bytes([a as u8, b as u8, c as u8, d as u8])
    }
}

/// How vertices form polygons.
#[doc(alias = "GL_GLBEGIN_ENUM")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Primitive {
    #[doc(alias("GL_TRIANGLES", "GL_TRIANGLE"))]
    Triangles = 0,
    #[doc(alias("GL_QUADS", "GL_QUAD"))]
    Quads = 1,
    #[doc(alias = "GL_TRIANGLE_STRIP")]
    TriangleStrip = 2,
    #[doc(alias = "GL_QUAD_STRIP")]
    QuadStrip = 3,
}

/// Matrix that matrix commands change.
#[doc(alias = "GL_MATRIX_MODE_ENUM")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum MatrixMode {
    #[doc(alias = "GL_PROJECTION")]
    Projection = 0,
    /// The position matrix without the one for directions.
    #[doc(alias = "GL_POSITION")]
    Position = 1,
    /// The position matrix, and with it the matrix for normals and lights.
    #[doc(alias = "GL_MODELVIEW")]
    ModelView = 2,
    #[doc(alias = "GL_TEXTURE")]
    Texture = 3,
}

/// Part of the light that a material reflects.
#[doc(alias = "GL_MATERIALS_ENUM")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Material {
    #[doc(alias = "GL_AMBIENT")]
    Ambient = 0x01,
    #[doc(alias = "GL_DIFFUSE")]
    Diffuse = 0x02,
    #[doc(alias = "GL_AMBIENT_AND_DIFFUSE")]
    AmbientAndDiffuse = 0x03,
    /// Set the highest bit of the color to use the shininess table.
    #[doc(alias = "GL_SPECULAR")]
    Specular = 0x04,
    /// Has no color, so setting it has no effect.
    #[doc(alias = "GL_SHININESS")]
    Shininess = 0x08,
    #[doc(alias = "GL_EMISSION")]
    Emission = 0x10,
}

/// Format of a texture.
#[doc(alias = "GL_TEXTURE_TYPE_ENUM")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum TextureFormat {
    #[doc(alias = "GL_NOTEXTURE")]
    None = 0,
    /// 32 colors with 8 levels of transparency
    #[doc(alias = "GL_RGB32_A3")]
    A3I5 = 1,
    /// 4 colors
    #[doc(alias = "GL_RGB4")]
    Palette4 = 2,
    /// 16 colors
    #[doc(alias = "GL_RGB16")]
    Palette16 = 3,
    /// 256 colors
    #[doc(alias = "GL_RGB256")]
    Palette256 = 4,
    /// Blocks of 4 by 4 texels
    #[doc(alias = "GL_COMPRESSED")]
    Compressed = 5,
    /// 8 colors with 32 levels of transparency
    #[doc(alias = "GL_RGB8_A5")]
    A5I3 = 6,
    /// Colors with a bit for transparency
    #[doc(alias = "GL_RGBA")]
    Rgba = 7,
    /// Colors that become opaque when they are loaded
    #[doc(alias = "GL_RGB")]
    Rgb = 8,
}

impl TextureFormat {
    /// Format with a number that the hardware knows.
    pub(crate) const fn from_hardware(number: u32) -> Self {
        match number {
            1 => Self::A3I5,
            2 => Self::Palette4,
            3 => Self::Palette16,
            4 => Self::Palette256,
            5 => Self::Compressed,
            6 => Self::A5I3,
            7 => Self::Rgba,
            _ => Self::None,
        }
    }

    pub(crate) const fn bits_per_texel(self) -> u32 {
        [0, 8, 2, 4, 8, 3, 8, 16, 16][self as usize]
    }
}

/// Width or height of a texture in texels.
#[doc(alias = "GL_TEXTURE_SIZE_ENUM")]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum TextureSize {
    #[doc(alias = "TEXTURE_SIZE_8")]
    S8 = 0,
    #[doc(alias = "TEXTURE_SIZE_16")]
    S16 = 1,
    #[doc(alias = "TEXTURE_SIZE_32")]
    S32 = 2,
    #[doc(alias = "TEXTURE_SIZE_64")]
    S64 = 3,
    #[doc(alias = "TEXTURE_SIZE_128")]
    S128 = 4,
    #[doc(alias = "TEXTURE_SIZE_256")]
    S256 = 5,
    #[doc(alias = "TEXTURE_SIZE_512")]
    S512 = 6,
    #[doc(alias = "TEXTURE_SIZE_1024")]
    S1024 = 7,
}

impl TextureSize {
    pub const fn texels(self) -> u32 {
        8 << self as u32
    }
}

bitflags! {
    /// How polygons are drawn. Combine these with [`Self::alpha`] and [`Self::id`].
    #[doc(alias = "GL_POLY_FORMAT_ENUM")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct PolyFormat: u32 {
        #[doc(alias = "POLY_FORMAT_LIGHT0")]
        const LIGHT0 = 1 << 0;
        #[doc(alias = "POLY_FORMAT_LIGHT1")]
        const LIGHT1 = 1 << 1;
        #[doc(alias = "POLY_FORMAT_LIGHT2")]
        const LIGHT2 = 1 << 2;
        #[doc(alias = "POLY_FORMAT_LIGHT3")]
        const LIGHT3 = 1 << 3;
        #[doc(alias = "POLY_MODULATION")]
        const MODULATION = 0 << 4;
        #[doc(alias = "POLY_DECAL")]
        const DECAL = 1 << 4;
        #[doc(alias = "POLY_TOON_HIGHLIGHT")]
        const TOON_HIGHLIGHT = 2 << 4;
        #[doc(alias = "POLY_SHADOW")]
        const SHADOW = 3 << 4;
        #[doc(alias = "POLY_CULL_FRONT")]
        const CULL_FRONT = 1 << 6;
        #[doc(alias = "POLY_CULL_BACK")]
        const CULL_BACK = 2 << 6;
        #[doc(alias = "POLY_CULL_NONE")]
        const CULL_NONE = 3 << 6;
        /// Draws polygons that cross the far plane.
        const FAR_CLIP = 1 << 12;
        /// Draws polygons that are smaller than a pixel.
        const ONE_DOT = 1 << 13;
        #[doc(alias = "POLY_FOG")]
        const FOG = 1 << 15;
        const _ = !0;
    }

    #[doc(alias = "GL_TEXTURE_PARAM_ENUM")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct TextureParams: u32 {
        #[doc(alias = "GL_TEXTURE_WRAP_S")]
        const WRAP_S = 1 << 16;
        #[doc(alias = "GL_TEXTURE_WRAP_T")]
        const WRAP_T = 1 << 17;
        #[doc(alias = "GL_TEXTURE_FLIP_S")]
        const FLIP_S = 1 << 18;
        #[doc(alias = "GL_TEXTURE_FLIP_T")]
        const FLIP_T = 1 << 19;
        #[doc(alias = "GL_TEXTURE_COLOR0_TRANSPARENT")]
        const COLOR0_TRANSPARENT = 1 << 29;
        const TEXGEN_OFF = 0 << 30;
        const TEXGEN_TEXCOORD = 1 << 30;
        const TEXGEN_NORMAL = 2 << 30;
        const TEXGEN_POSITION = 3 << 30;
    }

    /// Features of the rendering engine.
    #[doc(alias = "DISP3DCNT_ENUM")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct Features: u16 {
        #[doc(alias = "GL_TEXTURE_2D")]
        const TEXTURE_2D = 1 << 0;
        #[doc(alias = "GL_TOON_HIGHLIGHT")]
        const TOON_HIGHLIGHT = 1 << 1;
        #[doc(alias = "GL_ALPHA_TEST")]
        const ALPHA_TEST = 1 << 2;
        #[doc(alias = "GL_BLEND")]
        const BLEND = 1 << 3;
        #[doc(alias = "GL_ANTIALIAS")]
        const ANTIALIAS = 1 << 4;
        #[doc(alias = "GL_OUTLINE")]
        const OUTLINE = 1 << 5;
        #[doc(alias = "GL_FOG_ONLY_ALPHA")]
        const FOG_ONLY_ALPHA = 1 << 6;
        #[doc(alias = "GL_FOG")]
        const FOG = 1 << 7;
        #[doc(alias = "GL_COLOR_UNDERFLOW")]
        const COLOR_UNDERFLOW = 1 << 12;
        #[doc(alias = "GL_POLY_OVERFLOW")]
        const POLY_OVERFLOW = 1 << 13;
        #[doc(alias = "GL_CLEAR_BMP")]
        const CLEAR_BITMAP = 1 << 14;
    }

    #[doc(alias = "GLFLUSH_ENUM")]
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
    pub struct FlushMode: u32 {
        /// Keeps the order of translucent polygons instead of sorting them.
        #[doc(alias = "GL_TRANS_MANUALSORT")]
        const MANUAL_SORT = 1 << 0;
        /// Compares W instead of Z values.
        #[doc(alias = "GL_WBUFFERING")]
        const W_BUFFERING = 1 << 1;
    }
}

impl PolyFormat {
    /// Opacity from 0, which draws only edges, to 31.
    #[doc(alias = "POLY_ALPHA")]
    pub const fn alpha(alpha: u32) -> Self {
        Self::from_bits_retain((alpha & 31) << 16)
    }

    /// Group of the polygon, 0 to 63. Edges are marked and shadows drawn between groups.
    #[doc(alias = "POLY_ID")]
    pub const fn id(id: u32) -> Self {
        Self::from_bits_retain((id & 63) << 24)
    }
}

/// Position in texels for [`Command::TexCoord`].
#[doc(alias = "TEXTURE_PACK")]
pub const fn pack_tex_coord(u: T16, v: T16) -> u32 {
    u.raw() as u16 as u32 | (v.raw() as u32) << 16
}

/// Two coordinates of a vertex.
#[doc(alias = "VERTEX_PACK")]
pub const fn pack_vertex(x: V16, y: V16) -> u32 {
    x.raw() as u16 as u32 | (y.raw() as u32) << 16
}

/// Direction for [`Command::Normal`].
#[doc(alias = "NORMAL_PACK")]
pub const fn pack_normal(x: V10, y: V10, z: V10) -> u32 {
    x.raw() as u32 & 0x3ff | (y.raw() as u32 & 0x3ff) << 10 | (z.raw() as u32 & 0x3ff) << 20
}

fn raw<const N: usize>(values: [Fx32; N]) -> [u32; N] {
    values.map(|v| v.raw() as u32)
}

/// Takes commands for the geometry engine.
pub trait Geometry {
    /// `params` has to hold as many words as [`Command::params`] says.
    fn command(&mut self, command: Command, params: &[u32]);

    /// Starts a list of polygons.
    #[doc(alias = "glBegin")]
    #[inline]
    fn begin(&mut self, primitive: Primitive) {
        self.command(Command::Begin, &[primitive as u32]);
    }

    /// Ends a list of polygons. The hardware does not need this.
    #[doc(alias = "glEnd")]
    #[inline]
    fn end(&mut self) {
        self.command(Command::End, &[]);
    }

    #[doc(alias = "glColor")]
    #[inline]
    fn color(&mut self, color: Color) {
        self.command(Command::Color, &[color.0.into()]);
    }

    /// Sets the color from channels between 0 and 255.
    #[doc(alias = "glColor3b")]
    #[inline]
    fn color_rgb8(&mut self, r: u8, g: u8, b: u8) {
        self.color(Color::rgb8(r, g, b));
    }

    /// Sets the color from channels between 0 and 1.
    #[doc(alias = "glColor3f")]
    #[inline]
    fn color_f32(&mut self, r: f32, g: f32, b: f32) {
        self.color_rgb8((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8);
    }

    #[doc(alias = "glVertex3v16")]
    #[inline]
    fn vertex(&mut self, x: V16, y: V16, z: V16) {
        self.command(Command::Vertex16, &[pack_vertex(x, y), z.raw() as u16 as u32]);
    }

    #[doc(alias = "glVertex3f")]
    #[inline]
    fn vertex_f32(&mut self, x: f32, y: f32, z: f32) {
        self.vertex(V16::from_f32(x), V16::from_f32(y), V16::from_f32(z));
    }

    /// Vertex with the Z coordinate of the previous one.
    #[inline]
    fn vertex_xy(&mut self, x: V16, y: V16) {
        self.command(Command::VertexXy, &[pack_vertex(x, y)]);
    }

    /// Sets the position in the texture, in texels.
    #[doc(alias = "glTexCoord2t16")]
    #[inline]
    fn tex_coord(&mut self, u: T16, v: T16) {
        self.command(Command::TexCoord, &[pack_tex_coord(u, v)]);
    }

    #[doc(alias = "glNormal")]
    #[inline]
    fn normal(&mut self, x: V10, y: V10, z: V10) {
        self.command(Command::Normal, &[pack_normal(x, y, z)]);
    }

    #[doc(alias = "glNormal3f")]
    #[inline]
    fn normal_f32(&mut self, x: f32, y: f32, z: f32) {
        self.normal(V10::from_f32(x), V10::from_f32(y), V10::from_f32(z));
    }

    /// Sets up one of the 4 lights.
    #[doc(alias = "glLight")]
    fn light(&mut self, id: u32, color: Color, x: V10, y: V10, z: V10) {
        let id = (id & 3) << 30;
        self.command(Command::LightVector, &[id | pack_normal(x, y, z)]);
        self.command(Command::LightColor, &[id | u32::from(color.0)]);
    }

    /// Fills the table for specular reflections with a straight line.
    #[doc(alias = "glMaterialShinyness")]
    fn linear_shininess(&mut self) {
        let table: [u32; 32] = core::array::from_fn(|i| {
            let i = i as u8 * 8;
            u32::from_le_bytes([i, i + 2, i + 4, i + 6])
        });
        self.command(Command::Shininess, &table);
    }

    #[doc(alias = "glPolyFmt")]
    #[inline]
    fn poly_format(&mut self, format: PolyFormat) {
        self.command(Command::PolyFormat, &[format.bits()]);
    }

    #[doc(alias = "glMatrixMode")]
    #[inline]
    fn matrix_mode(&mut self, mode: MatrixMode) {
        self.command(Command::MatrixMode, &[mode as u32]);
    }

    #[doc(alias = "glPushMatrix")]
    #[inline]
    fn push_matrix(&mut self) {
        self.command(Command::PushMatrix, &[]);
    }

    /// Goes back by `count` matrices.
    #[doc(alias = "glPopMatrix")]
    #[inline]
    fn pop_matrix(&mut self, count: i32) {
        self.command(Command::PopMatrix, &[count as u32]);
    }

    #[doc(alias = "glRestoreMatrix")]
    #[inline]
    fn restore_matrix(&mut self, index: u32) {
        self.command(Command::RestoreMatrix, &[index]);
    }

    #[doc(alias = "glStoreMatrix")]
    #[inline]
    fn store_matrix(&mut self, index: u32) {
        self.command(Command::StoreMatrix, &[index]);
    }

    #[doc(alias = "glLoadIdentity")]
    #[inline]
    fn load_identity(&mut self) {
        self.command(Command::LoadIdentity, &[]);
    }

    #[doc(alias = "glLoadMatrix4x4")]
    #[inline]
    fn load_matrix_4x4(&mut self, m: &Mat4x4) {
        self.command(Command::LoadMatrix4x4, &raw(m.0));
    }

    #[doc(alias = "glLoadMatrix4x3")]
    #[inline]
    fn load_matrix_4x3(&mut self, m: &Mat4x3) {
        self.command(Command::LoadMatrix4x3, &raw(m.0));
    }

    #[doc(alias = "glMultMatrix4x4")]
    #[inline]
    fn mult_matrix_4x4(&mut self, m: &Mat4x4) {
        self.command(Command::MultMatrix4x4, &raw(m.0));
    }

    #[doc(alias = "glMultMatrix4x3")]
    #[inline]
    fn mult_matrix_4x3(&mut self, m: &Mat4x3) {
        self.command(Command::MultMatrix4x3, &raw(m.0));
    }

    #[doc(alias = "glMultMatrix3x3")]
    #[inline]
    fn mult_matrix_3x3(&mut self, m: &Mat3x3) {
        self.command(Command::MultMatrix3x3, &raw(m.0));
    }

    #[doc(alias("glScalef32", "glScalev"))]
    #[inline]
    fn scale(&mut self, v: Vec3) {
        self.command(Command::Scale, &raw(v));
    }

    #[doc(alias = "glScalef")]
    #[inline]
    fn scale_f32(&mut self, x: f32, y: f32, z: f32) {
        self.scale([x, y, z].map(Fx32::from_f32));
    }

    #[doc(alias("glTranslatef32", "glTranslatev", "glTranslate3f32"))]
    #[inline]
    fn translate(&mut self, v: Vec3) {
        self.command(Command::Translate, &raw(v));
    }

    #[doc(alias = "glTranslatef")]
    #[inline]
    fn translate_f32(&mut self, x: f32, y: f32, z: f32) {
        self.translate([x, y, z].map(Fx32::from_f32));
    }

    #[doc(alias("glRotateXi", "glRotateX"))]
    #[inline]
    fn rotate_x(&mut self, angle: Angle) {
        self.mult_matrix_3x3(&Mat3x3::rotate_x(angle));
    }

    #[doc(alias("glRotateYi", "glRotateY"))]
    #[inline]
    fn rotate_y(&mut self, angle: Angle) {
        self.mult_matrix_3x3(&Mat3x3::rotate_y(angle));
    }

    #[doc(alias("glRotateZi", "glRotateZ"))]
    #[inline]
    fn rotate_z(&mut self, angle: Angle) {
        self.mult_matrix_3x3(&Mat3x3::rotate_z(angle));
    }

    /// Rotates around an axis of any length.
    #[doc(alias("glRotatef32i", "glRotatef32", "glRotatef"))]
    fn rotate(&mut self, unit: &mut impl MathUnit, angle: Angle, axis: Vec3)
    where
        Self: Sized,
    {
        self.mult_matrix_3x3(&Mat3x3::rotate(unit, angle, axis));
    }

    /// Multiplies the current matrix with [`Mat4x4::ortho`].
    #[doc(alias = "glOrtho")]
    fn ortho(&mut self, unit: &mut impl MathUnit, bounds: &Bounds)
    where
        Self: Sized,
    {
        self.mult_matrix_4x4(&Mat4x4::ortho(unit, bounds));
    }

    /// Multiplies the current matrix with [`Mat4x4::frustum`].
    #[doc(alias = "glFrustum")]
    fn frustum(&mut self, unit: &mut impl MathUnit, bounds: &Bounds)
    where
        Self: Sized,
    {
        self.mult_matrix_4x4(&Mat4x4::frustum(unit, bounds));
    }

    /// Multiplies the current matrix with [`Mat4x4::perspective`].
    #[doc(alias = "gluPerspective")]
    fn perspective(
        &mut self,
        unit: &mut impl MathUnit,
        fov_y: Angle,
        aspect: f32,
        near: f32,
        far: f32,
    ) where
        Self: Sized,
    {
        let [aspect, near, far] = [aspect, near, far].map(Fx32::from_f32);
        self.mult_matrix_4x4(&Mat4x4::perspective(unit, fov_y, aspect, near, far));
    }

    /// Selects the model view matrix and multiplies it with [`Mat4x3::look_at`].
    #[doc(alias = "gluLookAt")]
    fn look_at(&mut self, unit: &mut impl MathUnit, eye: Vec3, target: Vec3, up: Vec3)
    where
        Self: Sized,
    {
        let matrix = Mat4x3::look_at(unit, eye, target, up);
        self.matrix_mode(MatrixMode::ModelView);
        self.mult_matrix_4x3(&matrix);
    }

    /// Sets the part of the screen to draw to, from its first to its last pixel. The origin is
    /// the bottom left corner.
    #[doc(alias = "glViewport")]
    #[inline]
    fn viewport(&mut self, left: u8, bottom: u8, right: u8, top: u8) {
        self.command(Command::Viewport, &[u32::from_le_bytes([left, bottom, right, top])]);
    }

    /// Shows what was drawn from the next vertical blank on. Further commands wait for it.
    #[doc(alias = "glFlush")]
    #[inline]
    fn flush(&mut self, mode: FlushMode) {
        self.command(Command::Flush, &[mode.bits()]);
    }

    /// Sends the corner and the size of a box to test whether any of it is visible.
    #[doc(alias("BoxTest_Asynch", "BoxTestf_Asynch"))]
    fn start_box_test(&mut self, corner: [V16; 3], size: [V16; 3]) {
        self.poly_format(PolyFormat::FAR_CLIP | PolyFormat::ONE_DOT);
        self.begin(Primitive::Triangles);
        self.end();
        let [x, y, z] = corner;
        let [width, height, depth] = size;
        let params = [pack_vertex(x, y), pack_vertex(z, width), pack_vertex(height, depth)];
        self.command(Command::BoxTest, &params);
    }

    /// Sends a position to transform with the current matrices.
    #[doc(alias = "PosTest_Asynch")]
    #[inline]
    fn start_pos_test(&mut self, x: V16, y: V16, z: V16) {
        self.command(Command::PosTest, &[pack_vertex(x, y), z.raw() as u16 as u32]);
    }
}

/// Colors of the material. The hardware takes them in pairs, so this remembers them.
#[derive(Clone, Copy, Default, Debug)]
pub struct MaterialColors {
    diffuse_ambient: u32,
    specular_emission: u32,
}

impl MaterialColors {
    pub const fn new() -> Self {
        Self { diffuse_ambient: 0, specular_emission: 0 }
    }

    pub fn set(&mut self, gx: &mut impl Geometry, material: Material, color: Color) {
        let color = u32::from(color.0);
        let low = |pair: u32| pair & 0xffff_0000 | color;
        let high = |pair: u32| pair & 0xffff | color << 16;
        match material {
            Material::Ambient => self.diffuse_ambient = high(self.diffuse_ambient),
            Material::Diffuse => self.diffuse_ambient = low(self.diffuse_ambient),
            Material::AmbientAndDiffuse => self.diffuse_ambient = color | color << 16,
            Material::Specular => self.specular_emission = low(self.specular_emission),
            Material::Emission => self.specular_emission = high(self.specular_emission),
            Material::Shininess => {}
        }
        gx.command(Command::DiffuseAmbient, &[self.diffuse_ambient]);
        gx.command(Command::SpecularEmission, &[self.specular_emission]);
    }
}

/// Recorded commands, packed the way the hardware reads them.
///
/// The first word is the number of words after it, like in the lists that upstream's
/// `glCallList` takes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DisplayList {
    words: Vec<u32>,
    /// Where the current group of four commands starts, and how many it has.
    group: usize,
    used: u32,
}

impl DisplayList {
    pub const fn new() -> Self {
        Self { words: Vec::new(), group: 0, used: 4 }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn clear(&mut self) {
        self.words.clear();
        self.used = 4;
    }

    /// The whole list with its length in front, or nothing if it is empty.
    pub fn as_words(&self) -> &[u32] {
        &self.words
    }
}

impl Default for DisplayList {
    fn default() -> Self {
        Self::new()
    }
}

impl Geometry for DisplayList {
    fn command(&mut self, command: Command, params: &[u32]) {
        assert_eq!(params.len(), command.params());
        if self.words.is_empty() {
            self.words.push(0);
        }
        if self.used == 4 {
            self.group = self.words.len();
            self.used = 0;
            self.words.push(0);
        }
        self.words[self.group] |= (command as u32) << (8 * self.used);
        self.used += 1;
        self.words.extend_from_slice(params);
        self.words[0] = self.words.len() as u32 - 1;
    }
}

#[cfg(test)]
mod tests;
