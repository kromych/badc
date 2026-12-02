//! The SSE, AVX and opmask instructions: the forms `tools/gen_isa.py`
//! generates into [`super::isa_x86_simd_table`], encoded with a legacy
//! mandatory prefix or a VEX prefix.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::asm::{Concrete, MASK_BASE, MemRm, XMM_BASE, YMM_BASE, emit_vex, modrm_reg, rex};
use super::table::Mode;

/// One operand slot of a form, in Intel order, with its widths in bytes: a
/// vector (xmm 16, ymm 32), general or opmask register, memory, or a register
/// of the first width or memory of the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VPat {
    V(u8),
    VM(u8, u8),
    M(u8),
    R(u8),
    RM(u8, u8),
    K,
    KM(u8),
    Imm8,
}

/// The operand index of a field the form does not encode.
pub(crate) const NONE: u8 = u8::MAX;
/// `ModRM.reg` holding an opcode extension digit rather than an operand.
pub(crate) const EXT: u8 = 0x80;

/// One catalog entry. `pp` and `map` are in VEX's coding (none / `66` / `F3`
/// / `F2`; `0F` / `0F38` / `0F3A`), and a legacy form takes `pp` as its
/// mandatory prefix. `reg` (or `EXT | digit`), `rm`, `vvvv` and `is4` are the
/// indices of the operands ModRM.reg, ModRM.rm, VEX.vvvv and imm8[7:4] encode.
#[derive(Debug)]
pub(crate) struct VForm {
    pub mnemonic: &'static str,
    pub ops: &'static [VPat],
    pub vex: bool,
    pub pp: u8,
    pub map: u8,
    pub opcode: u8,
    pub l: u8,
    pub w: bool,
    pub reg: u8,
    pub rm: u8,
    pub vvvv: u8,
    pub is4: u8,
}

pub(crate) fn forms(name: &str) -> &'static [VForm] {
    let t = super::isa_x86_simd_table::FORMS;
    let lo = t.partition_point(|f| f.mnemonic < name);
    let n = t[lo..].partition_point(|f| f.mnemonic == name);
    &t[lo..lo + n]
}

pub(crate) fn mnemonic(name: &str) -> Option<&'static str> {
    forms(name).first().map(|f| f.mnemonic)
}

fn in_bank(o: &Concrete, base: u8, count: u8) -> Option<u8> {
    match *o {
        Concrete::Reg { reg, .. } if (base..base + count).contains(&reg) => Some(reg - base),
        _ => None,
    }
}

/// The number of the register an operand names in its slot's bank.
fn reg_of(p: VPat, o: &Concrete) -> Option<u8> {
    match p {
        VPat::V(w) | VPat::VM(w, _) => in_bank(o, if w == 32 { YMM_BASE } else { XMM_BASE }, 16),
        VPat::R(w) | VPat::RM(w, _) => match *o {
            Concrete::Reg { reg, size } if reg < 16 && size.bytes() == w => Some(reg),
            _ => None,
        },
        VPat::K | VPat::KM(_) => in_bank(o, MASK_BASE, 8),
        VPat::M(_) | VPat::Imm8 => None,
    }
}

fn matches(p: VPat, o: &Concrete) -> bool {
    match p {
        VPat::V(_) | VPat::R(_) | VPat::K => reg_of(p, o).is_some(),
        VPat::VM(..) | VPat::RM(..) | VPat::KM(_) => {
            reg_of(p, o).is_some() || MemRm::of(o).is_some()
        }
        VPat::M(_) => MemRm::of(o).is_some(),
        VPat::Imm8 => matches!(*o, Concrete::Imm(v) if (-0x80..=0xff).contains(&v)),
    }
}

fn mem_width(p: VPat) -> Option<u8> {
    match p {
        VPat::VM(_, w) | VPat::M(w) | VPat::RM(_, w) | VPat::KM(w) => Some(w),
        _ => None,
    }
}

