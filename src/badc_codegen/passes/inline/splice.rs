//! Remap values and merge the callee body and stack frame at each call site.

use super::*;
use crate::badc_codegen::ir::{InstSrc, OnPanic, Rare};
use crate::badc_codegen::passes::invokes;
use crate::badc_codegen::passes::result_in_place::is_result_address;

/// Map a single operand `v` through `remap`. `NO_VALUE` stays.
#[inline]
pub(in super::super) fn map_v(v: ValueId, remap: &[ValueId]) -> ValueId {
    if v == NO_VALUE || (v as usize) >= remap.len() {
        v
    } else {
        remap[v as usize]
    }
}

/// [`map_v`] of what a block returns: `NO_VALUE` for a return of none.
fn map_ret(v: Option<ValueId>, remap: &[ValueId]) -> ValueId {
    v.map_or(NO_VALUE, |v| map_v(v, remap))
}

/// Map every value operand in `inst` through `remap`, in place. Routes
/// through the exhaustive walker: a variant missed here would silently
/// carry a foreign `ValueId` into the target function.
pub(in super::super) fn remap_inst_operands(inst: &mut Inst, remap: &[ValueId]) {
    inst.for_each_operand_mut(|v| *v = map_v(*v, remap));
}

/// Relocate a spliced call's aggregate-return frame slot by the region
/// the callee's own locals moved to; one that hands on where the callee's
/// result goes, by the slot `own`, now names `ret_slot`. A slot that is not
/// a callee own local (`>= 0`) is not relocated and the candidate filter
/// refused the body holding it.
fn shift_ret_slot(inst: &mut Inst, region_base: i64, (own, ret_slot): (i64, i64)) {
    let Some(call) = inst.call_operands_mut() else {
        return;
    };
    let slot = &mut call.ret_slot_local;
    if *slot < 0 && *slot == own {
        *slot = ret_slot;
    } else if *slot < 0 {
        *slot -= region_base;
    }
}

/// A panic that cannot leave the call `on_panic` describes leaves none of the body in its place.
/// The body keeps its own cleanups.
fn keep_panics(inst: &mut Inst, on_panic: OnPanic) {
    if on_panic == OnPanic::Never
        && let Some(call) = inst.call_operands_mut()
        && call.on_panic != OnPanic::CleansUp
    {
        call.on_panic = OnPanic::Never;
    }
}

/// A call of a body spliced where bodies around it hold `around` cells.
fn nest(inst: &mut Inst, around: i64) {
    if let Some(call) = inst.call_operands_mut() {
        call.cells_around += around;
    }
}

/// How the result of an aggregate-returning callee gets from the address it
/// returns to the caller's return slot.
enum ResultCopy {
    /// The callee builds it there.
    InPlace,
    /// By a load and a store per piece, which scalar replacement matches
    /// with the accesses of the fields.
    Pieces(Vec<(u32, u32)>),
    /// By a block copy.
    Whole(i64),
}

impl ResultCopy {
    /// The most pieces an aggregate is copied in.
    const MAX_PIECES: usize = 16;

    fn of(callee: &FunctionSsa, whole_vector: u32) -> Option<Self> {
        let desc = &callee.agg_descs[callee.ret_agg? as usize];
        let builds_there = callee.blocks.iter().all(|b| match b.terminator {
            Terminator::Return(Some(v)) => is_result_address(callee, v),
            _ => true,
        });
        let pieces = agg_pieces(desc, whole_vector);
        Some(match builds_there {
            true => Self::InPlace,
            false if pieces.len() > Self::MAX_PIECES => Self::Whole(i64::from(desc.size)),
            false => Self::Pieces(pieces),
        })
    }

    /// The instructions it takes.
    fn len(&self) -> u32 {
        match self {
            Self::InPlace => 0,
            Self::Pieces(pieces) => 1 + 2 * pieces.len() as u32,
            Self::Whole(_) => 2,
        }
    }
}

/// Translate a callee inst into the caller's value space. `ParamRef`
/// resolves to the matching call-site argument; every other operand
/// runs through `callee_remap`. `args` is already in the caller's
/// remapped space.
fn rewrite_callee_inst(
    inst: &Inst,
    args: &[ValueId],
    callee_remap: &[ValueId],
    agg_map: &[u32],
    pack: &ArgPack,
) -> Option<Inst> {
    match inst {
        Inst::ParamRef { idx, .. } => {
            let i = *idx as usize;
            if i < args.len() {
                // Wrap the substituted arg in a benign no-op that the
                // caller's later inst-walk will reference. The args
                // already live in the caller's value space, so we
                // simply mark the slot to be redirected via the
                // callee_remap built by `inline_caller`.
                None
            } else {
                // Out-of-range ParamRef -- leave inst untouched so the
                // candidate filter's invariants surface as a bug
                // rather than silent corruption.
                Some(inst.clone())
            }
        }
        _ => {
            // Every operand of a callee inst names a callee value, so the
            // whole inst routes through `callee_remap`. A `Phi` is handled
            // by the splice before it reaches here (its predecessor block
            // ids also need shifting).
            let mut copy = inst.clone();
            remap_inst_operands(&mut copy, callee_remap);
            remap_inst_agg_descs(&mut copy, agg_map);
            pack.expand(&mut copy, args);
            Some(copy)
        }
    }
}

/// Frame slots holding a by-value aggregate parameter's bytes. These are
/// `param_local_slots` entries: storage no instruction writes, filled by
/// the prologue from the incoming argument registers.
pub(super) fn param_agg_slots(c: &FunctionSsa) -> BTreeSet<i64> {
    c.param_aggs
        .iter()
        .enumerate()
        .filter(|(_, a)| a.is_some())
        .filter_map(|(i, _)| c.param_local_slots.get(i).copied())
        .filter(|&s| s != 0)
        .collect()
}

/// Whether the splice must reproduce the prologue's copy of a by-value
/// aggregate argument into the parameter's cell, rather than binding the
/// cell to the caller's argument address.
///
/// Binding is the cheaper form and observationally equal while nothing
/// writes the caller's object for the body's duration (C99 6.5.2.2p4:
/// the parameter holds the argument's value as of the call). The pass
/// has no alias analysis, so any write the body makes outside its own
/// frame slots is taken to reach that object and forces the copy. The
/// binding reaches the cell's `LocalAddr` reads only, so a `LoadLocal` of
/// the cell -- a `long double` parameter's read -- forces it too.
///
/// The match is exhaustive by design: a new instruction must be
/// classified here rather than defaulting to "cannot write".
pub(super) fn needs_param_agg_copy(c: &FunctionSsa) -> bool {
    let agg_slots = param_agg_slots(c);
    if agg_slots.is_empty() {
        return false;
    }
    // An address the callee owns: one of its own frame slots. A bound
    // parameter cell names the caller's object, so it is not one.
    let own = |v: ValueId| {
        matches!(c.insts.get(v as usize),
            Some(Inst::LocalAddr(s)) if *s < 0 && !agg_slots.contains(s))
    };
    c.insts.iter().any(|i| match i {
        Inst::Store { addr, .. } | Inst::SegStore { addr, .. } => !own(*addr),
        Inst::Mcpy { dst, .. } | Inst::Mzero { dst, .. } => !own(*dst),
        // A copy re-names an address without writing through it.
        Inst::Copy { .. } | Inst::NonZero(_) => false,
        // A scaled index can leave the base object.
        Inst::StoreIndexed { .. } => true,
        Inst::StoreLocal { off, .. } | Inst::LoadLocal { off, .. } => agg_slots.contains(off),
        Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. }
        | Inst::AtomicStore { .. }
        | Inst::MaskedStore { .. } => true,
        Inst::AtomicLoad { .. }
        | Inst::ParamPart { .. }
        | Inst::RetPart { .. }
        | Inst::AsmOut { .. }
        | Inst::AggParts { .. } => false,
        Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. } => true,
        // Extended asm writes through its output operands' destination
        // addresses; a `"memory"` clobber widens that to anything, and
        // stack-pointer asm is outside the model entirely.
        Inst::InlineAsm { asm, args } => {
            asm.clobber_memory
                || asm.references_sp()
                || asm
                    .operands
                    .iter()
                    .zip(args)
                    .any(|(o, &a)| o.is_output && !own(a))
        }
        Inst::Intrinsic { .. } => true,
        // The stores a SIMD instruction performs are the ones the table
        // names, each through an operand address.
        Inst::Simd { op, args, .. } => simd::get(*op)
            .stores()
            .any(|(i, _)| !args.get(i).is_some_and(|&a| own(a))),
        Inst::Imm(_)
        | Inst::Undef
        | Inst::ExceptionCode
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::BlockAddr(_)
        | Inst::LocalAddr(_)
        | Inst::TlsAddr(_)
        | Inst::ParentLocalAddr { .. }
        | Inst::Load { .. }
        | Inst::LoadIndexed { .. }
        | Inst::SegLoad { .. }
        | Inst::Binop { .. }
        | Inst::BinopI { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::Fma { .. }
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. }
        | Inst::Udiv128 { .. }
        | Inst::Extend { .. }
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::FpCast { .. }
        | Inst::SimdVal { .. }
        | Inst::VecBinop { .. }
        | Inst::VecInsert { .. }
        | Inst::VecSplat { .. }
        | Inst::VecConst { .. }
        | Inst::VecExtract { .. }
        | Inst::Select { .. }
        | Inst::AllocaInit(_)
        | Inst::LifetimeEnd(_)
        | Inst::ParamRef { .. }
        | Inst::Phi { .. } => false,
    })
}

/// The argument list a splice binds the callee's parameters to, with
/// every by-value aggregate argument in address form.
///
/// There are two call-site forms for such an argument. Usually the
/// operand is the address of the caller's copy and `arg_aggs[i]` names
/// the layout the host ABI marshals it by. When the callee's declared
/// parameter list is not in scope at the call site -- a redeclaration
/// that drops it, or a call past the declared parameters -- the walker
/// instead loads the aggregate's single eightbyte into a machine word
/// and leaves `arg_aggs[i]` unset. The splice copies from the operand
/// into the parameter's cell, so it needs the address: recover the one
/// that load reads, which is the address of the caller's copy either
/// way.
///
/// `agg_parts` rewrites an address-form argument of a register-passed
/// aggregate into the value of its pieces (`Inst::AggParts`), which names
/// no object to copy from.
///
/// `None` when a value-form argument is not a recoverable load, or an
/// argument is such pieces, so the caller declines the site rather than
/// copying from a value where the body needs an address; the call passes
/// the pieces.
pub(super) fn splice_arg_addresses(
    insts: &[Inst],
    args: &[ValueId],
    arg_aggs: &[Option<u32>],
    callee: &FunctionSsa,
) -> Option<Vec<ValueId>> {
    // Parameters whose cell the splice fills from the argument; mirrors
    // the `param_slot_copy` list `splice_sites` builds.
    let copied = |i: usize| {
        callee.param_aggs.get(i).copied().flatten().is_some()
            && callee.param_local_slots.get(i).copied().unwrap_or(0) != 0
    };
    let pieces = |i: usize| matches!(insts.get(args[i] as usize), Some(Inst::AggParts { .. }));
    if (0..args.len()).any(|i| copied(i) && pieces(i)) {
        return None;
    }
    let value_form = |i: usize| copied(i) && arg_aggs.get(i).copied().flatten().is_none();
    if !(0..args.len()).any(value_form) {
        return Some(args.to_vec());
    }
    let mut out = args.to_vec();
    for (i, slot) in out.iter_mut().enumerate() {
        if !value_form(i) {
            continue;
        }
        // The value form is the walker's whole-eightbyte load off the
        // aggregate's address; any other shape leaves nothing to recover.
        match insts.get(*slot as usize) {
            Some(Inst::Load {
                addr,
                disp: 0,
                kind: LoadKind::I64,
                volatile: false,
                ..
            }) => *slot = *addr,
            _ => return None,
        }
        // The operand must not also reach a scalar read of the same
        // parameter, which would want the loaded word rather than the
        // address. The walker emits no such read for an aggregate
        // parameter; decline rather than rely on that.
        let scalar_read = callee.insts.iter().any(|c| match c {
            Inst::ParamRef { idx, .. } => *idx as usize == i,
            Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => *off - 2 == i as i64,
            _ => false,
        });
        if scalar_read {
            return None;
        }
    }
    Some(out)
}

