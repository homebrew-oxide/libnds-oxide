// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2013 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute), Mike Parks (BlackAura), Gabe Ghearing (gabebear), Relminator
//! The 3D engine.
//!
//! [`Gl`] draws with the functions of [`Geometry`]. `Gl::flush` ends a frame.

use crate::vram::{
    BankA, BankB, BankC, BankControl, BankD, BankE, BankF, BankG, SmallSlot, VramCell,
};
use calico::{
    abi::pm::arm9::{POWCNT_3D_GEOMETRY, POWCNT_3D_RENDER},
    pm,
};
use core::ops::{Range, RangeInclusive};
use nds_core::{
    color::Color,
    fixed::{Depth, Fx32, V16},
    matrix::{Mat3x3, Mat4x4},
    trig::Angle,
};
use nds_hw::{dma, math::Hardware, regs::*, video::vram};

pub use nds_core::{gl2d, gx::*, texture::*};

/// The geometry engine as a target for commands.
#[derive(Clone, Copy, Debug)]
pub struct Hardware3d;

impl Geometry for Hardware3d {
    #[inline]
    fn command(&mut self, command: Command, params: &[u32]) {
        let port = gfx_command(command as usize);
        for &param in params {
            port.write(param);
        }
        if params.is_empty() {
            port.write(0);
        }
    }
}

/// Banks for textures and palettes.
#[derive(Default, Debug)]
pub struct TextureBanks {
    pub a: Option<BankA>,
    /// Compressed textures need this bank, and A or C.
    pub b: Option<BankB>,
    pub c: Option<BankC>,
    pub d: Option<BankD>,
    /// First 64 KB of the palettes
    pub e: Option<BankE>,
    pub f: Option<(BankF, SmallSlot)>,
    pub g: Option<(BankG, SmallSlot)>,
}

impl TextureBanks {
    fn contains(&self, bank: TextureBank) -> bool {
        match bank {
            TextureBank::A => self.a.is_some(),
            TextureBank::B => self.b.is_some(),
            TextureBank::C => self.c.is_some(),
            TextureBank::D => self.d.is_some(),
            TextureBank::E => self.e.is_some(),
            TextureBank::F => self.f.is_some(),
            TextureBank::G => self.g.is_some(),
        }
    }

    fn small_slots(&self) -> [SmallSlot; 2] {
        let f = self.f.as_ref().map_or(SmallSlot::Slot0, |(_, slot)| *slot);
        let g = self.g.as_ref().map_or(SmallSlot::Slot0, |(_, slot)| *slot);
        [f, g]
    }

    /// Gives a bank to the 3D engine or to the processor. The bank has to be there.
    fn map(&self, bank: TextureBank, textures: bool) {
        debug_assert!(self.contains(bank));
        let [f, g] = self.small_slots();
        let slot = match bank {
            TextureBank::A | TextureBank::E => 0,
            TextureBank::B => 1,
            TextureBank::C => 2,
            TextureBank::D => 3,
            TextureBank::F => f as u8,
            TextureBank::G => g as u8,
        };
        let value = 0x80 | if textures { slot << 3 | 3 } else { 0 };
        match bank {
            TextureBank::A => BankA::control(value),
            TextureBank::B => BankB::control(value),
            TextureBank::C => BankC::control(value),
            TextureBank::D => BankD::control(value),
            TextureBank::E => BankE::control(value),
            TextureBank::F => BankF::control(value),
            TextureBank::G => BankG::control(value),
        }
    }

    fn map_all(&self, textures: bool) {
        for bank in TextureBank::ALL.into_iter().filter(|&bank| self.contains(bank)) {
            self.map(bank, textures);
        }
    }
}

/// The 3D engine with its textures and settings.
pub struct Gl {
    banks: TextureBanks,
    textures: TextureTable,
    material: MaterialColors,
    clear_color: u32,
}

