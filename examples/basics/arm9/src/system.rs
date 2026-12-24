// SPDX-License-Identifier: Zlib
//! Thread-local data, timers, the math unit, sound, storage, the other processor, input and
//! exceptions.

use crate::{check, note, verdict};
use alloc::{boxed::Box, vec, vec::Vec};
use core::{
    cell::{Cell, RefCell},
    hint::black_box,
};
use nds::{
    calico::{
        CacheAligned, IrqCell, blk, env, gbacart, pm,
        pxi::{self, Channel as Pxi},
        sound as calico_sound,
        sync::Mailbox,
        system,
        thread::{self, MAIN_PRIO, Stack},
    },
    card::Card,
    exception::{self, Context, Kind},
    fixed::Fx32,
    input::{self, Buttons, KEY_A, KEY_TOUCH, KEY_X},
    keyboard::{Key, KeyEvent, ScreenKeyboard},
    math::{self, Hardware, MathUnit, Software},
    slot2,
    sound::{self, InputBuffer, MicFmt, SoundDuty, SoundFmt},
    timer::{ClockDivider, Stopwatch, Timer},
    trig::Angle,
    vram::{Memory, SubBackground},
};

/// Requests to the ARM7.
const ARM7_THREADS: u32 = 0;
pub const ARM7_VRAM: u32 = 1;
const ARM7_BIOS: u32 = 2;
const ARM7_POWER: u32 = 3;

/// Bus clocks per frame: 355 dots of 6 clocks in 263 lines.
const FRAME: u32 = 355 * 6 * 263;

pub fn run(memory: Memory<'static, SubBackground>) {
    thread_data();
    timers();
    math_unit();
    trigonometry();
    other_processor();
    sounds();
    storage();
    controls(memory);
}

#[thread_local]
static WORD: Cell<u32> = Cell::new(0x1234_5678);
#[thread_local]
static LONG: Cell<u64> = Cell::new(0x0102_0304_0506_0708);
#[thread_local]
static BYTE: Cell<u8> = Cell::new(7);
#[thread_local]
static ZERO: Cell<[u32; 4]> = Cell::new([0; 4]);
#[thread_local]
static BLOCK: RefCell<[u16; 40]> = RefCell::new([0; 40]);

fn fresh_data() -> bool {
    WORD.get() == 0x1234_5678
        && LONG.get() == 0x0102_0304_0506_0708
        && BYTE.get() == 7
        && ZERO.get() == [0; 4]
        && BLOCK.borrow().iter().all(|&value| value == 0)
}

fn write_data(number: u8) {
    let value = u32::from(number);
    WORD.set(value);
    LONG.set(u64::from(value) << 32 | u64::from(value));
    BYTE.set(number);
    ZERO.set([value; 4]);
    BLOCK.borrow_mut().fill(number.into());
}

fn holds_data(number: u8) -> bool {
    let value = u32::from(number);
    WORD.get() == value
        && LONG.get() == u64::from(value) << 32 | u64::from(value)
        && BYTE.get() == number
        && ZERO.get() == [value; 4]
        && BLOCK.borrow().iter().all(|&v| v == u16::from(number))
}

fn worker(number: u8) -> i32 {
    let fresh = fresh_data();
    write_data(number);
    for _ in 0..4 {
        thread::sleep_us(1000);
        thread::yield_now();
    }
    i32::from(fresh && holds_data(number))
}

fn thread_data() {
    static STACKS: [Stack<2048>; 3] = [const { Stack::new() }; 3];
    check("thread-local values of main", fresh_data());
    write_data(99);
    let threads: Vec<_> = STACKS
        .iter()
        .zip(1..)
        .map(|(stack, number)| thread::spawn(stack, MAIN_PRIO - 1, move || worker(number)).unwrap())
        .collect();
    let results: Vec<i32> = threads.into_iter().map(|thread| thread.join()).collect();
    check("thread-local values of 3 threads", results == [1, 1, 1]);
    check("thread-local values kept", holds_data(99));
    // A new thread on a used stack starts with the initial values again.
    let again = thread::spawn(&STACKS[0], MAIN_PRIO + 1, || i32::from(fresh_data())).unwrap();
    check("thread-local values again", again.join() == 1);
}