/// Rewrite a spliced call's aggregate-layout indices from the callee's
/// `agg_descs` table into the caller's. `agg_descs` is per-function, so
/// a copied instruction that names a callee layout would otherwise
/// index whatever sits at that position in the caller.
fn remap_inst_agg_descs(inst: &mut Inst, agg_map: &[u32]) {
    let (arg_aggs, ret_agg) = match inst {
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands {
                arg_aggs, ret_agg, ..
            } = &mut **call;
            (arg_aggs, ret_agg)
        }
        _ => return,
    };
    for a in arg_aggs.iter_mut().flatten() {
        *a = agg_map[*a as usize];
    }
    // The return layout decides the call's return convention, so a
    // spliced call whose callee returns an aggregate re-interns it with
    // the arguments'.
    if let Some(r) = ret_agg.as_mut() {
        *r = agg_map[*r as usize];
    }
}

/// Enter the callee's aggregate layouts into the caller's table and
/// return the callee-index -> caller-index map [`remap_inst_agg_descs`]
/// rewrites through.
fn merge_agg_descs(
    caller: &mut Vec<crate::badc_codegen::ir::AggDesc>,
    callee: &[crate::badc_codegen::ir::AggDesc],
) -> Vec<u32> {
    callee.iter().map(|d| d.intern(caller)).collect()
}

/// Rewrite block terminators through the caller's value remap.
pub(in super::super) fn remap_terminator(term: &mut Terminator, remap: &[ValueId]) {
    match term {
        Terminator::Jmp(_)
        | Terminator::TailExt(_)
        | Terminator::AsmGoto { .. }
        | Terminator::Invoke { .. }
        | Terminator::Unreachable => {}
        Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } => {
            *cond = map_v(*cond, remap);
        }
        Terminator::GotoIndirect { target } => {
            *target = map_v(*target, remap);
        }
        Terminator::JumpTable { idx, .. } => {
            *idx = map_v(*idx, remap);
        }
        Terminator::Return(v) => {
            *v = v.map(|v| map_v(v, remap));
        }
    }
}

/// The kind a join phi merging `func`'s floating returns takes: `F32` for a
/// `float`, `F64` for a `double`, when each `Return` names a floating
/// result or a constant; `None` otherwise, a `long double` included.
pub(super) fn fp_join_kind(func: &FunctionSsa) -> Option<LoadKind> {
    use crate::badc_codegen::types::{is_double_ty, is_float_ty, is_long_double_ty};
    let tag = func.ret_type_tag?;
    let kind = match () {
        _ if is_long_double_ty(tag) => return None,
        _ if is_float_ty(tag) => LoadKind::F32,
        _ if is_double_ty(tag) => LoadKind::F64,
        _ => return None,
    };
    let holds = |v: ValueId| match func.insts.get(v as usize) {
        Some(Inst::Imm(_)) => true,
        Some(inst) => crate::badc_codegen::ssa::reg_alloc::produces_fp_result(inst),
        None => false,
    };
    func.blocks
        .iter()
        .all(|b| !matches!(b.terminator, Terminator::Return(v) if !v.is_some_and(holds)))
        .then_some(kind)
}

/// Splice a single multi-block callee into `caller` at the call site
/// named by `(splice_block_idx, call_pc)`. The caller's block layout
/// after the splice:
///
/// * caller blocks `0..splice_block_idx`: unchanged.
/// * caller block `splice_block_idx`: rebuilt as the prefix --
///   carries the original block's leading insts up to but not
///   including the call; terminator becomes `Jmp(callee_entry)`.
/// * a synthetic postfix block at `splice_block_idx + 1`: carries
///   the original block's trailing insts plus the original
///   terminator.
/// * caller blocks `splice_block_idx + 1..` (original indices)
///   shift up by 1.
/// * callee blocks appended at the end, terminator block-ids offset
///   by the new caller block count. A single callee `Return(v)`
///   becomes `Jmp(postfix)`; `v` (in the post-remap caller space)
///   feeds the call's old `ValueId` for every later use. With more than
///   one `Return`, each becomes `Jmp(join)` where a synthetic join block
///   holds a phi merging the per-return values; the phi feeds the call's
///   old `ValueId`, and the join branches to the postfix.
/// * a `JumpTable` or `AsmGoto` callee block keeps its terminator; its
///   `jump_tables` row is cloned into the caller with the successor
///   block ids shifted, and the terminator's row index shifted past the
///   caller's own rows.
/// Scalar (offset, width) pieces covering an aggregate's fields, for the
/// per-field copy an aggregate-returning splice emits. Non-overlapping
/// flat fields are used as-is so a caller's field read matches a piece
/// exactly; overlapping fields (a union) fall back to power-of-two
/// chunks of the merged ranges. A field whose size is not a load width is
/// chunked the same way unless it is a 16-byte vector; a wider vector one
/// load moves (`whole_vector`) is one piece. Padding bytes are not copied;
/// they hold unspecified values either way (C99 6.2.6.1p6).
/// Alignment an aggregate piece at `off` is proven to have, as
/// [`Inst::Load`] records it: zero when the object's own alignment
/// already covers the piece width.
fn piece_align(agg_align: u32, off: u32, size: u32) -> u8 {
    let at = crate::badc_codegen::offset_align(agg_align, off as i64);
    if at >= size { 0 } else { at as u8 }
}

fn agg_pieces(d: &crate::badc_codegen::ir::AggDesc, whole_vector: u32) -> Vec<(u32, u32)> {
    if d.is_vector() && d.size > 16 && d.size <= whole_vector {
        return alloc::vec![(0, d.size)];
    }
    let mut fields: Vec<(u32, u32)> = d.fields.iter().map(|f| (f.offset, f.size)).collect();
    // The fields of an aggregate that no convention passes in registers can be left out.
    if fields.is_empty() {
        fields.push((0, d.size));
    }
    fields.sort_unstable();
    fields.dedup();
    let overlap = fields.windows(2).any(|w| w[0].0 + w[0].1 > w[1].0);
    let ranges: Vec<(u32, u32)> = if overlap {
        // Merge into maximal covered ranges.
        let mut merged: Vec<(u32, u32)> = Vec::new();
        for &(off, size) in &fields {
            match merged.last_mut() {
                Some((_, end)) if off <= *end => *end = (*end).max(off + size),
                _ => merged.push((off, off + size)),
            }
        }
        merged.iter().map(|&(lo, hi)| (lo, hi - lo)).collect()
    } else {
        fields
    };
    let vector = |off: u32, size: u32| {
        size == 16
            && d.fields.iter().any(|f| {
                f.offset == off
                    && f.size == 16
                    && matches!(
                        f.kind,
                        crate::badc_codegen::abi_classify::ScalarKind::Vector
                    )
            })
    };
    let mut pieces = Vec::new();
    for (off, size) in ranges {
        if !overlap && (matches!(size, 1 | 2 | 4 | 8) || vector(off, size)) {
            pieces.push((off, size));
            continue;
        }
        let (mut at, end) = (off, off + size);
        while at < end {
            let mut w = 8u32;
            while w > 1 && (at % w != 0 || at + w > end) {
                w /= 2;
            }
            pieces.push((at, w));
            at += w;
        }
    }
    pieces
}

fn piece_kinds(size: u32) -> (LoadKind, StoreKind) {
    match size {
        32 => (LoadKind::V256, StoreKind::V256),
        16 => (LoadKind::V128, StoreKind::V128),
        1 => (LoadKind::U8, StoreKind::I8),
        2 => (LoadKind::U16, StoreKind::I16),
        4 => (LoadKind::U32, StoreKind::I32),
        _ => (LoadKind::I64, StoreKind::I64),
    }
}

/// The callee's own objects (`off < 0`) with a lifetime marker that an
/// aggregate `Return` may hand out, each returned address traced through
/// phis, copies and constant offsets to the `LocalAddr` it derives from.
/// An address of any other origin may name every marked object.
fn returned_marked_slots(callee: &FunctionSsa) -> BTreeSet<i64> {
    let marked: BTreeSet<i64> = callee
        .insts
        .iter()
        .filter_map(|i| match i {
            Inst::LifetimeEnd(off) if *off < 0 => Some(*off),
            _ => None,
        })
        .collect();
    let mut work: Vec<ValueId> = callee
        .blocks
        .iter()
        .filter_map(|b| match b.terminator {
            Terminator::Return(v) => v,
            _ => None,
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut out = BTreeSet::new();
    while let Some(v) = work.pop() {
        if !seen.insert(v) {
            continue;
        }
        match callee.insts.get(v as usize) {
            Some(Inst::LocalAddr(s)) => {
                if marked.contains(s) {
                    out.insert(*s);
                }
            }
            Some(Inst::Phi { incoming, .. }) => work.extend(incoming.iter().map(|&(_, x)| x)),
            Some(Inst::Copy { value, .. }) => work.push(*value),
            Some(Inst::BinopI {
                op: BinOp::Add | BinOp::Sub,
                lhs,
                ..
            }) => work.push(*lhs),
            Some(Inst::ParamRef { .. } | Inst::ImmData(_)) => {}
            _ => return marked,
        }
    }
    out
}

/// A multi-block splice a round takes: the call site, its callee, the
/// argument addresses [`splice_arg_addresses`] bound, the site's return
/// slot, and the frame region the callee's slots take.
struct Site<'a> {
    block: usize,
    call_pc: u32,
    callee: Callee<'a>,
    args: Vec<ValueId>,
    pack: ArgPack,
    ret_slot: i64,
    region_base: i64,
    on_panic: OnPanic,
    /// Cells around the callee's own calls ([`CallOperands::cells_around`]).
    around: i64,
}

/// What a site's splice derives before the emission, and the ids the
/// counting pass assigns it.
struct SitePlan<'a> {
    callee: &'a FunctionSsa,
    facts: &'a CalleeFacts,
    call_pc: u32,
    args: &'a [ValueId],
    pack: &'a ArgPack,
    ret_slot: i64,
    region_base: i64,
    needed: i64,
    ret_copy: Option<ResultCopy>,
    ret_align: u32,
    /// The instruction for the address of the memory for the result.
    result_address: Inst,
    held_ends: BTreeSet<i64>,
    param_slot_copy: Vec<(i64, usize, u32)>,
    param_slot_arg: BTreeMap<i64, usize>,
    param_cell_reloc: BTreeMap<i64, i64>,
    returned_ends: Vec<i64>,
    use_join: bool,
    agg_map: Vec<u32>,
    /// The caller row the callee's first jump-table row becomes.
    jt_base: u32,
    /// The caller block id of the callee's entry block.
    callee_base: u32,
    /// The block the call's continuation opens, which the returns reach.
    postfix_id: u32,
    join_id: u32,
    pieces_base: u32,
    agg_join_phi: ValueId,
    callee_remap: Vec<ValueId>,
    on_panic: OnPanic,
    around: i64,
}

