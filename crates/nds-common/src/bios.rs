// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2010 Michael Noland (joat), Jason Rogers (dovoto), Dave Murphy (WinterMute)
//! Functions of the BIOS.
//!
//! `nds_core::decompress` is a safe alternative to the functions that unpack data, and
//! `copy_from_slice` and `fill` to [`cpu_set`].

pub use calico::bios::*;

#[doc(alias = "swiDelay")]
pub use calico::bios::wait_by_loop;

#[doc(alias("swiDivide", "swiRemainder", "swiDivMod"))]
pub use calico::bios::div_mod;

#[doc(alias(
    "swiCopy",
    "COPY_MODE_HWORD",
    "COPY_MODE_WORD",
    "COPY_MODE_COPY",
    "COPY_MODE_FILL"
))]
pub use calico::bios::cpu_set;

#[doc(alias = "swiSqrt")]
pub use calico::bios::sqrt;

#[doc(alias = "swiCRC16")]
pub use calico::bios::crc16;

#[doc(alias = "swiIsDebugger")]
pub use calico::bios::is_debugger;

#[doc(alias = "swiUnpackBits")]
pub use calico::bios::bit_unpack;

#[doc(alias = "UnpackStruct")]
pub use calico::bios::BitUnpackParams;

#[doc(alias = "swiDecompressLZSSWram")]
pub use calico::bios::lz77_uncomp_wram;

#[doc(alias = "swiDecompressLZSSVram")]
pub use calico::bios::lz77_uncomp_vram_stream;

#[doc(alias = "swiDecompressHuffman")]
pub use calico::bios::huff_uncomp_stream;

#[doc(alias = "swiDecompressRLEWram")]
pub use calico::bios::rl_uncomp_wram;

#[doc(alias = "swiDecompressRLEVram")]
pub use calico::bios::rl_uncomp_vram_stream;

#[doc(alias("DecompressionStream", "TDecompressionStream"))]
#[doc(alias("getHeaderCallback", "getResultCallback", "getByteCallback"))]
pub use calico::bios::StreamCallbacks;

#[cfg(target_feature = "v5te")]
#[doc(alias = "swiSetHaltCR")]
pub use calico::bios::custom_post;

#[cfg(target_feature = "v5te")]
#[doc(alias = "swiDecodeDelta8")]
pub use calico::bios::diff8_unfilter_wram;

#[cfg(target_feature = "v5te")]
#[doc(alias = "swiDecodeDelta16")]
pub use calico::bios::diff16_unfilter;

#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiSetHaltCR")]
pub use calico::bios::custom_halt;

/// Starts the program of a Game Boy Advance cartridge. The console stays in that mode until it is
/// turned off.
#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiSwitchToGBAMode")]
pub fn switch_to_gba_mode() -> ! {
    custom_halt(0x40)
}

#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiHalt")]
pub use calico::bios::halt;

#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiSleep")]
pub use calico::bios::sleep;

#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiGetSineTable")]
pub use calico::bios::sine_table;

#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiGetPitchTable")]
pub use calico::bios::pitch_table;

#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiGetVolumeTable")]
pub use calico::bios::volume_table;

#[cfg(not(target_feature = "v5te"))]
#[doc(alias = "swiChangeSoundBias")]
pub use calico::bios::sound_bias;

/// Decrypts signatures. Its functions only exist on the DSi.
#[doc(alias("swiRSAInitHeap", "swiRSAHeapContext_t", "swiRSAbuffers_t"))]
#[doc(alias("swiRSADecryptRAW", "swiRSADecrypt", "swiRSADecryptPGP"))]
pub use calico::bios::RsaHeap;

/// Calculates a hash in several steps. Its functions only exist on the DSi.
#[doc(alias("swiSHA1Init", "swiSHA1Update", "swiSHA1Final", "swiSHA1context_t"))]
pub use calico::bios::Sha1;

#[doc(alias = "swiSHA1Calc")]
pub use calico::bios::sha1;

#[doc(alias = "swiSHA1Verify")]
pub use calico::bios::sha1_verify;
