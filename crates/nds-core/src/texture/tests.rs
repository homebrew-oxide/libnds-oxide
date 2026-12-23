use super::*;
use crate::test_util::fnv;
use alloc::vec::Vec;

#[derive(Default)]
struct Log(Vec<i32>);

impl Geometry for Log {
    fn command(&mut self, command: Command, params: &[u32]) {
        self.0.push(command as i32);
        self.0.extend(params.iter().map(|&param| param as i32));
    }
}

const FORMATS: [TextureFormat; 8] = [
    TextureFormat::A3I5,
    TextureFormat::Palette4,
    TextureFormat::Palette16,
    TextureFormat::Palette256,
    TextureFormat::Compressed,
    TextureFormat::A5I3,
    TextureFormat::Rgba,
    TextureFormat::Rgb,
];

const SIZES: [TextureSize; 6] = [
    TextureSize::S8,
    TextureSize::S16,
    TextureSize::S32,
    TextureSize::S64,
    TextureSize::S128,
    TextureSize::S256,
];

fn all_but_d() -> TextureTable {
    TextureTable::new(TextureBank::ALL.into_iter().filter(|&b| b != TextureBank::D), [4, 5])
}

/// Repeats random calls that were made to upstream's functions, and compares the state and all
/// register writes after each of them.
#[test]
fn matches_upstream() {
    let mut seed = 1_u32;
    let mut random = move |limit: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % limit
    };
    let mut table = all_but_d();
    let mut names = [None; 24];
    let mut log = Vec::new();
    for _ in 0..20_000 {
        let op = random(16);
        let k = random(24) as usize;
        let mut gx = Log::default();
        let result = match op {
            0..2 => {
                names[k] = names[k].or_else(|| table.create());
                names[k].map_or(0, |id| i32::from(id.number()))
            }
            2 => {
                if let Some(id) = names[k].take() {
                    table.delete(&mut gx, id);
                }
                0
            }
            3..7 => {
                table.bind(&mut gx, names[k]);
                0
            }
            7..11 => {
                let format = FORMATS[random(8) as usize];
                let (width, height) = (SIZES[random(6) as usize], SIZES[random(6) as usize]);
                let params = TextureParams::from_bits_retain(random(16) << 16);
                i32::from(table.set_image(&mut gx, format, width, height, params).is_ok())
            }
            11..14 => {
                let colors = [4, 16, 13, 64, 256, 1021][random(6) as usize];
                let _ = table.set_palette(&mut gx, colors);
                table.palette_len().map_or(-1, |len| len as i32)
            }
            14 => {
                if let Some(id) = names[k] {
                    table.share_palette(&mut gx, id);
                }
                0
            }
            _ => {
                let bank = random(14) as usize;
                if random(4) != 0 {
                    TextureBank::ALL.into_iter().for_each(|bank| table.unlock_bank(bank));
                } else if bank < 7 {
                    table.lock_bank(TextureBank::ALL[bank]);
                } else {
                    table.unlock_bank(TextureBank::ALL[bank - 7]);
                }
                0
            }
        };
        log.push(result);
        log.push(table.format_word() as i32);
        log.push(table.active().map_or(0, |id| i32::from(id.number())));
        log.push(table.palette_address().map_or(-1, |address| address as i32));
        log.append(&mut gx.0);
    }
    assert_eq!(fnv(log), 0x7cf9_7977);
}

#[test]
fn keeps_memory_apart() {
    let mut space = Space::new(0x0680_0000..0x0688_0000);
    let first = space.find(0x0680_0000, 0x100, 8, 0).unwrap();
    let first = space.take(first, 0x100);
    let second = space.find(0x0680_0000, 0x1_0000, 8, 0).unwrap();
    let second = space.take(second, 0x1_0000);
    assert_eq!(second.start, first.end);
    // Does not fit before the second range or across an excluded bank.
    space.release(first);
    assert_eq!(space.find(0x0680_0000, 0x200, 8, 0), Some(second.end));
    assert_eq!(space.find(0x0680_0000, 0x1_0000, 8, TextureBank::B.bit()), Some(0x0684_0000));
    space.release(second);
    assert_eq!(space.free, [0x0680_0000..0x0688_0000]);
    assert_eq!(space.find(0x0680_0000, 0x8_0001, 8, 0), None);
}

#[test]
fn compressed_textures_use_two_banks() {
    let mut table = all_but_d();
    let gx = &mut Log::default();
    let (format, params) = (TextureFormat::Compressed, TextureParams::empty());
    let id = table.create().unwrap();
    assert_eq!(
        table.set_image(gx, format, TextureSize::S64, TextureSize::S64, params),
        Err(TextureError::NotBound)
    );
    table.bind(gx, Some(id));
    let upload = table.set_image(gx, format, TextureSize::S64, TextureSize::S64, params).unwrap();
    assert_eq!(upload.data, 0x0680_0000..0x0680_0400);
    assert_eq!(upload.block_info, 0x0682_0000..0x0682_0200);
    assert_eq!(table.image(id), Some(&upload));

    // With bank A in use, the second half of bank B and bank C take over.
    table.lock_bank(TextureBank::A);
    let other = table.create().unwrap();
    table.bind(gx, Some(other));
    let upload = table.set_image(gx, format, TextureSize::S8, TextureSize::S8, params).unwrap();
    assert_eq!(upload.data, 0x0684_0000..0x0684_0010);
    assert_eq!(upload.block_info, 0x0683_0000..0x0683_0008);
}

#[test]
fn finds_parts_of_palettes() {
    let mut table = all_but_d();
    let gx = &mut Log::default();
    let id = table.create();
    table.bind(gx, id);
    assert_eq!(table.palette_part(0..1), None);
    assert_eq!(table.set_palette(gx, 16), Ok(0x0688_0000..0x0688_0020));
    assert_eq!(table.palette_part(2..16), Some(0x0688_0004..0x0688_0020));
    assert_eq!(table.palette_part(2..17), None);
    assert_eq!(table.palette_part(2..2), None);
}

#[test]
fn scales_texture_coordinates() {
    let mut table = all_but_d();
    let gx = &mut Log::default();
    let id = table.create();
    table.bind(gx, id);
    table
        .set_image(gx, TextureFormat::Rgb, TextureSize::S64, TextureSize::S8, TextureParams::WRAP_S)
        .unwrap();
    gx.0.clear();
    table.tex_coord(gx, Fx32::from_f32(0.5), Fx32::ONE);
    assert_eq!(gx.0, [Command::TexCoord as i32, (8 << 4) << 16 | 32 << 4]);
}