impl<'a> SitePlan<'a> {
    fn new(site: &'a Site<'a>, original: &mut FunctionSsa, whole_vector: u32, fresh: bool) -> Self {
        let Callee {
            body: callee,
            facts,
        } = site.callee;
        // For an aggregate-returning callee the postfix block opens with a
        // per-field copy from the returned address into the caller's return
        // slot -- the register transfer a non-inlined call performs. The call
        // result has no scalar value (the caller reads its own slot), so
        // `remap[call_pc]` stays NO_VALUE.
        let ret_copy = ResultCopy::of(callee, whole_vector);
        // The caller's own result can go to memory of its caller.
        let result_address =
            match site.ret_slot < 0 && site.ret_slot == original.indirect_result_slot {
                true => Inst::LoadLocal {
                    off: site.ret_slot,
                    disp: 0,
                    kind: LoadKind::I64,
                    volatile: false,
                },
                false => Inst::LocalAddr(site.ret_slot),
            };
        // The pieces are read from the caller's object, so its own
        // alignment bounds each read; the return slot they land in is a
        // frame slot and needs no bound.
        let ret_align = callee
            .ret_agg
            .map_or(0, |i| callee.agg_descs[i as usize].align);
        // The callee ends a returned object's lifetime ahead of its `Return`,
        // which reads it out of line; spliced, the postfix copy reads it, so
        // its markers move to follow the copy.
        let held_ends = if ret_copy.is_some() {
            returned_marked_slots(callee)
        } else {
            BTreeSet::new()
        };
        // Frame slots holding a register-passed struct parameter's bytes,
        // mapped to (parameter index, layout). The cell relocates into the
        // caller frame with the callee's other own locals; the prefix copies
        // the argument into it, which is what the prologue does out of line.
        // `splice_arg_addresses` normalized each such argument to the address
        // of the caller's copy, so it is the copy's source. A cell the body
        // never names is unobservable and takes no copy.
        let names_slot = |s: i64| {
            callee.insts.iter().any(|i| match i {
                Inst::LocalAddr(o)
                | Inst::LoadLocal { off: o, .. }
                | Inst::StoreLocal { off: o, .. } => *o == s,
                _ => false,
            })
        };
        let param_slot_copy: Vec<(i64, usize, u32)> = if needs_param_agg_copy(callee) {
            callee
                .param_aggs
                .iter()
                .enumerate()
                .filter_map(|(i, a)| a.map(|d| (i, d)))
                .filter_map(|(i, d)| callee.param_local_slots.get(i).map(|&s| (s, i, d)))
                .filter(|&(s, ..)| s != 0 && names_slot(s))
                .collect()
        } else {
            Vec::new()
        };
        // Cells with no copy bind to the caller's argument instead; the body's
        // `LocalAddr(slot)` reads resolve to it and no instruction is emitted.
        let param_slot_arg: BTreeMap<i64, usize> = if param_slot_copy.is_empty() {
            callee
                .param_aggs
                .iter()
                .enumerate()
                .filter(|(_, a)| a.is_some())
                .filter_map(|(i, _)| callee.param_local_slots.get(i).map(|&s| (s, i)))
                .filter(|&(s, _)| s != 0)
                .collect()
        } else {
            BTreeMap::new()
        };
        // Multiple returns route through a synthetic join block appended after
        // the callee blocks; its phi merges the per-return values -- for an
        // aggregate return, the per-return result addresses the postfix copy
        // reads. A void multi-return has no value to merge and needs no join.
        // A single return keeps the direct `Jmp(postfix)`.
        let n_returns = (callee.blocks.iter())
            .filter(|b| matches!(b.terminator, Terminator::Return(_)))
            .count();
        let non_void_return =
            (callee.blocks.iter()).any(|b| matches!(b.terminator, Terminator::Return(Some(_))));
        let region_base = site.region_base;
        // Frame-kept parameter cells -- the cell's address is taken, an access
        // is volatile, or an access whose value the body consumes -- relocate
        // into fresh caller slots below the callee's relocated own locals. A
        // spilled cell's kept prologue spill (`StoreLocal` of the `ParamRef`,
        // first access by construction) initializes the relocated cell with
        // the remapped argument value; a materialized cell has no spill and
        // the prefix synthesizes that store instead. A cell touched only by
        // dead non-volatile accesses keeps the established drop.
        let param_cell_reloc: BTreeMap<i64, i64> = (facts.relocated.iter())
            .enumerate()
            .map(|(i, &s)| (s, -(region_base + callee.locals + i as i64 + 1)))
            .collect();
        // The callee's objects end when it returns (C99 6.2.4p2). In slots of
        // their own, those reached through an address that state no end of
        // their own state it at the head of the continuation, so the repack
        // bounds them as the shared region did.
        let returned_ends: Vec<i64> = if fresh {
            let marked: BTreeSet<i64> = (callee.insts.iter())
                .filter_map(|i| match *i {
                    Inst::LifetimeEnd(s) => Some(s),
                    _ => None,
                })
                .collect();
            (callee.insts.iter())
                .filter_map(|i| match *i {
                    Inst::LocalAddr(s) if marked.contains(&s) || held_ends.contains(&s) => None,
                    Inst::LocalAddr(s) if s < 0 => Some(s - region_base),
                    Inst::LocalAddr(s) => param_cell_reloc.get(&s).copied(),
                    _ => None,
                })
                .collect::<BTreeSet<i64>>()
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        SitePlan {
            callee,
            facts,
            call_pc: site.call_pc,
            args: &site.args,
            pack: &site.pack,
            ret_slot: site.ret_slot,
            region_base,
            needed: callee.locals + facts.relocated.len() as i64,
            ret_copy,
            ret_align,
            result_address,
            held_ends,
            param_slot_copy,
            param_slot_arg,
            param_cell_reloc,
            returned_ends,
            use_join: n_returns > 1 && non_void_return,
            agg_map: merge_agg_descs(&mut original.agg_descs, &callee.agg_descs),
            jt_base: 0,
            callee_base: 0,
            postfix_id: 0,
            join_id: 0,
            pieces_base: 0,
            agg_join_phi: NO_VALUE,
            callee_remap: vec![NO_VALUE; callee.insts.len()],
            on_panic: site.on_panic,
            around: site.around,
        }
    }

    /// The argument a live callee instruction stands for, taking no
    /// instruction of its own: a parameter read at its full width, through
    /// its `ParamRef` or its forwarded cell, and a bound parameter cell's
    /// address.
    fn stands_for_arg(&self, ce_pc: usize) -> Option<usize> {
        match &self.callee.insts[ce_pc] {
            Inst::ParamRef { idx, kind } if param_read_insts(*kind) == 0 => Some(*idx as usize),
            Inst::LoadLocal {
                disp: 0, off, kind, ..
            } if self.facts.forwarded.contains(off) && param_read_insts(*kind) == 0 => {
                Some((*off - 2) as usize)
            }
            Inst::LocalAddr(s) => self.param_slot_arg.get(s).copied(),
            _ => None,
        }
    }

    /// Point each instruction that stands for an argument, and a result
    /// that is one, at the id `remap` holds for it; whether any moved. An
    /// argument that is another site's result has its id once that site is
    /// counted, which block order places on either side of this one.
    fn settle_arguments(&mut self, remap: &mut [ValueId]) -> bool {
        let callee = self.callee;
        let mut moved = false;
        for ce_pc in callee.blocks.iter().flat_map(|b| b.inst_range.clone()) {
            let ce_pc = ce_pc as usize;
            if !self.facts.live[ce_pc] {
                continue;
            }
            if let Some(i) = self.stands_for_arg(ce_pc) {
                let arg = self.args.get(i).map_or(NO_VALUE, |&a| map_v(a, remap));
                moved |= core::mem::replace(&mut self.callee_remap[ce_pc], arg) != arg;
            }
        }
        if self.ret_copy.is_none() && !self.use_join {
            for cblock in &callee.blocks {
                if let Terminator::Return(v) = cblock.terminator {
                    let result = map_ret(v, &self.callee_remap);
                    moved |=
                        core::mem::replace(&mut remap[self.call_pc as usize], result) != result;
                }
            }
        }
        moved
    }

    /// Assign ids to the callee body's instructions from `at`, as the
    /// emission will issue them, and the call's result; `remap` holds the
    /// caller's ids, which the arguments read.
    fn count_body(&mut self, remap: &mut [ValueId], at: &mut u32) {
        let callee = self.callee;
        let counted_args: Vec<ValueId> = self.args.iter().map(|&a| map_v(a, remap)).collect();
        for cblock in &callee.blocks {
            for ce_pc in cblock.inst_range.clone() {
                let slot = &mut self.callee_remap[ce_pc as usize];
                // Dropped by the emission; reserve no id.
                if !self.facts.live[ce_pc as usize] {
                    *slot = NO_VALUE;
                    continue;
                }
                let mut take = || {
                    *at += 1;
                    *at - 1
                };
                *slot = match &callee.insts[ce_pc as usize] {
                    Inst::ParamRef { idx, kind } => {
                        let arg = counted_args.get(*idx as usize).copied().unwrap_or(NO_VALUE);
                        if param_read_insts(*kind) == 0 {
                            arg
                        } else {
                            take()
                        }
                    }
                    // A forwarded parameter cell's read takes the same
                    // width conversion against the call-site argument.
                    Inst::LoadLocal {
                        disp: 0, off, kind, ..
                    } if self.facts.forwarded.contains(off) => {
                        let arg =
                            (counted_args.get((*off - 2) as usize).copied()).unwrap_or(NO_VALUE);
                        if param_read_insts(*kind) == 0 {
                            arg
                        } else {
                            take()
                        }
                    }
                    // A bound parameter cell resolves to the caller's
                    // argument; no instruction is emitted for it.
                    Inst::LocalAddr(s) if self.param_slot_arg.contains_key(s) => counted_args
                        .get(self.param_slot_arg[s])
                        .copied()
                        .unwrap_or(NO_VALUE),
                    Inst::LocalAddr(s) if *s < 0 || *s >= 2 => take(),
                    Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. }
                        if *off < 0 || self.param_cell_reloc.contains_key(off) =>
                    {
                        take()
                    }
                    // A callee object's marker moves with the object. The
                    // region's other occupants are the objects of splices
                    // that ran before this one or run after it, never
                    // during it, so the end it states holds for them too.
                    // A returned object's marker follows the postfix copy.
                    Inst::LifetimeEnd(off) if *off < 0 && !self.held_ends.contains(off) => take(),
                    Inst::LoadLocal { .. }
                    | Inst::StoreLocal { .. }
                    | Inst::AllocaInit(_)
                    | Inst::LifetimeEnd(_) => NO_VALUE,
                    _ => take(),
                };
            }
        }
        // The call result. One return maps directly; multiple feed the join
        // phi one past the spliced callee body. A void multi-return has no
        // value. An aggregate return has no scalar result either -- the
        // postfix copy writes the caller's return slot -- but its
        // multi-return join phi (over the result addresses) sits at the
        // same reserved id.
        if self.ret_copy.is_some() {
            if self.use_join {
                self.agg_join_phi = *at;
            }
        } else if self.use_join {
            remap[self.call_pc as usize] = *at;
        } else {
            for cblock in &callee.blocks {
                if let Terminator::Return(v) = cblock.terminator {
                    remap[self.call_pc as usize] = map_ret(v, &self.callee_remap);
                }
            }
        }
        if self.use_join {
            *at += 1;
        }
    }

    /// The address the aggregate-return copy reads: the single Return's
    /// mapped result address, or the join phi merging the per-return ones.
    fn agg_ret_src(&self) -> ValueId {
        if self.ret_copy.is_none() {
            return NO_VALUE;
        }
        if self.use_join {
            return self.agg_join_phi;
        }
        let mut src = NO_VALUE;
        for cblock in &self.callee.blocks {
            if let Terminator::Return(v) = cblock.terminator {
                src = map_ret(v, &self.callee_remap);
            }
        }
        src
    }
}

/// The instruction stream a splice builds, with its parallel tables.
#[derive(Default)]
struct Emitted {
    insts: Vec<Inst>,
    src: Vec<InstSrc>,
    f32: Vec<bool>,
    /// The position [`Self::push`] gives: the call site of the body spliced.
    at: InstSrc,
}

impl Emitted {
    fn push(&mut self, inst: Inst, f32: bool) -> ValueId {
        self.insts.push(inst);
        self.src.push(self.at);
        self.f32.push(f32);
        self.len() - 1
    }

    fn len(&self) -> u32 {
        self.insts.len() as u32
    }
}

/// The position of instruction `pc` of `callee` once inlined: that of the call, or its own where
/// the call has none, as in a generated entry wrapper.
fn inlined_src(call: InstSrc, callee: &FunctionSsa, pc: u32) -> InstSrc {
    match call.line {
        0 => (callee.inst_src.get(pc as usize).copied()).unwrap_or_default(),
        _ => call,
    }
}

