// SPDX-License-Identifier: Zlib
//! Sound and touch screen chip of the DSi.

pub use calico::codec::*;

#[doc(alias("CDC_CONTROL", "CDC_SOUND", "CDC_TOUCHCNT", "CDC_TOUCHDATA"))]
pub use calico::codec::CdcPage;

#[doc(alias = "cdcIsAvailable")]
pub use calico::codec::is_dsi_mode;
