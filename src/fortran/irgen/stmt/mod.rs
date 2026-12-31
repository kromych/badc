//! Per-procedure SSA IR lowering: frame layout, control flow, DO loops,
//! cleanup/unwinding, and low-level SSA helpers.

mod array_ctrl;
mod assign;
mod intrinsic_sub;

use crate::badc_backend::debug_info::VOID_PTR;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::Target;
use crate::badc_codegen::aggregate::AggArg;
use crate::badc_codegen::ir::{
    ArgWidths, BinOp, BlockId, FpCastKind, FpMask, Inst, InstSrc, LoadKind, StoreKind, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use self::array_ctrl::emit_scatter_loop;
use super::expr::RVal;
use super::runtime::{ensure_str_cmp, ensure_str_copy};
use super::{
    ModuleIrGen, ProcAbi, RetAbi, configure_builder_ret_abi, load_store_for_scalar,
    load_store_for_scalar_on, ret_uses_descriptor, unpack_abi_params,
};

/// Backing storage representation of one HIR local variable inside `FuncIrGen`.
#[derive(Debug, Clone)]
pub(crate) enum LocalRep {
    /// Stack scalar directly in a single SSA local slot.
    DirectScalar { slot: i64, base: BaseType },
    /// Stack memory buffer (`alloc_synthetic_struct`) for arrays, structs, complex, char, descriptors.
    MemoryBuf {
        slot: i64,
        char_len_slot: Option<i64>,
    },
    /// Pointer slot holding dynamically allocated stack/alloca buffer (automatic array or dynamic char).
    DynamicBuf {
        ptr_slot: i64,
        len_slot: Option<i64>,
    },
    /// Pass-by-reference dummy parameter (holds pointer; optional hidden char length slot).
    ByRefParam {
        ptr_slot: i64,
        char_len_slot: Option<i64>,
        dyn_char_len_slot: Option<i64>,
        is_descriptor: bool,
    },
    /// Pass-by-value scalar dummy parameter (with `present_slot` when `OPTIONAL, VALUE`).
    ByValParam {
        slot: i64,
        base: BaseType,
        present_slot: Option<i64>,
    },
    /// Module or `SAVE`d static global.
    Global { id: GlobalId },
    /// `COMMON` block member at constant offset.
    Common { block: CommonId, offset: u64 },
    /// Member of a local `EQUIVALENCE` stack buffer.
    EquivMember { group_slot: i64, offset: u64 },
    /// Host-associated variable in enclosing `CONTAINS` procedure: its address, and its descriptor or
    /// its length, as the table of the host has them at the entry.
    HostCaptured { ptr_slot: i64, meta_slot: i64 },
}

/// Active loop/block branch targets and unwind state for `EXIT`, `CYCLE`, and label jumps.
#[derive(Debug, Clone)]
pub(crate) struct LoopBlocks {
    pub loop_id: u32,
    pub continue_bb: BlockId,
    pub break_bb: BlockId,
    pub block_sp: Option<i64>,
    pub block_allocatables: Vec<LocalId>,
    pub block_labels: BTreeSet<u32>,
}

/// Per-procedure SSA IR generator.
pub(crate) struct FuncIrGen<'a, 'm> {
    pub m: &'m mut ModuleIrGen<'a>,
    pub proc: &'a HirProc,
    pub abi: ProcAbi,
    pub b: SsaBuilder,
    pub local_reps: Vec<LocalRep>,
    /// Latched entry-time `(lower_slot, optional_extent_slot)` per dynamic non-descriptor local.
    pub local_dim_slots: Vec<Vec<(i64, Option<i64>)>>,
    /// Slot holding hidden result pointer (for `ComplexOutPtr`, `HiddenPtr`, `CharHidden`).
    pub ret_ptr_slot: Option<i64>,
    /// Slot holding hidden result character length (`CharHidden`).
    pub ret_len_slot: Option<i64>,
    /// Slot holding static link pointer for internal `CONTAINS` procedure.
    pub static_link_slot: Option<i64>,
    /// Numeric statement label -> SSA BlockId.
    pub label_blocks: BTreeMap<u32, BlockId>,
    /// Stack of active loops for `EXIT` / `CYCLE`.
    pub loops: Vec<LoopBlocks>,
    /// Current SSA block has already been closed by a terminator.
    pub terminated: bool,
}

pub(super) fn collect_hir_expr_local_refs(expr: &HirExpr, out: &mut Vec<LocalId>) {
    match &expr.kind {
        HirExprKind::Const(_) | HirExprKind::Global(_) => {}
        HirExprKind::Local(lid) => out.push(*lid),
        HirExprKind::ProcRef(callee) => collect_hir_callee_local_refs(callee, out),
        HirExprKind::ArrayIndex { base, indices } => {
            collect_hir_expr_local_refs(base, out);
            for i in indices {
                collect_hir_expr_local_refs(i, out);
            }
        }
        HirExprKind::ArraySection { base, subscripts } => {
            collect_hir_expr_local_refs(base, out);
            for s in subscripts {
                match s {
                    HirSubscript::Scalar(e) | HirSubscript::Vector(e) => {
                        collect_hir_expr_local_refs(e, out);
                    }
                    HirSubscript::Triplet { start, end, stride } => {
                        if let Some(e) = start {
                            collect_hir_expr_local_refs(e, out);
                        }
                        if let Some(e) = end {
                            collect_hir_expr_local_refs(e, out);
                        }
                        if let Some(e) = stride {
                            collect_hir_expr_local_refs(e, out);
                        }
                    }
                }
            }
        }
        HirExprKind::Substring { base, start, end } => {
            collect_hir_expr_local_refs(base, out);
            if let Some(e) = start {
                collect_hir_expr_local_refs(e, out);
            }
            if let Some(e) = end {
                collect_hir_expr_local_refs(e, out);
            }
        }
        HirExprKind::Field { base, .. }
        | HirExprKind::Cast { expr: base, .. }
        | HirExprKind::Unary { expr: base, .. } => collect_hir_expr_local_refs(base, out),
        HirExprKind::Binary { lhs, rhs, .. } | HirExprKind::ComplexCtor { re: lhs, im: rhs } => {
            collect_hir_expr_local_refs(lhs, out);
            collect_hir_expr_local_refs(rhs, out);
        }
        HirExprKind::StructCtor { fields, .. } => {
            for f in fields {
                collect_hir_expr_local_refs(f, out);
            }
        }
        HirExprKind::ArrayCtor { items, char_len } => {
            if let Some(cl) = char_len {
                collect_hir_expr_local_refs(cl, out);
            }
            for it in items {
                collect_hir_ac_local_refs(it, out);
            }
        }
        HirExprKind::Call { callee, args, .. } => {
            collect_hir_callee_local_refs(callee, out);
            for a in args {
                if let HirCallArg::Expr { expr, .. } = a {
                    collect_hir_expr_local_refs(expr, out);
                }
            }
        }
        HirExprKind::IntrinsicCall { args, .. } => {
            for a in args.iter().flatten() {
                collect_hir_expr_local_refs(a, out);
            }
        }
    }
}

fn collect_hir_callee_local_refs(callee: &HirCallee, out: &mut Vec<LocalId>) {
    match callee {
        HirCallee::Proc(_) | HirCallee::Extern(_) => {}
        HirCallee::DummyProc(lid) => out.push(*lid),
        HirCallee::ProcPtr(e) => collect_hir_expr_local_refs(e, out),
    }
}

fn collect_hir_ac_local_refs(item: &HirArrayCtorItem, out: &mut Vec<LocalId>) {
    match item {
        HirArrayCtorItem::Expr(e) => collect_hir_expr_local_refs(e, out),
        HirArrayCtorItem::ImpliedDo {
            items,
            start,
            end,
            step,
            ..
        } => {
            collect_hir_expr_local_refs(start, out);
            collect_hir_expr_local_refs(end, out);
            if let Some(s) = step {
                collect_hir_expr_local_refs(s, out);
            }
            for it in items {
                collect_hir_ac_local_refs(it, out);
            }
        }
    }
}

fn topo_sort_locals_by_spec_deps(locals: &[HirLocal], ids: &mut Vec<LocalId>) {
    if ids.len() <= 1 {
        return;
    }
    let pos_of: BTreeMap<LocalId, usize> = ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
    let mut state = alloc::vec![0u8; ids.len()];
    let mut order = Vec::with_capacity(ids.len());
    fn visit(
        idx: usize,
        ids: &[LocalId],
        pos_of: &BTreeMap<LocalId, usize>,
        locals: &[HirLocal],
        state: &mut [u8],
        order: &mut Vec<LocalId>,
    ) {
        if state[idx] != 0 {
            return;
        }
        state[idx] = 1;
        let loc = &locals[ids[idx].0 as usize];
        let mut refs = Vec::new();
        for d in &loc.dim_exprs {
            collect_hir_expr_local_refs(&d.lower, &mut refs);
            if let Some(u) = &d.upper {
                collect_hir_expr_local_refs(u, &mut refs);
            }
        }
        if let Some(cle) = &loc.char_len_expr {
            collect_hir_expr_local_refs(cle, &mut refs);
        }
        for dep in refs {
            if let Some(&didx) = pos_of.get(&dep)
                && state[didx] == 0
            {
                visit(didx, ids, pos_of, locals, state, order);
            }
        }
        state[idx] = 2;
        order.push(ids[idx]);
    }
    for i in 0..ids.len() {
        visit(i, ids, &pos_of, locals, &mut state, &mut order);
    }
    *ids = order;
}

/// The source position of `span` in file `file`, when the module records them.
pub(crate) fn src_at(
    m: &ModuleIrGen<'_>,
    file: u32,
    span: crate::fortran::span::Span,
) -> Option<InstSrc> {
    if span.start == 0 && span.end == 0 {
        return None;
    }
    let (_, map) = m.debug_sources.get(file as usize)?;
    let lc = map.line_col(span.start);
    (lc.line > 0).then_some(InstSrc {
        line: lc.line,
        col: 0,
        file,
        offset: span.start,
    })
}

/// What every call of `proc` promises for the parameters that hold the address
/// of a dummy argument's object. In the mask are those whose object only the
/// dummy reaches while the procedure runs: it is no pointer, target, or volatile
/// variable. The sizes, by parameter, are of the scalars that have to be present.
fn dummy_objects(proc: &HirProc, abi: &ProcAbi, types: &TypeTable) -> (u64, Vec<u64>) {
    let mut unaliased = 0;
    let mut sizes = alloc::vec![0; abi.slots.len()];
    let dummies = proc.params.iter().filter(|p| !p.is_alt_return);
    for (p, &slot) in dummies.zip(&abi.user_param_slots) {
        let by_address = !p.is_value
            && !p.is_allocatable
            && !p.is_pointer
            && !p.ty.uses_descriptor()
            && p.ty.base != BaseType::Procedure;
        if by_address && !p.is_shared && slot < 64 {
            unaliased |= 1 << slot;
        }
        if by_address && !p.is_optional && p.ty.is_scalar() {
            sizes[slot] = types.base_size_of(p.ty.base);
        }
    }
    (unaliased, sizes)
}

/// Lower one defined [`HirProc`] into a [`FunctionSsa`](crate::badc_codegen::ir::FunctionSsa) and push it to `m.ssa_funcs`.
pub(crate) fn lower_proc<'a>(m: &mut ModuleIrGen<'a>, pid: ProcId) {
    let proc: &'a HirProc = &m.hir.procs[pid.0 as usize];
    if let Some(HirEntry::Thunk { master, selector }) = proc.entry {
        return super::entry::lower_entry_thunk(m, pid, master, selector);
    }
    let ent_pc = m.proc_pcs[&pid];
    let abi = m.proc_abis[&pid].clone();

    let mut b = m.builder(ent_pc, abi.slots.len());
    b.set_name(proc.link_name.clone());
    b.set_param_widths(abi.widths);
    if !abi.extra_widths.is_empty() {
        b.set_extra_param_widths(abi.extra_widths.clone());
    }
    for (i, s) in abi.slots.iter().enumerate() {
        if s.is_fp {
            b.mark_param_fp(i);
        }
    }
    let _ = configure_builder_ret_abi(&mut b, &abi.ret, m.target, m.hir.main_proc == Some(pid));
    let (unaliased, sizes) = dummy_objects(proc, &abi, &m.hir.types);
    b.set_restrict_params(unaliased);
    b.set_param_objects(sizes);

    // Reserve an alloca frame slot for automatic arrays, VLAs, and dynamic strings.
    let alloca_slot = b.alloc_synthetic_local();
    let _alloca = b.alloca_init(alloca_slot);

    // Unpack incoming ABI parameters in block 0.
    let (incoming, _) = unpack_abi_params(
        &mut b,
        &abi.slots,
        &abi.aggs,
        &abi.fp_mask,
        abi.widths,
        m.target,
    );

    let ret_ptr_slot = match &abi.ret {
        r if matches!(r, RetAbi::CharHidden) || r.takes_out_ptr() => {
            let s = b.alloc_synthetic_local();
            b.store_local(s, incoming[0], StoreKind::I64);
            Some(s)
        }
        _ => None,
    };
    let ret_len_slot = match &abi.ret {
        RetAbi::CharHidden => {
            let s = b.alloc_synthetic_local();
            b.store_local(s, incoming[1], StoreKind::I64);
            Some(s)
        }
        _ => None,
    };
    let static_link_slot = abi.static_link_slot.map(|si| {
        let s = b.alloc_synthetic_local();
        b.store_local(s, incoming[si], StoreKind::I64);
        s
    });

    // Allocate local equivalence group stack buffers.
    let mut equiv_map: BTreeMap<LocalId, (i64, u64)> = BTreeMap::new();
    for grp in &proc.equiv_groups {
        let gslot = b.alloc_synthetic_struct(grp.size.max(1) as i64, grp.align.max(1) as i64);
        for &(lid, off) in &grp.members {
            equiv_map.insert(lid, (gslot, off));
        }
    }

    // Map parameter hidden character length slots.
    let mut param_char_len_slots: BTreeMap<usize, i64> = BTreeMap::new();
    for &(p_idx, len_abi_idx) in &abi.char_len_slots {
        let ls = b.alloc_synthetic_local();
        b.store_local(ls, incoming[len_abi_idx], StoreKind::I64);
        param_char_len_slots.insert(p_idx, ls);
    }

    // Build user param index -> ABI slot index lookup (skipping alt returns).
    let mut param_to_abi: BTreeMap<usize, usize> = BTreeMap::new();
    let mut u_idx = 0usize;
    for (p_idx, p) in proc.params.iter().enumerate() {
        if !p.is_alt_return {
            if let Some(&slot_idx) = abi.user_param_slots.get(u_idx) {
                param_to_abi.insert(p_idx, slot_idx);
            }
            u_idx += 1;
        }
    }

    // Allocate latched dimension slots for explicit/assumed-size dynamic arrays.
    let mut local_dim_slots: Vec<Vec<(i64, Option<i64>)>> = Vec::with_capacity(proc.locals.len());
    for loc in &proc.locals {
        let needs_latched_dims = matches!(
            loc.storage,
            LocalStorage::Param { .. } | LocalStorage::Stack
        ) && !loc.dim_exprs.is_empty()
            && !loc.ty.uses_descriptor()
            && !loc.is_allocatable
            && !loc.is_pointer
            && loc
                .ty
                .array
                .as_ref()
                .is_some_and(|a| a.const_len().is_none());
        if needs_latched_dims {
            let slots: Vec<(i64, Option<i64>)> = loc
                .dim_exprs
                .iter()
                .map(|de| {
                    let lo_s = b.alloc_synthetic_local();
                    let ext_s = de.upper.as_ref().map(|_| b.alloc_synthetic_local());
                    (lo_s, ext_s)
                })
                .collect();
            local_dim_slots.push(slots);
        } else {
            local_dim_slots.push(Vec::new());
        }
    }

    // Allocate LocalRep for every local variable.
    let mut local_reps = Vec::with_capacity(proc.locals.len());
    let mut deferred_spec_setup: Vec<LocalId> = Vec::new();
    let mut deferred_dynamic_allocs: Vec<LocalId> = Vec::new();
    for loc in &proc.locals {
        if let Some(&(gslot, off)) = equiv_map.get(&loc.id) {
            local_reps.push(LocalRep::EquivMember {
                group_slot: gslot,
                offset: off,
            });
            continue;
        }
        match &loc.storage {
            LocalStorage::Param { param_index } => {
                let p = &proc.params[*param_index];
                if p.is_alt_return {
                    let s = b.alloc_synthetic_local();
                    local_reps.push(LocalRep::DirectScalar {
                        slot: s,
                        base: BaseType::INT4,
                    });
                } else {
                    let abi_idx = param_to_abi[param_index];
                    let val = incoming[abi_idx];
                    if p.is_value && p.ty.is_scalar() && p.ty.base.is_direct_abi_scalar() {
                        let s = b.alloc_synthetic_local();
                        let (lk, sk, is_fp, is_f32, _) =
                            load_store_for_scalar_on(p.ty.base, m.target);
                        if p.is_optional {
                            let ps = b.alloc_synthetic_local();
                            b.store_local(ps, val, StoreKind::I64);
                            let zv = if is_fp {
                                if is_f32 {
                                    b.imm_f32(0.0f32.to_bits())
                                } else {
                                    let zi = b.imm(0);
                                    b.fp_cast(FpCastKind::BitsFp, zi)
                                }
                            } else {
                                b.imm(0)
                            };
                            b.store_local(s, zv, sk);
                            let load_bb = b.new_block();
                            let done_bb = b.new_block();
                            b.branch_nonzero(val, load_bb, done_bb);
                            b.switch_to(load_bb);
                            let loaded = b.load(val, lk);
                            let loaded = if is_f32 { b.mark_f32(loaded) } else { loaded };
                            b.store_local(s, loaded, sk);
                            b.jmp(done_bb);
                            b.switch_to(done_bb);
                            local_reps.push(LocalRep::ByValParam {
                                slot: s,
                                base: p.ty.base,
                                present_slot: Some(ps),
                            });
                        } else {
                            b.store_local(s, val, sk);
                            local_reps.push(LocalRep::ByValParam {
                                slot: s,
                                base: p.ty.base,
                                present_slot: None,
                            });
                        }
                    } else {
                        let ps = b.alloc_synthetic_local();
                        b.store_local(ps, val, StoreKind::I64);
                        let is_desc = p.ty.uses_descriptor() || p.is_allocatable || p.is_pointer;
                        let cl_slot = param_char_len_slots.get(param_index).copied();
                        let dyn_cl_slot =
                            (matches!(p.ty.base, BaseType::Character(CharLen::Dynamic))
                                && loc.char_len_expr.is_some())
                            .then(|| b.alloc_synthetic_local());
                        local_reps.push(LocalRep::ByRefParam {
                            ptr_slot: ps,
                            char_len_slot: cl_slot,
                            dyn_char_len_slot: dyn_cl_slot,
                            is_descriptor: is_desc,
                        });
                        // A structure C passes as its bytes, or as a copy, is the callee's own.
                        let owned =
                            matches!(abi.aggs[abi_idx], Some(AggArg::Bytes(_) | AggArg::Copy));
                        if (p.ty.uses_descriptor() && !p.is_pointer && !p.is_allocatable)
                            || (p.is_value && !owned)
                            || (p.is_intent_out
                                && !p.is_pointer
                                && (p.is_allocatable || matches!(p.ty.base, BaseType::Derived(_))))
                            || dyn_cl_slot.is_some()
                            || !local_dim_slots[loc.id.0 as usize].is_empty()
                        {
                            deferred_spec_setup.push(loc.id);
                        }
                    }
                }
            }
            LocalStorage::Global(gid) => {
                local_reps.push(LocalRep::Global { id: *gid });
            }
            LocalStorage::Common { block, offset } => {
                local_reps.push(LocalRep::Common {
                    block: *block,
                    offset: *offset,
                });
            }
            LocalStorage::HostVar { host_capture_idx } => {
                let link = static_link_slot.expect("internal proc static link");
                let table = b.load_local(link, LoadKind::I64);
                let mut word = |at: usize| {
                    let p = b.binop_imm(BinOp::Add, table, at as i64);
                    let v = b.load(p, LoadKind::I64);
                    let s = b.alloc_synthetic_local();
                    b.store_local(s, v, StoreKind::I64);
                    s
                };
                local_reps.push(LocalRep::HostCaptured {
                    ptr_slot: word(host_capture_idx * 16),
                    meta_slot: word(host_capture_idx * 16 + 8),
                });
            }
            LocalStorage::Stack => {
                let is_ap = loc.is_allocatable || loc.is_pointer;
                if proc.result_local == Some(loc.id)
                    && matches!(abi.ret, RetAbi::CharHidden)
                    && matches!(loc.ty.base, BaseType::Character(CharLen::Assumed))
                    && !is_ap
                {
                    local_reps.push(LocalRep::ByRefParam {
                        ptr_slot: ret_ptr_slot.expect("char hidden ret ptr"),
                        char_len_slot: ret_len_slot,
                        dyn_char_len_slot: None,
                        is_descriptor: false,
                    });
                    continue;
                }
                let needs_dynamic_alloc = !is_ap
                    && (loc
                        .ty
                        .array
                        .as_ref()
                        .is_some_and(|a| a.const_len().is_none() && !a.uses_descriptor())
                        || matches!(loc.ty.base, BaseType::Character(CharLen::Dynamic)));
                if needs_dynamic_alloc {
                    let ps = b.alloc_synthetic_local();
                    let ls = matches!(loc.ty.base, BaseType::Character(CharLen::Dynamic))
                        .then(|| b.alloc_synthetic_local());
                    local_reps.push(LocalRep::DynamicBuf {
                        ptr_slot: ps,
                        len_slot: ls,
                    });
                    if !loc.is_block_scoped {
                        deferred_dynamic_allocs.push(loc.id);
                    }
                } else if loc.ty.is_scalar() && !is_ap && loc.ty.base.is_direct_abi_scalar() {
                    let s = b.alloc_synthetic_local();
                    local_reps.push(LocalRep::DirectScalar {
                        slot: s,
                        base: loc.ty.base,
                    });
                } else {
                    let sz = m.hir.types.storage_size_of(&loc.ty, is_ap).max(1) as i64;
                    let al = m.hir.types.storage_align_of(&loc.ty, is_ap).max(1) as i64;
                    let s = b.alloc_synthetic_struct(sz, al);
                    // Zero-initialize descriptors, pointers, allocatables, and derived types containing them.
                    if is_ap || m.hir.types.type_needs_zero_init(&loc.ty) {
                        let addr = b.local_addr(s);
                        b.mzero(addr, sz, al as u32);
                    }
                    let cls = matches!(loc.ty.base, BaseType::Character(CharLen::Dynamic))
                        .then(|| b.alloc_synthetic_local());
                    local_reps.push(LocalRep::MemoryBuf {
                        slot: s,
                        char_len_slot: cls,
                    });
                    if cls.is_some() && !loc.is_block_scoped {
                        deferred_dynamic_allocs.push(loc.id);
                    }
                }
            }
        }
    }

    let mut fg = FuncIrGen {
        m,
        proc,
        abi,
        b,
        local_reps,
        local_dim_slots,
        ret_ptr_slot,
        ret_len_slot,
        static_link_slot,
        label_blocks: BTreeMap::new(),
        loops: Vec::new(),
        terminated: false,
    };

    // Rebase assumed-shape dummy lower bounds, copy non-direct VALUE dummies, and allocate
    // automatic arrays / dynamic-length character locals in joint specification-dependency order.
    deferred_spec_setup.extend(deferred_dynamic_allocs);
    topo_sort_locals_by_spec_deps(&proc.locals, &mut deferred_spec_setup);
    for lid in deferred_spec_setup {
        match proc.locals[lid.0 as usize].storage {
            LocalStorage::Param { .. } => fg.emit_param_prologue_setup(lid),
            LocalStorage::Stack => fg.emit_dynamic_local_alloc(lid),
            _ => {}
        }
    }

    // Apply any runtime default local initializations (derived types with defaults, non-const inits).
    // INTENT(OUT) dummy parameters apply default initialization inside emit_param_prologue_setup.
    for loc in &proc.locals {
        if !matches!(loc.storage, LocalStorage::Param { .. })
            && let Some(ie) = &loc.init_expr
        {
            if loc.is_pointer {
                let dst = fg.eval_local_addr(loc.id);
                fg.store_pointer_target(dst, &loc.ty, ie, false);
            } else if loc.is_allocatable {
                if !matches!(ie.kind, HirExprKind::Const(ConstVal::Null)) {
                    let lhs_e = HirExpr::new(loc.ty.clone(), HirExprKind::Local(loc.id), proc.span);
                    fg.lower_assign(&lhs_e, ie);
                }
            } else if loc.ty.is_array() {
                let ddesc = fg.build_local_array_desc(loc.id);
                let lbase = loc.ty.base;
                let rbase = ie.ty.base;
                let l_esz = fg.load_desc_elem_size(ddesc);
                match fg.eval_expr(ie) {
                    RVal::Array {
                        desc_ptr: sdesc,
                        owned_buf,
                    } => {
                        let r_esz = fg.load_desc_elem_size(sdesc);
                        fg.emit_array_zip2(ddesc, sdesc, loc.ty.rank(), |this, lp, rp| {
                            let rv = this.load_rval_from_ptr(rp, rbase, Some(r_esz));
                            let rv = this.coerce_rval_base(rv, rbase, lbase);
                            this.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                        if let Some(ob) = owned_buf {
                            fg.emit_free_array_temp(sdesc, ob, &ie.ty);
                        }
                    }
                    rv => {
                        let rv = fg.coerce_rval_base(rv, rbase, lbase);
                        fg.emit_array_foreach(ddesc, loc.ty.rank(), |this, lp| {
                            this.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                        fg.emit_cleanup_scalar_rval(&rv);
                    }
                }
            } else {
                let rv = fg.eval_expr(ie);
                let dst = fg.eval_local_addr(loc.id);
                let dlen = loc
                    .ty
                    .base
                    .is_character()
                    .then(|| fg.eval_local_char_len(loc.id));
                fg.store_rval_to_ptr(dst, &rv, loc.ty.base, dlen);
                fg.emit_cleanup_scalar_rval(&rv);
            }
        }
    }

    // Lower body statements.
    fg.lower_stmt_list(&proc.body);

    // If `END` carried a label, bind it right before the epilogue.
    if let Some(elbl) = proc.end_label {
        let end_bb = fg.get_or_create_label_block(elbl);
        if !fg.terminated {
            fg.b.jmp(end_bb);
        }
        fg.b.switch_to(end_bb);
        fg.terminated = false;
    }

    if !fg.terminated {
        fg.emit_proc_return(None);
    }

    fg.b.close_dead_blocks();
    fg.b.place_region_members();
    let local_reps = fg.local_reps;
    let mut func = fg.b.finish();
    discard_empty_stack_scopes(&mut func);
    func.end_pc = ent_pc + 1;
    for (idx, loc) in proc.locals.iter().enumerate() {
        if loc.name.starts_with("__") {
            continue;
        }
        let is_param = matches!(loc.storage, LocalStorage::Param { .. });
        let (fp_slot, by_ref_ptr) = match local_reps.get(idx) {
            Some(LocalRep::DirectScalar { slot, .. } | LocalRep::ByValParam { slot, .. }) => {
                (*slot, false)
            }
            Some(LocalRep::MemoryBuf { slot, .. })
                if !loc.is_allocatable
                    && !loc.is_pointer
                    && !loc.ty.uses_descriptor()
                    && !matches!(loc.ty.base, BaseType::Character(CharLen::Dynamic)) =>
            {
                (*slot, false)
            }
            Some(LocalRep::ByRefParam {
                ptr_slot,
                is_descriptor: false,
                ..
            }) => (*ptr_slot, true),
            _ => continue,
        };
        let ot = m.debug_object_type(&loc.ty, by_ref_ptr);
        let mut v = ot.variable(ent_pc, &loc.name, fp_slot, is_param);
        v.decl_file = proc.source_file;
        m.variables.push(v);
    }
    m.ssa_funcs.push(func);
}

/// Each saved stack pointer has a private slot. In a procedure with dynamic
/// storage, keep a slot if any restore crosses an allocation or a block edge.
fn discard_empty_stack_scopes(func: &mut crate::badc_codegen::ir::FunctionSsa) {
    let insts = &mut func.insts;
    let mut init = None;
    let mut dynamic = false;
    let mut keep = BTreeSet::new();
    let mut saved = Vec::new();
    let mut markers = Vec::new();
    for block in &func.blocks {
        saved.clear();
        for id in block.inst_range.clone() {
            let pc = id as usize;
            let (kind, args) = match &insts[pc] {
                Inst::AllocaInit(_) => {
                    init = Some(pc);
                    continue;
                }
                Inst::Intrinsic { kind, args } => (Intrinsic::from_i64(*kind), args),
                _ => continue,
            };
            // Check the shape emitted by save_alloca_stack / restore_alloca_stack
            // before editing anything. One save can feed several exit paths.
            match kind {
                Some(Intrinsic::Alloca) => {
                    dynamic = true;
                    saved.clear();
                }
                Some(Intrinsic::AllocaSave) => {
                    let Some(&Inst::StoreLocal { off, value, .. }) = insts.get(pc + 1) else {
                        return;
                    };
                    if value != id {
                        return;
                    }
                    saved.push(off);
                    markers.push((off, pc, pc + 1));
                }
                Some(Intrinsic::AllocaRestore) => {
                    let [slot] = args[..] else { return };
                    let Some(&Inst::LoadLocal { off, .. }) = insts.get(slot as usize) else {
                        return;
                    };
                    if saved.pop() != Some(off) {
                        keep.insert(off);
                        saved.clear();
                    }
                    markers.push((off, pc, slot as usize));
                }
                _ => {}
            }
        }
    }
    if !dynamic && let Some(pc) = init {
        insts[pc] = Inst::Undef;
    }
    for (off, pc, slot) in markers {
        if !dynamic || !keep.contains(&off) {
            insts[pc] = Inst::Undef;
            insts[slot] = Inst::Undef;
        }
    }
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(crate) fn get_or_create_label_block(&mut self, lbl: u32) -> BlockId {
        if let Some(&bb) = self.label_blocks.get(&lbl) {
            return bb;
        }
        let bb = self.b.new_block();
        self.label_blocks.insert(lbl, bb);
        bb
    }

    pub(crate) fn save_alloca_stack(&mut self) -> i64 {
        let slot = self.b.alloc_synthetic_local();
        let sp = self.b.intrinsic(Intrinsic::AllocaSave as i64, Vec::new());
        self.b.store_local(slot, sp, StoreKind::I64);
        slot
    }

    pub(crate) fn restore_alloca_stack(&mut self, slot: i64) {
        let sp = self.b.load_local(slot, LoadKind::I64);
        self.b
            .intrinsic(Intrinsic::AllocaRestore as i64, alloc::vec![sp]);
    }

    pub(super) fn latch_local_dim_slots(&mut self, lid: LocalId) {
        let slots = self.local_dim_slots[lid.0 as usize].clone();
        if slots.is_empty() {
            return;
        }
        let dim_exprs = self.proc.locals[lid.0 as usize].dim_exprs.clone();
        for (de, (lo_s, ext_s)) in dim_exprs.iter().zip(slots.iter()) {
            let lo = self.eval_scalar_i64(&de.lower);
            self.b.store_local(*lo_s, lo, StoreKind::I64);
            if let (Some(up), Some(es)) = (&de.upper, *ext_s) {
                let hi = self.eval_scalar_i64(up);
                let diff = self.b.binop(BinOp::Sub, hi, lo);
                let raw_ext = self.b.binop_imm(BinOp::Add, diff, 1);
                let ext = self.clamp_min_i64(raw_ext, 0);
                self.b.store_local(es, ext, StoreKind::I64);
            }
        }
    }

    pub(super) fn emit_param_prologue_setup(&mut self, lid: LocalId) {
        let LocalStorage::Param { param_index } = self.proc.locals[lid.0 as usize].storage else {
            return;
        };
        let p = self.proc.params[param_index].clone();
        let LocalRep::ByRefParam {
            ptr_slot,
            char_len_slot,
            dyn_char_len_slot,
            ..
        } = self.local_reps[lid.0 as usize]
        else {
            return;
        };
        let in_ptr = self.b.load_local(ptr_slot, LoadKind::I64);
        let has_dim_slots = !self.local_dim_slots[lid.0 as usize].is_empty();
        if dyn_char_len_slot.is_some() || has_dim_slots {
            let z = self.b.imm(0);
            if let Some(dls) = dyn_char_len_slot {
                self.b.store_local(dls, z, StoreKind::I64);
            }
            if has_dim_slots {
                let slots = self.local_dim_slots[lid.0 as usize].clone();
                for (lo_s, ext_s) in slots {
                    self.b.store_local(lo_s, z, StoreKind::I64);
                    if let Some(es) = ext_s {
                        self.b.store_local(es, z, StoreKind::I64);
                    }
                }
            }
            let mut present = p.is_optional.then_some(in_ptr);
            if let Some(spec) = self.spec_dummies_present(lid) {
                present = Some(match present {
                    Some(own) => {
                        let own = self.b.binop_imm(BinOp::Ne, own, 0);
                        self.b.binop(BinOp::And, own, spec)
                    }
                    None => spec,
                });
            }
            let skip_bb = present.map(|c| {
                let latch_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(c, latch_bb, done_bb);
                self.b.switch_to(latch_bb);
                done_bb
            });
            if let Some(dls) = dyn_char_len_slot
                && let Some(cle) = self.proc.locals[lid.0 as usize].char_len_expr.clone()
            {
                let raw_l = self.eval_scalar_i64(&cle);
                let l = self.clamp_min_i64(raw_l, 0);
                self.b.store_local(dls, l, StoreKind::I64);
            }
            if has_dim_slots {
                self.latch_local_dim_slots(lid);
            }
            if let Some(done_bb) = skip_bb {
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
        }
        let dim_exprs = self.proc.locals[lid.0 as usize].dim_exprs.clone();

        if p.ty.uses_descriptor() && !p.ty.is_assumed_rank() && !p.is_pointer && !p.is_allocatable {
            let rank = p.ty.rank();
            let dsz = desc_size_bytes(rank) as i64;
            let lslot = self.b.alloc_synthetic_struct(dsz, 8);
            let ldesc = self.b.local_addr(lslot);
            let copy_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(in_ptr, copy_bb, done_bb);
            self.b.switch_to(copy_bb);
            if p.is_value {
                let esz = self.load_desc_elem_size(in_ptr);
                let mut dims = Vec::with_capacity(rank);
                for d in 0..rank {
                    let lo = if let Some(de) = dim_exprs.get(d) {
                        self.eval_scalar_i64(&de.lower)
                    } else {
                        self.b.imm(1)
                    };
                    let ex = self.desc_load_i64(in_ptr, desc_dim_extent_off(d));
                    dims.push((lo, ex));
                }
                let total = self.init_contiguous_desc(ldesc, None, esz, &dims);
                let nbytes = self.b.binop(BinOp::Mul, total, esz);
                let alloc_sz = self.clamp_min_i64(nbytes, 1);
                let buf = self
                    .b
                    .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
                self.b.store(ldesc, buf, StoreKind::I64);
                let p_base = p.ty.base;
                self.emit_array_zip2(ldesc, in_ptr, rank, |this, lp, rp| {
                    this.emit_guarded_memcpy(lp, rp, esz);
                    if let BaseType::Derived(did) = p_base
                        && this.m.hir.types.derived_has_allocatable(did)
                    {
                        this.emit_clone_derived_allocatables(lp, rp, did, 0);
                    }
                });
            } else {
                self.b.mcpy(ldesc, in_ptr, dsz, 8);
                for d in 0..rank {
                    let lo = if let Some(de) = dim_exprs.get(d) {
                        self.eval_scalar_i64(&de.lower)
                    } else {
                        self.b.imm(1)
                    };
                    let lo_p = self.b.binop_imm(BinOp::Add, ldesc, desc_dim_lower_off(d));
                    self.b.store(lo_p, lo, StoreKind::I64);
                }
            }
            self.b.store_local(ptr_slot, ldesc, StoreKind::I64);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }

        if p.is_intent_out && !p.is_pointer && !p.is_value {
            let out_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(in_ptr, out_bb, done_bb);
            self.b.switch_to(out_bb);
            if p.is_allocatable {
                self.emit_dealloc_slot_and_free(in_ptr, &p.ty, true);
            } else if let BaseType::Derived(did) = p.ty.base {
                let has_a = self.m.hir.types.derived_has_allocatable(did);
                let def_ie = self.proc.locals[lid.0 as usize].init_expr.clone();
                if p.ty.is_scalar() {
                    if has_a {
                        self.emit_dealloc_derived_components(in_ptr, did, 0);
                    }
                    if let Some(ie) = def_ie {
                        let rv = self.eval_expr(&ie);
                        self.store_rval_to_ptr(in_ptr, &rv, p.ty.base, None);
                        self.emit_cleanup_scalar_rval(&rv);
                    }
                } else if !p.ty.is_assumed_size() && (has_a || def_ie.is_some()) {
                    let ddesc = if p.ty.uses_descriptor() {
                        self.b.load_local(ptr_slot, LoadKind::I64)
                    } else {
                        self.build_local_array_desc(lid)
                    };
                    if has_a {
                        self.emit_array_foreach(ddesc, p.ty.rank(), |this, elem_p| {
                            this.emit_dealloc_derived_components(elem_p, did, 0);
                        });
                    }
                    if let Some(ie) = def_ie {
                        let rv = self.eval_expr(&ie);
                        let lbase = p.ty.base;
                        let l_esz = self.load_desc_elem_size(ddesc);
                        self.emit_array_foreach(ddesc, p.ty.rank(), |this, elem_p| {
                            this.store_rval_to_ptr(elem_p, &rv, lbase, Some(l_esz));
                        });
                        self.emit_cleanup_scalar_rval(&rv);
                    }
                }
            }
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }

        if (p.ty.uses_descriptor() && !p.is_pointer && !p.is_allocatable)
            || p.ty.is_assumed_rank()
            || !p.is_value
        {
            return;
        }
        let copy_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(in_ptr, copy_bb, done_bb);
        self.b.switch_to(copy_bb);
        if p.ty.is_array() {
            let p_base = p.ty.base;
            let elem_sz = if p_base.is_character() {
                self.eval_local_char_len(lid)
            } else {
                self.b
                    .imm(self.m.hir.types.base_size_of(p_base).max(1) as i64)
            };
            let mut elem_cnt = self.b.imm(1);
            let dim_slots = self.local_dim_slots[lid.0 as usize].clone();
            if !dim_slots.is_empty() {
                for &(_, ext_s) in &dim_slots {
                    if let Some(es) = ext_s {
                        let e = self.b.load_local(es, LoadKind::I64);
                        elem_cnt = self.b.binop(BinOp::Mul, elem_cnt, e);
                    }
                }
            } else if !dim_exprs.is_empty() {
                for de in &dim_exprs {
                    let lo = self.eval_scalar_i64(&de.lower);
                    let hi = de
                        .upper
                        .as_ref()
                        .map(|u| self.eval_scalar_i64(u))
                        .unwrap_or(lo);
                    let diff = self.b.binop(BinOp::Sub, hi, lo);
                    let ext = self.b.binop_imm(BinOp::Add, diff, 1);
                    let e = self.clamp_min_i64(ext, 0);
                    elem_cnt = self.b.binop(BinOp::Mul, elem_cnt, e);
                }
            } else if let Some(arr) = &p.ty.array
                && let Some(clen) = arr.const_len()
            {
                elem_cnt = self.b.imm(clen as i64);
            }
            let total = self.b.binop(BinOp::Mul, elem_sz, elem_cnt);
            let alloc_sz = self.clamp_min_i64(total, 1);
            let buf = self
                .b
                .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
            self.emit_guarded_memcpy(buf, in_ptr, total);
            if let BaseType::Derived(did) = p_base
                && self.m.hir.types.derived_has_allocatable(did)
            {
                let esz_i = self.m.hir.types.base_size_of(p_base).max(1) as i64;
                emit_scatter_loop(self, elem_cnt, |this, kv| {
                    let off = this.b.binop_imm(BinOp::Mul, kv, esz_i);
                    let dp = this.b.binop(BinOp::Add, buf, off);
                    let sp = this.b.binop(BinOp::Add, in_ptr, off);
                    this.emit_clone_derived_allocatables(dp, sp, did, 0);
                });
            }
            self.b.store_local(ptr_slot, buf, StoreKind::I64);
        } else if p.ty.base.is_character() {
            let dst_len = self.eval_local_char_len(lid);
            let src_len = if let Some(ls) = char_len_slot {
                self.b.load_local(ls, LoadKind::I64)
            } else {
                dst_len
            };
            let alloc_sz = self.clamp_min_i64(dst_len, 1);
            let buf = self
                .b
                .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
            let cp_pc = ensure_str_copy(self.m);
            self.b.call(
                cp_pc,
                alloc::vec![buf, dst_len, in_ptr, src_len],
                4,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
            self.b.store_local(ptr_slot, buf, StoreKind::I64);
        } else {
            let p_base = p.ty.base;
            let sz = self.m.hir.types.base_size_of(p_base).max(1) as i64;
            let al = self.m.hir.types.base_align_of(p_base).max(1) as i64;
            let lslot = self.b.alloc_synthetic_struct(sz, al);
            let laddr = self.b.local_addr(lslot);
            self.b.mcpy(laddr, in_ptr, sz, al as u32);
            if let BaseType::Derived(did) = p_base
                && self.m.hir.types.derived_has_allocatable(did)
            {
                self.emit_clone_derived_allocatables(laddr, in_ptr, did, 0);
            }
            self.b.store_local(ptr_slot, laddr, StoreKind::I64);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    /// In a master, whether each dummy `lid`'s bounds and length read is present: a
    /// procedure that lacks one may not reference `lid` (F2018 15.6.2.6p10).
    fn spec_dummies_present(&mut self, lid: LocalId) -> Option<ValueId> {
        if self.proc.entry != Some(HirEntry::Master) {
            return None;
        }
        let loc = &self.proc.locals[lid.0 as usize];
        let mut refs = Vec::new();
        for d in &loc.dim_exprs {
            collect_hir_expr_local_refs(&d.lower, &mut refs);
            d.upper
                .iter()
                .for_each(|u| collect_hir_expr_local_refs(u, &mut refs));
        }
        loc.char_len_expr
            .iter()
            .for_each(|e| collect_hir_expr_local_refs(e, &mut refs));
        refs.sort();
        refs.dedup();
        let mut all = None;
        for r in refs {
            let LocalStorage::Param { param_index } = self.proc.locals[r.0 as usize].storage else {
                continue;
            };
            let LocalRep::ByRefParam { ptr_slot, .. } = self.local_reps[r.0 as usize] else {
                continue;
            };
            if !self.proc.params[param_index].is_optional {
                continue;
            }
            let ptr = self.b.load_local(ptr_slot, LoadKind::I64);
            let nz = self.b.binop_imm(BinOp::Ne, ptr, 0);
            all = Some(all.map_or(nz, |a| self.b.binop(BinOp::And, a, nz)));
        }
        all
    }

    pub(crate) fn emit_dynamic_local_alloc(&mut self, lid: LocalId) {
        let Some(present) = self.spec_dummies_present(lid) else {
            return self.alloc_dynamic_local(lid);
        };
        let (alloc_bb, done_bb) = (self.b.new_block(), self.b.new_block());
        self.b.branch_nonzero(present, alloc_bb, done_bb);
        self.b.switch_to(alloc_bb);
        self.alloc_dynamic_local(lid);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn alloc_dynamic_local(&mut self, lid: LocalId) {
        let loc = &self.proc.locals[lid.0 as usize];
        if let LocalRep::MemoryBuf {
            char_len_slot: Some(ls),
            ..
        } = self.local_reps[lid.0 as usize]
        {
            let l = if let Some(cle) = loc.char_len_expr.clone() {
                let raw_l = self.eval_scalar_i64(&cle);
                self.clamp_min_i64(raw_l, 0)
            } else {
                self.b.imm(1)
            };
            self.b.store_local(ls, l, StoreKind::I64);
            return;
        }
        let mut elem_sz = if let Some(cle) = loc.char_len_expr.clone() {
            let raw_l = self.eval_scalar_i64(&cle);
            let l = self.clamp_min_i64(raw_l, 0);
            if let LocalRep::DynamicBuf {
                len_slot: Some(ls), ..
            } = self.local_reps[lid.0 as usize]
            {
                self.b.store_local(ls, l, StoreKind::I64);
            }
            l
        } else {
            self.b.imm(self.elem_size_bytes(loc.ty.base))
        };
        self.latch_local_dim_slots(lid);
        let dim_slots = self.local_dim_slots[lid.0 as usize].clone();
        if !dim_slots.is_empty() {
            for &(_, ext_s) in &dim_slots {
                if let Some(es) = ext_s {
                    let e = self.b.load_local(es, LoadKind::I64);
                    elem_sz = self.b.binop(BinOp::Mul, elem_sz, e);
                }
            }
        } else if let Some(arr) = &self.proc.locals[lid.0 as usize].ty.array
            && let Some(clen) = arr.const_len()
        {
            elem_sz = self.b.binop_imm(BinOp::Mul, elem_sz, clen as i64);
        }
        let alloc_sz = self.clamp_min_i64(elem_sz, 1);
        let ptr = self
            .b
            .intrinsic(Intrinsic::Alloca as i64, alloc::vec![alloc_sz]);
        let ty = self.proc.locals[lid.0 as usize].ty.clone();
        if self.m.hir.types.type_needs_zero_init(&ty) {
            self.emit_guarded_memset(ptr, 0, alloc_sz);
        }
        if let LocalRep::DynamicBuf { ptr_slot, .. } = self.local_reps[lid.0 as usize] {
            self.b.store_local(ptr_slot, ptr, StoreKind::I64);
        }
    }

    pub(crate) fn local_has_captured_desc(&self, lid: LocalId) -> bool {
        if !self.local_dim_slots[lid.0 as usize].is_empty() {
            return true;
        }
        let loc = &self.proc.locals[lid.0 as usize];
        matches!(loc.storage, LocalStorage::HostVar { .. })
            && !loc.dim_exprs.is_empty()
            && !loc.ty.uses_descriptor()
            && !loc.is_allocatable
            && !loc.is_pointer
            && loc
                .ty
                .array
                .as_ref()
                .is_some_and(|a| a.const_len().is_none())
    }

    /// Build/return the host capture pointer+meta table (16 bytes per slot) for an internal `CONTAINS` proc.
    pub(crate) fn build_static_link_for_child(&mut self, child_pid: ProcId) -> ValueId {
        let captures = self.m.hir.procs[child_pid.0 as usize].host_captures.clone();
        let n = captures.len().max(1);
        let slot = self.b.alloc_synthetic_struct((n * 16) as i64, 8);
        let table = self.b.local_addr(slot);
        for (i, &host_lid) in captures.iter().enumerate() {
            let ptr = self.eval_local_addr_opt(host_lid);
            let p = self.b.binop_imm(BinOp::Add, table, (i * 16) as i64);
            self.b.store(p, ptr, StoreKind::I64);
            let lp = self.b.binop_imm(BinOp::Add, table, (i * 16 + 8) as i64);
            let second = if self.local_has_captured_desc(host_lid) {
                if self.is_optional_param_local(host_lid) {
                    let d_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(d_s, z, StoreKind::I64);
                    let nz_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(ptr, nz_bb, done_bb);
                    self.b.switch_to(nz_bb);
                    let d = self.build_local_array_desc(host_lid);
                    self.b.store_local(d_s, d, StoreKind::I64);
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                    self.b.load_local(d_s, LoadKind::I64)
                } else {
                    self.build_local_array_desc(host_lid)
                }
            } else if self.proc.locals[host_lid.0 as usize].ty.base.is_character() {
                self.eval_local_char_len(host_lid)
            } else {
                self.b.imm(0)
            };
            self.b.store(lp, second, StoreKind::I64);
        }
        table
    }

    pub(crate) fn eval_local_addr(&mut self, lid: LocalId) -> ValueId {
        match self.local_reps[lid.0 as usize].clone() {
            LocalRep::DirectScalar { slot, .. } | LocalRep::ByValParam { slot, .. } => {
                self.b.local_addr(slot)
            }
            LocalRep::MemoryBuf { slot, .. } => self.b.local_addr(slot),
            LocalRep::DynamicBuf { ptr_slot, .. } => self.b.load_local(ptr_slot, LoadKind::I64),
            LocalRep::ByRefParam { ptr_slot, .. } | LocalRep::HostCaptured { ptr_slot, .. } => {
                self.b.load_local(ptr_slot, LoadKind::I64)
            }
            LocalRep::Global { id } => self.eval_global_addr(id),
            LocalRep::Common { block, offset } => self.eval_common_addr(block, offset),
            LocalRep::EquivMember { group_slot, offset } => {
                let base = self.b.local_addr(group_slot);
                if offset == 0 {
                    base
                } else {
                    self.b.binop_imm(BinOp::Add, base, offset as i64)
                }
            }
        }
    }

    pub(super) fn eval_common_addr(&mut self, block: CommonId, offset: u64) -> ValueId {
        let idx = block.0 as usize;
        let is_internal_eqv = self.m.hir.commons[idx].link_name.starts_with("__eqv_");
        // By name: another unit's strong definition replaces a weak one.
        let base = if !is_internal_eqv {
            self.b.imm_data_extern(self.m.common_syms[idx])
        } else {
            self.b.imm_data(self.m.common_offsets[idx])
        };
        if offset == 0 {
            base
        } else {
            self.b.binop_imm(BinOp::Add, base, offset as i64)
        }
    }

    pub(crate) fn eval_global_addr(&mut self, gid: GlobalId) -> ValueId {
        let idx = gid.0 as usize;
        if let Some((cid, off_in_cb)) = self.m.hir.globals[idx].common_alias
            && !self.m.hir.commons[cid.0 as usize]
                .link_name
                .starts_with("__eqv_")
        {
            return self.eval_common_addr(cid, off_in_cb);
        }
        if let Some(off) = self.m.global_offsets[idx] {
            self.b.imm_data(off)
        } else if let Some(sym_idx) = self.m.global_syms[idx] {
            self.b.imm_data_extern(sym_idx)
        } else {
            self.b.imm(0)
        }
    }

    pub(crate) fn load_i64_if_nonnull(&mut self, base: ValueId, off: i64) -> ValueId {
        let out_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(out_s, z, StoreKind::I64);
        let load_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(base, load_bb, done_bb);
        self.b.switch_to(load_bb);
        let p = if off == 0 {
            base
        } else {
            self.b.binop_imm(BinOp::Add, base, off)
        };
        let v = self.b.load(p, LoadKind::I64);
        self.b.store_local(out_s, v, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(out_s, LoadKind::I64)
    }

    pub(crate) fn eval_local_char_len(&mut self, lid: LocalId) -> ValueId {
        let loc = &self.proc.locals[lid.0 as usize];
        if let BaseType::Character(CharLen::Const(n)) = loc.ty.base {
            return self.b.imm(n as i64);
        }
        if matches!(loc.ty.base, BaseType::Character(CharLen::Deferred))
            && (loc.is_allocatable || loc.is_pointer)
        {
            let base = self.eval_local_addr(lid);
            return self.load_i64_if_nonnull(base, 8);
        }
        match self.local_reps[lid.0 as usize].clone() {
            LocalRep::ByRefParam {
                dyn_char_len_slot: Some(ls),
                ..
            } => self.b.load_local(ls, LoadKind::I64),
            LocalRep::ByRefParam {
                char_len_slot: Some(ls),
                ..
            } => self.b.load_local(ls, LoadKind::I64),
            LocalRep::ByRefParam {
                ptr_slot,
                is_descriptor: true,
                ..
            } => {
                let dp = self.b.load_local(ptr_slot, LoadKind::I64);
                self.load_i64_if_nonnull(dp, DESC_OFF_ELEM_SIZE)
            }
            LocalRep::DynamicBuf {
                len_slot: Some(ls), ..
            }
            | LocalRep::MemoryBuf {
                char_len_slot: Some(ls),
                ..
            } => self.b.load_local(ls, LoadKind::I64),
            LocalRep::HostCaptured { meta_slot, .. } => {
                let w = self.b.load_local(meta_slot, LoadKind::I64);
                if self.local_has_captured_desc(lid) {
                    self.load_i64_if_nonnull(w, DESC_OFF_ELEM_SIZE)
                } else {
                    w
                }
            }
            _ => {
                if self.proc.result_local == Some(lid)
                    && let Some(rls) = self.ret_len_slot
                {
                    self.b.load_local(rls, LoadKind::I64)
                } else if let Some(cle) = self.proc.locals[lid.0 as usize].char_len_expr.clone() {
                    let raw = self.eval_scalar_i64(&cle);
                    self.clamp_min_i64(raw, 0)
                } else {
                    self.b.imm(1)
                }
            }
        }
    }

    pub(crate) fn eval_local_scalar_value_ptr(&mut self, lid: LocalId) -> ValueId {
        let ptr = self.eval_local_addr(lid);
        let loc = &self.proc.locals[lid.0 as usize];
        if loc.is_allocatable || loc.is_pointer {
            self.b.load(ptr, LoadKind::I64)
        } else {
            ptr
        }
    }

    pub(crate) fn load_local_i64(&mut self, lid: LocalId) -> ValueId {
        let loc = &self.proc.locals[lid.0 as usize];
        let bt = loc.ty.base;
        if loc.is_allocatable || loc.is_pointer {
            let ptr = self.eval_local_scalar_value_ptr(lid);
            let (lk, _, _, _, _) = load_store_for_scalar(bt);
            let v = self.b.load(ptr, lk);
            return self.to_i64(v, bt);
        }
        match self.local_reps[lid.0 as usize].clone() {
            LocalRep::DirectScalar { slot, .. } | LocalRep::ByValParam { slot, .. } => {
                let (lk, _, _, _, _) = load_store_for_scalar(bt);
                let v = self.b.load_local(slot, lk);
                self.to_i64(v, bt)
            }
            _ => {
                let ptr = self.eval_local_addr(lid);
                let (lk, _, _, _, _) = load_store_for_scalar(bt);
                let v = self.b.load(ptr, lk);
                self.to_i64(v, bt)
            }
        }
    }

    pub(crate) fn store_local_i64(&mut self, lid: LocalId, val: ValueId) {
        self.store_local_marked(lid, val, false);
    }

    /// Store the next value of a DO variable. Its type holds the sum, the last
    /// one included: an operation without a defined result is prohibited
    /// (F2018 10.1.5, 11.1.7.4.3).
    pub(crate) fn store_next_i64(&mut self, lid: LocalId, val: ValueId) {
        self.store_local_marked(lid, val, true);
    }

    fn store_local_marked(&mut self, lid: LocalId, val: ValueId, nsw: bool) {
        let loc = &self.proc.locals[lid.0 as usize];
        let bt = loc.ty.base;
        let (_, sk, _, _, _) = load_store_for_scalar(bt);
        if loc.is_allocatable || loc.is_pointer {
            let ptr = self.eval_local_scalar_value_ptr(lid);
            self.b.store(ptr, val, sk);
            return;
        }
        match self.local_reps[lid.0 as usize].clone() {
            LocalRep::DirectScalar { slot, .. } | LocalRep::ByValParam { slot, .. } => {
                self.b.store_local_marked(slot, val, sk, false, nsw);
            }
            _ => {
                let ptr = self.eval_local_addr(lid);
                self.b.store(ptr, val, sk);
            }
        }
    }

    /// Emit overflow-safe Fortran DO trip count:
    /// `if step > 0 { if start > end { 0 } else { (end - start) / step + 1 } }`
    /// `else if step < 0 { if start < end { 0 } else { (start - end) / (-step) + 1 } } else { 0 }`.
    pub(crate) fn emit_trip_count_i64(
        &mut self,
        start: ValueId,
        end: ValueId,
        step: ValueId,
    ) -> ValueId {
        let res_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_s, z, StoreKind::I64);

        let pos_bb = self.b.new_block();
        let neg_chk = self.b.new_block();
        let neg_bb = self.b.new_block();
        let pos_calc = self.b.new_block();
        let neg_calc = self.b.new_block();
        let done_bb = self.b.new_block();

        let is_pos = self.b.binop_imm(BinOp::Gt, step, 0);
        self.b.branch_nonzero(is_pos, pos_bb, neg_chk);

        self.b.switch_to(pos_bb);
        let ok_p = self.b.binop(BinOp::Le, start, end);
        self.b.branch_nonzero(ok_p, pos_calc, done_bb);

        self.b.switch_to(pos_calc);
        let diff_p = self.b.binop(BinOp::Sub, end, start);
        let q_p = self.b.binop(BinOp::Divu, diff_p, step);
        let t_p = self.b.binop_imm(BinOp::Add, q_p, 1);
        self.b.store_local(res_s, t_p, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(neg_chk);
        let is_neg = self.b.binop_imm(BinOp::Lt, step, 0);
        self.b.branch_nonzero(is_neg, neg_bb, done_bb);

        self.b.switch_to(neg_bb);
        let ok_n = self.b.binop(BinOp::Ge, start, end);
        self.b.branch_nonzero(ok_n, neg_calc, done_bb);

        self.b.switch_to(neg_calc);
        let diff_n = self.b.binop(BinOp::Sub, start, end);
        let neg_step = self.b.neg(step);
        let q_n = self.b.binop(BinOp::Divu, diff_n, neg_step);
        let t_n = self.b.binop_imm(BinOp::Add, q_n, 1);
        self.b.store_local(res_s, t_n, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        self.b.load_local(res_s, LoadKind::I64)
    }

    pub(crate) fn lower_stmt_list(&mut self, stmts: &[HirStmt]) {
        for s in stmts {
            // If this statement carries a numeric label, attach a target block for GO TOs
            // (even if the preceding statement terminated!).
            if let Some(lbl) = s.label {
                let lbb = self.get_or_create_label_block(lbl);
                if !self.terminated {
                    self.b.jmp(lbb);
                }
                self.b.switch_to(lbb);
                self.terminated = false;
            } else if self.terminated {
                // Unreachable code without a label: emit into a dead block so SSA stays valid.
                let dead = self.b.new_block();
                self.b.switch_to(dead);
                self.terminated = false;
            }
            self.lower_stmt(s);
        }
    }

    pub(crate) fn set_src_from_span(&mut self, span: crate::fortran::span::Span) {
        if let Some(src) = src_at(self.m, self.proc.source_file, span) {
            self.b.set_src(src);
        }
    }

    pub(super) fn lower_stmt(&mut self, stmt: &HirStmt) {
        self.set_src_from_span(stmt.span);
        match &stmt.kind {
            HirStmtKind::Continue => {}
            HirStmtKind::Assign { lhs, rhs } => {
                let sp = self.save_alloca_stack();
                self.lower_assign(lhs, rhs);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::PointerAssign { lhs, rhs } => {
                let sp = self.save_alloca_stack();
                self.lower_pointer_assign(lhs, rhs);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::If {
                cond,
                then_body,
                else_ifs,
                else_body,
                end_label,
            } => self.lower_if(cond, then_body, else_ifs, else_body, *end_label),
            HirStmtKind::ArithmeticIf {
                cond,
                neg_label,
                zero_label,
                pos_label,
            } => self.lower_arithmetic_if(cond, *neg_label, *zero_label, *pos_label),
            HirStmtKind::SelectCase {
                expr,
                cases,
                end_label,
            } => self.lower_select_case(expr, cases, *end_label),
            HirStmtKind::Do {
                id,
                end_label,
                header,
                body,
            } => self.lower_do_stmt(*id, *end_label, header, body),
            HirStmtKind::Block {
                loop_id,
                end_label,
                scoped_allocs,
                scoped_allocatables,
                body,
            } => self.lower_block(
                *loop_id,
                *end_label,
                scoped_allocs,
                scoped_allocatables,
                body,
            ),
            HirStmtKind::Exit { loop_id } => {
                if let Some(target) = self
                    .loops
                    .iter()
                    .rev()
                    .find(|l| l.loop_id == *loop_id)
                    .map(|l| l.break_bb)
                {
                    self.emit_unwind_blocks_until(*loop_id);
                    self.b.jmp(target);
                    self.terminated = true;
                }
            }
            HirStmtKind::Cycle { loop_id } => {
                if let Some(target) = self
                    .loops
                    .iter()
                    .rev()
                    .find(|l| l.loop_id == *loop_id)
                    .map(|l| l.continue_bb)
                {
                    self.emit_unwind_blocks_until(*loop_id);
                    self.b.jmp(target);
                    self.terminated = true;
                }
            }
            HirStmtKind::Goto(lbl) => {
                self.emit_unwind_blocks_for_label(*lbl);
                let tb = self.get_or_create_label_block(*lbl);
                self.b.jmp(tb);
                self.terminated = true;
            }
            HirStmtKind::ComputedGoto { labels, expr } => {
                let sp = self.save_alloca_stack();
                let idx = self.eval_scalar_i64(expr);
                self.restore_alloca_stack(sp);
                for (i, &lbl) in labels.iter().enumerate() {
                    let eq = self.b.binop_imm(BinOp::Eq, idx, (i + 1) as i64);
                    self.emit_branch_to_label(eq, lbl);
                }
                self.terminated = false;
            }
            HirStmtKind::AssignLabel { label, var } => {
                let ptr = self.eval_lvalue_ptr(var);
                let v = self.b.imm(i64::from(*label));
                let (_, sk, _, _, _) = load_store_for_scalar(var.ty.base);
                self.b.store(ptr, v, sk);
            }
            HirStmtKind::AssignedGoto { var, labels } => {
                let v = self.eval_scalar_i64(var);
                if labels.is_empty() {
                    let mut all_assigned = BTreeSet::new();
                    collect_assigned_labels(&self.proc.body, &mut all_assigned);
                    for lbl in all_assigned {
                        let eq = self.b.binop_imm(BinOp::Eq, v, i64::from(lbl));
                        self.emit_branch_to_label(eq, lbl);
                    }
                } else {
                    for &lbl in labels {
                        let eq = self.b.binop_imm(BinOp::Eq, v, i64::from(lbl));
                        self.emit_branch_to_label(eq, lbl);
                    }
                }
                self.terminated = false;
            }
            HirStmtKind::Stop {
                code,
                quiet,
                is_error,
            } => self.lower_stop(code.as_ref(), quiet.as_ref(), *is_error),
            HirStmtKind::Return { alt } => {
                let alt_v = alt.as_ref().map(|e| self.eval_scalar_i64(e));
                self.emit_proc_return(alt_v);
            }
            HirStmtKind::Call {
                callee,
                args,
                alt_returns,
                is_elemental,
            } => self.lower_call_stmt(callee, args, alt_returns, *is_elemental),
            HirStmtKind::IntrinsicSub { kind, args } => {
                let sp = self.save_alloca_stack();
                self.lower_intrinsic_sub(*kind, args);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Allocate {
                char_len,
                objects,
                stat,
                source,
                mold,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_allocate(
                    char_len.as_ref(),
                    objects,
                    stat.as_ref(),
                    source.as_ref(),
                    mold.as_ref(),
                );
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Deallocate { objects, stat } => {
                let sp = self.save_alloca_stack();
                self.lower_deallocate(objects, stat.as_ref());
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Nullify { objects } => self.lower_nullify(objects),
            HirStmtKind::Where {
                mask,
                then_body,
                else_wheres,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_where(mask, then_body, else_wheres);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Forall {
                headers,
                mask,
                body,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_forall(headers, mask.as_ref(), body);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Write {
                unit,
                fmt,
                cond,
                advance_no,
                rec,
                modes,
                items,
            } => {
                let (adv, rec) = (*advance_no, rec.as_ref());
                self.lower_write_stmt(unit, fmt, cond, adv, rec, modes, items);
            }
            HirStmtKind::Read {
                unit,
                fmt,
                cond,
                rec,
                modes,
                items,
            } => self.lower_read_stmt(unit, fmt, cond, rec.as_ref(), modes, items),
            HirStmtKind::Open {
                unit,
                file,
                status,
                form,
                access,
                action,
                position,
                recl,
                cond,
                newunit,
                modes,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_open_stmt(
                    unit,
                    file.as_ref(),
                    status.as_ref(),
                    form.as_ref(),
                    (access.as_ref(), recl.as_ref()),
                    action.as_ref(),
                    position.as_ref(),
                    (cond, newunit.as_ref()),
                    modes,
                );
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Close { unit, status, cond } => {
                let sp = self.save_alloca_stack();
                self.lower_close_stmt(unit, status.as_ref(), cond);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::FilePos { op, unit, cond } => {
                let sp = self.save_alloca_stack();
                self.lower_file_pos_stmt(*op, unit, cond);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Inquire {
                unit,
                file,
                exist,
                opened,
                size,
                cond,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_inquire_stmt(
                    unit.as_ref(),
                    file.as_ref(),
                    exist.as_ref(),
                    opened.as_ref(),
                    size.as_ref(),
                    cond,
                );
                self.restore_alloca_stack(sp);
            }
        }
    }

    fn lower_if(
        &mut self,
        cond: &HirExpr,
        then_body: &[HirStmt],
        else_ifs: &[(HirExpr, Vec<HirStmt>)],
        else_body: &[HirStmt],
        end_label: Option<u32>,
    ) {
        let merge_bb = match end_label {
            Some(lbl) => self.get_or_create_label_block(lbl),
            None => self.b.new_block(),
        };
        let sp0 = self.save_alloca_stack();
        let c0 = self.eval_cond_bool(cond);
        self.restore_alloca_stack(sp0);
        let then_bb = self.b.new_block();
        let mut next_bb = self.b.new_block();
        self.b.branch_nonzero(c0, then_bb, next_bb);

        self.b.switch_to(then_bb);
        self.terminated = false;
        self.lower_stmt_list(then_body);
        if !self.terminated {
            self.b.jmp(merge_bb);
        }

        for (ec, eb) in else_ifs {
            self.b.switch_to(next_bb);
            self.terminated = false;
            let spe = self.save_alloca_stack();
            let cv = self.eval_cond_bool(ec);
            self.restore_alloca_stack(spe);
            let arm_bb = self.b.new_block();
            next_bb = self.b.new_block();
            self.b.branch_nonzero(cv, arm_bb, next_bb);

            self.b.switch_to(arm_bb);
            self.terminated = false;
            self.lower_stmt_list(eb);
            if !self.terminated {
                self.b.jmp(merge_bb);
            }
        }

        self.b.switch_to(next_bb);
        self.terminated = false;
        self.lower_stmt_list(else_body);
        if !self.terminated {
            self.b.jmp(merge_bb);
        }

        self.b.switch_to(merge_bb);
        self.terminated = false;
    }

    fn lower_arithmetic_if(
        &mut self,
        cond: &HirExpr,
        neg_label: u32,
        zero_label: u32,
        pos_label: u32,
    ) {
        let sp = self.save_alloca_stack();
        let (lt, eq) = if cond.ty.base.is_real() {
            let v = self.eval_scalar_f64(cond);
            self.restore_alloca_stack(sp);
            let zi = self.b.imm(0.0f64.to_bits() as i64);
            let zf = self.b.fp_cast(FpCastKind::BitsFp, zi);
            (
                self.b.binop(BinOp::Flt, v, zf),
                self.b.binop(BinOp::Feq, v, zf),
            )
        } else {
            let v = self.eval_scalar_i64(cond);
            self.restore_alloca_stack(sp);
            (
                self.b.binop_imm(BinOp::Lt, v, 0),
                self.b.binop_imm(BinOp::Eq, v, 0),
            )
        };
        self.emit_branch_to_label(lt, neg_label);
        self.emit_branch_to_label(eq, zero_label);
        self.emit_unwind_blocks_for_label(pos_label);
        let pos_bb = self.get_or_create_label_block(pos_label);
        self.b.jmp(pos_bb);
        self.terminated = true;
    }

    fn lower_select_case(&mut self, expr: &HirExpr, cases: &[HirCaseArm], end_label: Option<u32>) {
        let merge_bb = match end_label {
            Some(lbl) => self.get_or_create_label_block(lbl),
            None => self.b.new_block(),
        };
        let sel_sp = self.save_alloca_stack();
        let scrut = self.eval_expr(expr);
        let mut default_arm: Option<&[HirStmt]> = None;

        for arm in cases {
            let Some(sels) = &arm.selectors else {
                default_arm = Some(&arm.body);
                continue;
            };
            let arm_bb = self.b.new_block();
            let next_chk = self.b.new_block();

            let mut hit_all: Option<ValueId> = None;
            for sel in sels {
                let m = self.eval_case_match(&scrut, expr.ty.base, sel);
                hit_all = Some(match hit_all {
                    Some(prev) => self.b.binop(BinOp::Or, prev, m),
                    None => m,
                });
            }
            let cond = hit_all.unwrap_or_else(|| self.b.imm(0));
            self.b.branch_nonzero(cond, arm_bb, next_chk);

            self.b.switch_to(arm_bb);
            self.terminated = false;
            self.restore_alloca_stack(sel_sp);
            self.lower_stmt_list(&arm.body);
            if !self.terminated {
                self.b.jmp(merge_bb);
            }

            self.b.switch_to(next_chk);
            self.terminated = false;
        }

        self.restore_alloca_stack(sel_sp);
        if let Some(def) = default_arm {
            self.lower_stmt_list(def);
        }
        if !self.terminated {
            self.b.jmp(merge_bb);
        }
        self.b.switch_to(merge_bb);
        self.terminated = false;
    }

    fn lower_block(
        &mut self,
        loop_id: u32,
        end_label: Option<u32>,
        scoped_allocs: &[LocalId],
        scoped_allocatables: &[LocalId],
        body: &[HirStmt],
    ) {
        let blk_sp = (!scoped_allocs.is_empty()).then(|| self.save_alloca_stack());
        let mut ordered_allocs = scoped_allocs.to_vec();
        topo_sort_locals_by_spec_deps(&self.proc.locals, &mut ordered_allocs);
        for lid in ordered_allocs {
            self.emit_dynamic_local_alloc(lid);
        }
        let exit_bb = match end_label {
            Some(lbl) => self.get_or_create_label_block(lbl),
            None => self.b.new_block(),
        };
        let mut block_labels = BTreeSet::new();
        collect_hir_labels(body, &mut block_labels);
        if let Some(lbl) = end_label {
            block_labels.insert(lbl);
        }
        self.loops.push(LoopBlocks {
            loop_id,
            continue_bb: exit_bb,
            break_bb: exit_bb,
            block_sp: blk_sp,
            block_allocatables: scoped_allocatables.to_vec(),
            block_labels,
        });
        self.lower_stmt_list(body);
        self.loops.pop();
        if !self.terminated {
            self.b.jmp(exit_bb);
        }
        self.b.switch_to(exit_bb);
        if !scoped_allocatables.is_empty() {
            self.emit_cleanup_allocatables(scoped_allocatables);
        }
        if let Some(sp) = blk_sp {
            self.restore_alloca_stack(sp);
        }
        self.terminated = false;
    }

    /// Close the connected units before the program ends through `exit`, in an error
    /// termination when `error`.
    pub(crate) fn emit_close_units(&mut self, error: bool) {
        let close_pc = super::runtime::ensure_io_close_units(self.m);
        let error = self.b.imm(i64::from(error));
        self.b.call(
            close_pc,
            alloc::vec![error],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
    }

    fn lower_stop(&mut self, code: Option<&HirExpr>, quiet: Option<&HirExpr>, is_error: bool) {
        let quiet = quiet.map(|q| self.eval_cond_bool(q));
        let exit_code = match code {
            None => self.b.imm(i64::from(is_error)),
            Some(e) if e.ty.base.is_integer() => self.eval_scalar_i64(e),
            Some(e) if e.ty.base.is_character() => {
                // Print STOP message to stdout before exiting.
                let RVal::Char { ptr, len } = self.eval_expr(e) else {
                    let c = self.b.imm(i64::from(is_error));
                    let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
                    self.b.call_c(exit_b, alloc::vec![c], FpMask::EMPTY, false);
                    self.b.unreachable();
                    self.terminated = true;
                    return;
                };
                let after_bb = quiet.map(|q| {
                    let (write_bb, after_bb) = (self.b.new_block(), self.b.new_block());
                    self.b.branch_nonzero(q, after_bb, write_bb);
                    self.b.switch_to(write_bb);
                    after_bb
                });
                let wb_pc = super::runtime::ensure_io_write_bytes(self.m);
                let u6 = self.b.imm(6);
                self.b.call(
                    wb_pc,
                    alloc::vec![u6, ptr, len],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let nl = self.m.intern_bytes(b"\n", false);
                let nlp = self.b.imm_data(nl);
                let one = self.b.imm(1);
                self.b.call(
                    wb_pc,
                    alloc::vec![u6, nlp, one],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                if let Some(after_bb) = after_bb {
                    self.b.jmp(after_bb);
                    self.b.switch_to(after_bb);
                }
                self.b.imm(i64::from(is_error))
            }
            _ => self.b.imm(i64::from(is_error)),
        };
        // The main program returns to the closing of a normal termination.
        if self.m.hir.main_proc == Some(self.proc.id) && !is_error {
            self.b.return_(exit_code);
            self.terminated = true;
            return;
        }
        self.emit_close_units(is_error);
        let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
        let c = self
            .b
            .c_call(exit_b, alloc::vec![exit_code], FpMask::EMPTY, false);
        let mut w = ArgWidths::default();
        w.set(0, 4);
        self.b.set_call_arg_widths(c.call, w);
        self.b.set_call_low_word_args(c.call, 1);
        self.b.unreachable();
        self.terminated = true;
    }

    fn lower_call_stmt(
        &mut self,
        callee: &HirCallee,
        args: &[HirCallArg],
        alt_returns: &[(i32, u32)],
        is_elemental: bool,
    ) {
        let sp = self.save_alloca_stack();
        let has_arr_arg = is_elemental
            && args
                .iter()
                .any(|a| matches!(a, HirCallArg::Expr { expr, .. } if expr.ty.is_array()));
        let rv = if has_arr_arg {
            self.eval_elemental_call(callee, args, &FType::scalar(BaseType::Void), false)
        } else {
            self.emit_call(
                callee,
                args,
                &FType::scalar(BaseType::Void),
                !alt_returns.is_empty(),
                false,
                false,
                true,
                false,
            )
        };
        self.restore_alloca_stack(sp);
        if !alt_returns.is_empty()
            && let RVal::Scalar(code) = rv
        {
            for &(idx, lbl) in alt_returns {
                let eq = self.b.binop_imm(BinOp::Eq, code, i64::from(idx));
                self.emit_branch_to_label(eq, lbl);
            }
        }
    }

    fn lower_nullify(&mut self, objects: &[HirExpr]) {
        let sp = self.save_alloca_stack();
        for obj in objects {
            let ptr = self.eval_slot_addr(obj);
            if obj.ty.is_array() {
                let dsz = desc_size_bytes(obj.ty.rank()) as i64;
                self.b.mzero(ptr, dsz, 8);
            } else if matches!(obj.ty.base, BaseType::Character(CharLen::Deferred)) {
                self.b.mzero(ptr, 16, 8);
            } else {
                let z = self.b.imm(0);
                self.b.store(ptr, z, StoreKind::I64);
            }
        }
        self.restore_alloca_stack(sp);
    }

    pub(super) fn eval_case_match(
        &mut self,
        scrut: &RVal,
        base: BaseType,
        sel: &HirCaseSelector,
    ) -> ValueId {
        if base.is_character() {
            let RVal::Char { ptr: sp, len: sl } = *scrut else {
                return self.b.imm(0);
            };
            let cmp_pc = ensure_str_cmp(self.m);
            match sel {
                HirCaseSelector::Single(e) => {
                    let RVal::Char { ptr: ep, len: el } = self.eval_expr(e) else {
                        return self.b.imm(0);
                    };
                    let c = self.b.call(
                        cmp_pc,
                        alloc::vec![sp, sl, ep, el],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    self.b.binop_imm(BinOp::Eq, c, 0)
                }
                HirCaseSelector::Range { lo, hi } => {
                    let ge_lo = if let Some(le) = lo {
                        let RVal::Char { ptr: lp, len: ll } = self.eval_expr(le) else {
                            return self.b.imm(0);
                        };
                        let c = self.b.call(
                            cmp_pc,
                            alloc::vec![sp, sl, lp, ll],
                            4,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        self.b.binop_imm(BinOp::Ge, c, 0)
                    } else {
                        self.b.imm(1)
                    };
                    let le_hi = if let Some(he) = hi {
                        let RVal::Char { ptr: hp, len: hl } = self.eval_expr(he) else {
                            return self.b.imm(0);
                        };
                        let c = self.b.call(
                            cmp_pc,
                            alloc::vec![sp, sl, hp, hl],
                            4,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        self.b.binop_imm(BinOp::Le, c, 0)
                    } else {
                        self.b.imm(1)
                    };
                    self.b.binop(BinOp::And, ge_lo, le_hi)
                }
            }
        } else {
            let RVal::Scalar(sv) = *scrut else {
                return self.b.imm(0);
            };
            let s64 = self.to_i64(sv, base);
            match sel {
                HirCaseSelector::Single(e) => {
                    let ev = self.eval_scalar_i64(e);
                    self.b.binop(BinOp::Eq, s64, ev)
                }
                HirCaseSelector::Range { lo, hi } => {
                    let ge_lo = match lo {
                        Some(le) => {
                            let lv = self.eval_scalar_i64(le);
                            self.b.binop(BinOp::Ge, s64, lv)
                        }
                        None => self.b.imm(1),
                    };
                    let le_hi = match hi {
                        Some(he) => {
                            let hv = self.eval_scalar_i64(he);
                            self.b.binop(BinOp::Le, s64, hv)
                        }
                        None => self.b.imm(1),
                    };
                    self.b.binop(BinOp::And, ge_lo, le_hi)
                }
            }
        }
    }

    pub(super) fn emit_do_loop_body(
        &mut self,
        loop_id: u32,
        body_bb: BlockId,
        step_bb: BlockId,
        exit_bb: BlockId,
        body: &[HirStmt],
    ) {
        self.b.switch_to(body_bb);
        self.terminated = false;
        self.loops.push(LoopBlocks {
            loop_id,
            continue_bb: step_bb,
            break_bb: exit_bb,
            block_sp: None,
            block_allocatables: Vec::new(),
            block_labels: BTreeSet::new(),
        });
        self.lower_stmt_list(body);
        self.loops.pop();
        if !self.terminated {
            self.b.jmp(step_bb);
        }
    }

    pub(super) fn lower_do_stmt(
        &mut self,
        loop_id: u32,
        end_label: Option<u32>,
        header: &HirDoHeader,
        body: &[HirStmt],
    ) {
        let head_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let step_bb = match end_label {
            Some(lbl) if !stmt_list_defines_label(body, lbl) => self.get_or_create_label_block(lbl),
            _ => self.b.new_block(),
        };
        let exit_bb = self.b.new_block();

        match header {
            HirDoHeader::Infinite => {
                self.b.jmp(head_bb);
                self.b.switch_to(head_bb);
                self.b.jmp(body_bb);
                self.emit_do_loop_body(loop_id, body_bb, step_bb, exit_bb, body);
                self.b.switch_to(step_bb);
                self.b.jmp(head_bb);
            }
            HirDoHeader::While(cond) => {
                self.b.jmp(head_bb);
                self.b.switch_to(head_bb);
                self.terminated = false;
                let sp = self.save_alloca_stack();
                let cv = self.eval_cond_bool(cond);
                self.restore_alloca_stack(sp);
                self.b.branch_nonzero(cv, body_bb, exit_bb);
                self.emit_do_loop_body(loop_id, body_bb, step_bb, exit_bb, body);
                self.b.switch_to(step_bb);
                self.b.jmp(head_bb);
            }
            HirDoHeader::Range {
                var,
                start,
                end,
                step,
            } => {
                let vbase = self.proc.locals[var.0 as usize].ty.base;
                if vbase.is_real() {
                    // Legacy F77 REAL DO loop.
                    let hsp = self.save_alloca_stack();
                    let s_f = self.eval_scalar_f64(start);
                    let e_f = self.eval_scalar_f64(end);
                    let st_f = step
                        .as_ref()
                        .map(|e| self.eval_scalar_f64(e))
                        .unwrap_or_else(|| {
                            let oi = self.b.imm(1.0f64.to_bits() as i64);
                            self.b.fp_cast(FpCastKind::BitsFp, oi)
                        });
                    self.restore_alloca_stack(hsp);
                    let step_slot = self.b.alloc_synthetic_local();
                    let trip_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(step_slot, st_f, StoreKind::F64);
                    let z_i = self.b.imm(0);
                    self.b.store_local(trip_slot, z_i, StoreKind::I64);
                    let z_f = self.f64_const(0.0);
                    let st_nz = self.b.binop(BinOp::Fne, st_f, z_f);
                    let calc_bb = self.b.new_block();
                    let init_bb = self.b.new_block();
                    self.b.branch_nonzero(st_nz, calc_bb, init_bb);
                    self.b.switch_to(calc_bb);
                    // trips = max(int((e - s + st) / st), 0)
                    let d1 = self.b.binop(BinOp::Fsub, e_f, s_f);
                    let d2 = self.b.binop(BinOp::Fadd, d1, st_f);
                    let q = self.b.binop(BinOp::Fdiv, d2, st_f);
                    let qi = self.b.fp_cast(FpCastKind::FpToInt, q);
                    self.b.store_local(trip_slot, qi, StoreKind::I64);
                    self.b.jmp(init_bb);
                    self.b.switch_to(init_bb);
                    let vptr = self.eval_local_scalar_value_ptr(*var);
                    let rv = if matches!(vbase, BaseType::Real(4)) {
                        RVal::Scalar(self.b.fp_narrow_to_f32(s_f))
                    } else {
                        RVal::Scalar(s_f)
                    };
                    self.store_rval_to_ptr(vptr, &rv, vbase, None);
                    self.b.jmp(head_bb);

                    self.b.switch_to(head_bb);
                    let t = self.b.load_local(trip_slot, LoadKind::I64);
                    let gt = self.b.binop_imm(BinOp::Gt, t, 0);
                    self.b.branch_nonzero(gt, body_bb, exit_bb);

                    self.emit_do_loop_body(loop_id, body_bb, step_bb, exit_bb, body);

                    self.b.switch_to(step_bb);
                    let vp2 = self.eval_local_scalar_value_ptr(*var);
                    let cur_rv = self.load_rval_from_ptr(vp2, vbase, None);
                    let RVal::Scalar(cs) = cur_rv else {
                        unreachable!()
                    };
                    let cf = self.to_f64(cs, vbase);
                    let stv = self.b.load_local(step_slot, LoadKind::F64);
                    let nf = self.b.binop(BinOp::Fadd, cf, stv);
                    let nrv = if matches!(vbase, BaseType::Real(4)) {
                        RVal::Scalar(self.b.fp_narrow_to_f32(nf))
                    } else {
                        RVal::Scalar(nf)
                    };
                    self.store_rval_to_ptr(vp2, &nrv, vbase, None);
                    let t2 = self.b.load_local(trip_slot, LoadKind::I64);
                    let nt = self.b.binop_imm(BinOp::Sub, t2, 1);
                    self.b.store_local(trip_slot, nt, StoreKind::I64);
                    self.b.jmp(head_bb);
                } else {
                    let hsp = self.save_alloca_stack();
                    let s_val = self.eval_scalar_i64(start);
                    let e_val = self.eval_scalar_i64(end);
                    let st_val = step
                        .as_ref()
                        .map(|e| self.eval_scalar_i64(e))
                        .unwrap_or_else(|| self.b.imm(1));
                    self.restore_alloca_stack(hsp);
                    let step_slot = self.b.alloc_synthetic_local();
                    let trip_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(step_slot, st_val, StoreKind::I64);
                    let trips = self.emit_trip_count_i64(s_val, e_val, st_val);
                    self.b.store_local(trip_slot, trips, StoreKind::I64);
                    self.store_local_i64(*var, s_val);
                    self.b.jmp(head_bb);

                    self.b.switch_to(head_bb);
                    let t = self.b.load_local(trip_slot, LoadKind::I64);
                    let nz = self.b.binop_imm(BinOp::Ne, t, 0);
                    self.b.branch_nonzero(nz, body_bb, exit_bb);

                    self.emit_do_loop_body(loop_id, body_bb, step_bb, exit_bb, body);

                    self.b.switch_to(step_bb);
                    let cur = self.load_local_i64(*var);
                    let st = self.b.load_local(step_slot, LoadKind::I64);
                    let next = self.b.binop(BinOp::Add, cur, st);
                    self.store_next_i64(*var, next);
                    let t2 = self.b.load_local(trip_slot, LoadKind::I64);
                    let nt = self.b.binop_imm(BinOp::Sub, t2, 1);
                    self.b.store_local(trip_slot, nt, StoreKind::I64);
                    self.b.jmp(head_bb);
                }
            }
        }

        self.b.switch_to(exit_bb);
        self.terminated = false;
    }

    pub(super) fn emit_cleanup_allocatables(&mut self, lids: &[LocalId]) {
        for &lid in lids {
            let loc = &self.proc.locals[lid.0 as usize];
            let ty = loc.ty.clone();
            let is_alloc = loc.is_allocatable;
            let is_ptr = loc.is_pointer;
            if is_alloc {
                let slot_p = self.eval_local_addr(lid);
                self.emit_dealloc_slot_and_free(slot_p, &ty, true);
            } else if !is_ptr
                && let BaseType::Derived(did) = ty.base
                && self.m.hir.types.derived_has_allocatable(did)
            {
                if ty.is_array() {
                    let ddesc = self.build_local_array_desc(lid);
                    let base = self.b.load(ddesc, LoadKind::I64);
                    let nonnull = self.b.binop_imm(BinOp::Ne, base, 0);
                    let cl_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(nonnull, cl_bb, done_bb);
                    self.b.switch_to(cl_bb);
                    self.emit_array_foreach(ddesc, ty.rank(), |this, elem_p| {
                        this.emit_dealloc_derived_components(elem_p, did, 0);
                    });
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                } else {
                    let ptr = self.eval_local_addr(lid);
                    self.emit_dealloc_derived_components(ptr, did, 0);
                }
            }
        }
    }

    pub(super) fn emit_unwind_blocks_until(&mut self, target_loop_id: u32) {
        let frames: Vec<LoopBlocks> = self.loops.iter().rev().cloned().collect();
        for lb in frames {
            if lb.loop_id == target_loop_id {
                break;
            }
            if !lb.block_allocatables.is_empty() {
                self.emit_cleanup_allocatables(&lb.block_allocatables);
            }
            if let Some(sp) = lb.block_sp {
                self.restore_alloca_stack(sp);
            }
        }
    }

    pub(crate) fn label_needs_block_unwind(&self, target_lbl: u32) -> bool {
        for lb in self.loops.iter().rev() {
            if lb.block_sp.is_some() || !lb.block_allocatables.is_empty() {
                if lb.block_labels.contains(&target_lbl) {
                    return false;
                }
                return true;
            }
        }
        false
    }

    pub(crate) fn emit_unwind_blocks_for_label(&mut self, target_lbl: u32) {
        let frames: Vec<LoopBlocks> = self.loops.iter().rev().cloned().collect();
        for lb in frames {
            if lb.block_sp.is_some() || !lb.block_allocatables.is_empty() {
                if lb.block_labels.contains(&target_lbl) {
                    break;
                }
                if !lb.block_allocatables.is_empty() {
                    self.emit_cleanup_allocatables(&lb.block_allocatables);
                }
                if let Some(sp) = lb.block_sp {
                    self.restore_alloca_stack(sp);
                }
            }
        }
    }

    /// Branch to `target_lbl` when `cond` is nonzero, unwinding any exited `BLOCK` scopes,
    /// and leave the builder positioned in the fallthrough block.
    pub(crate) fn emit_branch_to_label(&mut self, cond: ValueId, target_lbl: u32) {
        let next_bb = self.b.new_block();
        if self.label_needs_block_unwind(target_lbl) {
            let unw_bb = self.b.new_block();
            self.b.branch_nonzero(cond, unw_bb, next_bb);
            self.b.switch_to(unw_bb);
            self.emit_unwind_blocks_for_label(target_lbl);
            let tb = self.get_or_create_label_block(target_lbl);
            self.b.jmp(tb);
        } else {
            let tb = self.get_or_create_label_block(target_lbl);
            self.b.branch_nonzero(cond, tb, next_bb);
        }
        self.b.switch_to(next_bb);
    }

    pub(super) fn emit_cleanup_stack_allocatables(&mut self) {
        self.emit_unwind_blocks_until(u32::MAX);
        let to_free: Vec<LocalId> = self
            .proc
            .locals
            .iter()
            .filter(|loc| {
                matches!(loc.storage, LocalStorage::Stack)
                    && !loc.is_block_scoped
                    && !loc.is_pointer
                    && Some(loc.id) != self.proc.result_local
                    && (loc.is_allocatable
                        || matches!(
                            loc.ty.base,
                            BaseType::Derived(did)
                                if self.m.hir.types.derived_has_allocatable(did)
                        ))
            })
            .map(|loc| loc.id)
            .collect();
        self.emit_cleanup_allocatables(&to_free);
        let val_params_to_clean: Vec<(LocalId, DerivedId, bool, bool)> = self
            .proc
            .locals
            .iter()
            .filter_map(|loc| {
                if let LocalStorage::Param { param_index } = loc.storage
                    && self.proc.params[param_index].is_value
                    && !loc.is_allocatable
                    && !loc.is_pointer
                    && let BaseType::Derived(did) = loc.ty.base
                    && self.m.hir.types.derived_has_allocatable(did)
                {
                    Some((loc.id, did, loc.ty.uses_descriptor(), loc.ty.is_array()))
                } else {
                    None
                }
            })
            .collect();
        for (lid, did, uses_desc, is_arr) in val_params_to_clean {
            if let LocalRep::ByRefParam { ptr_slot, .. } = self.local_reps[lid.0 as usize] {
                let pval = self.b.load_local(ptr_slot, LoadKind::I64);
                let cl_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(pval, cl_bb, done_bb);
                self.b.switch_to(cl_bb);
                if uses_desc {
                    let rank = self.proc.locals[lid.0 as usize].ty.rank();
                    self.emit_array_foreach(pval, rank, |this, elem_p| {
                        this.emit_dealloc_derived_components(elem_p, did, 0);
                    });
                } else if is_arr {
                    let ddesc = self.build_local_array_desc(lid);
                    let rank = self.proc.locals[lid.0 as usize].ty.rank();
                    self.emit_array_foreach(ddesc, rank, |this, elem_p| {
                        this.emit_dealloc_derived_components(elem_p, did, 0);
                    });
                } else {
                    self.emit_dealloc_derived_components(pval, did, 0);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
        }
    }

    pub(crate) fn emit_proc_return(&mut self, alt_ret: Option<ValueId>) {
        match self.abi.ret.clone() {
            RetAbi::Void => {
                self.emit_cleanup_stack_allocatables();
                if self.m.hir.main_proc == Some(self.proc.id) {
                    let z = self.b.imm(0);
                    self.b.return_(z);
                } else {
                    self.b.return_none();
                }
            }
            RetAbi::AltReturnI32 => {
                self.emit_cleanup_stack_allocatables();
                let v = alt_ret.unwrap_or_else(|| self.b.imm(0));
                self.b.return_(v);
            }
            RetAbi::Scalar(bt) => {
                let val = if let Some(rl) = self.proc.result_local {
                    let loc = &self.proc.locals[rl.0 as usize];
                    match self.local_reps[rl.0 as usize] {
                        LocalRep::DirectScalar { slot, .. } => {
                            let (lk, _, _, is_f32, _) = load_store_for_scalar_on(bt, self.m.target);
                            let v = self.b.load_local(slot, lk);
                            if is_f32 { self.b.mark_f32(v) } else { v }
                        }
                        _ => {
                            let p = self.eval_local_addr(rl);
                            let (lk, _, _, is_f32, _) = load_store_for_scalar_on(bt, self.m.target);
                            if (self.proc.ret_is_pointer || self.proc.ret_is_allocatable)
                                && loc.ty.is_scalar()
                            {
                                self.b.load(p, LoadKind::I64)
                            } else {
                                let v = self.b.load(p, lk);
                                if is_f32 { self.b.mark_f32(v) } else { v }
                            }
                        }
                    }
                } else {
                    self.b.imm(0)
                };
                self.emit_cleanup_stack_allocatables();
                self.b.return_(val);
            }
            RetAbi::CStruct { .. } => {
                let src = self.proc.result_local.map(|rl| self.eval_local_addr(rl));
                let ret = match (src, self.ret_ptr_slot) {
                    (Some(src), Some(out_s)) => {
                        let dst = self.b.load_local(out_s, LoadKind::I64);
                        let base = self.proc.ret_type.base;
                        let sz = self.m.hir.types.base_size_of(base).max(1) as i64;
                        let al = self.m.hir.types.base_align_of(base).max(1) as u32;
                        self.b.mcpy(dst, src, sz, al);
                        dst
                    }
                    (Some(src), None) => src,
                    (None, _) => self.b.imm(0),
                };
                self.emit_cleanup_stack_allocatables();
                self.b.return_(ret);
            }
            RetAbi::ComplexRegs { .. } => {
                if let Some(rl) = self.proc.result_local {
                    let ret_addr = self.eval_local_addr(rl);
                    self.emit_cleanup_stack_allocatables();
                    self.b.return_(ret_addr);
                } else {
                    self.emit_cleanup_stack_allocatables();
                    self.b.return_none();
                }
            }
            RetAbi::ComplexOutPtr { kind } => {
                let mut ret_dst = None;
                if let (Some(rl), Some(out_s)) = (self.proc.result_local, self.ret_ptr_slot) {
                    let src = self.eval_local_addr(rl);
                    let dst = self.b.load_local(out_s, LoadKind::I64);
                    let sz = i64::from(kind) * 2;
                    self.b.mcpy(dst, src, sz, u32::from(kind));
                    ret_dst = Some(dst);
                }
                self.emit_cleanup_stack_allocatables();
                if matches!(self.m.target, Target::PeX64(_)) {
                    let rv = ret_dst
                        .or_else(|| {
                            self.ret_ptr_slot
                                .map(|s| self.b.load_local(s, LoadKind::I64))
                        })
                        .unwrap_or_else(|| self.b.imm(0));
                    self.b.return_(rv);
                } else {
                    self.b.return_none();
                }
            }
            RetAbi::CharHidden => {
                if let (Some(rl), Some(out_s), Some(len_s)) =
                    (self.proc.result_local, self.ret_ptr_slot, self.ret_len_slot)
                {
                    let already_in_dst = matches!(
                        self.local_reps[rl.0 as usize],
                        LocalRep::ByRefParam { ptr_slot, .. } if Some(ptr_slot) == self.ret_ptr_slot
                    );
                    if !already_in_dst {
                        let src = self.eval_local_addr(rl);
                        let slen = self.eval_local_char_len(rl);
                        let dst = self.b.load_local(out_s, LoadKind::I64);
                        let dlen = self.b.load_local(len_s, LoadKind::I64);
                        let cp_pc = ensure_str_copy(self.m);
                        self.b.call(
                            cp_pc,
                            alloc::vec![dst, dlen, src, slen],
                            4,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                    }
                }
                self.emit_cleanup_stack_allocatables();
                self.b.return_none();
            }
            RetAbi::HiddenPtr => {
                if let (Some(rl), Some(out_s)) = (self.proc.result_local, self.ret_ptr_slot) {
                    let dst = self.b.load_local(out_s, LoadKind::I64);
                    let loc = &self.proc.locals[rl.0 as usize];
                    let is_alloc = loc.is_allocatable;
                    let is_ap = is_alloc || loc.is_pointer;
                    if loc.ty.is_array()
                        && !is_ap
                        && !loc.ty.uses_descriptor()
                        && ret_uses_descriptor(&loc.ty)
                    {
                        let rank = loc.ty.rank();
                        let base = loc.ty.base;
                        let src_desc = self.build_local_array_desc(rl);
                        let (tdesc, _tbuf) = self.clone_array_to_temp(src_desc, rank, base);
                        if let BaseType::Derived(did) = base
                            && self.m.hir.types.derived_has_allocatable(did)
                        {
                            self.emit_array_foreach(src_desc, rank, |this, elem_p| {
                                this.emit_dealloc_derived_components(elem_p, did, 0);
                            });
                        }
                        let dsz = desc_size_bytes(rank) as i64;
                        self.b.mcpy(dst, tdesc, dsz, 8);
                    } else if loc.ty.is_scalar()
                        && matches!(loc.ty.base, BaseType::Character(CharLen::Dynamic))
                    {
                        let addr = self.eval_local_addr(rl);
                        let src = if is_ap {
                            self.b.load(addr, LoadKind::I64)
                        } else {
                            addr
                        };
                        let slen = self.eval_local_char_len(rl);
                        let out_p = if is_ap {
                            src
                        } else {
                            let alloc_sz = self.b.binop_imm(BinOp::Add, slen, 1);
                            let mem = self.emit_malloc(alloc_sz);
                            let cp_pc = ensure_str_copy(self.m);
                            self.b.call(
                                cp_pc,
                                alloc::vec![mem, slen, src, slen],
                                4,
                                false,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                            mem
                        };
                        self.b.store(dst, out_p, StoreKind::I64);
                        let lp = self.b.binop_imm(BinOp::Add, dst, 8);
                        self.b.store(lp, slen, StoreKind::I64);
                    } else {
                        let src = self.eval_local_addr(rl);
                        let is_def_char = loc.ty.is_scalar()
                            && matches!(loc.ty.base, BaseType::Character(CharLen::Deferred));
                        let sz = if is_def_char {
                            16
                        } else {
                            self.m
                                .hir
                                .types
                                .storage_size_of(&loc.ty, is_ap || loc.ty.uses_descriptor())
                                .max(1) as i64
                        };
                        let al = if is_def_char {
                            8
                        } else {
                            self.m
                                .hir
                                .types
                                .storage_align_of(&loc.ty, is_ap || loc.ty.uses_descriptor())
                                .max(1) as u32
                        };
                        self.b.mcpy(dst, src, sz, al);
                    }
                }
                self.emit_cleanup_stack_allocatables();
                self.b.return_none();
            }
        }
        self.terminated = true;
    }

    pub(super) fn cmp_select_i64(&mut self, op: BinOp, a: ValueId, b: ValueId) -> ValueId {
        let s = self.b.alloc_synthetic_local();
        self.b.store_local(s, a, StoreKind::I64);
        let cond = self.b.binop(op, a, b);
        let fix = self.b.new_block();
        let go = self.b.new_block();
        self.b.branch_nonzero(cond, fix, go);
        self.b.switch_to(fix);
        self.b.store_local(s, b, StoreKind::I64);
        self.b.jmp(go);
        self.b.switch_to(go);
        self.b.load_local(s, LoadKind::I64)
    }

    /// Clamp a signed 64-bit value up to at least `min_val`.
    pub(crate) fn clamp_min_i64(&mut self, val: ValueId, min_val: i64) -> ValueId {
        let mv = self.b.imm(min_val);
        self.max_i64(val, mv)
    }

    /// Clamp a signed 64-bit value down to at most `max_val`.
    pub(crate) fn clamp_max_i64(&mut self, val: ValueId, max_val: i64) -> ValueId {
        let mv = self.b.imm(max_val);
        self.min_i64(val, mv)
    }

    /// Return the minimum of two signed 64-bit values.
    pub(crate) fn min_i64(&mut self, a: ValueId, b: ValueId) -> ValueId {
        self.cmp_select_i64(BinOp::Gt, a, b)
    }

    pub(crate) fn max_i64(&mut self, a: ValueId, b: ValueId) -> ValueId {
        self.cmp_select_i64(BinOp::Lt, a, b)
    }

    /// Return a 64-bit mask with the low `len` bits set (`0` if `len <= 0`, `-1` if `len >= 64`).
    pub(crate) fn emit_bitmask(&mut self, len: ValueId) -> ValueId {
        let res_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_s, z, StoreKind::I64);
        let pos = self.b.binop_imm(BinOp::Gt, len, 0);
        let chk64 = self.b.new_block();
        let all_bb = self.b.new_block();
        let sh_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(pos, chk64, done_bb);

        self.b.switch_to(chk64);
        let ge64 = self.b.binop_imm(BinOp::Ge, len, 64);
        self.b.branch_nonzero(ge64, all_bb, sh_bb);

        self.b.switch_to(all_bb);
        let all1 = self.b.imm(-1);
        self.b.store_local(res_s, all1, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(sh_bb);
        let one = self.b.imm(1);
        let sh = self.b.binop(BinOp::Shl, one, len);
        let mask = self.b.binop_imm(BinOp::Sub, sh, 1);
        self.b.store_local(res_s, mask, StoreKind::I64);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        self.b.load_local(res_s, LoadKind::I64)
    }

    /// Execute a shift `op(val, sh)` when `0 <= sh < bits`, otherwise yield `fill`.
    pub(crate) fn emit_guarded_shift(
        &mut self,
        op: BinOp,
        val: ValueId,
        sh: ValueId,
        bits: i64,
        fill: ValueId,
    ) -> ValueId {
        let res_s = self.b.alloc_synthetic_local();
        self.b.store_local(res_s, fill, StoreKind::I64);
        let ok = self.b.binop_imm(BinOp::Ult, sh, bits);
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(ok, do_bb, done_bb);
        self.b.switch_to(do_bb);
        let v = self.b.binop(op, val, sh);
        self.b.store_local(res_s, v, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(res_s, LoadKind::I64)
    }

    pub(crate) fn emit_malloc(&mut self, nbytes: ValueId) -> ValueId {
        let malloc_b = self
            .m
            .ensure_libc_fn("malloc", &[self.m.size_tag()], VOID_PTR, false);
        let req = self.clamp_min_i64(nbytes, 1);
        self.b
            .call_c(malloc_b, alloc::vec![req], FpMask::EMPTY, false)
    }

    pub(crate) fn emit_calloc(&mut self, nbytes: ValueId) -> ValueId {
        let calloc_b = self.m.ensure_libc_fn(
            "calloc",
            &[self.m.size_tag(), self.m.size_tag()],
            VOID_PTR,
            false,
        );
        let one = self.b.imm(1);
        let req = self.clamp_min_i64(nbytes, 1);
        self.b
            .call_c(calloc_b, alloc::vec![one, req], FpMask::EMPTY, false)
    }

    pub(crate) fn emit_free(&mut self, ptr: ValueId) {
        let free_b = self.m.ensure_libc_fn("free", &[VOID_PTR], 0, false);
        self.b
            .call_c(free_b, alloc::vec![ptr], FpMask::EMPTY, false);
    }

    pub(crate) fn emit_guarded_memcpy(&mut self, dst: ValueId, src: ValueId, n: ValueId) {
        let pos = self.b.binop_imm(BinOp::Gt, n, 0);
        let cp = self.b.new_block();
        let ok = self.b.new_block();
        self.b.branch_nonzero(pos, cp, ok);
        self.b.switch_to(cp);
        let memcpy_b = self.m.ensure_libc_fn(
            "memcpy",
            &[VOID_PTR, VOID_PTR, self.m.size_tag()],
            VOID_PTR,
            false,
        );
        self.b
            .call_c(memcpy_b, alloc::vec![dst, src, n], FpMask::EMPTY, false);
        self.b.jmp(ok);
        self.b.switch_to(ok);
    }

    pub(crate) fn emit_guarded_memset(&mut self, dst: ValueId, byte: i64, n: ValueId) {
        let pos = self.b.binop_imm(BinOp::Gt, n, 0);
        let ms = self.b.new_block();
        let ok = self.b.new_block();
        self.b.branch_nonzero(pos, ms, ok);
        self.b.switch_to(ms);
        let memset_b = self.m.ensure_libc_fn(
            "memset",
            &[VOID_PTR, Ty::Int as i64, self.m.size_tag()],
            VOID_PTR,
            false,
        );
        let bv = self.b.imm(byte);
        self.b
            .call_c(memset_b, alloc::vec![dst, bv, n], FpMask::EMPTY, false);
        self.b.jmp(ok);
        self.b.switch_to(ok);
    }
}

fn collect_assigned_labels(stmts: &[HirStmt], out: &mut BTreeSet<u32>) {
    for st in stmts {
        match &st.kind {
            HirStmtKind::AssignLabel { label, .. } => {
                out.insert(*label);
            }
            HirStmtKind::If {
                then_body,
                else_ifs,
                else_body,
                ..
            } => {
                collect_assigned_labels(then_body, out);
                for (_, eb) in else_ifs {
                    collect_assigned_labels(eb, out);
                }
                collect_assigned_labels(else_body, out);
            }
            HirStmtKind::SelectCase { cases, .. } => {
                for c in cases {
                    collect_assigned_labels(&c.body, out);
                }
            }
            HirStmtKind::Do { body, .. }
            | HirStmtKind::Block { body, .. }
            | HirStmtKind::Forall { body, .. } => collect_assigned_labels(body, out),
            HirStmtKind::Where {
                then_body,
                else_wheres,
                ..
            } => {
                collect_assigned_labels(then_body, out);
                for (_, ew) in else_wheres {
                    collect_assigned_labels(ew, out);
                }
            }
            _ => {}
        }
    }
}

fn collect_hir_labels(stmts: &[HirStmt], out: &mut BTreeSet<u32>) {
    for s in stmts {
        if let Some(lbl) = s.label {
            out.insert(lbl);
        }
        match &s.kind {
            HirStmtKind::If {
                then_body,
                else_ifs,
                else_body,
                end_label,
                ..
            } => {
                if let Some(lbl) = *end_label {
                    out.insert(lbl);
                }
                collect_hir_labels(then_body, out);
                for (_, b) in else_ifs {
                    collect_hir_labels(b, out);
                }
                collect_hir_labels(else_body, out);
            }
            HirStmtKind::SelectCase {
                cases, end_label, ..
            } => {
                if let Some(lbl) = *end_label {
                    out.insert(lbl);
                }
                for c in cases {
                    collect_hir_labels(&c.body, out);
                }
            }
            HirStmtKind::Do {
                body, end_label, ..
            }
            | HirStmtKind::Block {
                body, end_label, ..
            } => {
                if let Some(lbl) = *end_label {
                    out.insert(lbl);
                }
                collect_hir_labels(body, out);
            }
            HirStmtKind::Where {
                then_body,
                else_wheres,
                ..
            } => {
                collect_hir_labels(then_body, out);
                for (_, b) in else_wheres {
                    collect_hir_labels(b, out);
                }
            }
            HirStmtKind::Forall { body, .. } => collect_hir_labels(body, out),
            _ => {}
        }
    }
}

fn stmt_list_defines_label(stmts: &[HirStmt], lbl: u32) -> bool {
    let mut labels = BTreeSet::new();
    collect_hir_labels(stmts, &mut labels);
    labels.contains(&lbl)
}
