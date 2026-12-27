//! Encode loads, stores, ordered accesses, and atomic operations.

use super::*;

// ---- Loads / stores of one register at an immediate offset (ARM ARM
//      C4.1.94): the scaled imm12, the signed imm9 and the post-indexed form.

/// One register kind and width of `LDR` / `STR`: its scaled, unscaled,
/// post- and pre-indexed catalog forms, log2 of the access size, and the view of
/// Rt: a general register `x` or `w`, else the SIMD&FP register of the
/// access size.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MemOp {
    forms: [&'static Form; 4],
    scale: u32,
    rt: char,
}

/// An offset field a load or store of one access size holds, and the byte
/// offset it reads as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MemOff {
    scale: u32,
    /// The index into [`MemOp`]'s forms: scaled, unscaled, post- or
    /// pre-indexed.
    form: u8,
    disp: i64,
}

impl MemOp {
    const fn new(scale: u32, name: &str, unscaled_name: &str, rt: char) -> Self {
        let view = match rt {
            'x' => X,
            'w' => W,
            _ => Fpr(scale as u8),
        };
        Self {
            forms: [
                tb::form(name, &[view, Mem]),
                tb::form(unscaled_name, &[view, Mem]),
                tb::form(name, &[view, Mem, Imm]),
                tb::form(name, &[view, MemPre]),
            ],
            scale,
            rt,
        }
    }

    /// The access size in bytes.
    pub(crate) fn size(self) -> u32 {
        1 << self.scale
    }

    fn scaled_field(self, imm: i64) -> Option<MemOff> {
        let fits = imm >= 0 && imm % (1 << self.scale) == 0 && (imm >> self.scale) < 4096;
        fits.then_some(MemOff {
            scale: self.scale,
            form: 0,
            disp: imm,
        })
    }

    fn unscaled_field(self, imm: i64) -> Option<MemOff> {
        (-256..256).contains(&imm).then_some(MemOff {
            scale: self.scale,
            form: 1,
            disp: imm,
        })
    }

    /// The field for byte displacement `disp`: scaled when aligned and in
    /// its 12-bit reach, else unscaled in [-256, 255]; `None` past both.
    pub(crate) fn offset(self, disp: i64) -> Option<MemOff> {
        self.scaled_field(disp)
            .or_else(|| self.unscaled_field(disp))
    }

    /// The post-indexed form: the access at the base, which then moves by
    /// `step` in [-256, 255].
    pub(crate) fn post_indexed(self, step: i64) -> Option<MemOff> {
        (-256..256).contains(&step).then_some(MemOff {
            scale: self.scale,
            form: 2,
            disp: step,
        })
    }

    /// The pre-indexed form: the base moves by `step` in [-256, 255], then
    /// the access.
    pub(crate) fn pre_indexed(self, step: i64) -> Option<MemOff> {
        (-256..256).contains(&step).then_some(MemOff {
            scale: self.scale,
            form: 3,
            disp: step,
        })
    }

    /// The scaled form at byte offset `imm`, refused in every build past it.
    pub(crate) fn scaled(self, imm: u32) -> MemOff {
        match self.scaled_field(imm.into()) {
            Some(off) => off,
            None => panic!("{self:?}: offset {imm} outside the scaled 12-bit form"),
        }
    }

    /// The unscaled form at byte offset `imm`, refused past [-256, 255].
    pub(crate) fn unscaled(self, imm: i32) -> MemOff {
        match self.unscaled_field(imm.into()) {
            Some(off) => off,
            None => panic!("{self:?}: offset {imm} outside the unscaled 9-bit form"),
        }
    }
}

