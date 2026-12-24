# The two processors

For people who write DS programs and want to know what runs where.

## What each processor does

| Processor | Its program | It has |
|---|---|---|
| ARM9 | Your game, with `nds` | Both screens, 3D, main memory |
| ARM7 | Usually the ready one, with `nds7` | Touch screen, sound, wireless, clock, power, X and Y buttons |

Every `.nds` file holds both programs. They wait for each other during startup, so you cannot leave one out. The ARM9 asks the ARM7 for its devices with messages over the PXI FIFO, which `nds::calico::pxi` handles.

## When the ready program is enough

`nds7::run` serves the buttons, the touch screen, the clock, sleep mode, storage, sound, the microphone and wireless. It is enough for graphics, input, sound and networking.

```rust
#![no_std]
#![no_main]

nds7::entry!(nds7::run);
```

Write your own ARM7 program when you need one of these:

- Code of your own on the ARM7, for example to stream or mix sound.
- A device that only the ARM7 reaches, through `nds7::aes`, `nds7::codec`, `nds7::i2c`, `nds7::serial` or `nds7::audio`.
- Another library with an ARM7 part, such as [maxmod-oxide](https://github.com/homebrew-oxide/maxmod-oxide).
- More free memory, by starting fewer servers.

## Add a thread before the servers

`nds7::run` only returns when the program ends, so start your own threads before you call it. This ARM7 program answers each number with its square.

```rust
#![no_std]
#![no_main]

use nds7::calico::{
    pxi::{self, Channel},
    sync::Mailbox,
    thread::{self, MAIN_PRIO, Stack},
};

static STACK: Stack<1024> = Stack::new();
static REQUESTS: Mailbox<4> = Mailbox::new();

nds7::entry!(main);

fn serve() -> i32 {
    pxi::set_mailbox(Channel::User0, &REQUESTS);
    loop {
        let number = REQUESTS.recv();
        pxi::reply(Channel::User0, number * number);
    }
}

fn main() {
    let _server = thread::spawn(&STACK, MAIN_PRIO - 1, serve).expect("a thread is free");
    nds7::run();
}
```

The ARM9 program waits for the channel, then sends a number:

```rust
#![no_std]
#![no_main]

use nds::{
    calico::{
        pm,
        pxi::{self, Channel},
        thread,
    },
    console::{self, Console},
    println,
    vram::Banks,
};

nds::entry!(main);

fn main() {
    let banks = Banks::take().unwrap();
    console::select(Some(Console::demo(banks.c.sub_background().leak())));

    pxi::wait_remote(Channel::User0);
    let square = pxi::send_and_receive(Channel::User0, 12);
    println!("The ARM7 says {square}.");

    while pm::main_loop() {
        thread::wait_vblank();
    }
}
```

The lower screen shows `The ARM7 says 144.`.

## Replace the ready program

To start only some servers, write `main` yourself with `calico`. The ready program does all of this:

1. `env::read_nvram_settings` reads the settings of the console.
2. `keypad::start_ext_server` passes X, Y and the hinge to the ARM9.
3. `lcd::set_irq_mask` and `irq::enable` turn on the VBlank interrupt.
4. `rtc::init` and `rtc::sync_time` set the clock.
5. `pm::init` handles power and sleep.
6. `blk::init`, `touch::start_server`, `sound::start_server`, `mic::start_server` and `wlmgr::start_server` serve the devices.
7. A loop runs while `pm::main_loop` returns `true`.

[The source of `nds7::run`](../crates/nds7/src/lib.rs) is the program to copy from. The [calico-oxide examples](https://github.com/homebrew-oxide/calico-oxide/tree/main/examples) start fewer servers.

## Keep it small

The ARM7 has 91 KB of fast memory, and a program that reads flash cards can take 76 KB of it. Build its program with the `build-arm7` alias, and read [the notes on ARM7 memory](https://github.com/homebrew-oxide/calico-oxide/blob/main/docs/arm7-memory.md) when linking fails.
