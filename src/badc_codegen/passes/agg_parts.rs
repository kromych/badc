//! An aggregate passed or returned in registers as its register parts.
//!
//! System V AMD64 3.2.3, AAPCS64 6.4.2 and Win64 pass a small aggregate in
//! registers and return one the same way. The walker gives such a
//! parameter a frame object the prologue scatters the registers into, and
//! returns an object's address for the epilogue to gather from. Neither
//! transfer is in the tape, so the object's storage is pinned: `sroa`
//! cannot split it and its fields stay in memory through the body. This
//! pass puts both transfers in the tape. A parameter's registers arrive as
//! one `Inst::ParamPart` each, stored into the object field by field, the
//! padding between fields included, so the bytes the caller's object holds
//! there reach the callee's object as the prologue's whole-register store
//! delivered them; a return gathers the fields into the parts of an
//! `Inst::AggParts`, which the `Return` names instead of the address. The
//! object is then an ordinary local, `sroa` splits it, `mem2reg` promotes
//! the fields and drops the padding stores nothing reads, and a function
//! whose parameter and result stay in registers keeps no frame.
//!
//! A field moves as a load or store of its own width where the fields tile
//! a register that way: integer fields of 1, 2, 4 or 8 bytes in an integer
//! register, shifted into place, one `float` or `double` filling a
//! floating-point register, and a vector filling one whole, a 16-byte one
//! as a 128-bit value. Any other integer register -- a union's members, a
//! `float` beside an integer -- moves as its bytes; two `float`s in one SSE
//! eightbyte keep the prologue and epilogue transfers. A parameter object whose address escapes, or that a member
//! access reaches at a variable offset, stays in memory whatever the
//! stores look like, so its registers are stored whole, as the prologue
//! stored them.
//!
//! A variadic callee's named aggregates stay in the register save area
//! its prologue fills, which the body reads through their homes and
//! `va_start` steps past; its return takes the parts like any other.
//!
//! A call returning in registers stores its result registers into the
//! caller's result temporary, outside the tape as well. The pass reads
//! them as one `Inst::RetPart` each right after the call and stores them
//! into the temporary field by field, and the call keeps no result slot;
//! the temporary is then an ordinary local too, and what reads it -- the
//! copy into a destination, a member access -- reads the parts. The
//! store follows the callee's return, so no destination is observable to
//! the callee the way a hidden result pointer's is (`copy_elide`).
//!
//! A named argument the ABI passes in one eight-byte register, an
//! aggregate of eight bytes aligned to eight, is placed as a scalar of
//! that register's bank: in the register, or past the registers in an
//! eight-byte stack slot. The pass loads it ahead of the call and passes
//! the value, so what the call reads of the object is a load in the tape.
//! An aggregate of more parts, integer or scalar floating-point, is passed
//! as an `Inst::AggParts` of them, right ahead of the call, which moves each
//! part into its register; on System V AMD64 also into its eightbyte of the
//! stack slot where the registers run out, for a few such parts only, as
//! each holds a register up to the call (`x86_64::emit::call`,
//! `aarch64::emit::call`).
//!
//! Runs after the inliner, whose splices bind a callee's parameter object
//! to the caller's argument and copy a returned object field by field, and
//! before `sroa`.

use crate::badc_codegen::ir::CallOperands;
use alloc::vec::Vec;
use core::cell::OnceCell;

use crate::badc_codegen::abi_classify::{RegClass, RegPart, ScalarKind, register_parts};
use crate::badc_codegen::ir::{
    AggDesc, BinOp, BlockId, FunctionSsa, Inst, LoadKind, StoreKind, Terminator, ValueId,
};
use crate::badc_codegen::ssa::tape::{self, At, Insertion};
use crate::badc_codegen::target::Target;
use crate::badc_codegen::{ArgPlacement, offset_align};

pub(crate) fn run(funcs: &mut [FunctionSsa], target: Target) {
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |f| {
        if !f.is_naked && !f.blocks.is_empty() {
            run_one(f, target);
        }
    });
}

/// Whether an integer part's fields tile it at their own widths: integer
/// fields of 1, 2, 4 or 8 bytes, none overlapping another.
fn tiles(p: &RegPart) -> bool {
    let fields = sorted_fields(p);
    fields
        .iter()
        .all(|f| f.kind == ScalarKind::Int && matches!(f.size, 1 | 2 | 4 | 8))
        && fields
            .windows(2)
            .all(|w| w[0].offset + w[0].size <= w[1].offset)
}

/// Whether every part moves in the tape: an integer part whose fields tile
/// it as loads and stores of their widths, any other integer part -- a
/// union's members, a `float` beside an integer -- as its bytes, and a
/// floating-point or vector part filled by one field.
fn tape_carries(parts: &[RegPart], n_fields: usize) -> bool {
    let covered: usize = parts.iter().map(|p| p.fields.len()).sum();
    if covered != n_fields {
        return false;
    }
    parts.iter().all(|p| match p.class {
        RegClass::Integer => true,
        RegClass::Sse => matches!(
            p.fields.as_slice(),
            [f] if f.offset == p.offset
                && f.size == p.width
                && matches!(
                    (f.kind, f.size),
                    (ScalarKind::F64 | ScalarKind::Vector, 8) | (ScalarKind::F32, 4)
                )
        ),
        RegClass::Vector => matches!(
            p.fields.as_slice(),
            [f] if f.offset == p.offset && f.size == 16 && f.kind == ScalarKind::Vector
        ),
        // A 32-byte vector moves whole whatever its lanes.
        RegClass::Vector256 => p.offset == 0 && p.width == 32,
        RegClass::X87 | RegClass::NoClass => false,
    })
}

fn sorted_fields(p: &RegPart) -> Vec<crate::badc_codegen::abi_classify::FlatField> {
    let mut fields = p.fields.clone();
    fields.sort_by_key(|f| f.offset);
    fields
}

/// The bank and precision a part's value takes: an 8-byte vector moves as
/// the 64 bits of a `double`, a 16- or 32-byte one as a whole vector
/// register.
fn part_kind(p: &RegPart) -> LoadKind {
    match (p.class, p.width) {
        (RegClass::Integer, _) => LoadKind::I64,
        (RegClass::Vector, _) => LoadKind::V128,
        (RegClass::Vector256, _) => LoadKind::V256,
        (_, 4) => LoadKind::F32,
        _ => LoadKind::F64,
    }
}