impl Gl {
    /// Turns on the 3D engine and resets it.
    ///
    /// To see it, the main engine needs a [`VideoMode`](crate::video::VideoMode) with 3D, and
    /// [`DisplayControl::BG0`](crate::video::DisplayControl::BG0).
    #[doc(alias("glInit", "glInit_C"))]
    pub fn new(banks: TextureBanks) -> Self {
        banks.map_all(true);
        let slots = banks.small_slots().map(|slot| [0, 1, 4, 5][slot as usize]);
        let owned = TextureBank::ALL.into_iter().filter(|&bank| banks.contains(bank));
        let textures = TextureTable::new(owned, slots);
        let mut gl = Self { banks, textures, material: MaterialColors::new(), clear_color: 0 };

        pm::power_on(POWCNT_3D_RENDER | POWCNT_3D_GEOMETRY);
        gl.wait();
        // Empties the queue of commands.
        GFX_STATUS.modify(|status| status | 1 << 29);
        gl.reset_matrix_stack();
        gl.flush(FlushMode::empty());

        GFX_CONTROL.write(0);
        gl.set_clear_color(Color::BLACK, 31);
        gl.set_clear_polygon_id(0);
        gl.set_clear_depth(Depth::MAX);
        gl.command(Command::TexFormat, &[0]);
        gl.poly_format(PolyFormat::empty());
        for mode in [MatrixMode::Projection, MatrixMode::ModelView, MatrixMode::Texture] {
            gl.matrix_mode(mode);
            gl.load_identity();
        }
        gl
    }

    /// Resets the engine to settings for [`gl2d`]: antialiasing, a camera at a distance of 1, and
    /// white materials.
    #[doc(alias = "glScreen2D")]
    pub fn new_2d(banks: TextureBanks) -> Self {
        let mut gl = Self::new(banks);
        gl.enable(Features::TEXTURE_2D | Features::ANTIALIAS);
        // Antialiasing needs an opaque background with its own polygon ID.
        gl.set_clear_polygon_id(63);
        gl.viewport(0, 0, 255, 191);
        gl.matrix_mode(MatrixMode::Projection);
        gl.load_identity();
        gl.perspective(&mut Hardware, Angle::from_degrees(70), 256.0 / 192.0, 1.0, 200.0);
        let (zero, one) = (Fx32::ZERO, Fx32::ONE);
        gl.look_at(&mut Hardware, [zero, zero, one], [zero; 3], [zero, one, zero]);
        gl.set_material(Material::Ambient, Color::WHITE);
        gl.set_material(Material::Diffuse, Color::WHITE);
        gl.set_material(Material::Specular, Color::WHITE.opaque());
        gl.set_material(Material::Emission, Color::WHITE);
        gl.linear_shininess();
        gl.poly_format(PolyFormat::alpha(31) | PolyFormat::CULL_BACK);
        gl
    }

    /// Returns the banks as plain memory and forgets all textures.
    pub fn into_banks(self) -> TextureBanks {
        self.banks.map_all(false);
        self.banks
    }

    /// Whether the geometry engine executes commands.
    #[doc(alias = "GFX_BUSY")]
    pub fn is_busy(&self) -> bool {
        GFX_STATUS.read() & 1 << 27 != 0
    }

    /// Waits until the geometry engine has executed all commands.
    pub fn wait(&self) {
        while self.is_busy() {}
    }

    /// Goes back to the start of all matrix stacks and loads identity matrices.
    #[doc(alias = "glResetMatrixStack")]
    pub fn reset_matrix_stack(&mut self) {
        // The stack stays busy as long as an error is set.
        while GFX_STATUS.read() & 1 << 14 != 0 {
            GFX_STATUS.modify(|status| status | 1 << 15);
        }
        if GFX_STATUS.read() & 1 << 13 != 0 {
            self.matrix_mode(MatrixMode::Projection);
            self.pop_matrix(1);
        }
        self.matrix_mode(MatrixMode::ModelView);
        self.pop_matrix((GFX_STATUS.read() >> 8 & 0x1f) as i32);
        for mode in [MatrixMode::ModelView, MatrixMode::Projection, MatrixMode::Texture] {
            self.matrix_mode(mode);
            self.load_identity();
        }
    }

    /// Draws a recorded list.
    #[doc(alias = "glCallList")]
    pub fn call_list(&mut self, list: &DisplayList) {
        self.call_packed_list(list.as_words());
    }

    /// Draws a list of packed commands that starts with the number of words after it.
    ///
    /// # Panics
    ///
    /// Panics if the list is shorter than it says.
    pub fn call_packed_list(&mut self, list: &[u32]) {
        if let [len, commands @ ..] = list {
            dma::send_geometry(&commands[..*len as usize]);
        }
    }

    #[doc(alias = "glEnable")]
    pub fn enable(&mut self, features: Features) {
        GFX_CONTROL.modify(|control| control | features.bits());
    }

    #[doc(alias = "glDisable")]
    pub fn disable(&mut self, features: Features) {
        GFX_CONTROL.modify(|control| control & !features.bits());
    }

