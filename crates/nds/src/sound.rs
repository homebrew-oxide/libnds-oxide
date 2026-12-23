// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2024 Dave Murphy (WinterMute), fincs
//! Samples, tones, noise and the microphone.
//!
//! The program of the ARM7 has to run the servers for sound and the microphone. `calico::sound`
//! has more functions, for example to loop back the output.

use calico::{
    abi::{
        pm::PM_MIC_GAIN_160,
        sound::{SOUND_NUM_CHANNELS, SoundMode, sound_timer_from_hz},
        timer::{TIMER_PRESCALER_1, timer_calc_period},
    },
    mic, pm,
    sound::{self, FIRST_PSG_CHANNEL, Pcm},
};
use core::ops::Range;

/// Recorded data, or a buffer for it.
#[doc(alias = "MicCallback")]
pub use calico::mic::{Callback as MicCallback, InputBuffer, Unavailable};
pub use calico::sound::Samples;

#[doc(alias = "DutyCycle")]
pub use calico::abi::sound::SoundDuty;
#[doc(alias = "SoundFormat")]
pub use calico::abi::sound::SoundFmt;
#[doc(alias = "MicFormat")]
pub use calico::mic::MicFmt;

/// The last two channels can make noise.
const FIRST_NOISE_CHANNEL: u32 = 14;

/// Turns the sound hardware on, which playing something does as well.
#[doc(alias = "soundEnable")]
pub fn enable() {
    sound::init();
    sound::set_power(true);
}

#[doc(alias = "soundDisable")]
pub fn disable() {
    sound::init();
    sound::set_power(false);
}

/// Channel that plays something. When it is done, other sounds can use the channel.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Channel(u32);

fn find_channel(range: Range<u32>) -> Option<Channel> {
    sound::init();
    let active = sound::active_channels();
    range.into_iter().find(|channel| active >> channel & 1 == 0).map(Channel)
}

/// The sound hardware has 16 times as many steps.
fn hardware_volume(volume: u8) -> u32 {
    u32::from(volume) << 4
}

/// Frequencies below 256 Hz are too low for the hardware.
fn timer(frequency: u32) -> u16 {
    sound_timer_from_hz(frequency).try_into().unwrap_or(u16::MAX)
}

/// Plays samples once, or repeats them from the word `loop_start` on.
///
/// The volume goes from 0 to 127, and `pan` from 0 (left) to 127 (right). Returns `None` if all
/// channels are in use.
#[doc(alias = "soundPlaySample")]
pub fn play_sample(
    samples: Samples,
    format: SoundFmt,
    frequency: u32,
    volume: u8,
    pan: u8,
    loop_start: Option<u16>,
) -> Option<Channel> {
    let channel = find_channel(0..SOUND_NUM_CHANNELS)?;
    let mode = if loop_start.is_some() { SoundMode::Repeat } else { SoundMode::OneShot };
    let pcm = Pcm { samples, fmt: format, mode, loop_start: loop_start.unwrap_or(0) };
    let timer = timer(frequency);
    sound::prepare_pcm(channel.0, true, hardware_volume(volume), pan.into(), timer, &pcm);
    Some(channel)
}

fn play_generated(
    channels: Range<u32>,
    duty: SoundDuty,
    frequency: u32,
    volume: u8,
    pan: u8,
) -> Option<Channel> {
    let channel = find_channel(channels)?;
    let timer = timer(frequency);
    sound::prepare_psg(channel.0, true, hardware_volume(volume), pan.into(), timer, duty);
    Some(channel)
}

/// Plays a square wave until the channel is stopped. `frequency` is 8 times that of the tone.
#[doc(alias = "soundPlayPSG")]
pub fn play_tone(duty: SoundDuty, frequency: u32, volume: u8, pan: u8) -> Option<Channel> {
    play_generated(FIRST_PSG_CHANNEL..FIRST_NOISE_CHANNEL, duty, frequency, volume, pan)
}

/// Plays noise until the channel is stopped.
#[doc(alias = "soundPlayNoise")]
pub fn play_noise(frequency: u32, volume: u8, pan: u8) -> Option<Channel> {
    let channels = FIRST_NOISE_CHANNEL..SOUND_NUM_CHANNELS;
    play_generated(channels, SoundDuty::Percent12_5, frequency, volume, pan)
}

impl Channel {
    const fn mask(self) -> u16 {
        1 << self.0
    }

    /// Stops the sound. After [`Self::resume`], it starts from the beginning.
    #[doc(alias("soundPause", "soundKill"))]
    pub fn stop(self) {
        sound::stop(self.mask(), 0);
    }

    #[doc(alias = "soundResume")]
    pub fn resume(self) {
        sound::start(self.mask(), 0);
    }

    /// Changes the volume, from 0 to 127.
    #[doc(alias = "soundSetVolume")]
    pub fn set_volume(self, volume: u8) {
        sound::set_volume(self.0, hardware_volume(volume));
    }

    /// Moves the sound between left (0) and right (127).
    #[doc(alias = "soundSetPan")]
    pub fn set_pan(self, pan: u8) {
        sound::set_pan(self.0, pan.into());
    }

    #[doc(alias = "soundSetFreq")]
    pub fn set_frequency(self, frequency: u32) {
        sound::set_timer(self.0, timer(frequency));
    }

    /// Changes the shape of a tone.
    ///
    /// # Panics
    ///
    /// Panics if the channel does not play a tone or noise.
    #[doc(alias = "soundSetWaveDuty")]
    pub fn set_duty(self, duty: SoundDuty) {
        sound::set_duty(self.0, duty);
    }
}

/// Records from the microphone until [`stop_recording`]. The buffer is filled again and again, and
/// `callback` gets each half when it is full.
#[doc(alias = "soundMicRecord")]
pub fn record(
    buffer: InputBuffer,
    format: MicFmt,
    frequency: u32,
    callback: Option<MicCallback>,
) -> Result<(), Unavailable> {
    mic::init();
    let period = timer_calc_period(TIMER_PRESCALER_1, frequency);
    mic::set_cpu_timer(TIMER_PRESCALER_1, period.try_into().map_err(|_| Unavailable)?)?;
    mic::set_callback(callback).map_err(|_| Unavailable)?;
    pm::set_mic_amp(true, PM_MIC_GAIN_160);
    let result = mic::start(buffer, format, mic::MicMode::DoubleBuffer);
    if result.is_err() {
        pm::set_mic_amp(false, 0);
    }
    result
}

#[doc(alias = "soundMicOff")]
pub fn stop_recording() {
    mic::stop();
    pm::set_mic_amp(false, 0);
}
