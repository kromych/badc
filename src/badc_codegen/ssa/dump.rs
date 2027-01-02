//! Human-readable rendering of the SSA lift + allocator output.
//! Active when the `--dump-ssa` CLI flag is set (or the
//! `BADC_DUMP_SSA` env var on a library caller); the per-arch
//! lowering writes each function into an [`SsaDump`] before emitting
//! native code, so a failing emit can be cross-referenced against the
//! SSA the lowering was asked to consume.
//!
//! Format (one block at a time):
//!
//! ```text
//! fn ent_pc=128 n_params=3 variadic=false locals=40
//!   spill_count=1 gpr_used=[20] fp_used=[]
//!   block 0  start_pc=128
//!     v0  Imm(42)                       -> x20
//!     v1  LocalAddr(2)                  -> x20
//!     v2  Load { addr=v1, kind=I64 }    -> x20
//!     ...
//!     terminator Return(v2)
//!   block 1  start_pc=160
//!     v8  LocalAddr(-3)                 -> x20
//!     ...
//! ```
//!
//! Each line names the SSA value, its `Inst` shape, and the
//! `Place` the allocator picked. The lowering uses the same
//! value ids in its emitted code, so a single `eprintln!` of the
//! offending `v<id>` is enough to walk back to the producing
//! `Inst`.

#![cfg(feature = "std")]

use crate::badc_codegen::ir::CallOperands;
use alloc::format;
use alloc::string::String;

use super::super::ir::{
    BinOp, BlockId, FpCastKind, FunctionSsa, Inst, InstSrc, LoadKind, NO_VALUE, StoreKind,
    Terminator,
};
use super::reg_alloc::{Allocation, Place};

/// A dump's text and, per line, the source position of what the line
/// shows: an instruction's, a terminator's, or none.
#[derive(Default)]
pub(crate) struct SsaDump {
    pub(crate) text: String,
    pub(crate) lines: alloc::vec::Vec<InstSrc>,
}

impl SsaDump {
    /// Append `text`, whose lines show no instruction.
    pub(crate) fn push_str(&mut self, text: &str) {
        self.text.push_str(text);
        let n = text.bytes().filter(|&b| b == b'\n').count();
        self.lines.resize(self.lines.len() + n, InstSrc::default());
    }

    /// Append one newline-terminated line showing what `src` placed.
    fn line(&mut self, text: &str, src: InstSrc) {
        self.text.push_str(text);
        self.text.push('\n');
        self.lines.push(src);
    }

    /// Append the allocated function.
    pub(crate) fn function(&mut self, func: &FunctionSsa, alloc: &Allocation) {
        write_ssa(self, func, Some(alloc), &alloc.places);
    }
}

/// The text of SSA the allocator has not placed: every value's place
/// prints as `-`.
pub fn dump_ssa(func: &FunctionSsa, alloc: Option<&Allocation>) -> String {
    let mut out = SsaDump::default();
    write_ssa(&mut out, func, alloc, alloc.map_or(&[], |a| &a.places));
    out.text
}

/// Prints the function with the places that a check of its allocation refuses, if
/// `BADC_DUMP_FN` names it.
#[cfg(feature = "codegen_test")]
pub(super) fn dump_refused(func: &FunctionSsa, places: &[Place]) {
    let names = std::env::var("BADC_DUMP_FN").unwrap_or_default();
    if names.split(',').any(|n| n == func.name) {
        let mut out = SsaDump::default();
        write_ssa(&mut out, func, None, places);
        eprintln!("; refused: {}\n{}", func.name, out.text);
    }
}

