# Getting started

This page takes you from nothing to your own program in the melonDS emulator and on a DS.

## Install the tools

1. Install [rustup](https://rustup.rs/).
2. Install `ndstool` from [ndstool-oxide](https://github.com/homebrew-oxide/ndstool-oxide):

   ```sh
   cargo install --locked --git https://github.com/homebrew-oxide/ndstool-oxide ndstool
   ```

   Cargo puts it into `~/.cargo/bin`, which rustup adds to your `PATH`.
3. Install [melonDS](https://melonds.kuribo64.net/).

You do not need devkitPro. Rust links the programs with its own linker.

## Create the project

Make a folder that holds one package for each processor:

```text
my-game/
  .cargo/config.toml
  Cargo.toml
  rust-toolchain.toml
  arm9/
    Cargo.toml
    build.rs
    src/main.rs
  arm7/
    Cargo.toml
    build.rs
    src/main.rs
```

`my-game/Cargo.toml`:

```toml
[workspace]
resolver = "3"
members = ["arm9", "arm7"]

[profile.dev]
panic = "abort"
opt-level = 1

[profile.release]
panic = "abort"
lto = "fat"
codegen-units = 1
```

`my-game/.cargo/config.toml`:

```toml
[alias]
build-arm9 = "build --target armv5te-none-eabi -Zbuild-std=core,alloc -Zbuild-std-features=compiler-builtins-mem"
build-arm7 = "build --target thumbv4t-none-eabi --config profile.release.opt-level='s' --config profile.dev.opt-level='s' --config profile.dev.lto='fat' --config profile.dev.package.'*'.debug-assertions=false --config profile.dev.package.'*'.overflow-checks=false -Zbuild-std=core,alloc -Zbuild-std-features=compiler-builtins-mem"

[target.thumbv4t-none-eabi]
rustflags = ["-Zmerge-functions=disabled"]
```

The settings for the ARM7 are needed because it has little memory. [calico-oxide explains each one](https://github.com/homebrew-oxide/calico-oxide/blob/main/docs/project-setup.md).

`my-game/rust-toolchain.toml` names the nightly toolchain that the library is tested with:

```toml
[toolchain]
channel = "nightly-2026-12-15"
components = ["rust-src", "rustfmt", "clippy"]
```

`my-game/arm9/Cargo.toml`:

```toml
[package]
name = "my-game-arm9"
version = "0.1.0"
edition = "2024"

[dependencies]
nds = { git = "https://github.com/homebrew-oxide/libnds-oxide" }
```

Cargo records the commit of the libraries in `Cargo.lock`. `cargo update` takes a newer one.

`my-game/arm9/build.rs` selects the memory layout:

```rust
fn main() {
    println!("cargo::rustc-link-arg-bins=-Tds9.ld");
}
```

`my-game/arm7/Cargo.toml`:

```toml
[package]
name = "my-game-arm7"
version = "0.1.0"
edition = "2024"

[dependencies]
nds7 = { git = "https://github.com/homebrew-oxide/libnds-oxide" }
```

`my-game/arm7/build.rs`:

```rust
fn main() {
    println!("cargo::rustc-link-arg-bins=-Tds7.ld");
}
```

Take `arm9/src/main.rs` from the [quick start](../README.md#quick-start). `arm7/src/main.rs` starts the ready program:

```rust
#![no_std]
#![no_main]

nds7::entry!(nds7::run);
```

A program for the console has three things that a desktop program does not:

- `#![no_std]`, because there is no standard library. Add `extern crate alloc;` to use `Box`, `Vec` and `String`.
- `#![no_main]` together with `nds::entry!(main)`, which names the function that runs after startup.
- `panic = "abort"` in the profiles.

## Build and pack

In `my-game`:

```sh
cargo build-arm9 --release -p my-game-arm9
cargo build-arm7 --release -p my-game-arm7
```

The first build also builds `core` and `alloc`. The programs are in `target/armv5te-none-eabi/release/` and `target/thumbv4t-none-eabi/release/`.

Pack them into a `.nds` file:

```sh
ndstool -c my-game.nds -9 target/armv5te-none-eabi/release/my-game-arm9 -7 target/thumbv4t-none-eabi/release/my-game-arm7
```

The layout `ds9.ld` needs no further options. Only the layout [`ds9-legacy.ld`](https://github.com/homebrew-oxide/calico-oxide/blob/main/docs/project-setup.md#memory-layouts) needs `-h 0x200`.

## Run in melonDS

Open `my-game.nds` with **File**, **Open ROM**. The lower screen shows:

```text
Hello from the DS.
```

## Run on a console

You need a DS or DSi that can start homebrew, for example with a flash card. Copy `my-game.nds` to its SD card and start it from the menu of the card, or send it over Wi-Fi with [dslink-oxide](https://github.com/homebrew-oxide/dslink-oxide). On a DSi or 3DS, [DS Homebrew](https://wiki.ds-homebrew.com/) describes the loaders.

## Name and icon

The menu of the console shows a title and an icon. The icon is a BMP or PNG file of 32 by 32 pixels with a palette of 16 colors, the first of which is transparent. The title has up to three lines, separated by `;`.

```sh
ndstool -c my-game.nds -9 target/armv5te-none-eabi/release/my-game-arm9 -7 target/thumbv4t-none-eabi/release/my-game-arm7 -b icon.bmp "My game;A first program;me"
```

## Add files to the program

`include_bytes!` puts a file into the program itself, which takes main memory:

```rust
static LEVEL: &[u8] = include_bytes!("level.bin");
```

For files that you read when you need them, pack a folder into the ROM. Put a text file `greeting.txt` into a folder `nitrofs` next to `arm9` and add `-d nitrofs`:

```sh
ndstool -c my-game.nds -9 target/armv5te-none-eabi/release/my-game-arm9 -7 target/thumbv4t-none-eabi/release/my-game-arm7 -d nitrofs
```

Read the file with `nds::calico::nitrorom`. Add `extern crate alloc;` to `arm9/src/main.rs`, this function, and the call `show("greeting.txt")` in `main`:

```rust
use nds::calico::nitrorom::{self, NITROROM_ROOT_DIR};

fn show(path: &str) -> Result<(), nitrorom::Error> {
    let rom = nitrorom::open_self()?;
    let id = rom.resolve_path(NITROROM_ROOT_DIR, path)?;
    let mut data = alloc::vec![0; rom.file_size(id)? as usize];
    rom.read_file(id, 0, &mut data)?;
    println!("{}", core::str::from_utf8(&data).unwrap_or("not text"));
    Ok(())
}
```

This works on flash cards and in emulators. See [Files](differences.md#files) for the details. To turn images into tiles, sprites and textures, use `grit` from [grit-oxide](https://github.com/homebrew-oxide/grit-oxide).

To write files, for example saved games on a flash card, use [libfat-oxide](https://github.com/homebrew-oxide/libfat-oxide).

## Set the stack size

The main thread runs on a small stack in the fast DTCM memory. To get more, add to `arm9/src/main.rs`:

```rust
nds::main_stack_size!(0x8000);
```

## Find errors

- A panic shows its message on the lower screen and writes it to the debug port of the emulator.
- `nds::exception::show_crashes()` shows the registers when the program crashes.
- `nds::console::set_debug_device(nds::console::DebugDevice::Emulator)` sends `nds::eprintln!` to the debug port.

## More examples

The library has four examples. Build one in the folder of the library and pack it the same way:

```sh
git clone https://github.com/homebrew-oxide/libnds-oxide
cd libnds-oxide
cargo build-arm9 --release -p hello-arm9
cargo build-arm7 --release -p hello-arm7
ndstool -c hello.nds -9 target/armv5te-none-eabi/release/hello-arm9 -7 target/thumbv4t-none-eabi/release/hello-arm7
```

| Example | Shows |
|---|---|
| [hello](../examples/hello/arm9/src/main.rs) | Text and the position of the pen |
| [triangle](../examples/triangle/arm9/src/main.rs) | A turning triangle with the 3D engine |
| [graphics](../examples/graphics/arm9/src/main.rs) | A textured square, a tiled background and a sprite |
| [basics](../examples/basics/arm9/src/main.rs) | A check of most functions, one line for each on the lower screen |

For the others, replace `hello` in the three commands.