fn store_kind(size: u32) -> StoreKind {
    match size {
        8 => StoreKind::I64,
        4 => StoreKind::I32,
        2 => StoreKind::I16,
        _ => StoreKind::I8,
    }
}

/// A field's zero-extending load, so the parts compose by `or`.
fn load_kind(size: u32) -> LoadKind {
    match size {
        8 => LoadKind::I64,
        4 => LoadKind::U32,
        2 => LoadKind::U16,
        _ => LoadKind::U8,
    }
}

/// The alignment a field access records: the object's at that offset,
/// where it does not cover the access.
fn access_align(desc: &AggDesc, off: u32, size: u32) -> u8 {
    let at = offset_align(desc.align, i64::from(off));
    if at >= size {
        0
    } else {
        at.min(u32::from(u8::MAX)) as u8
    }
}

/// The insertions in order; an inserted value's id counts past the tape.
struct Plan {
    ins: Vec<Insertion>,
    base: ValueId,
}

impl Plan {
    fn push(&mut self, at: At, inst: Inst, is_f32: bool) -> ValueId {
        self.ins.push(Insertion {
            at,
            inst,
            is_f32,
            copy_of: None,
        });
        self.base + (self.ins.len() - 1) as ValueId
    }
}

/// The naturally aligned stores that cover the bytes `[lo, hi)`.
fn gap_stores(out: &mut Vec<(u32, u32, StoreKind)>, mut lo: u32, hi: u32) {
    while lo < hi {
        let mut w = 8;
        while w > hi - lo || !lo.is_multiple_of(w) {
            w /= 2;
        }
        out.push((lo, w, store_kind(w)));
        lo += w;
    }
}

/// The stack objects some use of which is not a load or store at a
/// constant offset or a copy between it and another object, the uses
/// `sroa` splits an object over; a `Return` of an object's address counts
/// as one when the pass rewrites it. One walk serves every object.
struct Unsplit(Vec<i64>);

