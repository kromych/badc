//! The SSE, AVX and opmask instructions: the forms `tools/gen_isa.py`
//! generates into [`super::isa_x86_simd_table`], encoded with a legacy
//! mandatory prefix or a VEX prefix.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::asm::{
    Concrete, MASK_BASE, MMX_BASE, MemRm, XMM_BASE, YMM_BASE, ZMM_BASE, emit_vex, modrm_reg, rex,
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
    /// A VSIB address: a base register and an index vector of this width.
    Vsib(u8),
}

/// The operand index of a field the form does not encode.
pub(crate) const NONE: u8 = u8::MAX;
/// `ModRM.reg` holding an opcode extension digit rather than an operand.
pub(crate) const EXT: u8 = 0x80;

/// One catalog entry. `pp` and `map` are in VEX's coding (none / `66` / `F3`
/// / `F2`; `0F` / `0F38` / `0F3A`), and a legacy form takes `pp` as its
/// mandatory prefix. `reg` (or `EXT | digit`), `rm`, `vvvv` and `is4` are the
/// indices of the operands ModRM.reg, ModRM.rm, VEX.vvvv and `imm8[7:4]` encode.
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
    /// The form reads `%xmm0` implicitly, which AT&T may also write as its
    /// first operand (`blendvps %xmm0, %xmm1, %xmm2`).
    pub xmm0: bool,
}

pub use super::isa_x86_simd_table::SMnem;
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

/// Whether the instruction `name` has a vector or an opmask register among its
/// operands.
pub(crate) fn has_vectors(name: &str) -> bool {
    let is_vector = |p: &VPat| !matches!(p, VPat::R(_) | VPat::RM(..) | VPat::M(_) | VPat::Imm8);
    let mut simd = by_name(name).into_iter().flat_map(|m| m.forms());
    simd.any(|f| f.ops.iter().any(is_vector))
        || evex_forms(name).iter().any(|f| f.ops.iter().any(is_vector))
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
    let evex = evex_forms(m.name());
    if evex.is_empty() {
        return false;
    }
    let fs = m.forms();
    let arity = || fs.iter().filter(|f| f.ops.len() == shapes.len());
    let imm_only = arity().all(|f| f.ops.contains(&VPat::Imm8))
        && evex.iter().any(|f| !f.ops.contains(&VPat::Imm8));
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
        VPat::Vsib(r) => format!("vsib({})", vec(r)),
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
        VPat::M(_) | VPat::Imm8 | VPat::Vsib(_) => None,
    }
}

/// The addressing of a VSIB operand whose index is one of the first `count`
/// registers of the vector bank `w` names.
fn vsib(w: u8, o: &Concrete, count: u8) -> Option<MemRm> {
    let bank = match w {
        16 => XMM_BASE,
        32 => YMM_BASE,
        _ => ZMM_BASE,
    };
    MemRm::vsib(o, bank, count)
}

/// The memory addressing of `o` in the slot `p`: a VSIB slot takes only a
/// VSIB address, any other slot only an ordinary one.
fn mem_rm(p: VPat, o: &Concrete, count: u8) -> Option<MemRm> {
    match p {
        VPat::Vsib(w) => vsib(w, o, count),
        _ => MemRm::of(o),
    }
}