fn write_ssa(out: &mut SsaDump, func: &FunctionSsa, alloc: Option<&Allocation>, places: &[Place]) {
    out.push_str(&format!(
        "fn ent_pc={} n_params={} variadic={} locals={}\n",
        func.ent_pc, func.n_params, func.is_variadic, func.locals,
    ));
    if let Some(alloc) = alloc {
        out.push_str(&format!(
            "  spill_count={} gpr_used={:?} fp_used={:?}\n",
            alloc.spill_count, alloc.gpr_used, alloc.fp_used,
        ));
    }
    for (b_idx, block) in func.blocks.iter().enumerate() {
        out.push_str(&format!("  block {b_idx}  start_pc={}\n", block.start_pc,));
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            let place = places.get(v as usize).copied().unwrap_or(Place::None);
            let marks = func.marks(v);
            let mut line = format!("    v{v:<3} {:<48} -> {}", fmt_inst(inst), fmt_place(place));
            for (set, name) in [
                (marks.f32, "f32"),
                (marks.cmp32, "cmp32"),
                (marks.div32, "div32"),
            ] {
                if set {
                    line.push_str(&format!(" [{name}]"));
                }
            }
            out.line(
                &line,
                func.inst_src.get(v as usize).copied().unwrap_or_default(),
            );
        }
        let mut line = format!("    terminator {}", fmt_terminator(block.terminator));
        if let Terminator::JumpTable { table, .. } | Terminator::AsmGoto { table } =
            block.terminator
        {
            let targets: alloc::vec::Vec<String> = func.jump_tables[table as usize]
                .iter()
                .map(|b| format!("b{b}"))
                .collect();
            line.push_str(&format!("   [{}]", targets.join(", ")));
        }
        if func.low_word_tests.get(b_idx).copied().unwrap_or(false) {
            line.push_str("   (low word)");
        }
        out.line(&line, block.term_src);
    }
}