pub(crate) const LDR_X: MemOp = MemOp::new(3, "ldr", "ldur", 'x');
pub(crate) const STR_X: MemOp = MemOp::new(3, "str", "stur", 'x');
pub(crate) const LDR_W: MemOp = MemOp::new(2, "ldr", "ldur", 'w');
pub(crate) const LDRSW: MemOp = MemOp::new(2, "ldrsw", "ldursw", 'x');
pub(crate) const STR_W: MemOp = MemOp::new(2, "str", "stur", 'w');
pub(crate) const LDRH: MemOp = MemOp::new(1, "ldrh", "ldurh", 'w');
pub(crate) const LDRSH: MemOp = MemOp::new(1, "ldrsh", "ldursh", 'x');
pub(crate) const STRH: MemOp = MemOp::new(1, "strh", "sturh", 'w');
pub(crate) const LDRB: MemOp = MemOp::new(0, "ldrb", "ldurb", 'w');
pub(crate) const LDRSB: MemOp = MemOp::new(0, "ldrsb", "ldursb", 'x');
pub(crate) const STRB: MemOp = MemOp::new(0, "strb", "sturb", 'w');
pub(crate) const LDR_B: MemOp = MemOp::new(0, "ldr", "ldur", 'v');
pub(crate) const STR_B: MemOp = MemOp::new(0, "str", "stur", 'v');
pub(crate) const LDR_H: MemOp = MemOp::new(1, "ldr", "ldur", 'v');
pub(crate) const STR_H: MemOp = MemOp::new(1, "str", "stur", 'v');
pub(crate) const LDR_S: MemOp = MemOp::new(2, "ldr", "ldur", 'v');
pub(crate) const STR_S: MemOp = MemOp::new(2, "str", "stur", 'v');
pub(crate) const LDR_D: MemOp = MemOp::new(3, "ldr", "ldur", 'v');
pub(crate) const STR_D: MemOp = MemOp::new(3, "str", "stur", 'v');
pub(crate) const LDR_Q: MemOp = MemOp::new(4, "ldr", "ldur", 'v');
pub(crate) const STR_Q: MemOp = MemOp::new(4, "str", "stur", 'v');

/// `op` between `rt` (a GPR or SIMD register, by `op`) and `[rn + off]`.
pub(crate) fn enc_mem(op: MemOp, rt: u8, rn: Reg, off: MemOff) -> Insn {
    assert_eq!(
        off.scale, op.scale,
        "{op:?}: offset built for another access size"
    );
    debug_assert!(rt < 32);
    let f = op.forms[usize::from(off.form)];
    let reg = Opnd::Reg {
        num: rt,
        is64: op.rt != 'w',
        sp: false,
    };
    let mem = Opnd::Mem {
        base: rn.0,
        off: if off.form == 2 { 0 } else { off.disp },
        pre: off.form == 3,
    };
    let word = match off.form {
        2 => tb::place(f, &[reg, mem, Opnd::Imm(off.disp)]),
        _ => tb::place(f, &[reg, mem]),
    };
    let (kind, scale, name) = (op.rt, op.scale as u8, f.mnemonic);
    let rt = move || match kind {
        'x' => t::x(Reg(rt)),
        'w' => t::w(Reg(rt)),
        _ => t::fp(rt, scale),
    };
    match off.form {
        0 => insn!(word, name, [rt(), t::mem_lo12(rn, scale)]),
        2 => insn!(word, name, [rt(), t::mem(rn, 0), t::imm(off.disp)]),
        3 => insn!(word, name, [rt(), t::pre(rn, off.disp)]),
        _ => insn!(word, name, [rt(), t::mem(rn, off.disp)]),
    }
}

/// `LDR <Xt>, [<Xn|SP>, #imm]` -- 64-bit load, immediate offset
/// scaled by 8. `imm` is the byte offset; range `[0, 32760]`.
pub fn enc_ldr_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDR_X, rt.0, rn, LDR_X.scaled(imm))
}

/// `STR <Xt>, [<Xn|SP>, #imm]` -- 64-bit store. Same scaling as `LDR`.
pub(crate) fn enc_str_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STR_X, rt.0, rn, STR_X.scaled(imm))
}

/// `LDR <Wt>, [<Xn|SP>, #imm]` -- 32-bit load (zero-extended into
/// `Xt`), immediate offset scaled by 4. Used by the Win64 TLS
/// lowering to read the 4-byte `_tls_index` slot.
pub(crate) fn enc_ldr32_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDR_W, rt.0, rn, LDR_W.scaled(imm))
}

/// `LDRSW <Xt>, [<Xn|SP>, #imm]` -- 32-bit load sign-extended into
/// the full 64-bit `Xt`, immediate offset scaled by 4. Used by
/// [`LoadKind::I32`](crate::badc_codegen::ir::LoadKind::I32) for signed `int` lvalue reads -- the C signed-int
/// model requires the high bit of the 4-byte slot to propagate.
pub(crate) fn enc_ldrsw_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDRSW, rt.0, rn, LDRSW.scaled(imm))
}