/// Encode `name` over `ops`, in Intel order. A stated memory `width` selects
/// among forms differing only there; then the shortest encoding wins, then
/// one without REX.W / VEX.W (`movq m64, xmm` is `66 0F D6`, not `66 REX.W
/// 0F 7E`), then the first in database order.
pub(crate) fn encode(
    code: &mut Vec<u8>,
    mode: Mode,
    addr: u8,
    name: &str,
    ops: &[Concrete],
    width: Option<u8>,
) -> Result<(), String> {
    let fits =
        |f: &&VForm| f.ops.len() == ops.len() && f.ops.iter().zip(ops).all(|(&p, o)| matches(p, o));
    let stated = |f: &&VForm| {
        f.ops
            .iter()
            .zip(ops)
            .all(|(&p, o)| MemRm::of(o).is_none() || width.is_none() || mem_width(p) == width)
    };
    let all: Vec<&VForm> = forms(name).iter().filter(fits).collect();
    let sized: Vec<&VForm> = all.iter().copied().filter(stated).collect();
    let mut best: Option<((usize, bool), Vec<u8>)> = None;
    let mut err = None;
    for f in if sized.is_empty() { &all } else { &sized } {
        let mut buf = Vec::new();
        match encode_form(&mut buf, mode, addr, name, f, ops) {
            Ok(()) if best.as_ref().is_none_or(|(k, _)| (buf.len(), f.w) < *k) => {
                best = Some(((buf.len(), f.w), buf));
            }
            Ok(()) => {}
            Err(e) => err = Some(e),
        }
    }
    let bytes = best.map(|(_, b)| b).ok_or_else(|| {
        err.unwrap_or_else(|| format!("inline asm: no form of `{name}` takes these operands"))
    })?;
    code.extend_from_slice(&bytes);
    Ok(())
}

fn encode_form(
    code: &mut Vec<u8>,
    mode: Mode,
    addr: u8,
    name: &str,
    f: &VForm,
    ops: &[Concrete],
) -> Result<(), String> {
    let reg_at =
        |i: u8| (i != NONE).then(|| reg_of(f.ops[i as usize], &ops[i as usize]).unwrap_or(0));
    let reg = match f.reg {
        NONE => 0,
        r if r & EXT != 0 => r & 7,
        i => reg_at(i).unwrap_or(0),
    };
    let rm = (f.rm != NONE).then(|| &ops[f.rm as usize]);
    let mem = rm.and_then(MemRm::of);
    let rm_reg = match (rm, mem) {
        (Some(_), None) => reg_at(f.rm).unwrap_or(0),
        _ => 0,
    };
    let r = f.reg & EXT == 0 && reg >= 8;
    let x = mem.is_some_and(MemRm::rex_x);
    let b = mem.map_or(rm_reg >= 8, MemRm::rex_b);
    let vvvv = reg_at(f.vvvv).unwrap_or(0);
    if mode != Mode::Bits64 && (r || x || b || vvvv >= 8) {
        return Err(format!(
            "inline asm: `{name}` names a register past the eighth, which only 64-bit mode has"
        ));
    }
    if f.vex {
        emit_vex(code, r, x, b, f.map, f.w, vvvv, f.l, f.pp);
    } else {
        if f.pp != 0 {
            code.push([0x66, 0xF3, 0xF2][f.pp as usize - 1]);
        }
        if f.w || r || x || b {
            code.push(rex(f.w, r, x, b));
        }
        code.push(0x0F);
        match f.map {
            2 => code.push(0x38),
            3 => code.push(0x3A),
            _ => {}
        }
    }
    code.push(f.opcode);
    match mem {
        Some(m) => m.emit(code, mode, addr, reg)?,
        None if rm.is_some() => code.push(modrm_reg(reg, rm_reg)),
        None => {}
    }
    if let Some(n) = reg_at(f.is4) {
        code.push(n << 4);
    } else if let Some(i) = f.ops.iter().position(|&p| p == VPat::Imm8)
        && let Concrete::Imm(v) = ops[i]
    {
        code.push(v as u8);
    }
    Ok(())
}