/// Append one site's callee body to `out` and its blocks to `new_blocks`,
/// each instruction translated into the caller's values, frame and block
/// numbering; a multi-return callee ends in the join phi and the jump to
/// the postfix.
fn emit_callee_body(
    p: &mut SitePlan<'_>,
    out: &mut Emitted,
    remap: &[ValueId],
    new_blocks: &mut Vec<Block>,
) {
    let callee = p.callee;
    let remapped_args: Vec<ValueId> = p.args.iter().map(|&a| map_v(a, remap)).collect();
    let shift = |b: BlockId| b + p.callee_base;
    let mut phi_incoming: Vec<(BlockId, ValueId)> = Vec::new();
    let call_src = out.at;
    for (ci, cblock) in callee.blocks.iter().enumerate() {
        let block_start = out.len();
        for ce_pc in cblock.inst_range.clone() {
            out.at = inlined_src(call_src, callee, ce_pc);
            // A superseded arena entry the emit issues nothing for.
            if !p.facts.live[ce_pc as usize] {
                p.callee_remap[ce_pc as usize] = NO_VALUE;
                continue;
            }
            let cinst = &callee.insts[ce_pc as usize];
            let f32 = (callee.f32_values.get(ce_pc as usize).copied()).unwrap_or(false);
            let relocated = |off: i64| {
                if off < 0 {
                    off - p.region_base
                } else {
                    p.param_cell_reloc[&off]
                }
            };
            let id = match cinst {
                // Reproduce the phi in the caller: incoming values route
                // through `callee_remap`; predecessor block ids shift into
                // the caller's numbering.
                Inst::Phi { incoming, kind } => {
                    let incoming = (incoming.iter())
                        .map(|&(pred, v)| (shift(pred), map_v(v, &p.callee_remap)))
                        .collect();
                    out.push(
                        Inst::Phi {
                            incoming,
                            kind: *kind,
                        },
                        f32,
                    )
                }
                Inst::ParamRef { idx, kind } => {
                    let arg = remapped_args
                        .get(*idx as usize)
                        .copied()
                        .unwrap_or(NO_VALUE);
                    splice_param_ref(
                        *kind,
                        arg,
                        out.at,
                        &mut out.insts,
                        &mut out.src,
                        &mut out.f32,
                    )
                }
                // A forwarded parameter cell: the argument value the
                // caller would have placed in its outgoing stack slot,
                // taking the read's width conversion.
                Inst::LoadLocal {
                    disp: 0, off, kind, ..
                } if p.facts.forwarded.contains(off) => {
                    let arg = (remapped_args.get((*off - 2) as usize).copied()).unwrap_or(NO_VALUE);
                    splice_param_ref(
                        *kind,
                        arg,
                        out.at,
                        &mut out.insts,
                        &mut out.src,
                        &mut out.f32,
                    )
                }
                // A bound parameter cell resolves to the caller's
                // argument, mirroring the counting pass.
                Inst::LocalAddr(s) if p.param_slot_arg.contains_key(s) => {
                    (remapped_args.get(p.param_slot_arg[s]).copied()).unwrap_or(NO_VALUE)
                }
                // A relocated slot access: a callee own local (negative)
                // shifts below the caller's own locals; a materialized
                // parameter cell takes its fresh slot from
                // `param_cell_reloc`. The remaining cells (0, 1, dead
                // parameter spills) and the alloca init carry no live
                // value into the body and are dropped.
                Inst::LocalAddr(s) if *s < 0 || *s >= 2 => {
                    out.push(Inst::LocalAddr(relocated(*s)), false)
                }
                // Where the result goes, which the prologue takes from the
                // call out of line.
                Inst::LoadLocal { off, .. } if *off < 0 && *off == callee.indirect_result_slot => {
                    out.push(p.result_address.clone(), false)
                }
                Inst::LoadLocal {
                    off,
                    disp,
                    kind,
                    volatile,
                } if *off < 0 || p.param_cell_reloc.contains_key(off) => out.push(
                    Inst::LoadLocal {
                        off: relocated(*off),
                        disp: *disp,
                        kind: *kind,
                        volatile: *volatile,
                    },
                    f32,
                ),
                Inst::StoreLocal {
                    off,
                    disp,
                    value,
                    kind,
                    volatile,
                    ..
                } if *off < 0 || p.param_cell_reloc.contains_key(off) => out.push(
                    Inst::StoreLocal {
                        off: relocated(*off),
                        disp: *disp,
                        value: map_v(*value, &p.callee_remap),
                        kind: *kind,
                        volatile: *volatile,
                        nsw: false,
                    },
                    false,
                ),
                Inst::LifetimeEnd(off) if *off < 0 && !p.held_ends.contains(off) => {
                    out.push(Inst::LifetimeEnd(off - p.region_base), false)
                }
                Inst::LoadLocal { .. }
                | Inst::StoreLocal { .. }
                | Inst::AllocaInit(_)
                | Inst::LifetimeEnd(_) => NO_VALUE,
                _ => {
                    match rewrite_callee_inst(
                        cinst,
                        &remapped_args,
                        &p.callee_remap,
                        &p.agg_map,
                        p.pack,
                    ) {
                        // A nested call's aggregate-return slot is a callee
                        // own local; it takes the region shift its `LocalAddr`
                        // readers take just above.
                        Some(mut translated) => {
                            let result = (callee.indirect_result_slot, p.ret_slot);
                            shift_ret_slot(&mut translated, p.region_base, result);
                            keep_panics(&mut translated, p.on_panic);
                            nest(&mut translated, p.around);
                            out.push(translated, f32)
                        }
                        None => continue,
                    }
                }
            };
            p.callee_remap[ce_pc as usize] = id;
        }
        let terminator = match cblock.terminator {
            Terminator::Jmp(b) => Terminator::Jmp(shift(b)),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => Terminator::Bz {
                cond: map_v(cond, &p.callee_remap),
                target: shift(target),
                fall_through: shift(fall_through),
            },
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => Terminator::Bnz {
                cond: map_v(cond, &p.callee_remap),
                target: shift(target),
                fall_through: shift(fall_through),
            },
            Terminator::Return(v) => {
                let rv = map_ret(v, &p.callee_remap);
                if p.use_join {
                    phi_incoming.push((shift(ci as u32), rv));
                    Terminator::Jmp(p.join_id)
                } else {
                    // An aggregate return leaves the call's remap at
                    // NO_VALUE: the postfix copy reads `rv` and the
                    // caller consumes its own return slot.
                    debug_assert!(
                        p.ret_copy.is_some() || remap[p.call_pc as usize] == rv,
                        "the counting pass mapped the call to its return"
                    );
                    Terminator::Jmp(p.postfix_id)
                }
            }
            // A block sealed after a noreturn call: no successor, no
            // value; carry it through unchanged (no block id to shift).
            Terminator::Unreachable => Terminator::Unreachable,
            Terminator::TailExt(_) => unreachable!("filter rejects TailExt"),
            Terminator::GotoIndirect { .. } => {
                unreachable!("filter rejects GotoIndirect")
            }
            // The callee row is appended after the caller's own rows in
            // `merged_jump_tables`; the successors it names shift into
            // caller space there. A switch's index operand remaps like
            // any other; an asm template's label refs resolve through
            // the row at emit.
            Terminator::JumpTable { idx, table } => Terminator::JumpTable {
                idx: map_v(idx, &p.callee_remap),
                table: p.jt_base + table,
            },
            Terminator::AsmGoto { table } => Terminator::AsmGoto {
                table: p.jt_base + table,
            },
            Terminator::Invoke { normal, cleanup } => Terminator::Invoke {
                normal: shift(normal),
                cleanup: shift(cleanup),
            },
        };
        new_blocks.push(Block {
            start_pc: 0,
            term_src: out.at,
            inst_range: block_start..out.len(),
            terminator,
        });
    }
    // Multi-return join: a phi merges each return's value into the call
    // result, then branches to the postfix. The phi lands one id past
    // the spliced callee body, matching the counting pass; a floating
    // result joins in the FP file (`fp_join_kind`).
    if p.use_join {
        let kind = match callee.ret_is_fp && callee.ret_agg.is_none() {
            true => fp_join_kind(callee).unwrap_or(LoadKind::I64),
            false => LoadKind::I64,
        };
        let phi_id = out.push(
            Inst::Phi {
                incoming: phi_incoming,
                kind,
            },
            kind == LoadKind::F32,
        );
        debug_assert_eq!(
            phi_id,
            if p.ret_copy.is_some() {
                p.agg_join_phi
            } else {
                remap[p.call_pc as usize]
            }
        );
        new_blocks.push(Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: phi_id..out.len(),
            terminator: Terminator::Jmp(p.postfix_id),
        });
    }
}