#[cfg(all(test, feature = "std"))]
std::thread_local! {
    /// Instructions [`Unsplit::of`] walked on this thread.
    static WALKED: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

impl Unsplit {
    fn of(func: &FunctionSsa, returns_parts: bool) -> Self {
        #[cfg(all(test, feature = "std"))]
        WALKED.with(|w| w.set(w.get() + func.insts.len()));
        // The frame slot whose object each value addresses, 0 for none.
        let mut base = alloc::vec![0i64; func.insts.len()];
        for (v, inst) in func.insts.iter().enumerate() {
            base[v] = match inst {
                Inst::LocalAddr(s) if *s < 0 => *s,
                Inst::BinopI {
                    op: BinOp::Add | BinOp::Sub,
                    lhs,
                    ..
                } => base.get(*lhs as usize).copied().unwrap_or(0),
                _ => 0,
            };
        }
        let slot = |v: ValueId| base.get(v as usize).copied().unwrap_or(0);
        let mut out = Vec::new();
        for inst in &func.insts {
            match inst {
                Inst::Load { .. } | Inst::BinopI { .. } => {}
                Inst::Store { value, .. } => out.push(slot(*value)),
                Inst::Mcpy { dst, src, .. } => {
                    if slot(*dst) == slot(*src) {
                        out.push(slot(*dst));
                    }
                }
                _ => inst.for_each_operand(|o| out.push(slot(o))),
            }
        }
        for b in &func.blocks {
            if !(returns_parts && matches!(b.terminator, Terminator::Return(_))) {
                b.terminator.for_each_operand(|o| out.push(slot(o)));
            }
        }
        out.retain(|&s| s != 0);
        out.sort_unstable();
        out.dedup();
        Self(out)
    }

    /// Whether the object at `slot`, a frame slot below the frame base,
    /// splits by field.
    fn splits(&self, slot: i64) -> bool {
        debug_assert!(slot < 0);
        self.0.binary_search(&slot).is_err()
    }
}

/// The stores that carry part `p`, arriving as `value`, into the object
/// at `slot`: each field at its own width and the bytes between them as
/// they lie in the register when the object splits by field, else the
/// whole register. The base cell's store names the cell, which the
/// object's address names too; an interior cell is named by no
/// instruction, so a store there goes through the address, taken once.
#[allow(clippy::too_many_arguments)]
fn scatter(
    plan: &mut Plan,
    at: At,
    slot: i64,
    addr: &mut Option<ValueId>,
    value: ValueId,
    p: &RegPart,
    desc: &AggDesc,
    split: bool,
) {
    let mut pieces: Vec<(u32, u32, StoreKind)> = Vec::new();
    if p.class == RegClass::Vector256 {
        pieces.push((p.offset, p.width, StoreKind::V256));
    } else if p.class == RegClass::Integer && !(split && tiles(p)) {
        gap_stores(&mut pieces, p.offset, p.offset + p.width);
    } else {
        let mut pos = p.offset;
        for f in sorted_fields(p) {
            gap_stores(&mut pieces, pos, f.offset);
            let kind = match (p.class, f.size) {
                (RegClass::Integer, size) => store_kind(size),
                (RegClass::Vector, _) => StoreKind::V128,
                (_, 4) => StoreKind::F32,
                _ => StoreKind::F64,
            };
            pieces.push((f.offset, f.size, kind));
            pos = f.offset + f.size;
        }
        gap_stores(&mut pieces, pos, p.offset + p.width);
    }
    for (off, size, kind) in pieces {
        let bits = 8 * (off - p.offset);
        let v = if bits == 0 || p.class != RegClass::Integer {
            value
        } else {
            plan.push(
                at,
                Inst::BinopI {
                    op: BinOp::Shru,
                    lhs: value,
                    rhs_imm: i64::from(bits),
                },
                false,
            )
        };
        if !split && off == 0 {
            plan.push(
                at,
                Inst::StoreLocal {
                    off: slot,
                    disp: 0,
                    value: v,
                    kind,
                    volatile: false,
                    nsw: false,
                },
                false,
            );
            continue;
        }
        let base = *addr.get_or_insert_with(|| plan.push(at, Inst::LocalAddr(slot), false));
        plan.push(
            at,
            Inst::Store {
                addr: base,
                disp: off as i32,
                value: v,
                kind,
                volatile: false,
                align: access_align(desc, off, size),
                pc_rel: false,
            },
            false,
        );
    }
}

/// Load the fields of part `p` from the object at `addr` and compose
/// them into the part's value.
fn gather(plan: &mut Plan, at: At, addr: ValueId, p: &RegPart, desc: &AggDesc) -> ValueId {
    let load = |plan: &mut Plan, off: u32, size: u32, kind: LoadKind, is_f32: bool| {
        plan.push(
            at,
            Inst::Load {
                addr,
                disp: off as i32,
                kind,
                volatile: false,
                align: access_align(desc, off, size),
                pc_rel: false,
            },
            is_f32,
        )
    };
    if p.class == RegClass::Vector256 {
        return load(plan, p.offset, p.width, LoadKind::V256, false);
    }
    if p.class != RegClass::Integer {
        let f = p.fields[0];
        let kind = part_kind(p);
        return load(plan, f.offset, f.size, kind, kind == LoadKind::F32);
    }
    // A part its fields do not tile is read as its bytes.
    let pieces: Vec<(u32, u32)> = if tiles(p) {
        sorted_fields(p)
            .iter()
            .map(|f| (f.offset, f.size))
            .collect()
    } else {
        let mut bytes = Vec::new();
        gap_stores(&mut bytes, p.offset, p.offset + p.width);
        bytes.iter().map(|&(off, size, _)| (off, size)).collect()
    };
    let mut acc = None;
    for (off, size) in pieces {
        let l = load(plan, off, size, load_kind(size), false);
        let bits = 8 * (off - p.offset);
        let v = if bits == 0 {
            l
        } else {
            plan.push(
                at,
                Inst::BinopI {
                    op: BinOp::Shl,
                    lhs: l,
                    rhs_imm: i64::from(bits),
                },
                false,
            )
        };
        acc = Some(match acc {
            None => v,
            Some(a) => plan.push(
                at,
                Inst::Binop {
                    op: BinOp::Or,
                    lhs: a,
                    rhs: v,
                },
                false,
            ),
        });
    }
    acc.unwrap_or_else(|| plan.push(at, Inst::Imm(0), false))
}

fn run_one(func: &mut FunctionSsa, target: Target) {
    let abi = target.abi_row(func.conv).abi();
    let placements = crate::badc_codegen::ssa::emit_common::param_placements_common(func, abi);
    let mut plan = Plan {
        ins: Vec::new(),
        base: func.insts.len() as ValueId,
    };
    let entry = func.blocks[0].inst_range.clone();
    let entry_at = if entry.is_empty() {
        At::Empty(0)
    } else {
        At::Before(entry.start)
    };
    let ret_parts = func.ret_agg.and_then(|ai| {
        let desc = &func.agg_descs[ai as usize];
        register_parts(desc, abi, true)
            .filter(|parts| tape_carries(parts, desc.fields.len()))
            .map(|parts| (ai, parts))
    });
    // The parts are read at the head of the entry block and stored past
    // the reads opening it, so the entry parallel copy places every read
    // (`emit_common::entry_read_run`).
    let counts = crate::badc_codegen::ssa::operands::compute_use_counts(func);
    let reads = crate::badc_codegen::ssa::emit_common::entry_read_run(func, &counts);
    let store_at = reads.last().map_or(entry_at, |&v| At::After(v as ValueId));
    let unsplit = OnceCell::new();
    let mut stores = Vec::new();
    let mut taken: Vec<usize> = Vec::new();
    for (i, agg) in func.param_aggs.iter().enumerate() {
        let (Some(d), Some(&slot)) = (agg, func.param_local_slots.get(i)) else {
            continue;
        };
        if func.is_variadic
            || slot >= 0
            || !matches!(placements.get(i), Some(ArgPlacement::StructRegs { .. }))
        {
            continue;
        }
        let desc = &func.agg_descs[*d as usize];
        let Some(parts) = register_parts(desc, abi, false) else {
            continue;
        };
        if !tape_carries(&parts, desc.fields.len()) {
            continue;
        }
        let split = unsplit
            .get_or_init(|| Unsplit::of(func, ret_parts.is_some()))
            .splits(slot);
        let mut values = Vec::new();
        for (k, p) in parts.into_iter().enumerate() {
            let kind = part_kind(&p);
            let value = plan.push(
                entry_at,
                Inst::ParamPart {
                    idx: i as u32,
                    part: k as u8,
                    kind,
                },
                kind == LoadKind::F32,
            );
            values.push((value, p));
        }
        stores.push((slot, *d as usize, split, values));
        taken.push(i);
    }
    for (slot, d, split, values) in &stores {
        let mut addr = None;
        for (value, p) in values {
            let desc = &func.agg_descs[*d];
            scatter(
                &mut plan, store_at, *slot, &mut addr, *value, p, desc, *split,
            );
        }
    }
    // The call-side stores go first: a return at the same block end may
    // gather what they store.
    let calls = call_parts(func, target, &mut plan, &unsplit, ret_parts.is_some());
    let args = argument_values(func, target, &mut plan);
    let mut bundles: Vec<(usize, ValueId)> = Vec::new();
    if let Some((ai, parts)) = ret_parts {
        let desc = &func.agg_descs[ai as usize];
        {
            let mut fp_mask = 0u64;
            for (k, p) in parts.iter().enumerate() {
                if p.class != RegClass::Integer {
                    fp_mask |= 1 << k;
                }
            }
            for (b, block) in func.blocks.iter().enumerate() {
                let Terminator::Return(Some(v)) = block.terminator else {
                    continue;
                };
                // A required tail call forwards its result in place. There
                // is no address to gather from and no code after the call.
                if func.insts[v as usize]
                    .call_operands()
                    .is_some_and(|c| c.must_tail)
                {
                    continue;
                }
                let at = if block.inst_range.is_empty() {
                    At::Empty(b as BlockId)
                } else {
                    At::After(block.inst_range.end - 1)
                };
                let vals: Vec<ValueId> = parts
                    .iter()
                    .map(|p| gather(&mut plan, at, v, p, desc))
                    .collect();
                let bundle = plan.push(
                    at,
                    Inst::AggParts {
                        desc: ai,
                        parts: vals,
                        fp_mask,
                    },
                    false,
                );
                bundles.push((b, bundle));
            }
        }
    }
    if plan.ins.is_empty() {
        return;
    }
    let Plan { ins, base } = plan;
    let rewrite = tape::insert(func, &ins);
    for (b, bundle) in bundles {
        let id = rewrite.ids[(bundle - base) as usize];
        func.blocks[b].terminator = Terminator::Return(Some(id));
    }
    for i in taken {
        func.param_local_slots[i] = 0;
    }
    for (v, k, value, kind) in args {
        let value = rewrite.ids[(value - base) as usize];
        let read: Vec<ValueId> = match &func.insts[value as usize] {
            Inst::AggParts { parts, .. } => parts.clone(),
            _ => Vec::new(),
        };
        match &mut func.insts[rewrite.remap[v as usize] as usize] {
            Inst::Call { call, .. } | Inst::CallIndirect { call, .. } => {
                let CallOperands {
                    arg_aggs,
                    arg_widths,
                    args,
                    fp_arg_mask,
                    low_word_args,
                    parts,
                    ..
                } = &mut **call;
                args[k] = value;
                let ArgValue::Scalar { fp } = kind else {
                    parts.extend(read);
                    continue;
                };
                arg_aggs[k] = None;
                if fp {
                    fp_arg_mask.set(k);
                }
                *low_word_args &= !1u64.checked_shl(k as u32).unwrap_or(0);
                arg_widths.set(k, 8);
            }
            _ => unreachable!("only a call's argument is replaced"),
        }
    }
    for v in calls {
        match &mut func.insts[rewrite.remap[v as usize] as usize] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { ret_slot_local, .. } = &mut **call;
                *ret_slot_local = 0
            }
            _ => unreachable!("only a call's result slot is released"),
        }
    }
}

