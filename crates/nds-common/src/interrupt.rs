// SPDX-License-Identifier: Zlib
//! Interrupts. `calico::irq` connects handlers to them.

/// Interrupts of the console as bits, see `calico::irq::set`.
#[doc(alias("IRQ_MASKS", "IRQ_MASK", "IRQ_MASKSAUX", "IRQ_MASKAUX"))]
pub use calico::abi::irq;
/// Turns all interrupts off until it is dropped, even for other threads.
#[doc(alias("enterCriticalSection", "leaveCriticalSection", "IME_VALUE"))]
pub use calico::irq::ControllerGuard;
/// Function without parameters.
#[doc(alias("VoidFn", "fp"))]
pub use calico::irq::Handler;
/// Second interrupt controller, which only exists in DSi mode.
#[cfg(not(target_feature = "v5te"))]
#[doc(alias("irqSetAUX", "irqClearAUX", "irqEnableAUX", "irqDisableAUX"))]
pub use calico::irq::second;
#[doc(alias = "swiIntrWait")]
pub use calico::thread::wait_irq;
#[doc(alias = "swiWaitForVBlank")]
pub use calico::thread::wait_vblank;
