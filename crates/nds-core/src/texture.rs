// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Textures, their palettes, and where they are in video memory.
//!
//! [`TextureTable`] decides where data goes and selects it in the geometry engine. It returns an
//! [`Upload`] for whoever can write to video memory.

use crate::{
    fixed::Fx32,
    gx::{Command, Geometry, TextureFormat, TextureParams, TextureSize},
};
use alloc::vec::Vec;
use core::{num::NonZeroU16, ops::Range};

/// One more than the number of textures that can exist, plus one for "no texture".
pub const MAX_TEXTURES: usize = 2048;

/// Bank of video memory that can hold textures (A to D) or their palettes (E to G).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum TextureBank {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
}

impl TextureBank {
    const ALL: [Self; 7] = [Self::A, Self::B, Self::C, Self::D, Self::E, Self::F, Self::G];

    /// Where the processor sees the bank while the display hardware does not use it.
    #[doc(alias = "vramGetBank")]
    pub const fn addresses(self) -> Range<u32> {
        let (start, len) = match self {
            Self::A => (0x0680_0000, 0x2_0000),
            Self::B => (0x0682_0000, 0x2_0000),
            Self::C => (0x0684_0000, 0x2_0000),
            Self::D => (0x0686_0000, 0x2_0000),
            Self::E => (0x0688_0000, 0x1_0000),
            Self::F => (0x0689_0000, 0x4000),
            Self::G => (0x0689_4000, 0x4000),
        };
        start..start + len
    }

    /// Bank that holds an address of [`Self::addresses`].
    pub fn from_address(addr: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|bank| bank.addresses().contains(&addr))
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Number of a texture in its [`TextureTable`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TextureId(NonZeroU16);

impl TextureId {
    pub const fn number(self) -> u16 {
        self.0.get()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TextureError {
    /// No texture is selected.
    NotBound,
    /// No bank has enough space.
    OutOfMemory,
    /// The palette would be too far back in video memory for a texture with 4 colors.
    OutOfReach,
}

impl core::fmt::Display for TextureError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::NotBound => "no texture is selected",
            Self::OutOfMemory => "not enough video memory for the texture",
            Self::OutOfReach => "a texture with 4 colors cannot reach its palette",
        })
    }
}

impl core::error::Error for TextureError {}

/// Where data has to be written, as addresses of [`TextureBank::addresses`].
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Upload {
    pub data: Range<u32>,
    /// Colors and modes of each block of a compressed texture. Empty for others.
    pub block_info: Range<u32>,
}

/// Hands out the lowest free address that fits.
#[derive(Clone, Debug)]
struct Space {
    /// Free ranges in ascending order that do not touch.
    free: Vec<Range<u32>>,
}

impl Space {
    fn new(range: Range<u32>) -> Self {
        Self { free: Vec::from([range]) }
    }

    /// First fitting address from `addr` on that is in none of the banks in `excluded`.
    fn find(&self, mut addr: u32, size: u32, align: u32, excluded: u8) -> Option<u32> {
        loop {
            addr = addr.next_multiple_of(align);
            let block = self.free.iter().find(|block| block.end > addr)?;
            if addr < block.start {
                addr = block.start;
            } else if block.end - addr < size {
                addr = block.end;
            } else {
                let mut banks = TextureBank::ALL.into_iter().filter(|b| excluded & b.bit() != 0);
                let overlap = banks.find_map(|bank| {
                    let bank = bank.addresses();
                    (bank.start < addr + size && addr < bank.end).then_some(bank.end)
                });
                match overlap {
                    Some(end) => addr = end,
                    None => return Some(addr),
                }
            }
        }
    }

    /// Takes a range that [`Self::find`] found.
    fn take(&mut self, addr: u32, size: u32) -> Range<u32> {
        let taken = addr..addr + size;
        let index = self.free.partition_point(|block| block.end <= addr);
        let block = self.free[index].clone();
        let rest = [block.start..taken.start, taken.end..block.end];
        self.free.splice(index..=index, rest.into_iter().filter(|r| !r.is_empty()));
        taken
    }

