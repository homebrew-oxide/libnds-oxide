# libnds-oxide

[![Sponsor](https://img.shields.io/badge/Sponsor-DevYukine-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/DevYukine)

libnds-oxide is a library for Nintendo DS and DSi homebrew, a Rust rewrite of [libnds](https://github.com/devkitPro/libnds) and not a binding to it.

[Features](#supported-features) · [Install](#install) · [Quick start](#quick-start) · [Documentation](#documentation)

## Supported features

| Area | What is there |
|---|---|
| 2D graphics | `nds::video`, `nds::vram` banks, `nds::background`, `nds::sprite` |
| 3D graphics | `nds::gl`: matrices, lights, textures, display lists and `gl2d` sprites |
| Text | `nds::console` on a background, with terminal escape sequences |
| Input | `nds::input` for buttons and touch, `nds::keyboard` on the screen |
| Sound | `nds::sound`: samples, tones, noise and the microphone |
| Math and data | `nds::fixed`, `nds::trig`, `nds::math`, `nds::image` (PCX), `nds::decompress` |
| Cards and slots | `nds::card` with save memory, `nds::slot2` accessories |
| System | `nds::system`, `nds::timer`, `nds::dma`, `nds::interrupt`, `nds::exception` |
| Threads, storage, wireless | `nds::calico`, from [calico-oxide](https://github.com/homebrew-oxide/calico-oxide) |
| ARM7 | `nds7`: a ready program for the ARM9, and access to AES, codec and serial devices |

The library is `no_std`. The Rust standard library is not available. Network sockets are in [dswifi-oxide](https://github.com/homebrew-oxide/dswifi-oxide), music in [maxmod-oxide](https://github.com/homebrew-oxide/maxmod-oxide).

## Install

You need:

- [rustup](https://rustup.rs/). It reads `rust-toolchain.toml` and installs the nightly toolchain that the project names.
- `ndstool` from [ndstool-oxide](https://github.com/homebrew-oxide/ndstool-oxide). devkitPro and its compiler are not needed.

```sh
# ndstool, into ~/.cargo/bin
cargo install --locked --git https://github.com/homebrew-oxide/ndstool-oxide ndstool
```

The crates are not on crates.io. A program takes them from GitHub, `nds` for the ARM9 and `nds7` for the ARM7:

```toml
nds = { git = "https://github.com/homebrew-oxide/libnds-oxide" }
nds7 = { git = "https://github.com/homebrew-oxide/libnds-oxide" }
```

Write them without a branch or revision, so that Cargo builds one copy of each.

## Quick start

A DS program is two programs, one for each processor. Set up `my-game` as [Getting started](docs/getting-started.md#create-the-project) shows. The program for the ARM7 is ready made (`nds7::entry!(nds7::run);`). Yours runs on the ARM9, `arm9/src/main.rs`:

```rust
#![no_std]
#![no_main]

use nds::{
    calico::{pm, thread},
    console::{self, Console},
    println,
    vram::Banks,
};

nds::entry!(main);

fn main() {
    let banks = Banks::take().unwrap();
    console::select(Some(Console::demo(banks.c.sub_background().leak())));
    println!("Hello from the DS.");

    while pm::main_loop() {
        thread::wait_vblank();
    }
}
```

Build and pack it in `my-game`:

```sh
# Build the ARM9 program
cargo build-arm9 --release -p my-game-arm9

# Build the ARM7 program
cargo build-arm7 --release -p my-game-arm7

# Pack both into a ROM
ndstool -c my-game.nds -9 target/armv5te-none-eabi/release/my-game-arm9 -7 target/thumbv4t-none-eabi/release/my-game-arm7
```

Open `my-game.nds` in [melonDS](https://melonds.kuribo64.net/). [Getting started](docs/getting-started.md#run-on-a-console) covers the console.

The library is tested in the melonDS emulator and has not run on a real console. DSi features, the microphone, save memory chips, DLDI drivers and slot 2 accessories are untested.

## Options

| Option | Use it to |
|---|---|
| `nds::main_stack_size!` | [Change the stack](docs/getting-started.md#set-the-stack-size) of the main thread |
| Feature `allocator` of `nds` and `nds7`, on by default | Use the free memory as the heap. Turn it off to bring your own |
| Feature `panic-handler` of `nds` and `nds7`, on by default | Show panics. Turn it off to write your own handler |

## Documentation

| Guide | Contents |
|---|---|
| [Docs index](docs/README.md) | Every guide |
| [Getting started](docs/getting-started.md) | From nothing to a program in the emulator and on the console |
| [The two processors](docs/two-processors.md) | When the ready ARM7 program is enough, and how to write your own |
| [Differences from libnds](docs/differences.md) | What to write instead of the C calls, what behaves differently |
| [Architecture](docs/architecture.md) | Crates, `unsafe` code, tests |

## Development

```sh
cargo test
```

The tests run on your computer and need no console.

To build against local checkouts of calico-oxide, pass `cargo --config <file>` with a `[patch."https://github.com/homebrew-oxide/<name>"]` table for each that names the paths of its crates, and do not commit the resulting `Cargo.lock`.

## Built with

- **Rust** nightly with `build-std` for the `armv5te-none-eabi` and `thumbv4t-none-eabi` targets.
- [calico-oxide](https://github.com/homebrew-oxide/calico-oxide) for threads, interrupts and devices.

## Contributing

Issues are welcome, and so are changes with a test. Run `cargo test` first. Commit subjects follow [Conventional Commits](https://www.conventionalcommits.org/).

## License

[Zlib](LICENSE), the license of libnds. The code that patches storage drivers has its own license, see [NOTICE](NOTICE).

## Acknowledgments

The design and behavior come from [libnds](https://github.com/devkitPro/libnds) by Michael Noland, Jason Rogers, Dave Murphy, fincs and its contributors.
