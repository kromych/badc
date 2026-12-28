//! Encode resolved operands through the instruction table and special forms.

use super::*;
use crate::badc_codegen::x86_64::{simd, table, x87};

/// Emit a VEX prefix. `r`/`x`/`b` are the (non-inverted) high bits of ModRM.reg,
/// SIB.index, and ModRM.rm/base; VEX stores them inverted. `map` is the opcode
/// map (1 = 0F, 2 = 0F38, 3 = 0F3A), `w` the VEX.W bit, `vvvv` the src1
/// register 0..15 (inverted here), `l` the 256-bit bit, `pp` the SSE-prefix
/// selector (0/1/2/3). Uses the 2-byte form (C5) when x, b, and w are clear and
/// the map is 0F; else the 3-byte form (C4).
#[allow(clippy::too_many_arguments)]
pub(in super::super) fn emit_vex(
    code: &mut impl table::Bytes,
    r: bool,
    x: bool,
    b: bool,
    map: u8,
    w: bool,
    vvvv: u8,
    l: u8,
    pp: u8,
) {
    let inv_vvvv = !vvvv & 0x0F;
    if !x && !b && !w && map == 1 {
        code.push(0xC5);
        code.push((u8::from(!r) << 7) | (inv_vvvv << 3) | (l << 2) | pp);
    } else {
        code.push(0xC4);
        code.push((u8::from(!r) << 7) | (u8::from(!x) << 6) | (u8::from(!b) << 5) | map);
        code.push((u8::from(w) << 7) | (inv_vvvv << 3) | (l << 2) | pp);
    }
}

pub(in super::super) fn rex(w: bool, r: bool, x: bool, b: bool) -> u8 {
    let mut v = 0x40;
    if w {
        v |= 0x08;
    }
    if r {
        v |= 0x04;
    }
    if x {
        v |= 0x02;
    }
    if b {
        v |= 0x01;
    }
    v
}

pub(in super::super) fn modrm_reg(reg: u8, rm: u8) -> u8 {
    // Register-direct form (mod = 11).
    0xC0 | ((reg & 7) << 3) | (rm & 7)
}

/// The disp8 field of a memory reference, or `None` when the displacement
/// needs the disp32 form. `n` is the scale the hardware multiplies the field
/// by: 1 everywhere but EVEX, where the tuple type fixes it, so a
/// displacement encodes as disp8 only when it is a multiple of `n` and the
/// quotient fits a signed byte.
pub(in super::super) fn disp8_of(disp: i32, n: i32) -> Option<i8> {
    debug_assert!(n > 0);
    (disp % n == 0)
        .then(|| disp / n)
        .and_then(|q| i8::try_from(q).ok())
}

/// Emit a ModR/M (plus SIB / displacement as the base register and `disp`
/// require) for a `disp(%base)` memory reference with ModRM.reg = `reg`.
/// REX.B for `base >= 8` and any operand-size prefix are emitted by the
/// caller. rbp / r13 (rm=101) have no mod=00 form (that means RIP-relative),
/// so a zero displacement still encodes as disp8=0 there; rsp / r12 (rm=100)
/// take a no-index SIB byte. `n` is the disp8 scale (see [`disp8_of`]).
fn modrm_mem(code: &mut impl table::Bytes, reg: u8, base: u8, disp: i32, n: i32) {
    let rm = base & 7;
    let d8 = disp8_of(disp, n);
    let mod_: u8 = if disp == 0 && rm != 5 {
        0
    } else if d8.is_some() {
        1
    } else {
        2
    };
    code.push((mod_ << 6) | ((reg & 7) << 3) | rm);
    if rm == 4 {
        code.push(0x24);
    }
    match mod_ {
        1 => code.push(d8.unwrap_or_default() as u8),
        2 => code.extend_from_slice(&disp.to_le_bytes()),
        _ => {}
    }
}

/// The r/m addressing of a memory operand for the arms below: `disp(%base)`,
/// the scaled-index forms, the RIP-relative one, and the absolute address.
#[derive(Clone, Copy)]
pub(in super::super) struct MemRm {
    /// Base register, or `None` for a RIP-relative, absolute, or base-less
    /// scaled-index reference.
    base: Option<u8>,
    /// Scaled index register and its scale.
    index: Option<(u8, u8)>,
    disp: i32,
    /// A reference with no base and no index is RIP-relative when set and an
    /// absolute address otherwise.
    riprel: bool,
}

impl MemRm {
    pub(in super::super) fn of(c: &Concrete) -> Option<MemRm> {
        match *c {
            Concrete::Mem {
                base,
                index,
                scale,
                disp,
                ..
            } => Some(MemRm {
                base: Some(base),
                index: index.map(|i| (i, scale)),
                disp,
                riprel: false,
            }),
            Concrete::IndexMem {
                index, scale, disp, ..
            } => Some(MemRm {
                base: None,
                index: Some((index, scale)),
                disp,
                riprel: false,
            }),
            Concrete::RipRel { disp, .. } => Some(MemRm {
                base: None,
                index: None,
                disp,
                riprel: true,
            }),
            Concrete::AbsMem { disp, .. } => Some(MemRm {
                base: None,
                index: None,
                disp,
                riprel: false,
            }),
            _ => None,
        }
    }

    /// REX.B, set by a high base register. A base-less reference names none.
    pub(in super::super) fn rex_b(self) -> bool {
        self.base.is_some_and(|b| b >= 8)
    }

    /// The addressing of a VSIB operand whose index is one of the `count`
    /// registers from `bank`.
    pub(in super::super) fn vsib(c: &Concrete, bank: u8, count: u8) -> Option<MemRm> {
        match *c {
            Concrete::Vsib {
                base,
                index,
                scale,
                disp,
            } if (bank..bank + count).contains(&index) => Some(MemRm {
                base: Some(base),
                index: Some((index - bank, scale)),
                disp,
                riprel: false,
            }),
            _ => None,
        }
    }

    /// REX.X, set by bit 3 of the index register.
    pub(in super::super) fn rex_x(self) -> bool {
        self.index.is_some_and(|(i, _)| i & 8 != 0)
    }

    /// Bit 4 of a VSIB index register, which EVEX.V' carries.
    pub(in super::super) fn index_hi(self) -> bool {
        self.index.is_some_and(|(i, _)| i & 16 != 0)
    }