fn fmt_inst(inst: &Inst) -> String {
    use Inst::*;
    match inst {
        Imm(v) => format!("Imm({v})"),
        Undef => "Undef".into(),
        ExceptionCode => "ExceptionCode".into(),
        ImmData(v) => format!("ImmData({v})"),
        ImmCode(pc) => format!("ImmCode(ent_pc={pc})"),
        ImmExtCode(binding) => format!("ImmExtCode(binding={binding})"),
        BlockAddr(b) => format!("BlockAddr(block={b})"),
        LocalAddr(n) => format!("LocalAddr({n})"),
        TlsAddr(o) => format!("TlsAddr({o})"),
        ParentLocalAddr {
            establisher,
            parent,
            index,
        } => format!("ParentLocalAddr(v{establisher}, parent={parent}, index={index})"),
        Load {
            addr,
            disp,
            kind,
            volatile,
            align,
            pc_rel,
        } => format!(
            "Load {{ addr=v{addr}, disp={disp}, kind={}{}{}{} }}",
            fmt_load_kind(*kind),
            fmt_volatile(*volatile),
            fmt_align(*align),
            fmt_pc_rel(*pc_rel),
        ),
        Store {
            addr,
            disp,
            value,
            kind,
            volatile,
            align,
            pc_rel,
        } => format!(
            "Store {{ addr=v{addr}, disp={disp}, value=v{value}, kind={}{}{}{} }}",
            fmt_store_kind(*kind),
            fmt_volatile(*volatile),
            fmt_align(*align),
            fmt_pc_rel(*pc_rel),
        ),
        SegLoad {
            addr,
            kind,
            volatile,
            seg,
            pc_rel,
        } => format!(
            "SegLoad {{ addr=v{addr}, kind={}, seg={seg:?}{}{} }}",
            fmt_load_kind(*kind),
            fmt_volatile(*volatile),
            fmt_pc_rel(*pc_rel),
        ),
        SegStore {
            addr,
            value,
            kind,
            volatile,
            seg,
            pc_rel,
        } => format!(
            "SegStore {{ addr=v{addr}, value=v{value}, kind={}, seg={seg:?}{}{} }}",
            fmt_store_kind(*kind),
            fmt_volatile(*volatile),
            fmt_pc_rel(*pc_rel),
        ),
        LoadLocal {
            off,
            disp,
            kind,
            volatile,
        } => format!(
            "LoadLocal {{ off={off}{}, kind={}{} }}",
            fmt_disp(*disp),
            fmt_load_kind(*kind),
            fmt_volatile(*volatile),
        ),
        StoreLocal {
            off,
            disp,
            value,
            kind,
            volatile,
            ..
        } => format!(
            "StoreLocal {{ off={off}{}, value=v{value}, kind={}{} }}",
            fmt_disp(*disp),
            fmt_store_kind(*kind),
            fmt_volatile(*volatile),
        ),
        LoadIndexed {
            base,
            index,
            index_ext,
            scale,
            disp,
            kind,
            abs_base,
        } => format!(
            "LoadIndexed {{ base=v{base}{}, index=v{index}{}, scale={scale}{}, kind={} }}",
            fmt_abs_base(*abs_base),
            fmt_index_ext(*index_ext),
            fmt_disp(*disp),
            fmt_load_kind(*kind),
        ),
        StoreIndexed {
            base,
            index,
            index_ext,
            scale,
            disp,
            value,
            kind,
            abs_base,
        } => format!(
            "StoreIndexed {{ base=v{base}{}, index=v{index}{}, scale={scale}{}, value=v{value}, kind={} }}",
            fmt_abs_base(*abs_base),
            fmt_index_ext(*index_ext),
            fmt_disp(*disp),
            fmt_store_kind(*kind),
        ),
        Binop { op, lhs, rhs } => {
            format!("Binop {{ op={}, lhs=v{lhs}, rhs=v{rhs} }}", fmt_binop(*op))
        }
        BinopI { op, lhs, rhs_imm } => format!(
            "BinopI {{ op={}, lhs=v{lhs}, rhs_imm={rhs_imm} }}",
            fmt_binop(*op),
        ),
        Neg(v) => format!("Neg(v{v})"),
        Fneg(v) => format!("Fneg(v{v})"),
        Fma {
            a,
            b,
            c,
            neg_product,
            neg_addend,
        } => format!(
            "Fma {{ a=v{a}, b=v{b}, c=v{c}, neg_product={neg_product}, neg_addend={neg_addend} }}"
        ),
        Udiv128 { hi, lo, divisor } => {
            format!("Udiv128 {{ hi=v{hi}, lo=v{lo}, divisor=v{divisor} }}")
        }
        MulAdd {
            a,
            b,
            c,
            neg_product,
        } => format!("MulAdd {{ a=v{a}, b=v{b}, c=v{c}, neg_product={neg_product} }}"),
        ShiftOp {
            op,
            lhs,
            rhs,
            shift,
            amount,
        } => format!(
            "ShiftOp {{ op={}, lhs=v{lhs}, rhs=v{rhs}, shift={}, amount={amount} }}",
            fmt_binop(*op),
            fmt_binop(*shift)
        ),
        BitField {
            value,
            lsb,
            width,
            signed,
        } => format!("BitField {{ value=v{value}, lsb={lsb}, width={width}, signed={signed} }}"),
        Extend { value, kind, nsw } => {
            let mark = if *nsw { ", nsw" } else { "" };
            format!(
                "Extend {{ value=v{value}, kind={}{mark} }}",
                fmt_load_kind(*kind)
            )
        }
        Bswap { value, width } => format!("Bswap {{ value=v{value}, width={width} }}"),
        BitCount { op, value, width } => {
            format!("BitCount {{ op={op:?}, value=v{value}, width={width} }}")
        }
        Copy { value, is_fp } => format!("Copy {{ value=v{value}, fp={is_fp} }}"),
        NonZero(v) => format!("NonZero(v{v})"),
        FpCast { kind, value } => {
            format!("FpCast {{ kind={}, value=v{value} }}", fmt_fp_cast(*kind),)
        }
        Call {
            target_pc, call, ..
        } => {
            let CallOperands {
                args,
                fixed_args,
                fp_arg_mask,
                fp_return,
                ..
            } = &**call;
            format!(
                "Call {{ target_pc={target_pc}, args=[{}], fixed_args={fixed_args}, fp_return={fp_return}, fp_arg_mask={fp_arg_mask:#x}{} }}",
                fmt_value_list(args),
                must_tail(call),
            )
        }
        CallIndirect { target, call } => {
            let CallOperands {
                args,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                fp_return,
                ..
            } = &**call;
            format!(
                "CallIndirect {{ target=v{target}, args=[{}], callee_variadic={callee_variadic}, fixed_args={fixed_args}, fp_return={fp_return}, fp_arg_mask={fp_arg_mask:#x}{} }}",
                fmt_value_list(args),
                must_tail(call),
            )
        }
        CallExt {
            binding_idx, call, ..
        } => {
            let CallOperands {
                args,
                fp_arg_mask,
                fp_return,
                ..
            } = &**call;
            // Most external calls are integer-returning; show `fp_return`
            // only when set so the common case keeps a stable form.
            let fp = if *fp_return { ", fp_return=true" } else { "" };
            format!(
                "CallExt {{ binding_idx={binding_idx}, args=[{}], fp_arg_mask=0x{fp_arg_mask:x}{fp}{} }}",
                fmt_value_list(args),
                must_tail(call),
            )
        }
        Mcpy {
            dst,
            src,
            size,
            align,
        } => format!("Mcpy {{ dst=v{dst}, src=v{src}, size={size}, align={align} }}"),
        Mzero { dst, size, align } => format!("Mzero {{ dst=v{dst}, size={size}, align={align} }}"),
        AtomicRmw {
            op,
            addr,
            value,
            width,
            order,
        } => format!(
            "AtomicRmw {{ op={op:?}, addr=v{addr}, value=v{value}, width={width}, order={order:?} }}"
        ),
        AtomicCas {
            addr,
            expected,
            desired,
            width,
            order,
        } => format!(
            "AtomicCas {{ addr=v{addr}, expected=v{expected}, desired=v{desired}, width={width}, \
             order={order:?} }}"
        ),
        AtomicCas16 {
            addr,
            expected,
            desired,
            order,
        } => format!(
            "AtomicCas16 {{ addr=v{addr}, expected=v{expected}, desired=v{desired}, \
             order={order:?} }}"
        ),
        AtomicLoad { addr, width, order } => {
            format!("AtomicLoad {{ addr=v{addr}, width={width}, order={order:?} }}")
        }
        AtomicStore {
            addr,
            value,
            width,
            order,
        } => format!(
            "AtomicStore {{ addr=v{addr}, value=v{value}, width={width}, order={order:?} }}"
        ),
        Simd { op, imm, args } => format!(
            "Simd {{ op={}, imm={imm:?}, args=[{}] }}",
            crate::badc_codegen::simd::get(*op).name,
            fmt_value_list(args),
        ),
        VecBinop {
            op,
            lane,
            bytes,
            lhs,
            rhs,
        } => format!(
            "VecBinop {{ op={op:?}, lane={lane:?}, bytes={bytes}, lhs=v{lhs}, rhs=v{rhs} }}"
        ),
        VecInsert {
            vec,
            value,
            off,
            kind,
            bytes,
        } => format!(
            "VecInsert {{ vec=v{vec}, value=v{value}, off={off}, kind={}, bytes={bytes} }}",
            fmt_store_kind(*kind)
        ),
        VecSplat { value, kind, bytes } => format!(
            "VecSplat {{ value=v{value}, kind={}, bytes={bytes} }}",
            fmt_store_kind(*kind)
        ),
        VecConst { bits, bytes } => match (bits.lane(), bits.halves()) {
            (Some((lane, width)), _) => {
                format!("VecConst {{ lane={lane:#x}, width={width}, bytes={bytes} }}")
            }
            (None, [low, high]) => {
                format!("VecConst {{ low={low:#x}, high={high:#x}, bytes={bytes} }}")
            }
        },
        VecExtract {
            vec,
            off,
            kind,
            bytes,
        } => format!(
            "VecExtract {{ vec=v{vec}, off={off}, kind={}, bytes={bytes} }}",
            fmt_load_kind(*kind)
        ),
        MaskedStore {
            addr,
            disp,
            mask,
            value,
            lane,
            bytes,
        } => format!(
            "MaskedStore {{ addr=v{addr}, disp={disp}, mask=v{mask}, value=v{value}, \
             lane={lane}, bytes={bytes} }}"
        ),
        Select { cond, a, b, kind } => format!(
            "Select {{ cond=v{cond}, a=v{a}, b=v{b}, kind={} }}",
            fmt_load_kind(*kind)
        ),
        SimdVal { op, imm, args } => format!(
            "SimdVal {{ op={}, imm={imm:?}, args=[{}] }}",
            crate::badc_codegen::simd::get(*op).name,
            fmt_value_list(args),
        ),
        Intrinsic { kind, args } => format!(
            "Intrinsic {{ kind={}, args=[{}] }}",
            super::super::op::Intrinsic::from_i64(*kind)
                .map_or_else(|| format!("{kind}"), |i| format!("{i:?}")),
            fmt_value_list(args),
        ),
        InlineAsm { asm, args } => format!(
            "InlineAsm {{ template={:?}, ops={}, args=[{}] }}",
            core::str::from_utf8(&asm.template).unwrap_or("<?>"),
            asm.operands.len(),
            fmt_value_list(args),
        ),
        AllocaInit(slot) => format!("AllocaInit({slot})"),
        LifetimeEnd(slot) => format!("LifetimeEnd({slot})"),
        ParamRef { idx, kind } => format!("ParamRef({idx}, kind={})", fmt_load_kind(*kind)),
        ParamPart { idx, part, kind } => {
            format!(
                "ParamPart({idx}, part={part}, kind={})",
                fmt_load_kind(*kind)
            )
        }
        RetPart { slot, kind } => format!("RetPart({slot}, kind={})", fmt_load_kind(*kind)),
        AsmOut { op, kind } => format!("AsmOut({op}, kind={})", fmt_load_kind(*kind)),
        AggParts {
            desc,
            parts,
            fp_mask,
        } => format!(
            "AggParts {{ desc={desc}, parts=[{}], fp_mask={fp_mask:#x} }}",
            fmt_value_list(parts)
        ),
        Phi { incoming, kind } => {
            let mut parts = String::new();
            for (i, (b, v)) in incoming.iter().enumerate() {
                if i > 0 {
                    parts.push_str(", ");
                }
                parts.push_str(&format!("b{b}:v{v}"));
            }
            format!(
                "Phi {{ incoming=[{parts}], kind={} }}",
                fmt_load_kind(*kind)
            )
        }
    }
}