    fn release(&mut self, range: Range<u32>) {
        if range.is_empty() {
            return;
        }
        let index = self.free.partition_point(|block| block.end < range.start);
        let mut merged = range;
        let mut end = index;
        while let Some(block) = self.free.get(end).filter(|block| block.start <= merged.end) {
            merged = merged.start.min(block.start)..merged.end.max(block.end);
            end += 1;
        }
        self.free.splice(index..end, [merged]);
    }
}

/// Entries with numbers from 1 on. The number that became free last is used first.
#[derive(Clone, Debug)]
struct Slots<T> {
    entries: Vec<Option<T>>,
    unused: Vec<u16>,
}

impl<T> Slots<T> {
    const fn new() -> Self {
        Self { entries: Vec::new(), unused: Vec::new() }
    }

    fn get(&self, number: u16) -> Option<&T> {
        self.entries.get(usize::from(number).checked_sub(1)?)?.as_ref()
    }

    fn get_mut(&mut self, number: u16) -> Option<&mut T> {
        self.entries.get_mut(usize::from(number).checked_sub(1)?)?.as_mut()
    }

    fn insert(&mut self, entry: T) -> u16 {
        let number = self.unused.pop().unwrap_or_else(|| {
            self.entries.push(None);
            self.entries.len() as u16
        });
        self.entries[usize::from(number) - 1] = Some(entry);
        number
    }

    fn remove(&mut self, number: u16) -> Option<T> {
        let entry = self.entries.get_mut(usize::from(number).checked_sub(1)?)?.take()?;
        self.unused.push(number);
        Some(entry)
    }

    fn live(&self) -> usize {
        self.entries.len() - self.unused.len()
    }
}

#[doc(alias = "gl_texture_data")]
#[derive(Clone, Default, Debug)]
struct Texture {
    memory: Upload,
    /// Parameter of [`Command::TexFormat`].
    format: u32,
    /// Number of the palette, or 0.
    palette: u16,
}

#[doc(alias = "gl_palette_data")]
#[derive(Clone, Debug)]
struct Palette {
    memory: Range<u32>,
    /// Parameter of [`Command::PalFormat`].
    address: u32,
    users: u32,
}

/// Textures and palettes, and which of them are selected.
#[doc(alias = "gl_hidden_globals")]
#[derive(Clone, Debug)]
pub struct TextureTable {
    textures: Slots<Texture>,
    palettes: Slots<Palette>,
    texture_space: Space,
    palette_space: Space,
    active_texture: u16,
    active_palette: u16,
    mapped: u8,
    locked: u8,
    /// Offsets of banks F and G in the memory for palettes.
    small_bank_offsets: [u32; 2],
}

impl TextureTable {
    /// `banks` are the ones that hold textures and palettes. Banks A to D have to be mapped to
    /// the texture slots 0 to 3 in this order, and bank E to the first palette slot.
    /// `small_bank_slots` are the palette slots of banks F and G (0, 1, 4 or 5).
    pub fn new(banks: impl IntoIterator<Item = TextureBank>, small_bank_slots: [u8; 2]) -> Self {
        let (texture_space, palette_space) = Self::spaces();
        Self {
            textures: Slots::new(),
            palettes: Slots::new(),
            texture_space,
            palette_space,
            active_texture: 0,
            active_palette: 0,
            mapped: banks.into_iter().fold(0, |mask, bank| mask | bank.bit()),
            locked: 0,
            small_bank_offsets: small_bank_slots.map(|slot| u32::from(slot) * 0x4000),
        }
    }

    fn spaces() -> (Space, Space) {
        let [a, d, e, g] =
            [TextureBank::A, TextureBank::D, TextureBank::E, TextureBank::G].map(|b| b.addresses());
        (Space::new(a.start..d.end), Space::new(e.start..g.end))
    }

    /// Forgets all textures and palettes.
    #[doc(alias = "glResetTextures")]
    pub fn reset(&mut self) {
        self.textures = Slots::new();
        self.palettes = Slots::new();
        (self.texture_space, self.palette_space) = Self::spaces();
        self.active_texture = 0;
        self.active_palette = 0;
    }

