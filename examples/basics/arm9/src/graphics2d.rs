// SPDX-License-Identifier: Zlib
//! Backgrounds, sprites, palettes, windows and color effects of the main engine. A display capture
//! reads back what the screen shows.

use crate::{check, memory::Banks};
use nds::{
    background::{AffineSize, Background, BgControl, BgFormat, BitmapSize, TextSize, TileEntry},
    calico::thread::wait_vblank,
    color::Color,
    console::Console,
    fixed::Fx8,
    sprite::{
        Attributes, Sprite, SpriteFormat, SpriteMapping, SpriteMode, SpriteSize, SpriteTransform,
        Sprites,
    },
    trig::Angle,
    video::{
        self, BlendEffect, Capture, CaptureScreen, CaptureSize, CaptureSource, DisplayControl,
        Engine, Layers, VideoMode, Windows,
    },
    vram::{Bank, BankD, MainBackground, MainSprites, Memory, VramCell},
};

pub const RED: Color = Color::rgb(31, 0, 0);
pub const GREEN: Color = Color::rgb(0, 31, 0);
pub const BLUE: Color = Color::rgb(0, 0, 31);
pub const YELLOW: Color = Color::rgb(31, 31, 0);
pub const PURPLE: Color = Color::rgb(31, 0, 31);
pub const GREY: Color = Color::rgb(4, 4, 4);

const MAIN: Engine = Engine::Main;

/// The last captured frame of the main engine.
#[derive(Clone, Copy)]
pub struct Frame<'a>(&'a [VramCell<u16>]);

impl<'a> Frame<'a> {
    /// Captures the next frame to bank D.
    pub fn capture(bank: &'a BankD) -> Self {
        Self::capture_with(bank, CaptureScreen::Composited)
    }

    pub fn capture_with(bank: &'a BankD, screen: CaptureScreen) -> Self {
        wait_vblank();
        let capture = Capture {
            source: CaptureSource::Screen(screen),
            size: CaptureSize::S256x192,
            offset: 0,
        };
        video::start_capture(bank, &capture);
        while video::is_capturing() {
            wait_vblank();
        }
        Self(bank.cells())
    }

    pub fn pixel(self, x: usize, y: usize) -> Color {
        Color(self.0[y * 256 + x].get() & 0x7fff)
    }

    /// Whether every given place has its color.
    pub fn shows(self, places: &[(usize, usize, Color)]) -> bool {
        places.iter().all(|&(x, y, color)| self.pixel(x, y) == color)
    }
}

/// Whether two colors differ by at most one step in each channel.
pub fn near(a: Color, b: Color) -> bool {
    a.channels().iter().zip(b.channels()).all(|(&a, b)| a.abs_diff(b) <= 1)
}

/// Clears the memory and the palettes and selects a video mode.
fn reset(mode: VideoMode, background: Memory<'_, MainBackground>) {
    MAIN.set_mode(mode, DisplayControl::empty());
    for cell in background.cells(0, 128 << 10).unwrap() {
        cell.set(0);
    }
    for cell in MAIN.background_palette() {
        cell.set(0);
    }
    MAIN.set_backdrop(GREY);
    MAIN.set_blend(BlendEffect::None, Layers::empty(), Layers::empty());
}

fn set_colors(colors: &[(usize, Color)]) {
    for &(index, color) in colors {
        MAIN.background_palette()[index].set(color.0);
    }
}

pub fn run(banks: Banks) -> Banks {
    let Banks { a, b, d, e, f, g, h, i } = banks;
    let background = a.main_background(0);
    let sprites = b.main_sprites(0);

    text(background.memory(), &d);
    console(background.memory(), &d);
    affine(background.memory(), &d);
    bitmaps(background.memory(), &d);
    let e = extended_palettes(background.memory(), e, &d);
    effects(background.memory(), &d);
    captures(background.memory(), &d);
    sprite_mappings(sprites.memory(), &d);
    sprite_looks(background.memory(), sprites.memory(), &d);
    let f = sprite_palettes(sprites.memory(), f, &d);

    let (a, b) = (background.unmap(), sprites.unmap());
    Banks { a, b, d, e, f, g, h, i }
}

/// Fills tiles of 16 halfwords with one color of 16.
fn solid_tile(tiles: &[VramCell<u16>], tile: usize, color: u16) {
    for cell in &tiles[tile * 16..][..16] {
        cell.set(color * 0x1111);
    }
}