    #[doc(alias = "glMaterialf")]
    pub fn set_material(&mut self, material: Material, color: Color) {
        self.material.set(&mut Hardware3d, material, color);
    }

    fn change_clear_color(&mut self, mask: u32, value: u32) {
        self.clear_color = self.clear_color & !mask | value;
        GFX_CLEAR_COLOR.write(self.clear_color);
    }

    /// Color behind all polygons, with an opacity from 0 to 31.
    #[doc(alias = "glClearColor")]
    pub fn set_clear_color(&mut self, color: Color, alpha: u8) {
        let color = u32::from(color.0) & 0x7fff | (u32::from(alpha) & 31) << 16;
        self.change_clear_color(0x1f_7fff, color);
    }

    /// Polygon ID of the background, from 0 to 63. Edges are marked where IDs differ.
    #[doc(alias = "glClearPolyID")]
    pub fn set_clear_polygon_id(&mut self, id: u8) {
        self.change_clear_color(63 << 24, (u32::from(id) & 63) << 24);
    }

    /// Only polygons in front of this depth are visible.
    #[doc(alias = "glClearDepth")]
    pub fn set_clear_depth(&mut self, depth: Depth) {
        GFX_CLEAR_DEPTH.write(depth.raw());
    }

    /// Hides polygons that are smaller than a pixel behind this depth, unless they have
    /// [`PolyFormat::ONE_DOT`].
    #[doc(alias = "glCutoffDepth")]
    pub fn set_cutoff_depth(&mut self, w: Depth) {
        GFX_CUTOFF_DEPTH.write(w.raw());
    }

    /// Hides pixels whose opacity is not above the threshold, from 0 to 31. Needs
    /// [`Features::ALPHA_TEST`].
    #[doc(alias = "glAlphaFunc")]
    pub fn set_alpha_threshold(&mut self, threshold: u8) {
        GFX_ALPHA_TEST.write(threshold.into());
    }

    /// Distance between the entries of the fog table: 0x400 divided by 2 to the power of `shift`.
    #[doc(alias("glFogShift", "GL_FOG_SHIFT"))]
    pub fn set_fog_shift(&mut self, shift: u8) {
        assert!(shift < 16);
        GFX_CONTROL.modify(|control| control & 0xf0ff | u16::from(shift) << 8);
    }

    /// Depth where the fog starts, below 0x8000.
    #[doc(alias = "glFogOffset")]
    pub fn set_fog_offset(&mut self, offset: u16) {
        assert!(offset < 0x8000);
        GFX_FOG_OFFSET.write(offset.into());
    }

    #[doc(alias = "glFogColor")]
    pub fn set_fog_color(&mut self, color: Color, alpha: u8) {
        assert!(alpha < 32);
        GFX_FOG_COLOR.write(u32::from(color.0) & 0x7fff | u32::from(alpha) << 16);
    }

    /// Changes one of the 32 entries of the fog table. 127 hides everything.
    #[doc(alias = "glFogDensity")]
    pub fn set_fog_density(&mut self, index: usize, density: u8) {
        assert!(density < 128);
        gfx_fog_density(index).write(density);
    }

    /// Color of edges for 8 polygon IDs, starting with 8 times `index`.
    #[doc(alias = "glSetOutlineColor")]
    pub fn set_outline_color(&mut self, index: usize, color: Color) {
        gfx_outline(index).write(color.0);
    }

    #[doc(alias = "glSetToonTable")]
    pub fn set_toon_table(&mut self, colors: &[Color; 32]) {
        for (i, color) in colors.iter().enumerate() {
            gfx_toon(i).write(color.0);
        }
    }

    #[doc(alias = "glSetToonTableRange")]
    pub fn set_toon_colors(&mut self, range: RangeInclusive<usize>, color: Color) {
        for i in range {
            gfx_toon(i).write(color.0);
        }
    }

    /// Number of polygons since the last flush.
    #[doc(alias("glGetInt", "GL_GET_ENUM", "GL_GET_POLYGON_RAM_COUNT"))]
    pub fn polygon_count(&self) -> u16 {
        GFX_POLYGONS.read()
    }

    /// Number of vertices since the last flush.
    #[doc(alias = "GL_GET_VERTEX_RAM_COUNT")]
    pub fn vertex_count(&self) -> u16 {
        GFX_VERTICES.read()
    }