    /// Emit the ModR/M (plus SIB / displacement) with ModRM.reg = `reg` at
    /// address size `addr`, routing a 16-bit address through the fixed
    /// base / index pairs. RIP-relative is mod=00, r/m=101 with a disp32; an
    /// absolute address is mod=00, r/m=110 with a disp16 at the 16-bit
    /// address size and mod=00, r/m=101 with a disp32 outside long mode,
    /// where that encoding is not RIP-relative.
    pub(in super::super) fn emit(
        self,
        code: &mut impl table::Bytes,
        mode: table::Mode,
        addr: u8,
        reg: u8,
    ) -> Result<(), String> {
        if addr == 2 {
            if self.riprel {
                return Err(String::from(
                    "inline asm: RIP-relative addressing exists only in 64-bit mode",
                ));
            }
            let (bytes, n) = table::modrm_mem16(reg, self.base, self.index, self.disp)?;
            code.extend_from_slice(&bytes[..n]);
        } else if (self.base, self.index, self.riprel) == (None, None, false)
            && mode != table::Mode::Bits64
        {
            code.push(((reg & 7) << 3) | 5);
            code.extend_from_slice(&self.disp.to_le_bytes());
        } else {
            self.emit_scaled(code, reg, 1);
        }
        Ok(())
    }

    /// As [`MemRm::emit`], with `n` the EVEX disp8 scale (see [`disp8_of`]).
    /// RIP-relative and the long-mode absolute form (mod=00, r/m=100, SIB
    /// base=101 index=100) take a disp32 whatever the tuple type, so `n` does
    /// not reach them.
    pub(in super::super) fn emit_scaled(self, code: &mut impl table::Bytes, reg: u8, n: i32) {
        match (self.base, self.index) {
            (Some(base), None) => modrm_mem(code, reg, base, self.disp, n),
            (base, Some((index, scale))) => modrm_sib(code, reg, base, index, scale, self.disp, n),
            (None, None) => {
                if self.riprel {
                    code.push(((reg & 7) << 3) | 5);
                } else {
                    code.push(((reg & 7) << 3) | 4);
                    code.push(0x25);
                }
                code.extend_from_slice(&self.disp.to_le_bytes());
            }
        }
    }
}

/// Emit the ModR/M + SIB + displacement of a scaled-index reference. A
/// base-less one is mod=00 with SIB.base=101 and a disp32 (the absolute
/// `disp(,%index,scale)` form); rbp / r13 as a base has no zero-displacement
/// encoding, so it takes a disp8 of zero. `n` is the disp8 scale (see
/// [`disp8_of`]).
fn modrm_sib(
    code: &mut impl table::Bytes,
    reg: u8,
    base: Option<u8>,
    index: u8,
    scale: u8,
    disp: i32,
    n: i32,
) {
    let log_scale = match scale {
        1 => 0u8,
        2 => 1,
        4 => 2,
        _ => 3,
    };
    let d8 = disp8_of(disp, n);
    let mod_: u8 = match base {
        None => 0,
        Some(b) if disp == 0 && (b & 7) != 5 => 0,
        Some(_) if d8.is_some() => 1,
        Some(_) => 2,
    };
    code.push((mod_ << 6) | ((reg & 7) << 3) | 4);
    code.push((log_scale << 6) | ((index & 7) << 3) | base.map_or(5, |b| b & 7));
    match mod_ {
        1 => code.push(d8.unwrap_or_default() as u8),
        _ if base.is_none() || mod_ == 2 => code.extend_from_slice(&disp.to_le_bytes()),
        _ => {}
    }
}

/// The table encoder's name for a mnemonic that keeps a bespoke parse but
/// encodes through the catalog, or a catalog-passthrough mnemonic's own.
pub(crate) fn table_name(mnemonic: Mnemonic) -> Option<&'static str> {
    use Mnemonic as M;
    Some(match mnemonic {
        M::Table(name) => name,
        M::Add => "add",
        M::Sub => "sub",
        M::And => "and",
        M::Or => "or",
        M::Xor => "xor",
        M::Mov => "mov",
        M::Shl => "shl",
        M::Shr => "shr",
        M::Sar => "sar",
        M::Bswap => "bswap",
        M::Xadd => "xadd",
        M::Cmpxchg => "cmpxchg",
        M::Inc => "inc",
        M::Dec => "dec",
        M::Rdtsc => "rdtsc",
        M::Rdtscp => "rdtscp",
        M::Cpuid => "cpuid",
        M::Xgetbv => "xgetbv",
        M::Nop => "nop",
        M::Cli => "cli",
        M::Sti => "sti",
        M::Invd => "invd",
        M::Wbinvd => "wbinvd",
        M::Rdmsr => "rdmsr",
        M::Wrmsr => "wrmsr",
        M::Rdpmc => "rdpmc",
        M::Monitor => "monitor",
        M::Mwait => "mwait",
        M::Hlt => "hlt",
        M::Pause => "pause",
        M::Int => "int",
        _ => return None,
    })
}

