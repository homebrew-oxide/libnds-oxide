// SPDX-License-Identifier: Zlib
// SPDX-FileCopyrightText: Copyright (C) 2005 - 2023 Dave Murphy (WinterMute), fincs
//! What a crash looked like, and which address caused it.

use calico_abi::psr::*;
use core::fmt;

/// Registers at the time of an exception.
#[doc(alias = "ExcptContext")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Context {
    pub r: [u32; 16],
    pub cpsr: u32,
    pub spsr: u32,
    /// Control register of the system control processor
    pub cp15cr: u32,
    /// Status register of the exception itself
    pub excpt_cpsr: u32,
}
const _: () = assert!(size_of::<Context>() == 20 * 4);
const _: () = assert!(core::mem::offset_of!(Context, excpt_cpsr) == 19 * 4);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    /// Code was run from an address that has none.
    PrefetchAbort,
    /// Data was accessed at an address that has none.
    DataAbort,
    UndefinedInstruction,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::PrefetchAbort => "prefetch abort!",
            Self::DataAbort => "data abort!",
            Self::UndefinedInstruction => "undefined instruction!",
        })
    }
}

impl Context {
    fn is_thumb(&self) -> bool {
        self.cpsr & ARM_PSR_T != 0
    }

    /// What happened, and the address of the instruction. `flags` are the low bits of the stack
    /// pointer that the handler got.
    pub fn cause(&self, flags: u32) -> (Kind, u32) {
        let pc = self.r[15];
        if self.excpt_cpsr & ARM_PSR_MODE_MASK != ARM_PSR_MODE_ABT {
            let len = if self.is_thumb() { 2 } else { 4 };
            return (Kind::UndefinedInstruction, pc.wrapping_sub(len));
        }
        if flags & 2 != 0 {
            let kind = if flags & 1 != 0 { Kind::PrefetchAbort } else { Kind::DataAbort };
            return (kind, pc);
        }
        // The BIOS does not tell the two apart. Code is only in ITCM and main RAM.
        let prefetch = pc.wrapping_sub(4);
        if (0x0100_0000..0x0300_0000).contains(&prefetch) {
            (Kind::DataAbort, pc.wrapping_sub(8))
        } else {
            (Kind::PrefetchAbort, prefetch)
        }
    }

    /// Lowest address that a load or store accesses. `opcode` is the instruction at `address`, with
    /// Thumb instructions in the lower half. Returns `None` for other instructions.
    #[doc(alias = "getExceptionAddress")]
    pub fn data_address(&self, address: u32, opcode: u32) -> Option<u32> {
        if self.is_thumb() {
            self.thumb_address(address, opcode)
        } else {
            self.arm_address(address, opcode)
        }
    }

    fn thumb_address(&self, address: u32, opcode: u32) -> Option<u32> {
        let low = |shift: u32| self.r[(opcode >> shift & 7) as usize];
        let short = opcode >> 6 & 0x1f;
        let long = (opcode & 0xff) * 4;
        let (base, offset) = match opcode >> 12 & 0xf {
            4 if opcode & 0x0800 != 0 => (address.wrapping_add(4) & !3, long),
            5 => (low(3), low(6)),
            6 => (low(3), short * 4),
            7 => (low(3), short),
            8 => (low(3), short * 2),
            9 => (self.r[13], long),
            // Bit 8 also stores LR or loads PC.
            0xb if opcode & 0x0e00 == 0x0400 => {
                (self.r[13], ((opcode & 0x1ff).count_ones() * 4).wrapping_neg())
            }
            0xb if opcode & 0x0e00 == 0x0c00 => (self.r[13], 0),
            0xc => (low(8), 0),
            _ => return None,
        };
        Some(base.wrapping_add(offset))
    }

