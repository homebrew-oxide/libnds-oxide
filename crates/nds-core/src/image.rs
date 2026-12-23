// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Pictures in main memory.

use crate::color::Color;
use alloc::vec::Vec;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Pixels {
    /// Numbers of colors in a palette
    Indexed {
        indices: Vec<u8>,
        palette: Vec<Color>,
    },
    /// Red, green and blue
    #[doc(alias = "RGB_24")]
    Rgb24(Vec<[u8; 3]>),
    Colors(Vec<Color>),
}

/// Picture with rows from top to bottom.
#[doc(alias = "sImage")]
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Pixels,
}

impl Image {
    /// The picture as opaque colors. Pixels with the number `transparent` become transparent.
    /// Numbers without a color are black.
    #[doc(alias("image8to16", "image8to16trans", "image24to16"))]
    pub fn into_colors(self, transparent: Option<u8>) -> Self {
        let colors = match self.pixels {
            Pixels::Indexed { indices, palette } => {
                let color = |index: u8| {
                    let color = palette.get(usize::from(index)).copied().unwrap_or_default();
                    if Some(index) == transparent { color } else { color.opaque() }
                };
                indices.into_iter().map(color).collect()
            }
            Pixels::Rgb24(pixels) => {
                pixels.into_iter().map(|[r, g, b]| Color::rgb8(r, g, b).opaque()).collect()
            }
            Pixels::Colors(colors) => colors,
        };
        Self { pixels: Pixels::Colors(colors), ..self }
    }

    /// Sorts the pixels of an indexed picture into tiles of 8 by 8 pixels. Other pictures, and
    /// those with incomplete tiles, stay as they are. Returns whether the picture has tiles now.
    #[doc(alias = "imageTileData")]
    pub fn sort_into_tiles(&mut self) -> bool {
        let Pixels::Indexed { indices, .. } = &mut self.pixels else { return false };
        let (width, height) = (self.width, self.height);
        if width % 8 != 0 || height % 8 != 0 || indices.len() != width * height || width == 0 {
            return false;
        }
        let mut tiles = Vec::with_capacity(indices.len());
        for band in indices.chunks_exact(width * 8) {
            for x in (0..width).step_by(8) {
                for row in band.chunks_exact(width) {
                    tiles.extend_from_slice(&row[x..x + 8]);
                }
            }
        }
        *indices = tiles;
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PcxError {
    /// Only files with 8 bits per pixel are supported.
    UnsupportedDepth(u8),
    BadSize,
    Truncated,
    /// The palette does not follow the pixels.
    NoPalette,
}

impl core::fmt::Display for PcxError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnsupportedDepth(bits) => write!(f, "PCX files with {bits} bits per pixel"),
            Self::BadSize => f.write_str("the PCX file has an impossible size"),
            Self::Truncated => f.write_str("the PCX file ends too early"),
            Self::NoPalette => f.write_str("the PCX file has no palette"),
        }
    }
}

impl core::error::Error for PcxError {}