fn text(memory: Memory<'_, MainBackground>, d: &BankD) {
    reset(VideoMode::Mode0, memory);
    let background = Background::new(memory, 0, BgFormat::Text4bpp(TextSize::S256x256), 0, 1);
    set_colors(&[(16 + 2, GREEN), (16 + 3, RED), (32 + 2, BLUE)]);
    solid_tile(background.tiles(), 1, 2);
    // Only the leftmost column of the second tile has a color.
    for cell in background.tiles()[32..48].iter().step_by(2) {
        cell.set(3);
    }
    let map = background.map();
    map[33].set(TileEntry::new(1).palette(1).0);
    map[34].set(TileEntry::new(1).palette(2).0);
    map[35].set(TileEntry::new(2).palette(1).0);
    map[36].set(TileEntry::new(2).palette(1).flip_horizontal().0);
    let frame = Frame::capture(d);
    check(
        "text background",
        frame.shows(&[(8, 8, GREEN), (15, 15, GREEN), (7, 8, GREY), (16, 8, BLUE), (8, 16, GREY)]),
    );
    check(
        "flipped tiles",
        frame.shows(&[(24, 8, RED), (31, 8, GREY), (32, 8, GREY), (39, 8, RED)]),
    );

    let mut background = background;
    background.placement.scroll = (Fx8::from_int(8), Fx8::from_int(8));
    background.update();
    let frame = Frame::capture(d);
    check("background scroll", frame.shows(&[(0, 0, GREEN), (8, 0, BLUE), (0, 8, GREY)]));

    reset(VideoMode::Mode0, memory);
    let mut background = Background::new(memory, 1, BgFormat::Text4bpp(TextSize::S512x512), 4, 1);
    set_colors(&[(2, YELLOW)]);
    solid_tile(background.tiles(), 1, 2);
    // The fourth block of 32 by 32 tiles is the lower right one.
    background.map()[3 * 1024].set(1);
    background.placement.scroll = (Fx8::from_int(256), Fx8::from_int(256));
    background.update();
    let frame = Frame::capture(d);
    check("512x512 map", frame.shows(&[(0, 0, YELLOW), (7, 7, YELLOW), (8, 8, GREY)]));

    reset(VideoMode::Mode0, memory);
    let front = Background::new(memory, 0, BgFormat::Text8bpp(TextSize::S256x256), 0, 1);
    let back = Background::new(memory, 1, BgFormat::Text8bpp(TextSize::S256x256), 1, 2);
    set_colors(&[(5, PURPLE), (6, BLUE)]);
    for (background, color) in [(&front, 5_u16), (&back, 6)] {
        for cell in &background.tiles()[32..64] {
            cell.set(color * 0x101);
        }
        background.map()[0].set(1);
    }
    back.map()[1].set(1);
    front.set_priority(1);
    back.set_priority(2);
    let before = Frame::capture(d).shows(&[(0, 0, PURPLE), (8, 0, BLUE)]);
    check("256 color tiles", before);
    front.set_priority(3);
    check("priorities", Frame::capture(d).pixel(0, 0) == BLUE);
    back.hide();
    check("background hide", Frame::capture(d).shows(&[(0, 0, PURPLE), (8, 0, GREY)]));
}

/// A second console, on the screen of the main engine.
fn console(memory: Memory<'_, MainBackground>, d: &BankD) {
    reset(VideoMode::Mode0, memory);
    let background = Background::new(memory, 0, BgFormat::Text4bpp(TextSize::S256x256), 22, 3);
    let mut console = Console::new(&background, Some(&nds::console::Font::DEFAULT));
    console.print(b"\x1b[32mA\x1b[3;5HB\x1b[39m");
    let map = background.map();
    let tile = |index: usize| map[index].get() & 0x3ff;
    let ok = tile(0) == u16::from(b'A') && tile(3 * 32 + 5) == u16::from(b'B');
    let frame = Frame::capture(d);
    let lit = |column: usize, row: usize| {
        let mut pixels = (0..64).map(|i| frame.pixel(column * 8 + i % 8, row * 8 + i / 8));
        pixels.any(|color| color.channels()[1] > 8)
    };
    check("second console", ok && lit(0, 0) && lit(5, 3) && !lit(1, 0));
}