static TICKS: IrqCell<u32> = IrqCell::new(0);

fn count_tick() {
    TICKS.with(|ticks| *ticks += 1);
}

fn frames(count: u32) {
    for _ in 0..count {
        thread::wait_vblank();
    }
}

fn timers() {
    thread::wait_vblank();
    Timer::Timer0.start(ClockDivider::Div64, 0, None);
    thread::wait_vblank();
    let first = Timer::Timer0.elapsed();
    thread::wait_vblank();
    let second = Timer::Timer0.elapsed();
    let is_a_frame = |ticks: u16| (u32::from(ticks) * 64).abs_diff(FRAME) < FRAME / 100;
    check("timer", is_a_frame(first) && is_a_frame(second));

    Timer::Timer0.elapsed();
    let paused = Timer::Timer0.pause();
    let value = Timer::Timer0.count();
    thread::wait_vblank();
    let stayed = Timer::Timer0.count() == value;
    thread::wait_vblank();
    Timer::Timer0.unpause();
    thread::wait_vblank();
    let running = is_a_frame(Timer::Timer0.stop());
    check("timer pause", paused < 100 && stayed && running);

    thread::wait_vblank();
    let stopwatch = Stopwatch::start();
    frames(3);
    check("stopwatch", stopwatch.elapsed().abs_diff(3 * FRAME) < FRAME / 100);

    for (name, divider, rate) in [
        ("timer interrupts at 1000 Hz", ClockDivider::Div1, 1000),
        ("timer interrupts at 100 Hz", ClockDivider::Div64, 100),
        ("timer interrupts at 20 Hz", ClockDivider::Div256, 20),
        ("timer interrupts at 10 Hz", ClockDivider::Div1024, 10),
    ] {
        TICKS.with(|ticks| *ticks = 0);
        thread::wait_vblank();
        Timer::Timer1.start(divider, divider.start_value(rate), Some(count_tick));
        // 60 frames are a little more than a second.
        frames(60);
        Timer::Timer1.stop();
        let ticks = TICKS.with(|ticks| *ticks);
        check(name, ticks.abs_diff(rate + rate / 340) <= 1);
    }
}

static WRONG: IrqCell<u32> = IrqCell::new(0);

/// Uses the math unit while the interrupted code does as well.
fn divide_in_interrupt() {
    TICKS.with(|ticks| *ticks += 1);
    if math::div_rem_32(1_000_003, 7) != (142_857, 4) || math::sqrt_32(1_000_000) != 1000 {
        WRONG.with(|wrong| *wrong += 1);
    }
}

fn divides_right(seed: i64) -> bool {
    let (num, den) = (seed * 1_000_000_007, (seed as i32 % 9000) * 2 + 1);
    math::div_rem_64(num, den) == Software.div_rem_64(num, den)
        && math::sqrt_64(seed as u64 * seed as u64) == seed as u32
}

