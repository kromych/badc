//! The SSE, AVX and opmask instructions: the forms `tools/gen_isa.py`
//! generates into [`super::isa_x86_simd_table`], encoded with a legacy
//! mandatory prefix or a VEX prefix.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::asm::{
    Concrete, MASK_BASE, MMX_BASE, MemRm, XMM_BASE, YMM_BASE, emit_vex, modrm_reg, rex,
};
use super::table::{Bytes, InsnBuf, Mode};

/// One operand slot of a form, in Intel order, with its widths in bytes: a
/// vector (mm 8, xmm 16, ymm 32), general or opmask register, memory, or a register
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

pub(crate) use super::isa_x86_simd_table::SMnem;
use super::isa_x86_simd_table::{EVEX_FIRST, FORMS, SMNEMS, START};

impl SMnem {
    pub(crate) fn forms(self) -> &'static [VForm] {
        let i = self as usize;
        &FORMS[START[i] as usize..START[i + 1] as usize]
    }

    pub(crate) fn name(self) -> &'static str {
        self.forms()[0].mnemonic
    }
}

/// The catalog mnemonic spelled `name`.
pub(crate) fn by_name(name: &str) -> Option<SMnem> {
    let i = SMNEMS.partition_point(|m| m.name() < name);
    SMNEMS.get(i).copied().filter(|m| m.name() == name)
}

/// The mnemonic `name` selects. A VEX form whose bare name the reference
/// assemblers encode as EVEX is not one; under `{vex}` ([`vex_mnemonic`]) it is.
pub(crate) fn mnemonic(name: &str) -> Option<SMnem> {
    by_name(name).filter(|_| !EVEX_FIRST.contains(&name))
}

pub(crate) fn vex_mnemonic(name: &str) -> Option<SMnem> {
    by_name(name).filter(|m| m.forms().iter().any(|f| f.vex))
}

fn in_bank(o: &Concrete, base: u8, count: u8) -> Option<u8> {
    match *o {
        Concrete::Reg { reg, .. } if (base..base + count).contains(&reg) => Some(reg - base),
        _ => None,
    }
}

pub(crate) fn takes_mask(m: SMnem) -> bool {
    m.forms()
        .iter()
        .any(|f| f.ops.iter().any(|p| matches!(p, VPat::K | VPat::KM(_))))
}

pub(crate) fn length_suffixed(name: &str) -> bool {
    by_name(&format!("{name}x")).is_some()
}

/// An operand as known before its references resolve: a register, memory,
/// an immediate, or `None` for a reference that may be any of them.
pub(crate) enum Shape {
    Reg(Concrete),
    Mem,
    Imm,
}

fn shape_fits(p: VPat, sh: &Option<Shape>) -> bool {
    match sh {
        None => true,
        Some(Shape::Reg(c)) => reg_of(p, c).is_some(),
        Some(Shape::Mem) => mem_width(p).is_some(),
        Some(Shape::Imm) => p == VPat::Imm8,
    }
}

/// Whether only AVX-512 takes these operand shapes (Intel order): no form here
/// does, and one would if each refused operand were a kind AVX-512 added --
/// memory or a general register for a vector, an index vector or memory for
/// an immediate where every form reads one and an EVEX row reads none.
pub(crate) fn evex_only(m: SMnem, shapes: &[Option<Shape>]) -> bool {
    let name = m.name();
    if super::evex::op(name, false).is_none() {
        return false;
    }
    let fs = m.forms();
    let arity = || fs.iter().filter(|f| f.ops.len() == shapes.len());
    let imm_only = arity().all(|f| f.ops.contains(&VPat::Imm8)) && super::evex::has_unled_row(name);
    let added = |p: VPat, sh: &Option<Shape>| match (p, sh) {
        (VPat::V(_), Some(Shape::Mem)) => true,
        (VPat::Imm8, Some(Shape::Mem)) => imm_only,
        (VPat::V(_) | VPat::VM(..), Some(Shape::Reg(Concrete::Reg { reg, .. }))) => *reg < 16,
        (VPat::Imm8, Some(Shape::Reg(Concrete::Reg { reg, .. }))) => imm_only && *reg >= XMM_BASE,
        _ => false,
    };
    let all = |f: &VForm, ok: &dyn Fn(VPat, &Option<Shape>) -> bool| {
        f.ops.len() == shapes.len() && f.ops.iter().zip(shapes).all(|(&p, sh)| ok(p, sh))
    };
    !fs.iter().any(|f| all(f, &shape_fits))
        && fs
            .iter()
            .any(|f| all(f, &|p, sh| shape_fits(p, sh) || added(p, sh)))
}

