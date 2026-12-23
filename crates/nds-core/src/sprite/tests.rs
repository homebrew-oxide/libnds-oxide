// SPDX-License-Identifier: Zlib

use super::*;
use crate::test_util::fnv;
use alloc::vec::Vec;

const SIZES: [SpriteSize; 12] = [
    SpriteSize::S8x8,
    SpriteSize::S16x16,
    SpriteSize::S32x32,
    SpriteSize::S64x64,
    SpriteSize::S16x8,
    SpriteSize::S32x8,
    SpriteSize::S32x16,
    SpriteSize::S64x32,
    SpriteSize::S8x16,
    SpriteSize::S8x32,
    SpriteSize::S16x32,
    SpriteSize::S32x64,
];

const FORMATS: [SpriteFormat; 3] =
    [SpriteFormat::Colors16, SpriteFormat::Colors256, SpriteFormat::Bitmap];

const MAPPINGS: [SpriteMapping; 9] = [
    SpriteMapping::Linear32,
    SpriteMapping::Linear64,
    SpriteMapping::Linear128,
    SpriteMapping::Linear256,
    SpriteMapping::Grid,
    SpriteMapping::LinearBitmap128,
    SpriteMapping::LinearBitmap256,
    SpriteMapping::GridBitmap128,
    SpriteMapping::GridBitmap256,
];

fn random_numbers() -> impl FnMut(u32) -> u32 {
    let mut seed = 1_u32;
    move |limit| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % limit
    }
}

// The hashes come from the same random calls to upstream's functions.

#[test]
fn matches_upstream() {
    let mut random = random_numbers();
    let mut log = Vec::new();
    for (i, mapping) in MAPPINGS.into_iter().enumerate() {
        log.push(mapping.display_bits().bits() as i32);
        for _ in 0..200 {
            let mut offset = random(0x2_0000) & !31;
            if i != 4 && i < 7 {
                offset %= 1024 * mapping.step();
            }
            // Upstream mixes up tiles and bitmaps here.
            let like = if i == 4 { SpriteMapping::GridBitmap128 } else { mapping };
            log.push(like.index(offset).into());
        }
    }
    assert_eq!(fnv(log), 0x6253_68f5);

    let mut log = Vec::new();
    for _ in 0..300 {
        let format = FORMATS[random(3) as usize];
        let matrix = (random(2) != 0).then(|| random(32) as u8);
        let (x, y) = (random(600) as i32 - 100, random(400) as i32 - 100);
        let (priority, palette) = (random(4) as u8, random(16) as u8);
        let (size, graphics) = (SIZES[random(12) as usize], random(1024) as u16);
        let (double_size, horizontal, vertical, mosaic) =
            (random(2) != 0, random(2) != 0, random(2) != 0, random(2) != 0);
        let attributes = Attributes::new(&Sprite {
            x,
            y,
            priority,
            palette,
            size,
            format,
            graphics,
            mode: SpriteMode::Normal,
            transform: match matrix {
                Some(matrix) => SpriteTransform::Affine { matrix, double_size },
                None => SpriteTransform::Flip { horizontal, vertical },
            },
            mosaic,
        });
        log.extend(attributes.0.map(i32::from));
    }
    let mut table = SpriteTable::new();
    table.rotate_scale(3, Angle::from_raw(5000), (Fx8::from_raw(300), Fx8::from_raw(-200)));
    log.extend(table.as_halfwords()[12..16].iter().map(|entry| i32::from(entry[3])));
    assert_eq!(fnv(log), 0x0f20_28cb);

    let mut log = Vec::new();
    let mut allocator = GraphicsAllocator::new(SpriteMapping::Linear128, 0x2_0000);
    let mut live = [const { None }; 200];
    for _ in 0..20_000 {
        let slot = &mut live[random(200) as usize];
        if let Some(graphics) = slot.take() {
            allocator.free(graphics);
            log.push(1);
        } else {
            let (size, format) = (random(12) as usize, random(3) as usize);
            *slot = allocator.allocate(SIZES[size], FORMATS[format]);
            log.push(slot.as_ref().map_or(-1, |graphics| graphics.start as i32));
        }
    }
    assert_eq!(fnv(log), 0xa9c5_67f8);
}

#[test]
fn keeps_other_attributes() {
    let mut table = SpriteTable::new();
    table.set_matrix(1, [1, 2, 3, 4].map(Fx8::from_raw));
    table.update(5, |sprite| {
        sprite.set_position(-1, 300);
        sprite.set_graphics(SpriteSize::S64x32, SpriteFormat::Bitmap, 7);
        sprite.set_priority(2);
        sprite.set_palette(15);
    });
    assert_eq!(table.get(5).0, [0x4e2c, 0xc1ff, 0xf807]);
    assert_eq!(table.as_halfwords()[4..8].iter().map(|entry| entry[3]).max(), Some(4));

    table.update(5, |sprite| {
        sprite.set_graphics(SpriteSize::S8x8, SpriteFormat::Colors256, 7);
        sprite.set_hidden(false);
    });
    assert_eq!(table.get(5).0, [0x202c, 0x01ff, 0xf807]);
    let affine = SpriteTransform::Affine { matrix: 31, double_size: false };
    table.update(5, |sprite| {
        sprite.set_transform(affine);
        sprite.set_hidden(true);
        sprite.set_mosaic(true);
    });
    assert_eq!(table.get(5).0, [0x312c, 0x3fff, 0xf807]);
    table.hide(0..SPRITES);
    assert_eq!(table.get(5).0, [0x0200, 0x3fff, 0xf807]);

    let flip = |horizontal| SpriteTransform::Flip { horizontal, vertical: false };
    table.update(5, |sprite| sprite.set_transform(flip(true)));
    assert_eq!(table.get(5).0, [0x0200, 0x11ff, 0xf807]);
    table.update(5, |sprite| {
        sprite.set_transform(SpriteTransform::Affine { matrix: 0, double_size: true });
        sprite.set_transform(flip(false));
    });
    assert_eq!(table.get(5).0, [0, 0x01ff, 0xf807]);
}

#[test]
fn graphics_of_all_mappings_for_tiles() {
    for mapping in &MAPPINGS[..7] {
        for index in 0..1024 {
            assert_eq!(mapping.index(mapping.offset(index)), index, "{mapping:?}");
        }
    }
}

#[test]
fn stays_within_the_mapped_memory() {
    let mut allocator = GraphicsAllocator::new(SpriteMapping::Linear128, 0x4000);
    let big = allocator.allocate(SpriteSize::S64x64, SpriteFormat::Bitmap);
    assert_eq!(big, Some(0..0x2000));
    assert_eq!(allocator.allocate(SpriteSize::S8x8, SpriteFormat::Colors16), Some(0x2000..0x2080));
    assert_eq!(allocator.allocate(SpriteSize::S64x64, SpriteFormat::Bitmap), None);
    allocator.free(0..0x2000);
    assert_eq!(allocator.fragments(), 2);
    allocator.reset();
    assert_eq!(allocator.fragments(), 1);
}