/// `STR <Wt>, [<Xn|SP>, #imm]` -- 32-bit store (low half of `Xt`),
/// immediate offset scaled by 4. Companion to [`enc_ldrsw_imm`] /
/// [`enc_ldr32_imm`] for the `StoreKind::I32` lowering.
pub(crate) fn enc_str32_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STR_W, rt.0, rn, STR_W.scaled(imm))
}

/// `option` of a register-offset access or an extended-register add:
/// `lsl` / `uxtx` over Xm, or Wm zero- or sign-extended.
pub(super) fn index_option(ext: IndexExt) -> u32 {
    match ext {
        IndexExt::None => 0b011,
        IndexExt::Uxtw => 0b010,
        IndexExt::Sxtw => 0b110,
    }
}

/// `f`, a load or store of `rt` at `[Xn|SP, Rm, <ext> {#shift}]`.
fn enc_reg_offset(f: &Form, rt: Reg, rn: Reg, rm: Reg, ext: IndexExt, shift: Option<u8>) -> u32 {
    let mem = Opnd::MemReg {
        base: rn.0,
        index: rm.0,
        option: index_option(ext) as u8,
        shift,
    };
    tb::place(f, &[g(f, rt), mem])
}

/// `LDR Xt, [Xn|SP, Rm, <ext> #3]`. The Win64 TLS lowering fetches
/// `tls_array[_tls_index]` with it.
pub(crate) fn enc_ldr_reg_lsl3(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldr", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(3)
        ),
        "ldr",
        [t::x(rt), index(rn, rm, ext, Some(3))]
    )
}

/// `LDR St` / `LDR Dt, [Xn|SP, Rm, <ext> #2 / #3]`: the integer forms with
/// the SIMD&FP bit (26) set.
pub(crate) fn enc_ldr_fp_reg(single: bool, rt: u8, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    let f = match single {
        true => const { tb::form("ldr", &[Fpr(2), MemReg]) },
        false => const { tb::form("ldr", &[Fpr(3), MemReg]) },
    };
    let shift = Some(if single { 2 } else { 3 });
    insn!(
        enc_reg_offset(f, Reg(rt), rn, rm, ext, shift),
        "ldr",
        [
            t::sd(rt, single),
            index(rn, rm, ext, Some(if single { 2 } else { 3 })),
        ]
    )
}

/// `LDR Qt, [Xn, Xm]` or `STR Qt, [Xn, Xm]`, with a byte index.
pub(crate) fn enc_q_reg(load: bool, rt: u8, rn: Reg, rm: Reg) -> Insn {
    let f = if load {
        const { tb::form("ldr", &[Fpr(4), MemReg]) }
    } else {
        const { tb::form("str", &[Fpr(4), MemReg]) }
    };
    insn!(
        enc_reg_offset(f, Reg(rt), rn, rm, IndexExt::None, None),
        if load { "ldr" } else { "str" },
        [t::fp(rt, 4), index(rn, rm, IndexExt::None, None)]
    )
}

/// The store counterpart of [`enc_ldr_fp_reg`].
pub(crate) fn enc_str_fp_reg(single: bool, rt: u8, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    let f = match single {
        true => const { tb::form("str", &[Fpr(2), MemReg]) },
        false => const { tb::form("str", &[Fpr(3), MemReg]) },
    };
    let shift = Some(if single { 2 } else { 3 });
    insn!(
        enc_reg_offset(f, Reg(rt), rn, rm, ext, shift),
        "str",
        [
            t::sd(rt, single),
            index(rn, rm, ext, Some(if single { 2 } else { 3 })),
        ]
    )
}

/// `LDRSW Xt, [Xn|SP, Rm, <ext> #2]`.
pub(crate) fn enc_ldrsw_reg_lsl2(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrsw", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(2)
        ),
        "ldrsw",
        [t::x(rt), index(rn, rm, ext, Some(2))]
    )
}

/// `LDR Wt, [Xn|SP, Rm, <ext> #2]`.
pub(crate) fn enc_ldr32_reg_lsl2(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldr", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(2)
        ),
        "ldr",
        [t::w(rt), index(rn, rm, ext, Some(2))]
    )
}

