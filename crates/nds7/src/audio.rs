// SPDX-License-Identifier: Zlib
//! Registers of the sound hardware. `calico::sound` has functions for the channels.

pub use calico::abi::{mic::*, sound::*};
pub use calico::regs::*;

#[doc(alias = "SOUND_VOL")]
pub use calico::abi::sound::soundcnt_vol;

#[doc(alias = "SOUND_PAN")]
pub use calico::abi::sound::soundxcnt_pan;

#[doc(alias = "SNDEXTCNT_RATIO")]
pub use calico::abi::sound::sndexcnt_mix_ratio;

#[doc(alias = "MICCNT_FREQ_DIV")]
pub use calico::abi::mic::micex_cnt_rate_div;

#[doc(alias = "SCHANNEL_CR")]
pub use calico::regs::sound_cnt;

#[doc(alias = "SCHANNEL_VOL")]
pub use calico::regs::sound_vol;

#[doc(alias = "SCHANNEL_PAN")]
pub use calico::regs::sound_pan;

#[doc(alias = "SCHANNEL_SOURCE")]
pub use calico::regs::sound_source;

#[doc(alias = "SCHANNEL_TIMER")]
pub use calico::regs::sound_timer;

#[doc(alias = "SCHANNEL_REPEAT_POINT")]
pub use calico::regs::sound_loop_start;

#[doc(alias = "SCHANNEL_LENGTH")]
pub use calico::regs::sound_len;

/// Value of the timer register of a channel for a sampling rate in Hz.
#[doc(alias = "SOUND_FREQ")]
pub const fn timer_register(hz: u32) -> u16 {
    sound_timer_from_hz(hz).wrapping_neg() as u16
}

/// Format bits of the DSi microphone register. Their meaning is not known, and 2 always works.
#[doc(alias = "MICCNT_FORMAT")]
pub const fn mic_format(format: u16) -> u16 {
    format & 3
}