fn matches(p: VPat, o: &Concrete) -> bool {
    match p {
        VPat::V(_) | VPat::R(_) | VPat::K => reg_of(p, o).is_some(),
        VPat::VM(..) | VPat::RM(..) | VPat::KM(_) => {
            reg_of(p, o).is_some() || MemRm::of(o).is_some()
        }
        VPat::M(_) => MemRm::of(o).is_some(),
        VPat::Vsib(w) => vsib(w, o, 16).is_some(),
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
pub fn encode(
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

/// Whether `m` is a legacy SSE instruction on an xmm register that has a VEX
/// form.
fn legacy_with_vex(m: SMnem, ops: &[Concrete]) -> bool {
    let xmm = |o: &Concrete| in_bank(o, XMM_BASE, 16).is_some();
    !m.forms()[0].vex && ops.iter().any(xmm) && vex_mnemonic(&format!("v{}", m.name())).is_some()
}

/// [`encode`] for the native emitter, whose operands are a form the catalog
/// has: a failure is a codegen invariant violation and panics.
pub(crate) fn encode_into(
    code: &mut super::super::ssa::code_buf::CodeBuf,
    m: SMnem,
    ops: &[Concrete],
) {
    debug_assert!(
        !code.vex || !legacy_with_vex(m, ops),
        "`{}` in a function that holds 256-bit values",
        m.name()
    );
    // A conversion can stage through a general register, and a vector
    // memory operand has a GPR address even though the result is SIMD.
    if let Some(used) = &mut code.emitted_gprs {
        for &op in ops {
            match op {
                Concrete::Reg { reg, .. } if reg < 16 => *used |= 1 << reg,
                Concrete::Mem { base, index, .. } => {
                    *used |= 1 << base;
                    if let Some(i) = index {
                        *used |= 1 << i;
                    }
                }
                Concrete::Vsib { base, .. } => *used |= 1 << base,
                Concrete::IndexMem { index, .. } => *used |= 1 << index,
                _ => {}
            }
        }
    }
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
    // An implicit `%xmm0` a form reads may be written out: AT&T's first
    // operand, so the last one here.
    let ops = match ops.split_last() {
        Some((last, rest))
            if in_bank(last, XMM_BASE, 16) == Some(0)
                && m.forms()
                    .iter()
                    .any(|f| f.xmm0 && f.ops.len() == rest.len()) =>
        {
            rest
        }
        _ => ops,
    };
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
    let mem = rm.and_then(|o| mem_rm(f.ops[f.rm as usize], o, 16));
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

/// One AVX-512 catalog entry, its fields as [`VForm`]'s: `masking` admits
/// no opmask (0), merging (1) or merging and zeroing (2); `n` scales the
/// memory operand's disp8, and under a broadcast `bcast`, the element's
/// size (0: no broadcast form).
#[derive(Debug)]
pub(crate) struct EForm {
    pub mnemonic: &'static str,
    pub ops: &'static [VPat],
    pub pp: u8,
    pub map: u8,
    pub opcode: u8,
    pub l: u8,
    pub w: bool,
    pub reg: u8,
    pub rm: u8,
    pub vvvv: u8,
    pub masking: u8,
    pub n: u8,
    pub bcast: u8,
    /// The register form takes embedded rounding ([`RC_ER`]) or exception
    /// suppression alone ([`RC_SAE`]); 0 for neither.
    pub rc: u8,
}

/// [`EForm::rc`]: `{sae}` only.
pub(crate) const RC_SAE: u8 = 1;
/// [`EForm::rc`]: a `{rn-sae}` .. `{rz-sae}` rounding mode.
pub(crate) const RC_ER: u8 = 2;

/// An EVEX rounding control: a static rounding mode (0..=3 for `{rn-sae}`,
/// `{rd-sae}`, `{ru-sae}`, `{rz-sae}`, EVEX.L'L's coding) or `{sae}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rc {
    Round(u8),
    Sae,
}

impl Rc {
    /// The name that an operand gives it, in braces.
    pub fn name(self) -> &'static str {
        match self {
            Rc::Round(mode) => ["rn-sae", "rd-sae", "ru-sae", "rz-sae"][usize::from(mode & 3)],
            Rc::Sae => "sae",
        }
    }
}

/// The EVEX decorators: the opmask register (0: none), `{z}`, the element
/// count a `{1toN}` broadcast names (0: none), and a rounding control.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Decor {
    pub mask: u8,
    pub zeroing: bool,
    pub bcast: u8,
    pub rc: Option<Rc>,
}

/// Whether AVX-512 alone has an instruction `name`, at any vector length.
pub(crate) fn is_avx512_name(name: &str) -> bool {
    by_name(name).is_none() && !evex_forms(name).is_empty()
}

/// The AT&T name of `name`, which only AVX-512 has, stating its memory
/// operand's width of `bytes`, as [`evex_mnemonic`] reads it back.
pub(crate) fn evex_width_named(name: &str, bytes: u32) -> Option<String> {
    let letter = match bytes {
        16 => 'x',
        32 => 'y',
        64 => 'z',
        _ => return None,
    };
    let named = format!("{name}{letter}");
    (is_avx512_name(name) && evex_forms(&named).is_empty()).then_some(named)
}

/// The AVX-512 catalog's spelling of `name`, and the memory width an AT&T
/// `x` / `y` / `z` suffix on it states.
pub(crate) fn evex_mnemonic(name: &str) -> Option<(&'static str, Option<u8>)> {
    if let Some(f) = evex_forms(name).first() {
        return Some((f.mnemonic, None));
    }
    let width = match name.as_bytes().last()? {
        b'x' => 16,
        b'y' => 32,
        b'z' => 64,
        _ => return None,
    };
    evex_forms(&name[..name.len() - 1])
        .first()
        .map(|f| (f.mnemonic, Some(width)))
}

fn evex_forms(name: &str) -> &'static [EForm] {
    let t = super::isa_x86_evex_table::FORMS;
    let lo = t.partition_point(|f| f.mnemonic < name);
    let n = t[lo..].partition_point(|f| f.mnemonic == name);
    &t[lo..lo + n]
}