/// `LDRSH Xt, [Xn|SP, Rm, <ext> #1]`.
pub(crate) fn enc_ldrsh_reg_lsl1(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrsh", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(1)
        ),
        "ldrsh",
        [t::x(rt), index(rn, rm, ext, Some(1))]
    )
}

/// `LDRH Wt, [Xn|SP, Rm, <ext> #1]`.
pub(crate) fn enc_ldrh_reg_lsl1(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrh", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(1)
        ),
        "ldrh",
        [t::w(rt), index(rn, rm, ext, Some(1))]
    )
}

/// `LDRSB Xt, [Xn|SP, Rm, <ext>]`.
pub(crate) fn enc_ldrsb_reg(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrsb", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            None
        ),
        "ldrsb",
        [t::x(rt), index(rn, rm, ext, None)]
    )
}

/// `LDRB Wt, [Xn|SP, Rm, <ext>]`.
pub(crate) fn enc_ldrb_reg(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("ldrb", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            None
        ),
        "ldrb",
        [t::w(rt), index(rn, rm, ext, None)]
    )
}

/// `STR Xt, [Xn|SP, Rm, <ext> #3]`.
pub(crate) fn enc_str_reg_lsl3(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("str", &[X, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(3)
        ),
        "str",
        [t::x(rt), index(rn, rm, ext, Some(3))]
    )
}

/// `STR Wt, [Xn|SP, Rm, <ext> #2]`.
pub(crate) fn enc_str32_reg_lsl2(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("str", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(2)
        ),
        "str",
        [t::w(rt), index(rn, rm, ext, Some(2))]
    )
}

/// `STRH Wt, [Xn|SP, Rm, <ext> #1]`.
pub(crate) fn enc_strh_reg_lsl1(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("strh", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            Some(1)
        ),
        "strh",
        [t::w(rt), index(rn, rm, ext, Some(1))]
    )
}

/// `STRB Wt, [Xn|SP, Rm, <ext>]`.
pub(crate) fn enc_strb_reg(rt: Reg, rn: Reg, rm: Reg, ext: IndexExt) -> Insn {
    insn!(
        enc_reg_offset(
            const { tb::form("strb", &[W, MemReg]) },
            rt,
            rn,
            rm,
            ext,
            None
        ),
        "strb",
        [t::w(rt), index(rn, rm, ext, None)]
    )
}

/// `LDRH <Wt>, [<Xn|SP>, #imm]` -- 16-bit load zero-extended into
/// `Wt` (which clears the high 32 bits of `Xt`), immediate offset
/// scaled by 2. Used by [`LoadKind::U16`](crate::badc_codegen::ir::LoadKind::U16) for `unsigned short` lvalue
/// reads. Encoding: opc=01 (load), size=01.
pub(crate) fn enc_ldrh_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDRH, rt.0, rn, LDRH.scaled(imm))
}

/// `STRH <Wt>, [<Xn|SP>, #imm]` -- 16-bit store (low half of `Wt`),
/// immediate offset scaled by 2. Companion to
/// [`enc_ldrh_imm`] for the `StoreKind::I16` lowering.
pub(crate) fn enc_strh_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STRH, rt.0, rn, STRH.scaled(imm))
}

/// `LDRB <Wt>, [<Xn|SP>, #imm]` -- byte load, zero-extended into a
/// 32-bit register (which on AArch64 means the high 32 bits of the
/// 64-bit register are also cleared).
pub(crate) fn enc_ldrb_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(LDRB, rt.0, rn, LDRB.scaled(imm))
}

/// `STRB <Wt>, [<Xn|SP>, #imm]` -- byte store. Stores the low 8 bits
/// of `Wt` and ignores the rest.
pub(crate) fn enc_strb_imm(rt: Reg, rn: Reg, imm: u32) -> Insn {
    enc_mem(STRB, rt.0, rn, STRB.scaled(imm))
}

// ---- Ordered and atomic accesses (ARM ARM C6.2): load-acquire and
//      store-release registers, the RCpc load-acquire (FEAT_LRCPC) and
//      the LSE read-modify-writes and compare-exchange (FEAT_LSE), all in
//      the ARMv8.4-A baseline. `width` selects the access size variant
//      (B / H / W / X).