/// Puts a tile of 8 by 8 pixels of the color 5 at the start of an affine map.
fn affine(memory: Memory<'_, MainBackground>, d: &BankD) {
    for (name, mode, format) in [
        ("affine", VideoMode::Mode2, BgFormat::Rotation(AffineSize::S256x256)),
        ("extended affine", VideoMode::Mode5, BgFormat::ExtendedRotation(AffineSize::S256x256)),
    ] {
        reset(mode, memory);
        let mut background = Background::new(memory, 2, format, 0, 1);
        set_colors(&[(5, GREEN), (6, RED)]);
        for cell in &background.tiles()[32..64] {
            cell.set(0x0505);
        }
        // The left half of the second tile has another color.
        for (i, cell) in background.tiles()[64..96].iter().enumerate() {
            cell.set(if i % 4 < 2 { 0x0606 } else { 0x0505 });
        }
        background.map()[0].set(if mode == VideoMode::Mode2 { 0x0201 } else { 1 });
        if mode == VideoMode::Mode5 {
            background.map()[1].set(TileEntry::new(2).flip_horizontal().0);
        }
        let frame = Frame::capture(d);
        let right = if mode == VideoMode::Mode2 {
            [(8, 0, RED), (12, 0, GREEN)]
        } else {
            [(8, 0, GREEN), (12, 0, RED)]
        };
        check(
            name,
            frame.shows(&[(0, 0, GREEN), (7, 7, GREEN), (0, 8, GREY)]) && frame.shows(&right),
        );

        // Half as many pixels of the background per pixel of the screen.
        background.placement.scale = (Fx8::from_raw(128), Fx8::from_raw(128));
        background.update();
        let frame = Frame::capture(d);
        let scaled = frame.shows(&[(15, 15, GREEN), (0, 16, GREY)]);
        // A quarter turn around the point at (64, 64).
        background.placement.scale = (Fx8::ONE, Fx8::ONE);
        background.placement.angle = Angle::from_degrees(90);
        background.placement.center = (Fx8::from_int(64), Fx8::from_int(64));
        background.placement.scroll = (Fx8::ZERO, Fx8::ZERO);
        background.update();
        let frame = Frame::capture(d);
        let turned = frame.shows(&[(68, 60, GREEN), (60, 68, GREY), (4, 4, GREY)]);
        check(
            ["scaled and turned affine", "scaled and turned extended"]
                [usize::from(mode == VideoMode::Mode5)],
            scaled && turned,
        );

        background.placement = Default::default();
        background.placement.scroll = (Fx8::from_int(-16), Fx8::ZERO);
        background.update();
        let outside = Frame::capture(d).pixel(0, 0) == GREY;
        background.placement.scroll = (Fx8::from_int(256), Fx8::ZERO);
        background.update();
        let clipped = Frame::capture(d).pixel(0, 0) == GREY;
        background.enable(BgControl::WRAP);
        let wrapped = Frame::capture(d).pixel(0, 0) == GREEN;
        check(
            ["affine wrap", "extended affine wrap"][usize::from(mode == VideoMode::Mode5)],
            outside && clipped && wrapped,
        );
    }
}

fn bitmaps(memory: Memory<'_, MainBackground>, d: &BankD) {
    reset(VideoMode::Mode5, memory);
    let background = Background::new(memory, 3, BgFormat::Bitmap8(BitmapSize::S256x256), 4, 0);
    set_colors(&[(1, RED), (2, BLUE)]);
    let pixels = background.map();
    pixels[0].set(0x0201);
    pixels[(191 * 256 + 254) / 2].set(0x0102);
    let frame = Frame::capture(d);
    check(
        "8 bit bitmap",
        frame.shows(&[(0, 0, RED), (1, 0, BLUE), (2, 0, GREY), (254, 191, BLUE), (255, 191, RED)]),
    );

    reset(VideoMode::Mode5, memory);
    let background = Background::new(memory, 2, BgFormat::Bitmap16(BitmapSize::S256x256), 0, 0);
    let pixels = background.map();
    pixels[5 * 256 + 7].set(YELLOW.opaque().0);
    pixels[5 * 256 + 8].set(YELLOW.0);
    let frame = Frame::capture(d);
    check("16 bit bitmap", frame.shows(&[(7, 5, YELLOW), (8, 5, GREY)]));

    for (i, cell) in pixels.iter().enumerate() {
        cell.set(if i % 2 == 0 { RED } else { BLUE }.opaque().0);
    }
    background.enable(BgControl::MOSAIC);
    MAIN.set_background_mosaic(3, 3);
    let frame = Frame::capture(d);
    MAIN.set_background_mosaic(0, 0);
    check("background mosaic", frame.shows(&[(0, 0, RED), (1, 0, RED), (3, 2, RED), (4, 0, RED)]));
    check("mosaic off", Frame::capture(d).pixel(1, 0) == BLUE);
}