/// The mark of a required tail call, printed only when set.
fn must_tail(call: &CallOperands) -> &'static str {
    if call.must_tail { ", must_tail" } else { "" }
}

fn fmt_value_list(vs: &[u32]) -> String {
    let mut s = String::new();
    for (i, v) in vs.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        if *v == NO_VALUE {
            s.push('-');
        } else {
            s.push_str(&format!("v{v}"));
        }
    }
    s
}

fn fmt_terminator(t: Terminator) -> String {
    match t {
        Terminator::Jmp(b) => format!("Jmp(b{b})"),
        Terminator::Bz {
            cond,
            target,
            fall_through,
        } => {
            format!("Bz {{ cond=v{cond}, target=b{target}, fall=b{fall_through} }}")
        }
        Terminator::Bnz {
            cond,
            target,
            fall_through,
        } => {
            format!("Bnz {{ cond=v{cond}, target=b{target}, fall=b{fall_through} }}")
        }
        Terminator::Return(None) => "Return".to_string(),
        Terminator::Return(Some(v)) => format!("Return(v{v})"),
        Terminator::TailExt(b) => format!("TailExt({b})"),
        Terminator::GotoIndirect { target } => format!("GotoIndirect(v{target})"),
        Terminator::JumpTable { idx, table } => {
            format!("JumpTable {{ idx=v{idx}, table={table} }}")
        }
        Terminator::AsmGoto { table } => format!("AsmGoto {{ table={table} }}"),
        Terminator::Invoke { normal, cleanup } => {
            format!("Invoke {{ normal=b{normal}, cleanup=b{cleanup} }}")
        }
        Terminator::Unreachable => "Unreachable".to_string(),
    }
}

