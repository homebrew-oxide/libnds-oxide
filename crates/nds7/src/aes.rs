// SPDX-License-Identifier: Zlib
//! AES engine of the DSi.

pub use calico::aes::*;

#[doc(alias("aes_keyslot", "AES_KEYSLOT"))]
pub use calico::aes::Engine;

#[doc(alias = "AES_CNT_DMA_WRITE_SIZE")]
pub use calico::aes::aes_wrfifo_dma_size;

#[doc(alias = "AES_CNT_DMA_READ_SIZE")]
pub use calico::aes::aes_rdfifo_dma_size;

/// Length of the authentication code in bytes, an even number up to 16.
#[doc(alias = "AES_CNT_MAC_SIZE")]
pub use calico::aes::aes_ccm_mac_size;

#[doc(alias = "AES_CNT_KEYSLOT")]
pub use calico::aes::aes_key_slot;

#[doc(alias = "AES_CNT_MODE")]
pub use calico::aes::aes_mode;