fn math_unit() {
    let pairs =
        [(1_000_000_007, 13), (-1_234_567_890, 4567), (7 << 32, -(3 << 12)), (-5, 0), (5, 0)];
    check(
        "division",
        pairs.into_iter().all(|(n, d)| Hardware.div_rem_64(n, d) == Software.div_rem_64(n, d))
            && math::div_rem_32(-7, 2) == (-3, -1)
            && math::div_rem_long(1 << 62, 1 << 40) == (1 << 22, 0),
    );
    check(
        "square root",
        [0, 1, 2, 1 << 40, 1_000_000_007 * 1_000_000_007 - 1, u64::MAX]
            .into_iter()
            .all(|value| Hardware.sqrt_u64(value) == Software.sqrt_u64(value))
            && math::sqrt_32(u32::MAX) == 0xffff,
    );
    let (seven, two) = (Fx32::from_int(7), Fx32::from_int(2));
    let normal = Hardware.normalize([Fx32::from_int(3), Fx32::ZERO, Fx32::from_int(4)]);
    check(
        "fixed point",
        Hardware.div_fx(seven, two).raw() == 7 << 11
            && Hardware.sqrt_fx(Fx32::from_int(9)) == Fx32::from_int(3)
            && normal.map(Fx32::raw) == [2457, 0, 3276],
    );

    static STACK: Stack<2048> = Stack::new();
    static DONE: Mailbox<1> = Mailbox::new();
    Timer::Timer1.start(
        ClockDivider::Div1,
        ClockDivider::Div1.start_value(5000),
        Some(divide_in_interrupt),
    );
    TICKS.with(|ticks| *ticks = 0);
    let other = thread::spawn(&STACK, MAIN_PRIO - 1, || {
        let mut ok = true;
        for round in 0..50 {
            thread::sleep_us(1000);
            ok &= (0..50).all(|i| divides_right(black_box(round * 100 + i + 1)));
        }
        DONE.try_send(ok.into());
        0
    })
    .unwrap();
    let mut ok = true;
    let mut seed = 0;
    while DONE.is_empty() {
        seed += 1;
        ok &= divides_right(black_box(seed));
    }
    other.join();
    Timer::Timer1.stop();
    let ticks = TICKS.with(|ticks| *ticks);
    check(
        "math unit in threads and interrupts",
        ok && DONE.recv() == 1 && ticks > 100 && WRONG.with(|wrong| *wrong) == 0,
    );
}

fn trigonometry() {
    let sine = |degrees| Angle::from_degrees(degrees).sin().raw();
    check(
        "sine and cosine",
        [sine(0), sine(90), sine(180), sine(270)] == [0, 4096, 0, -4096]
            && sine(30).abs_diff(2048) <= 2
            && Angle::from_degrees(60).cos().raw().abs_diff(2048) <= 2,
    );
    check(
        "tangent and arc functions",
        Angle::from_degrees(45).tan().raw().abs_diff(4096) <= 2
            && Angle::asin(Fx32::ONE).to_degrees() == 90
            && Angle::acos(Fx32::ZERO).to_degrees() == 90,
    );
}

fn other_processor() {
    pxi::wait_remote(Pxi::User0);
    check("ARM7 thread-local values", pxi::send_and_receive(Pxi::User0, ARM7_THREADS) == 1);
    check("ARM7 BIOS", pxi::send_and_receive(Pxi::User0, ARM7_BIOS) == 1000);
    // The sound amplifier is on, so the register is not 0.
    check("ARM7 power management", pxi::send_and_receive(Pxi::User0, ARM7_POWER) != 0);
    // 2020 was long before this program.
    check("clock", system::unix_time() > 1_577_836_800);

    // The user settings are at the end of the firmware memory, which has two copies of them.
    let mut offset = [0; 2];
    let read = pm::read_nvram(&mut offset, 0x20);
    let offset = u32::from(u16::from_le_bytes(offset)) * 8;
    let name = env::USER_SETTINGS.read().user;
    let found = [offset, offset + 0x100].into_iter().any(|copy| {
        let mut bytes = [0; 20];
        pm::read_nvram(&mut bytes, copy + 6)
            && bytes.as_chunks().0.iter().map(|&pair| u16::from_le_bytes(pair)).eq(name.name_ucs2)
    });
    check("firmware memory", read && found);
}

/// A loop of a square wave with 500 Hz at 32000 samples per second.
fn square_wave() -> sound::Samples {
    let words: Vec<u32> =
        (0..64).map(|i| if i % 32 < 16 { 0x6000_6000 } else { 0xa000_a000 }).collect();
    sound::Samples::new(Box::leak(words.into_boxed_slice()))
}