/// Reads a PCX file with 256 colors.
#[doc(alias("loadPCX", "PCXHeader"))]
pub fn load_pcx(file: &[u8]) -> Result<Image, PcxError> {
    let (header, data) = file.split_at_checked(128).ok_or(PcxError::Truncated)?;
    if header[3] != 8 {
        return Err(PcxError::UnsupportedDepth(header[3]));
    }
    let field =
        |offset: usize| usize::from(u16::from_le_bytes([header[offset], header[offset + 1]]));
    let size = |min, max| (field(max) + 1).checked_sub(field(min)).filter(|size| *size > 0);
    let width = size(4, 8).ok_or(PcxError::BadSize)?;
    let height = size(6, 10).ok_or(PcxError::BadSize)?;
    let row_len = field(66);

    let mut indices = Vec::new();
    let mut data = data.iter();
    for y in 0..height {
        let mut left = row_len;
        while left > 0 {
            let byte = *data.next().ok_or(PcxError::Truncated)?;
            // A run ends with the row, even if it is longer.
            let (value, count) = match byte {
                0xc0.. => (*data.next().ok_or(PcxError::Truncated)?, usize::from(byte - 0xc0)),
                _ => (byte, 1),
            };
            indices.extend(core::iter::repeat_n(value, count.min(left)));
            left -= count.min(left);
        }
        // Rows can have padding.
        indices.resize((y + 1) * width, 0);
    }

    if data.next() != Some(&0x0c) {
        return Err(PcxError::NoPalette);
    }
    let palette = data.as_slice().as_chunks().0;
    if palette.len() < 256 {
        return Err(PcxError::Truncated);
    }
    let round = |channel: u8| channel.saturating_add(4);
    let palette =
        palette[..256].iter().map(|&[r, g, b]| Color::rgb8(round(r), round(g), round(b))).collect();
    Ok(Image { width, height, pixels: Pixels::Indexed { indices, palette } })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn pcx(width: u16, row_len: u16, rows: &[u8]) -> Vec<u8> {
        let mut file = vec![0; 128];
        file[3] = 8;
        file[4] = 1;
        file[8..10].copy_from_slice(&width.to_le_bytes());
        file[10] = 1;
        file[66..68].copy_from_slice(&row_len.to_le_bytes());
        file.extend(rows);
        file.push(0x0c);
        file.extend((0..=255).flat_map(|i| [i, 0, 255 - i]));
        file
    }

    #[test]
    fn loads_pcx_files() {
        // Two rows with 3 pixels and a byte of padding
        let file = pcx(3, 4, &[1, 0xc3, 2, 0xc1, 0xff, 0xc9, 7]);
        let image = load_pcx(&file).unwrap();
        assert_eq!((image.width, image.height), (3, 2));
        let Pixels::Indexed { indices, palette } = image.pixels else { panic!() };
        assert_eq!(indices, [1, 2, 2, 0xff, 7, 7]);
        assert_eq!(palette[3], Color::rgb(0, 0, 31));
        assert_eq!(palette[4], Color::rgb(1, 0, 31));
        assert_eq!(palette[255], Color::rgb(31, 0, 0));
    }

    #[test]
    fn rejects_bad_pcx_files() {
        let file = pcx(3, 4, &[1, 0xc3, 2, 0xc4, 3]);
        assert_eq!(load_pcx(&file[..100]), Err(PcxError::Truncated));
        assert_eq!(load_pcx(&file[..file.len() - 1]), Err(PcxError::Truncated));
        assert_eq!(load_pcx(&pcx(3, 5, &[0xc5, 0, 0xc5, 0, 0])), Err(PcxError::NoPalette));
        let mut other = file.clone();
        other[3] = 1;
        assert_eq!(load_pcx(&other), Err(PcxError::UnsupportedDepth(1)));
        other[3] = 8;
        other[4] = 9;
        assert_eq!(load_pcx(&other), Err(PcxError::BadSize));
    }

    #[test]
    fn converts_pixels() {
        let palette = vec![Color::rgb(1, 0, 0), Color::rgb(2, 0, 0)];
        let pixels = Pixels::Indexed { indices: vec![0, 1, 9], palette };
        let image = Image { width: 3, height: 1, pixels };
        let colors = |image: Image| match image.pixels {
            Pixels::Colors(colors) => colors.iter().map(|color| color.0).collect::<Vec<_>>(),
            _ => panic!(),
        };
        assert_eq!(colors(image.clone().into_colors(None)), [0x8001, 0x8002, 0x8000]);
        assert_eq!(colors(image.into_colors(Some(1))), [0x8001, 2, 0x8000]);
        let image = Image { width: 1, height: 1, pixels: Pixels::Rgb24(vec![[255, 16, 7]]) };
        assert_eq!(colors(image.into_colors(None)), [0x805f]);
    }

    #[test]
    fn sorts_pixels_into_tiles() {
        let indices = (0..16 * 16).map(|i| i as u8).collect();
        let pixels = Pixels::Indexed { indices, palette: Vec::new() };
        let mut image = Image { width: 16, height: 16, pixels };
        assert!(image.sort_into_tiles());
        let Pixels::Indexed { indices, .. } = &image.pixels else { panic!() };
        assert_eq!(indices[..9], [0, 1, 2, 3, 4, 5, 6, 7, 16]);
        assert_eq!((indices[64], indices[128], indices[255]), (8, 128, 255));
        image.width = 12;
        assert!(!image.sort_into_tiles());
    }
}