    /// Keeps new textures and palettes out of a bank.
    #[doc(alias = "glLockVRAMBank")]
    pub fn lock_bank(&mut self, bank: TextureBank) {
        self.locked |= bank.bit();
    }

    #[doc(alias = "glUnlockVRAMBank")]
    pub fn unlock_bank(&mut self, bank: TextureBank) {
        self.locked &= !bank.bit();
    }

    /// Adds a texture without an image. Returns `None` if there are too many.
    #[doc(alias = "glGenTextures")]
    pub fn create(&mut self) -> Option<TextureId> {
        if self.textures.live() + 2 >= MAX_TEXTURES {
            return None;
        }
        NonZeroU16::new(self.textures.insert(Texture::default())).map(TextureId)
    }

    /// Removes a texture, and its palette if no other texture uses it.
    #[doc(alias = "glDeleteTextures")]
    pub fn delete(&mut self, gx: &mut impl Geometry, id: TextureId) {
        self.remove_palette(gx, id.number());
        let Some(texture) = self.textures.remove(id.number()) else { return };
        self.texture_space.release(texture.memory.block_info);
        self.texture_space.release(texture.memory.data);
        if self.active_texture == id.number() {
            gx.command(Command::TexFormat, &[0]);
            self.active_texture = 0;
        }
    }

    /// The selected texture.
    pub fn active(&self) -> Option<TextureId> {
        NonZeroU16::new(self.active_texture).map(TextureId)
    }

    /// Selects a texture and its palette for the next polygons.
    #[doc(alias = "glBindTexture")]
    pub fn bind(&mut self, gx: &mut impl Geometry, id: Option<TextureId>) {
        let number = id.map_or(0, TextureId::number);
        if self.active_texture == number {
            return;
        }
        let (number, format, palette) = match self.textures.get(number) {
            Some(texture) => (number, texture.format, texture.palette),
            None => (0, 0, 0),
        };
        self.active_texture = number;
        gx.command(Command::TexFormat, &[format]);
        self.select_palette(gx, palette);
    }

    fn select_palette(&mut self, gx: &mut impl Geometry, number: u16) {
        self.active_palette = number;
        let address = self.palettes.get(number).map_or(0, |palette| palette.address);
        gx.command(Command::PalFormat, &[address]);
    }

    /// Sets the image format of the selected texture and finds space for it.
    ///
    /// An image with the same size in memory takes the place of the previous one.
    /// [`TextureFormat::None`] only removes the previous image.
    #[doc(alias = "glTexImage2D")]
    pub fn set_image(
        &mut self,
        gx: &mut impl Geometry,
        format: TextureFormat,
        width: TextureSize,
        height: TextureSize,
        params: TextureParams,
    ) -> Result<Upload, TextureError> {
        let texture = self.textures.get_mut(self.active_texture).ok_or(TextureError::NotBound)?;
        let texels = width.texels() * height.texels();
        let size = match format {
            // The rest of the 3 bits per texel is in another bank.
            TextureFormat::Compressed => texels / 4,
            _ => texels * format.bits_per_texel() / 8,
        };

        let old_bits = TextureFormat::from_hardware(texture.format >> 26 & 7).bits_per_texel();
        let old = &texture.memory;
        if old.data.len() != size as usize || old_bits != format.bits_per_texel() {
            let old = core::mem::take(&mut texture.memory);
            texture.format = 0;
            self.texture_space.release(old.block_info);
            self.texture_space.release(old.data);
        }
        if size == 0 {
            return Ok(Upload::default());
        }

        if texture.memory.data.is_empty() {
            let excluded = !self.mapped | self.locked;
            let space = &mut self.texture_space;
            texture.memory = if format == TextureFormat::Compressed {
                let (data, info) =
                    find_compressed(space, size, excluded).ok_or(TextureError::OutOfMemory)?;
                Upload { data: space.take(data, size), block_info: space.take(info, size / 2) }
            } else {
                let start = TextureBank::A.addresses().start;
                let data = space.find(start, size, 8, excluded).ok_or(TextureError::OutOfMemory)?;
                Upload { data: space.take(data, size), block_info: 0..0 }
            };
        }
        let format = match format {
            TextureFormat::Rgb => TextureFormat::Rgba,
            other => other,
        };
        texture.format = (width as u32) << 20
            | (height as u32) << 23
            | (format as u32) << 26
            | (texture.memory.data.start >> 3 & 0xffff);
        let upload = texture.memory.clone();
        self.set_params(gx, params);
        Ok(upload)
    }

