//! AArch64 inline asm under the interpreter: the integer instructions on the
//! general registers, over the operand registers the native lowering assigns,
//! the condition flags, branches within the template, the loads and stores of
//! one general register or a pair, and `fmov` on the scalar
//! SIMD / FP registers. Each instruction is first encoded as the native
//! lowering encodes it, so the interpreter refuses what that refuses, with
//! its diagnostic. Other branches, the vector instructions and the system
//! registers but CTR_EL0 are refused rather than mis-modeled.

use alloc::format;

use crate::badc_codegen::aarch64::asm::{
    AsmOpndA64, MemBase, assign_operand_regs, branch_cond, parse_template, sysop_base, sysreg_field,
};
use crate::badc_codegen::aarch64::emit::AsmOperands;
use crate::badc_codegen::aarch64::encode::vfp_expand_imm;
use crate::badc_codegen::aarch64::table;
use crate::badc_codegen::asm::bind_label;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{AsmBlock, AsmConstraint, ValueId};

use super::{Frame, Memory, load_from_memory, store_to_memory, width_load_kind, width_store_kind};

fn refused(what: &str) -> C5Error {
    C5Error::Runtime(format!(
        "inline asm: {what} is not supported under --interp"
    ))
}

/// CTR_EL0 as `mrs` reads it: 64-byte cache lines (DminLine = IminLine = 4).
const CTR_EL0: u64 = 0x8444_C004;

/// Hints, barriers and prefetches: no effect on the registers or memory.
const NO_OPS: &[&str] = &[
    "nop", "yield", "isb", "dmb", "dsb", "sev", "sevl", "wfe", "wfi", "csdb", "sb", "ssbb",
    "pssbb", "prfm", "prfum",
];

/// Whether an encoded instruction is a hint (`nop`, `yield`, `wfe`, `wfi`,
/// `sev`, `sevl`, `csdb`) or a barrier (`clrex`, `dsb`, `dmb`, `isb`, `sb`),
/// which the parser emits as words.
fn is_hint(word: u32) -> bool {
    let hint = word & 0xffff_f01f == 0xd503_201f && matches!((word >> 5) & 0x7f, 0..=5 | 20);
    let barrier = matches!(
        word & 0xffff_f0ff,
        0xd503_305f | 0xd503_309f | 0xd503_30bf | 0xd503_30df | 0xd503_30ff
    );
    hint || barrier
}

/// Refuse collected instruction bytes unless they are whole hint or
/// barrier words.
fn check_words(bytes: &mut alloc::vec::Vec<u8>) -> Result<(), C5Error> {
    let words = bytes.chunks(4);
    if !bytes.len().is_multiple_of(4)
        || words
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .any(|w| !is_hint(w))
    {
        return Err(refused(
            "an instruction word other than a hint or a barrier",
        ));
    }
    bytes.clear();
    Ok(())
}

/// The register files: `x[31]` is the zero register, `v` the 128-bit SIMD /
/// FP registers, `nzcv` the condition flags in their NZCV bit order.
struct Regs {
    x: [u64; 32],
    v: [u128; 32],
    nzcv: u8,
}

impl Regs {
    fn read(&self, r: usize, is64: bool) -> u64 {
        if is64 {
            self.x[r]
        } else {
            self.x[r] & 0xffff_ffff
        }
    }

    fn write(&mut self, r: usize, is64: bool, v: u64) {
        if r != 31 {
            self.x[r] = if is64 { v } else { v & 0xffff_ffff };
        }
    }
}

struct Model<'a, 'f> {
    asm: &'a AsmBlock,
    op_reg: &'a [Option<u8>],
    frame: &'a Frame<'f>,
    args: &'a [ValueId],
}

impl Model<'_, '_> {
    /// Whether operand `idx` is a memory operand (`m`, `Q`), whose register
    /// holds the object's address.
    fn is_mem(&self, idx: u8) -> bool {
        let op = self.asm.operands.get(idx as usize);
        matches!(
            op.map(|o| o.constraint),
            Some(AsmConstraint::Mem | AsmConstraint::MemBase)
        )
    }

    /// Whether `o` is an immediate: written, or an operand with no register,
    /// whose constant the lowering prints in its place.
    fn is_imm(&self, o: Option<&AsmOpndA64>) -> bool {
        match o {
            Some(AsmOpndA64::Imm(_) | AsmOpndA64::RefConst(_)) => true,
            Some(&AsmOpndA64::Ref { idx, .. }) => self.op_reg.get(idx as usize) == Some(&None),
            _ => false,
        }
    }

