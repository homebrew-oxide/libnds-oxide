# Architecture

For contributors: how the crates fit together, where `unsafe` code is and how it is tested.

## Crates

Programs depend on `nds` (ARM9) or `nds7` (ARM7). Both re-export what applications use from the other crates.

| Crate | Contents | Depends on |
|---|---|---|
| `nds-core` | Math, geometry commands, layouts, codecs and state machines, without hardware | calico data crates |
| `nds-hw` | Video memory, 3D engine, math unit, DMA, exceptions, heap | `nds-core`, calico |
| `nds-common` | Timers, cards, BIOS functions and shared data of both processors | `nds-core`, calico |
| `nds` | The library for the ARM9 | all of the above |
| `nds7` | The library for the ARM7, with the ready program | all of the above |

The memory layouts and the startup code are in [calico-oxide](https://github.com/homebrew-oxide/calico-oxide).

Each crate that touches the console is empty on other targets. That is why `cargo test` can build the workspace on your computer.

## Unsafe code

| Crate | Rule |
|---|---|
| `nds-core` | Forbidden |
| `nds-common`, `nds`, `nds7` | Denied, with single exceptions that carry a `SAFETY` comment |
| `nds-hw` | The place for registers, DMA and exception entry |

A safe function must not let a caller break memory safety. Two rules carry this:

- **Hardware gets borrowed or owned memory.** DMA sources and targets come from slices and bank mappings, not from addresses. A transfer that returns before it ends is `unsafe`, or keeps the memory borrowed until it is done.
- **Banks have one owner.** `Banks::take` succeeds once, and mapping a bank consumes it.

## Tests

`cargo test` runs on the host and covers `nds-core`: geometry command words, texture and sprite allocation, the console, the keyboard, decompression, timers and the DLDI patcher. Code that needs hardware is not covered. The example `basics` checks it in melonDS, see [the examples](getting-started.md#more-examples).
