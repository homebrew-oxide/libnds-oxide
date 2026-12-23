// SPDX-License-Identifier: Zlib
//! Caches of the ARM9. The functions of [`dma`](crate::dma) take care of them.

pub use calico::cache::*;

#[doc(alias = "DC_FlushRange")]
pub use calico::cache::dcache_flush;

#[doc(alias = "DC_FlushAll")]
pub use calico::cache::dcache_flush_all;

#[doc(alias = "DC_InvalidateRange")]
pub use calico::cache::dcache_invalidate;

#[doc(alias = "IC_InvalidateRange")]
pub use calico::cache::icache_invalidate;

#[doc(alias = "IC_InvalidateAll")]
pub use calico::cache::icache_invalidate_all;