/// Splice every site of a round into `caller` in one rebuild of its body.
/// A site splits its block at the call: the instructions ahead of it end in
/// a jump into the callee's body, appended after the caller's blocks, and
/// the instructions after it open a block the callee's returns reach; the
/// block's last such part carries its terminator. Blocks keep their order
/// and tile the tape in it. `sites` are in block and instruction order, and
/// each has its frame region placed.
fn splice_sites(caller: &mut FunctionSsa, sites: &[Site<'_>], whole_vector: u32, fresh: bool) {
    let n_caller = caller.blocks.len();
    let mut original = core::mem::take(caller);
    // A block's entry keeps its own place; each site in it adds the block
    // its continuation opens, and the block's out-edges leave from its last.
    let mut sites_in = vec![0u32; n_caller];
    for s in sites {
        sites_in[s.block] += 1;
    }
    let mut entry = vec![0u32; n_caller];
    let mut next = 0u32;
    for (b, id) in entry.iter_mut().enumerate() {
        *id = next;
        next += 1 + sites_in[b];
    }
    let entry_of = |b: u32| entry[b as usize];
    let out_of = |b: u32| entry[b as usize] + sites_in[b as usize];
    let mut plans: Vec<SitePlan<'_>> = Vec::with_capacity(sites.len());
    let mut by_block: Vec<Vec<usize>> = vec![Vec::new(); n_caller];
    let (mut callee_base, mut jt_base) = (next, original.jump_tables.len() as u32);
    for s in sites {
        let mut p = SitePlan::new(s, &mut original, whole_vector, fresh);
        p.postfix_id = entry[s.block] + 1 + by_block[s.block].len() as u32;
        p.callee_base = callee_base;
        p.join_id = callee_base + p.callee.blocks.len() as u32;
        p.jt_base = jt_base;
        callee_base = p.join_id + u32::from(p.use_join);
        jt_base += p.callee.jump_tables.len() as u32;
        by_block[s.block].push(plans.len());
        plans.push(p);
    }
    let map_term = |term: Terminator, remap: &[ValueId]| -> Terminator {
        match term {
            Terminator::Jmp(b) => Terminator::Jmp(entry_of(b)),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => Terminator::Bz {
                cond: map_v(cond, remap),
                target: entry_of(target),
                fall_through: entry_of(fall_through),
            },
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => Terminator::Bnz {
                cond: map_v(cond, remap),
                target: entry_of(target),
                fall_through: entry_of(fall_through),
            },
            Terminator::Return(v) => Terminator::Return(v.map(|v| map_v(v, remap))),
            Terminator::TailExt(x) => Terminator::TailExt(x),
            Terminator::Unreachable => Terminator::Unreachable,
            Terminator::GotoIndirect { target } => Terminator::GotoIndirect {
                target: map_v(target, remap),
            },
            // The caller's own asm-goto and switch rows are shifted in
            // `merged_jump_tables` with the table index kept, so both
            // terminators carry their index through unchanged.
            Terminator::AsmGoto { table } => Terminator::AsmGoto { table },
            Terminator::Invoke { normal, cleanup } => Terminator::Invoke {
                normal: entry_of(normal),
                cleanup: entry_of(cleanup),
            },
            Terminator::JumpTable { idx, table } => Terminator::JumpTable {
                idx: map_v(idx, remap),
                table,
            },
        }
    };

    // Neither block array is ordered definitions-before-uses, and a call
    // result's mapping only materializes when its callee's Return is
    // spliced, after the caller blocks reading it are emitted. The emission
    // order and the per-site emit counts never depend on mapped values, so
    // every new id is position arithmetic: assign the complete value maps up
    // front, then emit once. The emission re-derives each id and
    // debug-asserts it matches the assignment.
    let mut remap: Vec<ValueId> = vec![NO_VALUE; original.insts.len()];
    let mut at: u32 = 0;
    for (b, block) in original.blocks.iter().enumerate() {
        let mut pc = block.inst_range.start;
        for &i in &by_block[b] {
            let p = &mut plans[i];
            for q in pc..p.call_pc {
                remap[q as usize] = at;
                at += 1;
            }
            // The by-value aggregate parameter copies close the prefix block
            // (a `LocalAddr` of the relocated cell plus the `Mcpy` per
            // parameter), then one synthesized initializing store per
            // materialized cell.
            at += 2 * p.param_slot_copy.len() as u32 + p.facts.materialized.len() as u32;
            // The aggregate-return copy opens the continuation.
            if let Some(copy) = &p.ret_copy {
                p.pieces_base = at;
                at += copy.len() + p.held_ends.len() as u32;
            }
            at += p.returned_ends.len() as u32;
            pc = p.call_pc + 1;
        }
        for q in pc..block.inst_range.end {
            remap[q as usize] = at;
            at += 1;
        }
    }
    for p in plans.iter_mut() {
        p.count_body(&mut remap, &mut at);
    }
    // A site counted ahead of the one whose result it takes as an argument
    // read no id for it, and a result that is such an argument follows it:
    // settle until none moves. A result is no argument of its own call, so
    // each round fixes at least one site.
    for _ in 0..plans.len() {
        if !plans
            .iter_mut()
            .fold(false, |moved, p| p.settle_arguments(&mut remap) | moved)
        {
            break;
        }
    }

    let mut out = Emitted {
        insts: Vec::with_capacity(at as usize),
        src: Vec::with_capacity(at as usize),
        f32: Vec::with_capacity(at as usize),
        at: Default::default(),
    };
    let mut new_blocks: Vec<Block> = Vec::with_capacity(callee_base as usize);
    let emit_caller_inst = |pc: u32, out: &mut Emitted, original: &mut FunctionSsa| {
        let src = (original.inst_src.get(pc as usize).copied()).unwrap_or_default();
        let f32 = (original.f32_values.get(pc as usize).copied()).unwrap_or(false);
        // The emission runs once and `original` is dropped afterward: move
        // the instruction out rather than deep-cloning its operand vectors.
        let mut mapped = core::mem::replace(&mut original.insts[pc as usize], Inst::Imm(0));
        remap_inst_operands(&mut mapped, &remap);
        // `&&label` names a block, not a value, so the value remap leaves it
        // alone; it moves with the block-id shift.
        if let Inst::BlockAddr(b) = &mut mapped {
            *b = entry_of(*b);
        }
        debug_assert_eq!(remap[pc as usize], out.len());
        out.insts.push(mapped);
        out.src.push(src);
        out.f32.push(f32);
    };
    for b in 0..n_caller {
        let block = original.blocks[b].clone();
        let mut pc = block.inst_range.start;
        let mut part_start = out.len();
        let mut start_pc = block.start_pc;
        for &i in &by_block[b] {
            let p = &plans[i];
            for q in pc..p.call_pc {
                emit_caller_inst(q, &mut out, &mut original);
            }
            out.at = (original.inst_src.get(p.call_pc as usize).copied()).unwrap_or_default();
            // The prologue's copy of each by-value aggregate argument into
            // the parameter's cell, reproduced here because the splice
            // removes the prologue. C99 6.5.2.2p4: the parameter holds the
            // argument's value as of the call, so the body must not read the
            // caller's object -- which a write through another pointer into
            // it would change.
            for &(slot, i, desc) in &p.param_slot_copy {
                let src = (p.args.get(i).map(|&a| map_v(a, &remap))).unwrap_or(NO_VALUE);
                let d = &p.callee.agg_descs[desc as usize];
                let dst = out.push(Inst::LocalAddr(slot - p.region_base), false);
                // The type's alignment is the bound both endpoints are known
                // to meet: the destination is a frame slot and the source is
                // the caller's object of this type.
                out.push(
                    Inst::Mcpy {
                        dst,
                        src,
                        size: d.size as i64,
                        align: d.align,
                    },
                    false,
                );
            }
            // The initializing store a materialized cell's missing prologue
            // spill would have provided: the argument occupies its outgoing
            // stack slot as a full eight-byte value, so an I64 store of the
            // call-site argument reproduces the cell's entry state.
            for &cell in p.facts.materialized.iter() {
                let value = (p.args.get((cell - 2) as usize))
                    .map(|&a| map_v(a, &remap))
                    .unwrap_or(NO_VALUE);
                out.push(
                    Inst::StoreLocal {
                        off: p.param_cell_reloc[&cell],
                        disp: 0,
                        value,
                        kind: StoreKind::I64,
                        volatile: false,
                        nsw: false,
                    },
                    false,
                );
            }
            new_blocks.push(Block {
                start_pc,
                term_src: Default::default(),
                inst_range: part_start..out.len(),
                terminator: Terminator::Jmp(p.callee_base),
            });
            part_start = out.len();
            start_pc = 0;
            // Aggregate-return copy: read each piece from the returned
            // address and store it into the caller's return slot. All loads
            // precede all stores so an overlapping source (the callee
            // returning through a pointer into the caller's own slot) copies
            // correctly, matching the register transfer of a non-inlined call.
            if p.ret_copy.is_some() {
                debug_assert_eq!(out.len(), p.pieces_base);
            }
            if let Some(ResultCopy::Whole(size)) = p.ret_copy {
                let src = p.agg_ret_src();
                let dst = out.push(p.result_address.clone(), false);
                let align = p.ret_align;
                let copy = Inst::Mcpy {
                    dst,
                    src,
                    size,
                    align,
                };
                out.push(copy, false);
            }
            if let Some(ResultCopy::Pieces(pieces)) = &p.ret_copy {
                let src = p.agg_ret_src();
                let la = out.push(p.result_address.clone(), false);
                let loaded: Vec<ValueId> = (pieces.iter())
                    .map(|&(off, size)| {
                        out.push(
                            Inst::Load {
                                addr: src,
                                disp: off as i32,
                                kind: piece_kinds(size).0,
                                volatile: false,
                                align: piece_align(p.ret_align, off, size),
                                pc_rel: false,
                            },
                            false,
                        )
                    })
                    .collect();
                for (&(off, size), &lv) in pieces.iter().zip(&loaded) {
                    out.push(
                        Inst::Store {
                            addr: la,
                            disp: off as i32,
                            value: lv,
                            kind: piece_kinds(size).1,
                            volatile: false,
                            align: 0,
                            pc_rel: false,
                        },
                        false,
                    );
                }
            }
            for &s in &p.held_ends {
                out.push(Inst::LifetimeEnd(s - p.region_base), false);
            }
            for &s in &p.returned_ends {
                out.push(Inst::LifetimeEnd(s), false);
            }
            pc = p.call_pc + 1;
        }
        for q in pc..block.inst_range.end {
            emit_caller_inst(q, &mut out, &mut original);
        }
        let terminator = map_term(block.terminator, &remap);
        new_blocks.push(Block {
            start_pc,
            term_src: block.term_src,
            inst_range: part_start..out.len(),
            terminator,
        });
    }

    // Splice every callee body, in site order. A multi-return callee
    // collects each return's (predecessor block, value) for the join phi
    // emitted after its body.
    let callee_insts_start = out.len();
    for p in plans.iter_mut() {
        out.at = (original.inst_src.get(p.call_pc as usize).copied()).unwrap_or_default();
        emit_callee_body(p, &mut out, &remap, &mut new_blocks);
    }
    debug_assert_eq!(out.len(), at);

    // A caller phi's predecessor is the block an edge leaves: a spliced
    // block's out-edges now leave from its last continuation. Spliced
    // callee phis had their predecessors mapped at emission.
    for inst in out.insts[..callee_insts_start as usize].iter_mut() {
        if let Inst::Phi { incoming, .. } = inst {
            for (pred, _) in incoming.iter_mut() {
                *pred = out_of(*pred);
            }
        }
    }

    // Carry both the caller's own and the spliced callees' cross-TU symbol
    // references onto their new value-ids. The symbol indices are
    // translation-unit parser symbols, valid in the merged function because
    // each callee is in the same unit. A spliced call maps to its callee's
    // return value, which is not a call: its own entry goes with it.
    let carry = |refs: &[(u32, u32)], m: &[ValueId], out: &mut Rare<(u32, u32)>| {
        for &(vid, sym) in refs {
            let nv = map_v(vid, m);
            if nv != NO_VALUE {
                out.push((nv, sym));
            }
        }
    };
    let spliced_calls: BTreeSet<u32> = plans.iter().map(|p| p.call_pc).collect();
    original
        .extern_call_refs
        .retain(|(vid, _)| !spliced_calls.contains(vid));
    let mut call_refs = Rare::new();
    let mut code_refs = Rare::new();
    let mut data_refs = Rare::new();
    let mut tls_refs = Rare::new();
    carry(&original.extern_call_refs, &remap, &mut call_refs);
    carry(&original.extern_imm_code_refs, &remap, &mut code_refs);
    carry(&original.extern_imm_data_refs, &remap, &mut data_refs);
    carry(&original.extern_tls_refs, &remap, &mut tls_refs);
    for p in &plans {
        carry(&p.callee.extern_call_refs, &p.callee_remap, &mut call_refs);
        carry(
            &p.callee.extern_imm_code_refs,
            &p.callee_remap,
            &mut code_refs,
        );
        carry(
            &p.callee.extern_imm_data_refs,
            &p.callee_remap,
            &mut data_refs,
        );
        carry(&p.callee.extern_tls_refs, &p.callee_remap, &mut tls_refs);
    }

    let frame = merge_frames(&mut original, &plans);

    // The caller's own rows -- switch tables and asm-goto edge lists alike
    // -- name block entries; each callee's rows follow, shifted into its
    // block space, at the row its terminators index.
    let mut merged_jump_tables: Vec<Vec<BlockId>> = (original.jump_tables.iter())
        .map(|row| row.iter().map(|&b| entry_of(b)).collect())
        .collect();
    for p in &plans {
        for row in &p.callee.jump_tables {
            merged_jump_tables.push(row.iter().map(|&b| b + p.callee_base).collect());
        }
    }

    // A block's predicted branch is its terminator's, which its last part
    // carries.
    let own = (original.predicted.iter().enumerate()).map(|(b, &arm)| (out_of(b as u32), arm));
    let theirs = plans.iter().flat_map(|p| {
        let of_callee = p.callee.predicted.iter().enumerate();
        of_callee.map(|(b, &arm)| (p.callee_base + b as u32, arm))
    });
    let mut predicted = Rare::new();
    for (b, arm) in own.chain(theirs).filter(|(_, arm)| arm.is_some()) {
        if predicted.is_empty() {
            predicted = vec![None; new_blocks.len()].into();
        }
        predicted[b as usize] = arm;
    }
    *caller = FunctionSsa {
        name: original.name,
        ent_pc: original.ent_pc,
        end_pc: original.end_pc,
        locals: frame.locals,
        // Neither side of an inline holds a `__try` region.
        seh_scopes: Default::default(),
        block_seh: Default::default(),
        predicted,
        funclet_slots: Default::default(),
        // The caller's frame now holds the callees' automatic objects, so it
        // inherits their stack-protector classification.
        ssp: frame.ssp,
        n_params: original.n_params,
        is_variadic: original.is_variadic,
        is_inline: original.is_inline,
        is_always_inline: original.is_always_inline,
        is_noinline: original.is_noinline,
        section: original.section,
        patchable_entry: original.patchable_entry,
        type_hash: original.type_hash,
        no_instrument: original.no_instrument,
        no_stack_protector: original.no_stack_protector,
        is_naked: original.is_naked,
        on_frames: original.on_frames,
        is_noreturn: original.is_noreturn,
        conv: original.conv,
        general_regs_only: original.general_regs_only,
        tls_dynamic: original.tls_dynamic,
        is_weak: original.is_weak,
        is_internal: original.is_internal,
        const_params: original.const_params,
        restrict_params: original.restrict_params,
        param_objects: original.param_objects.clone(),
        insts: out.insts.into(),
        inst_src: out.src,
        blocks: new_blocks.into(),
        use_counts: Default::default(),
        settled: Default::default(),
        cfg: Default::default(),
        extern_call_refs: call_refs,
        extern_imm_code_refs: code_refs,
        extern_imm_data_refs: data_refs,
        extern_tls_refs: tls_refs,
        f32_values: out.f32.into(),
        // Rebuilt by `passes::narrow` after the pipeline settles.
        cmp32: Default::default(),
        div32: Default::default(),
        low_word_tests: Default::default(),
        param_fp_mask: original.param_fp_mask,
        param_widths: original.param_widths,
        extra_param_widths: original.extra_param_widths,
        // The caller's own layouts, plus the callees' (merged above so a
        // spliced call's `arg_aggs` can name them).
        agg_descs: original.agg_descs,
        param_aggs: original.param_aggs,

        param_local_slots: original.param_local_slots,
        ret_agg: original.ret_agg,
        sve_pcs: original.sve_pcs,
        ret_is_fp: original.ret_is_fp,
        ret_type_tag: original.ret_type_tag,
        ret_low_word: original.ret_low_word,
        short_addresses: original.short_addresses,
        indirect_result_slot: original.indirect_result_slot,
        result_param: original.result_param,
        computed_goto_targets: (original.computed_goto_targets.iter())
            .map(|&b| entry_of(b))
            .collect(),
        label_data_relocs: (original.label_data_relocs.iter())
            .map(|r| crate::badc_codegen::ir::LabelDataReloc {
                block: entry_of(r.block),
                ..*r
            })
            .collect(),
        jump_tables: merged_jump_tables.into(),
        multi_cell_slots: frame.multi_cell_slots,
        array_slots: frame.array_slots,
        vector_objects: frame.vector_objects,
        // The callee's parameters are the call's arguments here.
        owned_params: original.owned_params,
        synthetic_base: original.synthetic_base,
        unshared: original.unshared,
        over_aligned: frame.over_aligned,
        frame_align: frame.frame_align,
        realign_region_bytes: frame.realign_region_bytes,
        // The candidate filter rejects returns-twice callees, so only the
        // caller's own flag can be set here.
        has_returns_twice_call: original.has_returns_twice_call,
        did_inline: original.did_inline,
        frees_rbp: original.frees_rbp,
        edges_split: original.edges_split,
        fenv_access: frame.fenv_access,
    };
    for p in &plans {
        // The continuation has the exits of the block, a cleanup among them if the call had one.
        let last = caller.blocks[p.postfix_id as usize].terminator;
        if matches!(last, Terminator::Invoke { .. })
            && invokes::last_call(caller, &caller.blocks[p.postfix_id as usize]).is_none()
        {
            let of_callee = p.callee_base..p.callee_base + p.callee.blocks.len() as BlockId;
            let start = |b: BlockId| (b, caller.blocks[b as usize].inst_range.start);
            let spans: Vec<(BlockId, ValueId)> = of_callee.map(start).collect();
            invokes::hand_on(caller, p.postfix_id, &spans);
        }
    }
}

/// The caller's frame records with the spliced callees' merged in.
struct MergedFrame {
    locals: i64,
    multi_cell_slots: Vec<(i64, i64)>,
    array_slots: Rare<i64>,
    vector_objects: Rare<i64>,
    over_aligned: Rare<crate::badc_codegen::ir::RegionMember>,
    frame_align: i64,
    realign_region_bytes: i64,
    ssp: crate::badc_codegen::ir::SspFacts,
    fenv_access: bool,
}

/// Relocate each callee's own local slots into the caller frame region
/// at its `region_base` (the emission shifts each slot by it; relocated
/// parameter cells follow below the shifted locals); grow the frame and
/// carry the callee's multi-cell (struct/union) slot records at their
/// shifted ids, skipping the duplicates a shared region re-records per
/// site. The array-holding and vector objects follow the same
/// relocation. A callee's over-aligned region merges behind the
/// caller's, at the caller's region size rounded up to the callee's
/// alignment, so every member keeps its alignment; the merged region
/// takes the larger alignment, which the caller's prologue realigns sp
/// to. A shared per-callee record replays the same relocated slots at a
/// later site; those entries already exist and grow nothing.
fn merge_frames(original: &mut FunctionSsa, plans: &[SitePlan<'_>]) -> MergedFrame {
    let mut m = MergedFrame {
        locals: original.locals,
        multi_cell_slots: core::mem::take(&mut original.multi_cell_slots),
        array_slots: core::mem::take(&mut original.array_slots),
        vector_objects: core::mem::take(&mut original.vector_objects),
        over_aligned: core::mem::take(&mut original.over_aligned),
        frame_align: original.frame_align,
        realign_region_bytes: original.realign_region_bytes,
        ssp: original.ssp,
        fenv_access: original.fenv_access,
    };
    let mut objects: BTreeSet<(i64, i64)> = m.multi_cell_slots.iter().copied().collect();
    let mut arrays: BTreeSet<i64> = m.array_slots.iter().copied().collect();
    let mut vectors: BTreeSet<i64> = m.vector_objects.iter().copied().collect();
    for p in plans {
        let (callee, base) = (p.callee, p.region_base);
        m.locals = m.locals.max(base + p.needed);
        for &(slot, size) in &callee.multi_cell_slots {
            if objects.insert((slot - base, size)) {
                m.multi_cell_slots.push((slot - base, size));
            }
        }
        for (from, to, seen) in [
            (&callee.array_slots, &mut m.array_slots, &mut arrays),
            (&callee.vector_objects, &mut m.vector_objects, &mut vectors),
        ] {
            for &slot in from {
                if seen.insert(slot - base) {
                    to.push(slot - base);
                }
            }
        }
        if !callee.over_aligned.is_empty() {
            let align = callee.frame_align.max(16);
            let base_off = (m.realign_region_bytes + align - 1) & !(align - 1);
            let mut appended = false;
            for member in &callee.over_aligned {
                debug_assert!(-member.slot <= p.needed, "a slot past the callee's cells");
                let rec = crate::badc_codegen::ir::RegionMember {
                    slot: member.slot - base,
                    off: base_off + member.off,
                    ..*member
                };
                if !m.over_aligned.iter().any(|o| o.slot == rec.slot) {
                    m.over_aligned.push(rec);
                    appended = true;
                }
            }
            if appended {
                m.frame_align = m.frame_align.max(callee.frame_align);
                m.realign_region_bytes = base_off + callee.realign_region_bytes;
            }
        }
        m.ssp.merge(callee.ssp);
        // A body translated with `FENV_ACCESS` on keeps its operations as
        // they are wherever it is spliced.
        m.fenv_access |= callee.fenv_access;
    }
    m
}

/// Resolve a callee parameter read of `kind` -- a `ParamRef(idx, kind)`
/// or a forwarded parameter cell's `LoadLocal { kind }` -- to a caller
/// value, reproducing the width conversion the non-inlined read performs
/// on the caller's full-width argument value. A signed narrow read
/// sign-extends (`movsx` / `sxtw`), an unsigned narrow read zero-extends
/// (`movzx` / `ldrb`), and the 64-bit and FP kinds take the value
/// unchanged (an FP argument is converted at the call site). `arg` may be
/// `NO_VALUE` on an early flat-splice fixpoint pass and resolves on a
/// later one, so the conversion is emitted unconditionally to keep
/// emission structurally identical across passes -- `param_read_insts`
/// reports how many instructions that is.
pub(super) fn splice_param_ref(
    kind: LoadKind,
    arg: ValueId,
    src_pos: InstSrc,
    new_insts: &mut Vec<Inst>,
    new_inst_src: &mut Vec<InstSrc>,
    new_f32: &mut Vec<bool>,
) -> ValueId {
    match param_read(kind, arg) {
        Ok(inst) => {
            let id = new_insts.len() as u32;
            new_insts.push(inst);
            new_inst_src.push(src_pos);
            new_f32.push(false);
            id
        }
        Err(v) => v,
    }
}

/// The instruction [`splice_param_ref`] reads parameter `arg` of `kind`
/// with, or the argument itself where it takes it unchanged.
fn param_read(kind: LoadKind, arg: ValueId) -> Result<Inst, ValueId> {
    let inst = match kind {
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => Inst::Extend {
            value: arg,
            kind,
            nsw: false,
        },
        LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => Inst::BinopI {
            op: BinOp::And,
            lhs: arg,
            rhs_imm: match kind {
                LoadKind::U8 => 0xff,
                LoadKind::U16 => 0xffff,
                _ => 0xffff_ffff,
            },
        },
        LoadKind::I64
        | LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            return Err(arg);
        }
    };
    Ok(inst)
}

/// Instructions `splice_param_ref` emits for `kind`; the multi-block
/// splice's value-id counting pass reserves exactly this many.
pub(super) fn param_read_insts(kind: LoadKind) -> u32 {
    match kind {
        LoadKind::I64 | LoadKind::F32 | LoadKind::F64 => 0,
        _ => 1,
    }
}

/// The frame slot holding a single-block callee's returned aggregate,
/// under either return convention. The flat splice redirects that one
/// slot -- to the call site's return slot for a host-ABI return, to the
/// hidden out-pointer argument for a c5 by-address return -- so it is the
/// only own local the flat path can reproduce.
///
/// A by-value aggregate parameter's slot is not one: it already redirects
/// to the caller's argument, and one slot cannot take both redirects. A
/// body returning such a parameter (`struct s f(struct s p) { return p; }`),
/// an object at a global's or a pointer's address has no flat result slot,
/// so `needs_reloc_splice` sends it to the reloc path, which copies from
/// the returned address -- the argument's, for a parameter -- into the
/// caller's return slot.
pub(super) fn flat_result_slot(c: &FunctionSsa) -> Option<i64> {
    if c.blocks.len() != 1 {
        return None;
    }
    if c.ret_agg.is_none() {
        return out_ptr_return(c).map(|o| o.slot);
    }
    let Terminator::Return(Some(rv)) = c.blocks[0].terminator else {
        return None;
    };
    match c.insts.get(rv as usize) {
        Some(Inst::LocalAddr(s)) if !param_agg_slots(c).contains(s) => Some(*s),
        _ => None,
    }
}

/// Whether a single-block callee must go through `splice_sites`
/// rather than the flat single-block path. The flat path never allocates
/// a caller slot, so a body that takes the address of an own local -- an
/// asm output written through it, an aggregate the body builds in the
/// frame before copying it out -- needs the relocation the multi-block
/// splice performs, and so does a parameter cell kept in the frame
/// (spilled and read back, or materialized from the argument). The
/// exceptions are the slot a flat aggregate return redirects to the
/// caller's return slot and a by-value aggregate parameter's slot, which
/// the flat path binds to the caller's argument address. Multi-block
/// callees always take that path regardless; this only reclassifies
/// single-block ones, and `is_inline_candidate` derives its `reloc` gate
/// from the same predicate. `used` is `value_use_mask(c)`.
pub(super) fn needs_reloc_splice(c: &FunctionSsa, used: &[bool]) -> bool {
    if c.blocks.len() != 1 {
        return false;
    }
    // A body that never returns keeps its `Unreachable` terminator, which
    // only the block-level splice preserves; flattened into the caller's
    // block it would leave the site's continuation reachable.
    if !c
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Terminator::Return(_)))
    {
        return true;
    }
    if c.insts.iter().any(|i| matches!(i, Inst::InlineAsm { .. })) {
        return true;
    }
    // An aggregate returned from anywhere but the one slot the flat path
    // redirects is copied from its address, which the relocating path does.
    if c.ret_agg.is_some() && flat_result_slot(c).is_none() {
        return true;
    }
    // A by-value aggregate parameter's cell that needs the argument copy
    // is relocated into the caller frame and filled there, which only the
    // relocating path emits. A cell that binds to the argument instead
    // needs nothing this path does not already provide.
    if needs_param_agg_copy(c) {
        return true;
    }
    let materialized = materialized_param_cells(c, used);
    if !relocated_param_cells(c, used, &materialized).is_empty() {
        return true;
    }
    let result = flat_result_slot(c);
    let params = param_agg_slots(c);
    c.insts.iter().any(|i| {
        matches!(i, Inst::LocalAddr(s)
            if *s < 0 && Some(*s) != result && !params.contains(s))
    })
}