    /// A general-register operand: its slot and whether it is the X view.
    fn gpr(&self, o: Option<&AsmOpndA64>) -> Result<(usize, bool), C5Error> {
        match o {
            Some(&AsmOpndA64::Ref { idx, is64 }) => {
                let r = self.op_reg.get(idx as usize).copied().flatten();
                let r = r.ok_or_else(|| refused("a non-register operand in a register slot"))?;
                let width = self.asm.operands[idx as usize].width;
                Ok((r as usize, is64.unwrap_or(width == 8)))
            }
            Some(&AsmOpndA64::Reg {
                num,
                is64,
                sp: false,
            }) => Ok((num as usize, is64)),
            Some(AsmOpndA64::Reg { sp: true, .. }) => Err(refused("the stack pointer")),
            _ => Err(refused("this operand")),
        }
    }

    /// An immediate operand's value.
    fn imm(&self, o: Option<&AsmOpndA64>) -> Result<u64, C5Error> {
        match o {
            Some(&AsmOpndA64::Imm(v)) => Ok(v as u64),
            Some(&(AsmOpndA64::RefConst(idx) | AsmOpndA64::Ref { idx, .. })) if self.is_imm(o) => {
                Ok(self.frame.regs[self.args[idx as usize] as usize] as u64)
            }
            _ => Err(refused("this immediate")),
        }
    }

    /// The register a memory base names, and its value.
    fn base(&self, g: &Regs, base: MemBase) -> Result<(usize, u64), C5Error> {
        let r = match base {
            MemBase::Reg(31) => return Err(refused("the stack pointer")),
            MemBase::Reg(n) => n as usize,
            MemBase::Ref(idx) => self.gpr(Some(&AsmOpndA64::Ref { idx, is64: None }))?.0,
        };
        Ok((r, g.x[r]))
    }

    /// The address the memory operand at `ops` names, and the base register
    /// a pre- or post-indexed form writes back with its new value.
    fn address(
        &self,
        g: &Regs,
        ops: &[AsmOpndA64],
    ) -> Result<(u64, Option<(usize, u64)>), C5Error> {
        Ok(match ops {
            [AsmOpndA64::Ref { idx, .. }] if self.is_mem(*idx) => {
                (self.base(g, MemBase::Ref(*idx))?.1, None)
            }
            [AsmOpndA64::Mem { base, off, pre }] => {
                let (r, b) = self.base(g, *base)?;
                let at = b.wrapping_add(*off as u64);
                (at, pre.then_some((r, at)))
            }
            [
                AsmOpndA64::Mem {
                    base,
                    off: 0,
                    pre: false,
                },
                post,
            ] if self.is_imm(Some(post)) => {
                let (r, b) = self.base(g, *base)?;
                (b, Some((r, b.wrapping_add(self.imm(Some(post))?))))
            }
            [
                AsmOpndA64::MemReg {
                    base,
                    index,
                    option,
                    shift,
                },
            ] => {
                let (_, b) = self.base(g, *base)?;
                let (_, i) = self.base(g, *index)?;
                let i = extend(*option, i) << shift.unwrap_or(0);
                (b.wrapping_add(i), None)
            }
            _ => return Err(refused("this memory operand")),
        })
    }

    /// The flexible second operand at `ops[i..]`: an immediate with an
    /// optional `lsl`, or a register with an optional shift or extend,
    /// read at the operation's width.
    fn operand2(&self, g: &Regs, ops: &[AsmOpndA64], i: usize, is64: bool) -> Result<u64, C5Error> {
        let bits = if is64 { 64 } else { 32 };
        let (v, reg) = match ops.get(i) {
            o if self.is_imm(o) => (self.imm(o)?, false),
            o => {
                let (r, x) = self.gpr(o)?;
                (g.read(r, x), true)
            }
        };
        let v = match ops.get(i + 1) {
            None => v,
            Some(&AsmOpndA64::Lsl(n)) => v << (n % 64),
            Some(&AsmOpndA64::Shift { kind, amount }) if reg => {
                shift(kind, v, u32::from(amount), bits)
            }
            Some(&AsmOpndA64::Extend { option, amount }) if reg => extend(option, v) << amount,
            Some(_) => return Err(refused("this operand modifier")),
        };
        Ok(truncate(v, is64))
    }
}

fn truncate(v: u64, is64: bool) -> u64 {
    if is64 { v } else { v & 0xffff_ffff }
}

/// Sign-extend the low `bits` of `v`.
fn sext(v: u64, bits: u32) -> u64 {
    if bits >= 64 {
        v
    } else {
        (((v << (64 - bits)) as i64) >> (64 - bits)) as u64
    }
}