/// The parts of a call's aggregates placed on the stack that stand in
/// registers ahead of it, two 16-byte aggregates': past them the parts
/// outnumber the registers free there and spill, where the address form
/// copies memory to memory.
const STACK_PARTS: usize = 4;

/// What replaces a call argument's address: a scalar loaded from the object,
/// a floating-point register's when `fp`, or the object's register parts.
#[derive(Clone, Copy)]
enum ArgValue {
    Scalar { fp: bool },
    Parts,
}

/// Plan the load of each named argument the callee's convention passes as
/// one eight-byte register, an aggregate of eight bytes aligned to eight,
/// right ahead of its call, and on System V AMD64 the parts of one of more,
/// the `AggParts` of each call after every load. A library call's binding does not say which
/// of its arguments are named, so its arguments keep their addresses.
/// Returns the call, the argument's position and its planned value.
fn argument_values(
    func: &FunctionSsa,
    target: Target,
    plan: &mut Plan,
) -> Vec<(ValueId, usize, ValueId, ArgValue)> {
    let mut out = Vec::new();
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            let (args, arg_aggs, fixed_args, fp_arg_mask, arg_widths) = match inst {
                Inst::Call { call, .. } | Inst::CallIndirect { call, .. } => {
                    let CallOperands {
                        arg_aggs,
                        arg_widths,
                        args,
                        fixed_args,
                        fp_arg_mask,
                        ..
                    } = &**call;
                    (args, arg_aggs, *fixed_args, fp_arg_mask, *arg_widths)
                }
                _ => continue,
            };
            let Some(conv) = inst.call_conv() else {
                continue;
            };
            let abi = target.abi_row(conv).abi();
            // Where the call places each argument, as the emitter plans it.
            // System V AMD64 takes the parts of an aggregate the registers
            // ran out for into its stack slot, up to `STACK_PARTS` in all,
            // as each holds a register ahead of the call; AAPCS64 takes those
            // in registers, of a call with no variadic arguments, outside
            // Windows, whose variadic callee places its named arguments as
            // variadic ones.
            let sysv = target.is_x86_64() && !abi.position_indexed_args;
            let aapcs =
                target.is_aarch64() && !abi.win_arm64_variadic() && fixed_args == args.len();
            let mut stack_parts = 0usize;
            let placements = (sysv || aapcs).then(|| {
                let aggs = crate::badc_codegen::ssa::emit_common::build_call_aggs(
                    func, args, arg_aggs, abi,
                );
                let widths = if sysv { Default::default() } else { arg_widths };
                let n = args.len();
                crate::badc_codegen::plan_call_args_aggs(
                    n,
                    fixed_args,
                    fp_arg_mask,
                    abi,
                    &aggs,
                    false,
                    widths,
                )
                .placements
            });
            let mut bundles: Vec<(usize, Inst)> = Vec::new();
            for (k, agg) in arg_aggs.iter().enumerate().take(fixed_args) {
                let Some(d) = agg else { continue };
                let desc = &func.agg_descs[*d as usize];
                if (desc.size, desc.align) != (8, 8) {
                    let placed = placements.as_ref().and_then(|p| p.get(k).copied());
                    let in_regs = matches!(placed, Some(ArgPlacement::StructRegs { .. }));
                    let on_stack = sysv && matches!(placed, Some(ArgPlacement::StructStack { .. }));
                    // A scalar part moves as a scalar argument does, and a
                    // vector, which is in one register, as one of its width.
                    let is_vector =
                        |p: &RegPart| matches!(p.class, RegClass::Vector | RegClass::Vector256);
                    let parts = register_parts(desc, abi, false).filter(|p| {
                        let vectors = p.iter().any(is_vector);
                        (in_regs || (on_stack && !vectors && stack_parts + p.len() <= STACK_PARTS))
                            && (p.len() > 1 || vectors)
                            && tape_carries(p, desc.fields.len())
                    });
                    let Some(parts) = parts else { continue };
                    if on_stack {
                        stack_parts += parts.len();
                    }
                    let mut fp_mask = 0u64;
                    let mut vals = Vec::with_capacity(parts.len());
                    for (j, p) in parts.iter().enumerate() {
                        if p.class != RegClass::Integer {
                            fp_mask |= 1 << j;
                        }
                        vals.push(gather(plan, At::Before(v), args[k], p, desc));
                    }
                    let bundle = Inst::AggParts {
                        desc: *d,
                        parts: vals,
                        fp_mask,
                    };
                    bundles.push((k, bundle));
                    continue;
                }
                let Some([part]) =
                    register_parts(desc, abi, false).and_then(|p| <[RegPart; 1]>::try_from(p).ok())
                else {
                    continue;
                };
                let kind = part_kind(&part);
                if part.width != 8 || !matches!(kind, LoadKind::I64 | LoadKind::F64) {
                    continue;
                }
                let value = plan.push(
                    At::Before(v),
                    Inst::Load {
                        addr: args[k],
                        disp: 0,
                        kind,
                        volatile: false,
                        align: 0,
                        pc_rel: false,
                    },
                    false,
                );
                let fp = kind == LoadKind::F64;
                out.push((v, k, value, ArgValue::Scalar { fp }));
            }
            for (k, bundle) in bundles {
                let value = plan.push(At::Before(v), bundle, false);
                out.push((v, k, value, ArgValue::Parts));
            }
        }
    }
    out
}