/// An LSE atomic memory operation (ARM ARM C6.2, FEAT_LSE).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LseOp {
    /// `LDADD`: add.
    Add,
    /// `LDCLR`: clear the operand's bits, an and with its complement.
    Clr,
    /// `LDEOR`: exclusive or.
    Eor,
    /// `LDSET`: set the operand's bits, an or.
    Set,
    Smax,
    Smin,
    Umax,
    Umin,
    /// `SWP`: exchange.
    Swp,
}

/// `LD<op>{A}{L}{B,H} <Ws>, <Wt>, [<Xn|SP>]`, `SWP{A}{L}{B,H}` and the X
/// forms -- combine the `width`-byte memory at `rn` with `rs` and load
/// its prior contents, zero-extended, into `rt`. `acq` / `rel` select the
/// acquire and release forms; a load into the zero register does not
/// acquire.
pub(crate) fn enc_lse(
    op: LseOp,
    acq: bool,
    rel: bool,
    rs: Reg,
    rt: Reg,
    rn: Reg,
    width: u8,
) -> Insn {
    let (wide, w) = (width == 8, width_slot(width));
    // A load into the zero register that does not acquire is the
    // `ST<op>` alias.
    if rt == Reg::XZR && !acq && op != LseOp::Swp {
        let f = LSE_STORE_FORMS[op as usize][usize::from(rel)][w];
        return insn!(
            regs(f, [rs.0, rn.0]),
            f.mnemonic,
            [t::r(rs, wide), t::mem(rn, 0)]
        );
    }
    let f = LSE_LOAD_FORMS[op as usize][ordering(acq, rel)][w];
    let word = regs(f, [rs.0, rt.0, rn.0]);
    insn!(
        word,
        f.mnemonic,
        [t::r(rs, wide), t::r(rt, wide), t::mem(rn, 0)]
    )
}

/// The `LD<op>` and `SWP` mnemonics by [`LseOp`], [`ordering`] and
/// size suffix (`b`, `h`, none).
const LSE_LOADS: [[[&str; 3]; 4]; 9] = [
    [
        ["ldaddb", "ldaddh", "ldadd"],
        ["ldaddab", "ldaddah", "ldadda"],
        ["ldaddalb", "ldaddalh", "ldaddal"],
        ["ldaddlb", "ldaddlh", "ldaddl"],
    ],
    [
        ["ldclrb", "ldclrh", "ldclr"],
        ["ldclrab", "ldclrah", "ldclra"],
        ["ldclralb", "ldclralh", "ldclral"],
        ["ldclrlb", "ldclrlh", "ldclrl"],
    ],
    [
        ["ldeorb", "ldeorh", "ldeor"],
        ["ldeorab", "ldeorah", "ldeora"],
        ["ldeoralb", "ldeoralh", "ldeoral"],
        ["ldeorlb", "ldeorlh", "ldeorl"],
    ],
    [
        ["ldsetb", "ldseth", "ldset"],
        ["ldsetab", "ldsetah", "ldseta"],
        ["ldsetalb", "ldsetalh", "ldsetal"],
        ["ldsetlb", "ldsetlh", "ldsetl"],
    ],
    [
        ["ldsmaxb", "ldsmaxh", "ldsmax"],
        ["ldsmaxab", "ldsmaxah", "ldsmaxa"],
        ["ldsmaxalb", "ldsmaxalh", "ldsmaxal"],
        ["ldsmaxlb", "ldsmaxlh", "ldsmaxl"],
    ],
    [
        ["ldsminb", "ldsminh", "ldsmin"],
        ["ldsminab", "ldsminah", "ldsmina"],
        ["ldsminalb", "ldsminalh", "ldsminal"],
        ["ldsminlb", "ldsminlh", "ldsminl"],
    ],
    [
        ["ldumaxb", "ldumaxh", "ldumax"],
        ["ldumaxab", "ldumaxah", "ldumaxa"],
        ["ldumaxalb", "ldumaxalh", "ldumaxal"],
        ["ldumaxlb", "ldumaxlh", "ldumaxl"],
    ],
    [
        ["lduminb", "lduminh", "ldumin"],
        ["lduminab", "lduminah", "ldumina"],
        ["lduminalb", "lduminalh", "lduminal"],
        ["lduminlb", "lduminlh", "lduminl"],
    ],
    [
        ["swpb", "swph", "swp"],
        ["swpab", "swpah", "swpa"],
        ["swpalb", "swpalh", "swpal"],
        ["swplb", "swplh", "swpl"],
    ],
];