fn capture_buffer() -> InputBuffer {
    InputBuffer::new(Box::leak(vec![CacheAligned([0; 8]); 64].into_boxed_slice()))
}

fn loudest(buffer: InputBuffer) -> u32 {
    (0..buffer.words() as usize)
        .flat_map(|i| {
            let word = buffer.read(i);
            [word as i16, (word >> 16) as i16]
        })
        .map(|sample| sample.unsigned_abs().into())
        .max()
        .unwrap_or(0)
}

/// Records what the left and the right side of the mixer play for a few frames.
fn mixer_volumes() -> [u32; 2] {
    let buffers = [capture_buffer(), capture_buffer()];
    for (unit, buffer) in (0..).zip(buffers) {
        calico_sound::prepare_capture(
            unit,
            calico_sound::SoundCapDst::ChBNormal,
            calico_sound::SoundCapSrc::Mixer,
            false,
            calico_sound::SoundCapFmt::Pcm16,
            buffer,
        );
        let timer = calico_sound::sound_timer_from_hz(32000) as u16;
        calico_sound::set_timer(2 * unit + 1, timer);
    }
    calico_sound::start(0, 0b11);
    frames(5);
    calico_sound::stop(0, 0b11);
    calico_sound::synchronize();
    buffers.map(loudest)
}

fn sounds() {
    sound::enable();
    let active = |channel: sound::Channel| {
        let mask = calico_sound::active_channels();
        // Channels do not tell their number, so this stops one to find it.
        channel.stop();
        let now = calico_sound::active_channels();
        channel.resume();
        mask != now
    };

    let sample =
        sound::play_sample(square_wave(), SoundFmt::Pcm16, 32000, 127, 64, Some(0)).unwrap();
    check("sample plays", active(sample));
    frames(2);
    let [left, right] = mixer_volumes();
    check("sample is in the mixer", left > 1000 && right > 1000);
    sample.set_pan(0);
    frames(2);
    let [left, right] = mixer_volumes();
    check("panning", left > 1000 && right < 100);
    sample.set_pan(127);
    frames(2);
    let [left, right] = mixer_volumes();
    check("panning to the right", left < 100 && right > 1000);
    sample.set_pan(64);
    sample.set_volume(16);
    frames(2);
    let [quiet, _] = mixer_volumes();
    sample.set_volume(127);
    frames(2);
    let [loud, _] = mixer_volumes();
    check("volume", quiet > 100 && quiet * 4 < loud);
    sample.stop();
    frames(2);
    let [left, right] = mixer_volumes();
    check("sample stops", left < 100 && right < 100 && calico_sound::active_channels() == 0);

    let tone = sound::play_tone(SoundDuty::Percent50, 4000, 127, 64).unwrap();
    frames(2);
    let [left, _] = mixer_volumes();
    check("tone", active(tone) && left > 1000);
    tone.stop();
    let noise = sound::play_noise(8000, 127, 64).unwrap();
    frames(2);
    let [left, _] = mixer_volumes();
    check("noise", active(noise) && left > 1000);
    noise.stop();

    // 128 samples are over long before 4 frames, and the channel is free again.
    sound::play_sample(square_wave(), SoundFmt::Pcm16, 32000, 127, 64, None).unwrap();
    frames(4);
    check("sample ends", calico_sound::active_channels() == 0);

    static HALVES: IrqCell<u32> = IrqCell::new(0);
    let record = sound::record(
        capture_buffer(),
        MicFmt::Pcm16,
        8000,
        Some(&|_| {
            HALVES.with(|halves| *halves += 1);
        }),
    );
    frames(30);
    sound::stop_recording();
    let halves = HALVES.with(|halves| *halves);
    // 30 frames fill the buffer of 1024 samples about four times.
    check("microphone", record.is_ok() && (6..=10).contains(&halves));
}