    /// Changes how the selected texture repeats and how its coordinates are calculated.
    #[doc(alias = "glTexParameter")]
    pub fn set_params(&mut self, gx: &mut impl Geometry, params: TextureParams) {
        let format = self.textures.get_mut(self.active_texture).map_or(0, |texture| {
            texture.format = texture.format & 0x1ff0_ffff | params.bits();
            texture.format
        });
        gx.command(Command::TexFormat, &[format]);
    }

    /// Parameter of [`Command::TexFormat`] for the selected texture, or 0.
    #[doc(alias = "glGetTexParameter")]
    pub fn format_word(&self) -> u32 {
        self.textures.get(self.active_texture).map_or(0, |texture| texture.format)
    }

    /// Where the image of a texture is, if it has one.
    #[doc(alias = "glGetTexturePointer")]
    pub fn image(&self, id: TextureId) -> Option<&Upload> {
        let memory = &self.textures.get(id.number())?.memory;
        (!memory.data.is_empty()).then_some(memory)
    }

    /// Sets a position in the selected texture, where 1 is its width or height. Does nothing
    /// without a texture.
    #[doc(alias("glTexCoord2f32", "glTexCoord2f"))]
    pub fn tex_coord(&self, gx: &mut impl Geometry, u: Fx32, v: Fx32) {
        if let Some(texture) = self.textures.get(self.active_texture) {
            let scale = |shift: u32| Fx32::from_int(8 << (texture.format >> shift & 7));
            gx.tex_coord((u * scale(20)).to_t16(), (v * scale(23)).to_t16());
        }
    }

    /// Gives the selected texture a new palette and finds space for it. With 0 colors, this only
    /// removes the previous one. Set the image first, because its format decides where the
    /// palette can be.
    #[doc(alias = "glColorTableEXT")]
    pub fn set_palette(
        &mut self,
        gx: &mut impl Geometry,
        colors: u16,
    ) -> Result<Range<u32>, TextureError> {
        let texture = self.textures.get(self.active_texture).ok_or(TextureError::NotBound)?;
        let format = TextureFormat::from_hardware(texture.format >> 26 & 7);
        self.remove_palette(gx, self.active_texture);
        if colors == 0 {
            return Ok(0..0);
        }
        let shift = match format {
            TextureFormat::Palette4 => 3,
            TextureFormat::None if colors <= 4 => 3,
            _ => 4,
        };
        let size = u32::from(colors) * 2;
        match self.find_palette(size, shift) {
            Ok((start, address)) => {
                let memory = self.palette_space.take(start, size);
                let palette = Palette { memory: memory.clone(), address, users: 1 };
                let number = self.palettes.insert(palette);
                if let Some(texture) = self.textures.get_mut(self.active_texture) {
                    texture.palette = number;
                }
                self.select_palette(gx, number);
                Ok(memory)
            }
            Err(error) => {
                self.select_palette(gx, 0);
                Err(error)
            }
        }
    }

    /// Finds the position in video memory and the parameter of [`Command::PalFormat`].
    fn find_palette(&self, size: u32, shift: u32) -> Result<(u32, u32), TextureError> {
        let excluded = !self.mapped | self.locked;
        let start = TextureBank::E.addresses().start;
        let start = self
            .palette_space
            .find(start, size, 1 << shift, excluded)
            .ok_or(TextureError::OutOfMemory)?;
        let bank = TextureBank::from_address(start).ok_or(TextureError::OutOfMemory)?;
        let offset = match bank {
            TextureBank::F => self.small_bank_offsets[0],
            TextureBank::G => self.small_bank_offsets[1],
            _ => 0,
        };
        let address = (start - bank.addresses().start + offset) >> shift;
        if shift == 3 && address >= 0x2000 {
            return Err(TextureError::OutOfReach);
        }
        Ok((start, address))
    }

