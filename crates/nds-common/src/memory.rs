// SPDX-License-Identifier: Zlib
//! Layout of files and shared memory.

#[doc(alias("sNDSBanner", "tNDSBanner"))]
pub use calico::abi::env::NdsBanner;
#[doc(alias("sNDSHeader", "tNDSHeader"))]
pub use calico::abi::env::NdsHeader;
#[doc(alias("__DSiHeader", "tDSiHeader"))]
pub use calico::abi::env::TwlHeader;
/// Settings of the user, without the padding around them.
#[doc(alias("tPERSONAL_DATA", "PERSONAL_DATA"))]
pub use calico::abi::env::UserSettings;
/// The settings that the ARM7 loaded.
#[doc(alias = "PersonalData")]
pub use calico::env::USER_SETTINGS;
#[doc(alias("sGBAHeader", "tGBAHeader"))]
pub use nds_core::slot2::GbaHeader;