fn storage() {
    match Card::open() {
        Ok(mut card) => {
            let header = card.read_header();
            let title: Vec<u8> = header[..3].iter().flat_map(|word| word.to_le_bytes()).collect();
            let own = env::APP_NDS_HEADER.read().title;
            note(format_args!("card: title {title:02x?}"));
            check("card header", title == own);
            let save = card.saved_game().map(|mut memory| (memory.kind(), memory.size()));
            note(format_args!("saved game: {save:?}"));
        }
        Err(error) => note(format_args!("card: {error:?}")),
    }

    check(
        "GBA slot closed",
        slot2::read_rom(0) == Err(slot2::NotOpen) && slot2::detect().is_none(),
    );
    if gbacart::open().is_ok() {
        // The emulator has nothing in the slot, so this only has to answer.
        let found = slot2::detect();
        note(format_args!("GBA slot: {found:?}"));
        check("GBA slot open", slot2::read_rom(0).is_ok());
        gbacart::close();
    }

    blk::init();
    let device = blk::BlkDevice::Dldi;
    if blk::is_present(device) && blk::init_device(device).is_ok() {
        let mut sector = Box::new(CacheAligned([0; 512]));
        let read = blk::read_sectors(device, 0, &mut sector.0);
        check(
            "SD card",
            read.is_ok() && blk::sector_count(device) > 0 && sector.0[510..] == [0x55, 0xaa],
        );
    } else {
        note(format_args!("SD card: none"));
    }
}

fn controls(memory: Memory<'static, SubBackground>) {
    let mut keyboard = ScreenKeyboard::demo(memory);
    keyboard.show();
    note(format_args!("press A and X and touch a key"));
    let mut buttons = Buttons::new();
    let (mut pressed_keys, mut released_keys) = (0, 0);
    let mut touched = None;
    let mut events = Vec::new();
    for _ in 0..600 {
        thread::wait_vblank();
        input::scan(&mut buttons);
        pressed_keys |= u32::from(buttons.down());
        released_keys |= u32::from(buttons.up());
        if let Some(data) = input::touch() {
            touched = Some((i32::from(data.px), i32::from(data.py)));
        }
        events.extend(keyboard.update());
        let wanted = KEY_A | KEY_X | KEY_TOUCH;
        if released_keys & wanted == wanted && events.len() >= 2 {
            break;
        }
    }
    let key = touched.and_then(|(x, y)| keyboard.keyboard.key_at(x, y));
    keyboard.hide();
    let both = |keys: u32| pressed_keys & keys == keys && released_keys & keys == keys;
    check("button A", both(KEY_A));
    check("button X", both(KEY_X));
    // The pen of the test is at (100, 150).
    let near = |(x, y): (i32, i32)| x.abs_diff(100) <= 2 && y.abs_diff(150) <= 2;
    check("touch screen", both(KEY_TOUCH) && touched.is_some_and(near));
    let typed = key
        .filter(|key| matches!(key, Key::Char(_)))
        .is_some_and(|key| events.starts_with(&[KeyEvent::Pressed(key), KeyEvent::Released(key)]));
    check("keyboard", typed);
}

/// The instruction that the architecture reserves as undefined.
const UNDEFINED: u32 = 0xe7f0_00f0;

#[unsafe(naked)]
extern "C" fn undefined() {
    core::arch::naked_asm!(".word {}", "bx lr", const UNDEFINED);
}

fn report_crash(context: &Context, flags: u32) {
    let (kind, address) = context.cause(flags);
    // SAFETY: the address comes from the context of this crash.
    let opcode = unsafe { exception::read_opcode(address, context.cpsr & 1 << 5 != 0) };
    check(
        "exception handler",
        kind == Kind::UndefinedInstruction
            && address == undefined as *const () as u32
            && opcode == UNDEFINED,
    );
    verdict();
}

/// Runs an undefined instruction. The handler never returns to it.
pub fn crash() {
    // SAFETY: the handler only writes to the console and the debug output.
    unsafe { exception::set_handler(report_crash) };
    undefined();
    check("exception handler", false);
    verdict();
}