/// A call that names a candidate: its block and its instruction, and the
/// candidate.
#[derive(Clone, Copy)]
pub(super) struct CandidateCall<'a> {
    block: usize,
    pc: u32,
    callee: Callee<'a>,
}

/// The calls in the blocks of `caller` that name one of `callees`.
pub(super) fn candidate_calls<'a>(
    caller: &FunctionSsa,
    callees: &CandidateSet<'_, 'a>,
) -> Vec<CandidateCall<'a>> {
    let mut calls = Vec::new();
    for (block, b) in caller.blocks.iter().enumerate() {
        for pc in b.inst_range.clone() {
            if let Inst::Call { target_pc, .. } = &caller.insts[pc as usize]
                && let Some(callee) = callees.get(target_pc)
            {
                calls.push(CandidateCall { block, pc, callee });
            }
        }
    }
    calls
}

/// Splice eligible call sites in `caller` with the bodies named by
/// `callees`, where `calls` are the [`candidate_calls`]. Modifies `caller` in
/// place. Reports whether any site was
/// spliced: a body the same size as the call it replaces leaves the
/// instruction count alone, so the count does not answer it.
pub(super) fn inline_caller(
    caller: &mut FunctionSsa,
    callees: &CandidateSet<'_, '_>,
    calls: &[CandidateCall<'_>],
    placement: &mut SlotPlacement<'_>,
) -> bool {
    let reads = operand_read_mask(caller);
    // A spliced call's `arg_aggs` names its own function's layouts, so
    // each candidate's table merges into the caller's once -- before the
    // fixpoint walk below, which re-emits the body every pass.
    let called: BTreeMap<usize, &FunctionSsa> = (calls.iter())
        .map(|c| (c.callee.body.ent_pc, c.callee.body))
        .collect();
    let agg_maps: BTreeMap<usize, Vec<u32>> = called
        .into_iter()
        .map(|(pc, body)| (pc, merge_agg_descs(&mut caller.agg_descs, &body.agg_descs)))
        .collect();
    // The flat sites of a cycle member past the caller's budget, fixed
    // before the walk so that every pass of it splices the same sites.
    let mut budget = placement.cycle_budget.clone();
    let mut over_budget: BTreeSet<u32> = BTreeSet::new();
    let optional = || {
        let flat = calls.iter().filter(|c| c.callee.is_flat());
        flat.filter(|c| !c.callee.body.is_always_inline)
    };
    for call in optional() {
        if let Some(&k) = placement.cycle_of.get(&call.callee.body.ent_pc) {
            let n = budget.entry(k).or_default();
            if *n == 0 {
                over_budget.insert(call.pc);
            } else {
                *n -= 1;
            }
        }
    }
    // A site whose callee no longer fits the caller's room stays a call.
    if let Some(room) = placement.room.as_mut() {
        for call in optional() {
            if over_budget.contains(&call.pc) {
                continue;
            }
            match room.checked_sub(call.callee.facts.emitted) {
                Some(left) => *room = left,
                None => {
                    over_budget.insert(call.pc);
                }
            }
        }
    }
    let mut spliced_optional: Vec<usize> = Vec::new();
    // The blocks whose cleanup was for a spliced call, and where its body starts.
    let mut bodies: Vec<(BlockId, ValueId)> = Vec::new();
    let mut tape = Rebuild::with_capacity(0);
    // `remap[old_id]` is the new ValueId in the spliced caller. An
    // inlined Call's slot maps to the callee's translated Return value.
    let mut remap: Vec<ValueId> = vec![NO_VALUE; caller.insts.len()];
    let mut new_block_starts: Vec<u32> = Vec::with_capacity(caller.blocks.len());
    let mut any_change = false;

    // The block array is not ordered definitions-before-uses: a value
    // can be defined in a block positioned after one that uses it. Emission
    // does not depend on the operands, so a pass over the blocks gives every
    // old inst its new id, and those that read a later value are mapped once
    // more behind it. Where an argument of a spliced call is such a value, the
    // walk runs to a fixed point -- each pass reads the prior pass's `remap`,
    // and one forward-reference level converges per pass.
    let mut guard = caller.insts.len() + 2;
    let mut late: Vec<(ValueId, ValueId)> = Vec::new();
    // Cross-TU symbol references carried from spliced callee insts onto
    // their new caller value-ids. The symbol index is a translation-unit
    // parser symbol, valid in the caller because the callee is in the
    // same unit. Rebuilt every pass; the final pass's entries are kept.
    let mut spliced_data_refs: Vec<(u32, u32)> = Vec::new();
    let mut spliced_code_refs: Vec<(u32, u32)> = Vec::new();
    let mut spliced_tls_refs: Vec<(u32, u32)> = Vec::new();
    // The call at `pc` the walk splices, with its bound arguments, its
    // return slot and its callee's entry.
    let flat_site = |pc: u32| {
        let Inst::Call {
            target_pc, call, ..
        } = &caller.insts[pc as usize]
        else {
            return None;
        };
        let CallOperands {
            arg_aggs,
            args,
            ret_slot_local,
            ..
        } = &**call;
        callees
            .get(target_pc)
            .filter(|c| ArgPack::admits(c.facts.pack, call))
            // A call passing fewer arguments than the callee has
            // parameters (an argument-count mismatch, e.g. via a
            // macro) would leave a callee `ParamRef` with no
            // matching argument; inlining it resolves that ref to
            // NO_VALUE. Leave such a call un-inlined so the IR
            // stays well-formed.
            .filter(|c| args.len() >= c.body.n_params)
            // A required tail call stays a call.
            .filter(|_| !call.must_tail)
            // A read of the call's result needs a value to map to.
            .filter(|c| !result_read_without_value(&reads, pc, c.body))
            // An aggregate-returning callee's result slot
            // redirects to the site's return slot; without one
            // the redirect has no destination.
            .filter(|c| c.body.ret_agg.is_none() || *ret_slot_local != 0)
            // Multi-block callees, and single-block callees whose asm /
            // own-local accesses need relocation, are spliced by
            // `splice_sites` once the walk is done; the call survives
            // the walk.
            .filter(Callee::is_flat)
            .filter(|_| !over_budget.contains(&pc))
            .and_then(|c| {
                splice_arg_addresses(&caller.insts, args, arg_aggs, c.body)
                    .map(|a| (c, a, *ret_slot_local, *target_pc))
            })
    };
    // Without a site the walk would rebuild the body to change nothing.
    // A site puts at most one instruction per callee instruction in place
    // of its call, so a tape of this room never grows in the walk.
    let (mut sites, mut room) = (0usize, caller.insts.len());
    for call in calls {
        if let Some((callee, ..)) = flat_site(call.pc) {
            (sites, room) = (sites + 1, room + callee.body.insts.len());
        }
    }
    if sites > 0 {
        tape = Rebuild::with_capacity(room);
        loop {
            tape.clear();
            new_block_starts.clear();
            spliced_data_refs.clear();
            spliced_code_refs.clear();
            spliced_tls_refs.clear();
            spliced_optional.clear();
            bodies.clear();
            late.clear();
            let mut has_late_argument = false;
            let before = remap.clone();
            for (b, block) in caller.blocks.iter().enumerate() {
                new_block_starts.push(tape.next());
                for old_pc in block.inst_range.start..block.inst_range.end {
                    let src_pos = caller
                        .inst_src
                        .get(old_pc as usize)
                        .copied()
                        .unwrap_or_default();
                    let inst = &caller.insts[old_pc as usize];
                    if let Some((callee, call_args, ret_slot, callee_pc)) = flat_site(old_pc) {
                        let Callee {
                            body: callee,
                            facts,
                        } = callee;
                        if !callee.is_always_inline {
                            spliced_optional.push(callee_pc);
                        }
                        let agg_map: &[u32] = agg_maps
                            .get(&callee_pc)
                            .map(|m| m.as_slice())
                            .unwrap_or(&[]);
                        any_change = true;
                        if invokes::cleans_up(inst) {
                            bodies.push((b as BlockId, tape.next()));
                        }
                        let remapped_args: Vec<ValueId> =
                            call_args.iter().map(|&a| map_v(a, &remap)).collect();
                        has_late_argument |= remapped_args.contains(&NO_VALUE);
                        let Inst::Call { call, .. } = inst else {
                            unreachable!("a flat site is a direct call")
                        };
                        let pack = ArgPack::at(call);
                        let callee_block = &callee.blocks[0];
                        let mut callee_remap: Vec<ValueId> = vec![NO_VALUE; callee.insts.len()];
                        // The result slot of an aggregate-return callee (the
                        // slot named by its `Return(LocalAddr(..))`) redirects
                        // to the caller's return slot `ret_slot`.
                        let callee_result_slot: Option<i64> = if callee.ret_agg.is_some() {
                            match callee_block.terminator {
                                Terminator::Return(Some(rv)) => match callee.insts.get(rv as usize)
                                {
                                    Some(Inst::LocalAddr(s)) => Some(*s),
                                    _ => None,
                                },
                                _ => None,
                            }
                        } else {
                            None
                        };
                        // A by-address return instead redirects its result slot
                        // to the hidden out-pointer argument (the caller's own
                        // object), which makes the body's trailing copy into
                        // that pointer a self-copy the splice drops.
                        let out_ptr = out_ptr_return(callee);
                        // A register-passed struct parameter is read in the
                        // body through `LocalAddr(slot)`; map each such slot to
                        // its parameter index so the splice binds it to the
                        // caller's argument address (`splice_arg_addresses`
                        // established that the argument is one). A cell needing
                        // the argument copy instead takes the relocating path,
                        // which `needs_reloc_splice` routes it to.
                        debug_assert!(
                            !needs_param_agg_copy(callee),
                            "flat splice reached a callee whose parameter cell needs the argument copy"
                        );
                        let param_slot_arg: BTreeMap<i64, usize> = callee
                            .param_aggs
                            .iter()
                            .enumerate()
                            .filter(|(_, a)| a.is_some())
                            .filter_map(|(i, _)| callee.param_local_slots.get(i).map(|&s| (s, i)))
                            .filter(|&(s, _)| s != 0)
                            .collect();
                        // Parameter cells whose reads resolve to the call-site
                        // argument rather than being dropped with the rest of
                        // the cell traffic.
                        let (forwarded, live) = (&facts.forwarded, &facts.live);
                        for ce_pc in callee_block.inst_range.start..callee_block.inst_range.end {
                            // Superseded arena entry; see the multi-block splice.
                            if !live[ce_pc as usize] {
                                callee_remap[ce_pc as usize] = NO_VALUE;
                                continue;
                            }
                            let cinst = &callee.insts[ce_pc as usize];
                            let src_pos = inlined_src(src_pos, callee, ce_pc);
                            match cinst {
                                Inst::LocalAddr(s) => {
                                    if let Some(&i) = param_slot_arg.get(s) {
                                        callee_remap[ce_pc as usize] =
                                            remapped_args.get(i).copied().unwrap_or(NO_VALUE);
                                        continue;
                                    }
                                    if Some(*s) == callee_result_slot {
                                        // Emit a fresh caller LocalAddr of the
                                        // return slot; the callee's result
                                        // writes land where the caller reads
                                        // the aggregate return.
                                        callee_remap[ce_pc as usize] =
                                            tape.add(Inst::LocalAddr(ret_slot), src_pos, false);
                                        continue;
                                    }
                                    if out_ptr.as_ref().is_some_and(|o| o.slot == *s) {
                                        callee_remap[ce_pc as usize] =
                                            remapped_args.first().copied().unwrap_or(NO_VALUE);
                                        continue;
                                    }
                                }
                                // The trailing by-address return copy: source and
                                // destination are now the caller's one object.
                                Inst::Mcpy { .. }
                                    if out_ptr.as_ref().is_some_and(|o| o.copy == ce_pc) =>
                                {
                                    callee_remap[ce_pc as usize] = NO_VALUE;
                                    continue;
                                }
                                Inst::ParamRef { idx, kind } => {
                                    let i = *idx as usize;
                                    let arg = if i < remapped_args.len() {
                                        remapped_args[i]
                                    } else {
                                        NO_VALUE
                                    };
                                    callee_remap[ce_pc as usize] = match param_read(*kind, arg) {
                                        Ok(read) => tape.add(read, src_pos, false),
                                        Err(arg) => arg,
                                    };
                                    continue;
                                }
                                // A forwarded parameter cell: the argument value
                                // the caller would have placed in its outgoing
                                // stack slot, taking the read's width conversion.
                                Inst::LoadLocal {
                                    disp: 0, off, kind, ..
                                } if forwarded.contains(off) => {
                                    let arg = remapped_args
                                        .get((*off - 2) as usize)
                                        .copied()
                                        .unwrap_or(NO_VALUE);
                                    callee_remap[ce_pc as usize] = match param_read(*kind, arg) {
                                        Ok(read) => tape.add(read, src_pos, false),
                                        Err(arg) => arg,
                                    };
                                    continue;
                                }
                                // An access to the result by its slot goes to
                                // the return slot, as one by its address does.
                                Inst::LoadLocal {
                                    off,
                                    disp,
                                    kind,
                                    volatile,
                                } if Some(*off) == callee_result_slot => {
                                    let load = Inst::LoadLocal {
                                        off: ret_slot,
                                        disp: *disp,
                                        kind: *kind,
                                        volatile: *volatile,
                                    };
                                    let f32 = callee.f32_values.get(ce_pc as usize).copied();
                                    callee_remap[ce_pc as usize] =
                                        tape.add(load, src_pos, f32.unwrap_or(false));
                                    continue;
                                }
                                Inst::StoreLocal {
                                    off,
                                    disp,
                                    value,
                                    kind,
                                    volatile,
                                    ..
                                } if Some(*off) == callee_result_slot => {
                                    let store = Inst::StoreLocal {
                                        off: ret_slot,
                                        disp: *disp,
                                        value: map_v(*value, &callee_remap),
                                        kind: *kind,
                                        volatile: *volatile,
                                        nsw: false,
                                    };
                                    callee_remap[ce_pc as usize] = tape.add(store, src_pos, false);
                                    continue;
                                }
                                // Walker-emitted cdecl-cell loads + stores
                                // and the alloca-init no-op marker carry no
                                // value into the caller's frame (the candidate
                                // filter verified loads are dead and stores
                                // address cells off >= 2); the splice drops
                                // them entirely.
                                Inst::LoadLocal { .. }
                                | Inst::StoreLocal { .. }
                                | Inst::AllocaInit(_)
                                | Inst::LifetimeEnd(_) => {
                                    callee_remap[ce_pc as usize] = NO_VALUE;
                                    continue;
                                }
                                _ => {}
                            }
                            if let Some(mut translated) = rewrite_callee_inst(
                                cinst,
                                &remapped_args,
                                &callee_remap,
                                agg_map,
                                &pack,
                            ) {
                                // A call that writes the result object writes
                                // that of the site.
                                let own = out_ptr.as_ref().map(|o| o.slot);
                                let own = callee_result_slot.or(own).unwrap_or(0);
                                shift_ret_slot(&mut translated, 0, (own, ret_slot));
                                keep_panics(&mut translated, call.on_panic);
                                nest(&mut translated, call.cells_around);
                                let f32 = callee.f32_values.get(ce_pc as usize).copied();
                                callee_remap[ce_pc as usize] =
                                    tape.add(translated, src_pos, f32.unwrap_or(false));
                            }
                        }
                        for &(ce_vid, sym) in &callee.extern_imm_data_refs {
                            let nv = map_v(ce_vid, &callee_remap);
                            if nv != NO_VALUE {
                                spliced_data_refs.push((nv, sym));
                            }
                        }
                        for &(ce_vid, sym) in &callee.extern_imm_code_refs {
                            let nv = map_v(ce_vid, &callee_remap);
                            if nv != NO_VALUE {
                                spliced_code_refs.push((nv, sym));
                            }
                        }
                        for &(ce_vid, sym) in &callee.extern_tls_refs {
                            let nv = map_v(ce_vid, &callee_remap);
                            if nv != NO_VALUE {
                                spliced_tls_refs.push((nv, sym));
                            }
                        }
                        let Terminator::Return(ret_v) = callee_block.terminator else {
                            unreachable!("inline candidate guaranteed Return terminator")
                        };
                        // An aggregate return delivers its value in the
                        // caller's return slot (written by the redirected
                        // result-slot stores), not as the call's ValueId; the
                        // caller consumes it through its own return-slot copy.
                        // A scalar return maps the call's ValueId to the
                        // translated Return value.
                        remap[old_pc as usize] = if callee_result_slot.is_some() {
                            NO_VALUE
                        } else {
                            map_ret(ret_v, &callee_remap)
                        };
                    } else {
                        let mut mapped = inst.clone();
                        let mut is_late = false;
                        mapped.for_each_operand_mut(|v| {
                            let to = map_v(*v, &remap);
                            is_late |= to == NO_VALUE && *v != NO_VALUE;
                            *v = to;
                        });
                        let id = tape.keep(caller, old_pc, mapped);
                        if is_late {
                            late.push((id, old_pc));
                        }
                        remap[old_pc as usize] = id;
                    }
                }
            }
            // No candidate matched: `remap` is the identity and the caller
            // is left unchanged below.
            if !any_change {
                break;
            }
            if !has_late_argument {
                for &(id, old) in &late {
                    let mut mapped = caller.insts[old as usize].clone();
                    remap_inst_operands(&mut mapped, &remap);
                    tape.insts_mut()[id as usize] = mapped;
                }
                break;
            }
            // Converged once a full pass leaves `remap` unchanged; the
            // emission just produced is resolved against a stable map.
            if remap == before {
                break;
            }
            guard -= 1;
            if guard == 0 {
                break;
            }
        }
    }

    let has_multiblock_call = calls.iter().any(|call| {
        let c = &call.callee;
        let cop = caller.insts[call.pc as usize].call_operands();
        !c.is_flat()
            && !result_read_without_value(&reads, call.pc, c.body)
            && cop.is_some_and(|cop| {
                cop.args.len() >= c.body.n_params
                    && (c.body.ret_agg.is_none() || cop.ret_slot_local != 0)
            })
    });
    if !any_change && !has_multiblock_call {
        return false;
    }

    // Commit the flat single-block splice only when it inlined something.
    // With no flat inline the fixpoint above ran a single pass and broke,
    // so `new_insts` carries unresolved forward references (a loop
    // back-edge phi's incoming value stays NO_VALUE); committing it would
    // corrupt the caller. Leave the caller body untouched in that case and
    // let the multi-block splice loop below operate on the original body.
    if any_change {
        for &pc in &spliced_optional {
            placement.spend_cycle(pc);
        }
        let mut new_blocks: Vec<Block> = Vec::with_capacity(caller.blocks.len());
        for (block_idx, block) in caller.blocks.iter().enumerate() {
            let start = new_block_starts[block_idx];
            let end = if block_idx + 1 < new_block_starts.len() {
                new_block_starts[block_idx + 1]
            } else {
                tape.next()
            };
            let mut term = block.terminator;
            remap_terminator(&mut term, &remap);
            new_blocks.push(Block {
                start_pc: block.start_pc,
                term_src: block.term_src,
                inst_range: start..end,
                terminator: term,
            });
        }

        // A kept caller instruction takes its marks and table entries along;
        // an inlined call's go with it.
        tape.install(caller);
        caller.blocks = new_blocks.into();

        // Append the symbol references carried from spliced callee insts.
        caller
            .extern_imm_data_refs
            .extend(spliced_data_refs.iter().copied());
        caller
            .extern_imm_code_refs
            .extend(spliced_code_refs.iter().copied());
        caller
            .extern_tls_refs
            .extend(spliced_tls_refs.iter().copied());
        for body in bodies {
            invokes::hand_on(caller, body.0, &[body]);
        }
    }

    let spliced = splice_multi_block(caller, callees, placement);
    any_change || spliced
}

/// Splice `caller`'s multi-block call sites, round by round, and report
/// whether any was spliced.
fn splice_multi_block(
    caller: &mut FunctionSsa,
    callees: &CandidateSet<'_, '_>,
    placement: &mut SlotPlacement<'_>,
) -> bool {
    // The multi-block inlinable Call sites, bounded by a generous step cap to
    // keep runaway expansion in check. `splice_sites` shifts caller block
    // ids past each split block; every block-id reference the caller can
    // hold moves with it: phi incoming predecessors and `Inst::BlockAddr`,
    // `computed_goto_targets` and the `jump_tables` rows behind a
    // `JumpTable` (switch) or `AsmGoto` terminator. So any caller shape is
    // spliceable. Optional splices count toward the per-step cap; a
    // mandatory (`always_inline`) request is spliced past it at any caller
    // size.
    let mut steps = 0usize;
    let mut spliced = false;
    // Callees this caller can no longer afford: every splice through this
    // loop relocates the callee's slots into the caller's frame, and the
    // absolute frame bound is enforced here rather than on the round's
    // candidate set, because a splice exposes the callee's own call sites
    // and a pre-round count cannot see them. A mandatory request is
    // exempt; the probed prologue keeps the result safe.
    let mut unaffordable: BTreeSet<usize> = BTreeSet::new();
    // Each round takes every site its scan accepts, in block order, and
    // splices them in one rebuild; the call sites the spliced bodies bring
    // are the next round's. A site is judged on the frame the sites ahead
    // of it leave, so the rounds take the sites one rescan per splice would.
    loop {
        let calls = candidate_calls(caller, callees);
        if calls.iter().all(|c| c.callee.is_flat()) {
            break;
        }
        let reads = operand_read_mask(caller);
        // Only a caller the vector promotion runs in sheds a splice's vector
        // slots; a body bringing stack-pointer asm ends the promotion.
        let mut promotes = crate::badc_codegen::ssa::vector_slots::applies(caller)
            && !placement.sp_tainted.contains(&caller.ent_pc);
        let mut locals = caller.locals;
        let mut round: Vec<Site<'_>> = Vec::new();
        for CandidateCall { block, pc, callee } in calls {
            let optional_open = steps < MAX_MULTI_BLOCK_SPLICE_STEPS;
            let Callee { body: c, facts: f } = callee;
            if let Inst::Call { target_pc, call, .. } = &caller.insts[pc as usize]
                    && (optional_open || c.is_always_inline)
                    && (c.is_always_inline || placement.cycle_open(*target_pc))
                    && !unaffordable.contains(target_pc)
                    && !callee.is_flat()
                    // The guards of the single-block path; an
                    // aggregate-returning callee also needs the site's
                    // return slot for the postfix copy.
                    && call.args.len() >= c.n_params
                    && !call.must_tail
                    && !result_read_without_value(&reads, pc, c)
                    && (c.ret_agg.is_none() || call.ret_slot_local != 0)
                    && ArgPack::admits(f.pack, call)
            {
                let CallOperands {
                    arg_aggs,
                    args,
                    ret_slot_local,
                    ..
                } = &**call;
                let cost = if promotes {
                    f.lasting_cost
                } else {
                    f.frame_cost
                };
                // What the splice adds to the frame: nothing when its
                // region is already large enough.
                let needed = c.locals + f.relocated.len() as i64;
                let key = splice_region_key(
                    caller.ent_pc,
                    c,
                    placement.cyclic,
                    placement.sp_tainted,
                    args,
                    &caller.insts,
                );
                let mut takes = SpliceFrame {
                    key,
                    needed,
                    around: call.cells_around,
                    body: f.all,
                    ends_sharing: placement.regions.fresh && f.ends_sharing,
                    is_mandatory: c.is_always_inline,
                };
                let pooled = placement.regions.pooled_locals(locals);
                let growth = placement.regions.growth(&takes, pooled);
                let charge = match takes.ends_sharing {
                    true => growth,
                    false => cost.min(growth),
                };
                let requested = placement.regions.requested;
                let grown = pooled - placement.orig_locals - requested + charge;
                let own = placement.own_cells + requested;
                let refused = |why: &str| {
                    #[cfg(feature = "codegen_test")]
                    if std::env::var("BADC_LOG_INLINE").is_ok() {
                        eprintln!(
                            "[inline] refused callee={} in caller={}: {why}",
                            c.name, caller.name
                        );
                    }
                    #[cfg(not(feature = "codegen_test"))]
                    let _ = why;
                };
                if !c.is_always_inline
                    && charge > 0
                    && (grown > CALLER_FRAME_ABS_SLOTS
                        || placement.stack.exceeded(own + grown, own))
                {
                    refused("its frame");
                    unaffordable.insert(*target_pc);
                    continue;
                }
                // A value-form aggregate argument the splice cannot
                // resolve to an address leaves the site out of line.
                let Some(bound) = splice_arg_addresses(&caller.insts, args, arg_aggs, c) else {
                    continue;
                };
                // The region backing the callee's relocated slots,
                // shared across call sites when sound (see
                // `CallerRegions`).
                if !c.is_always_inline
                    && let Some(room) = placement.room.as_mut()
                {
                    match room.checked_sub(f.emitted) {
                        Some(left) => *room = left,
                        None => {
                            refused("the caller's size");
                            continue;
                        }
                    }
                }
                let region_base = if needed > 0 {
                    takes.key = splice_region_key(
                        caller.ent_pc,
                        c,
                        placement.cyclic,
                        placement.sp_tainted,
                        &bound,
                        &caller.insts,
                    );
                    placement.regions.place(&takes, locals)
                } else {
                    locals
                };
                locals = locals.max(region_base + needed);
                if !c.is_always_inline {
                    steps += 1;
                    placement.spend_cycle(c.ent_pc);
                }
                promotes &= !(c.insts.iter().enumerate()).any(|(v, i)| {
                    f.live[v] && matches!(i, Inst::InlineAsm { asm, .. } if asm.references_sp())
                });
                #[cfg(feature = "codegen_test")]
                if std::env::var("BADC_LOG_INLINE").is_ok() {
                    eprintln!(
                        "[inline] MULTIBLOCK splice callee={cn} ({cb} blks) into caller={n}",
                        cn = c.name,
                        cb = c.blocks.len(),
                        n = caller.name
                    );
                }
                round.push(Site {
                    block,
                    call_pc: pc,
                    callee,
                    args: bound,
                    pack: ArgPack::at(call),
                    ret_slot: *ret_slot_local,
                    region_base,
                    on_panic: call.on_panic,
                    around: call.cells_around + f.own.chain,
                });
            }
        }
        if round.is_empty() {
            break;
        }
        splice_sites(
            caller,
            &round,
            placement.whole_vector,
            placement.regions.fresh,
        );
        spliced = true;
    }
    spliced
}
