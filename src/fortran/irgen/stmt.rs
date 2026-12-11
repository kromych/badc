//! Per-procedure SSA IR lowering: frame layout, control flow, DO loops,
//! array assignments, `WHERE`, `FORALL`, `ALLOCATE`/`DEALLOCATE`, and `CONTAINS`.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::Target;
use crate::c5::codegen::CallConv;
use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::ir::{
    ArgWidths, BinOp, BlockId, FpCastKind, FpMask, InstSrc, LoadKind, StoreKind, ValueId,
};
use crate::c5::op::Intrinsic;
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::sema::default_const_for_type;
use crate::fortran::types::*;

use super::expr::{RVal, VecSubMatch, is_null_intrinsic_expr};
use super::runtime::{
    ensure_date_and_time, ensure_len_trim, ensure_rand_f64, ensure_str_cmp, ensure_str_copy,
};
use super::{
    ModuleIrGen, ProcAbi, RetAbi, configure_builder_ret_abi, load_store_for_scalar,
    ret_uses_descriptor, unpack_abi_params,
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
    /// Host-associated variable in enclosing `CONTAINS` procedure.
    HostCaptured { capture_idx: usize },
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

fn collect_hir_expr_local_refs(expr: &HirExpr, out: &mut Vec<LocalId>) {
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

/// Lower one defined [`HirProc`] into a [`FunctionSsa`] and push it to `m.ssa_funcs`.
pub(crate) fn lower_proc<'a>(m: &mut ModuleIrGen<'a>, pid: ProcId) {
    let proc: &'a HirProc = &m.hir.procs[pid.0 as usize];
    let ent_pc = m.proc_pcs[&pid];
    let abi = m.proc_abis[&pid].clone();

    let mut b = SsaBuilder::new(ent_pc, abi.slots.len(), false);
    b.set_name(proc.link_name.clone());
    b.set_param_widths(abi.widths);
    for (i, s) in abi.slots.iter().enumerate() {
        if s.is_fp {
            b.mark_param_fp(i);
        }
    }
    let _ = configure_builder_ret_abi(&mut b, &abi.ret, m.target, m.hir.main_proc == Some(pid));

    // Reserve an alloca frame slot for automatic arrays, VLAs, and dynamic strings.
    let alloca_slot = b.alloc_synthetic_local();
    let _alloca = b.alloca_init(alloca_slot);

    // Unpack incoming ABI parameters in block 0.
    let incoming = unpack_abi_params(&mut b, &abi.slots, &abi.fp_mask, abi.widths, m.target);

    let ret_ptr_slot = match &abi.ret {
        RetAbi::CharHidden | RetAbi::ComplexOutPtr { .. } | RetAbi::HiddenPtr => {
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
                        let (lk, sk, is_fp, is_f32, _) = load_store_for_scalar(p.ty.base);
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
                        if (p.ty.uses_descriptor() && !p.is_pointer && !p.is_allocatable)
                            || p.is_value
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
                local_reps.push(LocalRep::HostCaptured {
                    capture_idx: *host_capture_idx,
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

    fn latch_local_dim_slots(&mut self, lid: LocalId) {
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

    fn emit_param_prologue_setup(&mut self, lid: LocalId) {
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
            let skip_bb = if p.is_optional {
                let latch_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(in_ptr, latch_bb, done_bb);
                self.b.switch_to(latch_bb);
                Some(done_bb)
            } else {
                None
            };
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

    pub(crate) fn emit_dynamic_local_alloc(&mut self, lid: LocalId) {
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

    pub(crate) fn load_host_captured_second_word(&mut self, capture_idx: usize) -> ValueId {
        let sl = self.b.load_local(
            self.static_link_slot.expect("internal proc static link"),
            LoadKind::I64,
        );
        let p = self
            .b
            .binop_imm(BinOp::Add, sl, (capture_idx * 16 + 8) as i64);
        self.b.load(p, LoadKind::I64)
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
            LocalRep::ByRefParam { ptr_slot, .. } => self.b.load_local(ptr_slot, LoadKind::I64),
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
            LocalRep::HostCaptured { capture_idx } => {
                let sl = self.b.load_local(
                    self.static_link_slot.expect("internal proc static link"),
                    LoadKind::I64,
                );
                let p = self.b.binop_imm(BinOp::Add, sl, (capture_idx * 16) as i64);
                self.b.load(p, LoadKind::I64)
            }
        }
    }

    fn eval_common_addr(&mut self, block: CommonId, offset: u64) -> ValueId {
        let idx = block.0 as usize;
        let is_internal_eqv = self.m.hir.commons[idx].link_name.starts_with("__eqv_");
        let base = if self.m.weak_refs_by_name && !is_internal_eqv {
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
            LocalRep::HostCaptured { capture_idx } => {
                let w = self.load_host_captured_second_word(capture_idx);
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
                self.b.store_local(slot, val, sk);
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
        if span.start == 0 && span.end == 0 {
            return;
        }
        let file = self.proc.source_file;
        if let Some((_, map)) = self.m.debug_sources.get(file as usize) {
            let lc = map.line_col(span.start);
            if lc.line > 0 {
                self.b.set_src(InstSrc {
                    line: lc.line,
                    file,
                    offset: span.start,
                });
            }
        }
    }

    fn lower_stmt(&mut self, stmt: &HirStmt) {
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
            } => {
                let merge_bb = match end_label {
                    Some(lbl) => self.get_or_create_label_block(*lbl),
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
            HirStmtKind::ArithmeticIf {
                cond,
                neg_label,
                zero_label,
                pos_label,
            } => {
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
                self.emit_branch_to_label(lt, *neg_label);
                self.emit_branch_to_label(eq, *zero_label);
                self.emit_unwind_blocks_for_label(*pos_label);
                let pos_bb = self.get_or_create_label_block(*pos_label);
                self.b.jmp(pos_bb);
                self.terminated = true;
            }
            HirStmtKind::SelectCase {
                expr,
                cases,
                end_label,
            } => {
                let merge_bb = match end_label {
                    Some(lbl) => self.get_or_create_label_block(*lbl),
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
            } => {
                let blk_sp = (!scoped_allocs.is_empty()).then(|| self.save_alloca_stack());
                let mut ordered_allocs = scoped_allocs.clone();
                topo_sort_locals_by_spec_deps(&self.proc.locals, &mut ordered_allocs);
                for lid in ordered_allocs {
                    self.emit_dynamic_local_alloc(lid);
                }
                let exit_bb = match end_label {
                    Some(lbl) => self.get_or_create_label_block(*lbl),
                    None => self.b.new_block(),
                };
                let mut block_labels = BTreeSet::new();
                collect_hir_labels(body, &mut block_labels);
                if let Some(lbl) = *end_label {
                    block_labels.insert(lbl);
                }
                self.loops.push(LoopBlocks {
                    loop_id: *loop_id,
                    continue_bb: exit_bb,
                    break_bb: exit_bb,
                    block_sp: blk_sp,
                    block_allocatables: scoped_allocatables.clone(),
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
            HirStmtKind::Stop { code, is_error } => {
                let exit_code = match code {
                    None => self.b.imm(i64::from(*is_error)),
                    Some(e) if e.ty.base.is_integer() => self.eval_scalar_i64(e),
                    Some(e) if e.ty.base.is_character() => {
                        // Print STOP message to stdout before exiting.
                        let RVal::Char { ptr, len } = self.eval_expr(e) else {
                            let c = self.b.imm(i64::from(*is_error));
                            let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
                            self.b
                                .call_ext(exit_b, alloc::vec![c], FpMask::EMPTY, false);
                            self.b.unreachable();
                            self.terminated = true;
                            return;
                        };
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
                        self.b.imm(i64::from(*is_error))
                    }
                    _ => self.b.imm(i64::from(*is_error)),
                };
                let fflush_b =
                    self.m
                        .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let null_p = self.b.imm(0);
                self.b
                    .call_ext(fflush_b, alloc::vec![null_p], FpMask::EMPTY, false);
                if self.m.hir.main_proc == Some(self.proc.id) {
                    self.b.return_(exit_code);
                    self.terminated = true;
                    return;
                }
                let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
                let call = self
                    .b
                    .call_ext(exit_b, alloc::vec![exit_code], FpMask::EMPTY, false);
                let mut w = ArgWidths::default();
                w.set(0, 4);
                self.b.set_call_arg_widths(call, w);
                self.b.set_call_low_word_args(call, 1);
                self.b.unreachable();
                self.terminated = true;
            }
            HirStmtKind::Return { alt } => {
                let alt_v = alt.as_ref().map(|e| self.eval_scalar_i64(e));
                self.emit_proc_return(alt_v);
            }
            HirStmtKind::Call {
                callee,
                args,
                alt_returns,
                is_elemental,
            } => {
                let sp = self.save_alloca_stack();
                let has_arr_arg = *is_elemental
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
            HirStmtKind::Nullify { objects } => {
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
                iostat,
                advance_no,
                rec,
                items,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_write_stmt(unit, fmt, iostat.as_ref(), *advance_no, rec.as_ref(), items);
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Read {
                unit,
                fmt,
                iostat,
                end_label,
                err_label,
                rec,
                items,
            } => self.lower_read_stmt(
                unit,
                fmt,
                iostat.as_ref(),
                *end_label,
                *err_label,
                rec.as_ref(),
                items,
            ),
            HirStmtKind::Open {
                unit,
                file,
                status,
                form,
                action,
                position,
                iostat,
                newunit,
                ..
            } => {
                let sp = self.save_alloca_stack();
                self.lower_open_stmt(
                    unit,
                    file.as_ref(),
                    status.as_ref(),
                    form.as_ref(),
                    action.as_ref(),
                    position.as_ref(),
                    iostat.as_ref(),
                    newunit.as_ref(),
                );
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Close {
                unit,
                status,
                iostat,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_close_stmt(unit, status.as_ref(), iostat.as_ref());
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::FilePos { op, unit, iostat } => {
                let sp = self.save_alloca_stack();
                self.lower_file_pos_stmt(*op, unit, iostat.as_ref());
                self.restore_alloca_stack(sp);
            }
            HirStmtKind::Inquire {
                unit,
                file,
                exist,
                opened,
                size,
                iostat,
            } => {
                let sp = self.save_alloca_stack();
                self.lower_inquire_stmt(
                    unit.as_ref(),
                    file.as_ref(),
                    exist.as_ref(),
                    opened.as_ref(),
                    size.as_ref(),
                    iostat.as_ref(),
                );
                self.restore_alloca_stack(sp);
            }
        }
    }

    fn eval_case_match(&mut self, scrut: &RVal, base: BaseType, sel: &HirCaseSelector) -> ValueId {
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

    fn emit_do_loop_body(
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

    fn lower_do_stmt(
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
                    self.store_local_i64(*var, next);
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

    pub(crate) fn is_expr_allocatable(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Local(lid) => self.proc.locals[lid.0 as usize].is_allocatable,
            HirExprKind::Global(gid) => self.m.hir.globals[gid.0 as usize].is_allocatable,
            HirExprKind::Field {
                derived_id,
                field_idx,
                ..
            } => self.m.hir.types.get_derived(*derived_id).fields[*field_idx].is_allocatable,
            _ => false,
        }
    }

    /// Reallocate an allocated `CHARACTER(LEN=:), ALLOCATABLE` array descriptor slot (`lhs_desc`)
    /// to `new_len` bytes per element (preserving existing lower bounds and extents) when its
    /// element size differs, then broadcast `(src_ptr, new_len)` to all elements.
    fn emit_realloc_deferred_char_array_broadcast(
        &mut self,
        lhs_desc: ValueId,
        rank: usize,
        lbase: BaseType,
        src_ptr: ValueId,
        new_len: ValueId,
    ) {
        let old_base = self.b.load(lhs_desc, LoadKind::I64);
        let allocated_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(old_base, allocated_bb, done_bb);

        self.b.switch_to(allocated_bb);
        let old_esz = self.load_desc_elem_size(lhs_desc);
        let diff = self.b.binop(BinOp::Ne, old_esz, new_len);
        let realloc_bb = self.b.new_block();
        let fill_bb = self.b.new_block();
        self.b.branch_nonzero(diff, realloc_bb, fill_bb);

        self.b.switch_to(realloc_bb);
        let mut bounds = Vec::with_capacity(rank);
        let mut total = self.b.imm(1);
        for d in 0..rank {
            let lo = self.desc_load_i64(lhs_desc, desc_dim_lower_off(d));
            let ex = self.desc_load_i64(lhs_desc, desc_dim_extent_off(d));
            total = self.b.binop(BinOp::Mul, total, ex);
            bounds.push((lo, ex));
        }
        let nbytes = self.b.binop(BinOp::Mul, total, new_len);
        let alloc_bytes = self.clamp_min_i64(nbytes, 1);
        let new_buf = self.emit_malloc(alloc_bytes);
        let new_desc = self.alloc_contiguous_desc(new_buf, new_len, &bounds);
        self.emit_free(old_base);
        let dsz = desc_size_bytes(rank) as i64;
        self.b.mcpy(lhs_desc, new_desc, dsz, 8);
        self.b.jmp(fill_bb);

        self.b.switch_to(fill_bb);
        let rv = RVal::Char {
            ptr: src_ptr,
            len: new_len,
        };
        self.emit_array_foreach(lhs_desc, rank, |this, lptr| {
            this.store_rval_to_ptr(lptr, &rv, lbase, Some(new_len));
        });
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
    }

    fn lower_assign(&mut self, lhs: &HirExpr, rhs: &HirExpr) {
        // Whole-array or array-section assignment (including scalar broadcast `A = 0.0`!).
        if lhs.ty.is_array() {
            // Check F2003 auto-reallocation when LHS is an ALLOCATABLE array (local, global, or field).
            if self.is_expr_allocatable(lhs) && rhs.ty.is_array() {
                self.maybe_auto_alloc_lhs(lhs, rhs);
                return;
            }
            if self.is_expr_allocatable(lhs)
                && rhs.ty.is_scalar()
                && matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
            {
                let rval_raw = self.eval_expr(rhs);
                let (rval, rval_clean) = self.snapshot_scalar_rval(rval_raw);
                if let RVal::Char { ptr, len } = rval {
                    let new_len = self.clamp_min_i64(len, 0);
                    let lhs_desc = self.eval_slot_addr(lhs);
                    self.emit_realloc_deferred_char_array_broadcast(
                        lhs_desc,
                        lhs.ty.rank(),
                        lhs.ty.base,
                        ptr,
                        new_len,
                    );
                }
                self.cleanup_scalar_snap(rval_clean);
                return;
            }
            // Vector-subscripted LHS (`A(idx) = rhs`): scatter directly into `base` storage.
            if let Some(vm) = self.find_vector_subscript(lhs) {
                self.lower_vector_lhs_assign(&vm, lhs.ty.base, rhs);
                return;
            }
            let RVal::Array {
                desc_ptr: lhs_desc,
                owned_buf: lhs_own,
            } = self.eval_expr(lhs)
            else {
                return;
            };
            let rank = lhs.ty.rank();
            let lbase = lhs.ty.base;
            if rhs.ty.is_scalar() {
                let rval_raw = self.eval_expr(rhs);
                let rval_raw = self.coerce_rval_base(rval_raw, rhs.ty.base, lbase);
                let (rval, rval_clean) = self.snapshot_scalar_rval(rval_raw);
                let l_esz = self.load_desc_elem_size(lhs_desc);
                self.emit_array_foreach(lhs_desc, rank, |this, lptr| {
                    this.store_rval_to_ptr(lptr, &rval, lbase, Some(l_esz));
                });
                self.cleanup_scalar_snap(rval_clean);
            } else {
                // Evaluate RHS into a descriptor (temporaries are already in fresh buffers;
                // if RHS might alias LHS, copy through a temporary buffer first!).
                let RVal::Array {
                    desc_ptr: rhs_desc,
                    owned_buf: rhs_own,
                } = self.eval_expr(rhs)
                else {
                    if let Some(ob) = lhs_own {
                        self.emit_free_array_temp(lhs_desc, ob, &lhs.ty);
                    }
                    return;
                };
                let rbase = rhs.ty.base;
                let l_esz = self.load_desc_elem_size(lhs_desc);
                let r_esz = self.load_desc_elem_size(rhs_desc);
                // Safe copy: if RHS was not a freshly allocated temp, copy into temp buffer first
                // so overlapping slice assignments like `A(2:N) = A(1:N-1)` always preserve Fortran semantics!
                let (src_desc, temp_buf) = if rhs_own.is_none() {
                    let (td, tb) = self.clone_array_to_temp(rhs_desc, rank, rbase);
                    (td, Some(tb))
                } else {
                    (rhs_desc, None)
                };
                self.emit_array_zip2(lhs_desc, src_desc, rank, |this, lptr, rptr| {
                    let rv = this.load_rval_from_ptr(rptr, rbase, Some(r_esz));
                    let rv = this.coerce_rval_base(rv, rbase, lbase);
                    this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                });
                if let Some(tb) = temp_buf {
                    self.emit_free_array_temp(src_desc, tb, &rhs.ty);
                }
                if let Some(ob) = rhs_own {
                    self.emit_free_array_temp(rhs_desc, ob, &rhs.ty);
                }
            }
            if let Some(ob) = lhs_own {
                self.emit_free_array_temp(lhs_desc, ob, &lhs.ty);
            }
            return;
        }

        // Scalar assignment.
        let rval = self.eval_expr(rhs);
        let rval = self.coerce_rval_base(rval, rhs.ty.base, lhs.ty.base);

        // Fast path for direct stack scalar locals.
        if let HirExprKind::Local(lid) = &lhs.kind
            && let LocalRep::DirectScalar { slot, base } | LocalRep::ByValParam { slot, base, .. } =
                self.local_reps[lid.0 as usize]
            && let RVal::Scalar(v) = rval
        {
            let (_, sk, _, _, _) = load_store_for_scalar(base);
            self.b.store_local(slot, v, sk);
            return;
        }

        if lhs.ty.base.is_character() {
            // Handle deferred-length `CHARACTER(LEN=:), ALLOCATABLE` assignment safely
            // (allocate and copy before freeing old buffer so `s = trim(s)` / `s = s(2:4)` never UAFs).
            if matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
                && self.is_expr_allocatable(lhs)
                && let RVal::Char { ptr: sp, len: sl } = rval
            {
                let dslot_ptr = self.eval_slot_addr(lhs);
                let old_p = self.b.load(dslot_ptr, LoadKind::I64);
                let len_p = self.b.binop_imm(BinOp::Add, dslot_ptr, 8);
                let old_len = self.b.load(len_p, LoadKind::I64);
                let sl_c = self.clamp_min_i64(sl, 0);
                let has_old = self.b.binop_imm(BinOp::Ne, old_p, 0);
                let eq_len = self.b.binop(BinOp::Eq, old_len, sl_c);
                let reuse = self.b.binop(BinOp::And, has_old, eq_len);
                let reuse_bb = self.b.new_block();
                let realloc_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                let cp_pc = ensure_str_copy(self.m);
                self.b.branch_nonzero(reuse, reuse_bb, realloc_bb);
                self.b.switch_to(reuse_bb);
                self.b.call(
                    cp_pc,
                    alloc::vec![old_p, sl_c, sp, sl_c],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.b.jmp(done_bb);
                self.b.switch_to(realloc_bb);
                let sz = self.b.binop_imm(BinOp::Add, sl_c, 1);
                let new_p = self.emit_malloc(sz);
                self.b.call(
                    cp_pc,
                    alloc::vec![new_p, sl_c, sp, sl_c],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.emit_free(old_p);
                self.b.store(dslot_ptr, new_p, StoreKind::I64);
                self.b.store(len_p, sl_c, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                return;
            }
            if self.is_expr_allocatable(lhs) {
                let dl = match lhs.ty.base {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => match &lhs.kind {
                        HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                        _ => self.b.imm(1),
                    },
                };
                let alloc_sz = self.clamp_min_i64(dl, 1);
                let dp = self.ensure_scalar_alloc_ptr(lhs, alloc_sz);
                self.store_rval_to_ptr(dp, &rval, lhs.ty.base, Some(dl));
                return;
            }
            let RVal::Char { ptr: dp, len: dl } = self.eval_expr(lhs) else {
                return;
            };
            self.store_rval_to_ptr(dp, &rval, lhs.ty.base, Some(dl));
            return;
        }

        // F2003 auto-allocation on assignment to an unallocated scalar ALLOCATABLE.
        if self.is_expr_allocatable(lhs) && lhs.ty.base != BaseType::Procedure {
            let sz = self
                .b
                .imm(self.m.hir.types.base_size_of(lhs.ty.base).max(8) as i64);
            let dst = self.ensure_scalar_alloc_ptr(lhs, sz);
            self.store_rval_to_ptr(dst, &rval, lhs.ty.base, None);
            self.emit_cleanup_scalar_rval(&rval);
            return;
        }

        let dst = self.eval_lvalue_ptr(lhs);
        self.store_rval_to_ptr(dst, &rval, lhs.ty.base, None);
        self.emit_cleanup_scalar_rval(&rval);
    }

    fn ensure_alloc_ptr_at_slot(&mut self, slot_ptr: ValueId, sz: ValueId) -> ValueId {
        let cur_p = self.b.load(slot_ptr, LoadKind::I64);
        let p_slot = self.b.alloc_synthetic_local();
        self.b.store_local(p_slot, cur_p, StoreKind::I64);
        let need_alloc = self.b.binop_imm(BinOp::Eq, cur_p, 0);
        let alloc_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(need_alloc, alloc_bb, done_bb);
        self.b.switch_to(alloc_bb);
        let mem = self.emit_calloc(sz);
        self.b.store(slot_ptr, mem, StoreKind::I64);
        self.b.store_local(p_slot, mem, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(p_slot, LoadKind::I64)
    }

    fn ensure_scalar_alloc_ptr(&mut self, lhs: &HirExpr, sz: ValueId) -> ValueId {
        let slot_ptr = self.eval_slot_addr(lhs);
        self.ensure_alloc_ptr_at_slot(slot_ptr, sz)
    }

    fn snapshot_scalar_rval(&mut self, rv: RVal) -> (RVal, ScalarSnapClean) {
        match rv {
            RVal::Char { ptr, len } => {
                let out_p_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(out_p_s, z, StoreKind::I64);
                let cp_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(ptr, cp_bb, done_bb);
                self.b.switch_to(cp_bb);
                let cl = self.clamp_min_i64(len, 0);
                let alloc_sz = self.clamp_min_i64(cl, 1);
                let tmp = self.emit_malloc(alloc_sz);
                self.emit_guarded_memcpy(tmp, ptr, cl);
                self.b.store_local(out_p_s, tmp, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                let snapped = self.b.load_local(out_p_s, LoadKind::I64);
                (
                    RVal::Char { ptr: snapped, len },
                    ScalarSnapClean::HeapBuf(snapped),
                )
            }
            RVal::Aggregate {
                ptr,
                derived_id,
                owned,
            } => {
                if owned {
                    let clean = if self.m.hir.types.derived_has_allocatable(derived_id) {
                        ScalarSnapClean::DerivedAlloc(ptr, derived_id)
                    } else {
                        ScalarSnapClean::None
                    };
                    (
                        RVal::Aggregate {
                            ptr,
                            derived_id,
                            owned: false,
                        },
                        clean,
                    )
                } else {
                    let dt = &self.m.hir.types.derived[derived_id.0 as usize];
                    let sz = dt.size.max(1) as i64;
                    let al = dt.align.max(1) as i64;
                    let slot = self.b.alloc_synthetic_struct(sz, al);
                    let tmp = self.b.local_addr(slot);
                    self.b.mcpy(tmp, ptr, sz, al as u32);
                    let clean = if self.m.hir.types.derived_has_allocatable(derived_id) {
                        self.emit_clone_derived_allocatables(tmp, ptr, derived_id, 0);
                        ScalarSnapClean::DerivedAlloc(tmp, derived_id)
                    } else {
                        ScalarSnapClean::None
                    };
                    (
                        RVal::Aggregate {
                            ptr: tmp,
                            derived_id,
                            owned: false,
                        },
                        clean,
                    )
                }
            }
            other => (other, ScalarSnapClean::None),
        }
    }

    fn cleanup_scalar_snap(&mut self, clean: ScalarSnapClean) {
        match clean {
            ScalarSnapClean::None => {}
            ScalarSnapClean::HeapBuf(ob) => self.emit_free(ob),
            ScalarSnapClean::DerivedAlloc(ptr, did) => {
                self.emit_dealloc_derived_components(ptr, did, 0);
            }
        }
    }

    fn lower_vector_lhs_assign(&mut self, vm: &VecSubMatch<'_>, lbase: BaseType, rhs: &HirExpr) {
        if rhs.ty.is_scalar() {
            let rval = self.eval_expr(rhs);
            let rval = self.coerce_rval_base(rval, rhs.ty.base, lbase);
            let (rval, rval_clean) = self.snapshot_scalar_rval(rval);
            let Some(sec) = self.prepare_vector_section(vm, true) else {
                self.cleanup_scalar_snap(rval_clean);
                return;
            };
            let l_esz = sec.esz;
            self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_ptr| {
                this.store_rval_to_ptr(elem_ptr, &rval, lbase, Some(l_esz));
            });
            self.free_vector_section(sec);
            self.cleanup_scalar_snap(rval_clean);
            return;
        }
        let RVal::Array {
            desc_ptr: rdesc,
            owned_buf: rown,
        } = self.eval_expr(rhs)
        else {
            return;
        };
        let rbase = rhs.ty.base;
        let (src_desc, tmp_buf) = if let Some(ob) = rown {
            (rdesc, ob)
        } else {
            self.clone_array_to_temp(rdesc, rhs.ty.rank(), rbase)
        };
        if let Some(sec) = self.prepare_vector_section(vm, true) {
            self.emit_scatter_desc_to_vector_section(sec, src_desc, rbase, lbase, None);
        }
        self.emit_free_array_temp(src_desc, tmp_buf, &rhs.ty);
    }

    fn build_reallocated_desc(
        &mut self,
        lhs: &HirExpr,
        lhs_desc: ValueId,
        rdesc: ValueId,
        rbase: BaseType,
        rhs_is_call: bool,
    ) -> ValueId {
        let rank = lhs.ty.rank();
        let lbase = lhs.ty.base;
        let r_esz = self.load_desc_elem_size(rdesc);
        let esz_v = if matches!(lbase, BaseType::Character(CharLen::Deferred)) {
            r_esz
        } else if matches!(
            lbase,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
        ) {
            match &lhs.kind {
                HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                _ => self.load_desc_elem_size(lhs_desc),
            }
        } else if let BaseType::Character(CharLen::Const(n)) = lbase {
            self.b.imm(n as i64)
        } else {
            self.b.imm(self.elem_size_bytes(lbase))
        };

        // ISO F2003 7.2.1.3: preserve lower bounds only when allocated with matching shape
        // and (for deferred-length character) matching character length.
        let old_base = self.b.load(lhs_desc, LoadKind::I64);
        let mut same_shape = self.b.binop_imm(BinOp::Ne, old_base, 0);
        if matches!(lbase, BaseType::Character(CharLen::Deferred)) {
            let old_esz = self.load_desc_elem_size(lhs_desc);
            let eq_len = self.b.binop(BinOp::Eq, old_esz, esz_v);
            same_shape = self.b.binop(BinOp::And, same_shape, eq_len);
        }
        let mut rhs_los = Vec::with_capacity(rank);
        let mut rhs_exs = Vec::with_capacity(rank);
        let mut old_los = Vec::with_capacity(rank);
        for d in 0..rank {
            let rlo = if rhs_is_call {
                self.b.imm(1)
            } else {
                self.desc_load_i64(rdesc, desc_dim_lower_off(d))
            };
            let rex = self.desc_load_i64(rdesc, desc_dim_extent_off(d));
            let olo = self.desc_load_i64(lhs_desc, desc_dim_lower_off(d));
            let oex = self.desc_load_i64(lhs_desc, desc_dim_extent_off(d));
            let eq = self.b.binop(BinOp::Eq, oex, rex);
            same_shape = self.b.binop(BinOp::And, same_shape, eq);
            rhs_los.push(rlo);
            rhs_exs.push(rex);
            old_los.push(olo);
        }
        let lo_slots: Vec<i64> = (0..rank).map(|_| self.b.alloc_synthetic_local()).collect();
        let keep_bb = self.b.new_block();
        let take_bb = self.b.new_block();
        let build_bb = self.b.new_block();
        self.b.branch_nonzero(same_shape, keep_bb, take_bb);
        self.b.switch_to(keep_bb);
        for d in 0..rank {
            self.b.store_local(lo_slots[d], old_los[d], StoreKind::I64);
        }
        self.b.jmp(build_bb);
        self.b.switch_to(take_bb);
        for d in 0..rank {
            self.b.store_local(lo_slots[d], rhs_los[d], StoreKind::I64);
        }
        self.b.jmp(build_bb);
        self.b.switch_to(build_bb);

        // Build new descriptor and copy RHS before freeing old LHS buffer so
        // self-referencing assignments like `a = a(2:4)` or `a = a + 1` never UAF.
        let dsz = desc_size_bytes(rank) as i64;
        let new_slot = self.b.alloc_synthetic_struct(dsz, 8);
        let new_desc = self.b.local_addr(new_slot);
        let dims: Vec<(ValueId, ValueId)> = (0..rank)
            .map(|d| (self.b.load_local(lo_slots[d], LoadKind::I64), rhs_exs[d]))
            .collect();
        let total_elems = self.init_contiguous_desc(new_desc, None, esz_v, &dims);
        let nbytes = self.b.binop(BinOp::Mul, total_elems, esz_v);
        let new_buf = if self.m.hir.types.type_has_allocatable(&lhs.ty) {
            self.emit_calloc(nbytes)
        } else {
            self.emit_malloc(nbytes)
        };
        self.b.store(new_desc, new_buf, StoreKind::I64);

        self.emit_array_zip2(new_desc, rdesc, rank, |this, lptr, rptr| {
            let rv = this.load_rval_from_ptr(rptr, rbase, Some(r_esz));
            let rv = this.coerce_rval_base(rv, rbase, lbase);
            this.store_rval_to_ptr(lptr, &rv, lbase, Some(esz_v));
        });
        new_desc
    }

    fn commit_reallocated_desc(&mut self, lhs_desc: ValueId, new_desc: ValueId, lhs_ty: &FType) {
        let rank = lhs_ty.rank();
        let dsz = desc_size_bytes(rank) as i64;
        let old_base = self.b.load(lhs_desc, LoadKind::I64);
        let old_esz = self.load_desc_elem_size(lhs_desc);
        let new_esz = self.load_desc_elem_size(new_desc);
        let mut same_shape = self.b.binop_imm(BinOp::Ne, old_base, 0);
        let eq_esz = self.b.binop(BinOp::Eq, old_esz, new_esz);
        same_shape = self.b.binop(BinOp::And, same_shape, eq_esz);
        let mut total_elems = self.b.imm(1);
        for d in 0..rank {
            let oex = self.desc_load_i64(lhs_desc, desc_dim_extent_off(d));
            let nex = self.desc_load_i64(new_desc, desc_dim_extent_off(d));
            let eq = self.b.binop(BinOp::Eq, oex, nex);
            same_shape = self.b.binop(BinOp::And, same_shape, eq);
            total_elems = self.b.binop(BinOp::Mul, total_elems, nex);
        }
        let reuse_bb = self.b.new_block();
        let replace_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(same_shape, reuse_bb, replace_bb);

        self.b.switch_to(reuse_bb);
        if let BaseType::Derived(did) = lhs_ty.base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            self.emit_array_foreach(lhs_desc, rank, |this, elem_p| {
                this.emit_dealloc_derived_components(elem_p, did, 0);
            });
        }
        let new_buf = self.b.load(new_desc, LoadKind::I64);
        let total_bytes = self.b.binop(BinOp::Mul, total_elems, new_esz);
        self.emit_guarded_memcpy(old_base, new_buf, total_bytes);
        self.emit_free(new_buf);
        self.b.jmp(done_bb);

        self.b.switch_to(replace_bb);
        self.emit_dealloc_slot_and_free(lhs_desc, lhs_ty, false);
        self.b.mcpy(lhs_desc, new_desc, dsz, 8);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
    }

    fn unwrap_outer_assign_cast(rhs: &HirExpr, lhs_base: BaseType) -> &HirExpr {
        match &rhs.kind {
            HirExprKind::Cast {
                expr: inner,
                target_base,
            } if *target_base == lhs_base => inner.as_ref(),
            _ => rhs,
        }
    }

    fn maybe_auto_alloc_lhs(&mut self, lhs: &HirExpr, rhs: &HirExpr) {
        let eff_rhs = Self::unwrap_outer_assign_cast(rhs, lhs.ty.base);
        let RVal::Array {
            desc_ptr: rdesc,
            owned_buf: rown,
        } = self.eval_expr(eff_rhs)
        else {
            return;
        };
        let lhs_desc = self.eval_slot_addr(lhs);
        let new_desc = self.build_reallocated_desc(
            lhs,
            lhs_desc,
            rdesc,
            eff_rhs.ty.base,
            matches!(eff_rhs.kind, HirExprKind::Call { .. }),
        );
        self.commit_reallocated_desc(lhs_desc, new_desc, &lhs.ty);
        if let Some(ob) = rown {
            self.emit_free_array_temp(rdesc, ob, &eff_rhs.ty);
        }
    }

    pub(crate) fn store_pointer_target(
        &mut self,
        dst: ValueId,
        ty: &FType,
        rhs: &HirExpr,
        zero_on_null: bool,
    ) {
        let is_null = matches!(rhs.kind, HirExprKind::Const(ConstVal::Null))
            || matches!(
                rhs.kind,
                HirExprKind::IntrinsicCall {
                    kind: IntrinsicFnKind::Null,
                    ..
                }
            );
        if is_null && !zero_on_null {
            return;
        }
        if ty.is_array() {
            let dsz = desc_size_bytes(ty.rank()) as i64;
            if is_null {
                self.b.mzero(dst, dsz, 8);
            } else if let RVal::Array { desc_ptr, .. } = self.eval_expr(rhs) {
                self.b.mcpy(dst, desc_ptr, dsz, 8);
            } else if zero_on_null {
                self.b.mzero(dst, dsz, 8);
            }
        } else if matches!(ty.base, BaseType::Character(CharLen::Deferred)) {
            if is_null {
                self.b.mzero(dst, 16, 8);
            } else if let RVal::Char { ptr, len } = self.eval_expr(rhs) {
                self.b.store(dst, ptr, StoreKind::I64);
                let lp = self.b.binop_imm(BinOp::Add, dst, 8);
                self.b.store(lp, len, StoreKind::I64);
            } else if zero_on_null {
                self.b.mzero(dst, 16, 8);
            }
        } else if ty.base == BaseType::Procedure {
            let target_addr = if is_null {
                self.b.imm(0)
            } else {
                match self.eval_expr(rhs) {
                    RVal::ProcPtr(v) | RVal::Scalar(v) => v,
                    _ => self.b.imm(0),
                }
            };
            self.b.store(dst, target_addr, StoreKind::I64);
        } else {
            let target_addr = if is_null {
                self.b.imm(0)
            } else {
                self.eval_lvalue_ptr(rhs)
            };
            self.b.store(dst, target_addr, StoreKind::I64);
        }
    }

    fn lower_pointer_assign(&mut self, lhs: &HirExpr, rhs: &HirExpr) {
        let lhs_ptr = self.eval_slot_addr(lhs);
        self.store_pointer_target(lhs_ptr, &lhs.ty, rhs, true);
    }

    fn lower_allocate(
        &mut self,
        char_len: Option<&HirExpr>,
        objects: &[HirAllocObj],
        stat: Option<&HirExpr>,
        source: Option<&HirExpr>,
        mold: Option<&HirExpr>,
    ) {
        let alloc_char_len = char_len.map(|e| {
            let raw = self.eval_scalar_i64(e);
            self.clamp_min_i64(raw, 0)
        });
        let tmpl_expr = source.or(mold);
        let tmpl_is_call = tmpl_expr.is_some_and(|te| matches!(te.kind, HirExprKind::Call { .. }));
        let copy_from_source = source.is_some();
        let mut tmpl_eval = tmpl_expr.and_then(|te| {
            if copy_from_source
                || te.ty.is_array()
                || matches!(
                    te.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                Some((self.eval_expr(te), te.ty.clone()))
            } else if let BaseType::Character(CharLen::Const(n)) = te.ty.base {
                Some((
                    RVal::Char {
                        ptr: self.b.imm(0),
                        len: self.b.imm(n as i64),
                    },
                    te.ty.clone(),
                ))
            } else {
                None
            }
        });
        if let Some((
            RVal::Array {
                desc_ptr,
                owned_buf: None,
            },
            tty,
        )) = &mut tmpl_eval
        {
            let dsz = desc_size_bytes(tty.rank()) as i64;
            let snap_s = self.b.alloc_synthetic_struct(dsz, 8);
            let snap_d = self.b.local_addr(snap_s);
            self.b.mcpy(snap_d, *desc_ptr, dsz, 8);
            *desc_ptr = snap_d;
        }
        let mut tmpl_own_to_free = None;
        if let Some((
            RVal::Array {
                desc_ptr,
                owned_buf: Some(ob),
            },
            tty,
        )) = &tmpl_eval
        {
            tmpl_own_to_free = Some((*desc_ptr, *ob, tty.clone()));
        }

        let stat_s = stat.map(|_| {
            let s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(s, z, StoreKind::I64);
            s
        });

        for obj in objects {
            let lhs_ptr = self.eval_slot_addr(&obj.target);
            let skip_alloc_bb = if let Some(ss) = stat_s
                && self.is_expr_allocatable(&obj.target)
            {
                let cur_p = self.b.load(lhs_ptr, LoadKind::I64);
                let already_bb = self.b.new_block();
                let do_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                self.b.branch_nonzero(cur_p, already_bb, do_bb);
                self.b.switch_to(already_bb);
                let one = self.b.imm(1);
                self.b.store_local(ss, one, StoreKind::I64);
                self.b.jmp(next_bb);
                self.b.switch_to(do_bb);
                Some(next_bb)
            } else {
                None
            };
            if obj.target.ty.is_array() {
                let rank = obj.target.ty.rank();
                let lbase = obj.target.ty.base;
                let esz_v = if matches!(lbase, BaseType::Character(CharLen::Deferred)) {
                    if let Some(cl) = alloc_char_len {
                        cl
                    } else {
                        match &tmpl_eval {
                            Some((RVal::Array { desc_ptr, .. }, _)) => {
                                if let Some(te) = tmpl_expr {
                                    self.eval_descriptor_actual_char_len(te, Some(*desc_ptr), None)
                                } else {
                                    self.load_desc_elem_size(*desc_ptr)
                                }
                            }
                            Some((RVal::Char { len, .. }, _)) => *len,
                            _ => match &obj.target.kind {
                                HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                                _ => self.b.imm(1),
                            },
                        }
                    }
                } else if matches!(
                    lbase,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                ) {
                    if let Some(cl) = alloc_char_len {
                        cl
                    } else {
                        match &obj.target.kind {
                            HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                            _ => self.b.imm(1),
                        }
                    }
                } else {
                    self.b.imm(self.elem_size_bytes(lbase))
                };

                let mut dims = Vec::with_capacity(rank);
                if obj.bounds.is_empty()
                    && let Some((
                        RVal::Array {
                            desc_ptr: tdesc, ..
                        },
                        _,
                    )) = &tmpl_eval
                {
                    let one = self.b.imm(1);
                    for d in 0..rank {
                        let lo = if tmpl_is_call {
                            one
                        } else {
                            self.desc_load_i64(*tdesc, desc_dim_lower_off(d))
                        };
                        dims.push((lo, self.desc_load_i64(*tdesc, desc_dim_extent_off(d))));
                    }
                } else {
                    for d in 0..rank {
                        let (lo, ex) = if let Some(b_spec) = obj.bounds.get(d) {
                            let lo_v = self.eval_scalar_i64(&b_spec.lower);
                            let hi_v = b_spec
                                .upper
                                .as_ref()
                                .map(|u| self.eval_scalar_i64(u))
                                .unwrap_or(lo_v);
                            let diff = self.b.binop(BinOp::Sub, hi_v, lo_v);
                            let raw_ex = self.b.binop_imm(BinOp::Add, diff, 1);
                            (lo_v, self.clamp_min_i64(raw_ex, 0))
                        } else {
                            (self.b.imm(1), self.b.imm(0))
                        };
                        dims.push((lo, ex));
                    }
                }

                let total = self.init_contiguous_desc(lhs_ptr, None, esz_v, &dims);
                let nbytes = self.b.binop(BinOp::Mul, total, esz_v);
                let mem = self.emit_calloc(nbytes);
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                let dsz = desc_size_bytes(rank) as i64;
                self.b.mzero(lhs_ptr, dsz, 8);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                self.b.store(lhs_ptr, mem, StoreKind::I64);

                if copy_from_source && let Some((ref trv, ref tty)) = tmpl_eval {
                    match trv {
                        RVal::Array {
                            desc_ptr: tdesc, ..
                        } => {
                            let tbase = tty.base;
                            let t_esz = self.load_desc_elem_size(*tdesc);
                            self.emit_array_zip2(lhs_ptr, *tdesc, rank, |this, lptr, rptr| {
                                let rv = this.load_rval_from_ptr(rptr, tbase, Some(t_esz));
                                let rv = this.coerce_rval_base(rv, tbase, lbase);
                                this.store_rval_to_ptr(lptr, &rv, lbase, Some(esz_v));
                            });
                        }
                        scalar_rv => {
                            let coerced = self.coerce_rval_base(scalar_rv.clone(), tty.base, lbase);
                            self.emit_array_foreach(lhs_ptr, rank, |this, lptr| {
                                this.store_rval_to_ptr(lptr, &coerced, lbase, Some(esz_v));
                            });
                        }
                    }
                } else if let BaseType::Derived(did) = lbase
                    && let Some(def_cv) = default_const_for_type(
                        &FType::scalar(BaseType::Derived(did)),
                        &self.m.hir.types,
                    )
                {
                    let def_ty = FType::scalar(BaseType::Derived(did));
                    let def_rv = self.eval_const_rval(&def_cv, &def_ty);
                    self.emit_array_foreach(lhs_ptr, rank, |this, lptr| {
                        this.store_rval_to_ptr(lptr, &def_rv, lbase, None);
                    });
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if matches!(obj.target.ty.base, BaseType::Character(CharLen::Deferred)) {
                let (src_ptr, src_len, len) = match (&alloc_char_len, &tmpl_eval) {
                    (Some(cl), Some((RVal::Char { ptr, len: sl }, _))) => (Some(*ptr), *sl, *cl),
                    (Some(cl), _) => (None, self.b.imm(0), *cl),
                    (None, Some((RVal::Char { ptr, len: sl }, _))) => (Some(*ptr), *sl, *sl),
                    (None, _) => (None, self.b.imm(0), self.b.imm(0)),
                };
                let sz = self.b.binop_imm(BinOp::Add, len, 1);
                let mem = self.emit_calloc(sz);
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                if copy_from_source && let Some(sp) = src_ptr {
                    let cp_pc = ensure_str_copy(self.m);
                    self.b.call(
                        cp_pc,
                        alloc::vec![mem, len, sp, src_len],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                }
                self.b.store(lhs_ptr, mem, StoreKind::I64);
                let len_p = self.b.binop_imm(BinOp::Add, lhs_ptr, 8);
                self.b.store(len_p, len, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if obj.target.ty.base.is_character() {
                let dl = match obj.target.ty.base {
                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                    _ => {
                        if let Some(cl) = alloc_char_len {
                            cl
                        } else if let HirExprKind::Local(lid) = &obj.target.kind {
                            self.eval_local_char_len(*lid)
                        } else {
                            self.b.imm(1)
                        }
                    }
                };
                let alloc_sz = self.clamp_min_i64(dl, 1);
                let mem = self.emit_calloc(alloc_sz);
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                self.b.store(lhs_ptr, mem, StoreKind::I64);
                if copy_from_source && let Some((ref trv, ref tty)) = tmpl_eval {
                    let coerced = self.coerce_rval_base(trv.clone(), tty.base, obj.target.ty.base);
                    self.store_rval_to_ptr(mem, &coerced, obj.target.ty.base, Some(dl));
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else {
                let sz = self.m.hir.types.base_size_of(obj.target.ty.base).max(8) as i64;
                let sz_v = self.b.imm(sz);
                let mem = self.emit_calloc(sz_v);
                let fail_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(mem, ok_bb, fail_bb);
                self.b.switch_to(fail_bb);
                if let Some(ss) = stat_s {
                    let one = self.b.imm(1);
                    self.b.store_local(ss, one, StoreKind::I64);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(ok_bb);
                self.b.store(lhs_ptr, mem, StoreKind::I64);
                if copy_from_source && let Some((ref trv, ref tty)) = tmpl_eval {
                    let coerced = self.coerce_rval_base(trv.clone(), tty.base, obj.target.ty.base);
                    self.store_rval_to_ptr(mem, &coerced, obj.target.ty.base, None);
                } else if let BaseType::Derived(did) = obj.target.ty.base
                    && let Some(def_cv) = default_const_for_type(
                        &FType::scalar(BaseType::Derived(did)),
                        &self.m.hir.types,
                    )
                {
                    let def_ty = FType::scalar(BaseType::Derived(did));
                    let def_rv = self.eval_const_rval(&def_cv, &def_ty);
                    self.store_rval_to_ptr(mem, &def_rv, obj.target.ty.base, None);
                }
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            if let Some(next_bb) = skip_alloc_bb {
                self.b.jmp(next_bb);
                self.b.switch_to(next_bb);
            }
        }
        if let Some((desc, ob, tty)) = tmpl_own_to_free {
            self.emit_free_array_temp(desc, ob, &tty);
        }
        if let Some((ref trv, _)) = tmpl_eval {
            self.emit_cleanup_scalar_rval(trv);
        }
        if let Some(st) = stat {
            let sp = self.eval_lvalue_ptr(st);
            let sv = self.b.load_local(stat_s.expect("stat_s"), LoadKind::I64);
            let (_, sk, _, _, _) = load_store_for_scalar(st.ty.base);
            self.b.store(sp, sv, sk);
        }
    }

    fn emit_dealloc_slot_and_free(&mut self, slot_p: ValueId, ty: &FType, zero_slot: bool) {
        let base = self.b.load(slot_p, LoadKind::I64);
        if let BaseType::Derived(did) = ty.base
            && self.m.hir.types.derived_has_allocatable(did)
        {
            let nonnull = self.b.binop_imm(BinOp::Ne, base, 0);
            let cl_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(nonnull, cl_bb, done_bb);
            self.b.switch_to(cl_bb);
            if ty.is_array() {
                self.emit_array_foreach(slot_p, ty.rank(), |this, elem_p| {
                    this.emit_dealloc_derived_components(elem_p, did, 0);
                });
            } else {
                self.emit_dealloc_derived_components(base, did, 0);
            }
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
        self.emit_free(base);
        if zero_slot {
            if ty.is_array() {
                let dsz = desc_size_bytes(ty.rank()) as i64;
                self.b.mzero(slot_p, dsz, 8);
            } else if matches!(ty.base, BaseType::Character(CharLen::Deferred)) {
                self.b.mzero(slot_p, 16, 8);
            } else {
                let z = self.b.imm(0);
                self.b.store(slot_p, z, StoreKind::I64);
            }
        }
    }

    fn lower_deallocate(&mut self, objects: &[HirExpr], stat: Option<&HirExpr>) {
        let stat_s = stat.map(|_| {
            let s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(s, z, StoreKind::I64);
            s
        });
        for obj in objects {
            let ptr_loc = self.eval_slot_addr(obj);
            if let Some(ss) = stat_s {
                let cur_p = self.b.load(ptr_loc, LoadKind::I64);
                let free_bb = self.b.new_block();
                let err_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                self.b.branch_nonzero(cur_p, free_bb, err_bb);
                self.b.switch_to(err_bb);
                let one = self.b.imm(1);
                self.b.store_local(ss, one, StoreKind::I64);
                self.b.jmp(next_bb);
                self.b.switch_to(free_bb);
                self.emit_dealloc_slot_and_free(ptr_loc, &obj.ty, true);
                self.b.jmp(next_bb);
                self.b.switch_to(next_bb);
            } else {
                self.emit_dealloc_slot_and_free(ptr_loc, &obj.ty, true);
            }
        }
        if let Some(st) = stat {
            let sp = self.eval_lvalue_ptr(st);
            let sv = self.b.load_local(stat_s.expect("stat_s"), LoadKind::I64);
            let (_, sk, _, _, _) = load_store_for_scalar(st.ty.base);
            self.b.store(sp, sv, sk);
        }
    }

    fn lower_where(
        &mut self,
        mask: &HirExpr,
        then_body: &[HirStmt],
        else_wheres: &[(Option<HirExpr>, Vec<HirStmt>)],
    ) {
        self.lower_where_nested(mask, then_body, else_wheres, None);
    }

    pub(crate) fn eval_where_expr(
        &mut self,
        expr: &HirExpr,
        mask: Option<(ValueId, LoadKind)>,
    ) -> RVal {
        if let Some((mdesc, mlk)) = mask {
            if let HirExprKind::Call {
                callee,
                args,
                is_elemental: true,
                ret_is_pointer,
                ..
            } = &expr.kind
            {
                return self.eval_elemental_call_masked(
                    callee,
                    args,
                    &expr.ty,
                    *ret_is_pointer,
                    mask,
                );
            }
            if expr.ty.is_array()
                && self.is_lazy_where_expr(expr, expr.ty.rank())
                && !matches!(
                    expr.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                let rank = expr.ty.rank();
                let lbase = expr.ty.base;
                let (tdesc, tbuf) = self.alloc_temp_array_like(
                    mdesc,
                    rank,
                    lbase,
                    self.m.hir.types.type_has_allocatable(&expr.ty),
                );
                let l_esz = self.load_desc_elem_size(tdesc);
                self.lower_masked_lazy_rhs(tdesc, lbase, l_esz, expr, mdesc, mlk, rank);
                return RVal::Array {
                    desc_ptr: tdesc,
                    owned_buf: Some(tbuf),
                };
            }
            if expr.ty.is_array()
                && let HirExprKind::IntrinsicCall { kind, args, .. } = &expr.kind
                && is_elemental_where_intrinsic(*kind)
            {
                return self.eval_elemental_intrinsic(*kind, args, &expr.ty, mask);
            }
            if expr.ty.is_array()
                && let HirExprKind::Binary { op, lhs, rhs } = &expr.kind
            {
                return self.eval_array_binary(op, lhs, rhs, &expr.ty, mask);
            }
        }
        self.eval_expr(expr)
    }

    fn lower_where_nested(
        &mut self,
        mask: &HirExpr,
        then_body: &[HirStmt],
        else_wheres: &[(Option<HirExpr>, Vec<HirStmt>)],
        outer_mask: Option<(ValueId, BaseType)>,
    ) {
        let rank = mask.ty.rank();
        // Compute effective active mask for the WHERE branch (intersected with any outer WHERE mask).
        // Under an outer control mask, evaluate lazy mask expressions only on active elements.
        let (mask_desc, mask_buf) = if let Some((om_desc, om_base)) = outer_mask
            && self.is_lazy_where_expr(mask, rank)
        {
            let (md, mb) = self.alloc_zero_temp_array(om_desc, rank, BaseType::LOGICAL4);
            let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
            let log4_esz = self.b.imm(4);
            self.lower_masked_lazy_rhs(
                md,
                BaseType::LOGICAL4,
                log4_esz,
                mask,
                om_desc,
                om_lk,
                rank,
            );
            (md, mb)
        } else {
            let om_arg = outer_mask.map(|(om_desc, om_base)| {
                let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                (om_desc, om_lk)
            });
            let RVal::Array {
                desc_ptr: mdesc,
                owned_buf: mown,
            } = self.eval_where_expr(mask, om_arg)
            else {
                return;
            };
            let mbase = mask.ty.base;
            let (mlk, _, _, _, _) = load_store_for_scalar(mbase);
            let (md, mb) = self.alloc_zero_temp_array(mdesc, rank, BaseType::LOGICAL4);
            if let Some((om_desc, om_base)) = outer_mask {
                let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                self.emit_array_zip3(md, mdesc, om_desc, rank, |this, dptr, mptr, optr| {
                    let mv = this.b.load(mptr, mlk);
                    let ov = this.b.load(optr, om_lk);
                    let mb = this.b.binop_imm(BinOp::Ne, mv, 0);
                    let ob = this.b.binop_imm(BinOp::Ne, ov, 0);
                    let both = this.b.binop(BinOp::And, mb, ob);
                    this.b.store(dptr, both, StoreKind::I32);
                });
            } else {
                self.emit_array_zip2(md, mdesc, rank, |this, dptr, mptr| {
                    let mv = this.b.load(mptr, mlk);
                    let mb = this.b.binop_imm(BinOp::Ne, mv, 0);
                    this.b.store(dptr, mb, StoreKind::I32);
                });
            }
            if let Some(ob) = mown {
                self.emit_free(ob);
            }
            (md, mb)
        };

        // Track elements already matched by an earlier branch of this WHERE construct.
        let (done_desc, done_buf) = self.alloc_zero_temp_array(mask_desc, rank, BaseType::LOGICAL4);

        for s in then_body {
            self.lower_masked_stmt(s, mask_desc, BaseType::LOGICAL4, rank);
        }
        // Mark WHERE-branch elements as done ONCE after the entire branch (even if empty).
        self.emit_array_zip2(done_desc, mask_desc, rank, |this, dptr, mptr| {
            let mv = this.b.load(mptr, LoadKind::I32);
            let dv = this.b.load(dptr, LoadKind::I32);
            let comb = this.b.binop(BinOp::Or, dv, mv);
            this.b.store(dptr, comb, StoreKind::I32);
        });

        for (ew_mask, ew_body) in else_wheres {
            let (eff_desc, eff_buf) =
                self.alloc_zero_temp_array(mask_desc, rank, BaseType::LOGICAL4);
            let mut apply_outer_mask = true;
            if let Some(em) = ew_mask {
                let is_lazy = self.is_lazy_where_expr(em, rank);
                let is_elem_call = matches!(
                    em.kind,
                    HirExprKind::Call {
                        is_elemental: true,
                        ..
                    }
                );
                if is_lazy || is_elem_call {
                    let (pend_desc, pend_buf) =
                        self.alloc_zero_temp_array(mask_desc, rank, BaseType::LOGICAL4);
                    if let Some((om_desc, om_base)) = outer_mask {
                        let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                        self.emit_array_zip3(
                            pend_desc,
                            done_desc,
                            om_desc,
                            rank,
                            |this, outp, dp, optr| {
                                let dv = this.b.load(dp, LoadKind::I32);
                                let ov = this.b.load(optr, om_lk);
                                let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                                let ob = this.b.binop_imm(BinOp::Ne, ov, 0);
                                let pend = this.b.binop(BinOp::And, not_d, ob);
                                this.b.store(outp, pend, StoreKind::I32);
                            },
                        );
                    } else {
                        self.emit_array_zip2(pend_desc, done_desc, rank, |this, outp, dp| {
                            let dv = this.b.load(dp, LoadKind::I32);
                            let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                            this.b.store(outp, not_d, StoreKind::I32);
                        });
                    }
                    if is_lazy {
                        let log4_esz = self.b.imm(4);
                        self.lower_masked_lazy_rhs(
                            eff_desc,
                            BaseType::LOGICAL4,
                            log4_esz,
                            em,
                            pend_desc,
                            LoadKind::I32,
                            rank,
                        );
                    } else if let RVal::Array {
                        desc_ptr: ed,
                        owned_buf: eo,
                    } = self.eval_where_expr(em, Some((pend_desc, LoadKind::I32)))
                    {
                        let (elk, _, _, _, _) = load_store_for_scalar(em.ty.base);
                        self.emit_array_zip3(
                            eff_desc,
                            ed,
                            pend_desc,
                            rank,
                            |this, outp, ep, pp| {
                                let ev = this.b.load(ep, elk);
                                let pv = this.b.load(pp, LoadKind::I32);
                                let eb = this.b.binop_imm(BinOp::Ne, ev, 0);
                                let take = this.b.binop(BinOp::And, eb, pv);
                                this.b.store(outp, take, StoreKind::I32);
                            },
                        );
                        if let Some(ob) = eo {
                            self.emit_free(ob);
                        }
                    }
                    self.emit_free(pend_buf);
                    apply_outer_mask = false;
                } else {
                    let RVal::Array {
                        desc_ptr: ed,
                        owned_buf: eo,
                    } = self.eval_expr(em)
                    else {
                        self.emit_free(eff_buf);
                        continue;
                    };
                    let (elk, _, _, _, _) = load_store_for_scalar(em.ty.base);
                    self.emit_array_zip3(eff_desc, ed, done_desc, rank, |this, outp, ep, dp| {
                        let ev = this.b.load(ep, elk);
                        let dv = this.b.load(dp, LoadKind::I32);
                        let eb = this.b.binop_imm(BinOp::Ne, ev, 0);
                        let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                        let take = this.b.binop(BinOp::And, eb, not_d);
                        this.b.store(outp, take, StoreKind::I32);
                    });
                    if let Some(ob) = eo {
                        self.emit_free(ob);
                    }
                }
            } else {
                self.emit_array_zip2(eff_desc, done_desc, rank, |this, outp, dp| {
                    let dv = this.b.load(dp, LoadKind::I32);
                    let not_d = this.b.binop_imm(BinOp::Eq, dv, 0);
                    this.b.store(outp, not_d, StoreKind::I32);
                });
            }
            if apply_outer_mask && let Some((om_desc, om_base)) = outer_mask {
                let (om_lk, _, _, _, _) = load_store_for_scalar(om_base);
                self.emit_array_zip2(eff_desc, om_desc, rank, |this, outp, optr| {
                    let cur = this.b.load(outp, LoadKind::I32);
                    let ov = this.b.load(optr, om_lk);
                    let ob = this.b.binop_imm(BinOp::Ne, ov, 0);
                    let both = this.b.binop(BinOp::And, cur, ob);
                    this.b.store(outp, both, StoreKind::I32);
                });
            }

            for s in ew_body {
                self.lower_masked_stmt(s, eff_desc, BaseType::LOGICAL4, rank);
            }
            self.emit_array_zip2(done_desc, eff_desc, rank, |this, dptr, ep| {
                let ev = this.b.load(ep, LoadKind::I32);
                let dv = this.b.load(dptr, LoadKind::I32);
                let comb = this.b.binop(BinOp::Or, dv, ev);
                this.b.store(dptr, comb, StoreKind::I32);
            });
            self.emit_free(eff_buf);
        }
        self.emit_free(mask_buf);
        self.emit_free(done_buf);
    }

    fn lower_masked_stmt(
        &mut self,
        stmt: &HirStmt,
        mask_desc: ValueId,
        mask_base: BaseType,
        rank: usize,
    ) {
        if let HirStmtKind::Where {
            mask,
            then_body,
            else_wheres,
        } = &stmt.kind
        {
            self.lower_where_nested(mask, then_body, else_wheres, Some((mask_desc, mask_base)));
            return;
        }
        let (mlk, _, _, _, _) = load_store_for_scalar(mask_base);
        if let HirStmtKind::Call {
            callee,
            args,
            is_elemental: true,
            ..
        } = &stmt.kind
        {
            self.eval_elemental_call_masked(
                callee,
                args,
                &FType::scalar(BaseType::Void),
                false,
                Some((mask_desc, mlk)),
            );
            return;
        }
        let HirStmtKind::Assign { lhs, rhs } = &stmt.kind else {
            return;
        };
        let lbase = lhs.ty.base;

        // Vector-subscripted LHS inside WHERE: scatter masked elements directly into base.
        if let Some(vm) = self.find_vector_subscript(lhs) {
            if rhs.ty.is_scalar() {
                let m_esz = self.load_desc_elem_size(mask_desc);
                let m_cur_s = self.b.alloc_synthetic_local();
                let m_base_p = self.b.load(mask_desc, LoadKind::I64);
                self.b.store_local(m_cur_s, m_base_p, StoreKind::I64);
                let rv_raw = self.eval_expr(rhs);
                let rv = self.coerce_rval_base(rv_raw, rhs.ty.base, lbase);
                let (rv, rv_clean) = self.snapshot_scalar_rval(rv);
                let Some(sec) = self.prepare_vector_section(&vm, true) else {
                    self.cleanup_scalar_snap(rv_clean);
                    return;
                };
                let l_esz = sec.esz;
                self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, lptr| {
                    let mp = this.b.load_local(m_cur_s, LoadKind::I64);
                    let mv = this.b.load(mp, mlk);
                    let nmp = this.b.binop(BinOp::Add, mp, m_esz);
                    this.b.store_local(m_cur_s, nmp, StoreKind::I64);
                    let do_bb = this.b.new_block();
                    let skip_bb = this.b.new_block();
                    this.b.branch_nonzero(mv, do_bb, skip_bb);
                    this.b.switch_to(do_bb);
                    this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                    this.b.jmp(skip_bb);
                    this.b.switch_to(skip_bb);
                });
                self.free_vector_section(sec);
                self.cleanup_scalar_snap(rv_clean);
            } else if self.is_lazy_where_expr(rhs, rank) {
                let Some(sec) = self.prepare_vector_section(&vm, true) else {
                    return;
                };
                let l_esz = sec.esz;
                let (tdesc, tbuf) = self.alloc_temp_array_like_esz(
                    mask_desc,
                    rank,
                    l_esz,
                    self.m.hir.types.type_has_allocatable(&lhs.ty),
                );
                self.lower_masked_lazy_rhs(tdesc, lbase, l_esz, rhs, mask_desc, mlk, rank);
                self.emit_scatter_desc_to_vector_section(
                    sec,
                    tdesc,
                    lbase,
                    lbase,
                    Some((mask_desc, mlk)),
                );
                self.emit_free_array_temp(tdesc, tbuf, &lhs.ty);
            } else {
                let RVal::Array {
                    desc_ptr: rdesc,
                    owned_buf: rown,
                } = self.eval_where_expr(rhs, Some((mask_desc, mlk)))
                else {
                    return;
                };
                let rbase = rhs.ty.base;
                let (src_desc, tmp) = if let Some(ob) = rown {
                    (rdesc, ob)
                } else {
                    self.clone_array_to_temp(rdesc, rank, rbase)
                };
                if let Some(sec) = self.prepare_vector_section(&vm, true) {
                    self.emit_scatter_desc_to_vector_section(
                        sec,
                        src_desc,
                        rbase,
                        lbase,
                        Some((mask_desc, mlk)),
                    );
                }
                self.emit_free_array_temp(src_desc, tmp, &rhs.ty);
            }
            return;
        }

        let RVal::Array {
            desc_ptr: ldesc,
            owned_buf: lown,
        } = self.eval_expr(lhs)
        else {
            return;
        };
        let l_esz = self.load_desc_elem_size(ldesc);

        if rhs.ty.is_scalar() {
            let rv_raw = self.eval_expr(rhs);
            let rv = self.coerce_rval_base(rv_raw, rhs.ty.base, lbase);
            let (rv, rv_clean) = self.snapshot_scalar_rval(rv);
            self.emit_array_zip2(ldesc, mask_desc, rank, |this, lptr, mptr| {
                let mv = this.b.load(mptr, mlk);
                let do_bb = this.b.new_block();
                let skip_bb = this.b.new_block();
                this.b.branch_nonzero(mv, do_bb, skip_bb);
                this.b.switch_to(do_bb);
                this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                this.b.jmp(skip_bb);
                this.b.switch_to(skip_bb);
            });
            self.cleanup_scalar_snap(rv_clean);
        } else if self.is_lazy_where_expr(rhs, rank) {
            self.lower_masked_lazy_rhs(ldesc, lbase, l_esz, rhs, mask_desc, mlk, rank);
        } else {
            let RVal::Array {
                desc_ptr: rdesc,
                owned_buf: rown,
            } = self.eval_where_expr(rhs, Some((mask_desc, mlk)))
            else {
                if let Some(ob) = lown {
                    self.emit_free_array_temp(ldesc, ob, &lhs.ty);
                }
                return;
            };
            let rbase = rhs.ty.base;
            let r_esz = self.load_desc_elem_size(rdesc);
            let (src_desc, tmp) = if rown.is_none() {
                let (td, tb) = self.clone_array_to_temp(rdesc, rank, rbase);
                (td, Some(tb))
            } else {
                (rdesc, None)
            };
            self.emit_array_zip3(
                ldesc,
                src_desc,
                mask_desc,
                rank,
                |this, lptr, rptr, mptr| {
                    let mv = this.b.load(mptr, mlk);
                    let do_bb = this.b.new_block();
                    let skip_bb = this.b.new_block();
                    this.b.branch_nonzero(mv, do_bb, skip_bb);
                    this.b.switch_to(do_bb);
                    let rv = this.load_rval_from_ptr(rptr, rbase, Some(r_esz));
                    let rv = this.coerce_rval_base(rv, rbase, lbase);
                    this.store_rval_to_ptr(lptr, &rv, lbase, Some(l_esz));
                    this.b.jmp(skip_bb);
                    this.b.switch_to(skip_bb);
                },
            );
            if let Some(tb) = tmp {
                self.emit_free_array_temp(src_desc, tb, &rhs.ty);
            }
            if let Some(ob) = rown {
                self.emit_free_array_temp(rdesc, ob, &rhs.ty);
            }
        }
        if let Some(ob) = lown {
            self.emit_free_array_temp(ldesc, ob, &lhs.ty);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_masked_lazy_rhs(
        &mut self,
        ldesc: ValueId,
        lbase: BaseType,
        l_esz: ValueId,
        rhs: &HirExpr,
        mask_desc: ValueId,
        mlk: LoadKind,
        rank: usize,
    ) {
        enum LazyLeaf {
            Scalar(RVal),
            Array {
                base_ptr: ValueId,
                strides: Vec<ValueId>,
                esz: ValueId,
                base: BaseType,
            },
        }
        let mut leaf_exprs: Vec<&HirExpr> = Vec::new();
        self.collect_lazy_leaves(rhs, rank, &mut leaf_exprs);

        let mut leaves: Vec<LazyLeaf> = Vec::with_capacity(leaf_exprs.len());
        let mut to_free_arrays: Vec<(ValueId, ValueId, FType)> = Vec::new();
        let mut scalar_cleans: Vec<ScalarSnapClean> = Vec::new();
        for le in leaf_exprs {
            if le.ty.is_array() {
                if let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = self.eval_where_expr(le, Some((mask_desc, mlk)))
                {
                    let (src_desc, owned) = if let Some(ob) = owned_buf {
                        (desc_ptr, ob)
                    } else {
                        self.clone_array_to_temp(desc_ptr, rank, le.ty.base)
                    };
                    to_free_arrays.push((src_desc, owned, le.ty.clone()));
                    let bp = self.b.load(src_desc, LoadKind::I64);
                    let esz = self.load_desc_elem_size(src_desc);
                    let strides: Vec<ValueId> = (0..rank)
                        .map(|d| self.desc_load_i64(src_desc, desc_dim_stride_off(d)))
                        .collect();
                    leaves.push(LazyLeaf::Array {
                        base_ptr: bp,
                        strides,
                        esz,
                        base: le.ty.base,
                    });
                } else {
                    leaves.push(LazyLeaf::Scalar(RVal::Scalar(self.b.imm(0))));
                }
            } else {
                let raw_rv = self.eval_expr(le);
                let (rv, rv_clean) = self.snapshot_scalar_rval(raw_rv);
                scalar_cleans.push(rv_clean);
                leaves.push(LazyLeaf::Scalar(rv));
            }
        }

        let l_base_p = self.b.load(ldesc, LoadKind::I64);
        let m_base_p = self.b.load(mask_desc, LoadKind::I64);
        let extents: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(ldesc, desc_dim_extent_off(d)))
            .collect();
        let l_strides: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(ldesc, desc_dim_stride_off(d)))
            .collect();
        let m_strides: Vec<ValueId> = (0..rank)
            .map(|d| self.desc_load_i64(mask_desc, desc_dim_stride_off(d)))
            .collect();

        fn eval_tree(
            this: &mut FuncIrGen<'_, '_>,
            e: &HirExpr,
            rank: usize,
            leaves: &[LazyLeaf],
            cur_ptrs: &[Option<ValueId>],
            cursor: &mut usize,
        ) -> RVal {
            if !this.is_lazy_where_expr(e, rank) {
                let idx = *cursor;
                *cursor += 1;
                return match &leaves[idx] {
                    LazyLeaf::Scalar(rv) => rv.clone(),
                    LazyLeaf::Array { esz, base, .. } => {
                        let p = cur_ptrs[idx].expect("array leaf ptr");
                        this.load_rval_from_ptr(p, *base, Some(*esz))
                    }
                };
            }
            match &e.kind {
                HirExprKind::Cast {
                    expr: inner,
                    target_base,
                } => {
                    let v = eval_tree(this, inner, rank, leaves, cur_ptrs, cursor);
                    this.coerce_rval_base(v, inner.ty.base, *target_base)
                }
                HirExprKind::Unary { op, expr: inner } => {
                    let v = eval_tree(this, inner, rank, leaves, cur_ptrs, cursor);
                    this.eval_scalar_unary(op, v, inner.ty.base)
                }
                HirExprKind::Binary { op, lhs, rhs } => {
                    let lv = eval_tree(this, lhs, rank, leaves, cur_ptrs, cursor);
                    let rv = eval_tree(this, rhs, rank, leaves, cur_ptrs, cursor);
                    this.apply_scalar_binary(op, lv, lhs.ty.base, rv, rhs.ty.base, e.ty.base)
                }
                HirExprKind::IntrinsicCall { kind, args, .. } => {
                    let vals: Vec<Option<(RVal, BaseType)>> = args
                        .iter()
                        .map(|a| {
                            a.as_ref().map(|ae| {
                                (
                                    eval_tree(this, ae, rank, leaves, cur_ptrs, cursor),
                                    ae.ty.base,
                                )
                            })
                        })
                        .collect();
                    this.apply_scalar_intrinsic(*kind, &vals, e.ty.base)
                }
                HirExprKind::Call {
                    callee,
                    args,
                    is_elemental: true,
                    ret_is_pointer,
                    ..
                } => {
                    let mut eval_args: Vec<(Option<RVal>, &HirCallArg)> =
                        Vec::with_capacity(args.len());
                    for a in args {
                        match a {
                            HirCallArg::Absent { .. } => eval_args.push((None, a)),
                            HirCallArg::Expr { expr: ae, .. } => {
                                let v = eval_tree(this, ae, rank, leaves, cur_ptrs, cursor);
                                eval_args.push((Some(v), a));
                            }
                        }
                    }
                    let res =
                        this.emit_scalar_rval_call(callee, &eval_args, e.ty.base, *ret_is_pointer);
                    for (rv_opt, _) in &eval_args {
                        if let Some(rv) = rv_opt {
                            this.emit_cleanup_scalar_rval(rv);
                        }
                    }
                    res
                }
                _ => RVal::Scalar(this.b.imm(0)),
            }
        }

        if rank > 0 {
            let mut loop_bases: Vec<ValueId> = alloc::vec![l_base_p, m_base_p];
            let mut loop_strides: Vec<&[ValueId]> =
                alloc::vec![l_strides.as_slice(), m_strides.as_slice()];
            let mut leaf_streams: Vec<Option<usize>> = Vec::with_capacity(leaves.len());
            for lf in &leaves {
                if let LazyLeaf::Array {
                    base_ptr, strides, ..
                } = lf
                {
                    let idx = loop_bases.len();
                    loop_bases.push(*base_ptr);
                    loop_strides.push(strides.as_slice());
                    leaf_streams.push(Some(idx));
                } else {
                    leaf_streams.push(None);
                }
            }
            self.emit_nd_strided_loop(&extents, &loop_bases, &loop_strides, |this, ptrs| {
                let clp = ptrs[0];
                let cmp = ptrs[1];
                let cptrs: Vec<Option<ValueId>> =
                    leaf_streams.iter().map(|os| os.map(|i| ptrs[i])).collect();
                let mv = this.b.load(cmp, mlk);
                let do_bb = this.b.new_block();
                let skip_bb = this.b.new_block();
                this.b.branch_nonzero(mv, do_bb, skip_bb);
                this.b.switch_to(do_bb);
                let sp = this.save_alloca_stack();
                let mut cur = 0usize;
                let rv = eval_tree(this, rhs, rank, &leaves, &cptrs, &mut cur);
                let rv = this.coerce_rval_base(rv, rhs.ty.base, lbase);
                this.store_rval_to_ptr(clp, &rv, lbase, Some(l_esz));
                this.emit_cleanup_scalar_rval(&rv);
                this.restore_alloca_stack(sp);
                this.b.jmp(skip_bb);
                this.b.switch_to(skip_bb);
            });
        }
        for (d, ob, ty) in to_free_arrays {
            self.emit_free_array_temp(d, ob, &ty);
        }
        for sc in scalar_cleans {
            self.cleanup_scalar_snap(sc);
        }
    }

    pub(crate) fn emit_implied_do_loop(
        &mut self,
        var: LocalId,
        start: &HirExpr,
        end: &HirExpr,
        step: Option<&HirExpr>,
        mut body: impl FnMut(&mut Self),
    ) {
        let s_val = self.eval_scalar_i64(start);
        let e_val = self.eval_scalar_i64(end);
        let st_val = step
            .map(|e| self.eval_scalar_i64(e))
            .unwrap_or_else(|| self.b.imm(1));
        let trip_slot = self.b.alloc_synthetic_local();
        let step_slot = self.b.alloc_synthetic_local();
        self.b.store_local(step_slot, st_val, StoreKind::I64);
        let trips = self.emit_trip_count_i64(s_val, e_val, st_val);
        self.b.store_local(trip_slot, trips, StoreKind::I64);
        self.store_local_i64(var, s_val);

        let loop_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.jmp(loop_bb);

        self.b.switch_to(loop_bb);
        let t = self.b.load_local(trip_slot, LoadKind::I64);
        let nz = self.b.binop_imm(BinOp::Ne, t, 0);
        self.b.branch_nonzero(nz, body_bb, done_bb);

        self.b.switch_to(body_bb);
        let bsp = self.save_alloca_stack();
        body(self);
        self.restore_alloca_stack(bsp);
        let cur = self.load_local_i64(var);
        let st = self.b.load_local(step_slot, LoadKind::I64);
        let next = self.b.binop(BinOp::Add, cur, st);
        self.store_local_i64(var, next);
        let t2 = self.b.load_local(trip_slot, LoadKind::I64);
        let nt = self.b.binop_imm(BinOp::Sub, t2, 1);
        self.b.store_local(trip_slot, nt, StoreKind::I64);
        self.b.jmp(loop_bb);

        self.b.switch_to(done_bb);
    }

    fn lower_forall(
        &mut self,
        headers: &[HirForallTriplet],
        mask: Option<&HirExpr>,
        body: &[HirStmt],
    ) {
        // ISO Fortran 95/2003 7.5.4.2: evaluate all header bounds and optional mask once,
        // then each FORALL assignment evaluates RHS across the active index space before storing.
        let (eval_triplets, total_iters) = self.eval_forall_triplets(headers);
        let mask_buf = mask.map(|m| {
            let mbuf = self.emit_malloc(total_iters);
            let m_idx_s = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(m_idx_s, z, StoreKind::I64);
            emit_nested_action(self, &eval_triplets, None, &mut |this| {
                let sp = this.save_alloca_stack();
                let cond = this.eval_cond_bool(m);
                this.restore_alloca_stack(sp);
                let mi = this.b.load_local(m_idx_s, LoadKind::I64);
                let mp = this.b.binop(BinOp::Add, mbuf, mi);
                this.b.store(mp, cond, StoreKind::I8);
                let nmi = this.b.binop_imm(BinOp::Add, mi, 1);
                this.b.store_local(m_idx_s, nmi, StoreKind::I64);
            });
            mbuf
        });
        let space = ForallSpace::Rect {
            triplets: &eval_triplets,
            mask_buf,
        };
        self.lower_forall_body(&space, total_iters, body);
        if let Some(mbuf) = mask_buf {
            self.emit_free(mbuf);
        }
    }

    fn eval_forall_triplets(
        &mut self,
        headers: &[HirForallTriplet],
    ) -> (Vec<EvalTriplet>, ValueId) {
        let mut total_iters = self.b.imm(1);
        let mut eval_triplets = Vec::with_capacity(headers.len());
        for h in headers {
            let s = self.eval_scalar_i64(&h.start);
            let e = self.eval_scalar_i64(&h.end);
            let st = h
                .step
                .as_ref()
                .map(|x| self.eval_scalar_i64(x))
                .unwrap_or_else(|| self.b.imm(1));
            let tc = self.emit_trip_count_i64(s, e, st);
            let start_s = self.b.alloc_synthetic_local();
            let step_s = self.b.alloc_synthetic_local();
            let trips_s = self.b.alloc_synthetic_local();
            self.b.store_local(start_s, s, StoreKind::I64);
            self.b.store_local(step_s, st, StoreKind::I64);
            self.b.store_local(trips_s, tc, StoreKind::I64);
            eval_triplets.push(EvalTriplet {
                var: h.var,
                start_s,
                step_s,
                trips_s,
            });
            total_iters = self.b.binop(BinOp::Mul, total_iters, tc);
        }
        (eval_triplets, total_iters)
    }

    fn load_snap_triplets(
        &mut self,
        inner_trips_buf: ValueId,
        oi: ValueId,
        h2: &[HirForallTriplet],
    ) -> (Vec<EvalTriplet>, ValueId) {
        let stride_rec = (h2.len() * 24) as i64;
        let base_off = self.b.binop_imm(BinOp::Mul, oi, stride_rec);
        let rec_p = self.b.binop(BinOp::Add, inner_trips_buf, base_off);
        let mut out = Vec::with_capacity(h2.len());
        let mut itot = self.b.imm(1);
        for (d, h) in h2.iter().enumerate() {
            let p0 = self.b.binop_imm(BinOp::Add, rec_p, (d * 24) as i64);
            let p1 = self.b.binop_imm(BinOp::Add, p0, 8);
            let p2 = self.b.binop_imm(BinOp::Add, p0, 16);
            let s = self.b.load(p0, LoadKind::I64);
            let st = self.b.load(p1, LoadKind::I64);
            let tc = self.b.load(p2, LoadKind::I64);
            let start_s = self.b.alloc_synthetic_local();
            let step_s = self.b.alloc_synthetic_local();
            let trips_s = self.b.alloc_synthetic_local();
            self.b.store_local(start_s, s, StoreKind::I64);
            self.b.store_local(step_s, st, StoreKind::I64);
            self.b.store_local(trips_s, tc, StoreKind::I64);
            out.push(EvalTriplet {
                var: h.var,
                start_s,
                step_s,
                trips_s,
            });
            itot = self.b.binop(BinOp::Mul, itot, tc);
        }
        (out, itot)
    }

    fn lower_forall_scalar_assign(
        &mut self,
        lhs: &HirExpr,
        rhs: &HirExpr,
        max_iters: ValueId,
        run_gather: impl FnOnce(&mut Self, &mut dyn FnMut(&mut Self)),
    ) {
        let lbase = lhs.ty.base;
        let raw_esz = self.m.hir.types.base_size_of(lbase) as i64;
        let esz = raw_esz.max(1);
        let esz_v = self.b.imm(esz);
        let alloc_lhs = self.is_expr_allocatable(lhs) && lbase != BaseType::Procedure;
        let ptr_bytes = self.b.binop_imm(BinOp::Mul, max_iters, 8);
        let val_bytes = self.b.binop(BinOp::Mul, max_iters, esz_v);
        let ptrs_buf = self.emit_malloc(ptr_bytes);
        let vals_buf = self.emit_alloc_buf(val_bytes, lbase);
        let cnt_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(cnt_s, z, StoreKind::I64);
        let clen = lbase.is_character().then(|| self.b.imm(raw_esz));

        let mut gather_one = |this: &mut Self| {
            let sp = this.save_alloca_stack();
            let rv = this.eval_expr(rhs);
            let rv = this.coerce_rval_base(rv, rhs.ty.base, lbase);
            let lp = if alloc_lhs {
                this.eval_slot_addr(lhs)
            } else if lbase.is_character() {
                match this.eval_expr(lhs) {
                    RVal::Char { ptr, .. } => ptr,
                    _ => this.b.imm(0),
                }
            } else {
                this.eval_lvalue_ptr(lhs)
            };
            let idx = this.b.load_local(cnt_s, LoadKind::I64);
            let poff = this.b.binop_imm(BinOp::Mul, idx, 8);
            let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
            this.b.store(pslot, lp, StoreKind::I64);
            let voff = this.b.binop(BinOp::Mul, idx, esz_v);
            let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
            this.store_rval_to_ptr(vslot, &rv, lbase, clen);
            this.emit_cleanup_scalar_rval(&rv);
            let ni = this.b.binop_imm(BinOp::Add, idx, 1);
            this.b.store_local(cnt_s, ni, StoreKind::I64);
            this.restore_alloca_stack(sp);
        };
        run_gather(self, &mut gather_one);

        let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
        let alloc_esz = self.b.imm(esz.max(8));
        emit_scatter_loop(self, total_cnt, |this, kv| {
            let poff = this.b.binop_imm(BinOp::Mul, kv, 8);
            let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
            let raw_dst = this.b.load(pslot, LoadKind::I64);
            let dst = if alloc_lhs {
                this.ensure_alloc_ptr_at_slot(raw_dst, alloc_esz)
            } else {
                raw_dst
            };
            let voff = this.b.binop(BinOp::Mul, kv, esz_v);
            let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
            let rv = this.load_rval_from_ptr(vslot, lbase, clen);
            this.store_rval_to_ptr(dst, &rv, lbase, clen);
        });

        self.emit_free(ptrs_buf);
        self.emit_free_flat_derived_buf(vals_buf, total_cnt, lbase);
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_forall_where_temp_rhs(
        &mut self,
        tdesc: ValueId,
        lbase: BaseType,
        l_esz: ValueId,
        rhs: &HirExpr,
        mdesc: ValueId,
        mlk: LoadKind,
        rank: usize,
    ) {
        if rhs.ty.is_scalar() {
            let rv = self.eval_expr(rhs);
            let rv = self.coerce_rval_base(rv, rhs.ty.base, lbase);
            self.emit_array_zip2(tdesc, mdesc, rank, |t2, lp, mp| {
                let mv = t2.b.load(mp, mlk);
                let d_bb = t2.b.new_block();
                let s_bb = t2.b.new_block();
                t2.b.branch_nonzero(mv, d_bb, s_bb);
                t2.b.switch_to(d_bb);
                t2.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                t2.b.jmp(s_bb);
                t2.b.switch_to(s_bb);
            });
            self.emit_cleanup_scalar_rval(&rv);
        } else if self.is_lazy_where_expr(rhs, rank) {
            self.lower_masked_lazy_rhs(tdesc, lbase, l_esz, rhs, mdesc, mlk, rank);
        } else if let RVal::Array {
            desc_ptr: rdesc,
            owned_buf: rown,
        } = self.eval_where_expr(rhs, Some((mdesc, mlk)))
        {
            let rbase = rhs.ty.base;
            let r_esz = self.load_desc_elem_size(rdesc);
            self.emit_array_zip3(tdesc, rdesc, mdesc, rank, |t2, lp, rp, mp| {
                let mv = t2.b.load(mp, mlk);
                let d_bb = t2.b.new_block();
                let s_bb = t2.b.new_block();
                t2.b.branch_nonzero(mv, d_bb, s_bb);
                t2.b.switch_to(d_bb);
                let rv = t2.load_rval_from_ptr(rp, rbase, Some(r_esz));
                let rv = t2.coerce_rval_base(rv, rbase, lbase);
                t2.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                t2.b.jmp(s_bb);
                t2.b.switch_to(s_bb);
            });
            if let Some(ob) = rown {
                self.emit_free_array_temp(rdesc, ob, &rhs.ty);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_forall_where_nested(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        wm: &HirExpr,
        then_body: &[HirStmt],
        else_wheres: &[(Option<HirExpr>, Vec<HirStmt>)],
        outer_descs: Option<ValueId>,
    ) {
        let rank = wm.ty.rank();
        let mbase = wm.ty.base;
        let (mlk, _, _, _, _) = load_store_for_scalar(mbase);
        let dsz = desc_size_bytes(rank) as i64;
        let descs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, dsz);
        let cur_descs = self.emit_malloc(descs_bytes);
        let rem_descs = self.emit_malloc(descs_bytes);
        let wcnt_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(wcnt_s, z, StoreKind::I64);
        emit_forall_space_action(self, space, &mut |this| {
            let sp = this.save_alloca_stack();
            let k = this.b.load_local(wcnt_s, LoadKind::I64);
            let off = this.b.binop_imm(BinOp::Mul, k, dsz);
            let outer_md = outer_descs.map(|od| this.b.binop(BinOp::Add, od, off));
            let pair = if let Some(omd) = outer_md
                && this.is_lazy_where_expr(wm, rank)
            {
                let (cd, _) = this.alloc_zero_temp_array(omd, rank, BaseType::LOGICAL4);
                let (rd, _) = this.alloc_zero_temp_array(omd, rank, BaseType::LOGICAL4);
                let log4_esz = this.b.imm(4);
                this.lower_masked_lazy_rhs(
                    cd,
                    BaseType::LOGICAL4,
                    log4_esz,
                    wm,
                    omd,
                    LoadKind::I32,
                    rank,
                );
                this.emit_array_zip3(cd, rd, omd, rank, |t2, cp, rp, op| {
                    let cv = t2.b.load(cp, LoadKind::I32);
                    let ov = t2.b.load(op, LoadKind::I32);
                    let cb = t2.b.binop_imm(BinOp::Ne, cv, 0);
                    let not_c = t2.b.binop_imm(BinOp::Eq, cv, 0);
                    let ob = t2.b.binop_imm(BinOp::Ne, ov, 0);
                    let rem = t2.b.binop(BinOp::And, ob, not_c);
                    t2.b.store(cp, cb, StoreKind::I32);
                    t2.b.store(rp, rem, StoreKind::I32);
                });
                Some((cd, rd))
            } else {
                let om_arg = outer_md.map(|omd| (omd, LoadKind::I32));
                if let RVal::Array {
                    desc_ptr: md,
                    owned_buf: mo,
                } = this.eval_where_expr(wm, om_arg)
                {
                    let (cd, _) = this.alloc_zero_temp_array(md, rank, BaseType::LOGICAL4);
                    let (rd, _) = this.alloc_zero_temp_array(md, rank, BaseType::LOGICAL4);
                    if let Some(omd) = outer_md {
                        this.emit_array_zip3(cd, md, omd, rank, |t2, cp, mp, op| {
                            let mv = t2.b.load(mp, mlk);
                            let ov = t2.b.load(op, LoadKind::I32);
                            let mb = t2.b.binop_imm(BinOp::Ne, mv, 0);
                            let ob = t2.b.binop_imm(BinOp::Ne, ov, 0);
                            let both = t2.b.binop(BinOp::And, mb, ob);
                            t2.b.store(cp, both, StoreKind::I32);
                        });
                        this.emit_array_zip3(rd, cd, omd, rank, |t2, rp, cp, op| {
                            let cv = t2.b.load(cp, LoadKind::I32);
                            let ov = t2.b.load(op, LoadKind::I32);
                            let not_c = t2.b.binop_imm(BinOp::Eq, cv, 0);
                            let ob = t2.b.binop_imm(BinOp::Ne, ov, 0);
                            let rem = t2.b.binop(BinOp::And, ob, not_c);
                            t2.b.store(rp, rem, StoreKind::I32);
                        });
                    } else {
                        this.emit_array_zip3(cd, rd, md, rank, |t2, cp, rp, mp| {
                            let mv = t2.b.load(mp, mlk);
                            let mb = t2.b.binop_imm(BinOp::Ne, mv, 0);
                            let not_m = t2.b.binop_imm(BinOp::Eq, mv, 0);
                            t2.b.store(cp, mb, StoreKind::I32);
                            t2.b.store(rp, not_m, StoreKind::I32);
                        });
                    }
                    if let Some(ob) = mo {
                        this.emit_free(ob);
                    }
                    Some((cd, rd))
                } else {
                    None
                }
            };
            if let Some((cd, rd)) = pair {
                let cdst = this.b.binop(BinOp::Add, cur_descs, off);
                let rdst = this.b.binop(BinOp::Add, rem_descs, off);
                this.b.mcpy(cdst, cd, dsz, 8);
                this.b.mcpy(rdst, rd, dsz, 8);
                let nk = this.b.binop_imm(BinOp::Add, k, 1);
                this.b.store_local(wcnt_s, nk, StoreKind::I64);
            }
            this.restore_alloca_stack(sp);
        });
        let total_w = self.b.load_local(wcnt_s, LoadKind::I64);

        self.lower_forall_where_branch_stmts(space, total_iters, cur_descs, rank, then_body);

        for (ew_mask, ew_body) in else_wheres {
            let ek_s = self.b.alloc_synthetic_local();
            self.b.store_local(ek_s, z, StoreKind::I64);
            emit_forall_space_action(self, space, &mut |this| {
                let sp = this.save_alloca_stack();
                let k = this.b.load_local(ek_s, LoadKind::I64);
                let off = this.b.binop_imm(BinOp::Mul, k, dsz);
                let cur_md = this.b.binop(BinOp::Add, cur_descs, off);
                let rem_md = this.b.binop(BinOp::Add, rem_descs, off);
                if let Some(em) = ew_mask {
                    if this.is_lazy_where_expr(em, rank) {
                        this.emit_array_foreach(cur_md, rank, |t2, cp| {
                            let z0 = t2.b.imm(0);
                            t2.b.store(cp, z0, StoreKind::I32);
                        });
                        let log4_esz = this.b.imm(4);
                        this.lower_masked_lazy_rhs(
                            cur_md,
                            BaseType::LOGICAL4,
                            log4_esz,
                            em,
                            rem_md,
                            LoadKind::I32,
                            rank,
                        );
                    } else if let RVal::Array {
                        desc_ptr: ed,
                        owned_buf: eo,
                    } = this.eval_where_expr(em, Some((rem_md, LoadKind::I32)))
                    {
                        let (elk, _, _, _, _) = load_store_for_scalar(em.ty.base);
                        this.emit_array_zip3(cur_md, ed, rem_md, rank, |t2, cp, ep, rp| {
                            let ev = t2.b.load(ep, elk);
                            let rv = t2.b.load(rp, LoadKind::I32);
                            let eb = t2.b.binop_imm(BinOp::Ne, ev, 0);
                            let take = t2.b.binop(BinOp::And, eb, rv);
                            t2.b.store(cp, take, StoreKind::I32);
                        });
                        if let Some(ob) = eo {
                            this.emit_free(ob);
                        }
                    } else {
                        this.emit_array_foreach(cur_md, rank, |t2, cp| {
                            let z0 = t2.b.imm(0);
                            t2.b.store(cp, z0, StoreKind::I32);
                        });
                    }
                    this.emit_array_zip2(rem_md, cur_md, rank, |t2, rp, cp| {
                        let rv = t2.b.load(rp, LoadKind::I32);
                        let cv = t2.b.load(cp, LoadKind::I32);
                        let not_c = t2.b.binop_imm(BinOp::Eq, cv, 0);
                        let nr = t2.b.binop(BinOp::And, rv, not_c);
                        t2.b.store(rp, nr, StoreKind::I32);
                    });
                } else {
                    this.emit_array_zip2(cur_md, rem_md, rank, |t2, cp, rp| {
                        let rv = t2.b.load(rp, LoadKind::I32);
                        t2.b.store(cp, rv, StoreKind::I32);
                        let z0 = t2.b.imm(0);
                        t2.b.store(rp, z0, StoreKind::I32);
                    });
                }
                let nk = this.b.binop_imm(BinOp::Add, k, 1);
                this.b.store_local(ek_s, nk, StoreKind::I64);
                this.restore_alloca_stack(sp);
            });

            self.lower_forall_where_branch_stmts(space, total_iters, cur_descs, rank, ew_body);
        }

        emit_scatter_loop(self, total_w, |this, kv| {
            let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
            let cd = this.b.binop(BinOp::Add, cur_descs, moff);
            let rd = this.b.binop(BinOp::Add, rem_descs, moff);
            let cb = this.b.load(cd, LoadKind::I64);
            let rb = this.b.load(rd, LoadKind::I64);
            this.emit_free(cb);
            this.emit_free(rb);
        });
        self.emit_free(cur_descs);
        self.emit_free(rem_descs);
    }

    fn materialize_vector_section_ptrs(
        &mut self,
        vm: &VecSubMatch<'_>,
    ) -> Option<(ValueId, ValueId, ValueId)> {
        let sec = self.prepare_vector_section(vm, false)?;
        let mut n_k = self.b.imm(1);
        for dim in &sec.dims {
            n_k = self.b.binop(BinOp::Mul, n_k, dim.ext());
        }
        let pbytes = self.b.binop_imm(BinOp::Mul, n_k, 8);
        let ptrs_k = self.emit_malloc(pbytes);
        let j_s = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        self.b.store_local(j_s, z0, StoreKind::I64);
        let l_esz = sec.esz;
        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |t, elem_ptr| {
            let j = t.b.load_local(j_s, LoadKind::I64);
            let off = t.b.binop_imm(BinOp::Mul, j, 8);
            let slot = t.b.binop(BinOp::Add, ptrs_k, off);
            t.b.store(slot, elem_ptr, StoreKind::I64);
            let nj = t.b.binop_imm(BinOp::Add, j, 1);
            t.b.store_local(j_s, nj, StoreKind::I64);
        });
        self.free_vector_section(sec);
        Some((ptrs_k, n_k, l_esz))
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_forall_where_branch_stmts(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        cur_descs: ValueId,
        rank: usize,
        stmts: &[HirStmt],
    ) {
        let dsz = desc_size_bytes(rank) as i64;
        let z = self.b.imm(0);
        for wst in stmts {
            if let HirStmtKind::Assign { lhs, rhs } = &wst.kind
                && lhs.ty.is_array()
                && lhs.ty.rank() == rank
            {
                let lbase = lhs.ty.base;
                if let Some(vm) = self.find_vector_subscript(lhs) {
                    let rec_sz = 24 + dsz;
                    let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
                    let recs = self.emit_malloc(recs_bytes);
                    let rcnt_s = self.b.alloc_synthetic_local();
                    self.b.store_local(rcnt_s, z, StoreKind::I64);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let k = this.b.load_local(rcnt_s, LoadKind::I64);
                        let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                        let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                        let Some((ptrs_k, n_k, l_esz)) = this.materialize_vector_section_ptrs(&vm)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };

                        let (tdesc, _tbuf) = this.alloc_temp_array_like_esz(
                            mdesc,
                            rank,
                            l_esz,
                            this.m.hir.types.type_has_allocatable(&lhs.ty),
                        );
                        this.fill_forall_where_temp_rhs(
                            tdesc,
                            lbase,
                            l_esz,
                            rhs,
                            mdesc,
                            LoadKind::I32,
                            rank,
                        );
                        let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
                        let r0 = this.b.binop(BinOp::Add, recs, roff);
                        let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                        let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                        let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                        this.b.store(r0, ptrs_k, StoreKind::I64);
                        this.b.store(r1, n_k, StoreKind::I64);
                        this.b.store(r2, l_esz, StoreKind::I64);
                        this.b.mcpy(r3, tdesc, dsz, 8);
                        let nk = this.b.binop_imm(BinOp::Add, k, 1);
                        this.b.store_local(rcnt_s, nk, StoreKind::I64);
                        this.restore_alloca_stack(sp);
                    });
                    let rcnt = self.b.load_local(rcnt_s, LoadKind::I64);
                    emit_scatter_loop(self, rcnt, |this, kv| {
                        let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                        let mbase = this.b.load(mdesc, LoadKind::I64);
                        let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
                        let r0 = this.b.binop(BinOp::Add, recs, roff);
                        let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                        let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                        let tdesc = this.b.binop_imm(BinOp::Add, r0, 24);
                        let ptrs_k = this.b.load(r0, LoadKind::I64);
                        let n_k = this.b.load(r1, LoadKind::I64);
                        let l_esz = this.b.load(r2, LoadKind::I64);
                        let tbase = this.b.load(tdesc, LoadKind::I64);
                        emit_scatter_loop(this, n_k, |t2, jv| {
                            let mo = t2.b.binop_imm(BinOp::Mul, jv, 4);
                            let mp = t2.b.binop(BinOp::Add, mbase, mo);
                            let mv = t2.b.load(mp, LoadKind::I32);
                            let d_bb = t2.b.new_block();
                            let s_bb = t2.b.new_block();
                            t2.b.branch_nonzero(mv, d_bb, s_bb);
                            t2.b.switch_to(d_bb);
                            let po = t2.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t2.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t2.b.load(ps, LoadKind::I64);
                            let to = t2.b.binop(BinOp::Mul, jv, l_esz);
                            let rp = t2.b.binop(BinOp::Add, tbase, to);
                            let rv = t2.load_rval_from_ptr(rp, lbase, Some(l_esz));
                            t2.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                            t2.b.jmp(s_bb);
                            t2.b.switch_to(s_bb);
                        });
                        this.emit_free_array_temp(tdesc, tbase, &lhs.ty);
                        this.emit_free(ptrs_k);
                    });
                    self.emit_free(recs);
                    continue;
                }

                let rec_sz = dsz * 2;
                let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
                let recs = self.emit_malloc(recs_bytes);
                let rcnt_s = self.b.alloc_synthetic_local();
                self.b.store_local(rcnt_s, z, StoreKind::I64);
                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let k = this.b.load_local(rcnt_s, LoadKind::I64);
                    let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                    let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                    if let RVal::Array {
                        desc_ptr: ldesc,
                        owned_buf: lown,
                    } = this.eval_expr(lhs)
                    {
                        let l_esz = this.load_desc_elem_size(ldesc);
                        let (tdesc, _tbuf) = this.alloc_temp_array_like_esz(
                            ldesc,
                            rank,
                            l_esz,
                            this.m.hir.types.type_has_allocatable(&lhs.ty),
                        );
                        this.fill_forall_where_temp_rhs(
                            tdesc,
                            lbase,
                            l_esz,
                            rhs,
                            mdesc,
                            LoadKind::I32,
                            rank,
                        );
                        let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
                        let slot0 = this.b.binop(BinOp::Add, recs, roff);
                        let slot1 = this.b.binop_imm(BinOp::Add, slot0, dsz);
                        this.b.mcpy(slot0, ldesc, dsz, 8);
                        this.b.mcpy(slot1, tdesc, dsz, 8);
                        if let Some(ob) = lown {
                            this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                        }
                        let nk = this.b.binop_imm(BinOp::Add, k, 1);
                        this.b.store_local(rcnt_s, nk, StoreKind::I64);
                    }
                    this.restore_alloca_stack(sp);
                });
                let rcnt = self.b.load_local(rcnt_s, LoadKind::I64);
                emit_scatter_loop(self, rcnt, |this, kv| {
                    let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                    let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                    let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
                    let ldesc = this.b.binop(BinOp::Add, recs, roff);
                    let tdesc = this.b.binop_imm(BinOp::Add, ldesc, dsz);
                    let l_esz = this.load_desc_elem_size(ldesc);
                    this.emit_array_zip3(ldesc, tdesc, mdesc, rank, |t2, lp, rp, mp| {
                        let mv = t2.b.load(mp, LoadKind::I32);
                        let d_bb = t2.b.new_block();
                        let s_bb = t2.b.new_block();
                        t2.b.branch_nonzero(mv, d_bb, s_bb);
                        t2.b.switch_to(d_bb);
                        let rv = t2.load_rval_from_ptr(rp, lbase, Some(l_esz));
                        t2.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        t2.b.jmp(s_bb);
                        t2.b.switch_to(s_bb);
                    });
                    let tb = this.b.load(tdesc, LoadKind::I64);
                    this.emit_free_array_temp(tdesc, tb, &lhs.ty);
                });
                self.emit_free(recs);
            } else if let HirStmtKind::Where {
                mask: inner_m,
                then_body: inner_then,
                else_wheres: inner_ew,
            } = &wst.kind
                && inner_m.ty.rank() == rank
            {
                self.lower_forall_where_nested(
                    space,
                    total_iters,
                    inner_m,
                    inner_then,
                    inner_ew,
                    Some(cur_descs),
                );
            } else if let HirStmtKind::Call {
                callee,
                args,
                is_elemental: true,
                ..
            } = &wst.kind
                && args.len() == 2
            {
                self.lower_forall_defined_assign(
                    space,
                    total_iters,
                    callee,
                    args,
                    true,
                    Some((cur_descs, rank)),
                );
            } else {
                let rcnt_s = self.b.alloc_synthetic_local();
                self.b.store_local(rcnt_s, z, StoreKind::I64);
                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let k = this.b.load_local(rcnt_s, LoadKind::I64);
                    let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                    let mdesc = this.b.binop(BinOp::Add, cur_descs, moff);
                    this.lower_masked_stmt(wst, mdesc, BaseType::LOGICAL4, rank);
                    let nk = this.b.binop_imm(BinOp::Add, k, 1);
                    this.b.store_local(rcnt_s, nk, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });
            }
        }
    }

    fn lower_forall_defined_assign(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        callee: &HirCallee,
        args: &[HirCallArg],
        is_elemental: bool,
        mask_descs: Option<(ValueId, usize)>,
    ) {
        let [
            HirCallArg::Expr {
                expr: lhs,
                pass_as_descriptor: l_pad,
                pass_char_len: l_pcl,
                ..
            },
            HirCallArg::Expr {
                expr: rhs,
                pass_by_value: r_pbv,
                is_value: r_iv,
                pass_as_descriptor: r_pad,
                pass_char_len: r_pcl,
                force_copy: r_fc,
                formal_is_opt_non_ap: r_opt_non_ap,
                formal_is_pointer: r_fptr,
                ..
            },
        ] = args
        else {
            return;
        };
        let rbase = rhs.ty.base;
        let z = self.b.imm(0);
        let rhs_is_null = is_null_intrinsic_expr(rhs);
        let rhs_is_ap = self.is_allocatable_or_pointer_expr(rhs);
        let rhs_opt_pres = if !*r_fc
            && let HirExprKind::Local(lid) = &rhs.kind
            && self.is_optional_param_local(*lid)
        {
            Some(self.opt_local_present_val(*lid))
        } else {
            None
        };

        // Case 1: elemental array defined assignment (with optional WHERE mask).
        if lhs.ty.is_array() && (is_elemental || mask_descs.is_some()) {
            let rank = lhs.ty.rank();
            let dsz = desc_size_bytes(rank) as i64;
            let lhs_vec = self.find_vector_subscript(lhs);
            let lhs_rec_sz: i64 = if lhs_vec.is_some() { 24 } else { dsz };
            let rhs_rec_sz: i64 = if rhs.ty.is_array() {
                dsz + 8
            } else if rbase.is_character() {
                16
            } else {
                8
            };
            let rec_sz = lhs_rec_sz + rhs_rec_sz;
            let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
            let recs = self.emit_malloc(recs_bytes);
            let val_esz = self.m.hir.types.base_size_of(rbase).max(1) as i64;
            let vals_buf = (rhs.ty.is_scalar() && !rbase.is_character()).then(|| {
                let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
                self.emit_alloc_buf(vb, rbase)
            });
            let cnt_s = self.b.alloc_synthetic_local();
            self.b.store_local(cnt_s, z, StoreKind::I64);

            emit_forall_space_action(self, space, &mut |this| {
                let sp = this.save_alloca_stack();
                let k = this.b.load_local(cnt_s, LoadKind::I64);
                let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
                let slot0 = this.b.binop(BinOp::Add, recs, roff);
                let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);

                let vec_ptrs_to_abort = if let Some(ref vm) = lhs_vec {
                    let Some((ptrs_k, n_k, l_esz)) = this.materialize_vector_section_ptrs(vm)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let p1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                    let p2 = this.b.binop_imm(BinOp::Add, slot0, 16);
                    this.b.store(slot0, ptrs_k, StoreKind::I64);
                    this.b.store(p1, n_k, StoreKind::I64);
                    this.b.store(p2, l_esz, StoreKind::I64);
                    Some(ptrs_k)
                } else {
                    let RVal::Array {
                        desc_ptr: ldesc,
                        owned_buf: lown,
                    } = this.eval_expr(lhs)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    this.b.mcpy(slot0, ldesc, dsz, 8);
                    if let Some(ob) = lown {
                        this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                    }
                    None
                };

                if rhs.ty.is_array() {
                    let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, dsz);
                    this.b.mzero(slot1, dsz, 8);
                    this.b.store(rbuf_p, z, StoreKind::I64);
                    if !rhs_is_null {
                        let opt_done_bb = rhs_opt_pres.map(|pv| {
                            let pres_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(pv, pres_bb, done_bb);
                            this.b.switch_to(pres_bb);
                            done_bb
                        });
                        let eval_r = if let Some((cd, _)) = mask_descs {
                            let moff = this.b.binop_imm(BinOp::Mul, k, dsz);
                            let mdesc = this.b.binop(BinOp::Add, cd, moff);
                            this.eval_where_expr(rhs, Some((mdesc, LoadKind::I32)))
                        } else {
                            this.eval_expr(rhs)
                        };
                        let RVal::Array {
                            desc_ptr: rdesc,
                            owned_buf: rown,
                        } = eval_r
                        else {
                            if let Some(vp) = vec_ptrs_to_abort {
                                this.emit_free(vp);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        if rhs_is_ap {
                            let bp = this.b.load(rdesc, LoadKind::I64);
                            let alloc_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(bp, alloc_bb, done_bb);
                            this.b.switch_to(alloc_bb);
                            let (tdesc, tbuf) = if let Some(ob) = rown {
                                (rdesc, ob)
                            } else {
                                this.clone_array_to_temp(rdesc, rank, rbase)
                            };
                            this.b.mcpy(slot1, tdesc, dsz, 8);
                            this.b.store(rbuf_p, tbuf, StoreKind::I64);
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        } else {
                            let (tdesc, tbuf) = if let Some(ob) = rown {
                                (rdesc, ob)
                            } else {
                                this.clone_array_to_temp(rdesc, rank, rbase)
                            };
                            this.b.mcpy(slot1, tdesc, dsz, 8);
                            this.b.store(rbuf_p, tbuf, StoreKind::I64);
                        }
                        if let Some(done_bb) = opt_done_bb {
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        }
                    }
                } else if rbase.is_character() {
                    let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                    this.b.store(slot1, z, StoreKind::I64);
                    this.b.store(r1, z, StoreKind::I64);
                    if !rhs_is_null {
                        let opt_done_bb = rhs_opt_pres.map(|pv| {
                            let pres_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(pv, pres_bb, done_bb);
                            this.b.switch_to(pres_bb);
                            done_bb
                        });
                        let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                            if let Some(vp) = vec_ptrs_to_abort {
                                this.emit_free(vp);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        this.b.store(slot1, tbuf, StoreKind::I64);
                        this.b.store(r1, sl_c, StoreKind::I64);
                        if let Some(done_bb) = opt_done_bb {
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        }
                    }
                } else if let Some(vbuf) = vals_buf {
                    this.b.store(slot1, z, StoreKind::I64);
                    let voff = this.b.binop_imm(BinOp::Mul, k, val_esz);
                    let vptr = this.b.binop(BinOp::Add, vbuf, voff);
                    if !rhs_is_null {
                        let opt_done_bb = rhs_opt_pres.map(|pv| {
                            let pres_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(pv, pres_bb, done_bb);
                            this.b.switch_to(pres_bb);
                            done_bb
                        });
                        if rhs_is_ap {
                            let (p, own_b) = this.eval_expr_addr_or_spill_owned(rhs);
                            let copy_bb = this.b.new_block();
                            let done_bb = this.b.new_block();
                            this.b.branch_nonzero(p, copy_bb, done_bb);
                            this.b.switch_to(copy_bb);
                            let rv = this.load_rval_from_ptr(p, rbase, None);
                            this.store_rval_to_ptr(vptr, &rv, rbase, None);
                            let one = this.b.imm(1);
                            this.b.store(slot1, one, StoreKind::I64);
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                            if let Some((op, odid)) = own_b {
                                this.emit_dealloc_derived_if_nonnull(op, odid);
                            }
                        } else {
                            let rv = this.eval_expr(rhs);
                            this.store_rval_to_ptr(vptr, &rv, rbase, None);
                            this.emit_cleanup_scalar_rval(&rv);
                            let one = this.b.imm(1);
                            this.b.store(slot1, one, StoreKind::I64);
                        }
                        if let Some(done_bb) = opt_done_bb {
                            this.b.jmp(done_bb);
                            this.b.switch_to(done_bb);
                        }
                    }
                }

                let nk = this.b.binop_imm(BinOp::Add, k, 1);
                this.b.store_local(cnt_s, nk, StoreKind::I64);
                this.restore_alloca_stack(sp);
            });

            let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
            emit_scatter_loop(self, total_cnt, |this, kv| {
                let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
                let slot0 = this.b.binop(BinOp::Add, recs, roff);
                let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);
                let mdesc_opt = mask_descs.map(|(cd, _)| {
                    let moff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                    this.b.binop(BinOp::Add, cd, moff)
                });
                let (s_rp, s_rcl) = if rhs.ty.is_scalar() {
                    if rbase.is_character() {
                        let p = this.b.load(slot1, LoadKind::I64);
                        let lp = this.b.binop_imm(BinOp::Add, slot1, 8);
                        let l = this.b.load(lp, LoadKind::I64);
                        (p, (*r_pcl).then_some(l))
                    } else {
                        let pres = this.b.load(slot1, LoadKind::I64);
                        let voff = this.b.binop_imm(BinOp::Mul, kv, val_esz);
                        let p = this.b.binop(BinOp::Add, vals_buf.unwrap(), voff);
                        let eff_p = this.b.binop(BinOp::Mul, p, pres);
                        (eff_p, None)
                    }
                } else {
                    (z, None)
                };

                if lhs_vec.is_some() {
                    let ptrs_k = this.b.load(slot0, LoadKind::I64);
                    let p1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                    let p2 = this.b.binop_imm(BinOp::Add, slot0, 16);
                    let n_k = this.b.load(p1, LoadKind::I64);
                    let l_esz = this.b.load(p2, LoadKind::I64);
                    let lcl = (*l_pcl).then_some(l_esz);
                    let j_s = this.b.alloc_synthetic_local();
                    this.b.store_local(j_s, z, StoreKind::I64);
                    if rhs.ty.is_array() {
                        let r_esz = this.load_desc_elem_size(slot1);
                        let rcl = (*r_pcl).then_some(r_esz);
                        let r_bp = this.b.load(slot1, LoadKind::I64);
                        let pres_bb = this.b.new_block();
                        let abs_bb = this.b.new_block();
                        let done_vec_bb = this.b.new_block();
                        this.b.branch_nonzero(r_bp, pres_bb, abs_bb);
                        this.b.switch_to(pres_bb);
                        if let Some(mdesc) = mdesc_opt {
                            this.emit_array_zip2(slot1, mdesc, rank, |t2, rp, mp| {
                                let j = t2.b.load_local(j_s, LoadKind::I64);
                                let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                                t2.b.store_local(j_s, nj, StoreKind::I64);
                                let mv = t2.b.load(mp, LoadKind::I32);
                                let d_bb = t2.b.new_block();
                                let s_bb = t2.b.new_block();
                                t2.b.branch_nonzero(mv, d_bb, s_bb);
                                t2.b.switch_to(d_bb);
                                let sp = t2.save_alloca_stack();
                                let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                                t2.b.jmp(s_bb);
                                t2.b.switch_to(s_bb);
                            });
                        } else {
                            this.emit_array_foreach(slot1, rank, |t2, rp| {
                                let sp = t2.save_alloca_stack();
                                let j = t2.b.load_local(j_s, LoadKind::I64);
                                let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                                t2.b.store_local(j_s, nj, StoreKind::I64);
                                let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                            });
                        }
                        this.b.jmp(done_vec_bb);
                        this.b.switch_to(abs_bb);
                        let abs_rcl = (*r_pcl).then_some(z);
                        if let Some(mdesc) = mdesc_opt {
                            this.emit_array_foreach(mdesc, rank, |t2, mp| {
                                let j = t2.b.load_local(j_s, LoadKind::I64);
                                let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                                t2.b.store_local(j_s, nj, StoreKind::I64);
                                let mv = t2.b.load(mp, LoadKind::I32);
                                let d_bb = t2.b.new_block();
                                let s_bb = t2.b.new_block();
                                t2.b.branch_nonzero(mv, d_bb, s_bb);
                                t2.b.switch_to(d_bb);
                                let sp = t2.save_alloca_stack();
                                let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, z, rbase, *r_pbv, *r_iv, true, abs_rcl,
                                );
                                t2.restore_alloca_stack(sp);
                                t2.b.jmp(s_bb);
                                t2.b.switch_to(s_bb);
                            });
                        } else {
                            emit_scatter_loop(this, n_k, |t2, jv| {
                                let sp = t2.save_alloca_stack();
                                let joff = t2.b.binop_imm(BinOp::Shl, jv, 3);
                                let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                                let lp = t2.b.load(lpp, LoadKind::I64);
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, z, rbase, *r_pbv, *r_iv, true, abs_rcl,
                                );
                                t2.restore_alloca_stack(sp);
                            });
                        }
                        this.b.jmp(done_vec_bb);
                        this.b.switch_to(done_vec_bb);
                    } else if let Some(mdesc) = mdesc_opt {
                        this.emit_array_foreach(mdesc, rank, |t2, mp| {
                            let j = t2.b.load_local(j_s, LoadKind::I64);
                            let nj = t2.b.binop_imm(BinOp::Add, j, 1);
                            t2.b.store_local(j_s, nj, StoreKind::I64);
                            let mv = t2.b.load(mp, LoadKind::I32);
                            let d_bb = t2.b.new_block();
                            let s_bb = t2.b.new_block();
                            t2.b.branch_nonzero(mv, d_bb, s_bb);
                            t2.b.switch_to(d_bb);
                            let sp = t2.save_alloca_stack();
                            let joff = t2.b.binop_imm(BinOp::Shl, j, 3);
                            let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                            let lp = t2.b.load(lpp, LoadKind::I64);
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                            t2.b.jmp(s_bb);
                            t2.b.switch_to(s_bb);
                        });
                    } else {
                        emit_scatter_loop(this, n_k, |t2, jv| {
                            let sp = t2.save_alloca_stack();
                            let joff = t2.b.binop_imm(BinOp::Shl, jv, 3);
                            let lpp = t2.b.binop(BinOp::Add, ptrs_k, joff);
                            let lp = t2.b.load(lpp, LoadKind::I64);
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                        });
                    }
                    this.emit_free(ptrs_k);
                } else {
                    let l_esz = this.load_desc_elem_size(slot0);
                    let lcl = (*l_pcl).then_some(l_esz);
                    if rhs.ty.is_array() {
                        let r_esz = this.load_desc_elem_size(slot1);
                        let rcl = (*r_pcl).then_some(r_esz);
                        if let Some(mdesc) = mdesc_opt {
                            this.emit_array_zip3(slot0, slot1, mdesc, rank, |t2, lp, rp, mp| {
                                let mv = t2.b.load(mp, LoadKind::I32);
                                let d_bb = t2.b.new_block();
                                let s_bb = t2.b.new_block();
                                t2.b.branch_nonzero(mv, d_bb, s_bb);
                                t2.b.switch_to(d_bb);
                                let sp = t2.save_alloca_stack();
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                                t2.b.jmp(s_bb);
                                t2.b.switch_to(s_bb);
                            });
                        } else {
                            this.emit_array_zip2(slot0, slot1, rank, |t2, lp, rp| {
                                let sp = t2.save_alloca_stack();
                                t2.emit_defined_assign_call_raw(
                                    callee, lp, lcl, rp, rbase, *r_pbv, *r_iv, true, rcl,
                                );
                                t2.restore_alloca_stack(sp);
                            });
                        }
                    } else if let Some(mdesc) = mdesc_opt {
                        this.emit_array_zip2(slot0, mdesc, rank, |t2, lp, mp| {
                            let mv = t2.b.load(mp, LoadKind::I32);
                            let d_bb = t2.b.new_block();
                            let s_bb = t2.b.new_block();
                            t2.b.branch_nonzero(mv, d_bb, s_bb);
                            t2.b.switch_to(d_bb);
                            let sp = t2.save_alloca_stack();
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                            t2.b.jmp(s_bb);
                            t2.b.switch_to(s_bb);
                        });
                    } else {
                        this.emit_array_foreach(slot0, rank, |t2, lp| {
                            let sp = t2.save_alloca_stack();
                            t2.emit_defined_assign_call_raw(
                                callee, lp, lcl, s_rp, rbase, *r_pbv, *r_iv, true, s_rcl,
                            );
                            t2.restore_alloca_stack(sp);
                        });
                    }
                }

                if rhs.ty.is_array() {
                    let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, dsz);
                    let tb = this.b.load(rbuf_p, LoadKind::I64);
                    let free_bb = this.b.new_block();
                    let done_bb = this.b.new_block();
                    this.b.branch_nonzero(tb, free_bb, done_bb);
                    this.b.switch_to(free_bb);
                    this.emit_free_array_temp(slot1, tb, &rhs.ty);
                    this.b.jmp(done_bb);
                    this.b.switch_to(done_bb);
                } else if rbase.is_character() {
                    let tb = this.b.load(slot1, LoadKind::I64);
                    this.emit_free(tb);
                } else if let BaseType::Derived(did) = rbase
                    && this.m.hir.types.derived_has_allocatable(did)
                {
                    this.emit_dealloc_derived_if_nonnull(s_rp, did);
                }
            });
            self.emit_free(recs);
            if let Some(vbuf) = vals_buf {
                self.emit_free(vbuf);
            }
            return;
        }

        // Case 2: general non-elemental (or scalar elemental) defined assignment in FORALL.
        let lhs_is_arr = lhs.ty.is_array();
        let rhs_is_arr = rhs.ty.is_array();
        let lrank = lhs.ty.rank();
        let rrank = rhs.ty.rank();
        let lbase = lhs.ty.base;
        let ldsz = if lhs_is_arr {
            desc_size_bytes(lrank) as i64
        } else {
            0
        };
        let rdsz = if rhs_is_arr {
            desc_size_bytes(rrank) as i64
        } else {
            0
        };
        let lhs_is_slot = *l_pad && self.has_allocatable_or_pointer_slot(lhs);
        let lhs_rec_sz: i64 = if !lhs_is_arr {
            16
        } else if lhs_is_slot {
            8
        } else {
            ldsz
        };
        let rhs_rec_sz: i64 = if rhs_is_arr { rdsz + 8 } else { 16 };
        let rec_sz = lhs_rec_sz + rhs_rec_sz;
        let recs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, rec_sz);
        let recs = self.emit_malloc(recs_bytes);
        let val_esz = self.m.hir.types.base_size_of(rbase).max(1) as i64;
        let vals_buf = (!rhs_is_arr && !rbase.is_character()).then(|| {
            let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
            self.emit_alloc_buf(vb, rbase)
        });
        let cnt_s = self.b.alloc_synthetic_local();
        self.b.store_local(cnt_s, z, StoreKind::I64);

        emit_forall_space_action(self, space, &mut |this| {
            let sp = this.save_alloca_stack();
            let k = this.b.load_local(cnt_s, LoadKind::I64);
            let roff = this.b.binop_imm(BinOp::Mul, k, rec_sz);
            let slot0 = this.b.binop(BinOp::Add, recs, roff);
            let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);

            if !lhs_is_arr {
                let (lp, lcl) = if lhs_is_slot {
                    let p = this.eval_slot_addr(lhs);
                    let cl = if *l_pcl {
                        this.eval_descriptor_actual_char_len(lhs, None, Some(p))
                    } else {
                        z
                    };
                    (p, cl)
                } else if lbase.is_character() {
                    let RVal::Char { ptr, len } = this.eval_expr(lhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    (ptr, len)
                } else {
                    (this.eval_lvalue_ptr(lhs), z)
                };
                this.b.store(slot0, lp, StoreKind::I64);
                let l1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                this.b.store(l1, lcl, StoreKind::I64);
            } else if lhs_is_slot {
                let p = this.eval_slot_addr(lhs);
                this.b.store(slot0, p, StoreKind::I64);
            } else {
                let RVal::Array {
                    desc_ptr: ldesc, ..
                } = this.eval_expr(lhs)
                else {
                    this.restore_alloca_stack(sp);
                    return;
                };
                this.b.mcpy(slot0, ldesc, ldsz, 8);
            }

            if rhs_is_arr {
                let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, rdsz);
                this.b.mzero(slot1, rdsz, 8);
                this.b.store(rbuf_p, z, StoreKind::I64);
                if rhs_is_null {
                    if *r_pad {
                        let cl = if let HirExprKind::IntrinsicCall { args: na, .. } = &rhs.kind
                            && let Some(Some(mold)) = na.first()
                            && mold.ty.base.is_character()
                        {
                            this.eval_descriptor_actual_char_len(mold, None, None)
                        } else {
                            this.b.imm(this.elem_size_bytes(rbase))
                        };
                        this.desc_store_i64(slot1, DESC_OFF_ELEM_SIZE, cl);
                    }
                } else {
                    let opt_done_bb = rhs_opt_pres.map(|pv| {
                        let pres_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(pv, pres_bb, done_bb);
                        this.b.switch_to(pres_bb);
                        done_bb
                    });
                    let RVal::Array {
                        desc_ptr: rdesc,
                        owned_buf: rown,
                    } = this.eval_expr(rhs)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    if rhs_is_ap {
                        if *r_pad {
                            let esz_v =
                                this.eval_descriptor_actual_char_len(rhs, Some(rdesc), None);
                            this.desc_store_i64(slot1, DESC_OFF_ELEM_SIZE, esz_v);
                        }
                        let bp = this.b.load(rdesc, LoadKind::I64);
                        let alloc_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(bp, alloc_bb, done_bb);
                        this.b.switch_to(alloc_bb);
                        let (tdesc, tbuf) = if !*r_pad {
                            let cloned = this.clone_array_to_temp(rdesc, rrank, rbase);
                            if let Some(ob) = rown {
                                this.emit_free_array_temp(rdesc, ob, &rhs.ty);
                            }
                            cloned
                        } else if let Some(ob) = rown {
                            (rdesc, ob)
                        } else {
                            this.clone_array_to_temp_preserve_lbounds(rdesc, rrank, rbase)
                        };
                        this.b.mcpy(slot1, tdesc, rdsz, 8);
                        this.b.store(rbuf_p, tbuf, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    } else {
                        let (tdesc, tbuf) = if !*r_pad {
                            let cloned = this.clone_array_to_temp(rdesc, rrank, rbase);
                            if let Some(ob) = rown {
                                this.emit_free_array_temp(rdesc, ob, &rhs.ty);
                            }
                            cloned
                        } else if let Some(ob) = rown {
                            (rdesc, ob)
                        } else {
                            this.clone_array_to_temp_preserve_lbounds(rdesc, rrank, rbase)
                        };
                        this.b.mcpy(slot1, tdesc, rdsz, 8);
                        this.b.store(rbuf_p, tbuf, StoreKind::I64);
                    }
                    if let Some(done_bb) = opt_done_bb {
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    }
                }
            } else if rbase.is_character() {
                let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                this.b.store(slot1, z, StoreKind::I64);
                this.b.store(r1, z, StoreKind::I64);
                if rhs_is_null {
                    let cl = if let HirExprKind::IntrinsicCall { args: na, .. } = &rhs.kind
                        && let Some(Some(mold)) = na.first()
                        && mold.ty.base.is_character()
                    {
                        this.eval_descriptor_actual_char_len(mold, None, None)
                    } else {
                        z
                    };
                    this.b.store(r1, cl, StoreKind::I64);
                } else {
                    let opt_done_bb = rhs_opt_pres.map(|pv| {
                        let pres_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(pv, pres_bb, done_bb);
                        this.b.switch_to(pres_bb);
                        done_bb
                    });
                    let Some((tb, sl)) = this.eval_char_rhs_to_heap(rhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    this.b.store(slot1, tb, StoreKind::I64);
                    this.b.store(r1, sl, StoreKind::I64);
                    if let Some(done_bb) = opt_done_bb {
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    }
                }
            } else if let Some(vbuf) = vals_buf {
                let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                this.b.store(slot1, z, StoreKind::I64);
                this.b.store(r1, z, StoreKind::I64);
                let voff = this.b.binop_imm(BinOp::Mul, k, val_esz);
                let vptr = this.b.binop(BinOp::Add, vbuf, voff);
                if !rhs_is_null {
                    let opt_done_bb = rhs_opt_pres.map(|pv| {
                        let pres_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(pv, pres_bb, done_bb);
                        this.b.switch_to(pres_bb);
                        done_bb
                    });
                    if rhs_is_ap {
                        let (p, own_b) = this.eval_expr_addr_or_spill_owned(rhs);
                        let copy_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(p, copy_bb, done_bb);
                        this.b.switch_to(copy_bb);
                        let rv = this.load_rval_from_ptr(p, rbase, None);
                        this.store_rval_to_ptr(vptr, &rv, rbase, None);
                        let one = this.b.imm(1);
                        this.b.store(slot1, one, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                        if let Some((op, odid)) = own_b {
                            this.emit_dealloc_derived_if_nonnull(op, odid);
                        }
                    } else {
                        let rv = this.eval_expr(rhs);
                        this.store_rval_to_ptr(vptr, &rv, rbase, None);
                        this.emit_cleanup_scalar_rval(&rv);
                        let one = this.b.imm(1);
                        this.b.store(slot1, one, StoreKind::I64);
                    }
                    if let Some(done_bb) = opt_done_bb {
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    }
                }
            }

            let nk = this.b.binop_imm(BinOp::Add, k, 1);
            this.b.store_local(cnt_s, nk, StoreKind::I64);
            this.restore_alloca_stack(sp);
        });

        let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
        emit_scatter_loop(self, total_cnt, |this, kv| {
            let sp = this.save_alloca_stack();
            let roff = this.b.binop_imm(BinOp::Mul, kv, rec_sz);
            let slot0 = this.b.binop(BinOp::Add, recs, roff);
            let slot1 = this.b.binop_imm(BinOp::Add, slot0, lhs_rec_sz);

            let mut lhs_copyback: Option<(ValueId, ValueId, ValueId)> = None;
            let (lp, lcl) = if !lhs_is_arr {
                let p = this.b.load(slot0, LoadKind::I64);
                let l1 = this.b.binop_imm(BinOp::Add, slot0, 8);
                let cl = this.b.load(l1, LoadKind::I64);
                (p, (*l_pcl).then_some(cl))
            } else if lhs_is_slot {
                let dp = this.b.load(slot0, LoadKind::I64);
                (
                    dp,
                    (*l_pcl).then(|| this.eval_descriptor_actual_char_len(lhs, Some(dp), None)),
                )
            } else if *l_pad {
                (slot0, (*l_pcl).then(|| this.load_desc_elem_size(slot0)))
            } else {
                let (cdesc, cbuf) = this.clone_array_to_temp(slot0, lrank, lbase);
                lhs_copyback = Some((slot0, cdesc, cbuf));
                (cbuf, (*l_pcl).then(|| this.load_desc_elem_size(slot0)))
            };

            let (rp, rcl, scalar_vptr, scalar_present) = if rhs_is_arr {
                let p = if *r_pad {
                    if rhs_is_null && !*r_fptr {
                        z
                    } else if *r_opt_non_ap && (rhs_is_ap || rhs_is_null) {
                        let bp = this.b.load(slot1, LoadKind::I64);
                        let nz = this.b.binop_imm(BinOp::Ne, bp, 0);
                        this.b.binop(BinOp::Mul, slot1, nz)
                    } else {
                        slot1
                    }
                } else {
                    this.b.load(slot1, LoadKind::I64)
                };
                (p, (*r_pcl).then(|| this.load_desc_elem_size(slot1)), z, z)
            } else if rbase.is_character() {
                let p = this.b.load(slot1, LoadKind::I64);
                let r1 = this.b.binop_imm(BinOp::Add, slot1, 8);
                let l = this.b.load(r1, LoadKind::I64);
                let rp_arg = if *r_pad {
                    if rhs_is_null && !*r_fptr {
                        z
                    } else {
                        let s = this.b.alloc_synthetic_struct(16, 8);
                        let a = this.b.local_addr(s);
                        this.b.store(a, p, StoreKind::I64);
                        let lp2 = this.b.binop_imm(BinOp::Add, a, 8);
                        this.b.store(lp2, l, StoreKind::I64);
                        a
                    }
                } else {
                    p
                };
                (rp_arg, (*r_pcl).then_some(l), p, p)
            } else {
                let pres = this.b.load(slot1, LoadKind::I64);
                let voff = this.b.binop_imm(BinOp::Mul, kv, val_esz);
                let vptr = this.b.binop(BinOp::Add, vals_buf.unwrap(), voff);
                let eff_p = this.b.binop(BinOp::Mul, vptr, pres);
                let rp_arg = if *r_pad {
                    if rhs_is_null && !*r_fptr {
                        z
                    } else {
                        let s = this.b.alloc_synthetic_struct(16, 8);
                        let a = this.b.local_addr(s);
                        this.b.store(a, eff_p, StoreKind::I64);
                        let lp2 = this.b.binop_imm(BinOp::Add, a, 8);
                        this.b.store(lp2, z, StoreKind::I64);
                        a
                    }
                } else {
                    eff_p
                };
                (rp_arg, None, vptr, pres)
            };

            let rp = if let Some(pv) = rhs_opt_pres {
                let opt_nz = this.b.binop_imm(BinOp::Ne, pv, 0);
                this.b.binop(BinOp::Mul, rp, opt_nz)
            } else {
                rp
            };

            this.emit_defined_assign_call_raw(
                callee,
                lp,
                lcl,
                rp,
                rbase,
                *r_pbv,
                *r_iv,
                !rhs_is_arr,
                rcl,
            );

            if let Some((dst_desc, cdesc, cbuf)) = lhs_copyback {
                let l_esz = lbase
                    .is_character()
                    .then(|| this.load_desc_elem_size(dst_desc));
                this.emit_array_zip2(dst_desc, cdesc, lrank, |t2, dp, cp| {
                    let rv = t2.load_rval_from_ptr(cp, lbase, l_esz);
                    t2.store_rval_to_ptr(dp, &rv, lbase, l_esz);
                });
                this.emit_free_array_temp(cdesc, cbuf, &lhs.ty);
            }

            if rhs_is_arr {
                let rbuf_p = this.b.binop_imm(BinOp::Add, slot1, rdsz);
                let tb = this.b.load(rbuf_p, LoadKind::I64);
                let free_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(tb, free_bb, done_bb);
                this.b.switch_to(free_bb);
                this.emit_free_array_temp(slot1, tb, &rhs.ty);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
            } else if rbase.is_character() {
                let free_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(scalar_vptr, free_bb, done_bb);
                this.b.switch_to(free_bb);
                this.emit_free(scalar_vptr);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
            } else if let BaseType::Derived(did) = rbase
                && this.m.hir.types.derived_has_allocatable(did)
            {
                let free_bb = this.b.new_block();
                let done_bb = this.b.new_block();
                this.b.branch_nonzero(scalar_present, free_bb, done_bb);
                this.b.switch_to(free_bb);
                this.emit_dealloc_derived_components(scalar_vptr, did, 0);
                this.b.jmp(done_bb);
                this.b.switch_to(done_bb);
            }
            this.restore_alloca_stack(sp);
        });
        self.emit_free(recs);
        if let Some(vbuf) = vals_buf {
            self.emit_free(vbuf);
        }
    }

    fn clone_array_to_temp_preserve_lbounds(
        &mut self,
        src_desc: ValueId,
        rank: usize,
        base: BaseType,
    ) -> (ValueId, ValueId) {
        let cloned = self.clone_array_to_temp(src_desc, rank, base);
        for d in 0..rank {
            let lo = self.desc_load_i64(src_desc, desc_dim_lower_off(d));
            self.desc_store_i64(cloned.0, desc_dim_lower_off(d), lo);
        }
        cloned
    }

    fn eval_char_rhs_to_heap(&mut self, rhs: &HirExpr) -> Option<(ValueId, ValueId)> {
        let RVal::Char {
            ptr: sp_r,
            len: sl_r,
        } = self.eval_expr(rhs)
        else {
            return None;
        };
        let sl_c = self.clamp_min_i64(sl_r, 0);
        let out_p_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(out_p_s, z, StoreKind::I64);
        let cp_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(sp_r, cp_bb, done_bb);
        self.b.switch_to(cp_bb);
        let tsz = self.b.binop_imm(BinOp::Add, sl_c, 1);
        let tbuf = self.emit_malloc(tsz);
        let cp_pc = ensure_str_copy(self.m);
        self.b.call(
            cp_pc,
            alloc::vec![tbuf, sl_c, sp_r, sl_c],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        self.b.store_local(out_p_s, tbuf, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        Some((self.b.load_local(out_p_s, LoadKind::I64), sl_c))
    }

    fn lower_forall_body(
        &mut self,
        space: &ForallSpace<'_>,
        total_iters: ValueId,
        body: &[HirStmt],
    ) {
        for st in body {
            if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_scalar()
                && !matches!(
                    lhs.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                self.lower_forall_scalar_assign(lhs, rhs, total_iters, |this, step| {
                    emit_forall_space_action(this, space, step);
                });
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_scalar()
                && matches!(
                    lhs.ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
                )
            {
                let is_def_alloc = matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
                    && self.is_expr_allocatable(lhs);
                let is_dyn_alloc = !is_def_alloc && self.is_expr_allocatable(lhs);
                let rec_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 32);
                let recs_buf = self.emit_malloc(rec_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);
                let cp_pc = ensure_str_copy(self.m);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let (d0, d1) = if is_def_alloc {
                        (this.eval_slot_addr(lhs), this.b.imm(0))
                    } else if is_dyn_alloc {
                        let dl = match &lhs.kind {
                            HirExprKind::Local(lid) => this.eval_local_char_len(*lid),
                            _ => this.b.imm(1),
                        };
                        (this.eval_slot_addr(lhs), dl)
                    } else {
                        match this.eval_expr(lhs) {
                            RVal::Char { ptr, len } => (ptr, len),
                            _ => (this.b.imm(0), this.b.imm(0)),
                        }
                    };
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let off = this.b.binop_imm(BinOp::Mul, idx, 32);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, off);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    this.b.store(r0, d0, StoreKind::I64);
                    this.b.store(r1, d1, StoreKind::I64);
                    this.b.store(r2, tbuf, StoreKind::I64);
                    this.b.store(r3, sl_c, StoreKind::I64);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let off = this.b.binop_imm(BinOp::Mul, kv, 32);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, off);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    let d0 = this.b.load(r0, LoadKind::I64);
                    let d1 = this.b.load(r1, LoadKind::I64);
                    let tbuf = this.b.load(r2, LoadKind::I64);
                    let sl_c = this.b.load(r3, LoadKind::I64);
                    if is_def_alloc {
                        let old_p = this.b.load(d0, LoadKind::I64);
                        let lp = this.b.binop_imm(BinOp::Add, d0, 8);
                        let old_len = this.b.load(lp, LoadKind::I64);
                        let has_old = this.b.binop_imm(BinOp::Ne, old_p, 0);
                        let eq_len = this.b.binop(BinOp::Eq, old_len, sl_c);
                        let reuse = this.b.binop(BinOp::And, has_old, eq_len);
                        let reuse_bb = this.b.new_block();
                        let replace_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(reuse, reuse_bb, replace_bb);
                        this.b.switch_to(reuse_bb);
                        this.b.call(
                            cp_pc,
                            alloc::vec![old_p, sl_c, tbuf, sl_c],
                            4,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        this.emit_free(tbuf);
                        this.b.jmp(done_bb);
                        this.b.switch_to(replace_bb);
                        this.emit_free(old_p);
                        this.b.store(d0, tbuf, StoreKind::I64);
                        this.b.store(lp, sl_c, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                    } else {
                        let dst = if is_dyn_alloc {
                            let asz = this.clamp_min_i64(d1, 1);
                            this.ensure_alloc_ptr_at_slot(d0, asz)
                        } else {
                            d0
                        };
                        this.b.call(
                            cp_pc,
                            alloc::vec![dst, d1, tbuf, sl_c],
                            4,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        this.emit_free(tbuf);
                    }
                });
                self.emit_free(recs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
                && self.is_expr_allocatable(lhs)
                && rhs.ty.is_array()
            {
                let rank = lhs.ty.rank();
                let dsz = desc_size_bytes(rank) as i64;
                let ptr_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 8);
                let desc_bytes = self.b.binop_imm(BinOp::Mul, total_iters, dsz);
                let lhs_slots_buf = self.emit_malloc(ptr_bytes);
                let new_descs_buf = self.emit_malloc(desc_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                let eff_rhs = Self::unwrap_outer_assign_cast(rhs, lhs.ty.base);
                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let lhs_desc = this.eval_slot_addr(lhs);
                    let RVal::Array {
                        desc_ptr: rdesc,
                        owned_buf: rown,
                    } = this.eval_expr(eff_rhs)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let new_desc = this.build_reallocated_desc(
                        lhs,
                        lhs_desc,
                        rdesc,
                        eff_rhs.ty.base,
                        matches!(eff_rhs.kind, HirExprKind::Call { .. }),
                    );
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let poff = this.b.binop_imm(BinOp::Mul, idx, 8);
                    let pslot = this.b.binop(BinOp::Add, lhs_slots_buf, poff);
                    this.b.store(pslot, lhs_desc, StoreKind::I64);
                    let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                    let dslot = this.b.binop(BinOp::Add, new_descs_buf, doff);
                    this.b.mcpy(dslot, new_desc, dsz, 8);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    if let Some(ob) = rown {
                        this.emit_free_array_temp(rdesc, ob, &eff_rhs.ty);
                    }
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let poff = this.b.binop_imm(BinOp::Mul, kv, 8);
                    let pslot = this.b.binop(BinOp::Add, lhs_slots_buf, poff);
                    let lhs_desc = this.b.load(pslot, LoadKind::I64);
                    let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                    let new_desc = this.b.binop(BinOp::Add, new_descs_buf, doff);
                    this.commit_reallocated_desc(lhs_desc, new_desc, &lhs.ty);
                });
                self.emit_free(lhs_slots_buf);
                self.emit_free(new_descs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
                && self.is_expr_allocatable(lhs)
                && rhs.ty.is_scalar()
                && matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred))
            {
                let rank = lhs.ty.rank();
                let lbase = lhs.ty.base;
                let rec_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 24);
                let recs_buf = self.emit_malloc(rec_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let lhs_desc = this.eval_slot_addr(lhs);
                    let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                        this.restore_alloca_stack(sp);
                        return;
                    };
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let roff = this.b.binop_imm(BinOp::Mul, idx, 24);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    this.b.store(r0, lhs_desc, StoreKind::I64);
                    this.b.store(r1, tbuf, StoreKind::I64);
                    this.b.store(r2, sl_c, StoreKind::I64);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let roff = this.b.binop_imm(BinOp::Mul, kv, 24);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let lhs_desc = this.b.load(r0, LoadKind::I64);
                    let tbuf = this.b.load(r1, LoadKind::I64);
                    let sl_c = this.b.load(r2, LoadKind::I64);
                    this.emit_realloc_deferred_char_array_broadcast(
                        lhs_desc, rank, lbase, tbuf, sl_c,
                    );
                    this.emit_free(tbuf);
                });
                self.emit_free(recs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
                && let Some(vm) = self.find_vector_subscript(lhs)
            {
                let lbase = lhs.ty.base;
                let rbase = rhs.ty.base;
                let rec_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 40);
                let recs_buf = self.emit_malloc(rec_bytes);
                let val_esz = self.m.hir.types.base_size_of(lbase).max(1) as i64;
                let vals_buf = (rhs.ty.is_scalar() && !rbase.is_character()).then(|| {
                    let vb = self.b.binop_imm(BinOp::Mul, total_iters, val_esz);
                    self.emit_alloc_buf(vb, lbase)
                });
                let is_scalar_char = rhs.ty.is_scalar() && rbase.is_character();
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let Some((ptrs_k, n_k, l_esz)) = this.materialize_vector_section_ptrs(&vm)
                    else {
                        this.restore_alloca_stack(sp);
                        return;
                    };

                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let (r_buf, r_sz) = if rhs.ty.is_array() {
                        let RVal::Array {
                            desc_ptr: rdesc,
                            owned_buf: rown,
                        } = this.eval_expr(rhs)
                        else {
                            this.emit_free(ptrs_k);
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let (src_d, tmp_buf) =
                            this.clone_array_to_temp(rdesc, rhs.ty.rank(), rbase);
                        let r_esz = this.load_desc_elem_size(src_d);
                        if let Some(ob) = rown {
                            this.emit_free_array_temp(rdesc, ob, &rhs.ty);
                        }
                        (tmp_buf, r_esz)
                    } else if is_scalar_char {
                        let Some(pair) = this.eval_char_rhs_to_heap(rhs) else {
                            this.emit_free(ptrs_k);
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        pair
                    } else {
                        let rv = this.eval_expr(rhs);
                        let rv = this.coerce_rval_base(rv, rbase, lbase);
                        let voff = this.b.binop_imm(BinOp::Mul, idx, val_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf.expect("vals"), voff);
                        this.store_rval_to_ptr(vslot, &rv, lbase, None);
                        this.emit_cleanup_scalar_rval(&rv);
                        (this.b.imm(0), this.b.imm(0))
                    };

                    let roff = this.b.binop_imm(BinOp::Mul, idx, 40);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    let r4 = this.b.binop_imm(BinOp::Add, r0, 32);
                    this.b.store(r0, ptrs_k, StoreKind::I64);
                    this.b.store(r1, n_k, StoreKind::I64);
                    this.b.store(r2, l_esz, StoreKind::I64);
                    this.b.store(r3, r_buf, StoreKind::I64);
                    this.b.store(r4, r_sz, StoreKind::I64);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let roff = this.b.binop_imm(BinOp::Mul, kv, 40);
                    let r0 = this.b.binop(BinOp::Add, recs_buf, roff);
                    let r1 = this.b.binop_imm(BinOp::Add, r0, 8);
                    let r2 = this.b.binop_imm(BinOp::Add, r0, 16);
                    let r3 = this.b.binop_imm(BinOp::Add, r0, 24);
                    let r4 = this.b.binop_imm(BinOp::Add, r0, 32);
                    let ptrs_k = this.b.load(r0, LoadKind::I64);
                    let n_k = this.b.load(r1, LoadKind::I64);
                    let l_esz = this.b.load(r2, LoadKind::I64);
                    let r_buf = this.b.load(r3, LoadKind::I64);
                    let r_sz = this.b.load(r4, LoadKind::I64);
                    if rhs.ty.is_array() {
                        emit_scatter_loop(this, n_k, |t, jv| {
                            let po = t.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t.b.load(ps, LoadKind::I64);
                            let ro = t.b.binop(BinOp::Mul, jv, r_sz);
                            let rp = t.b.binop(BinOp::Add, r_buf, ro);
                            let rv = t.load_rval_from_ptr(rp, rbase, Some(r_sz));
                            let rv = t.coerce_rval_base(rv, rbase, lbase);
                            t.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free_flat_derived_buf(r_buf, n_k, rbase);
                    } else if is_scalar_char {
                        let rv = RVal::Char {
                            ptr: r_buf,
                            len: r_sz,
                        };
                        emit_scatter_loop(this, n_k, |t, jv| {
                            let po = t.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t.b.load(ps, LoadKind::I64);
                            t.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free(r_buf);
                    } else {
                        let voff = this.b.binop_imm(BinOp::Mul, kv, val_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf.expect("vals"), voff);
                        let rv = this.load_rval_from_ptr(vslot, lbase, None);
                        emit_scatter_loop(this, n_k, |t, jv| {
                            let po = t.b.binop_imm(BinOp::Mul, jv, 8);
                            let ps = t.b.binop(BinOp::Add, ptrs_k, po);
                            let dst = t.b.load(ps, LoadKind::I64);
                            t.store_rval_to_ptr(dst, &rv, lbase, Some(l_esz));
                        });
                    }
                    this.emit_free(ptrs_k);
                });
                if let Some(vb) = vals_buf {
                    self.emit_free_flat_derived_buf(vb, total_cnt, lbase);
                }
                self.emit_free(recs_buf);
            } else if let HirStmtKind::Assign { lhs, rhs } = &st.kind
                && lhs.ty.is_array()
            {
                let rank = lhs.ty.rank();
                let lbase = lhs.ty.base;
                let rbase = rhs.ty.base;
                let dsz = desc_size_bytes(rank) as i64;
                let lhs_bytes = self.b.binop_imm(BinOp::Mul, total_iters, dsz);
                let lhs_descs_buf = self.emit_malloc(lhs_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                if rhs.ty.is_array() {
                    let rhs_descs_buf = self.emit_malloc(lhs_bytes);
                    let buf_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 8);
                    let rhs_bufs_buf = self.emit_malloc(buf_bytes);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let RVal::Array {
                            desc_ptr: ldesc,
                            owned_buf: lown,
                        } = this.eval_expr(lhs)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let RVal::Array {
                            desc_ptr: rdesc,
                            owned_buf: rown,
                        } = this.eval_expr(rhs)
                        else {
                            if let Some(ob) = lown {
                                this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let (src_d, src_b) = if let Some(ob) = rown {
                            (rdesc, ob)
                        } else {
                            this.clone_array_to_temp(rdesc, rank, rbase)
                        };
                        let idx = this.b.load_local(cnt_s, LoadKind::I64);
                        let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                        let ld_slot = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let rd_slot = this.b.binop(BinOp::Add, rhs_descs_buf, doff);
                        this.b.mcpy(ld_slot, ldesc, dsz, 8);
                        this.b.mcpy(rd_slot, src_d, dsz, 8);
                        let boff = this.b.binop_imm(BinOp::Mul, idx, 8);
                        let bp_slot = this.b.binop(BinOp::Add, rhs_bufs_buf, boff);
                        this.b.store(bp_slot, src_b, StoreKind::I64);
                        let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                        this.b.store_local(cnt_s, ni, StoreKind::I64);
                        if let Some(ob) = lown {
                            this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                        }
                        this.restore_alloca_stack(sp);
                    });

                    let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                    emit_scatter_loop(self, total_cnt, |this, kv| {
                        let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let ldesc = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let rdesc = this.b.binop(BinOp::Add, rhs_descs_buf, doff);
                        let boff = this.b.binop_imm(BinOp::Mul, kv, 8);
                        let bp_slot = this.b.binop(BinOp::Add, rhs_bufs_buf, boff);
                        let rbuf = this.b.load(bp_slot, LoadKind::I64);
                        let l_esz = this.load_desc_elem_size(ldesc);
                        let r_esz = this.load_desc_elem_size(rdesc);
                        this.emit_array_zip2(ldesc, rdesc, rank, |t, lp, rp| {
                            let rv = t.load_rval_from_ptr(rp, rbase, Some(r_esz));
                            let rv = t.coerce_rval_base(rv, rbase, lbase);
                            t.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free_array_temp(rdesc, rbuf, &rhs.ty);
                    });
                    self.emit_free(rhs_descs_buf);
                    self.emit_free(rhs_bufs_buf);
                } else if rbase.is_character() {
                    let pair_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 16);
                    let rhs_chars_buf = self.emit_malloc(pair_bytes);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let RVal::Array {
                            desc_ptr: ldesc,
                            owned_buf: lown,
                        } = this.eval_expr(lhs)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let Some((tbuf, sl_c)) = this.eval_char_rhs_to_heap(rhs) else {
                            if let Some(ob) = lown {
                                this.emit_free(ob);
                            }
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let idx = this.b.load_local(cnt_s, LoadKind::I64);
                        let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                        let ld_slot = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        this.b.mcpy(ld_slot, ldesc, dsz, 8);
                        let poff = this.b.binop_imm(BinOp::Mul, idx, 16);
                        let p0 = this.b.binop(BinOp::Add, rhs_chars_buf, poff);
                        let p1 = this.b.binop_imm(BinOp::Add, p0, 8);
                        this.b.store(p0, tbuf, StoreKind::I64);
                        this.b.store(p1, sl_c, StoreKind::I64);
                        let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                        this.b.store_local(cnt_s, ni, StoreKind::I64);
                        if let Some(ob) = lown {
                            this.emit_free(ob);
                        }
                        this.restore_alloca_stack(sp);
                    });

                    let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                    emit_scatter_loop(self, total_cnt, |this, kv| {
                        let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let ldesc = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let poff = this.b.binop_imm(BinOp::Mul, kv, 16);
                        let p0 = this.b.binop(BinOp::Add, rhs_chars_buf, poff);
                        let p1 = this.b.binop_imm(BinOp::Add, p0, 8);
                        let tbuf = this.b.load(p0, LoadKind::I64);
                        let sl_c = this.b.load(p1, LoadKind::I64);
                        let l_esz = this.load_desc_elem_size(ldesc);
                        let rv = RVal::Char {
                            ptr: tbuf,
                            len: sl_c,
                        };
                        this.emit_array_foreach(ldesc, rank, |t, lp| {
                            t.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                        this.emit_free(tbuf);
                    });
                    self.emit_free(rhs_chars_buf);
                } else {
                    let r_esz = self.m.hir.types.base_size_of(lbase).max(1) as i64;
                    let val_bytes = self.b.binop_imm(BinOp::Mul, total_iters, r_esz);
                    let vals_buf = self.emit_alloc_buf(val_bytes, lbase);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let RVal::Array {
                            desc_ptr: ldesc,
                            owned_buf: lown,
                        } = this.eval_expr(lhs)
                        else {
                            this.restore_alloca_stack(sp);
                            return;
                        };
                        let rv = this.eval_expr(rhs);
                        let rv = this.coerce_rval_base(rv, rbase, lbase);
                        let idx = this.b.load_local(cnt_s, LoadKind::I64);
                        let doff = this.b.binop_imm(BinOp::Mul, idx, dsz);
                        let ld_slot = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        this.b.mcpy(ld_slot, ldesc, dsz, 8);
                        let voff = this.b.binop_imm(BinOp::Mul, idx, r_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                        this.store_rval_to_ptr(vslot, &rv, lbase, None);
                        this.emit_cleanup_scalar_rval(&rv);
                        let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                        this.b.store_local(cnt_s, ni, StoreKind::I64);
                        if let Some(ob) = lown {
                            this.emit_free_array_temp(ldesc, ob, &lhs.ty);
                        }
                        this.restore_alloca_stack(sp);
                    });

                    let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                    emit_scatter_loop(self, total_cnt, |this, kv| {
                        let doff = this.b.binop_imm(BinOp::Mul, kv, dsz);
                        let ldesc = this.b.binop(BinOp::Add, lhs_descs_buf, doff);
                        let voff = this.b.binop_imm(BinOp::Mul, kv, r_esz);
                        let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                        let rv = this.load_rval_from_ptr(vslot, lbase, None);
                        let l_esz = this.load_desc_elem_size(ldesc);
                        this.emit_array_foreach(ldesc, rank, |t, lp| {
                            t.store_rval_to_ptr(lp, &rv, lbase, Some(l_esz));
                        });
                    });
                    self.emit_free_flat_derived_buf(vals_buf, total_cnt, lbase);
                }
                self.emit_free(lhs_descs_buf);
            } else if let HirStmtKind::PointerAssign { lhs, rhs } = &st.kind {
                let payload_sz: i64 = if lhs.ty.is_array() {
                    desc_size_bytes(lhs.ty.rank()) as i64
                } else if matches!(lhs.ty.base, BaseType::Character(CharLen::Deferred)) {
                    16
                } else {
                    8
                };
                let ptr_bytes = self.b.binop_imm(BinOp::Mul, total_iters, 8);
                let val_bytes = self.b.binop_imm(BinOp::Mul, total_iters, payload_sz);
                let ptrs_buf = self.emit_malloc(ptr_bytes);
                let vals_buf = self.emit_malloc(val_bytes);
                let cnt_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(cnt_s, z, StoreKind::I64);

                emit_forall_space_action(self, space, &mut |this| {
                    let sp = this.save_alloca_stack();
                    let lp = this.eval_slot_addr(lhs);
                    let idx = this.b.load_local(cnt_s, LoadKind::I64);
                    let poff = this.b.binop_imm(BinOp::Mul, idx, 8);
                    let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
                    this.b.store(pslot, lp, StoreKind::I64);
                    let voff = this.b.binop_imm(BinOp::Mul, idx, payload_sz);
                    let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                    this.store_pointer_target(vslot, &lhs.ty, rhs, true);
                    let ni = this.b.binop_imm(BinOp::Add, idx, 1);
                    this.b.store_local(cnt_s, ni, StoreKind::I64);
                    this.restore_alloca_stack(sp);
                });

                let total_cnt = self.b.load_local(cnt_s, LoadKind::I64);
                emit_scatter_loop(self, total_cnt, |this, kv| {
                    let poff = this.b.binop_imm(BinOp::Mul, kv, 8);
                    let pslot = this.b.binop(BinOp::Add, ptrs_buf, poff);
                    let dst = this.b.load(pslot, LoadKind::I64);
                    let voff = this.b.binop_imm(BinOp::Mul, kv, payload_sz);
                    let vslot = this.b.binop(BinOp::Add, vals_buf, voff);
                    this.b.mcpy(dst, vslot, payload_sz, 8);
                });
                self.emit_free(ptrs_buf);
                self.emit_free(vals_buf);
            } else if let HirStmtKind::Forall {
                headers: h2,
                mask: m2,
                body: b2,
            } = &st.kind
            {
                let mut outer_vars = BTreeSet::new();
                collect_forall_space_vars(space, &mut outer_vars);
                let dep_on_outer = h2.iter().any(|h| {
                    hir_expr_mentions_any_local(&h.start, &outer_vars)
                        || hir_expr_mentions_any_local(&h.end, &outer_vars)
                        || h.step
                            .as_ref()
                            .is_some_and(|e| hir_expr_mentions_any_local(e, &outer_vars))
                });
                if !dep_on_outer
                    && let ForallSpace::Rect {
                        triplets: eval_triplets,
                        mask_buf,
                    } = *space
                {
                    let (inner_triplets, inner_total) = self.eval_forall_triplets(h2);
                    let comb_total = self.b.binop(BinOp::Mul, total_iters, inner_total);
                    let comb_mask = if mask_buf.is_some() || m2.is_some() {
                        let cmbuf = self.emit_malloc(comb_total);
                        let cm_idx_s = self.b.alloc_synthetic_local();
                        let om_idx_s = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(cm_idx_s, z, StoreKind::I64);
                        self.b.store_local(om_idx_s, z, StoreKind::I64);
                        emit_nested_action(self, eval_triplets, None, &mut |this| {
                            let outer_ok = if let Some(ombuf) = mask_buf {
                                let oi = this.b.load_local(om_idx_s, LoadKind::I64);
                                let noi = this.b.binop_imm(BinOp::Add, oi, 1);
                                this.b.store_local(om_idx_s, noi, StoreKind::I64);
                                let op = this.b.binop(BinOp::Add, ombuf, oi);
                                this.b.load(op, LoadKind::U8)
                            } else {
                                this.b.imm(1)
                            };
                            emit_nested_action(this, &inner_triplets, None, &mut |this2| {
                                let ci = this2.b.load_local(cm_idx_s, LoadKind::I64);
                                let cp = this2.b.binop(BinOp::Add, cmbuf, ci);
                                let nci = this2.b.binop_imm(BinOp::Add, ci, 1);
                                this2.b.store_local(cm_idx_s, nci, StoreKind::I64);
                                let z0 = this2.b.imm(0);
                                this2.b.store(cp, z0, StoreKind::I8);
                                let chk_bb = this2.b.new_block();
                                let done_bb = this2.b.new_block();
                                this2.b.branch_nonzero(outer_ok, chk_bb, done_bb);
                                this2.b.switch_to(chk_bb);
                                let cond = if let Some(im) = m2 {
                                    let sp = this2.save_alloca_stack();
                                    let c = this2.eval_cond_bool(im);
                                    this2.restore_alloca_stack(sp);
                                    c
                                } else {
                                    this2.b.imm(1)
                                };
                                this2.b.store(cp, cond, StoreKind::I8);
                                this2.b.jmp(done_bb);
                                this2.b.switch_to(done_bb);
                            });
                        });
                        Some(cmbuf)
                    } else {
                        None
                    };
                    let mut comb_triplets =
                        Vec::with_capacity(eval_triplets.len() + inner_triplets.len());
                    comb_triplets.extend_from_slice(eval_triplets);
                    comb_triplets.extend_from_slice(&inner_triplets);
                    let comb_space = ForallSpace::Rect {
                        triplets: &comb_triplets,
                        mask_buf: comb_mask,
                    };
                    self.lower_forall_body(&comb_space, comb_total, b2);
                    if let Some(cmbuf) = comb_mask {
                        self.emit_free(cmbuf);
                    }
                } else {
                    // Triangular (or nested-inside-triangular) FORALL: snapshot all inner triplet
                    // bounds and any inner mask ONCE before executing `b2` via `ForallSpace::Tri`.
                    let z = self.b.imm(0);
                    let stride_rec = (h2.len() * 24) as i64;
                    let trips_bytes = self.b.binop_imm(BinOp::Mul, total_iters, stride_rec);
                    let inner_trips_buf = self.emit_malloc(trips_bytes);
                    let oi_s = self.b.alloc_synthetic_local();
                    let tri_total_s = self.b.alloc_synthetic_local();
                    self.b.store_local(oi_s, z, StoreKind::I64);
                    self.b.store_local(tri_total_s, z, StoreKind::I64);
                    emit_forall_space_action(self, space, &mut |this| {
                        let sp = this.save_alloca_stack();
                        let oi = this.b.load_local(oi_s, LoadKind::I64);
                        let base_off = this.b.binop_imm(BinOp::Mul, oi, stride_rec);
                        let rec_p = this.b.binop(BinOp::Add, inner_trips_buf, base_off);
                        let mut itot = this.b.imm(1);
                        for (d, h) in h2.iter().enumerate() {
                            let s = this.eval_scalar_i64(&h.start);
                            let e = this.eval_scalar_i64(&h.end);
                            let st = h
                                .step
                                .as_ref()
                                .map(|x| this.eval_scalar_i64(x))
                                .unwrap_or_else(|| this.b.imm(1));
                            let tc = this.emit_trip_count_i64(s, e, st);
                            let p0 = this.b.binop_imm(BinOp::Add, rec_p, (d * 24) as i64);
                            let p1 = this.b.binop_imm(BinOp::Add, p0, 8);
                            let p2 = this.b.binop_imm(BinOp::Add, p0, 16);
                            this.b.store(p0, s, StoreKind::I64);
                            this.b.store(p1, st, StoreKind::I64);
                            this.b.store(p2, tc, StoreKind::I64);
                            itot = this.b.binop(BinOp::Mul, itot, tc);
                        }
                        let cur = this.b.load_local(tri_total_s, LoadKind::I64);
                        let next = this.b.binop(BinOp::Add, cur, itot);
                        this.b.store_local(tri_total_s, next, StoreKind::I64);
                        let noi = this.b.binop_imm(BinOp::Add, oi, 1);
                        this.b.store_local(oi_s, noi, StoreKind::I64);
                        this.restore_alloca_stack(sp);
                    });
                    let tri_total = self.b.load_local(tri_total_s, LoadKind::I64);

                    let tri_mask_buf = m2.as_ref().map(|im| {
                        let tmb = self.emit_malloc(tri_total);
                        let tm_idx_s = self.b.alloc_synthetic_local();
                        let m_oi_s = self.b.alloc_synthetic_local();
                        self.b.store_local(tm_idx_s, z, StoreKind::I64);
                        self.b.store_local(m_oi_s, z, StoreKind::I64);
                        emit_forall_space_action(self, space, &mut |this| {
                            let oi = this.b.load_local(m_oi_s, LoadKind::I64);
                            let noi = this.b.binop_imm(BinOp::Add, oi, 1);
                            this.b.store_local(m_oi_s, noi, StoreKind::I64);
                            let (itrips, _) = this.load_snap_triplets(inner_trips_buf, oi, h2);
                            emit_nested_action(this, &itrips, None, &mut |this2| {
                                let sp = this2.save_alloca_stack();
                                let c = this2.eval_cond_bool(im);
                                this2.restore_alloca_stack(sp);
                                let ti = this2.b.load_local(tm_idx_s, LoadKind::I64);
                                let tp = this2.b.binop(BinOp::Add, tmb, ti);
                                this2.b.store(tp, c, StoreKind::I8);
                                let nti = this2.b.binop_imm(BinOp::Add, ti, 1);
                                this2.b.store_local(tm_idx_s, nti, StoreKind::I64);
                            });
                        });
                        tmb
                    });

                    let tri_space = ForallSpace::Tri {
                        outer: space,
                        inner_trips_buf,
                        inner_headers: h2,
                        tri_mask_buf,
                    };
                    self.lower_forall_body(&tri_space, tri_total, b2);
                    if let Some(tmb) = tri_mask_buf {
                        self.emit_free(tmb);
                    }
                    self.emit_free(inner_trips_buf);
                }
            } else if let HirStmtKind::Where {
                mask: wm,
                then_body,
                else_wheres,
            } = &st.kind
            {
                self.lower_forall_where_nested(
                    space,
                    total_iters,
                    wm,
                    then_body,
                    else_wheres,
                    None,
                );
            } else if let HirStmtKind::Call {
                callee,
                args,
                is_elemental,
                ..
            } = &st.kind
                && args.len() == 2
            {
                self.lower_forall_defined_assign(
                    space,
                    total_iters,
                    callee,
                    args,
                    *is_elemental,
                    None,
                );
            } else {
                emit_forall_space_action(self, space, &mut |this| {
                    this.lower_stmt(st);
                });
            }
        }
    }

    pub(crate) fn emit_clock_ticks(&mut self) -> ValueId {
        let ret_ty = if self.m.target.is_windows() {
            Ty::Int as i64
        } else {
            Ty::LongLong as i64
        };
        let clock_b = self.m.ensure_libc_fn("clock", &[], ret_ty, false);
        let raw_ticks = self.b.call_ext(clock_b, Vec::new(), FpMask::EMPTY, false);
        if self.m.target.is_windows() {
            self.b.extend(raw_ticks, LoadKind::I32)
        } else {
            raw_ticks
        }
    }

    fn lower_intrinsic_sub(&mut self, kind: IntrinsicSubKind, args: &[Option<HirExpr>]) {
        match kind {
            IntrinsicSubKind::CpuTime => {
                if let Some(Some(t_arg)) = args.first() {
                    let ticks = self.emit_clock_ticks();
                    let tf = self.b.fp_cast(FpCastKind::IntToFp, ticks);
                    let cps = if self.m.target.is_windows() {
                        1000.0f64
                    } else {
                        1_000_000.0f64
                    };
                    let cps_i = self.b.imm(cps.to_bits() as i64);
                    let cps_f = self.b.fp_cast(FpCastKind::BitsFp, cps_i);
                    let secs = self.b.binop(BinOp::Fdiv, tf, cps_f);
                    let ptr = self.eval_lvalue_ptr(t_arg);
                    let rv =
                        self.coerce_rval_base(RVal::Scalar(secs), BaseType::REAL8, t_arg.ty.base);
                    self.store_rval_to_ptr(ptr, &rv, t_arg.ty.base, None);
                }
            }
            IntrinsicSubKind::SystemClock => {
                let win = self.m.target.is_windows();
                let c_pres = args
                    .first()
                    .and_then(Option::as_ref)
                    .and_then(|e| self.optional_arg_present_val(e));
                let r_pres = args
                    .get(1)
                    .and_then(Option::as_ref)
                    .and_then(|e| self.optional_arg_present_val(e));
                let m_pres = args
                    .get(2)
                    .and_then(Option::as_ref)
                    .and_then(|e| self.optional_arg_present_val(e));
                let mut static_no_clock = false;
                let mut dyn_no_clock: Option<ValueId> = None;
                for (arg_opt, pres_opt) in [
                    (args.first(), c_pres),
                    (args.get(1), r_pres),
                    (args.get(2), m_pres),
                ] {
                    if let Some(Some(e)) = arg_opt
                        && matches!(e.ty.base, BaseType::Integer(k) if k < 4)
                    {
                        if let Some(p) = pres_opt {
                            let pb = self.b.binop_imm(BinOp::Ne, p, 0);
                            dyn_no_clock = Some(match dyn_no_clock {
                                Some(prev) => self.b.binop(BinOp::Or, prev, pb),
                                None => pb,
                            });
                        } else {
                            static_no_clock = true;
                        }
                    }
                }
                let mut static_small_cm = win;
                let mut dyn_small_cm: Option<ValueId> = None;
                for (arg_opt, pres_opt) in [(args.first(), c_pres), (args.get(2), m_pres)] {
                    if let Some(Some(e)) = arg_opt
                        && !matches!(e.ty.base, BaseType::Integer(8))
                    {
                        if let Some(p) = pres_opt {
                            let pb = self.b.binop_imm(BinOp::Ne, p, 0);
                            dyn_small_cm = Some(match dyn_small_cm {
                                Some(prev) => self.b.binop(BinOp::Or, prev, pb),
                                None => pb,
                            });
                        } else {
                            static_small_cm = true;
                        }
                    }
                }
                let c_max_v = if static_small_cm {
                    self.b.imm(i64::from(i32::MAX))
                } else if let Some(sm) = dyn_small_cm {
                    let cm_s = self.b.alloc_synthetic_local();
                    let big = self.b.imm(i64::MAX);
                    self.b.store_local(cm_s, big, StoreKind::I64);
                    self.emit_if_present(Some(sm), |this| {
                        let sml = this.b.imm(i64::from(i32::MAX));
                        this.b.store_local(cm_s, sml, StoreKind::I64);
                    });
                    self.b.load_local(cm_s, LoadKind::I64)
                } else {
                    self.b.imm(i64::MAX)
                };
                let eff_no_clock = if static_no_clock { None } else { dyn_no_clock };
                if let Some(Some(c_arg)) = args.first() {
                    self.emit_if_present(c_pres, |this| {
                        let ptr = this.eval_lvalue_ptr(c_arg);
                        let (_, sk, _, _, _) = load_store_for_scalar(c_arg.ty.base);
                        let neg_huge = match c_arg.ty.base {
                            BaseType::Integer(1) => -127,
                            BaseType::Integer(2) => -32767,
                            BaseType::Integer(8) => -i64::MAX,
                            _ => -i64::from(i32::MAX),
                        };
                        let cv = if static_no_clock {
                            this.b.imm(neg_huge)
                        } else if let Some(nc) = eff_no_clock {
                            let cv_s = this.b.alloc_synthetic_local();
                            let nh = this.b.imm(neg_huge);
                            this.b.store_local(cv_s, nh, StoreKind::I64);
                            let has_clk = this.b.binop_imm(BinOp::Eq, nc, 0);
                            this.emit_if_present(Some(has_clk), |t2| {
                                let ticks = t2.emit_clock_ticks();
                                let masked = t2.b.binop(BinOp::And, ticks, c_max_v);
                                t2.b.store_local(cv_s, masked, StoreKind::I64);
                            });
                            this.b.load_local(cv_s, LoadKind::I64)
                        } else {
                            let ticks = this.emit_clock_ticks();
                            this.b.binop(BinOp::And, ticks, c_max_v)
                        };
                        this.b.store(ptr, cv, sk);
                    });
                }
                if let Some(Some(r_arg)) = args.get(1) {
                    self.emit_if_present(r_pres, |this| {
                        let base_rate = if static_no_clock {
                            0i64
                        } else if win {
                            1000i64
                        } else {
                            1_000_000i64
                        };
                        let rate_v = if let Some(nc) = eff_no_clock {
                            let has_clk = this.b.binop_imm(BinOp::Eq, nc, 0);
                            this.b.binop_imm(BinOp::Mul, has_clk, base_rate)
                        } else {
                            this.b.imm(base_rate)
                        };
                        let ptr = this.eval_lvalue_ptr(r_arg);
                        if r_arg.ty.base.is_real() {
                            let rf = this.to_f64(rate_v, BaseType::INT8);
                            let rv = this.coerce_rval_base(
                                RVal::Scalar(rf),
                                BaseType::REAL8,
                                r_arg.ty.base,
                            );
                            this.store_rval_to_ptr(ptr, &rv, r_arg.ty.base, None);
                        } else {
                            let (_, sk, _, _, _) = load_store_for_scalar(r_arg.ty.base);
                            this.b.store(ptr, rate_v, sk);
                        }
                    });
                }
                if let Some(Some(m_arg)) = args.get(2) {
                    self.emit_if_present(m_pres, |this| {
                        let ptr = this.eval_lvalue_ptr(m_arg);
                        let mv = if static_no_clock {
                            this.b.imm(0)
                        } else if let Some(nc) = eff_no_clock {
                            let has_clk = this.b.binop_imm(BinOp::Eq, nc, 0);
                            this.b.binop(BinOp::Mul, c_max_v, has_clk)
                        } else {
                            c_max_v
                        };
                        let (_, sk, _, _, _) = load_store_for_scalar(m_arg.ty.base);
                        this.b.store(ptr, mv, sk);
                    });
                }
            }
            IntrinsicSubKind::RandomNumber => {
                if let Some(Some(h)) = args.first() {
                    let rng_pc = ensure_rand_f64(self.m);
                    let bt = h.ty.base;
                    if h.ty.is_array() {
                        if let Some(vm) = self.find_vector_subscript(h) {
                            if let Some(sec) = self.prepare_vector_section(&vm, true) {
                                self.emit_vector_section_loop(
                                    &sec.dims,
                                    sec.base_ptr,
                                    |this, elem_ptr| {
                                        let r = this.b.call(
                                            rng_pc,
                                            Vec::new(),
                                            0,
                                            true,
                                            FpMask::EMPTY,
                                            CallConv::Target,
                                        );
                                        let rv = this.coerce_rval_base(
                                            RVal::Scalar(r),
                                            BaseType::REAL8,
                                            bt,
                                        );
                                        this.store_rval_to_ptr(elem_ptr, &rv, bt, None);
                                    },
                                );
                                self.free_vector_section(sec);
                            }
                            return;
                        }
                        let RVal::Array {
                            desc_ptr,
                            owned_buf,
                        } = self.eval_expr(h)
                        else {
                            return;
                        };
                        self.emit_array_foreach(desc_ptr, h.ty.rank(), |this, elem_ptr| {
                            let r = this.b.call(
                                rng_pc,
                                Vec::new(),
                                0,
                                true,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                            let rv = this.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, bt);
                            this.store_rval_to_ptr(elem_ptr, &rv, bt, None);
                        });
                        if let Some(ob) = owned_buf {
                            self.emit_free(ob);
                        }
                    } else {
                        let r = self.b.call(
                            rng_pc,
                            Vec::new(),
                            0,
                            true,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        let ptr = self.eval_lvalue_ptr(h);
                        let rv = self.coerce_rval_base(RVal::Scalar(r), BaseType::REAL8, bt);
                        self.store_rval_to_ptr(ptr, &rv, bt, None);
                    }
                }
            }
            IntrinsicSubKind::RandomSeed => {
                let state_g = self.m.ensure_rng_state();
                if let Some(Some(sz_arg)) = args.first() {
                    let pres = self.optional_arg_present_val(sz_arg);
                    self.emit_if_present(pres, |this| {
                        let k = match sz_arg.ty.base {
                            BaseType::Integer(k) => i64::from(k).max(1),
                            _ => 4,
                        };
                        let words = this.b.imm((8 + k - 1) / k);
                        let ptr = this.eval_lvalue_ptr(sz_arg);
                        let (_, sk, _, _, _) = load_store_for_scalar(sz_arg.ty.base);
                        this.b.store(ptr, words, sk);
                    });
                }
                if let Some(Some(put_arg)) = args.get(1) {
                    let pres = self.optional_arg_present_val(put_arg);
                    self.emit_if_present(pres, |this| {
                        let k = match put_arg.ty.base {
                            BaseType::Integer(k) => i64::from(k).max(1),
                            _ => 4,
                        };
                        let words = (8 + k - 1) / k;
                        let u_lk = match k {
                            1 => LoadKind::U8,
                            2 => LoadKind::U16,
                            4 => LoadKind::U32,
                            _ => LoadKind::I64,
                        };
                        let (base_p, n_v, stride_v, own) = this.eval_seed_buf(put_arg, k, words);
                        let seed_s = this.b.alloc_synthetic_local();
                        let z = this.b.imm(0);
                        this.b.store_local(seed_s, z, StoreKind::I64);
                        let bits_per_word = k * 8;
                        emit_scatter_loop(this, n_v, |t2, iv| {
                            let off = t2.b.binop(BinOp::Mul, iv, stride_v);
                            let ep = t2.b.binop(BinOp::Add, base_p, off);
                            let word = t2.b.load(ep, u_lk);
                            let sh = t2.b.binop_imm(BinOp::Mul, iv, bits_per_word);
                            let shifted = t2.b.binop(BinOp::Shl, word, sh);
                            let cur_s = t2.b.load_local(seed_s, LoadKind::I64);
                            let ns = t2.b.binop(BinOp::Or, cur_s, shifted);
                            t2.b.store_local(seed_s, ns, StoreKind::I64);
                        });
                        let seed = this.b.load_local(seed_s, LoadKind::I64);
                        let nz_bb = this.b.new_block();
                        let z_bb = this.b.new_block();
                        let done_bb = this.b.new_block();
                        this.b.branch_nonzero(seed, nz_bb, z_bb);
                        this.b.switch_to(z_bb);
                        let def_seed = this.b.imm(0x2545_F491_4F6C_DD1Du64 as i64);
                        this.b.store_local(seed_s, def_seed, StoreKind::I64);
                        this.b.jmp(done_bb);
                        this.b.switch_to(nz_bb);
                        this.b.jmp(done_bb);
                        this.b.switch_to(done_bb);
                        let final_seed = this.b.load_local(seed_s, LoadKind::I64);
                        let sp = this.m.emit_runtime_global(&mut this.b, state_g);
                        this.b.store(sp, final_seed, StoreKind::I64);
                        if let Some(ob) = own {
                            this.emit_free(ob);
                        }
                    });
                }
                if let Some(Some(get_arg)) = args.get(2) {
                    let pres = self.optional_arg_present_val(get_arg);
                    self.emit_if_present(pres, |this| {
                        let k = match get_arg.ty.base {
                            BaseType::Integer(k) => i64::from(k).max(1),
                            _ => 4,
                        };
                        let words = (8 + k - 1) / k;
                        let sp = this.m.emit_runtime_global(&mut this.b, state_g);
                        let raw_cur = this.b.load(sp, LoadKind::I64);
                        let cur_s = this.b.alloc_synthetic_local();
                        let def_seed = this.b.imm(super::DEFAULT_RNG_SEED);
                        this.b.store_local(cur_s, def_seed, StoreKind::I64);
                        let nz_bb = this.b.new_block();
                        let use_bb = this.b.new_block();
                        this.b.branch_nonzero(raw_cur, nz_bb, use_bb);
                        this.b.switch_to(nz_bb);
                        this.b.store_local(cur_s, raw_cur, StoreKind::I64);
                        this.b.jmp(use_bb);
                        this.b.switch_to(use_bb);
                        let cur = this.b.load_local(cur_s, LoadKind::I64);
                        let (base_p, n_v, stride_v, own) = this.eval_seed_buf(get_arg, k, words);
                        let (_, sk, _, _, _) = load_store_for_scalar(get_arg.ty.base);
                        let bits_per_word = k * 8;
                        emit_scatter_loop(this, n_v, |t2, iv| {
                            let off = t2.b.binop(BinOp::Mul, iv, stride_v);
                            let ep = t2.b.binop(BinOp::Add, base_p, off);
                            let sh = t2.b.binop_imm(BinOp::Mul, iv, bits_per_word);
                            let part = t2.b.binop(BinOp::Shru, cur, sh);
                            t2.b.store(ep, part, sk);
                        });
                        if let Some(ob) = own {
                            this.emit_free(ob);
                        }
                    });
                }
            }
            IntrinsicSubKind::GetCommandArgument => {
                let (argc_g, argv_g) = self.m.ensure_argc_argv_globals();
                let Some(Some(num_e)) = args.first() else {
                    return;
                };
                let idx = self.eval_scalar_i64(num_e);
                let argc_p = self.m.emit_runtime_global(&mut self.b, argc_g);
                let argc = self.b.load(argc_p, LoadKind::I64);
                let in_b = self.b.binop(BinOp::Ult, idx, argc);
                let ok_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(in_b, ok_bb, bad_bb);

                self.b.switch_to(ok_bb);
                let argv_p = self.m.emit_runtime_global(&mut self.b, argv_g);
                let argv = self.b.load(argv_p, LoadKind::I64);
                let off = self.b.binop_imm(BinOp::Shl, idx, 3);
                let slot = self.b.binop(BinOp::Add, argv, off);
                let cstr = self.b.load(slot, LoadKind::I64);
                self.emit_cstr_query_epilogue(cstr, args, bad_bb, done_bb);
            }
            IntrinsicSubKind::GetEnvironmentVariable => {
                let Some(Some(name_e)) = args.first() else {
                    return;
                };
                let RVal::Char { ptr, len } = self.eval_expr(name_e) else {
                    return;
                };
                let n_s = self.b.alloc_synthetic_local();
                let raw_n = self.clamp_min_i64(len, 0);
                self.b.store_local(n_s, raw_n, StoreKind::I64);
                let trim_cond = args.get(4).and_then(Option::as_ref).map(|trim_e| {
                    if let Some(tp) = self.optional_arg_present_val(trim_e) {
                        let dt_s = self.b.alloc_synthetic_local();
                        let one = self.b.imm(1);
                        self.b.store_local(dt_s, one, StoreKind::I64);
                        self.emit_if_present(Some(tp), |this| {
                            let v = this.eval_cond_bool(trim_e);
                            this.b.store_local(dt_s, v, StoreKind::I64);
                        });
                        self.b.load_local(dt_s, LoadKind::I64)
                    } else {
                        self.eval_cond_bool(trim_e)
                    }
                });
                self.emit_if_present(trim_cond, |this| {
                    let lt_pc = ensure_len_trim(this.m);
                    let tlen = this.b.call(
                        lt_pc,
                        alloc::vec![ptr, len],
                        2,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    let tn = this.clamp_min_i64(tlen, 0);
                    this.b.store_local(n_s, tn, StoreKind::I64);
                });
                let n = self.b.load_local(n_s, LoadKind::I64);
                let sz = self.b.binop_imm(BinOp::Add, n, 1);
                let cname = self.emit_malloc(sz);
                self.emit_guarded_memcpy(cname, ptr, n);
                let end_p = self.b.binop(BinOp::Add, cname, n);
                let nul = self.b.imm(0);
                self.b.store(end_p, nul, StoreKind::I8);
                let getenv_b = self.m.ensure_libc_fn(
                    "getenv",
                    &[Ty::LongLong as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let res = self
                    .b
                    .call_ext(getenv_b, alloc::vec![cname], FpMask::EMPTY, false);
                self.emit_free(cname);
                let ok_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(res, ok_bb, bad_bb);

                self.b.switch_to(ok_bb);
                self.emit_cstr_query_epilogue(res, args, bad_bb, done_bb);
            }
            IntrinsicSubKind::MoveAlloc => {
                if let (Some(Some(from_e)), Some(Some(to_e))) = (args.first(), args.get(1)) {
                    let fp = self.eval_slot_addr(from_e);
                    let tp = self.eval_slot_addr(to_e);
                    let same = self.b.binop(BinOp::Eq, fp, tp);
                    let same_bb = self.b.new_block();
                    let diff_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(same, same_bb, diff_bb);

                    self.b.switch_to(same_bb);
                    self.emit_dealloc_slot_and_free(tp, &to_e.ty, true);
                    self.b.jmp(done_bb);

                    self.b.switch_to(diff_bb);
                    if to_e.ty.is_array() {
                        let dsz = desc_size_bytes(to_e.ty.rank()) as i64;
                        let snap_s = self.b.alloc_synthetic_struct(dsz, 8);
                        let snap = self.b.local_addr(snap_s);
                        self.b.mcpy(snap, fp, dsz, 8);
                        self.b.mzero(fp, dsz, 8);
                        self.emit_dealloc_slot_and_free(tp, &to_e.ty, false);
                        self.b.mcpy(tp, snap, dsz, 8);
                    } else {
                        let from_def =
                            matches!(from_e.ty.base, BaseType::Character(CharLen::Deferred));
                        let to_def = matches!(to_e.ty.base, BaseType::Character(CharLen::Deferred));
                        let from_ptr = self.b.load(fp, LoadKind::I64);
                        let from_len = to_def.then(|| {
                            let raw_len = if from_def {
                                let flp = self.b.binop_imm(BinOp::Add, fp, 8);
                                self.b.load(flp, LoadKind::I64)
                            } else {
                                match from_e.ty.base {
                                    BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                                    _ => match &from_e.kind {
                                        HirExprKind::Local(lid) => self.eval_local_char_len(*lid),
                                        _ => self.b.imm(0),
                                    },
                                }
                            };
                            let has_p = self.b.binop_imm(BinOp::Ne, from_ptr, 0);
                            self.b.binop(BinOp::Mul, raw_len, has_p)
                        });
                        if from_def {
                            self.b.mzero(fp, 16, 8);
                        } else {
                            let z = self.b.imm(0);
                            self.b.store(fp, z, StoreKind::I64);
                        }
                        self.emit_dealloc_slot_and_free(tp, &to_e.ty, false);
                        self.b.store(tp, from_ptr, StoreKind::I64);
                        if let Some(fl) = from_len {
                            let tlp = self.b.binop_imm(BinOp::Add, tp, 8);
                            self.b.store(tlp, fl, StoreKind::I64);
                        }
                    }
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                }
            }
            IntrinsicSubKind::Mvbits => {
                if let (
                    Some(Some(from_e)),
                    Some(Some(fpos_e)),
                    Some(Some(len_e)),
                    Some(Some(to_e)),
                    Some(Some(tpos_e)),
                ) = (
                    args.first(),
                    args.get(1),
                    args.get(2),
                    args.get(3),
                    args.get(4),
                ) {
                    if to_e.ty.is_array() {
                        let rank = to_e.ty.rank();
                        let (tdesc, town, to_vec) =
                            if let Some(vm) = self.find_vector_subscript(to_e) {
                                let Some(sec) = self.prepare_vector_section(&vm, true) else {
                                    return;
                                };
                                let (ddesc, dbuf) =
                                    self.gather_vector_section_to_temp(&sec, to_e.ty.base);
                                (ddesc, Some(dbuf), Some(sec))
                            } else {
                                let RVal::Array {
                                    desc_ptr,
                                    owned_buf,
                                } = self.eval_expr(to_e)
                                else {
                                    return;
                                };
                                (desc_ptr, owned_buf, None)
                            };
                        let extents: Vec<ValueId> = (0..rank)
                            .map(|d| self.desc_load_i64(tdesc, desc_dim_extent_off(d)))
                            .collect();
                        let t_base_p = self.b.load(tdesc, LoadKind::I64);
                        let t_strides: Vec<ValueId> = (0..rank)
                            .map(|d| self.desc_load_i64(tdesc, desc_dim_stride_off(d)))
                            .collect();
                        let mut to_free = Vec::new();
                        if let Some(ob) = town {
                            to_free.push(ob);
                        }
                        enum MvArg {
                            Scalar(ValueId),
                            Array {
                                base_p: ValueId,
                                strides: Vec<ValueId>,
                                base: BaseType,
                            },
                        }
                        let mut eval_mv = |this: &mut Self, e: &HirExpr| -> MvArg {
                            if e.ty.is_array()
                                && let RVal::Array {
                                    desc_ptr,
                                    owned_buf,
                                } = this.eval_expr(e)
                            {
                                let (src_desc, owned) = if let Some(ob) = owned_buf {
                                    (desc_ptr, ob)
                                } else {
                                    this.clone_array_to_temp(desc_ptr, rank, e.ty.base)
                                };
                                to_free.push(owned);
                                let bp = this.b.load(src_desc, LoadKind::I64);
                                let st = (0..rank)
                                    .map(|d| this.desc_load_i64(src_desc, desc_dim_stride_off(d)))
                                    .collect();
                                MvArg::Array {
                                    base_p: bp,
                                    strides: st,
                                    base: e.ty.base,
                                }
                            } else {
                                MvArg::Scalar(this.eval_scalar_i64(e))
                            }
                        };
                        let mv_args = [
                            eval_mv(self, from_e),
                            eval_mv(self, fpos_e),
                            eval_mv(self, len_e),
                            eval_mv(self, tpos_e),
                        ];
                        let mut bases = alloc::vec![t_base_p];
                        let mut strides: Vec<&[ValueId]> = alloc::vec![t_strides.as_slice()];
                        let mut arg_streams = [None; 4];
                        for (i, ma) in mv_args.iter().enumerate() {
                            if let MvArg::Array {
                                base_p,
                                strides: st,
                                ..
                            } = ma
                            {
                                arg_streams[i] = Some(bases.len());
                                bases.push(*base_p);
                                strides.push(st.as_slice());
                            }
                        }
                        let to_base = to_e.ty.base;
                        self.emit_nd_strided_loop(&extents, &bases, &strides, |this, ptrs| {
                            let load_arg = |t2: &mut Self, idx: usize| -> ValueId {
                                match &mv_args[idx] {
                                    MvArg::Scalar(v) => *v,
                                    MvArg::Array { base, .. } => {
                                        let (lk, _, _, _, _) = load_store_for_scalar(*base);
                                        let raw = t2.b.load(ptrs[arg_streams[idx].unwrap()], lk);
                                        t2.to_i64(raw, *base)
                                    }
                                }
                            };
                            let fv = load_arg(this, 0);
                            let fpos = load_arg(this, 1);
                            let len = load_arg(this, 2);
                            let tpos = load_arg(this, 3);
                            this.emit_mvbits_scalar(fv, fpos, len, ptrs[0], to_base, tpos);
                        });
                        if let Some(sec) = to_vec {
                            self.emit_scatter_desc_to_vector_section(
                                sec, tdesc, to_base, to_base, None,
                            );
                        }
                        for ob in to_free {
                            self.emit_free(ob);
                        }
                    } else {
                        let fv = self.eval_scalar_i64(from_e);
                        let fpos = self.eval_scalar_i64(fpos_e);
                        let len = self.eval_scalar_i64(len_e);
                        let tptr = self.eval_lvalue_ptr(to_e);
                        let tpos = self.eval_scalar_i64(tpos_e);
                        self.emit_mvbits_scalar(fv, fpos, len, tptr, to_e.ty.base, tpos);
                    }
                }
            }
            IntrinsicSubKind::DateAndTime => {
                let vals_slot = self.b.alloc_synthetic_struct(64, 8);
                let vals_ptr = self.b.local_addr(vals_slot);
                let dt_pc = ensure_date_and_time(self.m);
                self.b.call(
                    dt_pc,
                    alloc::vec![vals_ptr],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let load_v = |this: &mut Self, idx: i64| -> ValueId {
                    let p = this.b.binop_imm(BinOp::Add, vals_ptr, idx * 8);
                    this.b.load(p, LoadKind::I64)
                };
                let snprintf_b = self.m.ensure_libc_fn(
                    "snprintf",
                    &[
                        Ty::LongLong as i64,
                        Ty::LongLong as i64,
                        Ty::LongLong as i64,
                    ],
                    Ty::Int as i64,
                    true,
                );
                let cp_pc = ensure_str_copy(self.m);
                if let Some(Some(date_e)) = args.first() {
                    let pres = self.optional_arg_present_val(date_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Char { ptr: dp, len: dl } = this.eval_expr(date_e) {
                            let buf_s = this.b.alloc_synthetic_struct(16, 8);
                            let buf = this.b.local_addr(buf_s);
                            let cap = this.b.imm(16);
                            let fmt_off = this.m.intern_cstr("%04lld%02lld%02lld");
                            let fmt_p = this.b.imm_data(fmt_off);
                            let y = load_v(this, 0);
                            let mo = load_v(this, 1);
                            let d = load_v(this, 2);
                            let n = this.b.call_ext(
                                snprintf_b,
                                alloc::vec![buf, cap, fmt_p, y, mo, d],
                                FpMask::EMPTY,
                                false,
                            );
                            let n64 = this.b.extend(n, LoadKind::I32);
                            this.b.call(
                                cp_pc,
                                alloc::vec![dp, dl, buf, n64],
                                4,
                                false,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                        }
                    });
                }
                if let Some(Some(time_e)) = args.get(1) {
                    let pres = self.optional_arg_present_val(time_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Char { ptr: tp, len: tl } = this.eval_expr(time_e) {
                            let buf_s = this.b.alloc_synthetic_struct(16, 8);
                            let buf = this.b.local_addr(buf_s);
                            let cap = this.b.imm(16);
                            let fmt_off = this.m.intern_cstr("%02lld%02lld%02lld.000");
                            let fmt_p = this.b.imm_data(fmt_off);
                            let h = load_v(this, 4);
                            let mi = load_v(this, 5);
                            let s = load_v(this, 6);
                            let n = this.b.call_ext(
                                snprintf_b,
                                alloc::vec![buf, cap, fmt_p, h, mi, s],
                                FpMask::EMPTY,
                                false,
                            );
                            let n64 = this.b.extend(n, LoadKind::I32);
                            this.b.call(
                                cp_pc,
                                alloc::vec![tp, tl, buf, n64],
                                4,
                                false,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                        }
                    });
                }
                if let Some(Some(zone_e)) = args.get(2) {
                    let pres = self.optional_arg_present_val(zone_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Char { ptr: zp, len: zl } = this.eval_expr(zone_e) {
                            let z_off = this.m.intern_bytes(b"+0000", false);
                            let z_p = this.b.imm_data(z_off);
                            let five = this.b.imm(5);
                            this.b.call(
                                cp_pc,
                                alloc::vec![zp, zl, z_p, five],
                                4,
                                false,
                                FpMask::EMPTY,
                                CallConv::Target,
                            );
                        }
                    });
                }
                if let Some(Some(vals_e)) = args.get(3) {
                    let pres = self.optional_arg_present_val(vals_e);
                    self.emit_if_present(pres, |this| {
                        if let RVal::Array {
                            desc_ptr: vdesc,
                            owned_buf: vown,
                        } = this.eval_expr(vals_e)
                        {
                            let vbase = this.b.load(vdesc, LoadKind::I64);
                            let vext = this.desc_load_i64(vdesc, desc_dim_extent_off(0));
                            let vst = this.desc_load_i64(vdesc, desc_dim_stride_off(0));
                            let c8 = this.b.imm(8);
                            let n = this.min_i64(vext, c8);
                            let (_, sk, _, _, _) = load_store_for_scalar(vals_e.ty.base);
                            let i_s = this.b.alloc_synthetic_local();
                            let z = this.b.imm(0);
                            this.b.store_local(i_s, z, StoreKind::I64);
                            let head = this.b.new_block();
                            let body = this.b.new_block();
                            let exit = this.b.new_block();
                            this.b.jmp(head);
                            this.b.switch_to(head);
                            let iv = this.b.load_local(i_s, LoadKind::I64);
                            let lt = this.b.binop(BinOp::Lt, iv, n);
                            this.b.branch_nonzero(lt, body, exit);
                            this.b.switch_to(body);
                            let soff = this.b.binop_imm(BinOp::Mul, iv, 8);
                            let sp = this.b.binop(BinOp::Add, vals_ptr, soff);
                            let val = this.b.load(sp, LoadKind::I64);
                            let doff = this.b.binop(BinOp::Mul, iv, vst);
                            let dp = this.b.binop(BinOp::Add, vbase, doff);
                            this.b.store(dp, val, sk);
                            let ni = this.b.binop_imm(BinOp::Add, iv, 1);
                            this.b.store_local(i_s, ni, StoreKind::I64);
                            this.b.jmp(head);
                            this.b.switch_to(exit);
                            if let Some(ob) = vown {
                                this.emit_free(ob);
                            }
                        }
                    });
                }
            }
            IntrinsicSubKind::CFPointer => {
                if let (Some(Some(cp_e)), Some(Some(fp_e))) = (args.first(), args.get(1)) {
                    let cp = self.eval_scalar_i64(cp_e);
                    let dst = self.eval_slot_addr(fp_e);
                    if fp_e.ty.is_array()
                        && let Some(Some(sh_e)) = args.get(2)
                        && let RVal::Array {
                            desc_ptr: shdesc,
                            owned_buf: sh_own,
                        } = self.eval_expr(sh_e)
                    {
                        let rank = fp_e.ty.rank();
                        let sh_base = self.b.load(shdesc, LoadKind::I64);
                        let sh_st = self.desc_load_i64(shdesc, desc_dim_stride_off(0));
                        let (sh_lk, _, _, _, _) = load_store_for_scalar(sh_e.ty.base);
                        let one = self.b.imm(1);
                        let mut dims = Vec::with_capacity(rank);
                        for d in 0..rank {
                            let off = self.b.binop_imm(BinOp::Mul, sh_st, d as i64);
                            let p = self.b.binop(BinOp::Add, sh_base, off);
                            let raw = self.b.load(p, sh_lk);
                            let ex = self.to_i64(raw, sh_e.ty.base);
                            let ex = self.clamp_min_i64(ex, 0);
                            dims.push((one, ex));
                        }
                        let esz = if matches!(
                            fp_e.ty.base,
                            BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                        ) && let HirExprKind::Local(lid) = &fp_e.kind
                        {
                            self.eval_local_char_len(*lid)
                        } else {
                            self.b.imm(self.elem_size_bytes(fp_e.ty.base))
                        };
                        self.init_contiguous_desc(dst, Some(cp), esz, &dims);
                        if let Some(ob) = sh_own {
                            self.emit_free(ob);
                        }
                    } else {
                        self.b.store(dst, cp, StoreKind::I64);
                    }
                }
            }
            IntrinsicSubKind::Exit => {
                let code = match args.first().and_then(|o| o.as_ref()) {
                    Some(st) => self.eval_scalar_i64(st),
                    None => self.b.imm(0),
                };
                let fflush_b =
                    self.m
                        .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let z = self.b.imm(0);
                self.b
                    .call_ext(fflush_b, alloc::vec![z], FpMask::EMPTY, false);
                let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
                self.b
                    .call_ext(exit_b, alloc::vec![code], FpMask::EMPTY, false);
            }
            IntrinsicSubKind::ExecuteCommandLine => {
                let Some(Some(cmd)) = args.first() else {
                    return;
                };
                let cstr = self.eval_trimmed_cstr(cmd);
                let sys_b =
                    self.m
                        .ensure_libc_fn("system", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let raw_rc = self
                    .b
                    .call_ext(sys_b, alloc::vec![cstr], FpMask::EMPTY, false);
                if let Some(Some(es)) = args.get(2) {
                    let exit_code = if self.m.target.is_windows() {
                        raw_rc
                    } else {
                        let shifted = self.b.binop_imm(BinOp::Shr, raw_rc, 8);
                        self.b.binop_imm(BinOp::And, shifted, 0xff)
                    };
                    let ptr = self.eval_lvalue_ptr(es);
                    let (_, sk, _, _, _) = load_store_for_scalar(es.ty.base);
                    self.b.store(ptr, exit_code, sk);
                }
                if let Some(Some(cs)) = args.get(3) {
                    let ptr = self.eval_lvalue_ptr(cs);
                    let (_, sk, _, _, _) = load_store_for_scalar(cs.ty.base);
                    let z = self.b.imm(0);
                    self.b.store(ptr, z, sk);
                }
            }
        }
    }

    fn emit_mvbits_scalar(
        &mut self,
        fv: ValueId,
        fpos: ValueId,
        len: ValueId,
        tptr: ValueId,
        to_base: BaseType,
        tpos: ValueId,
    ) {
        let (lk, sk, _, _, _) = load_store_for_scalar(to_base);
        let tv = self.b.load(tptr, lk);
        let mask = self.emit_bitmask(len);
        let z = self.b.imm(0);
        let bits = self.emit_guarded_shift(BinOp::Shru, fv, fpos, 64, z);
        let extracted = self.b.binop(BinOp::And, bits, mask);
        let ins = self.emit_guarded_shift(BinOp::Shl, extracted, tpos, 64, z);
        let clr_mask = self.emit_guarded_shift(BinOp::Shl, mask, tpos, 64, z);
        let inv_mask = self.b.binop_imm(BinOp::Xor, clr_mask, -1);
        let cleared = self.b.binop(BinOp::And, tv, inv_mask);
        let res = self.b.binop(BinOp::Or, cleared, ins);
        self.b.store(tptr, res, sk);
    }

    fn emit_cleanup_allocatables(&mut self, lids: &[LocalId]) {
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

    fn emit_unwind_blocks_until(&mut self, target_loop_id: u32) {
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

    fn emit_cleanup_stack_allocatables(&mut self) {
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
                            let (lk, _, _, is_f32, _) = load_store_for_scalar(bt);
                            let v = self.b.load_local(slot, lk);
                            if is_f32 { self.b.mark_f32(v) } else { v }
                        }
                        _ => {
                            let p = self.eval_local_addr(rl);
                            let (lk, _, _, is_f32, _) = load_store_for_scalar(bt);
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
                if self.m.target == Target::WindowsX64 {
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

    /// Unpack a `RANDOM_SEED` `PUT`/`GET` buffer (array or scalar) into `(base, count, stride, owned)`.
    fn eval_seed_buf(
        &mut self,
        arg: &HirExpr,
        k: i64,
        words: i64,
    ) -> (ValueId, ValueId, ValueId, Option<ValueId>) {
        let (base_p, ext_v, stride_v, own) = if arg.ty.is_array()
            && let RVal::Array {
                desc_ptr,
                owned_buf,
            } = self.eval_expr(arg)
        {
            (
                self.b.load(desc_ptr, LoadKind::I64),
                self.desc_load_i64(desc_ptr, desc_dim_extent_off(0)),
                self.desc_load_i64(desc_ptr, desc_dim_stride_off(0)),
                owned_buf,
            )
        } else {
            (
                self.eval_lvalue_ptr(arg),
                self.b.imm(1),
                self.b.imm(k),
                None,
            )
        };
        let w_v = self.b.imm(words);
        let ext_c = self.clamp_min_i64(ext_v, 0);
        let n_v = self.min_i64(ext_c, w_v);
        (base_p, n_v, stride_v, own)
    }

    /// Populate `VALUE`, `LENGTH`, and `STATUS` out-arguments for `GET_COMMAND_ARGUMENT`
    /// and `GET_ENVIRONMENT_VARIABLE` across the found (`ok_bb`, active) and missing (`bad_bb`) paths.
    fn emit_cstr_query_epilogue(
        &mut self,
        cstr: ValueId,
        args: &[Option<HirExpr>],
        bad_bb: BlockId,
        done_bb: BlockId,
    ) {
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![cstr], FpMask::EMPTY, false);
        let trunc_s = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        self.b.store_local(trunc_s, z0, StoreKind::I64);
        if let Some(Some(val_e)) = args.get(1) {
            let pres = self.optional_arg_present_val(val_e);
            self.emit_if_present(pres, |this| {
                if let RVal::Char { ptr: dp, len: dl } = this.eval_expr(val_e) {
                    let cp_pc = ensure_str_copy(this.m);
                    this.b.call(
                        cp_pc,
                        alloc::vec![dp, dl, cstr, slen],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    let tr = this.b.binop(BinOp::Lt, dl, slen);
                    this.b.store_local(trunc_s, tr, StoreKind::I64);
                }
            });
        }
        if let Some(Some(len_e)) = args.get(2) {
            let pres = self.optional_arg_present_val(len_e);
            self.emit_if_present(pres, |this| {
                let lp = this.eval_lvalue_ptr(len_e);
                let (_, sk, _, _, _) = load_store_for_scalar(len_e.ty.base);
                this.b.store(lp, slen, sk);
            });
        }
        if let Some(Some(st_e)) = args.get(3) {
            let pres = self.optional_arg_present_val(st_e);
            self.emit_if_present(pres, |this| {
                let sp = this.eval_lvalue_ptr(st_e);
                let t = this.b.load_local(trunc_s, LoadKind::I64);
                let st_v = this.b.neg(t);
                let (_, sk, _, _, _) = load_store_for_scalar(st_e.ty.base);
                this.b.store(sp, st_v, sk);
            });
        }
        self.b.jmp(done_bb);

        self.b.switch_to(bad_bb);
        if let Some(Some(val_e)) = args.get(1) {
            let pres = self.optional_arg_present_val(val_e);
            self.emit_if_present(pres, |this| {
                if let RVal::Char { ptr: dp, len: dl } = this.eval_expr(val_e) {
                    let cp_pc = ensure_str_copy(this.m);
                    let empty = this.m.intern_bytes(b"", false);
                    let ep = this.b.imm_data(empty);
                    let z = this.b.imm(0);
                    this.b.call(
                        cp_pc,
                        alloc::vec![dp, dl, ep, z],
                        4,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                }
            });
        }
        if let Some(Some(len_e)) = args.get(2) {
            let pres = self.optional_arg_present_val(len_e);
            self.emit_if_present(pres, |this| {
                let lp = this.eval_lvalue_ptr(len_e);
                let z = this.b.imm(0);
                let (_, sk, _, _, _) = load_store_for_scalar(len_e.ty.base);
                this.b.store(lp, z, sk);
            });
        }
        if let Some(Some(st_e)) = args.get(3) {
            let pres = self.optional_arg_present_val(st_e);
            self.emit_if_present(pres, |this| {
                let sp = this.eval_lvalue_ptr(st_e);
                let one = this.b.imm(1);
                let (_, sk, _, _, _) = load_store_for_scalar(st_e.ty.base);
                this.b.store(sp, one, sk);
            });
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn cmp_select_i64(&mut self, op: BinOp, a: ValueId, b: ValueId) -> ValueId {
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
        let malloc_b =
            self.m
                .ensure_libc_fn("malloc", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let req = self.clamp_min_i64(nbytes, 1);
        self.b
            .call_ext(malloc_b, alloc::vec![req], FpMask::EMPTY, false)
    }

    pub(crate) fn emit_calloc(&mut self, nbytes: ValueId) -> ValueId {
        let calloc_b = self.m.ensure_libc_fn(
            "calloc",
            &[Ty::LongLong as i64, Ty::LongLong as i64],
            Ty::LongLong as i64,
            false,
        );
        let one = self.b.imm(1);
        let req = self.clamp_min_i64(nbytes, 1);
        self.b
            .call_ext(calloc_b, alloc::vec![one, req], FpMask::EMPTY, false)
    }

    pub(crate) fn emit_free(&mut self, ptr: ValueId) {
        let free_b = self
            .m
            .ensure_libc_fn("free", &[Ty::LongLong as i64], 0, false);
        self.b
            .call_ext(free_b, alloc::vec![ptr], FpMask::EMPTY, false);
    }

    pub(crate) fn emit_guarded_memcpy(&mut self, dst: ValueId, src: ValueId, n: ValueId) {
        let pos = self.b.binop_imm(BinOp::Gt, n, 0);
        let cp = self.b.new_block();
        let ok = self.b.new_block();
        self.b.branch_nonzero(pos, cp, ok);
        self.b.switch_to(cp);
        let memcpy_b = self.m.ensure_libc_fn(
            "memcpy",
            &[
                Ty::LongLong as i64,
                Ty::LongLong as i64,
                Ty::LongLong as i64,
            ],
            Ty::LongLong as i64,
            false,
        );
        self.b
            .call_ext(memcpy_b, alloc::vec![dst, src, n], FpMask::EMPTY, false);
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
            &[Ty::LongLong as i64, Ty::Int as i64, Ty::LongLong as i64],
            Ty::LongLong as i64,
            false,
        );
        let bv = self.b.imm(byte);
        self.b
            .call_ext(memset_b, alloc::vec![dst, bv, n], FpMask::EMPTY, false);
        self.b.jmp(ok);
        self.b.switch_to(ok);
    }
}

fn is_elemental_where_intrinsic(kind: IntrinsicFnKind) -> bool {
    use IntrinsicFnKind::*;
    !matches!(
        kind,
        Sum | Product
            | Maxval
            | Minval
            | Maxloc
            | Minloc
            | All
            | Any
            | Count
            | DotProduct
            | Matmul
            | Transpose
            | Pack
            | Unpack
            | Spread
            | Reshape
            | Cshift
            | Eoshift
            | Transfer
            | Size
            | Shape
            | Lbound
            | Ubound
            | Allocated
            | Associated
            | Present
            | Len
            | Trim
            | Repeat
            | Null
            | CLoc
            | CAssociated
            | CommandArgumentCount
            | Etime
    )
}

enum ScalarSnapClean {
    None,
    HeapBuf(ValueId),
    DerivedAlloc(ValueId, DerivedId),
}

#[derive(Clone, Copy)]
struct EvalTriplet {
    var: LocalId,
    start_s: i64,
    step_s: i64,
    trips_s: i64,
}

enum ForallSpace<'a> {
    Rect {
        triplets: &'a [EvalTriplet],
        mask_buf: Option<ValueId>,
    },
    Tri {
        outer: &'a ForallSpace<'a>,
        inner_trips_buf: ValueId,
        inner_headers: &'a [HirForallTriplet],
        tri_mask_buf: Option<ValueId>,
    },
}

fn collect_forall_space_vars(space: &ForallSpace<'_>, out: &mut BTreeSet<LocalId>) {
    match space {
        ForallSpace::Rect { triplets, .. } => {
            for t in *triplets {
                out.insert(t.var);
            }
        }
        ForallSpace::Tri {
            outer,
            inner_headers,
            ..
        } => {
            collect_forall_space_vars(outer, out);
            for h in *inner_headers {
                out.insert(h.var);
            }
        }
    }
}

fn emit_forall_space_action<'a, 'm>(
    this: &mut FuncIrGen<'a, 'm>,
    space: &ForallSpace<'_>,
    action: &mut dyn FnMut(&mut FuncIrGen<'a, 'm>),
) {
    match space {
        ForallSpace::Rect { triplets, mask_buf } => {
            let mask_state = mask_buf.map(|mbuf| {
                let s = this.b.alloc_synthetic_local();
                let z = this.b.imm(0);
                this.b.store_local(s, z, StoreKind::I64);
                (mbuf, s)
            });
            emit_nested_action(this, triplets, mask_state, action);
        }
        ForallSpace::Tri {
            outer,
            inner_trips_buf,
            inner_headers,
            tri_mask_buf,
        } => {
            let z = this.b.imm(0);
            let oi_s = this.b.alloc_synthetic_local();
            this.b.store_local(oi_s, z, StoreKind::I64);
            let inner_ms = tri_mask_buf.map(|tmb| {
                let s = this.b.alloc_synthetic_local();
                this.b.store_local(s, z, StoreKind::I64);
                (tmb, s)
            });
            emit_forall_space_action(this, outer, &mut |t1| {
                let oi = t1.b.load_local(oi_s, LoadKind::I64);
                let noi = t1.b.binop_imm(BinOp::Add, oi, 1);
                t1.b.store_local(oi_s, noi, StoreKind::I64);
                let (itrips, _) = t1.load_snap_triplets(*inner_trips_buf, oi, inner_headers);
                emit_nested_action(t1, &itrips, inner_ms, action);
            });
        }
    }
}

fn emit_nested_action<'a, 'm>(
    this: &mut FuncIrGen<'a, 'm>,
    triplets: &[EvalTriplet],
    mask_state: Option<(ValueId, i64)>,
    action: &mut dyn FnMut(&mut FuncIrGen<'a, 'm>),
) {
    if let Some((first, rest)) = triplets.split_first() {
        let s_val = this.b.load_local(first.start_s, LoadKind::I64);
        let trips = this.b.load_local(first.trips_s, LoadKind::I64);
        let rem_slot = this.b.alloc_synthetic_local();
        this.b.store_local(rem_slot, trips, StoreKind::I64);
        this.store_local_i64(first.var, s_val);

        let loop_bb = this.b.new_block();
        let body_bb = this.b.new_block();
        let done_bb = this.b.new_block();
        this.b.jmp(loop_bb);

        this.b.switch_to(loop_bb);
        let t = this.b.load_local(rem_slot, LoadKind::I64);
        let nz = this.b.binop_imm(BinOp::Ne, t, 0);
        this.b.branch_nonzero(nz, body_bb, done_bb);

        this.b.switch_to(body_bb);
        this.terminated = false;
        emit_nested_action(this, rest, mask_state, action);
        let cur = this.load_local_i64(first.var);
        let st = this.b.load_local(first.step_s, LoadKind::I64);
        let next = this.b.binop(BinOp::Add, cur, st);
        this.store_local_i64(first.var, next);
        let t2 = this.b.load_local(rem_slot, LoadKind::I64);
        let nt = this.b.binop_imm(BinOp::Sub, t2, 1);
        this.b.store_local(rem_slot, nt, StoreKind::I64);
        this.b.jmp(loop_bb);

        this.b.switch_to(done_bb);
        this.terminated = false;
    } else if let Some((mbuf, midx_s)) = mask_state {
        let mi = this.b.load_local(midx_s, LoadKind::I64);
        let nmi = this.b.binop_imm(BinOp::Add, mi, 1);
        this.b.store_local(midx_s, nmi, StoreKind::I64);
        let mp = this.b.binop(BinOp::Add, mbuf, mi);
        let cond = this.b.load(mp, LoadKind::U8);
        let do_bb = this.b.new_block();
        let skip_bb = this.b.new_block();
        this.b.branch_nonzero(cond, do_bb, skip_bb);
        this.b.switch_to(do_bb);
        this.terminated = false;
        action(this);
        if !this.terminated {
            this.b.jmp(skip_bb);
        }
        this.b.switch_to(skip_bb);
        this.terminated = false;
    } else {
        action(this);
    }
}

fn emit_scatter_loop(
    this: &mut FuncIrGen<'_, '_>,
    total_cnt: ValueId,
    mut body: impl FnMut(&mut FuncIrGen<'_, '_>, ValueId),
) {
    let k_s = this.b.alloc_synthetic_local();
    let z = this.b.imm(0);
    this.b.store_local(k_s, z, StoreKind::I64);
    let head = this.b.new_block();
    let bbb = this.b.new_block();
    let exit = this.b.new_block();
    this.b.jmp(head);
    this.b.switch_to(head);
    let kv = this.b.load_local(k_s, LoadKind::I64);
    let lt = this.b.binop(BinOp::Lt, kv, total_cnt);
    this.b.branch_nonzero(lt, bbb, exit);
    this.b.switch_to(bbb);
    body(this, kv);
    let nk = this.b.binop_imm(BinOp::Add, kv, 1);
    this.b.store_local(k_s, nk, StoreKind::I64);
    this.b.jmp(head);
    this.b.switch_to(exit);
}

fn hir_expr_mentions_any_local(e: &HirExpr, locals: &BTreeSet<LocalId>) -> bool {
    let mut refs = Vec::new();
    collect_hir_expr_local_refs(e, &mut refs);
    refs.iter().any(|lid| locals.contains(lid))
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    fn is_lazy_where_expr(&self, e: &HirExpr, rank: usize) -> bool {
        if e.ty.is_scalar() || e.ty.rank() != rank {
            return false;
        }
        match &e.kind {
            HirExprKind::Cast { .. } | HirExprKind::Unary { .. } | HirExprKind::Binary { .. } => {
                true
            }
            HirExprKind::IntrinsicCall { kind, args, .. } => {
                is_elemental_where_intrinsic(*kind)
                    && args.iter().enumerate().all(|(i, a)| {
                        a.as_ref().is_none_or(|ae| {
                            (ae.ty.is_scalar() || ae.ty.rank() == rank)
                                && !(super::intrinsics::is_intrinsic_optional_pos(*kind, i)
                                    && self.expr_may_be_absent(ae))
                        })
                    })
            }
            HirExprKind::Call {
                is_elemental: true,
                args,
                ..
            } => {
                !matches!(e.ty.base, BaseType::Character(CharLen::Assumed))
                    && args.iter().all(|a| match a {
                        HirCallArg::Absent { .. } => true,
                        HirCallArg::Expr {
                            expr,
                            is_value,
                            pass_as_descriptor,
                            is_proc_arg,
                            formal_is_opt_non_ap,
                            force_copy,
                            ..
                        } => {
                            let eff = match &expr.kind {
                                HirExprKind::Cast { expr: inner, .. }
                                    if *formal_is_opt_non_ap && *is_value && !*force_copy =>
                                {
                                    inner.as_ref()
                                }
                                _ => expr,
                            };
                            let is_opt = matches!(
                                &eff.kind,
                                HirExprKind::Local(lid) if self.is_optional_param_local(*lid)
                            );
                            !is_opt
                                && !self.is_allocatable_or_pointer_expr(eff)
                                && !super::expr::is_null_intrinsic_expr(eff)
                                && !pass_as_descriptor
                                && !is_proc_arg
                                && (expr.ty.is_scalar() || expr.ty.rank() == rank)
                        }
                    })
            }
            _ => false,
        }
    }

    fn collect_lazy_leaves<'b>(&self, e: &'b HirExpr, rank: usize, out: &mut Vec<&'b HirExpr>) {
        if !self.is_lazy_where_expr(e, rank) {
            out.push(e);
            return;
        }
        match &e.kind {
            HirExprKind::Cast { expr: inner, .. } | HirExprKind::Unary { expr: inner, .. } => {
                self.collect_lazy_leaves(inner, rank, out);
            }
            HirExprKind::Binary { lhs, rhs, .. } => {
                self.collect_lazy_leaves(lhs, rank, out);
                self.collect_lazy_leaves(rhs, rank, out);
            }
            HirExprKind::IntrinsicCall { args, .. } => {
                for ae in args.iter().flatten() {
                    self.collect_lazy_leaves(ae, rank, out);
                }
            }
            HirExprKind::Call {
                is_elemental: true,
                args,
                ..
            } => {
                for a in args {
                    if let HirCallArg::Expr { expr: ae, .. } = a {
                        self.collect_lazy_leaves(ae, rank, out);
                    }
                }
            }
            _ => out.push(e),
        }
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
