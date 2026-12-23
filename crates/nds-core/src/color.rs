// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)

/// Color with 5 bits per channel, red in the lowest bits. The highest bit makes a pixel of a
/// bitmap opaque.
#[doc(alias = "rgb")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
#[repr(transparent)]
pub struct Color(pub u16);

impl Color {
    pub const BLACK: Self = Self(0);
    pub const WHITE: Self = Self(0x7fff);
    /// Bit that makes a pixel opaque.
    pub const OPAQUE: u16 = 1 << 15;

    /// Color from channels between 0 and 31.
    #[doc(alias("RGB15", "RGB5"))]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(r as u16 & 31 | (g as u16 & 31) << 5 | (b as u16 & 31) << 10)
    }

    /// Color from channels between 0 and 255.
    #[doc(alias = "RGB8")]
    pub const fn rgb8(r: u8, g: u8, b: u8) -> Self {
        Self::rgb(r >> 3, g >> 3, b >> 3)
    }

    /// Pixel of a bitmap, from channels between 0 and 31.
    #[doc(alias = "ARGB16")]
    pub const fn argb(opaque: bool, r: u8, g: u8, b: u8) -> Self {
        let color = Self::rgb(r, g, b);
        if opaque { color.opaque() } else { color }
    }

    pub const fn opaque(self) -> Self {
        Self(self.0 | Self::OPAQUE)
    }

    /// Red, green and blue between 0 and 31.
    pub const fn channels(self) -> [u8; 3] {
        [self.0 as u8 & 31, (self.0 >> 5) as u8 & 31, (self.0 >> 10) as u8 & 31]
    }
}

impl From<Color> for u16 {
    fn from(color: Color) -> u16 {
        color.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_channels() {
        assert_eq!(Color::rgb(1, 2, 3).0, 0x0c41);
        assert_eq!(Color::rgb8(255, 0, 8).0, 0x041f);
        assert_eq!(Color::argb(true, 0, 0, 31).0, 0xfc00);
        assert_eq!(Color(0x8c41).channels(), [1, 2, 3]);
    }
}