/// Plan the `RetPart`s of each call returning in registers and their
/// stores into its result temporary, placed right after the call. The
/// callee's convention decides the registers ([`Inst::call_conv`]).
/// Returns the calls whose slot the plan releases.
fn call_parts(
    func: &FunctionSsa,
    target: Target,
    plan: &mut Plan,
    unsplit: &OnceCell<Unsplit>,
    returns_parts: bool,
) -> Vec<ValueId> {
    let mut calls = Vec::new();
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            let (ret_agg, slot) = match inst {
                Inst::Call { call, .. }
                | Inst::CallIndirect { call, .. }
                | Inst::CallExt { call, .. } => {
                    let CallOperands {
                        ret_agg,
                        ret_slot_local,
                        ..
                    } = &**call;
                    (*ret_agg, *ret_slot_local)
                }
                _ => continue,
            };
            let Some(conv) = inst.call_conv() else {
                continue;
            };
            let Some(ai) = ret_agg else {
                continue;
            };
            let desc = &func.agg_descs[ai as usize];
            let abi = target.abi_row(conv).abi();
            let Some(parts) = register_parts(desc, abi, true) else {
                continue;
            };
            if slot >= 0 || !tape_carries(&parts, desc.fields.len()) {
                continue;
            }
            let at = At::After(v);
            let mut in_bank = [0u8; 2];
            let values: Vec<ValueId> = parts
                .iter()
                .map(|p| {
                    let kind = part_kind(p);
                    let bank = usize::from(p.class != RegClass::Integer);
                    in_bank[bank] += 1;
                    let part = Inst::RetPart {
                        slot: in_bank[bank] - 1,
                        kind,
                    };
                    plan.push(at, part, kind == LoadKind::F32)
                })
                .collect();
            let split = unsplit
                .get_or_init(|| Unsplit::of(func, returns_parts))
                .splits(slot);
            let mut addr = None;
            for (p, &value) in parts.iter().zip(&values) {
                scatter(plan, at, slot, &mut addr, value, p, desc, split);
            }
            calls.push(v);
        }
    }
    calls
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    use crate::badc_codegen::target::CallConv;
    use crate::{Compiler, Target};

    fn walked(src: &str, name: &str, target: Target) -> FunctionSsa {
        let program = Compiler::with_target(
            alloc::format!("{src} int main(void){{ return 0; }}"),
            target,
        )
        .compile()
        .expect("compile");
        produce_ssa_funcs(&program, target, true, true)
            .expect("ssa")
            .into_iter()
            .find(|f| f.name == name)
            .expect("the function")
    }

    fn text(f: &FunctionSsa) -> alloc::string::String {
        alloc::format!("{:?}\n{:?}", f.insts, f.blocks)
    }

    /// A two-`long` parameter arrives as two parts stored at its fields'
    /// offsets, ahead of the body, and the return names a bundle of the
    /// two fields loaded from the object, last in its block; the slot is
    /// then the body's own.
    #[test]
    fn pair_transfers_move_into_the_tape() {
        const SRC: &str =
            "struct P { long a, b; }; struct P by_value(struct P v) { v.a += 1; return v; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(SRC, "by_value", target);
            let slot = f.param_local_slots[0];
            assert!(slot < 0, "{target:?}: {}", text(&f));
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let entry = f.blocks[0].inst_range.clone();
            let parts: Vec<u32> = entry
                .clone()
                .filter(|&v| matches!(f.insts[v as usize], Inst::ParamPart { .. }))
                .collect();
            assert_eq!(parts.len(), 2, "{target:?}: {t}");
            for (k, &v) in parts.iter().enumerate() {
                let Inst::ParamPart { idx, part, kind } = f.insts[v as usize] else {
                    unreachable!()
                };
                assert_eq!(
                    (idx, part, kind),
                    (0, k as u8, LoadKind::I64),
                    "{target:?}: {t}"
                );
                let stored = f.insts[entry.start as usize..entry.end as usize]
                    .iter()
                    .any(|i| {
                        matches!(*i, Inst::Store { value, disp, kind: StoreKind::I64, .. }
                            if value == v && disp == 8 * k as i32)
                    });
                assert!(stored, "{target:?}: part {k} not stored: {t}");
            }
            // The stores precede the body's first access of the object.
            let first_body_load = entry
                .clone()
                .find(|&v| matches!(f.insts[v as usize], Inst::Load { .. }))
                .expect("a load");
            assert!(parts.iter().all(|&v| v < first_body_load), "{t}");
            let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
                panic!("{t}")
            };
            let Inst::AggParts { parts, fp_mask, .. } = &f.insts[r as usize] else {
                panic!("{target:?}: {t}")
            };
            assert_eq!(r + 1, f.blocks[0].inst_range.end, "{t}");
            assert_eq!(parts.len(), 2, "{t}");
            assert_eq!(*fp_mask, 0, "{t}");
            for (k, &p) in parts.iter().enumerate() {
                assert!(
                    matches!(f.insts[p as usize], Inst::Load { disp, kind: LoadKind::I64, .. }
                        if disp == 8 * k as i32),
                    "{target:?}: part {k}: {t}"
                );
            }
            assert_eq!(f.param_local_slots[0], 0, "{t}");
        }
    }

    /// A 16-byte vector parameter arrives as one 128-bit part stored whole,
    /// and a vector result leaves as one 128-bit part: System V passes it
    /// in one xmm register (SSE + SSEUP), AAPCS64 in one q register (6.4.2).
    /// An 8-byte AArch64 vector moves as the 64 bits of a d register.
    #[test]
    fn vector_transfers_move_as_whole_registers() {
        const SRC: &str = "typedef int v4i __attribute__((vector_size(16))); \
            typedef short v4s __attribute__((vector_size(8))); \
            v4i twice(v4i a) { return a + a; } \
            v4s neg(v4s a) { return -a; }";
        let cases = [
            (Target::LinuxX64, "twice", LoadKind::V128, StoreKind::V128),
            (
                Target::LinuxAarch64,
                "twice",
                LoadKind::V128,
                StoreKind::V128,
            ),
            (Target::LinuxAarch64, "neg", LoadKind::F64, StoreKind::F64),
        ];
        for (target, name, load, store) in cases {
            let mut f = walked(SRC, name, target);
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let part = f
                .insts
                .iter()
                .position(|i| matches!(i, Inst::ParamPart { .. }))
                .unwrap_or_else(|| panic!("{target:?} {name}: no part: {t}"));
            assert!(
                matches!(f.insts[part], Inst::ParamPart { idx: 0, part: 0, kind } if kind == load),
                "{target:?} {name}: {t}"
            );
            assert!(
                f.insts.iter().any(|i| matches!(*i,
                    Inst::StoreLocal { value, kind, .. } | Inst::Store { value, kind, disp: 0, .. }
                        if value as usize == part && kind == store)),
                "{target:?} {name}: the part is not stored whole: {t}"
            );
            let Terminator::Return(Some(r)) = f.blocks.last().expect("a block").terminator else {
                panic!("{target:?} {name}: {t}")
            };
            let Inst::AggParts { parts, fp_mask, .. } = &f.insts[r as usize] else {
                panic!("{target:?} {name}: {t}")
            };
            assert_eq!(parts.len(), 1, "{t}");
            assert_eq!(fp_mask & 1, 1, "{t}");
            assert!(
                matches!(f.insts[parts[0] as usize], Inst::Load { kind, .. } if kind == load),
                "{target:?} {name}: {t}"
            );
        }
    }

    /// The parts of several parameters, the scalars between them and the
    /// scalars' reads all open the entry block ahead of the first store,
    /// so the entry parallel copy places every read.
    #[test]
    fn every_read_opens_the_entry_block() {
        const SRC: &str = "struct p1 { int a; }; struct p2 { int a, b; }; \
            struct p3 { int a, b, c; }; \
            long long take(struct p2 a, int s0, struct p3 b, struct p1 c, int s1) \
            { return a.a + a.b + s0 + b.a + b.b + b.c + c.a + s1; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64, Target::WindowsX64] {
            let mut f = walked(SRC, "take", target);
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let reads: Vec<usize> = (0..f.insts.len())
                .filter(|&v| matches!(f.insts[v], Inst::ParamRef { .. } | Inst::ParamPart { .. }))
                .collect();
            let parts = reads
                .iter()
                .filter(|&&v| matches!(f.insts[v], Inst::ParamPart { .. }))
                .count();
            assert!(parts >= 2, "{target:?}: {t}");
            let counts = crate::badc_codegen::ssa::operands::compute_use_counts(&f);
            let run = crate::badc_codegen::ssa::emit_common::entry_read_run(&f, &counts);
            assert_eq!(run, reads, "{target:?}: {t}");
        }
    }

    /// Two `int`s in one register: the second field is the part shifted
    /// down on entry and shifted up into the returned part.
    #[test]
    fn sub_register_fields_shift() {
        const SRC: &str = "struct Q { int a, b; }; struct Q swap(struct Q v) { struct Q r; r.a = v.b; r.b = v.a; return r; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64, Target::WindowsX64] {
            let mut f = walked(SRC, "swap", target);
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let shr = f.insts.iter().filter(|i| {
                matches!(
                    i,
                    Inst::BinopI {
                        op: BinOp::Shru,
                        rhs_imm: 32,
                        ..
                    }
                )
            });
            assert_eq!(shr.count(), 1, "{target:?}: {t}");
            let stores: Vec<(i32, StoreKind)> = f.blocks[0]
                .inst_range
                .clone()
                .take_while(|&v| !matches!(f.insts[v as usize], Inst::Load { .. }))
                .filter_map(|v| match f.insts[v as usize] {
                    Inst::Store { disp, kind, .. } => Some((disp, kind)),
                    _ => None,
                })
                .collect();
            assert_eq!(
                stores,
                [(0, StoreKind::I32), (4, StoreKind::I32)],
                "{target:?}: {t}"
            );
            let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
                panic!("{t}")
            };
            let Inst::AggParts { parts, .. } = &f.insts[r as usize] else {
                panic!("{t}")
            };
            assert_eq!(parts.len(), 1, "{t}");
            assert!(
                matches!(
                    f.insts[parts[0] as usize],
                    Inst::Binop { op: BinOp::Or, .. }
                ),
                "{target:?}: {t}"
            );
            assert!(
                f.insts.iter().any(|i| matches!(
                    i,
                    Inst::BinopI {
                        op: BinOp::Shl,
                        rhs_imm: 32,
                        ..
                    }
                )),
                "{t}"
            );
        }
    }

    /// The padding between a `char` and an `int` is stored from the register
    /// too, at the widths its alignment allows, so the bytes the caller's
    /// object carries there reach the callee's object.
    #[test]
    fn padding_between_fields_is_stored() {
        const SRC: &str = "struct S { char c; int i; }; int id(struct S s) { return s.i; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(SRC, "id", target);
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let stores: Vec<(i32, StoreKind)> = f
                .insts
                .iter()
                .filter_map(|i| match i {
                    Inst::Store { disp, kind, .. } => Some((*disp, *kind)),
                    _ => None,
                })
                .collect();
            assert_eq!(
                stores,
                [
                    (0, StoreKind::I8),
                    (1, StoreKind::I8),
                    (2, StoreKind::I16),
                    (4, StoreKind::I32)
                ],
                "{target:?}: {t}"
            );
        }
    }

    /// An object whose address reaches a call, or that an index reaches,
    /// takes one whole store per register; a copy out of it does not
    /// count as an escape, nor does a copy between two other objects.
    #[test]
    fn escaping_object_takes_whole_register_stores() {
        const SRC: &str = "struct S { char c; int i; };\n\
            int g(const struct S *p);\n\
            int esc(struct S s) { return g(&s); }\n\
            int idx(struct S s, int k) { return ((char *)&s)[k]; }\n\
            struct S copy(struct S s) { struct S r = s; return r; }\n\
            struct S beside(struct S s, struct S *p, struct S *q) { *p = *q; struct S r = s; return r; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let cases = [
                ("esc", true),
                ("idx", true),
                ("copy", false),
                ("beside", false),
            ];
            for (name, whole) in cases {
                let mut f = walked(SRC, name, target);
                let slot = f.param_local_slots[0];
                run(core::slice::from_mut(&mut f), target);
                let t = text(&f);
                // A whole register goes through the cell's own store.
                let stores: Vec<(i32, StoreKind)> = f.blocks[0]
                    .inst_range
                    .clone()
                    .take_while(|&v| !matches!(f.insts[v as usize], Inst::Load { .. }))
                    .filter_map(|v| match f.insts[v as usize] {
                        Inst::Store { disp, kind, .. } => Some((disp, kind)),
                        Inst::StoreLocal {
                            disp: 0, off, kind, ..
                        } if off == slot => Some((0, kind)),
                        _ => None,
                    })
                    .collect();
                let want: &[(i32, StoreKind)] = if whole {
                    &[(0, StoreKind::I64)]
                } else {
                    &[
                        (0, StoreKind::I8),
                        (1, StoreKind::I8),
                        (2, StoreKind::I16),
                        (4, StoreKind::I32),
                    ]
                };
                assert_eq!(stores, want, "{target:?} {name}: {t}");
            }
        }
    }

    /// Each object's own uses decide its stores: beside a parameter whose
    /// address reaches a call, another parameter splits by field.
    #[test]
    fn each_object_is_decided_by_its_own_uses() {
        const SRC: &str = "struct S { char c; int i; };\n\
            int g(const struct S *p);\n\
            int two(struct S s, struct S t) { return g(&s) + t.i; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(SRC, "two", target);
            let slots = [f.param_local_slots[0], f.param_local_slots[1]];
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let mut stores = [Vec::new(), Vec::new()];
            for v in f.blocks[0].inst_range.clone() {
                let (slot, disp, kind) = match f.insts[v as usize] {
                    Inst::StoreLocal {
                        off, disp, kind, ..
                    } => (off, disp, kind),
                    Inst::Store {
                        addr, disp, kind, ..
                    } => match f.insts[addr as usize] {
                        Inst::LocalAddr(s) => (s, disp, kind),
                        _ => continue,
                    },
                    _ => continue,
                };
                if let Some(k) = slots.iter().position(|&s| s == slot) {
                    stores[k].push((disp, kind));
                }
            }
            assert_eq!(stores[0], [(0, StoreKind::I64)], "{target:?}: {t}");
            let fields = [
                (0, StoreKind::I8),
                (1, StoreKind::I8),
                (2, StoreKind::I16),
                (4, StoreKind::I32),
            ];
            assert_eq!(stores[1], fields, "{target:?}: {t}");
        }
    }

    /// The objects that cannot split are found in one walk of the function,
    /// however many parameters arrive in parts and calls return them.
    #[cfg(feature = "std")]
    #[test]
    fn one_walk_decides_every_object() {
        let calls: alloc::string::String = (0..40)
            .map(|i| alloc::format!("s = mk(s.a + {i}); "))
            .collect();
        let src = alloc::format!(
            "struct P {{ long a, b; }}; struct P mk(long);\n\
             long many(struct P x, struct P y, struct P z) \
             {{ struct P s = x; {calls}return s.a + y.b + z.a; }}"
        );
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(&src, "many", target);
            let n = f.insts.len();
            WALKED.with(|w| w.set(0));
            run_one(&mut f, target);
            let t = text(&f);
            let reads = f.insts.iter().filter(|i| matches!(i, Inst::RetPart { .. }));
            assert_eq!(reads.count(), 80, "{target:?}: {t}");
            assert_eq!(WALKED.with(|w| w.get()), n, "{target:?}: {t}");
        }
    }

    /// A variadic callee keeps its named aggregate in the save area; its
    /// return still takes the parts.
    #[cfg(feature = "headers")]
    #[test]
    fn variadic_callee_keeps_its_named_aggregate() {
        const SRC: &str = "#include <stdarg.h>\n\
            struct P { long a, b; };\n\
            struct P va(struct P p, int n, ...) { va_list ap; va_start(ap, n);\n\
                p.a += va_arg(ap, long); va_end(ap); return p; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(SRC, "va", target);
            let slot = f.param_local_slots[0];
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            assert!(
                !f.insts.iter().any(|i| matches!(i, Inst::ParamPart { .. })),
                "{target:?}: {t}"
            );
            assert_eq!(f.param_local_slots[0], slot, "{target:?}: {t}");
            let returns = f.blocks.iter().filter(|b| {
                matches!(b.terminator, Terminator::Return(Some(v))
                    if matches!(f.insts.get(v as usize), Some(Inst::AggParts { .. })))
            });
            assert_eq!(returns.count(), 1, "{target:?}: {t}");
        }
    }

    /// A union moves as its register's bytes: one 8-byte store of the part
    /// and one 8-byte load for the return. Two `float`s in one SSE
    /// eightbyte keep the prologue and epilogue transfers; an HFA of two
    /// `double`s takes two floating-point parts on AAPCS64 and two SSE
    /// parts on System V.
    #[test]
    fn admission_follows_the_field_tiling() {
        const UNION: &str = "union U { long a; double d; }; union U id(union U u) { return u; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(UNION, "id", target);
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let parts = f.insts.iter().filter(|i| {
                matches!(
                    i,
                    Inst::ParamPart {
                        kind: LoadKind::I64,
                        ..
                    }
                )
            });
            assert_eq!(parts.count(), 1, "{target:?}: {t}");
            let whole = f.insts.iter().any(|i| {
                matches!(
                    i,
                    Inst::StoreLocal {
                        kind: StoreKind::I64,
                        ..
                    } | Inst::Store {
                        kind: StoreKind::I64,
                        ..
                    }
                )
            });
            assert!(whole, "{target:?}: {t}");
            let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
                panic!("{t}")
            };
            assert!(
                matches!(f.insts[r as usize], Inst::AggParts { .. }),
                "{target:?}: {t}"
            );
        }
        const FLOATS: &str = "struct F { float x, y; }; struct F id(struct F u) { return u; }";
        let mut f = walked(FLOATS, "id", Target::LinuxX64);
        let before = text(&f);
        run(core::slice::from_mut(&mut f), Target::LinuxX64);
        assert_eq!(before, text(&f));
        let mut f = walked(FLOATS, "id", Target::LinuxAarch64);
        run(core::slice::from_mut(&mut f), Target::LinuxAarch64);
        let t = text(&f);
        let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
            panic!("{t}")
        };
        let Inst::AggParts { parts, fp_mask, .. } = &f.insts[r as usize] else {
            panic!("{t}")
        };
        assert_eq!((parts.len(), fp_mask.count_ones()), (2, 2), "{t}");
        assert!(f.f32_values[parts[1] as usize], "{t}");
        const DOUBLES: &str = "struct D { double x, y; }; struct D id(struct D u) { return u; }";
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(DOUBLES, "id", target);
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            let parts: Vec<LoadKind> = f
                .insts
                .iter()
                .filter_map(|i| match i {
                    Inst::ParamPart { kind, .. } => Some(*kind),
                    _ => None,
                })
                .collect();
            assert_eq!(parts, [LoadKind::F64, LoadKind::F64], "{target:?}: {t}");
            let Terminator::Return(Some(r)) = f.blocks[0].terminator else {
                panic!("{t}")
            };
            let Inst::AggParts { fp_mask, .. } = &f.insts[r as usize] else {
                panic!("{t}")
            };
            assert_eq!(fp_mask.count_ones(), 2, "{target:?}: {t}");
        }
    }

    /// A call returning in registers: its parts are read right after it,
    /// in part order and per bank, stored into its result temporary, and
    /// the call names no slot. A union's part is read as its bytes.
    #[test]
    fn call_results_are_read_as_parts() {
        const SRC: &str = "struct P { long a, b; }; struct P makep(long);\n\
            struct M { double d; long l; }; struct M makem(long);\n\
            union U { long l; double d; }; union U makeu(long);\n\
            void pair(struct P *a) { *a = makep(1); }\n\
            long mixed(void) { struct M m = makem(1); return m.l; }\n\
            long un(void) { union U u = makeu(1); return u.l; }";
        let parts_after_call = |f: &FunctionSsa| -> Vec<(u8, LoadKind)> {
            let call = f
                .insts
                .iter()
                .position(|i| matches!(i, Inst::Call { .. }))
                .expect("a call");
            f.insts[call + 1..]
                .iter()
                .map_while(|i| match i {
                    Inst::RetPart { slot, kind } => Some((*slot, *kind)),
                    _ => None,
                })
                .collect()
        };
        let slot_of = |f: &FunctionSsa| {
            f.insts.iter().find_map(|i| match i {
                Inst::Call { call, .. } => {
                    let CallOperands { ret_slot_local, .. } = &**call;
                    Some(*ret_slot_local)
                }
                _ => None,
            })
        };
        for target in [Target::LinuxAarch64, Target::LinuxX64] {
            let mut f = walked(SRC, "pair", target);
            run(core::slice::from_mut(&mut f), target);
            let t = text(&f);
            assert_eq!(
                parts_after_call(&f),
                [(0, LoadKind::I64), (1, LoadKind::I64)],
                "{target:?}: {t}"
            );
            assert_eq!(slot_of(&f), Some(0), "{target:?}: {t}");
            let stores = f
                .insts
                .iter()
                .filter(|i| matches!(i, Inst::Store { .. }))
                .count();
            assert!(stores >= 2, "{target:?}: {t}");
            let mut f = walked(SRC, "un", target);
            run(core::slice::from_mut(&mut f), target);
            assert_eq!(slot_of(&f), Some(0), "{target:?}: {}", text(&f));
            assert_eq!(
                parts_after_call(&f),
                [(0, LoadKind::I64)],
                "{target:?}: {}",
                text(&f)
            );
        }
        // System V: the double in xmm0, the long in rax, each slot 0 of its bank.
        let mut f = walked(SRC, "mixed", Target::LinuxX64);
        run(core::slice::from_mut(&mut f), Target::LinuxX64);
        assert_eq!(
            parts_after_call(&f),
            [(0, LoadKind::F64), (0, LoadKind::I64)],
            "{}",
            text(&f)
        );
    }

    /// A direct call to a function on another convention reads the
    /// convention the call emitters read: an `ms_abi` callee returning
    /// eight bytes of `double` returns them in rax, not xmm0.
    #[test]
    fn a_foreign_convention_decides_the_part_registers() {
        const SRC: &str = "struct D1 { double x; };\n\
            __attribute__((ms_abi)) struct D1 msd(void);\n\
            double f(void) { struct D1 d = msd(); return d.x; }";
        let mut f = walked(SRC, "f", Target::LinuxX64);
        assert!(
            f.insts.iter().any(|i| matches!(
                i,
                Inst::Call { call, .. } if call.callee_conv == CallConv::Ms
            )),
            "the direct call carries its callee's convention"
        );
        run(core::slice::from_mut(&mut f), Target::LinuxX64);
        let t = text(&f);
        let parts: Vec<LoadKind> = f
            .insts
            .iter()
            .filter_map(|i| match i {
                Inst::RetPart { kind, .. } => Some(*kind),
                _ => None,
            })
            .collect();
        assert!(parts.iter().all(|&k| k != LoadKind::F64), "{t}");
    }
}