fn fmt_place(p: Place) -> String {
    match p {
        Place::IntReg(r) => format!("x{r}"),
        Place::FpReg(r) => format!("d{r}"),
        Place::Spill(s) => format!("[spill {s}]"),
        Place::None => "-".into(),
    }
}

/// Rendered only when set so non-volatile dumps are unchanged.
fn fmt_volatile(v: bool) -> &'static str {
    if v { ", volatile" } else { "" }
}

/// `, disp=N` for a nonzero displacement; a zero one prints nothing.
fn fmt_disp(disp: i32) -> alloc::string::String {
    if disp != 0 {
        alloc::format!(", disp={disp}")
    } else {
        alloc::string::String::new()
    }
}

/// ` abs` for a base carried as the access's absolute displacement.
fn fmt_abs_base(abs: bool) -> &'static str {
    if abs { " abs" } else { "" }
}

/// ` pc_rel` for an address the access forms PC-relative.
fn fmt_pc_rel(pc_rel: bool) -> &'static str {
    if pc_rel { " pc_rel" } else { "" }
}

/// Follows the index operand; empty for a full-width index.
fn fmt_index_ext(ext: super::super::ir::IndexExt) -> &'static str {
    use super::super::ir::IndexExt;
    match ext {
        IndexExt::None => "",
        IndexExt::Sxtw => " sxtw",
        IndexExt::Uxtw => " uxtw",
    }
}