/// The `ST<op>` mnemonics by [`LseOp`], release and size suffix (`b`, `h`, none).
const LSE_STORES: [[[&str; 3]; 2]; 8] = [
    [
        ["staddb", "staddh", "stadd"],
        ["staddlb", "staddlh", "staddl"],
    ],
    [
        ["stclrb", "stclrh", "stclr"],
        ["stclrlb", "stclrlh", "stclrl"],
    ],
    [
        ["steorb", "steorh", "steor"],
        ["steorlb", "steorlh", "steorl"],
    ],
    [
        ["stsetb", "stseth", "stset"],
        ["stsetlb", "stsetlh", "stsetl"],
    ],
    [
        ["stsmaxb", "stsmaxh", "stsmax"],
        ["stsmaxlb", "stsmaxlh", "stsmaxl"],
    ],
    [
        ["stsminb", "stsminh", "stsmin"],
        ["stsminlb", "stsminlh", "stsminl"],
    ],
    [
        ["stumaxb", "stumaxh", "stumax"],
        ["stumaxlb", "stumaxlh", "stumaxl"],
    ],
    [
        ["stuminb", "stuminh", "stumin"],
        ["stuminlb", "stuminlh", "stuminl"],
    ],
];

/// Resolve one operation per constant. Combining all the catalog searches
/// into one evaluation exceeds the compiler's constant evaluation budget.
const fn lse_forms<const N: usize>(names: [[&str; 3]; N], regs: usize) -> [[&'static Form; 4]; N] {
    let mut forms = [[ADD_REG; 4]; N];
    let mut i = 0;
    while i < N {
        forms[i] = by_width(names[i], regs);
        i += 1;
    }
    forms
}

const LSE_LOAD_FORMS: [[[&Form; 4]; 4]; LSE_LOADS.len()] = [
    const { lse_forms(LSE_LOADS[0], 2) },
    const { lse_forms(LSE_LOADS[1], 2) },
    const { lse_forms(LSE_LOADS[2], 2) },
    const { lse_forms(LSE_LOADS[3], 2) },
    const { lse_forms(LSE_LOADS[4], 2) },
    const { lse_forms(LSE_LOADS[5], 2) },
    const { lse_forms(LSE_LOADS[6], 2) },
    const { lse_forms(LSE_LOADS[7], 2) },
    const { lse_forms(LSE_LOADS[8], 2) },
];

const LSE_STORE_FORMS: [[[&Form; 4]; 2]; LSE_STORES.len()] = [
    const { lse_forms(LSE_STORES[0], 1) },
    const { lse_forms(LSE_STORES[1], 1) },
    const { lse_forms(LSE_STORES[2], 1) },
    const { lse_forms(LSE_STORES[3], 1) },
    const { lse_forms(LSE_STORES[4], 1) },
    const { lse_forms(LSE_STORES[5], 1) },
    const { lse_forms(LSE_STORES[6], 1) },
    const { lse_forms(LSE_STORES[7], 1) },
];

/// The `CAS` mnemonics by [`ordering`] and size suffix (`b`, `h`, none).
const CAS: [[&str; 3]; 4] = [
    ["casb", "cash", "cas"],
    ["casab", "casah", "casa"],
    ["casalb", "casalh", "casal"],
    ["caslb", "caslh", "casl"],
];
const CAS_FORMS: [[&Form; 4]; 4] = [
    by_width(CAS[0], 2),
    by_width(CAS[1], 2),
    by_width(CAS[2], 2),
    by_width(CAS[3], 2),
];

/// The byte, halfword, word and doubleword forms of `names` (the `b`, `h`
/// and unsuffixed mnemonics) over `regs` registers of the access size and
/// a base register.
const fn by_width(names: [&str; 3], regs: usize) -> [&'static Form; 4] {
    let (w, x): (&[tb::A64Op], &[tb::A64Op]) = match regs {
        1 => (&[W, Mem], &[X, Mem]),
        _ => (&[W, W, Mem], &[X, X, Mem]),
    };
    [
        tb::form(names[0], w),
        tb::form(names[1], w),
        tb::form(names[2], w),
        tb::form(names[2], x),
    ]
}

/// The index of a `width`-byte access in [`by_width`]'s forms.
fn width_slot(width: u8) -> usize {
    width.trailing_zeros() as usize
}

/// The ordering suffix of an acquire / release access: none, `a`, `al`, `l`.
fn ordering(acq: bool, rel: bool) -> usize {
    match (acq, rel) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }
}

