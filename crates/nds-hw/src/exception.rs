// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2023 fincs
//! Handler for crashes of the ARM9.

use calico_abi::{cp15::*, mm::MM_MAINRAM, mm::arm9::MM_BIOS, mm_env::MM_ENV_EXCPT_VECTOR, psr::*};
use calico_hw::cell::IrqCell;
use core::arch::global_asm;
use nds_core::exception::Context;

/// Function that runs after a crash. It gets the registers and the flags for
/// [`Context::cause`]. The processor stops when it returns.
#[doc(alias = "ExcptHandler")]
pub type Handler = fn(&Context, u32);

static HANDLER: IrqCell<Option<Handler>> = IrqCell::new(None);

global_asm!(
    ".section .text.nds_exception, \"ax\", %progbits",
    ".arm",
    ".balign 4",
    ".type __nds_exception, %function",
    "__nds_exception:",
    // The stack goes to the end of the mirror of ITCM, which is as large as possible.
    "mov r12, #{tcm_32m}",
    "mcr p15, 0, r12, c9, c1, 1",
    "bic r12, sp, #3",
    "and lr, sp, #3",
    "mov sp, #{stack}",
    "sub sp, sp, #20*4",
    "stmia sp, {{r0-r7}}",
    // The BIOS and calico left cp15cr, cpsr, r12 and pc on the old stack.
    "ldmia r12, {{r0-r3}}",
    "str r0, [sp, #18*4]",
    "str r1, [sp, #16*4]",
    "mov r12, r2",
    "str r3, [sp, #15*4]",
    // The other registers belong to the mode of the interrupted code.
    "mrs r2, cpsr",
    "ands r4, r1, #0xf",
    "moveq r4, #0xf",
    "cmpne r4, #0xf",
    "orr r4, r4, #{masked_user}",
    "add r5, sp, #8*4",
    "mov r6, #0",
    "msr cpsr_c, r4",
    "stmia r5, {{r8-r14}}",
    "mrsne r6, spsr",
    "msr cpsr_c, r2",
    "str r6, [sp, #17*4]",
    "str r2, [sp, #19*4]",
    // The protection unit gets a simple configuration where the handler can read everything.
    "ldr r4, ={enable} | {size_4g}",
    "mcr p15, 0, r4, c6, c0, 0",
    "ldr r4, ={enable} | {size_16m} | {main_ram}",
    "mcr p15, 0, r4, c6, c1, 0",
    "ldr r4, ={enable} | {size_32k} | {bios}",
    "mcr p15, 0, r4, c6, c2, 0",
    "mrc p15, 0, r4, c9, c1, 0",
    "bic r4, r4, #0xff",
    "orr r4, r4, #{enable} | {size_16k}",
    "mcr p15, 0, r4, c6, c3, 0",
    "mov r4, #0",
    "mcr p15, 0, r4, c6, c4, 0",
    "mcr p15, 0, r4, c6, c5, 0",
    "mcr p15, 0, r4, c6, c6, 0",
    "mcr p15, 0, r4, c6, c7, 0",
    "ldr r4, =0x3633",
    "mcr p15, 0, r4, c5, c0, 2",
    "ldr r4, =0x0666",
    "mcr p15, 0, r4, c5, c0, 3",
    "mov r4, #0b0110",
    "mcr p15, 0, r4, c2, c0, 0",
    "mcr p15, 0, r4, c2, c0, 1",
    "mov r4, #0b0010",
    "mcr p15, 0, r4, c3, c0, 0",
    "mrc p15, 0, r4, c1, c0, 0",
    "orr r4, r4, #{protect}",
    "mcr p15, 0, r4, c1, c0, 0",
    "mov r0, sp",
    "mov r1, lr",
    "bl {dispatch}",
    ".pool",
    tcm_32m = const CP15_TCM_32M,
    stack = const MM_MAINRAM,
    masked_user = const ARM_PSR_I | ARM_PSR_F | ARM_PSR_MODE_USR,
    enable = const CP15_PU_ENABLE,
    size_4g = const CP15_PU_4G,
    size_16m = const CP15_PU_16M,
    size_32k = const CP15_PU_32K,
    size_16k = const CP15_PU_16K,
    main_ram = const MM_MAINRAM,
    bios = const MM_BIOS,
    protect = const CP15_CR_PU_ENABLE,
    dispatch = sym dispatch,
);

unsafe extern "C" {
    safe fn __nds_exception();
}

extern "C" fn dispatch(context: &Context, flags: u32) -> ! {
    if let Some(handler) = HANDLER.with(|handler| *handler) {
        handler(context, flags);
    }
    loop {
        calico_hw::cp15::wait_for_irq();
    }
}

/// Sets the function that runs after a crash.
///
/// # Safety
///
/// The handler runs in an exception mode on a stack of its own, with interrupts masked. It must
/// not wait for threads or interrupts, and whatever the program did may be half done.
#[doc(alias("setExceptionHandler", "EXCEPTION_VECTOR"))]
pub unsafe fn set_handler(handler: Handler) {
    HANDLER.with(|h| *h = Some(handler));
    let vector = MM_ENV_EXCPT_VECTOR as usize as *mut u32;
    // SAFETY: the word is reserved for this address.
    unsafe { vector.write_volatile(__nds_exception as *const () as usize as u32) };
}

/// Reads the instruction at an address that the processor tried to run: a halfword for Thumb
/// code, or a word.
///
/// # Safety
///
/// The address has to come from a [`Context`] whose crash is being handled.
pub unsafe fn read_opcode(address: u32, thumb: bool) -> u32 {
    let ptr = address as usize;
    // SAFETY: the instruction was run before the crash, so it can be read.
    unsafe {
        if thumb {
            ((ptr & !1) as *const u16).read_volatile().into()
        } else {
            ((ptr & !3) as *const u32).read_volatile()
        }
    }
}

/// Reads the word that the stack pointer of a [`Context`] points to, `offset` words further.
///
/// # Safety
///
/// As for [`read_opcode`].
pub unsafe fn read_stack(context: &Context, offset: u32) -> (u32, u32) {
    let address = (context.r[13] & !3).wrapping_add(4 * offset);
    // SAFETY: while the handler runs, the protection unit allows reads from any address.
    (address, unsafe { (address as usize as *const u32).read_volatile() })
}

/// Address from which the compiler counts the thread-local variables of the current thread.
pub fn thread_pointer() -> u32 {
    // SAFETY: the scheduler provides this function, and it only reads.
    unsafe extern "C" {
        safe fn __aeabi_read_tp() -> u32;
    }
    __aeabi_read_tp()
}