/// Proven alignment of a memory access, shown only when it is below
/// the natural one for the width -- the naturally aligned case is the
/// norm and printing it everywhere would bury the exceptions.
fn fmt_align(align: u8) -> alloc::string::String {
    if align == 0 {
        alloc::string::String::new()
    } else {
        alloc::format!(", align={align}")
    }
}

fn fmt_load_kind(k: LoadKind) -> &'static str {
    match k {
        LoadKind::I64 => "I64",
        LoadKind::U8 => "U8",
        LoadKind::I8 => "I8",
        LoadKind::I32 => "I32",
        LoadKind::U32 => "U32",
        LoadKind::I16 => "I16",
        LoadKind::U16 => "U16",
        LoadKind::F32 => "F32",
        LoadKind::F64 => "F64",
        LoadKind::F80 => "F80",
        LoadKind::F128 => "F128",
        LoadKind::V128 => "V128",
        LoadKind::V256 => "V256",
        LoadKind::V512 => "V512",
        LoadKind::SveVector => "SveVector",
        LoadKind::SvePredicate => "SvePredicate",
    }
}

fn fmt_store_kind(k: StoreKind) -> &'static str {
    match k {
        StoreKind::I64 => "I64",
        StoreKind::I8 => "I8",
        StoreKind::I32 => "I32",
        StoreKind::I16 => "I16",
        StoreKind::F32 => "F32",
        StoreKind::F64 => "F64",
        StoreKind::F80 => "F80",
        StoreKind::F128 => "F128",
        StoreKind::V128 => "V128",
        StoreKind::V256 => "V256",
        StoreKind::V512 => "V512",
    }
}