fn field_mask(width: u32) -> u64 {
    if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

/// A shift of `v` within `bits`: `kind` 0 lsl, 1 lsr, 2 asr, 3 ror.
fn shift(kind: u8, v: u64, amount: u32, bits: u32) -> u64 {
    let n = amount % bits;
    let v = v & field_mask(bits);
    let r = match kind {
        0 => v << n,
        1 => v >> n,
        2 => (sext(v, bits) as i64 >> n) as u64,
        _ if n == 0 => v,
        _ => (v >> n) | (v << (bits - n)),
    };
    r & field_mask(bits)
}

/// An extended-register operand: `option` 0..3 zero-extends a byte, half,
/// word or doubleword, 4..7 sign-extends one.
fn extend(option: u8, v: u64) -> u64 {
    let bits = 8u32 << (option & 3);
    if option & 4 != 0 {
        sext(v, bits)
    } else {
        v & field_mask(bits)
    }
}

/// The bitfield move family (`ubfm`, `sbfm`, `bfm`) that every bitfield
/// alias reduces to: `dst` is the destination's prior value for `bfm`.
fn bitfield_move(kind: &str, dst: u64, src: u64, immr: u32, imms: u32, bits: u32) -> u64 {
    let (lsb, width, insert) = if imms >= immr {
        (immr, imms - immr + 1, false)
    } else {
        (bits - immr, imms + 1, true)
    };
    let field = if insert {
        src & field_mask(width)
    } else {
        (src >> lsb) & field_mask(width)
    };
    let r = match (kind, insert) {
        ("bfm", true) => (dst & !(field_mask(width) << lsb)) | (field << lsb),
        ("bfm", false) => (dst & !field_mask(width)) | field,
        ("sbfm", true) => sext(field, width) << lsb,
        ("sbfm", false) => sext(field, width),
        (_, true) => field << lsb,
        _ => field,
    };
    r & field_mask(bits)
}

/// Rewrite a bitfield alias into its `(kind, immr, imms)` move form.
fn bitfield_alias(m: &str, lsb: u32, width: u32, bits: u32) -> Option<(&'static str, u32, u32)> {
    let ext = (lsb + width - 1, (bits - lsb) % bits, width - 1);
    Some(match m {
        "ubfx" => ("ubfm", lsb, ext.0),
        "sbfx" => ("sbfm", lsb, ext.0),
        "bfxil" => ("bfm", lsb, ext.0),
        "ubfiz" => ("ubfm", ext.1, ext.2),
        "sbfiz" => ("sbfm", ext.1, ext.2),
        "bfi" => ("bfm", ext.1, ext.2),
        _ => return None,
    })
}

/// Evaluate one AArch64 inline asm statement on the interpreter's state.
pub(super) fn run(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    asm: &AsmBlock,
    args: &[ValueId],
    site: ValueId,
) -> Result<(), C5Error> {
    let text = core::str::from_utf8(&asm.template).map_err(|_| refused("a non-UTF8 template"))?;
    let insns = parse_template(text.as_bytes()).map_err(C5Error::Runtime)?;
    let op_reg = assign_operand_regs(
        &asm.operands,
        asm.clobber_regs,
        asm.clobber_fp_regs,
        asm.late_clobbers,
        0xffff,
        &|i| {
            args.get(i)
                .and_then(|&a| crate::badc_codegen::asm::asm_operand_const(frame.func, a))
        },
    )
    .map_err(C5Error::Runtime)?;
    for op in &asm.operands {
        match op.constraint {
            AsmConstraint::Fp => return Err(refused("a SIMD / FP register operand")),
            AsmConstraint::Flags(_) => return Err(refused("a condition-flag output")),
            _ => {}
        }
    }
    let mut g = Regs {
        x: [0; 32],
        v: [0; 32],
        nzcv: 0,
    };
    // A memory operand's register holds the object's address, an output's
    // as well: the template reads and writes the object through it.
    let in_memory = |c| matches!(c, AsmConstraint::Mem | AsmConstraint::MemBase);
    for (i, op) in asm.operands.iter().enumerate() {
        let Some(r) = op_reg[i] else { continue };
        let r = r as usize;
        if matches!(op.constraint, AsmConstraint::Bound(_))
            || in_memory(op.constraint)
            || !op.is_output
            || (op.is_rw && op.value)
        {
            g.x[r] = frame.regs[args[i] as usize] as u64;
        } else if op.is_rw {
            let addr = super::host_index(frame.regs[args[i] as usize]);
            g.x[r] = load_from_memory(mem, addr, width_load_kind(op.width))? as u64;
        }
    }
    let native = AsmOperands::new(asm, args, frame.func, op_reg.clone());
    let model = Model {
        asm,
        op_reg: &op_reg,
        frame,
        args,
    };
    // Instructions written as bytes or data, or encoded by the parser,
    // collected up to the next mnemonic: only hints and barriers, which
    // change no register, run.
    let mut words: alloc::vec::Vec<u8> = alloc::vec::Vec::new();
    let labels: alloc::vec::Vec<(u32, usize)> = (insns.iter().enumerate())
        .filter_map(|(i, insn)| Some((insn.label_def?, i)))
        .collect();
    let mut pc = 0;
    while let Some(insn) = insns.get(pc) {
        pc += 1;
        let m = insn.mnemonic.as_str();
        let data = match m {
            ".inst" => Some(4),
            _ => crate::badc_codegen::asm::data_directive_width(m, true),
        };
        // A directive of constants arrives as bytes, any other as operands.
        if let Some(w) = data {
            for o in &insn.operands {
                words.extend_from_slice(&model.imm(Some(o))?.to_le_bytes()[..w]);
            }
            words.extend_from_slice(&insn.bytes);
            continue;
        }
        words.extend_from_slice(&insn.bytes);
        if m.is_empty() || !insn.bytes.is_empty() {
            continue;
        }
        check_words(&mut words)?;
        if insn.sym_target.is_some() {
            return Err(refused(&format!("`{m}` to a target outside the template")));
        }
        encodes(&native, m, &insn.operands)?;
        match branch(&model, &g, m, &insn.operands, &labels, pc - 1)? {
            Some(next) => pc = next,
            None => step(&model, mem, &mut g, m, &insn.operands)?,
        }
    }
    check_words(&mut words)?;
    let values = frame.func.asm_output_values(site);
    for (i, op) in asm.operands.iter().enumerate() {
        if op.is_output
            && !matches!(op.constraint, AsmConstraint::Bound(_))
            && !in_memory(op.constraint)
            && let Some(r) = op_reg[i]
        {
            let v = g.x[r as usize] as i64;
            if op.value {
                if let Some(&(_, dst)) = values
                    .iter()
                    .find(|&&(k, d)| k == i && d != crate::badc_codegen::ir::NO_VALUE)
                {
                    frame.regs[dst as usize] = v;
                }
                continue;
            }
            let addr = super::host_index(frame.regs[args[i] as usize]);
            store_to_memory(mem, addr, v, width_store_kind(op.width))?;
        }
    }
    Ok(())
}

/// Encode the instruction as the native lowering does, for its refusal;
/// the forms it resolves outside the instruction table (branches, symbols,
/// label expressions, literal pools) are left to the model.
fn encodes(native: &AsmOperands<'_>, m: &str, ops: &[AsmOpndA64]) -> Result<(), C5Error> {
    use AsmOpndA64::{GotoLabel, Here, ImmExpr, Label, LitPool, MemExpr, MemSymLo12, Sym};
    let outside = |o: &AsmOpndA64| {
        matches!(
            o,
            Label { .. }
                | Here(_)
                | GotoLabel(_)
                | Sym { .. }
                | MemSymLo12 { .. }
                | ImmExpr(_)
                | MemExpr { .. }
                | LitPool(_)
        )
    };
    if ops.iter().any(outside) {
        return Ok(());
    }
    let ops = ops.iter().map(|o| native.conv(o));
    let ops: Result<alloc::vec::Vec<_>, _> = ops.collect();
    ops.and_then(|ops| table::encode(m, &ops))
        .map(|_| ())
        .map_err(C5Error::Runtime)
}

/// A load or store of general registers.
#[derive(Clone, Copy)]
struct Access {
    store: bool,
    /// The bytes each register moves; 0 for the register's width.
    bytes: usize,
    signed: bool,
    pair: bool,
    /// A store-exclusive, which writes its status to a leading register.
    status: bool,
}

const LOAD: Access = Access {
    store: false,
    bytes: 0,
    signed: false,
    pair: false,
    status: false,
};
const STORE: Access = Access {
    store: true,
    ..LOAD
};

fn access(m: &str) -> Option<Access> {
    Some(match m {
        "ldr" | "ldur" | "ldar" | "ldxr" | "ldaxr" => LOAD,
        "ldrb" | "ldurb" | "ldarb" | "ldxrb" | "ldaxrb" => Access { bytes: 1, ..LOAD },
        "ldrh" | "ldurh" | "ldarh" | "ldxrh" | "ldaxrh" => Access { bytes: 2, ..LOAD },
        "ldrsb" | "ldursb" => Access {
            bytes: 1,
            signed: true,
            ..LOAD
        },
        "ldrsh" | "ldursh" => Access {
            bytes: 2,
            signed: true,
            ..LOAD
        },
        "ldrsw" | "ldursw" => Access {
            bytes: 4,
            signed: true,
            ..LOAD
        },
        "ldp" | "ldnp" | "ldxp" | "ldaxp" => Access { pair: true, ..LOAD },
        "ldpsw" => Access {
            bytes: 4,
            signed: true,
            pair: true,
            ..LOAD
        },
        "str" | "stur" | "stlr" => STORE,
        "strb" | "sturb" | "stlrb" => Access { bytes: 1, ..STORE },
        "strh" | "sturh" | "stlrh" => Access { bytes: 2, ..STORE },
        "stxr" | "stlxr" => Access {
            status: true,
            ..STORE
        },
        "stxrb" | "stlxrb" => Access {
            bytes: 1,
            status: true,
            ..STORE
        },
        "stxrh" | "stlxrh" => Access {
            bytes: 2,
            status: true,
            ..STORE
        },
        "stp" | "stnp" => Access {
            pair: true,
            ..STORE
        },
        "stxp" | "stlxp" => Access {
            pair: true,
            status: true,
            ..STORE
        },
        _ => return None,
    })
}

/// A load or store of the registers after a store-exclusive's status; with
/// no other thread running, an exclusive store always succeeds.
fn load_store(
    model: &Model<'_, '_>,
    mem: &mut Memory,
    g: &mut Regs,
    a: Access,
    ops: &[AsmOpndA64],
) -> Result<(), C5Error> {
    let (first, regs) = (usize::from(a.status), 1 + usize::from(a.pair));
    let (at, writeback) = model.address(g, ops.get(first + regs..).unwrap_or_default())?;
    let mut values = [0u64; 2];
    for (k, value) in values.iter_mut().enumerate().take(regs) {
        let (t, is64) = model.gpr(ops.get(first + k))?;
        let bytes = match a.bytes {
            0 if is64 => 8,
            0 => 4,
            n => n,
        };
        let at = super::host_index_u64(at.wrapping_add((k * bytes) as u64));
        if a.store {
            mem.write_checked(at, &g.read(t, is64).to_le_bytes()[..bytes])?;
        } else {
            let mut raw = [0u8; 8];
            raw[..bytes].copy_from_slice(&mem.read_checked(at, bytes)?);
            let v = u64::from_le_bytes(raw);
            *value = truncate(
                if a.signed {
                    sext(v, bytes as u32 * 8)
                } else {
                    v
                },
                is64,
            );
        }
    }
    if !a.store {
        for (k, &v) in values.iter().enumerate().take(regs) {
            let (t, is64) = model.gpr(ops.get(first + k))?;
            g.write(t, is64, v);
        }
    }
    if a.status {
        g.write(model.gpr(ops.first())?.0, false, 0);
    }
    if let Some((r, v)) = writeback {
        g.write(r, true, v);
    }
    Ok(())
}

/// `AddWithCarry` (Arm ARM): the sum within `bits` and its NZCV.
fn add_with_carry(x: u64, y: u64, carry: bool, bits: u32) -> (u64, u8) {
    let mask = field_mask(bits);
    let wide = u128::from(x & mask) + u128::from(y & mask) + u128::from(carry);
    let r = wide as u64 & mask;
    let sign = |v: u64| (v >> (bits - 1)) & 1 != 0;
    let overflow = sign(x) == sign(y) && sign(r) != sign(x);
    (r, nzcv(sign(r), r == 0, wide >> bits != 0, overflow))
}

/// The flags of a logical operation's result: N and Z, C and V clear.
fn logic_flags(r: u64, bits: u32) -> u8 {
    let r = r & field_mask(bits);
    nzcv((r >> (bits - 1)) & 1 != 0, r == 0, false, false)
}

fn nzcv(n: bool, z: bool, c: bool, v: bool) -> u8 {
    (u8::from(n) << 3) | (u8::from(z) << 2) | (u8::from(c) << 1) | u8::from(v)
}

/// `ConditionHolds` (Arm ARM) for the 4-bit condition `cond`.
fn holds(flags: u8, cond: u8) -> bool {
    let (n, z, c, v) = (
        flags & 8 != 0,
        flags & 4 != 0,
        flags & 2 != 0,
        flags & 1 != 0,
    );
    let r = match cond >> 1 {
        0 => z,
        1 => c,
        2 => n,
        3 => v,
        4 => c && !z,
        5 => n == v,
        6 => n == v && !z,
        _ => true,
    };
    if cond & 1 == 1 && cond != 15 { !r } else { r }
}

/// Run `m` if it reads or writes the condition flags; false if it does not.
fn flags(
    model: &Model<'_, '_>,
    g: &mut Regs,
    m: &str,
    ops: &[AsmOpndA64],
) -> Result<bool, C5Error> {
    const OPS: &[&str] = &[
        "cmp", "cmn", "tst", "adds", "subs", "ands", "bics", "negs", "adc", "adcs", "sbc", "sbcs",
        "ngc", "ngcs", "ccmp", "ccmn", "csel", "csinc", "csinv", "csneg", "cset", "csetm",
    ];
    if !OPS.contains(&m) {
        return Ok(false);
    }
    let (first, is64) = model.gpr(ops.first())?;
    let bits = if is64 { 64 } else { 32 };
    let reg = |i: usize| -> Result<u64, C5Error> {
        let (r, x) = model.gpr(ops.get(i))?;
        Ok(g.read(r, x))
    };
    let op2 = |i: usize| model.operand2(g, ops, i, is64);
    let cond = |i: usize| match ops.get(i) {
        Some(&AsmOpndA64::Cond(c)) => Ok(holds(g.nzcv, c)),
        _ => Err(refused(&format!("`{m}` without a condition"))),
    };
    let carry = g.nzcv & 2 != 0;
    let sum = |x: u64, y: u64, c: bool| add_with_carry(x, y, c, bits);
    let both = |(r, f): (u64, u8)| (Some(r), Some(f));
    let (value, nzcv) = match m {
        "cmp" => (None, Some(sum(reg(0)?, !op2(1)?, true).1)),
        "cmn" => (None, Some(sum(reg(0)?, op2(1)?, false).1)),
        "tst" => (None, Some(logic_flags(reg(0)? & op2(1)?, bits))),
        "adds" => both(sum(reg(1)?, op2(2)?, false)),
        "subs" => both(sum(reg(1)?, !op2(2)?, true)),
        "negs" => both(sum(0, !op2(1)?, true)),
        "ands" | "bics" => {
            let y = op2(2)?;
            let r = reg(1)? & if m == "ands" { y } else { !y };
            (Some(r), Some(logic_flags(r, bits)))
        }
        "adc" | "adcs" => both(sum(reg(1)?, reg(2)?, carry)),
        "sbc" | "sbcs" => both(sum(reg(1)?, !reg(2)?, carry)),
        "ngc" | "ngcs" => both(sum(0, !reg(1)?, carry)),
        "ccmp" | "ccmn" => {
            let f = if !cond(3)? {
                model.imm(ops.get(2))? as u8 & 15
            } else {
                // The register or `#imm5` takes no shift: `#nzcv` follows it.
                let y = model.operand2(g, &ops[..2], 1, is64)?;
                if m == "ccmp" {
                    sum(reg(0)?, !y, true).1
                } else {
                    sum(reg(0)?, y, false).1
                }
            };
            (None, Some(f))
        }
        "cset" | "csetm" => {
            let on = cond(1)?;
            (
                Some(if !on {
                    0
                } else if m == "cset" {
                    1
                } else {
                    u64::MAX
                }),
                None,
            )
        }
        _ => {
            let r = if cond(3)? {
                reg(1)?
            } else {
                let y = reg(2)?;
                match m {
                    "csel" => y,
                    "csinc" => y.wrapping_add(1),
                    "csinv" => !y,
                    _ => y.wrapping_neg(),
                }
            };
            (Some(r), None)
        }
    };
    // The flag-setting forms but the compares write their first operand.
    let writes = !matches!(m, "cmp" | "cmn" | "tst" | "ccmp" | "ccmn");
    if let Some(v) = value.filter(|_| writes) {
        g.write(first, is64, truncate(v, is64));
    }
    if let Some(f) = nzcv.filter(|_| !matches!(m, "adc" | "sbc" | "ngc")) {
        g.nzcv = f;
    }
    Ok(true)
}

/// Where a branch at instruction `at` continues: its target's index when it
/// is taken, the next one's when not, and `None` when `m` is no branch.
fn branch(
    model: &Model<'_, '_>,
    g: &Regs,
    m: &str,
    ops: &[AsmOpndA64],
    labels: &[(u32, usize)],
    at: usize,
) -> Result<Option<usize>, C5Error> {
    let (taken, target) = match (m, ops) {
        ("b", [t]) => (true, t),
        ("cbz" | "cbnz", [r, t]) => {
            let (r, is64) = model.gpr(Some(r))?;
            ((g.read(r, is64) == 0) == (m == "cbz"), t)
        }
        ("tbz" | "tbnz", [r, bit, t]) => {
            let (r, _) = model.gpr(Some(r))?;
            let set = (g.x[r] >> (model.imm(Some(bit))? % 64)) & 1 != 0;
            (set == (m == "tbnz"), t)
        }
        (_, [t]) => match branch_cond(m) {
            Some(c) => (holds(g.nzcv, c), t),
            None => return Ok(None),
        },
        _ => return Ok(None),
    };
    if !taken {
        return Ok(Some(at + 1));
    }
    match *target {
        AsmOpndA64::Label { num, forward } => bind_label(labels, num, forward, at)
            .map(Some)
            .ok_or_else(|| refused("a branch to an undefined label")),
        AsmOpndA64::Here(0) => Ok(Some(at)),
        _ => Err(refused(&format!("`{m}` to a target outside the template"))),
    }
}

/// `mrs` of CTR_EL0 and the cache maintenance by address, which the cacheless
/// memory does not see; `dc zva` and the other system forms are refused.
fn system(
    model: &Model<'_, '_>,
    g: &mut Regs,
    m: &str,
    ops: &[AsmOpndA64],
) -> Result<bool, C5Error> {
    let maintenance: &[&str] = match m {
        "dc" => &["cvau", "cvac", "cvap", "cvadp", "civac"],
        "ic" => &["ivau"],
        _ => &[],
    };
    match ops {
        [dst, AsmOpndA64::SysReg(r)] if m == "mrs" && Some(*r) == sysreg_field("ctr_el0") => {
            let (d, _) = model.gpr(Some(dst))?;
            g.write(d, true, CTR_EL0);
            Ok(true)
        }
        [AsmOpndA64::SysOp(op), ..] => {
            let known = maintenance
                .iter()
                .any(|name| sysop_base(m, name) == Some(*op));
            known
                .then_some(true)
                .ok_or_else(|| refused(&format!("this `{m}` operation")))
        }
        _ => Ok(false),
    }
}

/// `fmov` from an immediate, within the FP file and between the files, on
/// the scalar D and S views and a vector's top half. A write to a D or S
/// view clears the rest of its vector register, as the architecture does.
fn fmov(model: &Model<'_, '_>, g: &mut Regs, ops: &[AsmOpndA64]) -> Result<(), C5Error> {
    use AsmOpndA64::{FpImm, VReg, VecElem};
    let low = |v: u128, is_d: bool| if is_d { v as u64 } else { u64::from(v as u32) };
    let widths = || refused("`fmov` between registers of different widths");
    match ops {
        [VReg { num: d, is_d }, FpImm(imm)] => {
            g.v[*d as usize] = u128::from(vfp_expand_imm(*imm, !*is_d));
        }
        [
            VReg { num: d, is_d },
            VReg {
                num: n,
                is_d: from_d,
            },
        ] if is_d == from_d => {
            g.v[*d as usize] = u128::from(low(g.v[*n as usize], *is_d));
        }
        [VReg { num: d, is_d }, src] => {
            let (n, is64) = model.gpr(Some(src))?;
            if is64 != *is_d {
                return Err(widths());
            }
            g.v[*d as usize] = u128::from(g.read(n, is64));
        }
        [
            VecElem {
                num: d,
                size: 3,
                index: 1,
            },
            src,
        ] => {
            let (n, is64) = model.gpr(Some(src))?;
            if !is64 {
                return Err(widths());
            }
            let v = &mut g.v[*d as usize];
            *v = (*v & u128::from(u64::MAX)) | (u128::from(g.x[n]) << 64);
        }
        [dst, VReg { num: n, is_d }] => {
            let (d, is64) = model.gpr(Some(dst))?;
            if is64 != *is_d {
                return Err(widths());
            }
            g.write(d, is64, low(g.v[*n as usize], *is_d));
        }
        [
            dst,
            VecElem {
                num: n,
                size: 3,
                index: 1,
            },
        ] => {
            let (d, is64) = model.gpr(Some(dst))?;
            if !is64 {
                return Err(widths());
            }
            g.write(d, true, (g.v[*n as usize] >> 64) as u64);
        }
        _ => return Err(refused("this `fmov` form")),
    }
    Ok(())
}

/// Execute one instruction on the register file and the memory.
fn step(
    model: &Model<'_, '_>,
    mem: &mut Memory,
    g: &mut Regs,
    m: &str,
    ops: &[AsmOpndA64],
) -> Result<(), C5Error> {
    if NO_OPS.contains(&m) {
        return Ok(());
    }
    if m == "fmov" {
        return fmov(model, g, ops);
    }
    if let Some(a) = access(m) {
        return load_store(model, mem, g, a, ops);
    }
    if flags(model, g, m, ops)? || system(model, g, m, ops)? {
        return Ok(());
    }
    let (d, is64) = model
        .gpr(ops.first())
        .map_err(|_| refused(&format!("`{m}`")))?;
    let bits = if is64 { 64 } else { 32 };
    let src = |i: usize| -> Result<u64, C5Error> {
        let (r, x) = model.gpr(ops.get(i))?;
        Ok(g.read(r, x))
    };
    let imm = |i: usize| -> Result<u32, C5Error> { Ok(model.imm(ops.get(i))? as u32) };
    let v = match m {
        "mov" if model.is_imm(ops.get(1)) => model.imm(ops.get(1))?,
        "mov" => src(1)?,
        "movz" | "movn" | "movk" => {
            let s = match ops.get(2) {
                Some(&AsmOpndA64::Lsl(s)) => s % 64,
                None => 0,
                Some(_) => return Err(refused(&format!("`{m}` with this shift"))),
            };
            let v = (model.imm(ops.get(1))? & 0xffff) << s;
            match m {
                "movz" => v,
                "movn" => !v,
                _ => (g.read(d, is64) & !(0xffff << s)) | v,
            }
        }
        "mvn" => !model.operand2(g, ops, 1, is64)?,
        "neg" => model.operand2(g, ops, 1, is64)?.wrapping_neg(),
        "add" => src(1)?.wrapping_add(model.operand2(g, ops, 2, is64)?),
        "sub" => src(1)?.wrapping_sub(model.operand2(g, ops, 2, is64)?),
        "and" => src(1)? & model.operand2(g, ops, 2, is64)?,
        "orr" => src(1)? | model.operand2(g, ops, 2, is64)?,
        "eor" => src(1)? ^ model.operand2(g, ops, 2, is64)?,
        "bic" => src(1)? & !model.operand2(g, ops, 2, is64)?,
        "orn" => src(1)? | !model.operand2(g, ops, 2, is64)?,
        "eon" => src(1)? ^ !model.operand2(g, ops, 2, is64)?,
        "lsl" | "lsr" | "asr" | "ror" | "lslv" | "lsrv" | "asrv" | "rorv" => {
            let kind = match &m[..3] {
                "lsl" => 0,
                "lsr" => 1,
                "asr" => 2,
                _ => 3,
            };
            let n = match ops.get(2) {
                o if model.is_imm(o) => model.imm(o)?,
                _ => src(2)?,
            };
            shift(kind, src(1)?, (n % 64) as u32, bits)
        }
        "mul" => src(1)?.wrapping_mul(src(2)?),
        "mneg" => src(1)?.wrapping_mul(src(2)?).wrapping_neg(),
        "madd" => src(3)?.wrapping_add(src(1)?.wrapping_mul(src(2)?)),
        "msub" => src(3)?.wrapping_sub(src(1)?.wrapping_mul(src(2)?)),
        "smull" | "umull" | "smnegl" | "umnegl" | "smaddl" | "umaddl" | "smsubl" | "umsubl" => {
            let widen = |v: u64| if m.starts_with('s') { sext(v, 32) } else { v };
            let p = widen(src(1)?).wrapping_mul(widen(src(2)?));
            match m {
                "smull" | "umull" => p,
                "smnegl" | "umnegl" => p.wrapping_neg(),
                "smaddl" | "umaddl" => src(3)?.wrapping_add(p),
                _ => src(3)?.wrapping_sub(p),
            }
        }
        "smulh" => ((i128::from(src(1)? as i64) * i128::from(src(2)? as i64)) >> 64) as u64,
        "umulh" => ((u128::from(src(1)?) * u128::from(src(2)?)) >> 64) as u64,
        "udiv" => src(1)?.checked_div(src(2)?).unwrap_or(0),
        "sdiv" => {
            let (n, q) = (sext(src(1)?, bits) as i64, sext(src(2)?, bits) as i64);
            if q == 0 { 0 } else { n.wrapping_div(q) as u64 }
        }
        "clz" => u64::from((src(1)? << (64 - bits)).leading_zeros().min(bits)),
        "cls" => {
            let v = src(1)?;
            let y = ((v >> 1) ^ v) & field_mask(bits - 1);
            u64::from(y.leading_zeros() - (64 - (bits - 1)))
        }
        "crc32b" | "crc32h" | "crc32w" | "crc32x" | "crc32cb" | "crc32ch" | "crc32cw"
        | "crc32cx" => {
            let bytes = match m.as_bytes()[m.len() - 1] {
                b'b' => 1,
                b'h' => 2,
                b'w' => 4,
                _ => 8,
            };
            let castagnoli = m.len() == 7;
            u64::from(super::crc32(src(1)? as u32, src(2)?, bytes, castagnoli))
        }
        "rbit" => src(1)?.reverse_bits() >> (64 - bits),
        "rev" => src(1)?.swap_bytes() >> (64 - bits),
        "rev16" | "rev32" => {
            let chunk = if m == "rev16" { 16 } else { 32 };
            let v = src(1)?;
            (0..bits / chunk).fold(0, |acc, k| {
                let part = (v >> (k * chunk)) & field_mask(chunk);
                acc | ((part.swap_bytes() >> (64 - chunk)) << (k * chunk))
            })
        }
        "uxtb" | "uxth" | "sxtb" | "sxth" | "sxtw" => {
            let option = match m {
                "uxtb" => 0,
                "uxth" => 1,
                "sxtb" => 4,
                "sxth" => 5,
                _ => 6,
            };
            extend(option, src(1)?)
        }
        "ubfm" | "sbfm" | "bfm" => {
            bitfield_move(m, g.read(d, is64), src(1)?, imm(2)?, imm(3)?, bits)
        }
        "ubfx" | "sbfx" | "bfxil" | "ubfiz" | "sbfiz" | "bfi" => {
            let (lsb, width) = (imm(2)?, imm(3)?);
            if width == 0 || lsb + width > bits {
                return Err(refused(&format!("`{m}` with this field")));
            }
            let (kind, immr, imms) = bitfield_alias(m, lsb, width, bits).unwrap();
            bitfield_move(kind, g.read(d, is64), src(1)?, immr, imms, bits)
        }
        "extr" => {
            let lsb = imm(3)? % bits;
            let (hi, lo) = (src(1)?, src(2)?);
            if lsb == 0 {
                lo
            } else {
                (lo >> lsb) | (hi << (bits - lsb))
            }
        }
        _ => return Err(refused(&format!("`{m}`"))),
    };
    g.write(d, is64, truncate(v, is64));
    Ok(())
}