    /// Lets the selected texture use the palette of another one.
    #[doc(alias = "glAssignColorTable")]
    pub fn share_palette(&mut self, gx: &mut impl Geometry, from: TextureId) {
        if self.active_texture == 0 || self.active_texture == from.number() {
            return;
        }
        // The palette stays if both already share it.
        let number = self.textures.get(from.number()).map_or(0, |texture| texture.palette);
        if let Some(palette) = self.palettes.get_mut(number) {
            palette.users += 1;
        }
        self.remove_palette(gx, self.active_texture);
        if let Some(texture) = self.textures.get_mut(self.active_texture) {
            texture.palette = number;
        }
        self.select_palette(gx, number);
    }

    fn remove_palette(&mut self, gx: &mut impl Geometry, texture: u16) {
        let Some(texture) = self.textures.get_mut(texture) else { return };
        let number = core::mem::take(&mut texture.palette);
        let Some(palette) = self.palettes.get_mut(number) else { return };
        palette.users -= 1;
        if palette.users == 0 {
            let memory = palette.memory.clone();
            self.palettes.remove(number);
            self.palette_space.release(memory);
            if self.active_palette == number {
                self.select_palette(gx, 0);
            }
        }
    }

    /// Where the selected palette is.
    #[doc(alias = "glGetColorTableEXT")]
    pub fn palette(&self) -> Option<Range<u32>> {
        Some(self.palettes.get(self.active_palette)?.memory.clone())
    }

    /// Where some colors of the selected palette are, if it has all of them.
    #[doc(alias = "glColorSubTableEXT")]
    pub fn palette_part(&self, colors: Range<u16>) -> Option<Range<u32>> {
        let memory = self.palette()?;
        let part =
            memory.start + u32::from(colors.start) * 2..memory.start + u32::from(colors.end) * 2;
        (!part.is_empty() && part.end <= memory.end).then_some(part)
    }

    /// Parameter of [`Command::PalFormat`] for the selected palette.
    #[doc(alias("glGetColorTableParameterEXT", "GL_COLOR_TABLE_FORMAT_EXT"))]
    pub fn palette_address(&self) -> Option<u32> {
        Some(self.palettes.get(self.active_palette)?.address)
    }

    /// Number of colors of the selected palette.
    #[doc(alias = "GL_COLOR_TABLE_WIDTH_EXT")]
    pub fn palette_len(&self) -> Option<usize> {
        Some(self.palettes.get(self.active_palette)?.memory.len() / 2)
    }
}

/// Finds space for the texels of a compressed texture and for the information about its blocks.
///
/// The texels are in bank A or C. The hardware takes the information from the same position in
/// the first or second half of bank B.
fn find_compressed(space: &Space, size: u32, excluded: u8) -> Option<(u32, u32)> {
    let b = TextureBank::B.addresses();
    let half = b.start + 0x1_0000;
    let mut from = b.start;
    loop {
        let info = space.find(from, size / 2, 4, excluded)?;
        if info + size / 2 > b.end {
            return None;
        }
        if info < half && info + size / 2 > half {
            from = half;
            continue;
        }
        let texels = if info < half {
            TextureBank::A.addresses().start + (info - b.start) * 2
        } else {
            TextureBank::C.addresses().start + (info - half) * 2
        };
        let found = space.find(texels, size, 8, excluded)?;
        if found == texels {
            return Some((texels, info));
        }
        let next = info + (found - texels) / 2;
        // Bank C may have space even if the search in bank A ended after it.
        from = if info < half { next.min(half) } else { next };
    }
}

#[cfg(test)]
mod tests;