const LDAPR: [&Form; 4] = by_width(["ldaprb", "ldaprh", "ldapr"], 1);
const LDAR: [&Form; 4] = by_width(["ldarb", "ldarh", "ldar"], 1);
const STLR: [&Form; 4] = by_width(["stlrb", "stlrh", "stlr"], 1);

/// `CAS{A}{L}{B,H} <Ws>, <Wt>, [<Xn|SP>]` and the X form -- compare the
/// `width`-byte memory at `rn` with `rs`, store `rt` on a match, and load
/// the prior contents, zero-extended, into `rs` (FEAT_LSE).
pub(crate) fn enc_cas(acq: bool, rel: bool, rs: Reg, rt: Reg, rn: Reg, width: u8) -> Insn {
    let f = CAS_FORMS[ordering(acq, rel)][width_slot(width)];
    let wide = width == 8;
    insn!(
        regs(f, [rs.0, rt.0, rn.0]),
        f.mnemonic,
        [t::r(rs, wide), t::r(rt, wide), t::mem(rn, 0)]
    )
}

/// `CASP{A}{L} <Xs>, <X(s+1)>, <Xt>, <X(t+1)>, [<Xn|SP>]` -- compare and
/// swap a pair of 64-bit registers (LSE): `rs` and `rt` are even, the
/// pair at `rs` the comparand and then the prior contents, the pair at
/// `rt` the replacement.
pub(crate) fn enc_casp(acq: bool, rel: bool, rs: Reg, rt: Reg, rn: Reg) -> Insn {
    const CASP: [&Form; 4] = {
        let pair: &[tb::A64Op] = &[X, X, X, X, Mem];
        let names = ["casp", "caspa", "caspal", "caspl"];
        [
            tb::form(names[0], pair),
            tb::form(names[1], pair),
            tb::form(names[2], pair),
            tb::form(names[3], pair),
        ]
    };
    let f = CASP[ordering(acq, rel)];
    insn!(
        regs(f, [rs.0, rs.0 + 1, rt.0, rt.0 + 1, rn.0]),
        f.mnemonic,
        [
            t::x(rs),
            t::x(Reg(rs.0 + 1)),
            t::x(rt),
            t::x(Reg(rt.0 + 1)),
            t::mem(rn, 0),
        ]
    )
}

/// `LDAPR{B,H} <Wt>, [<Xn|SP>]` / `LDAPR <Xt>, [<Xn|SP>]` -- load-acquire
/// RCpc register of `width` bytes, zero-extended (FEAT_LRCPC).
pub(crate) fn enc_ldapr(rt: Reg, rn: Reg, width: u8) -> Insn {
    insn!(
        regs(LDAPR[width_slot(width)], [rt.0, rn.0]),
        LDAPR[width_slot(width)].mnemonic,
        [t::r(rt, width == 8), t::mem(rn, 0)]
    )
}

/// `LDAR{B,H} <Wt>, [<Xn|SP>]` / `LDAR <Wt|Xt>, [<Xn|SP>]` --
/// load-acquire register of `width` bytes, zero-extended. No offset.
pub(crate) fn enc_ldar(rt: Reg, rn: Reg, width: u8) -> Insn {
    insn!(
        regs(LDAR[width_slot(width)], [rt.0, rn.0]),
        LDAR[width_slot(width)].mnemonic,
        [t::r(rt, width == 8), t::mem(rn, 0)]
    )
}

/// `STLR{B,H} <Wt>, [<Xn|SP>]` / `STLR <Wt|Xt>, [<Xn|SP>]` --
/// store-release register of `width` bytes. No offset.
pub(crate) fn enc_stlr(rt: Reg, rn: Reg, width: u8) -> Insn {
    insn!(
        regs(STLR[width_slot(width)], [rt.0, rn.0]),
        STLR[width_slot(width)].mnemonic,
        [t::r(rt, width == 8), t::mem(rn, 0)]
    )
}