    /// Matrix for normals and lights.
    #[doc(alias("glGetFixed", "GL_GET_MATRIX_VECTOR"))]
    pub fn vector_matrix(&self) -> Mat3x3 {
        self.wait();
        Mat3x3(core::array::from_fn(|i| Fx32::from_raw(gfx_vector_matrix(i).read())))
    }

    /// Product of the position and projection matrices.
    #[doc(alias = "GL_GET_MATRIX_CLIP")]
    pub fn clip_matrix(&self) -> Mat4x4 {
        self.wait();
        Mat4x4(core::array::from_fn(|i| Fx32::from_raw(gfx_clip_matrix(i).read())))
    }

    fn clip_matrix_without(&mut self, mode: MatrixMode) -> Mat4x4 {
        self.matrix_mode(mode);
        self.push_matrix();
        self.load_identity();
        let matrix = self.clip_matrix();
        self.pop_matrix(1);
        matrix
    }

    /// The projection matrix. Matrix commands change the position matrix after this.
    #[doc(alias = "GL_GET_MATRIX_PROJECTION")]
    pub fn projection_matrix(&mut self) -> Mat4x4 {
        self.clip_matrix_without(MatrixMode::Position)
    }

    /// The position matrix. Matrix commands change the projection matrix after this.
    #[doc(alias = "GL_GET_MATRIX_POSITION")]
    pub fn position_matrix(&mut self) -> Mat4x4 {
        self.clip_matrix_without(MatrixMode::Projection)
    }

    /// Whether a box or position test has not finished yet.
    #[doc(alias = "PosTestBusy")]
    pub fn is_testing(&self) -> bool {
        GFX_STATUS.read() & 1 != 0
    }

    /// Result of [`Geometry::start_box_test`]: whether any part of the box is visible.
    #[doc(alias = "BoxTestResult")]
    pub fn box_test_result(&self) -> bool {
        while self.is_testing() {}
        GFX_STATUS.read() & 2 != 0
    }

    /// Tests whether any part of a box is visible. This changes the polygon format.
    #[doc(alias("BoxTest", "BoxTestf"))]
    pub fn box_test(&mut self, corner: [V16; 3], size: [V16; 3]) -> bool {
        self.start_box_test(corner, size);
        self.box_test_result()
    }

    /// Result of [`Geometry::start_pos_test`]: the transformed x, y, z and w.
    #[doc(alias("PosTestXresult", "PosTestYresult", "PosTestZresult", "PosTestWresult"))]
    pub fn position_test_result(&self) -> [Fx32; 4] {
        while self.is_testing() {}
        core::array::from_fn(|i| Fx32::from_raw(gfx_position(i).read()))
    }

    /// Transforms a position with the current matrices, for example to find out what is below the
    /// pen.
    #[doc(alias = "PosTest")]
    pub fn position_test(&mut self, x: V16, y: V16, z: V16) -> [Fx32; 4] {
        self.start_pos_test(x, y, z);
        self.position_test_result()
    }

    /// Textures and palettes. Use [`Self::access`] to change their content.
    pub const fn textures(&self) -> &TextureTable {
        &self.textures
    }

    /// Forgets all textures and palettes.
    pub fn reset_textures(&mut self) {
        self.textures.reset();
    }

    /// Keeps new textures and palettes out of a bank.
    pub fn lock_bank(&mut self, bank: TextureBank) {
        self.textures.lock_bank(bank);
    }

    pub fn unlock_bank(&mut self, bank: TextureBank) {
        self.textures.unlock_bank(bank);
    }

    /// Adds a texture without an image. Returns `None` if there are too many.
    pub fn create_texture(&mut self) -> Option<TextureId> {
        self.textures.create()
    }

    pub fn delete_texture(&mut self, id: TextureId) {
        self.textures.delete(&mut Hardware3d, id);
    }

    /// Selects a texture and its palette for the next polygons.
    pub fn bind_texture(&mut self, id: Option<TextureId>) {
        self.textures.bind(&mut Hardware3d, id);
    }

