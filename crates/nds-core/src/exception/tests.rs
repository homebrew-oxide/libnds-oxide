// SPDX-License-Identifier: Zlib

use super::*;
use alloc::string::ToString;

const CODE: u32 = 0x0200_1000;

fn context(thumb: bool) -> Context {
    let mut r = core::array::from_fn(|i| 0x100 * (i as u32 + 1));
    r[13] = 0x0b00_3f00;
    r[15] = CODE;
    let cpsr = ARM_PSR_MODE_SYS | if thumb { ARM_PSR_T } else { 0 };
    Context { r, cpsr, spsr: 0, cp15cr: 0x5_707d, excpt_cpsr: ARM_PSR_MODE_ABT | ARM_PSR_I }
}

#[test]
fn decodes_thumb_instructions() {
    let context = context(true);
    for (opcode, address) in [
        (0x4902, CODE + 4 + 8),     // ldr r1, [pc, #8]
        (0x58d1, 0x300 + 0x400),    // ldr r1, [r2, r3]
        (0x5ed1, 0x300 + 0x400),    // ldrsh r1, [r2, r3]
        (0x68d1, 0x300 + 12),       // ldr r1, [r2, #12]
        (0x78d1, 0x300 + 3),        // ldrb r1, [r2, #3]
        (0x88d1, 0x300 + 6),        // ldrh r1, [r2, #6]
        (0x9103, 0x0b00_3f00 + 12), // str r1, [sp, #12]
        (0xb503, 0x0b00_3f00 - 12), // push {r0, r1, lr}
        (0xbd03, 0x0b00_3f00),      // pop {r0, r1, pc}
        (0xca03, 0x300),            // ldm r2!, {r0, r1}
    ] {
        assert_eq!(context.data_address(CODE, opcode), Some(address), "{opcode:x}");
    }
    for opcode in [0x4611, 0xb082, 0x2001] {
        assert_eq!(context.data_address(CODE, opcode), None);
    }
}

#[test]
fn decodes_arm_instructions() {
    let mut context = context(false);
    context.r[4] = 0x8000_0010;
    for (opcode, address) in [
        (0xe102_1093, 0x300),                               // swp r1, r3, [r2]
        (0xe592_1008, 0x300 + 8),                           // ldr r1, [r2, #8]
        (0xe512_1008, 0x300 - 8),                           // ldr r1, [r2, #-8]
        (0xe492_1008, 0x300),                               // ldr r1, [r2], #8
        (0xe59f_1010, CODE + 8 + 16),                       // ldr r1, [pc, #16]
        (0xe792_1103, 0x300 + 0x1000),                      // ldr r1, [r2, r3, lsl #2]
        (0xe792_1244, 0x300_u32.wrapping_add(0xf800_0001)), // ldr r1, [r2, r4, asr #4]
        (0xe792_1024, 0x300),                               // ldr r1, [r2, r4, lsr #32]
        (0xe792_1064, 0x300 + 0x4000_0008),                 // ldr r1, [r2, r4, rrx]
        (0xe712_1003, 0x300_u32.wrapping_sub(0x400)),       // ldr r1, [r2, -r3]
        (0xe1d2_11b4, 0x300 + 0x14),                        // ldrh r1, [r2, #0x14]
        (0xe192_10b3, 0x300 + 0x400),                       // ldrh r1, [r2, r3]
        (0xe0d2_11b4, 0x300),                               // ldrh r1, [r2], #0x14
        (0xe1c2_00d8, 0x300 + 8),                           // ldrd r0, [r2, #8]
        (0xe892_0003, 0x300),                               // ldmia r2, {r0, r1}
        (0xe92d_4003, 0x0b00_3f00 - 12),                    // push {r0, r1, lr}
        (0xe992_0003, 0x304),                               // ldmib r2, {r0, r1}
        (0xe812_0003, 0x300 - 4),                           // ldmda r2, {r0, r1}
    ] {
        assert_eq!(context.data_address(CODE, opcode), Some(address), "{opcode:x}");
    }
    // mul r1, r2, r3; add r1, r2, r3; b .
    for opcode in [0xe001_0392, 0xe082_1003, 0xeaff_fffe] {
        assert_eq!(context.data_address(CODE, opcode), None);
    }
}

#[test]
fn finds_the_cause() {
    let mut context = context(false);
    assert_eq!(context.cause(2), (Kind::DataAbort, CODE));
    assert_eq!(context.cause(3), (Kind::PrefetchAbort, CODE));
    assert_eq!(context.cause(0), (Kind::DataAbort, CODE - 8));
    context.r[15] = 0x0400_0004;
    assert_eq!(context.cause(0), (Kind::PrefetchAbort, 0x0400_0000));
    context.excpt_cpsr = ARM_PSR_MODE_UND;
    assert_eq!(context.cause(3), (Kind::UndefinedInstruction, 0x0400_0000));
    context.cpsr |= ARM_PSR_T;
    assert_eq!(context.cause(3), (Kind::UndefinedInstruction, 0x0400_0002));
}

#[test]
fn prints_the_registers() {
    let mut context = context(false);
    let text = Report::new(&context, 2, |address, thumb| {
        assert_eq!((address, thumb), (CODE, false));
        0xe592_1008
    })
    .to_string();
    let expected = "     Guru Meditation Error!
          data abort!

  pc: 02001000  addr: 00000308

  r0: 00000100   r8 : 00000900
  r1: 00000200   r9 : 00000A00
  r2: 00000300   r10: 00000B00
  r3: 00000400   r11: 00000C00
  r4: 00000500   r12: 00000D00
  r5: 00000600   sp : 0B003F00
  r6: 00000700   lr : 00000F00
  r7: 00000800  cp15: 0005707D
cpsr: 0000001F
";
    assert_eq!(text, expected);
    context.cpsr = ARM_PSR_MODE_IRQ;
    context.excpt_cpsr = ARM_PSR_MODE_UND;
    let text = Report::new(&context, 3, |_, _| unreachable!()).to_string();
    assert!(text.contains("     undefined instruction!\n"));
    assert!(text.ends_with("cpsr: 00000012  spsr: 00000000\n"));
}