/// The register an operand names in its slot's bank, the vector banks
/// thirty-two registers wide.
fn evex_reg_of(p: VPat, o: &Concrete) -> Option<u8> {
    match p {
        VPat::V(w) | VPat::VM(w, _) => match w {
            16 => in_bank(o, XMM_BASE, 32),
            32 => in_bank(o, YMM_BASE, 32),
            64 => in_bank(o, ZMM_BASE, 32),
            _ => None,
        },
        _ => reg_of(p, o),
    }
}

fn evex_fits(f: &EForm, ops: &[Concrete], d: Decor, width: Option<u8>) -> bool {
    let fits = f.ops.len() == ops.len()
        && f.ops.iter().zip(ops).all(|(&p, o)| match p {
            VPat::VM(..) | VPat::RM(..) | VPat::KM(_) => {
                evex_reg_of(p, o).is_some() || MemRm::of(o).is_some()
            }
            VPat::M(_) => MemRm::of(o).is_some(),
            VPat::Vsib(w) => vsib(w, o, 32).is_some(),
            VPat::Imm8 => matches(p, o),
            _ => evex_reg_of(p, o).is_some(),
        });
    // A gather or scatter writes its mask back, so it names one and cannot
    // zero. A rounding control needs a form that admits it, over registers.
    let vsib_form = f.ops.iter().any(|p| matches!(p, VPat::Vsib(_)));
    let rc_fits = match d.rc {
        None => true,
        Some(rc) => {
            let wanted = if matches!(rc, Rc::Sae) { RC_SAE } else { RC_ER };
            f.rc == wanted && !ops.iter().any(|o| MemRm::of(o).is_some())
        }
    };
    // A broadcast repeats one element over the memory operand's width.
    let mem = f
        .ops
        .iter()
        .zip(ops)
        .find_map(|(&p, o)| MemRm::of(o).and(mem_width(p)));
    let stated = width.is_none_or(|w| {
        f.ops
            .iter()
            .zip(ops)
            .all(|(&p, o)| MemRm::of(o).is_none() || mem_width(p) == Some(w))
    });
    // What a store leaves out keeps its value in memory.
    let zeroes = d.mask != 0 && f.masking == 2 && MemRm::of(&ops[0]).is_none();
    fits && stated
        && rc_fits
        && (!vsib_form || (d.mask != 0 && !d.zeroing))
        && (d.mask == 0 || f.masking >= 1)
        && (!d.zeroing || zeroes)
        && (d.bcast == 0 || (f.bcast != 0 && mem.is_some_and(|m| m / f.bcast == d.bcast)))
}

