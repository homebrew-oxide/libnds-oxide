// SPDX-License-Identifier: Zlib
//! Synchronization register between the processors. Messages go through `calico::pxi`.

use calico::{
    abi::pxi::{PXI_SYNC_IRQ_SEND, pxi_sync_recv, pxi_sync_send},
    cpu::IrqGuard,
    regs::REG_PXI_SYNC,
};

/// Bits of the synchronization register (`PXI_SYNC_*`) and the queue (`PXI_CNT_*`).
#[doc(alias("IPC_SYNC_BITS", "IPC_CONTROL_BITS"))]
pub use calico::abi::pxi as bits;

/// Shows a number from 0 to 15 to the other processor and raises `IRQ_PXI_SYNC` there, if it
/// allows that.
#[doc(alias = "IPC_SendSync")]
pub fn send_sync(value: u32) {
    let _guard = IrqGuard::new();
    let kept = REG_PXI_SYNC.read() & 0xf0ff;
    REG_PXI_SYNC.write(kept | (pxi_sync_send(value) | PXI_SYNC_IRQ_SEND) as u16);
}

/// The number that the other processor sent.
#[doc(alias = "IPC_GetSync")]
pub fn sync() -> u32 {
    pxi_sync_recv(REG_PXI_SYNC.read().into())
}