    /// Loads an image into the selected texture. Without data, this only reserves the memory.
    ///
    /// The data of a compressed texture is followed by the information about its blocks.
    ///
    /// # Panics
    ///
    /// Panics if there is data, but less than the texture needs.
    pub fn set_image(
        &mut self,
        format: TextureFormat,
        width: TextureSize,
        height: TextureSize,
        params: TextureParams,
        data: Option<&[u8]>,
    ) -> Result<Upload, TextureError> {
        let gx = &mut Hardware3d;
        let upload = self.textures.set_image(gx, format, width, height, params)?;
        if let Some(data) = data {
            let (texels, block_info) = data.split_at(upload.data.len());
            self.access(upload.data.clone(), |cells| {
                if format == TextureFormat::Rgb {
                    for (cell, color) in cells.iter().zip(texels.as_chunks().0) {
                        cell.set(u16::from_le_bytes(*color) | Color::OPAQUE);
                    }
                } else {
                    dma::copy_bytes(dma::Channel::Dma0, texels, cells);
                }
            });
            self.access(upload.block_info.clone(), |cells| {
                let block_info = &block_info[..size_of_val(cells)];
                dma::copy_bytes(dma::Channel::Dma0, block_info, cells);
            });
        }
        Ok(upload)
    }

    /// Changes how the selected texture repeats and how its coordinates are calculated.
    pub fn set_texture_params(&mut self, params: TextureParams) {
        self.textures.set_params(&mut Hardware3d, params);
    }

    /// Sets a position in the selected texture, where 1 is its width or height.
    pub fn tex_coord_scaled(&mut self, u: Fx32, v: Fx32) {
        self.textures.tex_coord(&mut Hardware3d, u, v);
    }

    /// Like [`Self::tex_coord_scaled`], but slow and without rounding the position first.
    pub fn tex_coord_scaled_f32(&mut self, u: f32, v: f32) {
        self.textures.tex_coord_f32(&mut Hardware3d, u, v);
    }

    /// Reserves memory for a new palette of the selected texture, or removes it with 0 colors. Set
    /// the image first.
    pub fn reserve_palette(&mut self, colors: u16) -> Result<Range<u32>, TextureError> {
        self.textures.set_palette(&mut Hardware3d, colors)
    }

    /// Gives the selected texture a new palette. Set the image first.
    ///
    /// # Panics
    ///
    /// Panics if there are more than 65535 colors.
    pub fn set_palette(&mut self, colors: &[Color]) -> Result<Range<u32>, TextureError> {
        let len = colors.len().try_into().expect("a palette cannot have as many colors");
        let memory = self.reserve_palette(len)?;
        self.access(memory.clone(), |cells| write_colors(cells, colors));
        Ok(memory)
    }

    /// Replaces some colors of the selected palette. Returns `false` if it does not have them.
    pub fn update_palette(&mut self, start: u16, colors: &[Color]) -> bool {
        let end = usize::from(start) + colors.len();
        let part = end.try_into().ok().and_then(|end| self.textures.palette_part(start..end));
        let Some(memory) = part else { return false };
        self.access(memory, |cells| write_colors(cells, colors));
        true
    }

    /// Lets the selected texture use the palette of another one.
    pub fn share_palette(&mut self, from: TextureId) {
        self.textures.share_palette(&mut Hardware3d, from);
    }

    /// Runs `f` on the memory of a texture or palette. Meanwhile, the 3D engine cannot use the
    /// banks, so do this during a vertical blank or before anything is drawn.
    ///
    /// # Panics
    ///
    /// Panics if the range is not in the banks for textures and palettes.
    pub fn access<T>(&mut self, memory: Range<u32>, f: impl FnOnce(&[VramCell<u16>]) -> T) -> T {
        if memory.is_empty() {
            return f(&[]);
        }
        let last = memory.end - 1;
        let [first, last] = [memory.start, last].map(|addr| {
            TextureBank::from_address(addr).expect("the memory is not in a bank for textures")
        });
        let banks = TextureBank::ALL.into_iter().filter(|bank| (first..=last).contains(bank));
        for bank in banks.clone() {
            assert!(self.banks.contains(bank), "the memory is not in a bank for textures");
            self.banks.map(bank, false);
        }
        let result = f(vram(memory.start, memory.len() / 2));
        for bank in banks {
            self.banks.map(bank, true);
        }
        result
    }
}

fn write_colors(cells: &[VramCell<u16>], colors: &[Color]) {
    for (cell, color) in cells.iter().zip(colors) {
        cell.set(color.0);
    }
}

impl Geometry for Gl {
    #[inline]
    fn command(&mut self, command: Command, params: &[u32]) {
        Hardware3d.command(command, params);
    }
}

impl gl2d::Target for Gl {
    fn bind_texture(&mut self, texture: Option<TextureId>) {
        self.textures.bind(&mut Hardware3d, texture);
    }

    fn set_features(&mut self, enable: Features, disable: Features) {
        self.enable(enable);
        self.disable(disable);
    }
}