fn extended_palettes(
    memory: Memory<'_, MainBackground>,
    e: nds::vram::BankE,
    d: &BankD,
) -> nds::vram::BankE {
    reset(VideoMode::Mode0, memory);
    e.palette(0, 3)[5].set(GREEN.0);
    e.palette(1, 15)[5].set(YELLOW.0);
    e.palette(2, 1)[5].set(PURPLE.0);
    let mapped = e.main_background_palettes();
    let format = BgFormat::Text8bpp(TextSize::S256x256);
    let front = Background::new(memory, 0, format, 0, 1);
    let back = Background::new(memory, 1, format, 1, 1);
    for cell in &front.tiles()[32..64] {
        cell.set(0x0505);
    }
    front.map()[0].set(TileEntry::new(1).palette(3).0);
    back.map()[1].set(TileEntry::new(1).palette(15).0);
    MAIN.enable(DisplayControl::BG_EXT_PALETTE);
    let frame = Frame::capture(d);
    check("extended background palettes", frame.shows(&[(0, 0, GREEN), (8, 0, YELLOW)]));
    front.enable(BgControl::ALTERNATE_PALETTE);
    front.map()[0].set(TileEntry::new(1).palette(1).0);
    check("extended palette slot 2", Frame::capture(d).pixel(0, 0) == PURPLE);
    mapped.unmap()
}

fn effects(memory: Memory<'_, MainBackground>, d: &BankD) {
    reset(VideoMode::Mode0, memory);
    let background = Background::new(memory, 0, BgFormat::Text4bpp(TextSize::S256x256), 0, 1);
    set_colors(&[(2, RED)]);
    solid_tile(background.tiles(), 1, 2);
    for cell in background.map() {
        cell.set(1);
    }

    MAIN.set_window_bounds(Windows::RECT0, 10, 20, 50, 60);
    MAIN.set_window_bounds(Windows::RECT1, 100, 100, 120, 120);
    MAIN.hide_in_windows(Windows::all(), Layers::all());
    MAIN.show_in_windows(Windows::RECT0, Layers::BG0);
    MAIN.enable(Windows::RECT0.display_bits());
    let frame = Frame::capture(d);
    check(
        "window",
        frame.shows(&[(10, 20, RED), (49, 59, RED), (9, 20, GREY), (50, 20, GREY), (10, 60, GREY)]),
    );
    MAIN.show_in_windows(Windows::OUTSIDE, Layers::BG0);
    MAIN.enable(Windows::RECT1.display_bits());
    let frame = Frame::capture(d);
    check("outside of windows", frame.shows(&[(9, 20, RED), (110, 110, GREY), (20, 30, RED)]));
    MAIN.disable((Windows::RECT0 | Windows::RECT1).display_bits());

    let top = Layers::BG0;
    MAIN.set_backdrop(BLUE);
    MAIN.set_blend(BlendEffect::Alpha, top, Layers::BACKDROP);
    MAIN.set_blend_weights(8, 8);
    check("alpha blend", near(Frame::capture(d).pixel(0, 0), Color::rgb(15, 0, 15)));
    MAIN.set_blend_weights(12, 4);
    check("blend weights", near(Frame::capture(d).pixel(0, 0), Color::rgb(23, 0, 7)));
    MAIN.set_blend(BlendEffect::FadeWhite, top, Layers::empty());
    MAIN.set_blend_fade(16);
    check("fade to white", Frame::capture(d).pixel(0, 0) == Color::WHITE);
    MAIN.set_blend(BlendEffect::FadeBlack, top, Layers::empty());
    MAIN.set_blend_fade(8);
    check("fade to black", near(Frame::capture(d).pixel(0, 0), Color::rgb(16, 0, 0)));
    MAIN.set_blend(BlendEffect::None, Layers::empty(), Layers::empty());
}