/// Encode `name`'s AVX-512 form over `ops`, in Intel order, under the
/// decorators `d`. A stated memory `width` selects among forms differing
/// there; a memory operand takes a general-register-or-memory slot before a
/// vector-or-memory one (`vmovq 8(%rcx), %xmm16` is `6E`).
pub(crate) fn encode_evex(
    code: &mut impl Bytes,
    mode: Mode,
    name: &str,
    ops: &[Concrete],
    d: Decor,
    width: Option<u8>,
) -> Result<(), String> {
    let gp_mem = |f: &&EForm| {
        f.ops
            .iter()
            .zip(ops)
            .any(|(&p, o)| matches!(p, VPat::RM(..)) && MemRm::of(o).is_some())
    };
    // Of the register forms, the one with the destination in ModR/M.reg
    // (`vmovss xmm, xmm, xmm` is `10`, not `11`).
    let rank = |f: &&EForm| (!gp_mem(f), f.reg != 0);
    let fits = || {
        evex_forms(name)
            .iter()
            .filter(|f| evex_fits(f, ops, d, width))
    };
    if width.is_none()
        && ops.iter().any(|o| MemRm::of(o).is_some())
        && fits().fold(0u8, |a, f| a | 1 << f.l).count_ones() > 1
    {
        return Err(format!(
            "inline asm: `{name}` with a memory operand needs its vector length: `{name}x`, `{name}y` or `{name}z`"
        ));
    }
    let f = fits()
        .min_by_key(rank)
        .ok_or_else(|| format!("inline asm: no AVX-512 form of `{name}` takes these operands"))?;
    let reg_at =
        |i: u8| (i != NONE).then(|| evex_reg_of(f.ops[i as usize], &ops[i as usize]).unwrap_or(0));
    let reg = match f.reg {
        NONE => 0,
        r if r & EXT != 0 => r & 7,
        i => reg_at(i).unwrap_or(0),
    };
    let rm = (f.rm != NONE).then(|| &ops[f.rm as usize]);
    let mem = rm.and_then(|o| mem_rm(f.ops[f.rm as usize], o, 32));
    let rm_reg = if mem.is_none() {
        reg_at(f.rm).unwrap_or(0)
    } else {
        0
    };
    let ext = f.reg & EXT != 0;
    let (r, r2) = (!ext && reg & 8 != 0, !ext && reg & 16 != 0);
    let x = mem.map_or(rm_reg & 16 != 0, MemRm::rex_x);
    let b = mem.map_or(rm_reg & 8 != 0, MemRm::rex_b);
    let vvvv = reg_at(f.vvvv).unwrap_or(0);
    // EVEX.V' extends VEX.vvvv, or a VSIB index register.
    let v_hi = vvvv & 16 != 0 || mem.is_some_and(MemRm::index_hi);
    // EVEX.b with a rounding control, whose mode takes EVEX.L'L.
    let (bc, ll) = match d.rc {
        Some(Rc::Round(mode)) => (true, mode),
        Some(Rc::Sae) => (true, 0),
        None => (d.bcast != 0, f.l),
    };
    if mode != Mode::Bits64 && (r || r2 || x || b || vvvv >= 8) {
        return Err(format!(
            "inline asm: `{name}` names a register past the eighth, which only 64-bit mode has"
        ));
    }
    code.extend_from_slice(&[
        0x62,
        (u8::from(!r) << 7)
            | (u8::from(!x) << 6)
            | (u8::from(!b) << 5)
            | (u8::from(!r2) << 4)
            | f.map,
        (u8::from(f.w) << 7) | ((!vvvv & 0xF) << 3) | 0x04 | f.pp,
        (u8::from(d.zeroing) << 7)
            | (ll << 5)
            | (u8::from(bc) << 4)
            | (u8::from(!v_hi) << 3)
            | d.mask,
        f.opcode,
    ]);
    match mem {
        Some(m) => m.emit_scaled(
            code,
            reg,
            i32::from(if d.bcast != 0 { f.bcast } else { f.n }),
        ),
        None => code.push(modrm_reg(reg, rm_reg)),
    }
    if let Some(i) = f.ops.iter().position(|&p| p == VPat::Imm8)
        && let Concrete::Imm(v) = ops[i]
    {
        code.push(v as u8);
    }
    Ok(())
}
