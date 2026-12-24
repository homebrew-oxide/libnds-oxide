# Differences from libnds

For people who know libnds. Rust items carry the C name as a documentation alias, so you can search `cargo doc` for `consoleDemoInit` or `oamSet`.

## In C and here

| In C | Here |
|---|---|
| `main` | `nds::entry!(main)` |
| `iprintf` | `println!` after `console::select` |
| `consoleDemoInit` | `Console::demo`, then `console::select` |
| `swiWaitForVBlank` | `thread::wait_vblank` in `nds::calico` |
| `pmMainLoop` | `pm::main_loop` in `nds::calico` |
| `scanKeys`, `keysDown` | `input::scan`, `Buttons::down` |
| `touchRead` | `input::touch` |
| `videoSetMode` | `Engine::Main.set_mode` |
| `vramSetBankA(VRAM_A_MAIN_BG)` | `Banks::take`, then `banks.a.main_background(0)` |
| `bgInit`, `bgUpdate` | `Background::new`, `Background::update` |
| `oamInit`, `oamSet`, `oamUpdate` | `Sprites::new`, `sprites.table.set`, `sprites.update` |
| `glInit`, `glTexImage2D` | `Gl::new`, `Gl::set_image` |
| `glBegin2D`, `glEnd2D` | `Canvas::new(&mut gl)` from `nds::gl::gl2d`, drop |
| `dmaCopy` | `dma::copy` |
| `div32`, `sqrt32`, `sinLerp` | `math::div_rem_32`, `math::sqrt_32`, `Angle::sin` |
| `soundEnable`, `soundPlaySample` | `sound::enable`, `sound::play_sample` |
| `timerStart(0, ...)` | `Timer::Timer0.start` |
| `irqSet`, `irqEnable` | `irq::set`, `irq::enable` in `nds::calico` |
| `keyboardDemoInit` | `ScreenKeyboard::demo`, then `show` and `update` |
| `loadPCX`, `decompress` | `image::load_pcx`, `decompress::decompress_to_vram` |
| `defaultExceptionHandler` | `exception::show_crashes` |
| `sassert` | `assert!` |
| `linkedlist`, `DynamicArray` | `alloc::collections`, `Vec` |
| `rumbleInit`, `setRumble` | `slot2::Rumble::find`, `set` |
| `isDSiMode`, `time` | `system::is_dsi_mode`, `nds::calico::system::unix_time` |

Only timers 0 and 1 are free for the program.

## How it is built differently

- **Video memory is owned.** `Banks::take` hands out the nine banks once. Mapping a bank consumes it, so two uses of one bank do not compile. A mapping only gives access to the memory that a bank covers.
- **Registers are behind functions.** There are no public register macros for video, DMA, card, math and timers. The crate `nds-hw` has the raw access.
- **Errors are values.** Loading and decompressing return a `Result`.

## Files

`nds::calico::blk` reads and writes sectors of a flash card or the DSi storage. Use [libfat-oxide](https://github.com/homebrew-oxide/libfat-oxide) for the files on them. `nds::calico::dev::fat` is smaller and needs no heap, but it only finds and reads files.

`nds::calico::nitrorom::open_self` replaces `nitroFSInit` and opens the files inside the ROM:

| The loader | What it reads |
|---|---|
| Passes the path of the ROM, as flash cards and some emulators do | That file, from the FAT volume of the flash card (`fat:`), the SD card (`sd:`) or the NAND (`nand:`) |
| Passes no path | The cartridge in the slot of the GBA if it holds the program, otherwise the game card, which other emulators provide |

`NitroRom::open_file` reads a file piece by piece, like `fread`.

The ARM7 has to serve the storage for the first case. `nds7::run` does. For a ROM in another place, pass your own reader to `nitrorom::set_self_reader`.

## Missing

| Upstream | Why |
|---|---|
| `writeFirmware` | libnds declares it but has no code for it |
| `sysSetCartOwner`, `sysSetCardOwner`, `sysSetBusOwners` | Open and close the slot instead. The library keeps track of the owner |
| `linkedlist`, `DynamicArray`, `imageDestroy` | Rust has collections and drop |

## Behaves differently

- `dmaCopy` and related calls flush and invalidate the data cache, and copy from and to TCM with the CPU.
- A sprite number above 127 panics. libnds writes behind the table.
- `oamAllocateGfx` only returns memory that is mapped.
- The kind of graphics of a sprite always sets its mode.
- The `tileImage` functions need a width and height that are multiples of 8.
- `videoGetMode` returns only the number of the mode.
- Freed texture memory is found again.
- `soundPlaySample` limits the frequency to what the timer can do.
- `cardEepromGetType` and `cardEepromGetSize` give `None` for unknown chips. Chip and sector erase work only for flash memory.
- Card commands need an open `Card`, and take their bytes in the order in which they are sent.
- The console moves cursor positions into the window, and an escape sequence may be split between two writes.

## Problems of libnds that are not here

| libnds | Problem there |
|---|---|
| `timerFreqToTicks_*` | Wrong results, for example 1613 instead of 32023 ticks for 1000 Hz with divider 1 |
| `TIMER1_CR` | Names the register of timer 0 |
| `systemShutDown` | Does nothing |
| `getExceptionAddress` | Wrong data address for some instructions |
| `cardWriteEeprom` | A write across a page boundary lands in the wrong place |
| DLDI patching | Sizes are not checked, and an address can move twice |
| `oamSet` with 2D mapping | Selects the wrong tiles |
| `keyboardRead`, `keyboardGetString` | Returns too large a length, writes one byte too far |
| Console: backspace at the start of a row, `ESC[1K` | Wrong position, wrong number of cells |
| `loadPCX`, `decompress` | Trust the file and can write behind the buffer |