fn captures(memory: Memory<'_, MainBackground>, d: &BankD) {
    reset(VideoMode::Mode0, memory);
    MAIN.set_backdrop(GREEN);
    let cells = d.cells();
    for cell in cells {
        cell.set(0);
    }
    let capture = Capture {
        source: CaptureSource::Screen(CaptureScreen::Composited),
        size: CaptureSize::S128x128,
        // The second 32 KB
        offset: 1,
    };
    wait_vblank();
    video::start_capture(d, &capture);
    let started = video::is_capturing();
    while video::is_capturing() {
        wait_vblank();
    }
    let part = &cells[0x4000..];
    let ok = cells[..0x4000].iter().all(|cell| cell.get() == 0)
        && part[..128 * 128].iter().all(|cell| cell.get() == GREEN.opaque().0)
        && part[128 * 128].get() == 0;
    check("capture of a part", started && ok);
}

/// Every mapping has to show the graphics at the position that its allocator returns.
fn sprite_mappings(memory: Memory<'_, MainSprites>, d: &BankD) {
    use SpriteMapping as M;
    let mappings = [
        ("sprites 1D 32", M::Linear32),
        ("sprites 1D 64", M::Linear64),
        ("sprites 1D 128", M::Linear128),
        ("sprites 1D 256", M::Linear256),
        ("sprites 2D", M::Grid),
        ("bitmap sprites 1D 128", M::LinearBitmap128),
        ("bitmap sprites 1D 256", M::LinearBitmap256),
        ("bitmap sprites 2D 128", M::GridBitmap128),
        ("bitmap sprites 2D 256", M::GridBitmap256),
    ];
    for (name, mapping) in mappings {
        MAIN.set_mode(VideoMode::Mode0, DisplayControl::empty());
        MAIN.set_backdrop(GREY);
        for cell in memory.cells(0, 128 << 10).unwrap() {
            cell.set(0);
        }
        let bitmap = matches!(
            mapping,
            M::LinearBitmap128 | M::LinearBitmap256 | M::GridBitmap128 | M::GridBitmap256
        );
        let mut sprites = Sprites::new(memory, mapping, false);
        let kinds: &[(SpriteFormat, Color)] = if bitmap {
            &[
                (SpriteFormat::Bitmap, RED),
                (SpriteFormat::Bitmap, GREEN),
                (SpriteFormat::Bitmap, BLUE),
            ]
        } else {
            &[
                (SpriteFormat::Colors16, RED),
                (SpriteFormat::Colors256, GREEN),
                (SpriteFormat::Colors16, BLUE),
            ]
        };
        for (index, color) in [(1, RED), (2, GREEN), (3, BLUE)] {
            Engine::Main.sprite_palette()[index].set(color.0);
        }
        // Sprites of several sizes, so that the positions are not all the same.
        let sizes = [SpriteSize::S8x8, SpriteSize::S32x32, SpriteSize::S16x32];
        for (i, (&(format, color), size)) in kinds.iter().zip(sizes).enumerate() {
            let range = sprites.allocator.allocate(size, format).unwrap();
            // The allocator hands out memory in a row, but a sprite on a sheet is a rectangle. So
            // the sprites of a sheet stand side by side in its first rows.
            let column = [0, 32, 96][i];
            let start = match mapping {
                M::Grid => column / 8 * 32,
                M::GridBitmap128 | M::GridBitmap256 => column * 2,
                _ => range.start,
            };
            let graphics = sprites.graphics(range.clone()).unwrap();
            let number = i as u16 + 1;
            let value = match format {
                SpriteFormat::Bitmap => color.opaque().0,
                SpriteFormat::Colors256 => number * 0x101,
                SpriteFormat::Colors16 => number * 0x1111,
            };
            let (width, height) = size.dimensions();
            // Distance between the rows of a sheet, the length of a row and their number, all
            // in halfwords.
            let rows = match mapping {
                M::GridBitmap128 => Some((128, width, height)),
                M::GridBitmap256 => Some((256, width, height)),
                M::Grid => {
                    let tile = if format == SpriteFormat::Colors256 { 32 } else { 16 };
                    Some((512, width / 8 * tile, height / 8))
                }
                _ => None,
            };
            if let Some((stride, len, count)) = rows {
                let sheet = memory.cells(start, (64 << 10) - start).unwrap();
                for y in 0..count as usize {
                    for cell in &sheet[y * stride..][..len as usize] {
                        cell.set(value);
                    }
                }
            } else {
                for cell in graphics {
                    cell.set(value);
                }
            }
            sprites.table.set(
                i,
                Attributes::new(&Sprite {
                    x: 16 + 48 * i as i32,
                    y: 16,
                    priority: 0,
                    palette: if bitmap { 15 } else { 0 },
                    size,
                    format,
                    graphics: mapping.index(start),
                    mode: SpriteMode::Normal,
                    transform: SpriteTransform::default(),
                    mosaic: false,
                }),
            );
        }
        wait_vblank();
        sprites.update();
        let frame = Frame::capture(d);
        let ok = kinds.iter().zip(sizes).enumerate().all(|(i, (&(_, color), size))| {
            let (width, height) = size.dimensions();
            let (x, width, height) = (16 + 48 * i, width as usize, height as usize);
            (0..height).all(|y| (0..width).all(|dx| frame.pixel(x + dx, 16 + y) == color))
                && frame.pixel(x + width, 16) == GREY
                && frame.pixel(x, 16 + height) == GREY
        });
        check(name, ok);
    }
}