/// Map a template instruction to the table encoder's mnemonic name and its
/// operands in Intel (`dst, src`) order, or `None` when this mnemonic keeps its
/// bespoke encoding below. Template operands are AT&T (`src, dst`), so a
/// two-operand form is transposed; a shift's count operand moves after the
/// destination, and an omitted count becomes the implicit `1`. Instructions
/// naming a control / debug / segment / MMX register (marked `reg >= 16`) stay
/// on the bespoke path.
pub(crate) fn to_table(
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Option<(&'static str, Option<u8>, Vec<table::Opnd>)> {
    use Mnemonic as M;
    use table::Opnd;
    // A catalog-passthrough mnemonic carries its own name; arrange the AT&T
    // operands into the table's Intel order by arity and route straight through.
    if let M::Table(name) = mnemonic {
        return to_table_generic(name, suffix, ops);
    }
    // `int $3` encodes as the one-byte breakpoint `int3`.
    if let (M::Int, [Concrete::Imm(3)]) = (mnemonic, ops) {
        return Some(("int3", None, Vec::new()));
    }
    let name = table_name(mnemonic)?;
    if ops
        .iter()
        .any(|o| matches!(o, Concrete::Reg { reg, .. } if *reg >= MMX_BASE))
    {
        return None;
    }
    let cvt = table_opnd;
    let tops: Vec<Opnd> = match mnemonic {
        M::Rdtsc
        | M::Rdtscp
        | M::Cpuid
        | M::Xgetbv
        | M::Cli
        | M::Sti
        | M::Invd
        | M::Wbinvd
        | M::Rdmsr
        | M::Wrmsr
        | M::Rdpmc
        | M::Monitor
        | M::Mwait
        | M::Hlt
        | M::Pause => Vec::new(),
        // An operand selects the multi-byte NOP, 0F 1F /0.
        M::Nop => match ops {
            [] => Vec::new(),
            [rm] => alloc::vec![cvt(rm)?],
            _ => return None,
        },
        M::Bswap | M::Inc | M::Dec | M::Int => match ops {
            [rm] => alloc::vec![cvt(rm)?],
            _ => return None,
        },
        M::Shl | M::Shr | M::Sar => match ops {
            [dst] => alloc::vec![cvt(dst)?, Opnd::Imm(1)],
            [count, dst] => {
                let c = match *count {
                    Concrete::Imm(v) => Opnd::Imm(v),
                    // The shift count is CL regardless of the register's name.
                    Concrete::Reg { reg: 1, .. } => Opnd::Reg { num: 1, width: 1 },
                    _ => return None,
                };
                alloc::vec![cvt(dst)?, c]
            }
            _ => return None,
        },
        // ALU / mov / xadd / cmpxchg: AT&T `op src, dst` -> Intel `op dst, src`.
        _ => match ops {
            [src, dst] => alloc::vec![cvt(dst)?, cvt(src)?],
            _ => return None,
        },
    };
    Some((name, suffix.map(|s| s.bytes()), tops))
}

/// Arrange the operands of a catalog-passthrough mnemonic
/// ([`Mnemonic::Table`]) into the table's Intel order, by arity: no operands
/// stay empty, a unary form passes its operand, a two-operand form transposes
/// AT&T `src, dst` to `dst, src`, and a shift / rotate takes its count (CL or an
/// immediate) after the destination with an omitted count meaning `1`. Operands
/// naming a register with no catalog form (MMX / control / debug / segment,
/// `reg >= MMX_BASE`) return `None`.
fn to_table_generic(
    name: &'static str,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Option<(&'static str, Option<u8>, Vec<table::Opnd>)> {
    use table::Opnd;
    if ops
        .iter()
        .any(|o| matches!(o, Concrete::Reg { reg, .. } if *reg >= MMX_BASE))
    {
        return None;
    }
    let shift_like = matches!(
        name,
        "shl" | "shr" | "sar" | "sal" | "rol" | "ror" | "rcl" | "rcr"
    );
    let tops = match ops {
        [] => Vec::new(),
        [rm] if shift_like => alloc::vec![table_opnd(rm)?, Opnd::Imm(1)],
        [rm] => alloc::vec![table_opnd(rm)?],
        [count, dst] if shift_like => {
            let c = match *count {
                Concrete::Imm(v) => Opnd::Imm(v),
                // The shift / rotate count is CL regardless of the register's name.
                Concrete::Reg { reg: 1, .. } => Opnd::Reg { num: 1, width: 1 },
                _ => return None,
            };
            alloc::vec![table_opnd(dst)?, c]
        }
        // `imul $imm, %reg` is the three-operand form with the destination
        // repeated as the source; only the two-operand spelling reaches here,
        // since the catalog has no immediate row of arity two.
        [Concrete::Imm(v), dst] if name == "imul" => {
            alloc::vec![table_opnd(dst)?, table_opnd(dst)?, Opnd::Imm(*v)]
        }
        // AT&T syntax keeps a pair of immediates (`enter`) and `bound`'s
        // operands in Intel order.
        [a @ Concrete::Imm(_), b @ Concrete::Imm(_)] => alloc::vec![table_opnd(a)?, table_opnd(b)?],
        [a, b] if name == "bound" => alloc::vec![table_opnd(a)?, table_opnd(b)?],
        [src, dst] => alloc::vec![table_opnd(dst)?, table_opnd(src)?],
        [src, rm, dst] => alloc::vec![table_opnd(dst)?, table_opnd(rm)?, table_opnd(src)?],
        _ => return None,
    };
    Some((name, suffix.map(|s| s.bytes()), tops))
}

/// Convert a resolved operand to the table encoder's operand form; `None` for
/// the moffs address, which no catalog form takes.
fn table_opnd(c: &Concrete) -> Option<table::Opnd> {
    use table::Opnd;
    Some(match *c {
        Concrete::Reg { reg, size } => Opnd::Reg {
            num: reg,
            width: size.bytes(),
        },
        Concrete::HighReg(n) => Opnd::HighByteReg(n),
        Concrete::Mem {
            base,
            index,
            scale,
            disp,
            size,
        } => Opnd::Mem {
            base,
            index,
            scale,
            disp,
            width: size.bytes(),
        },
        Concrete::AbsMem { disp, size } => Opnd::AbsMem {
            disp,
            width: size.bytes(),
        },
        Concrete::IndexMem {
            index,
            scale,
            disp,
            size,
        } => Opnd::IndexMem {
            index,
            scale,
            disp,
            width: size.bytes(),
        },
        Concrete::RipRel { disp, size } => Opnd::RipRel {
            disp,
            width: size.bytes(),
        },
        Concrete::Imm(v) => Opnd::Imm(v),
        Concrete::Moffs { .. } | Concrete::Vsib { .. } => return None,
    })
}

/// Bytes an encoding places after its immediate field. x86 puts the immediate
/// last, save for the direct far branch, whose 16-bit selector trails the
/// offset. The emitter needs it to settle a symbol immediate's field width by
/// re-encoding.
pub(crate) fn imm_field_tail(mnemonic: Mnemonic) -> usize {
    match mnemonic {
        Mnemonic::FarBranch { .. } => 2,
        _ => 0,
    }
}

/// The segment override an instruction carries, from those written on its
/// operands. A string operation's `rDI` operand is in the ES segment, which
/// no prefix overrides (SDM, MOVS / CMPS / STOS / SCAS / INS): `%es:` on it
/// emits nothing and another segment is an error, while its other operand's
/// override is the prefix. The memory operands of a string operation share
/// one address size.
pub(super) fn instruction_segment(
    mnemonic: Mnemonic,
    operands: &[AsmOpnd],
    segs: &[(usize, u8)],
) -> Result<Option<u8>, String> {
    let Mnemonic::StringOp { opcode, .. } = mnemonic else {
        return match segs {
            [] => Ok(None),
            [(_, s), rest @ ..] if rest.iter().all(|(_, r)| r == s) => Ok(Some(*s)),
            _ => Err(String::from("inline asm: conflicting segment overrides")),
        };
    };
    let es_operand = match opcode & !1 {
        0xA4 | 0xAA | 0x6C => operands.len().checked_sub(1),
        0xA6 | 0xAE => Some(0),
        _ => None,
    };
    let mut seg = None;
    for &(at, byte) in segs {
        if Some(at) == es_operand {
            if byte != 0x26 {
                return Err(String::from(
                    "inline asm: a string operation's `rDI` operand is in the ES segment, \
                     which no prefix overrides",
                ));
            }
        } else if seg.replace(byte).is_some_and(|s| s != byte) {
            return Err(String::from("inline asm: conflicting segment overrides"));
        }
    }
    let sizes = operands.iter().filter_map(|o| match *o {
        AsmOpnd::Mem {
            base: AsmMemBase::Reg { size, .. },
            ..
        } => Some(size),
        _ => None,
    });
    let mut sizes = sizes.collect::<Vec<_>>();
    sizes.dedup();
    if sizes.len() > 1 {
        return Err(String::from(
            "inline asm: a string operation's operands differ in address size",
        ));
    }
    Ok(seg)
}

/// Address size of an instruction's memory operand in bytes: the width of the
/// base or index register it names, or the mode default when the operand names
/// no register or the register comes from a template operand (always 64-bit).
/// `encode_in` emits the `67` prefix when this differs from the mode default.
pub fn addr_size(insn: &AsmInsn, mode: table::Mode) -> u8 {
    let of = |b: AsmMemBase| match b {
        AsmMemBase::Reg { size, .. } => Some(size.bytes()),
        AsmMemBase::Ref { is_long: true, .. } => Some(4),
        AsmMemBase::Ref { .. } | AsmMemBase::VectorRef { .. } => None,
    };
    insn.operands
        .iter()
        .find_map(|o| match *o {
            AsmOpnd::Mem { base, index, .. } | AsmOpnd::SymMem { base, index, .. } => {
                of(base).or_else(|| index.and_then(of))
            }
            AsmOpnd::IndexMem { index, .. } => of(index),
            AsmOpnd::Vsib { base, .. } => of(base),
            _ => None,
        })
        .unwrap_or_else(|| mode.addrsize())
}

/// Encode one resolved instruction into `code` in 64-bit mode. Operands are in
/// AT&T order; `addr` is the address size in bytes the memory operand was
/// written at, from [`addr_size`]. Returns an error for an unsupported
/// mnemonic / operand form.
pub fn encode(
    code: &mut Vec<u8>,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Result<(), String> {
    encode_in(code, table::Mode::Bits64, addr, mnemonic, suffix, ops)
}

/// A literal absolute address as `mnemonic` addresses it in `mode`. Long mode
/// takes the 64-bit moffs operand for `movabs` and for an address a
/// sign-extended disp32 cannot hold, as GNU as selects; elsewhere the address
/// is a ModRM displacement, outside long mode the address truncated to 32 bits.
pub(crate) fn abs_operand(
    mode: table::Mode,
    mnemonic: Mnemonic,
    disp: i64,
    size: AsmRegSize,
) -> Result<Concrete, String> {
    if mode == table::Mode::Bits64 {
        return Ok(match i32::try_from(disp) {
            Ok(disp) if mnemonic != Mnemonic::Table("movabs") => Concrete::AbsMem { disp, size },
            _ => Concrete::Moffs { addr: disp, size },
        });
    }
    let field = u32::try_from(disp).or_else(|_| i32::try_from(disp).map(|v| v as u32));
    match field {
        Ok(v) => Ok(Concrete::AbsMem {
            disp: v as i32,
            size,
        }),
        Err(_) => Err(format!(
            "inline asm: absolute address {disp:#x} is wider than 32 bits"
        )),
    }
}

/// `mov` between the accumulator and an absolute address: the `A0`..`A3`
/// moffs forms. Outside long mode they are one byte shorter than the ModRM
/// forms and are taken for a plain `mov`; in long mode the address is 64 bits
/// and [`abs_operand`] has already chosen them. Returns whether the
/// instruction was encoded.
fn mov_moffs(
    code: &mut Vec<u8>,
    mode: table::Mode,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> bool {
    let long = mode == table::Mode::Bits64;
    if !matches!(mnemonic, Mnemonic::Mov | Mnemonic::Table("movabs")) {
        return false;
    }
    let acc = |c: &Concrete| match *c {
        Concrete::Reg { reg: 0, size } => Some(size),
        _ => None,
    };
    let abs = |c: &Concrete| match *c {
        Concrete::AbsMem { disp, size } if !long => Some((i64::from(disp as u32), size)),
        Concrete::Moffs { addr, size } if long => Some((addr, size)),
        _ => None,
    };
    let (store, (disp, msize), rsize) = match ops {
        [src, dst] => match (acc(src), abs(dst), abs(src), acc(dst)) {
            (Some(r), Some(m), ..) => (true, m, r),
            (_, _, Some(m), Some(r)) => (false, m, r),
            _ => return false,
        },
        _ => return false,
    };
    // The accumulator and the memory operand must agree on the width; a
    // quadword needs REX.W, which only long mode has.
    if msize != rsize || suffix.is_some_and(|s| s != rsize) || (rsize == AsmRegSize::Quad && !long)
    {
        return false;
    }
    let byte = rsize == AsmRegSize::Byte;
    if !byte && (rsize == AsmRegSize::Word) != (mode == table::Mode::Bits16) {
        code.push(0x66);
    }
    if addr != mode.addrsize() {
        code.push(0x67);
    }
    if rsize == AsmRegSize::Quad {
        code.push(0x48);
    }
    code.push(match (byte, store) {
        (true, false) => 0xA0,
        (false, false) => 0xA1,
        (true, true) => 0xA2,
        (false, true) => 0xA3,
    });
    code.extend_from_slice(&disp.to_le_bytes()[..addr as usize]);
    true
}

/// Encode one resolved instruction in `mode`. `addr` is the address size in
/// bytes the instruction's memory operand was written at.
pub(crate) fn encode_in(
    code: &mut Vec<u8>,
    mode: table::Mode,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Result<(), String> {
    if mov_moffs(code, mode, addr, mnemonic, suffix, ops) {
        return Ok(());
    }
    if ops.iter().any(|o| matches!(o, Concrete::Moffs { .. })) {
        return Err(String::from(
            "inline asm: a 64-bit absolute address is an operand only of `mov` and `movabs` \
             with the accumulator",
        ));
    }
    // An AT&T extending move: the spelled source width lands on the r/m
    // operand (AT&T first), then the catalog encodes the Intel form.
    if let Mnemonic::ExtMov { name, src } = mnemonic {
        let mut ops = ops.to_vec();
        if let Some(o) = ops.first_mut() {
            match o {
                Concrete::Reg { size, .. }
                | Concrete::Mem { size, .. }
                | Concrete::AbsMem { size, .. }
                | Concrete::IndexMem { size, .. }
                | Concrete::RipRel { size, .. } => *size = src,
                Concrete::HighReg(_)
                | Concrete::Imm(_)
                | Concrete::Moffs { .. }
                | Concrete::Vsib { .. } => {}
            }
        }
        return encode_in(code, mode, addr, Mnemonic::Table(name), suffix, &ops);
    }
    // AT&T `crc32<w> src, acc`: the suffix is the source's width, which the
    // catalog reads off the r/m operand; a register source names its own.
    if let Mnemonic::Crc32 = mnemonic {
        let mut ops = ops.to_vec();
        if let (Some(s), Some(src)) = (suffix, ops.first_mut()) {
            match src {
                Concrete::Reg { size, .. } if *size != s => {
                    return Err(String::from(
                        "inline asm: `crc32` size suffix disagrees with its source register",
                    ));
                }
                Concrete::Mem { size, .. }
                | Concrete::AbsMem { size, .. }
                | Concrete::IndexMem { size, .. }
                | Concrete::RipRel { size, .. } => *size = s,
                _ => {}
            }
        }
        return encode_in(code, mode, addr, Mnemonic::Table("crc32"), None, &ops);
    }
    // Mnemonics the table encoder covers route through it; the operands are
    // resolved to Intel order first.
    if let Some((name, width, tops)) = to_table(mnemonic, suffix, ops) {
        // The inline-asm path holds the mnemonic as text (a parsed token); map
        // it to the catalog enum at this one boundary.
        let mnem = table::Mnem::from_name(name)
            .ok_or_else(|| format!("inline asm: unknown catalog mnemonic `{name}`"))?;
        code.extend_from_slice(&table::encode_in(mode, addr, mnem, width, &tops)?);
        return Ok(());
    }
    let at = code.len();
    encode_bespoke(code, mode, addr, mnemonic, suffix, ops)?;
    // Outside long mode a REX byte is an `inc` / `dec` opcode, not a prefix, so
    // a bespoke form that emitted one has no encoding in this mode. Skipping
    // the legacy prefixes locates the byte the decoder would read as REX.
    if mode != table::Mode::Bits64 {
        let opcode = code[at..]
            .iter()
            .find(|b| {
                !matches!(
                    b,
                    0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3 | 0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65
                )
            })
            .copied();
        if opcode.is_some_and(|b| (0x40..0x50).contains(&b)) {
            code.truncate(at);
            return Err(String::from(
                "inline asm: this form needs a REX prefix, which 16- and 32-bit modes have not",
            ));
        }
    }
    Ok(())
}

/// Encode x87 `op` at `width` on `ops`, in AT&T order.
pub(crate) fn encode_x87(
    code: &mut Vec<u8>,
    mode: table::Mode,
    addr: u8,
    op: &x87::X87,
    width: Option<u8>,
    ops: &[Concrete],
) -> Result<(), String> {
    use x87::{Encoding, Operand};
    let mut operands = Vec::with_capacity(ops.len());
    for o in ops {
        operands.push(match *o {
            Concrete::Reg { reg, .. } if (ST_BASE..ST_BASE + 8).contains(&reg) => {
                Operand::St(reg - ST_BASE)
            }
            Concrete::Reg {
                reg: 0,
                size: AsmRegSize::Word,
            } => Operand::Ax,
            _ if MemRm::of(o).is_some() => Operand::Memory,
            _ => {
                return Err(format!(
                    "inline asm: `{}` does not take these operands",
                    op.name
                ));
            }
        });
    }
    match x87::encode(op, width, &operands)? {
        Encoding::Bytes(bytes) => code.extend_from_slice(&bytes),
        Encoding::Memory(opcode, reg) => {
            let mr = ops.iter().find_map(MemRm::of).expect("a memory operand");
            // A `wait` ahead of the opcode is an instruction of its
            // own; REX belongs to the opcode.
            let (wait, opcode) = opcode.split_at(opcode.len() - 1);
            code.extend_from_slice(wait);
            if mr.rex_x() || mr.rex_b() {
                code.push(rex(false, false, mr.rex_x(), mr.rex_b()));
            }
            code.push(opcode[0]);
            mr.emit(code, mode, addr, reg)?;
        }
    }
    Ok(())
}

/// The forms the catalog does not carry: the double-precision shifts, the
/// port I/O and privileged prefix forms, the MMX and control / debug / segment
/// register moves, and the interrupt / stack ops.
fn encode_bespoke(
    code: &mut Vec<u8>,
    mode: table::Mode,
    addr: u8,
    mnemonic: Mnemonic,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
) -> Result<(), String> {
    // Address-size prefix: `67` selects the non-default address size, ahead
    // of any operand-size prefix an arm emits. A form with no memory operand
    // addresses nothing and takes none. Long mode addresses at 64 or 32 bits,
    // the other modes at 32 or 16.
    let ok_addr: [u8; 2] = if mode == table::Mode::Bits64 {
        [8, 4]
    } else {
        [4, 2]
    };
    let addresses = ops.iter().any(|o| {
        matches!(
            o,
            Concrete::Mem { .. } | Concrete::AbsMem { .. } | Concrete::IndexMem { .. }
        )
    });
    if addresses && !ok_addr.contains(&addr) {
        return Err(format!(
            "inline asm: address size {addr} is not encodable in this mode"
        ));
    }
    if addresses && addr != mode.addrsize() {
        code.push(0x67);
    }
    match mnemonic {
        // Raw bytes carry their payload on the `AsmInsn`, not in `ops`; the
        // caller emits them directly and never routes them here.
        Mnemonic::RawBytes => Err(String::from(
            "inline asm: raw bytes not routed through encode",
        )),
        Mnemonic::Prefix(_) | Mnemonic::WidthPrefix(..) => {
            // The instruction it applies to is the next entry, so the prefix
            // byte precedes any operand-size prefix that instruction emits.
            code.extend(mnemonic.prefix_byte(mode)?);
            Ok(())
        }
        // `encode_in` routes it to the catalog.
        Mnemonic::Crc32 => Err(String::from(
            "inline asm: `crc32` not routed through the catalog",
        )),
        Mnemonic::X87 { op, width } => encode_x87(code, mode, addr, op, width, ops),
        Mnemonic::StringOp { opcode, opw, quad } => {
            // The size letter fixes the operand width; unsuffixed, the
            // accumulator operand does, else `l`.
            let (opcode, opw) = match opw {
                0 => {
                    // `ins` / `outs` name the port `(%dx)`, which is no width.
                    let port = matches!(opcode, 0x6C | 0x6E);
                    let w = (ops.iter())
                        .find_map(|o| match *o {
                            Concrete::Reg { reg, size } if reg < 16 && !port => Some(size.bytes()),
                            _ => None,
                        })
                        .unwrap_or(4);
                    if w == 8 && !quad {
                        return Err(String::from(
                            "inline asm: this string operation has no 64-bit form",
                        ));
                    }
                    (if w == 1 { opcode } else { opcode + 1 }, w)
                }
                w => (opcode, w),
            };
            // The prefix selects the width when it is not the mode default.
            if opw == 2 || opw == 4 {
                if opw != mode.opsize() {
                    code.push(0x66);
                }
            } else if opw == 8 {
                code.push(rex(true, false, false, false));
            }
            code.push(opcode);
            Ok(())
        }
        Mnemonic::FarBranch { ext, far, opw } => {
            let w = opw.unwrap_or(mode.opsize());
            // `$seg, $off`: AT&T writes the selector first, the encoding puts
            // the offset first. The direct form is invalid in 64-bit mode.
            if let [Concrete::Imm(seg), Concrete::Imm(off)] = *ops {
                if mode == table::Mode::Bits64 {
                    return Err(String::from(
                        "inline asm: the direct far branch has no 64-bit-mode encoding",
                    ));
                }
                if w != 2 && w != 4 {
                    return Err(String::from(
                        "inline asm: a direct far branch takes a 16- or 32-bit offset",
                    ));
                }
                // The offset must fit the field either signed or unsigned; the
                // selector is truncated.
                let bits = u32::from(w) * 8;
                if off >> bits != 0 && off >> bits != -1 {
                    return Err(format!(
                        "inline asm: far branch offset `{off}` does not fit {bits} bits"
                    ));
                }
                if w != mode.opsize() {
                    code.push(0x66);
                }
                code.push(far);
                code.extend_from_slice(&(off as u64).to_le_bytes()[..w as usize]);
                code.extend_from_slice(&(seg as u16).to_le_bytes());
                return Ok(());
            }
            let Some(mr) = ops.first().and_then(MemRm::of) else {
                return Err(String::from(
                    "inline asm: a far branch takes a memory operand or `$seg, $off`",
                ));
            };
            if (w == 2 || w == 4) && w != mode.opsize() {
                code.push(0x66);
            }
            let rex_w = w == 8;
            if rex_w || mr.rex_x() || mr.rex_b() {
                code.push(rex(rex_w, false, mr.rex_x(), mr.rex_b()));
            }
            code.push(0xFF);
            mr.emit(code, mode, addr, ext)?;
            Ok(())
        }
        Mnemonic::AddrReg { pp, opcode, ext } => {
            let [op] = ops else {
                return Err(String::from(
                    "inline asm: this instruction takes one register operand",
                ));
            };
            let (reg, size) = as_reg(*op)?;
            // Long mode addresses at 64 or 32 bits, the other modes at 32 or
            // 16; the 0x67 prefix precedes the mandatory one.
            let width = size.bytes();
            let other = if mode == table::Mode::Bits32 { 2 } else { 4 };
            if reg >= MMX_BASE || (width != mode.addrsize() && width != other) {
                return Err(format!(
                    "inline asm: {}-bit addressing is unavailable for this instruction",
                    u32::from(width) * 8
                ));
            }
            if width != mode.addrsize() {
                code.push(0x67);
            }
            code.push(pp);
            if reg >= 8 {
                code.push(rex(false, false, false, true));
            }
            code.extend_from_slice(opcode);
            code.push(modrm_reg(ext, reg));
            Ok(())
        }
        Mnemonic::SizedNullary { opcode, opw, stack } => {
            let dflt = if stack {
                mode.stack_opsize()
            } else {
                mode.opsize()
            };
            // Long mode has no `pusha` / `popa` and no 32-bit flag push or
            // pop (Intel SDM PUSHA, PUSHF, POPF).
            if mode == table::Mode::Bits64
                && (matches!(opcode, 0x60 | 0x61) || stack && opw == Some(4))
            {
                return Err(String::from(
                    "inline asm: this form has no encoding in 64-bit mode",
                ));
            }
            // `lret $imm` is the far return's CA iw form; the other members
            // take no operands.
            let imm = match (opcode, ops) {
                (_, []) => None,
                (0xCB, [Concrete::Imm(v)]) => Some(*v),
                (0xCB, _) => {
                    return Err(String::from(
                        "inline asm: `lret` takes an immediate or no operand",
                    ));
                }
                _ => {
                    return Err(String::from("inline asm: this mnemonic takes no operands"));
                }
            };
            match opw.unwrap_or(dflt) {
                w if w == dflt => {}
                8 => code.push(rex(true, false, false, false)),
                _ => code.push(0x66),
            }
            match imm {
                None => code.push(opcode),
                Some(v) => {
                    if !(-0x8000..=0xffff).contains(&v) {
                        return Err(format!(
                            "inline asm: far return immediate `{v}` does not fit 16 bits"
                        ));
                    }
                    code.push(0xCA);
                    code.extend_from_slice(&(v as u16).to_le_bytes());
                }
            }
            Ok(())
        }
        Mnemonic::Avx512 { name, decor, width } => {
            let intel: Vec<Concrete> = ops.iter().rev().copied().collect();
            let width = width.or(suffix.map(|s| s.bytes()));
            simd::encode_evex(code, mode, name, &intel, decor, width)
        }
        // AT&T lists the operands in the reverse of the catalog's Intel order.
        Mnemonic::Simd(m) => {
            let intel: Vec<Concrete> = ops.iter().rev().copied().collect();
            simd::encode(code, mode, addr, m, &intel, suffix.map(|s| s.bytes()))
        }
        Mnemonic::In | Mnemonic::Out => {
            // AT&T `in port, acc` / `out acc, port`. `(%dx)` is the `%dx` port,
            // and the suffix gives the accumulator when it is not written; the
            // catalog refuses any other register.
            use table::Opnd;
            let is_in = matches!(mnemonic, Mnemonic::In);
            let (port, acc) = match ops {
                [port] => (Some(port), None),
                [port, acc] if is_in => (Some(port), Some(acc)),
                [acc, port] => (Some(port), Some(acc)),
                _ => (None, None),
            };
            let port = match port {
                Some(&Concrete::Mem {
                    base: 2,
                    index: None,
                    disp: 0,
                    ..
                }) => Opnd::Reg { num: 2, width: 2 },
                // The immediate port is a byte (Intel SDM, IN / OUT `imm8`).
                Some(&Concrete::Imm(v)) if !(0..=0xFF).contains(&v) => {
                    return Err(format!("inline asm: I/O port {v:#x} is not a byte"));
                }
                Some(p) => table_opnd(p)
                    .ok_or_else(|| String::from("inline asm: the port is not a byte or %dx"))?,
                None => return Err(String::from("inline asm: port I/O needs a port")),
            };
            let acc = match (acc, suffix) {
                (Some(&Concrete::Reg { size, .. }), Some(s)) if size != s => {
                    return Err(String::from(
                        "inline asm: the size suffix disagrees with the accumulator",
                    ));
                }
                (Some(a), _) => table_opnd(a)
                    .ok_or_else(|| String::from("inline asm: port I/O needs an accumulator"))?,
                (None, Some(s)) => Opnd::Reg {
                    num: 0,
                    width: s.bytes(),
                },
                (None, None) => {
                    return Err(String::from(
                        "inline asm: port I/O needs an accumulator or a suffix",
                    ));
                }
            };
            let (m, tops) = if is_in {
                (table::Mnem::In, [acc, port])
            } else {
                (table::Mnem::Out, [port, acc])
            };
            let width = suffix.map(|s| s.bytes());
            code.extend_from_slice(&table::encode_in(mode, addr, m, width, &tops)?);
            Ok(())
        }
        // Only control / debug / segment register moves reach here; the general
        // register / memory / immediate moves route through the table encoder.
        //   read  cr/dr -> gpr, seg -> r/m16 : 0F 20 / 0F 21 / 8C
        //   write gpr -> cr/dr, r/m16 -> seg : 0F 22 / 0F 23 / 8E
        Mnemonic::Mov => {
            let [src, dst] = two(ops)?;
            // `movq` with an xmm or MMX operand is the catalog's quadword move.
            let vector = |c: &Concrete| {
                matches!(*c, Concrete::Reg { reg, .. }
                    if (MMX_BASE..MMX_BASE + 8).contains(&reg) || (XMM_BASE..XMM_BASE + 16).contains(&reg))
            };
            if vector(&src) || vector(&dst) {
                let movq = simd::SMnem::Movq;
                return simd::encode(code, mode, addr, movq, &[dst, src], None);
            }
            {
                let class = |c: &Concrete| -> Option<(u8, u8)> {
                    let Concrete::Reg { reg, .. } = c else {
                        return None;
                    };
                    if (CR_BASE..CR_BASE + 16).contains(reg) {
                        Some((reg - CR_BASE, b'c'))
                    } else if (DR_BASE..DR_BASE + 8).contains(reg) {
                        Some((reg - DR_BASE, b'd'))
                    } else if (SEG_BASE..SEG_BASE + 6).contains(reg) {
                        Some((reg - SEG_BASE, b's'))
                    } else {
                        None
                    }
                };
                let special = match (class(&src), class(&dst)) {
                    (Some(s), None) => Some((s.0, s.1, true)),
                    (None, Some(d)) => Some((d.0, d.1, false)),
                    (Some(_), Some(_)) => {
                        return Err(String::from(
                            "inline asm: mov between two special registers",
                        ));
                    }
                    (None, None) => None,
                };
                if let Some((spec_idx, kind, spec_is_src)) = special {
                    let other = if spec_is_src { dst } else { src };
                    special_move_operand(kind, mode, &other, suffix)?;
                    if kind == b's' {
                        // The segment moves take a memory r/m, whose width the
                        // opcode fixes at 16 bits: no operand-size prefix, and
                        // a REX only where the address registers need one.
                        if let Some(mr) = MemRm::of(&other) {
                            if mr.rex_x() || mr.rex_b() {
                                code.push(rex(false, false, mr.rex_x(), mr.rex_b()));
                            }
                            code.push(if spec_is_src { 0x8C } else { 0x8E });
                            mr.emit(code, mode, addr, spec_idx)?;
                            return Ok(());
                        }
                    }
                    let (gp, gp_size) = as_reg(other)?;
                    if gp >= MMX_BASE {
                        return Err(String::from(
                            "inline asm: mov special-register GPR expected",
                        ));
                    }
                    if kind == b's' {
                        // 8C stores a selector to r/m, 8E loads one. A 64-bit
                        // register operand takes the SDM's `REX.W + 8C /r` /
                        // `REX.W + 8E /r` row; the 16-bit one takes the
                        // operand-size prefix, which only 8C reads.
                        let wide = matches!(gp_size, AsmRegSize::Quad);
                        if spec_is_src && !wide && gp_size.bytes() != mode.opsize() {
                            code.push(0x66);
                        }
                        if wide || gp >= 8 {
                            code.push(rex(wide, false, false, gp >= 8));
                        }
                        code.push(if spec_is_src { 0x8C } else { 0x8E });
                    } else {
                        // Control / debug moves are inherently 64-bit; REX.W is
                        // unused. REX.R extends the special register (cr8+),
                        // REX.B the GPR.
                        let base: u8 = if kind == b'c' { 0x20 } else { 0x21 };
                        if spec_idx >= 8 || gp >= 8 {
                            code.push(rex(false, spec_idx >= 8, false, gp >= 8));
                        }
                        code.push(0x0F);
                        code.push(if spec_is_src { base } else { base + 2 });
                    }
                    code.push(modrm_reg(spec_idx, gp));
                    return Ok(());
                }
            }
            Err(String::from("inline asm: unsupported mov operands"))
        }
        // The delegated general-purpose / system mnemonics are handled by the
        // table encoder above; reaching here means the catalog has no form
        // matching these operands. A push / pop of a segment register is the
        // one such form with a fixed encoding, so try it before reporting the
        // mnemonic as written.
        Mnemonic::Table(name) => {
            segment_stack_op(code, name, suffix, ops, mode).unwrap_or_else(|| {
                Err(format!(
                    "inline asm: `{name}` has no x86-64 encoding for these operands"
                ))
            })
        }
        _ => Err(format!(
            "inline asm: unsupported instruction `{mnemonic:?}`"
        )),
    }
}

/// The operand a `mov` pairs with a segment, control or debug register. `8C`
/// stores a selector into `r16/r32/r64/m16` and `8E` reads one from `r/m16`,
/// or `r/m64` on the REX.W row; `0F 20`-`0F 23` take one register width per
/// mode -- `r64` in 64-bit mode, `r32` in the other two -- and no memory.
/// Neither family has a byte row. An AT&T size suffix names the operand as
/// written: a register's own width, or the segment rows' 16-bit memory form.
/// Any other operand class is left to the caller's own diagnostics.
fn special_move_operand(
    kind: u8,
    mode: table::Mode,
    other: &Concrete,
    suffix: Option<AsmRegSize>,
) -> Result<(), String> {
    let mem = MemRm::of(other).is_some();
    let spelled = match *other {
        Concrete::Reg { reg, size } if reg < MMX_BASE => size,
        _ if mem => AsmRegSize::Word,
        _ => return Ok(()),
    };
    let rows: &[AsmRegSize] = match (kind, mem) {
        (b's', false) => &[AsmRegSize::Word, AsmRegSize::Long, AsmRegSize::Quad],
        (b's', true) => &[AsmRegSize::Word],
        (_, true) => &[],
        (_, false) if mode == table::Mode::Bits64 => &[AsmRegSize::Quad],
        (_, false) => &[AsmRegSize::Long],
    };
    if !rows.contains(&spelled) {
        return Err(match (kind, rows.first()) {
            (b's', _) => {
                String::from("inline asm: a segment-register `mov` takes no byte register")
            }
            (_, None) => {
                String::from("inline asm: a control / debug register `mov` takes no memory operand")
            }
            (_, Some(row)) => format!(
                "inline asm: a control / debug register `mov` takes a {}-bit register in this mode",
                u32::from(row.bytes()) * 8
            ),
        });
    }
    if suffix.is_some_and(|s| s != spelled) {
        return Err(String::from(
            "inline asm: `mov` size suffix disagrees with the special-register move's other operand",
        ));
    }
    Ok(())
}

/// Push / pop of a segment register (`pushw %fs`, `popw %ds`), the one stack
/// form the table's general-register / memory / immediate push / pop do not
/// carry. Only FS/GS have a 64-bit-mode encoding: 0F A0 / A1 (FS) and 0F A8 /
/// A9 (GS); the ES/CS/SS/DS one-byte forms are invalid in 64-bit mode, so the
/// assembler rejects them and this does too. A `w` mnemonic or size suffix
/// adds the 0x66 operand-size prefix. Returns `None` when the mnemonic is not
/// push / pop or the operand is not an FS/GS register, leaving the caller to
/// report the mnemonic unencodable.
fn segment_stack_op(
    code: &mut Vec<u8>,
    name: &str,
    suffix: Option<AsmRegSize>,
    ops: &[Concrete],
    mode: table::Mode,
) -> Option<Result<(), String>> {
    let is_pop = match name {
        "push" | "pushw" | "pushl" | "pushq" => false,
        "pop" | "popw" | "popl" | "popq" => true,
        _ => return None,
    };
    let [Concrete::Reg { reg, .. }] = ops else {
        return None;
    };
    let sreg = reg.checked_sub(SEG_BASE).filter(|&s| s < 6)?;
    // A size letter or suffix names the stack operand size; without one it is
    // the mode default. Only the non-default width takes the `66` prefix.
    let opw = match name.as_bytes().last() {
        Some(b'w') => Some(2),
        Some(b'l') => Some(4),
        Some(b'q') => Some(8),
        _ => suffix.map(|s| s.bytes()),
    };
    let dflt = match mode {
        table::Mode::Bits16 => 2,
        table::Mode::Bits32 => 4,
        table::Mode::Bits64 => 8,
    };
    if opw.is_some_and(|w| w != dflt) {
        code.push(0x66);
    }
    // FS is Sreg 4, GS is Sreg 5, on the 0F map; es / cs / ss / ds are legacy
    // one-byte opcodes that long mode does not decode.
    if sreg >= 4 {
        code.extend_from_slice(&[0x0F, 0xA0 + (sreg - 4) * 8 + u8::from(is_pop)]);
    } else if mode == table::Mode::Bits64 {
        return None;
    } else if sreg == 1 && is_pop {
        // `pop %cs` has no encoding.
        return None;
    } else {
        code.push(0x06 + sreg * 8 + u8::from(is_pop));
    }
    Some(Ok(()))
}

fn as_reg(op: Concrete) -> Result<(u8, AsmRegSize), String> {
    match op {
        Concrete::Reg { reg, size } => Ok((reg, size)),
        // A high-byte register reaches only the catalog path; the bespoke
        // arms encode forms that cannot name one.
        Concrete::HighReg(_) => Err(String::from(
            "inline asm: high-byte register is not an operand of this instruction",
        )),
        Concrete::Mem { .. }
        | Concrete::AbsMem { .. }
        | Concrete::Moffs { .. }
        | Concrete::Vsib { .. }
        | Concrete::RipRel { .. }
        | Concrete::IndexMem { .. } => Err(String::from("inline asm: unexpected memory operand")),
        Concrete::Imm(_) => Err(String::from("inline asm: register operand expected")),
    }
}

fn two(ops: &[Concrete]) -> Result<[Concrete; 2], String> {
    if ops.len() != 2 {
        return Err(String::from("inline asm: instruction needs two operands"));
    }
    Ok([ops[0], ops[1]])
}