fn forms_text(m: SMnem) -> String {
    let bits = |b: u8| u32::from(b) * 8;
    let vec = |b: u8| match b {
        8 => "mm",
        16 => "xmm",
        _ => "ymm",
    };
    let slot = |p: VPat| match p {
        VPat::V(r) => String::from(vec(r)),
        VPat::VM(r, m) => format!("{}/m{}", vec(r), bits(m)),
        VPat::M(m) => format!("m{}", bits(m)),
        VPat::R(r) => format!("r{}", bits(r)),
        VPat::RM(r, m) => format!("r{}/m{}", bits(r), bits(m)),
        VPat::K => String::from("k"),
        VPat::KM(m) => format!("k/m{}", bits(m)),
        VPat::Imm8 => String::from("imm8"),
    };
    let mut seen: Vec<String> = Vec::new();
    for f in m.forms() {
        let s = f
            .ops
            .iter()
            .rev()
            .map(|&p| slot(p))
            .collect::<Vec<_>>()
            .join(", ");
        let s = format!("({s})");
        if !seen.contains(&s) {
            seen.push(s);
        }
    }
    seen.join(" or ")
}

fn reg_of(p: VPat, o: &Concrete) -> Option<u8> {
    match p {
        VPat::V(w) | VPat::VM(w, _) => match w {
            8 => in_bank(o, MMX_BASE, 8),
            16 => in_bank(o, XMM_BASE, 16),
            _ => in_bank(o, YMM_BASE, 16),
        },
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

/// Encode `m` over `ops`, in Intel order. A `width` an AT&T suffix states
/// sizes the general-register slot; then the shortest encoding wins, then one
/// without W (`movq m64, xmm` is `66 0F D6`), then database order.
pub(crate) fn encode(
    code: &mut Vec<u8>,
    mode: Mode,
    addr: u8,
    m: SMnem,
    ops: &[Concrete],
    width: Option<u8>,
) -> Result<(), String> {
    code.extend_from_slice(encode_best(mode, addr, m, ops, width)?.as_slice());
    Ok(())
}

/// [`encode`] for the native emitter, whose operands are a form the catalog
/// has: a failure is a codegen invariant violation and panics.
pub(crate) fn encode_into(
    code: &mut super::super::ssa::code_buf::CodeBuf,
    m: SMnem,
    ops: &[Concrete],
) {
    match encode_best(Mode::Bits64, 8, m, ops, None) {
        Ok(b) => code.extend_from_slice(b.as_slice()),
        Err(e) => panic!("native emit: {e}"),
    }
}

fn encode_best(
    mode: Mode,
    addr: u8,
    m: SMnem,
    ops: &[Concrete],
    width: Option<u8>,
) -> Result<InsnBuf, String> {
    let name = m.name();
    let fits =
        |f: &&VForm| f.ops.len() == ops.len() && f.ops.iter().zip(ops).all(|(&p, o)| matches(p, o));
    let stated = |f: &&VForm| {
        f.ops.iter().zip(ops).all(|(&p, o)| match (p, width, o) {
            (VPat::R(_) | VPat::RM(..), Some(w), Concrete::Reg { size, .. }) => size.bytes() == w,
            (VPat::RM(_, m), Some(w), _) => m == w,
            _ => true,
        })
    };
    let sized = || m.forms().iter().filter(fits).filter(stated);
    if !m.forms().iter().any(|f| fits(&f)) {
        return Err(format!("inline asm: `{name}` takes {}", forms_text(m)));
    }
    if sized().next().is_none() {
        return Err(format!(
            "inline asm: the size suffix of `{name}` disagrees with its operands"
        ));
    }
    if width.is_none() && sized().fold(0u8, |a, f| a | 1 << f.l) == 3 {
        return Err(format!(
            "inline asm: `{name}` with a memory operand needs its vector length: `{name}x` or `{name}y`"
        ));
    }
    let mut best: Option<((usize, bool), InsnBuf)> = None;
    let mut err = String::new();
    for f in sized() {
        let mut buf = InsnBuf::new();
        match encode_form(&mut buf, mode, addr, name, f, ops) {
            Ok(()) => {
                let key = (buf.as_slice().len(), f.w);
                if best.as_ref().is_none_or(|(k, _)| key < *k) {
                    best = Some((key, buf));
                }
            }
            Err(e) => err = e,
        }
    }
    best.map(|(_, b)| b).ok_or(err)
}

fn encode_form(
    code: &mut impl Bytes,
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