/// A sprite of 16 by 16 pixels with a red left half and a green right half.
fn halves(sprites: &mut Sprites<'_, MainSprites>, format: SpriteFormat) -> u16 {
    let range = sprites.allocator.allocate(SpriteSize::S16x16, format).unwrap();
    let cells = sprites.graphics(range.clone()).unwrap();
    for (i, cell) in cells.iter().enumerate() {
        cell.set(match format {
            // Tiles 0 and 2 are on the left.
            SpriteFormat::Colors16 => {
                if i / 16 % 2 == 0 {
                    0x1111
                } else {
                    0x2222
                }
            }
            SpriteFormat::Colors256 => {
                if i / 32 % 2 == 0 {
                    0x0101
                } else {
                    0x0202
                }
            }
            SpriteFormat::Bitmap => if i % 16 < 8 { RED } else { GREEN }.opaque().0,
        });
    }
    sprites.mapping().index(range.start)
}

fn sprite_looks(
    background: Memory<'_, MainBackground>,
    memory: Memory<'_, MainSprites>,
    d: &BankD,
) {
    reset(VideoMode::Mode0, background);
    for (index, color) in [(1, RED), (2, GREEN)] {
        MAIN.sprite_palette()[index].set(color.0);
    }
    let mut sprites = Sprites::new(memory, SpriteMapping::Linear32, false);
    let graphics = halves(&mut sprites, SpriteFormat::Colors16);
    let sprite = Sprite {
        x: 16,
        y: 16,
        priority: 0,
        palette: 0,
        size: SpriteSize::S16x16,
        format: SpriteFormat::Colors16,
        graphics,
        mode: SpriteMode::Normal,
        transform: SpriteTransform::default(),
        mosaic: false,
    };
    let flipped = SpriteTransform::Flip { horizontal: true, vertical: false };
    let turned = SpriteTransform::Affine { matrix: 0, double_size: false };
    let doubled = SpriteTransform::Affine { matrix: 1, double_size: true };
    sprites.table.set(0, Attributes::new(&sprite));
    sprites.table.set(1, Attributes::new(&Sprite { x: 48, transform: flipped, ..sprite }));
    sprites.table.set(2, Attributes::new(&Sprite { x: 80, transform: turned, ..sprite }));
    sprites.table.set(3, Attributes::new(&Sprite { x: 112, transform: doubled, ..sprite }));
    sprites.table.set(127, Attributes::new(&Sprite { x: -8, y: 184, ..sprite }));
    sprites.table.rotate_scale(0, Angle::from_degrees(90), (Fx8::ONE, Fx8::ONE));
    sprites.table.rotate_scale(1, Angle::ZERO, (Fx8::from_raw(128), Fx8::from_raw(128)));
    wait_vblank();
    sprites.update();
    let frame = Frame::capture(d);
    check("sprite", frame.shows(&[(16, 16, RED), (31, 31, GREEN), (32, 16, GREY)]));
    check("flipped sprite", frame.shows(&[(48, 16, GREEN), (63, 16, RED)]));
    // Counterclockwise, so the right half is on top.
    check("turned sprite", frame.shows(&[(82, 18, GREEN), (93, 18, GREEN), (82, 29, RED)]));
    check(
        "double size sprite",
        frame.shows(&[(114, 18, RED), (140, 44, GREEN), (144, 18, GREY), (114, 48, GREY)]),
    );
    check("sprite at the edge", frame.shows(&[(0, 184, GREEN), (7, 191, GREEN), (8, 184, GREY)]));

    sprites.table.update(0, |attributes| attributes.set_hidden(true));
    sprites.table.update(1, |attributes| attributes.set_position(48, 80));
    wait_vblank();
    sprites.update();
    let frame = Frame::capture(d);
    check(
        "hidden and moved sprite",
        frame.shows(&[(16, 16, GREY), (48, 16, GREY), (48, 80, GREEN)]),
    );

    // Sprites with a priority behind a background.
    let format = BgFormat::Text4bpp(TextSize::S256x256);
    let layer = Background::new(background, 0, format, 0, 1);
    set_colors(&[(2, YELLOW)]);
    solid_tile(layer.tiles(), 1, 2);
    for cell in layer.map() {
        cell.set(1);
    }
    layer.set_priority(1);
    let behind = Sprite { priority: 2, ..sprite };
    sprites.table.set(0, Attributes::new(&behind));
    sprites.table.set(1, Attributes::new(&Sprite { x: 48, priority: 1, ..sprite }));
    wait_vblank();
    sprites.update();
    let frame = Frame::capture(d);
    check("sprite priority", frame.shows(&[(16, 16, YELLOW), (48, 16, RED)]));

    // A sprite that only shapes a window in which the background is hidden.
    sprites.table.hide(0..128);
    sprites.table.set(0, Attributes::new(&Sprite { mode: SpriteMode::Window, ..sprite }));
    wait_vblank();
    sprites.update();
    MAIN.hide_in_windows(Windows::all(), Layers::all());
    MAIN.show_in_windows(Windows::OUTSIDE, Layers::BG0);
    MAIN.enable(Windows::SPRITES.display_bits());
    let frame = Frame::capture(d);
    check("sprite window", frame.shows(&[(16, 16, GREY), (31, 31, GREY), (32, 16, YELLOW)]));
    MAIN.disable(Windows::SPRITES.display_bits());

    // A blended sprite takes the weights of the color effects.
    sprites.table.set(0, Attributes::new(&Sprite { mode: SpriteMode::Blended, ..sprite }));
    wait_vblank();
    sprites.update();
    MAIN.set_blend(BlendEffect::None, Layers::empty(), Layers::BG0);
    MAIN.set_blend_weights(8, 8);
    let frame = Frame::capture(d);
    check("blended sprite", near(frame.pixel(16, 16), Color::rgb(31, 15, 0)));
    MAIN.set_blend(BlendEffect::None, Layers::empty(), Layers::empty());

    // The mosaic works on the screen, so the edge between the halves moves.
    sprites.table.set(0, Attributes::new(&Sprite { x: 16, mosaic: true, ..sprite }));
    wait_vblank();
    sprites.update();
    MAIN.set_sprite_mosaic(15, 15);
    let frame = Frame::capture(d);
    MAIN.set_sprite_mosaic(0, 0);
    check("sprite mosaic", frame.shows(&[(16, 16, RED), (23, 17, RED), (24, 24, RED)]));
}

fn sprite_palettes(
    memory: Memory<'_, MainSprites>,
    f: nds::vram::BankF,
    d: &BankD,
) -> nds::vram::BankF {
    MAIN.set_mode(VideoMode::Mode0, DisplayControl::empty());
    MAIN.set_backdrop(GREY);
    f.palette(0, 9)[1].set(BLUE.0);
    f.palette(0, 9)[2].set(PURPLE.0);
    let mapped = f.main_sprite_palettes();
    let mut sprites = Sprites::new(memory, SpriteMapping::Linear64, true);
    let graphics = halves(&mut sprites, SpriteFormat::Colors256);
    sprites.table.set(
        0,
        Attributes::new(&Sprite {
            x: 16,
            y: 16,
            priority: 0,
            palette: 9,
            size: SpriteSize::S16x16,
            format: SpriteFormat::Colors256,
            graphics,
            mode: SpriteMode::Normal,
            transform: SpriteTransform::default(),
            mosaic: false,
        }),
    );
    wait_vblank();
    sprites.update();
    let frame = Frame::capture(d);
    check("extended sprite palettes", frame.shows(&[(16, 16, BLUE), (31, 31, PURPLE)]));
    mapped.unmap()
}
