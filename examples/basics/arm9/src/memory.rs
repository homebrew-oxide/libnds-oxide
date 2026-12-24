// SPDX-License-Identifier: Zlib
//! Video memory banks, DMA, the heap and decompression.

use crate::check;
use alloc::{vec, vec::Vec};
use nds::{
    bios,
    calico::pxi::{self, Channel as Pxi},
    decompress::{Buffer, decompress, decompress_to_vram},
    dma::{self, Channel},
    heap::ALLOCATOR,
    image,
    vram::{self, Bank, SmallSlot, VramCell},
};

/// The banks that the console does not use.
pub struct Banks {
    pub a: vram::BankA,
    pub b: vram::BankB,
    pub d: vram::BankD,
    pub e: vram::BankE,
    pub f: vram::BankF,
    pub g: vram::BankG,
    pub h: vram::BankH,
    pub i: vram::BankI,
}

/// Value for a halfword that differs between banks and positions.
fn pattern(seed: u16, index: usize) -> u16 {
    seed.wrapping_add((index as u16).wrapping_mul(31))
}

fn fill(cells: &[VramCell<u16>], seed: u16) {
    for (index, cell) in cells.iter().enumerate() {
        cell.set(pattern(seed, index));
    }
}

fn holds(cells: &[VramCell<u16>], seed: u16) -> bool {
    cells.iter().enumerate().all(|(index, cell)| cell.get() == pattern(seed, index))
}

pub fn run(banks: Banks) -> Banks {
    let banks = unmapped(banks);
    let banks = mapped(banks);
    let banks = arm7_bank(banks);
    dma_copies(&banks);
    decompression(&banks);
    heap();
    pictures();
    banks
}

/// Every bank is filled before any of them is read, so banks cannot share memory.
fn unmapped(banks: Banks) -> Banks {
    let all: [&[VramCell<u16>]; 8] = [
        banks.a.cells(),
        banks.b.cells(),
        banks.d.cells(),
        banks.e.cells(),
        banks.f.cells(),
        banks.g.cells(),
        banks.h.cells(),
        banks.i.cells(),
    ];
    for (seed, cells) in all.iter().enumerate() {
        fill(cells, seed as u16 * 0x1111);
    }
    let lengths = all.map(|cells| cells.len() * 2);
    check("bank sizes", lengths.map(|len| len >> 10) == [128, 128, 128, 64, 16, 16, 32, 16]);
    check(
        "banks as memory",
        all.iter().enumerate().all(|(seed, cells)| holds(cells, seed as u16 * 0x1111)),
    );
    banks
}

/// What a program writes to the memory of an engine is in the bank that is mapped there.
fn mapped(banks: Banks) -> Banks {
    let Banks { a, b, d, e, f, g, h, i } = banks;

    let joined = a.main_background(0).join(b.main_background(1));
    let memory = joined.memory();
    let whole = memory.available(0) == 256 << 10 && memory.available(0x3_fffe) == 2;
    fill(memory.cells(0x1_fff0, 32).unwrap(), 7);
    let (a, b) = joined.unmap();
    let split = a.cells()[0xfff8..].iter().enumerate().all(|(n, c)| c.get() == pattern(7, n))
        && b.cells()[..8].iter().enumerate().all(|(n, c)| c.get() == pattern(7, n + 8));
    check("main background A+B", whole && split);

    let mapped = b.main_sprites(1);
    let memory = mapped.memory();
    let gap = memory.available(0) == 0 && memory.cells(0, 2).is_none();
    fill(memory.cells(0x2_0100, 64).unwrap(), 8);
    let b = mapped.unmap();
    check("main sprites B slot 1", gap && holds(&b.cells()[0x80..0xa0], 8));

    let joined = e.main_background().join(f.main_background(SmallSlot::Slot4));
    let joined = joined.join(g.main_background(SmallSlot::Slot5));
    let memory = joined.memory();
    let pages = memory.available(0) == 96 << 10;
    fill(memory.cells(0x1_0000, 16).unwrap(), 9);
    fill(memory.cells(0x1_4000, 16).unwrap(), 10);
    let ((e, f), g) = joined.unmap();
    check(
        "main background E+F+G",
        pages && holds(&f.cells()[..8], 9) && holds(&g.cells()[..8], 10),
    );

    let joined = f.main_sprites(SmallSlot::Slot1).join(g.main_sprites(SmallSlot::Slot0));
    fill(joined.memory().cells(0x4000, 16).unwrap(), 11);
    let (f, g) = joined.unmap();
    check("main sprites F+G", holds(&f.cells()[..8], 11) && g.cells().len() == 0x2000);

    let joined = h.sub_background().join(i.sub_background());
    // The console has bank C at the same addresses, so this only looks at the sizes.
    let sizes = joined.memory().available(0) == 48 << 10;
    let (h, i) = joined.unmap();
    check("sub background H+I", sizes);

    let mapped = i.sub_sprites();
    fill(mapped.memory().cells(0x1000, 32).unwrap(), 12);
    let i = mapped.unmap();
    check("sub sprites I", holds(&i.cells()[0x800..0x810], 12));

    let mapped = d.sub_sprites();
    fill(mapped.memory().cells(0x1_0000, 32).unwrap(), 13);
    let d = mapped.unmap();
    check("sub sprites D", holds(&d.cells()[0x8000..0x8010], 13));

    Banks { a, b, d, e, f, g, h, i }
}