fn fmt_binop(op: BinOp) -> &'static str {
    match op {
        BinOp::Or => "or",
        BinOp::Xor => "xor",
        BinOp::And => "and",
        BinOp::Eq => "eq",
        BinOp::Ne => "ne",
        BinOp::Lt => "lt",
        BinOp::Gt => "gt",
        BinOp::Le => "le",
        BinOp::Ge => "ge",
        BinOp::Ult => "ult",
        BinOp::Ugt => "ugt",
        BinOp::Ule => "ule",
        BinOp::Uge => "uge",
        BinOp::Shl => "shl",
        BinOp::Shr => "shr",
        BinOp::Shru => "shru",
        BinOp::Ror => "ror",
        BinOp::Ror32 => "ror32",
        BinOp::Add => "add",
        BinOp::Sub => "sub",
        BinOp::Mul => "mul",
        BinOp::Mulh => "mulh",
        BinOp::Mulhu => "mulhu",
        BinOp::Div => "div",
        BinOp::Mod => "mod",
        BinOp::Divu => "divu",
        BinOp::Modu => "modu",
        BinOp::Fadd => "fadd",
        BinOp::Fsub => "fsub",
        BinOp::Fmul => "fmul",
        BinOp::FmulContractible => "fmul.c",
        BinOp::Fdiv => "fdiv",
        BinOp::Feq => "feq",
        BinOp::Fne => "fne",
        BinOp::Flt => "flt",
        BinOp::Fgt => "fgt",
        BinOp::Fle => "fle",
        BinOp::Fge => "fge",
        BinOp::FltQuiet => "flt.quiet",
        BinOp::FgtQuiet => "fgt.quiet",
        BinOp::FleQuiet => "fle.quiet",
        BinOp::FgeQuiet => "fge.quiet",
        BinOp::Fone => "fone",
        BinOp::Funo => "funo",
    }
}

fn fmt_fp_cast(k: FpCastKind) -> &'static str {
    match k {
        FpCastKind::FpToInt => "FpToInt",
        FpCastKind::UFpToInt => "UFpToInt",
        FpCastKind::FpToIntSat => "FpToIntSat",
        FpCastKind::UFpToIntSat => "UFpToIntSat",
        FpCastKind::IntToFp => "IntToFp",
        FpCastKind::UIntToFp => "UIntToFp",
        FpCastKind::F32ToF64 => "F32ToF64",
        FpCastKind::F64ToF32 => "F64ToF32",
        FpCastKind::FpBits => "FpBits",
        FpCastKind::BitsFp => "BitsFp",
    }
}

#[allow(dead_code)]
fn _block_check(_b: BlockId) {}

/// True when SSA-dump output is requested through the CLI flag
/// (`NativeOptions::dump_ssa`). Under the `codegen_test` feature the
/// `BADC_DUMP_SSA` environment variable is also honored; a production
/// build relies solely on the flag and never reads the environment.
pub(crate) fn enabled(options: &super::NativeOptions) -> bool {
    #[cfg(feature = "codegen_test")]
    let env = std::env::var("BADC_DUMP_SSA").is_ok();
    #[cfg(not(feature = "codegen_test"))]
    let env = false;
    options.dump_ssa || env
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{BinOp, Block};

    /// A value's marks print after its place: two instructions of one shape
    /// that differ in a mark are two lines.
    #[test]
    fn marks_print_after_the_place() {
        let op = |op| Inst::Binop { op, lhs: 0, rhs: 0 };
        let insts = alloc::vec![Inst::Imm(1), op(BinOp::Lt), op(BinOp::Lt), op(BinOp::Divu)];
        let f = FunctionSsa {
            f32_values: alloc::vec![true, false, false, false].into(),
            cmp32: alloc::vec![false, false, true, false].into(),
            div32: alloc::vec![false, false, false, true].into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..insts.len() as u32,
                terminator: Terminator::Return(Some(0)),
            }]
            .into(),
            insts: insts.into(),
            ..Default::default()
        };
        let text = dump_ssa(&f, None);
        let tail = |v: usize| {
            let line = text
                .lines()
                .find(|l| l.trim_start().starts_with(&format!("v{v} ")));
            line.and_then(|l| l.split("-> ").nth(1))
                .unwrap_or_default()
                .to_string()
        };
        assert_eq!(
            [tail(0), tail(1), tail(2), tail(3)],
            ["- [f32]", "-", "- [cmp32]", "- [div32]"]
        );
    }
}