    fn arm_address(&self, address: u32, opcode: u32) -> Option<u32> {
        let register = |shift: u32| match opcode >> shift & 0xf {
            15 => address.wrapping_add(8),
            number => self.r[number as usize],
        };
        let base = register(16);
        let before = opcode & 1 << 24 != 0;
        let up = opcode & 1 << 23 != 0;
        let offset = match opcode >> 25 & 7 {
            // SWP
            0 if opcode & 0x0fb0_0ff0 == 0x0100_0090 => return Some(base),
            // Halfwords, doublewords and signed values
            0 if opcode & 0x90 == 0x90 && opcode & 0x60 != 0 => {
                if opcode & 1 << 22 != 0 {
                    opcode >> 4 & 0xf0 | opcode & 0xf
                } else {
                    register(0)
                }
            }
            2 => opcode & 0xfff,
            3 if opcode & 0x10 == 0 => self.shift(register(0), opcode >> 5 & 3, opcode >> 7 & 0x1f),
            4 => {
                let len = (opcode & 0xffff).count_ones() * 4;
                return Some(match (before, up) {
                    (false, true) => base,
                    (true, true) => base.wrapping_add(4),
                    (false, false) => base.wrapping_sub(len).wrapping_add(4),
                    (true, false) => base.wrapping_sub(len),
                });
            }
            _ => return None,
        };
        Some(match (before, up) {
            (false, _) => base,
            (true, true) => base.wrapping_add(offset),
            (true, false) => base.wrapping_sub(offset),
        })
    }

    /// Shift by a constant, where 0 has a special meaning.
    fn shift(&self, value: u32, kind: u32, amount: u32) -> u32 {
        match (kind, amount) {
            (0, _) => value << amount,
            (1, 0) => 0,
            (1, _) => value >> amount,
            (2, 0) => (value as i32 >> 31) as u32,
            (2, _) => (value as i32 >> amount) as u32,
            (_, 0) => (self.cpsr & ARM_PSR_C) << 2 | value >> 1,
            _ => value.rotate_right(amount),
        }
    }
}

/// Text about a crash for a console with 32 columns.
#[doc(alias = "guruMeditationDump")]
#[derive(Clone, Copy, Debug)]
pub struct Report<'a> {
    pub context: &'a Context,
    pub kind: Kind,
    /// Address of the instruction
    pub code: u32,
    /// Address that could not be accessed, or 0 if it is not known
    pub address: u32,
}

impl<'a> Report<'a> {
    /// `read_opcode` returns the instruction at an address, whose length depends on the second
    /// parameter: `true` for Thumb.
    pub fn new(
        context: &'a Context,
        flags: u32,
        read_opcode: impl FnOnce(u32, bool) -> u32,
    ) -> Self {
        let (kind, code) = context.cause(flags);
        let address = if kind == Kind::DataAbort {
            let opcode = read_opcode(code, context.is_thumb());
            context.data_address(code, opcode).unwrap_or(0)
        } else {
            code
        };
        Self { context, kind, code, address }
    }
}

impl fmt::Display for Report<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        const HIGH: [&str; 7] = ["r8 ", "r9 ", "r10", "r11", "r12", "sp ", "lr "];
        let &Self { context: Context { r, cpsr, spsr, cp15cr, .. }, kind, code, address } = self;
        writeln!(f, "     Guru Meditation Error!")?;
        let indent = [8, 10, 5][kind as usize];
        writeln!(f, "{:indent$}{kind}\n", "")?;
        writeln!(f, "  pc: {code:08X}  addr: {address:08X}\n")?;
        for (i, name) in HIGH.iter().enumerate() {
            writeln!(f, "  r{i}: {:08X}   {name}: {:08X}", r[i], r[i + 8])?;
        }
        writeln!(f, "  r7: {:08X}  cp15: {cp15cr:08X}", r[7])?;
        write!(f, "cpsr: {cpsr:08X}")?;
        if !matches!(cpsr & ARM_PSR_MODE_MASK, ARM_PSR_MODE_USR | ARM_PSR_MODE_SYS) {
            write!(f, "  spsr: {spsr:08X}")?;
        }
        writeln!(f)
    }
}

#[cfg(test)]
mod tests;