fn arm7_bank(banks: Banks) -> Banks {
    let Banks { d, .. } = banks;
    fill(&d.cells()[..16], 14);
    let mapped = d.arm7(1);
    pxi::wait_remote(Pxi::User0);
    let sum = pxi::send_and_receive(Pxi::User0, crate::system::ARM7_VRAM);
    let d = mapped.unmap();
    let expected: u32 = (0..16).map(|i| u32::from(pattern(14, i))).sum();
    check("ARM7 reads bank D", sum == expected);
    check("ARM7 writes bank D", holds(&d.cells()[16..32], 15));
    Banks { d, ..banks }
}

fn dma_copies(banks: &Banks) {
    let source: Vec<u32> = (0..1000).map(|i| i * 0x0101_0007).collect();
    for (number, channel) in Channel::ALL.into_iter().enumerate() {
        // The range shares cache lines with values that have to stay as they are.
        let mut target = vec![5_u32; 1000];
        dma::copy(channel, &source[3..991], &mut target[3..991]);
        let ok =
            target[..3] == [5; 3] && target[3..991] == source[3..991] && target[991..] == [5; 9];
        check(["DMA 0 copy", "DMA 1 copy", "DMA 2 copy", "DMA 3 copy"][number], ok);
    }

    let halfwords: Vec<u16> = (1..=301).collect();
    let mut target = vec![0_u16; 301];
    dma::copy(Channel::Dma3, &halfwords[1..], &mut target[..300]);
    check("DMA halfwords shifted", target[..300] == halfwords[1..] && target[300] == 0);

    // The stack of the main thread is in memory that DMA cannot reach.
    let on_stack: [u32; 64] = core::array::from_fn(|i| i as u32 ^ 0x5a5a);
    let mut back = [0_u32; 64];
    let cells = vram::as_words(banks.d.cells());
    dma::copy(Channel::Dma3, &on_stack[..], &cells[..64]);
    dma::copy(Channel::Dma3, &cells[..64], &mut back[..]);
    check("DMA with the stack", back == on_stack);

    dma::copy(Channel::Dma3, &source[..], &cells[..1000]);
    dma::copy(Channel::Dma3, &cells[..1000], &cells[1000..2000]);
    let mut back = vec![0; 1000];
    dma::copy(Channel::Dma3, &cells[1000..2000], &mut back[..]);
    check("DMA through video memory", back == source);

    let mut target = vec![0_u32; 300];
    dma::fill(Channel::Dma2, 0x1234_5678_u32, &mut target[1..299]);
    let ok = target[0] == 0 && target[299] == 0 && target[1..299].iter().all(|&w| w == 0x1234_5678);
    check("DMA fill", ok);

    let mut target = vec![0_u32; 4096];
    let mut sum = 0_u32;
    let large: Vec<u32> = (0..4096).collect();
    dma::copy_during(Channel::Dma1, &large[..], &mut target[..], || sum = (1..=100).sum());
    check("DMA while working", target == large && sum == 5050);

    let bytes: Vec<u8> = (0..100).collect();
    let cells = &banks.d.cells()[..51];
    cells[50].set(0xbeef);
    dma::copy_bytes(Channel::Dma0, &bytes, &cells[..50]);
    let ok = (0..50)
        .all(|i| cells[i].get() == u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]))
        && cells[50].get() == 0xbeef;
    check("DMA bytes", ok);
}

/// Four times the same 32 bytes, so that there is something to find.
const PLAIN_LEN: usize = 128;

fn plain() -> [u8; PLAIN_LEN] {
    core::array::from_fn(|i| if i < 64 { [3, 3, 3, 3, 3, 9, 1, 7][i % 8] } else { (i / 8) as u8 })
}