/// `CCMP <Xn>, <Xm>, #<nzcv>, <cond>` -- conditional compare (register),
/// 64-bit. When `cond` holds, compare `Xn` with `Xm`; otherwise set the
/// flags directly from `nzcv`. Used to fuse a two-word equality test.
pub(crate) fn enc_ccmp(rn: Reg, rm: Reg, nzcv: u8, cond: Cond) -> Insn {
    insn!(
        {
            let f = const { tb::form("ccmp", &[X, X, Imm, tb::A64Op::Cond]) };
            let ops = [
                g(f, rn),
                g(f, rm),
                Opnd::Imm((nzcv & 0xF).into()),
                Opnd::Cond(cond as u8),
            ];
            tb::place(f, &ops)
        },
        "ccmp",
        [
            t::x(rn),
            t::x(rm),
            t::imm((nzcv & 0xF).into()),
            t::cond(cond),
        ]
    )
}

// ---- Loads / stores (unscaled 9-bit signed offset). Used for negative
//      stack-frame offsets (locals at fp - N*8).

/// `LDUR <Xt>, [<Xn|SP>, #imm]` -- unscaled 9-bit signed offset.
/// Range `[-256, 255]`. Locals sit at `fp - 8`, `fp - 16`, ... so we
/// reach for this whenever `LDR`'s unsigned scaled form can't fit
/// the negative offset.
pub(crate) fn enc_ldur(rt: Reg, rn: Reg, imm: i32) -> Insn {
    enc_mem(LDR_X, rt.0, rn, LDR_X.unscaled(imm))
}

/// `STUR <Xt>, [<Xn|SP>, #imm]` -- unscaled 9-bit signed offset.
/// Mirror of [`enc_ldur`].
#[cfg(test)]
pub(crate) fn enc_stur(rt: Reg, rn: Reg, imm: i32) -> Insn {
    enc_mem(STR_X, rt.0, rn, STR_X.unscaled(imm))
}

// ---- Pre-/post-indexed loads & stores. The c5 VM stack push/pop
//      compiles to these because they update sp in the same instruction.

/// `STR <Xt>, [<Xn|SP>, #imm]!` -- pre-indexed store with writeback.
/// Use with `imm = -16` for the accumulator push: store
/// accumulator and bump sp down by 16 bytes (the VM stack stays
/// 16-byte aligned even for 8-byte pushes so calls into libc
/// satisfy AAPCS64).
pub(crate) fn enc_str_pre(rt: Reg, rn: Reg, imm: i32) -> Insn {
    let off = STR_X.pre_indexed(imm.into());
    enc_mem(
        STR_X,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("str-pre imm: {imm} out of range")),
    )
}

/// `LDR <Xt>, [<Xn|SP>], #imm` -- post-indexed load with writeback.
/// Mirror for VM pop.
pub(crate) fn enc_ldr_post(rt: Reg, rn: Reg, imm: i32) -> Insn {
    let off = LDR_X.post_indexed(imm.into());
    enc_mem(
        LDR_X,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("ldr-post imm: {imm} out of range")),
    )
}

/// `LDR <Wt>, [<Xn|SP>], #imm` / `LDRH` / `LDRB` -- post-indexed load of `width` 4, 2 or 1.
pub(crate) fn enc_ldr_w_post(width: u8, rt: Reg, rn: Reg, imm: i32) -> Insn {
    let op = [LDRB, LDRH, LDR_W][usize::from(width / 2).min(2)];
    let off = op.post_indexed(imm.into());
    enc_mem(
        op,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("ldr-post imm: {imm} out of range")),
    )
}

/// `STR <Wt>, [<Xn|SP>], #imm` / `STRH` / `STRB` -- post-indexed store of `width` 4, 2 or 1.
pub(crate) fn enc_str_w_post(width: u8, rt: Reg, rn: Reg, imm: i32) -> Insn {
    let op = [STRB, STRH, STR_W][usize::from(width / 2).min(2)];
    let off = op.post_indexed(imm.into());
    enc_mem(
        op,
        rt.0,
        rn,
        off.unwrap_or_else(|| panic!("str-post imm: {imm} out of range")),
    )
}