/// Encodes without finding anything, and then with one long reference.
fn lz77_data() -> Vec<u8> {
    let plain = plain();
    let mut data = vec![0x10, PLAIN_LEN as u8, 0, 0];
    // 8 bytes, then 56 bytes from 8 bytes back.
    data.push(0);
    data.extend(&plain[..8]);
    // The same flags cover four references and four more bytes.
    data.push(0b1111_0000);
    for length in [18_u8, 18, 17, 3] {
        data.extend([(length - 3) << 4, 7]);
    }
    data.extend(&plain[64..68]);
    for chunk in plain[68..].chunks(8) {
        data.push(0);
        data.extend(chunk);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    data
}

fn run_length_data() -> Vec<u8> {
    let plain = plain();
    let mut data = vec![0x30, PLAIN_LEN as u8, 0, 0];
    data.push(63);
    data.extend(&plain[..64]);
    for chunk in plain[64..].chunks(8) {
        data.extend([0x80 | (chunk.len() as u8 - 3), chunk[0]]);
    }
    data.resize(data.len().next_multiple_of(4), 0);
    data
}

/// 4 bytes of 4-bit values, with the codes 0 for 5, 10 for 1 and 11 for 2.
const HUFFMAN4: [u8; 16] = [0x24, 4, 0, 0, 3, 0x80, 5, 0xc0, 1, 2, 0, 0, 0x00, 0x00, 0x60, 0x9a];

fn decompression(banks: &Banks) {
    let plain = plain();
    for (names, data) in [
        (["LZ77", "LZ77 by the BIOS", "LZ77 to video memory"], lz77_data()),
        (["run length", "run length by the BIOS", "run length to video memory"], run_length_data()),
    ] {
        let mut out = [0; PLAIN_LEN];
        let len = decompress(data.iter().copied(), &mut Buffer::new(&mut out));
        check(names[0], len == Ok(PLAIN_LEN) && out == plain);

        // The BIOS is a second implementation of the formats.
        let words: Vec<u32> =
            data.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let mut out = [0_u32; PLAIN_LEN / 4];
        let (source, target) = (words.as_ptr().cast(), out.as_mut_ptr().cast());
        // SAFETY: the data is aligned, complete and decompresses to as many bytes as `out` has.
        unsafe {
            if data[0] == 0x10 {
                bios::lz77_uncomp_wram(source, target);
            } else {
                bios::rl_uncomp_wram(source, target);
            }
        }
        let bytes: Vec<u8> = out.iter().flat_map(|word| word.to_le_bytes()).collect();
        check(names[1], bytes == plain);

        let cells = &banks.d.cells()[..PLAIN_LEN / 2];
        let len = decompress_to_vram(data.iter().copied(), cells);
        let bytes: Vec<u8> = cells.iter().flat_map(|cell| cell.get().to_le_bytes()).collect();
        check(names[2], len == Ok(PLAIN_LEN) && bytes == plain);
    }

    let mut out = [0; 4];
    let len = decompress(HUFFMAN4.iter().copied(), &mut Buffer::new(&mut out));
    check("Huffman", len == Ok(4) && out == [0x51, 0x52, 0x51, 0x52]);
}

fn heap() {
    let (start, limit) = (ALLOCATOR.start(), ALLOCATOR.limit());
    let block = vec![0x55_u8; 1 << 20];
    let address = block.as_ptr() as u32;
    let ok = start >= 0x0200_0000 && limit <= 0x0240_0000 && limit - start > 2 << 20;
    check("heap limits", ok && address >= start && address + (1 << 20) <= ALLOCATOR.used_end());
    drop(block);
    let mut blocks: Vec<Vec<u32>> = (0..200).map(|i| vec![i; 1 + i as usize % 37]).collect();
    blocks.retain(|block| block[0] % 3 != 0);
    blocks.extend((0..100).map(|i| vec![1000 + i; 50]));
    let ok = blocks.iter().all(|block| block.iter().all(|&word| word == block[0]));
    check("heap blocks", ok);
}

fn pictures() {
    // A PCX file of 4 by 2 pixels: a run and two single pixels in each row.
    let mut file = vec![0; 128];
    file[3] = 8;
    file[8] = 3;
    file[10] = 1;
    file[66] = 4;
    file.extend([0xc2, 1, 2, 3, 0xc2, 3, 2, 1, 0x0c]);
    let mut palette = [0; 768];
    palette[3] = 248;
    palette[7] = 248;
    palette[11] = 248;
    file.extend(palette);
    let ok = image::load_pcx(&file).is_ok_and(|mut picture| {
        picture = picture.into_colors(Some(3));
        let image::Pixels::Colors(colors) = picture.pixels else { return false };
        let values: Vec<u16> = colors.iter().map(|color| color.0).collect();
        let (red, green, blue) = (0x801f, 0x83e0, 0x7c00);
        (picture.width, picture.height) == (4, 2)
            && values == [red, red, green, blue, blue, blue, green, red]
    });
    check("PCX picture", ok);
}
