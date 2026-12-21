//! Statement and control-flow lowering from Hare HIR to `badc` SSA.

use alloc::format;
use alloc::vec::Vec;

use crate::c5::ir::{BinOp as SsaBinOp, LoadKind, StoreKind, ValueId};

use super::super::ast::{BinOp, ForKind};
use super::super::error::Loc;
use super::super::hir::{
    FixedAbort, HirBindDest, HirBinding, HirExpr, HirExprKind, HirIterTarget, HirMatchCase,
    HirSwitchCase, LocalId, ScopeId,
};
use super::super::types::{ArrayKind, TyKind, TypeId};
use super::abi;
use super::{EvalVal, FuncLowerer, LocalStorage, ScopeLower};

pub(crate) struct ForArgs<'a> {
    pub scope: ScopeId,
    pub kind: ForKind,
    pub bindings: Option<&'a HirExpr>,
    pub cond: Option<&'a HirExpr>,
    pub afterthought: Option<&'a HirExpr>,
    pub body: &'a HirExpr,
    pub else_br: Option<&'a HirExpr>,
    pub iter_target: Option<&'a HirIterTarget>,
    pub res_ty: TypeId,
}

impl<'a, 'b> FuncLowerer<'a, 'b> {
    fn finish_scope_result(
        &mut self,
        end_bb: u32,
        res_slot: Option<i64>,
        res_ty: TypeId,
    ) -> EvalVal {
        self.b.switch_to(end_bb);
        if self.ts().dealias(res_ty) == TypeId::NEVER {
            self.b.unreachable();
            return EvalVal::Void;
        }
        match res_slot {
            Some(slot) => self.load_val_from_slot(slot, res_ty),
            None => EvalVal::Void,
        }
    }

    pub(crate) fn lower_compound(
        &mut self,
        scope: ScopeId,
        stmts: &[HirExpr],
        res_ty: TypeId,
    ) -> EvalVal {
        let yield_bb = self.b.new_block();
        let res_slot = self.alloc_temp_for(res_ty);
        let sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: scope,
            break_bb: None,
            continue_bb: None,
            yield_bb: Some(yield_bb),
            result_slot: res_slot.map(|s| (s, res_ty)),
            defers: Vec::new(),
        });

        for s in stmts {
            if !self.b.is_block_open() {
                break;
            }
            let _ = self.lower_expr(s);
        }

        if self.b.is_block_open() {
            if let Some(slot) = res_slot {
                self.store_coerced_to_slot(slot, EvalVal::Void, TypeId::VOID, res_ty);
            }
            self.run_defers_down_to(sc_idx);
            if self.b.is_block_open() {
                self.b.jmp(yield_bb);
            }
        }
        self.scopes.pop();
        self.finish_scope_result(yield_bb, res_slot, res_ty)
    }

    pub(crate) fn lower_bindings(&mut self, items: &[HirBinding]) {
        for item in items {
            let val = self.lower_expr(&item.init);
            if !self.b.is_block_open() {
                return;
            }
            self.bind_value(&item.dest, val, item.init.ty);
        }
    }

    fn bind_value(&mut self, dest: &HirBindDest, val: EvalVal, val_ty: TypeId) {
        match dest {
            HirBindDest::Discard => {}
            HirBindDest::Local(lid) => self.store_local_var(*lid, val, val_ty),
            HirBindDest::Tuple(slots) => {
                let base = self.materialize_addr(val, val_ty);
                for (off, lid_opt) in slots {
                    let Some(lid) = lid_opt else {
                        continue;
                    };
                    let Some(storage) = self.locals.get(lid.0 as usize).copied() else {
                        continue;
                    };
                    let (slot, l_ty) = match storage {
                        LocalStorage::ZeroSized => continue,
                        LocalStorage::Scalar { slot, ty }
                        | LocalStorage::Aggregate { slot, ty } => (slot, ty),
                    };
                    let faddr = self.offset_ptr(base, *off as i64);
                    let fv = self.read_val_from_addr(faddr, l_ty);
                    self.store_val_to_slot(slot, fv, l_ty);
                }
            }
        }
    }

    pub(crate) fn store_local_var(&mut self, lid: LocalId, val: EvalVal, val_ty: TypeId) {
        if let Some(LocalStorage::Scalar { slot, ty } | LocalStorage::Aggregate { slot, ty }) =
            self.locals.get(lid.0 as usize).copied()
        {
            self.store_coerced_to_slot(slot, val, val_ty, ty);
        }
    }

    pub(crate) fn lower_assign(
        &mut self,
        op: Option<BinOp>,
        target: Option<&HirExpr>,
        value: &HirExpr,
    ) {
        let Some(targ) = target else {
            let _ = self.lower_expr(value);
            return;
        };
        // Slice-element copy assignment: `s[a..b] = rhs`.
        if op.is_none() && matches!(targ.kind, HirExprKind::Slice { .. }) {
            self.lower_slice_assign(targ, value);
            return;
        }
        let align = u8::from(self.is_packed_access(targ));
        let addr = self.lower_lvalue(targ);
        if !self.b.is_block_open() {
            return;
        }
        let Some(bop) = op else {
            let v = self.lower_expr(value);
            if !self.b.is_block_open() {
                return;
            }
            self.write_val_to_addr_aligned(addr, v, targ.ty, align);
            return;
        };

        if matches!(bop, BinOp::Land | BinOp::Lor) {
            let cur = self.b.load_at(addr, LoadKind::U8, false, align);
            let rhs_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            if bop == BinOp::Land {
                self.b.branch_zero(cur, done_bb, rhs_bb);
            } else {
                self.b.branch_nonzero(cur, done_bb, rhs_bb);
            }
            self.b.switch_to(rhs_bb);
            let rv = self.lower_expr(value);
            if self.b.is_block_open() {
                let rs = self.as_scalar(rv);
                self.b.store_at(addr, rs, StoreKind::I8, false, align);
                self.b.jmp(done_bb);
            }
            self.b.switch_to(done_bb);
            return;
        }

        let cur_v = self.read_val_from_addr_aligned(addr, targ.ty, align);
        let rv = self.lower_expr(value);
        if !self.b.is_block_open() {
            return;
        }
        let ls = self.as_scalar(cur_v);
        let rs = self.as_scalar(rv);
        let new_val = if matches!(bop, BinOp::Shl | BinOp::Shr) {
            self.emit_shift(targ.ty, value.ty, bop, ls, rs)
        } else {
            self.emit_scalar_binop(targ.ty, targ.ty, bop, ls, rs)
        };
        let sk = abi::store_kind(self.ts(), targ.ty);
        self.b.store_at(addr, new_val, sk, false, align);
    }

    fn lower_slice_assign(&mut self, targ: &HirExpr, value: &HirExpr) {
        let lhs_ev = self.lower_expr(targ);
        if !self.b.is_block_open() {
            return;
        }
        let lhs_addr = self.materialize_addr(lhs_ev, targ.ty);
        let rhs_ev = self.lower_expr(value);
        if !self.b.is_block_open() {
            return;
        }
        let elem_ty = self.slice_elem_of(targ.ty);
        let esz = self.elem_size_of(elem_ty);
        let (dst_ptr, dst_len) = self.load_slice_ptr_len(lhs_addr, 0);

        match self.ts().get(self.ts().dealias(value.ty)).kind {
            TyKind::Array {
                kind: ArrayKind::Expandable(n),
                ..
            } => {
                let src_base = self.materialize_addr(rhs_ev, value.ty);
                let min_n = self.b.imm(n as i64);
                let ok = self.b.binop(SsaBinOp::Uge, dst_len, min_n);
                self.emit_assert_cond_fixed(targ.loc, ok, FixedAbort::Oob);
                self.emit_clamped_expand_copy(dst_ptr, src_base, n, dst_len, esz);
            }
            _ => {
                let rhs_addr = self.materialize_addr(rhs_ev, value.ty);
                let (src_ptr, src_len) = self.load_slice_ptr_len(rhs_addr, 0);
                let eq = self.b.binop(SsaBinOp::Eq, dst_len, src_len);
                self.emit_assert_cond_fixed(targ.loc, eq, FixedAbort::Oob);
                if esz > 0 {
                    let bytes = self.b.binop_imm(SsaBinOp::Mul, dst_len, esz as i64);
                    self.emit_nonzero_memop(dst_ptr, src_ptr, bytes, true);
                }
            }
        }
    }

    pub(crate) fn lower_if(
        &mut self,
        cond: &HirExpr,
        then_br: &HirExpr,
        else_br: Option<&HirExpr>,
        res_ty: TypeId,
    ) -> EvalVal {
        let cv = self.lower_expr(cond);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let cs = self.as_scalar(cv);
        let res_slot = self.alloc_temp_for(res_ty);
        let then_bb = self.b.new_block();
        let else_bb = self.b.new_block();
        let merge_bb = self.b.new_block();
        self.b.branch_zero(cs, else_bb, then_bb);

        self.b.switch_to(then_bb);
        let tv = self.lower_expr(then_br);
        if self.b.is_block_open() {
            if let Some(slot) = res_slot {
                self.store_coerced_to_slot(slot, tv, then_br.ty, res_ty);
            }
            self.b.jmp(merge_bb);
        }

        self.b.switch_to(else_bb);
        if let Some(eb) = else_br {
            let ev = self.lower_expr(eb);
            if self.b.is_block_open() {
                if let Some(slot) = res_slot {
                    self.store_coerced_to_slot(slot, ev, eb.ty, res_ty);
                }
                self.b.jmp(merge_bb);
            }
        } else {
            if let Some(slot) = res_slot {
                self.store_coerced_to_slot(slot, EvalVal::Void, TypeId::VOID, res_ty);
            }
            self.b.jmp(merge_bb);
        }

        self.finish_scope_result(merge_bb, res_slot, res_ty)
    }

    pub(crate) fn lower_if_let(
        &mut self,
        local: Option<LocalId>,
        expected_ty: TypeId,
        init: &HirExpr,
        then_br: &HirExpr,
        else_br: Option<&HirExpr>,
        res_ty: TypeId,
    ) -> EvalVal {
        let init_v = self.lower_expr(init);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let res_slot = self.alloc_temp_for(res_ty);
        let then_bb = self.b.new_block();
        let else_bb = self.b.new_block();
        let merge_bb = self.b.new_block();

        let from_d = self.ts().dealias(init.ty);
        let (matched, extracted) = match self.ts().get(from_d).kind.clone() {
            TyKind::Pointer { nullable, referent }
                if matches!(
                    self.ts().get(self.ts().dealias(referent)).kind,
                    TyKind::Tagged(_)
                ) =>
            {
                let p = self.as_scalar(init_v);
                let ok = self.emit_ptr_tagged_test(p, nullable, referent, expected_ty);
                (ok, IfLetExtract::PtrTagged { ptr: p, referent })
            }
            TyKind::Pointer { nullable: true, .. } => {
                let p = self.as_scalar(init_v);
                let z = self.b.imm(0);
                let ok = if self.ts().dealias(expected_ty) == TypeId::NULL {
                    self.b.binop(SsaBinOp::Eq, p, z)
                } else {
                    self.b.binop(SsaBinOp::Ne, p, z)
                };
                (ok, IfLetExtract::Ptr(p))
            }
            TyKind::Tagged(_) => {
                let addr = self.materialize_addr(init_v, init.ty);
                let ok = self.emit_tag_matches(addr, init.ty, expected_ty);
                (ok, IfLetExtract::Tagged(addr))
            }
            _ => (self.b.imm(1), IfLetExtract::Val(init_v)),
        };

        self.b.branch_zero(matched, else_bb, then_bb);

        self.b.switch_to(then_bb);
        if let Some(lid) = local {
            let val = match extracted {
                IfLetExtract::Ptr(p) => {
                    if abi::is_zero_sized(self.ts(), expected_ty) {
                        EvalVal::Void
                    } else {
                        EvalVal::Scalar(p)
                    }
                }
                IfLetExtract::PtrTagged { ptr, referent } => {
                    self.emit_ptr_tagged_extract(ptr, referent, expected_ty)
                }
                IfLetExtract::Tagged(addr) => self.extract_tagged_value(addr, init.ty, expected_ty),
                IfLetExtract::Val(v) => v,
            };
            self.store_local_var(lid, val, expected_ty);
        }
        let tv = self.lower_expr(then_br);
        if self.b.is_block_open() {
            if let Some(slot) = res_slot {
                self.store_coerced_to_slot(slot, tv, then_br.ty, res_ty);
            }
            self.b.jmp(merge_bb);
        }

        self.b.switch_to(else_bb);
        if let Some(eb) = else_br {
            let ev = self.lower_expr(eb);
            if self.b.is_block_open() {
                if let Some(slot) = res_slot {
                    self.store_coerced_to_slot(slot, ev, eb.ty, res_ty);
                }
                self.b.jmp(merge_bb);
            }
        } else {
            if let Some(slot) = res_slot {
                self.store_coerced_to_slot(slot, EvalVal::Void, TypeId::VOID, res_ty);
            }
            self.b.jmp(merge_bb);
        }

        self.finish_scope_result(merge_bb, res_slot, res_ty)
    }

    pub(crate) fn lower_for(&mut self, args: ForArgs<'_>) -> EvalVal {
        let res_slot = self.alloc_temp_for(args.res_ty);
        let cond_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let step_bb = self.b.new_block();
        let else_bb = self.b.new_block();
        let exit_bb = self.b.new_block();

        let outer_sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: args.scope,
            break_bb: Some(exit_bb),
            continue_bb: Some(step_bb),
            yield_bb: None,
            result_slot: res_slot.map(|s| (s, args.res_ty)),
            defers: Vec::new(),
        });

        enum IterState {
            None,
            SliceOrArr {
                ptr_slot: i64,
                len_slot: i64,
                idx_slot: i64,
                elem_ty: TypeId,
                elem_align: u8,
                by_ptr: bool,
            },
            Iterator,
        }

        let iter_state = match args.kind {
            ForKind::Accumulator => {
                if let Some(b_expr) = args.bindings {
                    let _ = self.lower_expr(b_expr);
                }
                IterState::None
            }
            ForKind::EachValue | ForKind::EachPointer => {
                let Some(it) = args.iter_target else {
                    self.scopes.pop();
                    return EvalVal::Void;
                };
                let (data_ptr, len_val, elem_ty, elem_align) =
                    self.eval_for_each_source(&it.source);
                if !self.b.is_block_open() {
                    self.scopes.pop();
                    return EvalVal::Void;
                }
                let ptr_slot = self.b.alloc_synthetic_local();
                let len_slot = self.b.alloc_synthetic_local();
                let idx_slot = self.b.alloc_synthetic_local();
                self.b.store_local(ptr_slot, data_ptr, StoreKind::I64);
                self.b.store_local(len_slot, len_val, StoreKind::I64);
                let z = self.b.imm(0);
                self.b.store_local(idx_slot, z, StoreKind::I64);
                IterState::SliceOrArr {
                    ptr_slot,
                    len_slot,
                    idx_slot,
                    elem_ty,
                    elem_align,
                    by_ptr: args.kind == ForKind::EachPointer,
                }
            }
            ForKind::EachIterator => IterState::Iterator,
        };

        if self.b.is_block_open() {
            self.b.jmp(cond_bb);
        }

        self.b.switch_to(cond_bb);
        match iter_state {
            IterState::None => {
                if let Some(c) = args.cond {
                    let cv = self.lower_expr(c);
                    if self.b.is_block_open() {
                        let cs = self.as_scalar(cv);
                        self.b.branch_zero(cs, else_bb, body_bb);
                    }
                } else {
                    self.b.jmp(body_bb);
                }
            }
            IterState::SliceOrArr {
                ptr_slot,
                len_slot,
                idx_slot,
                elem_ty,
                elem_align,
                by_ptr,
            } => {
                let idx = self.b.load_local(idx_slot, LoadKind::I64);
                let len = self.b.load_local(len_slot, LoadKind::I64);
                let lt = self.b.binop(SsaBinOp::Ult, idx, len);
                let bind_bb = self.b.new_block();
                self.b.branch_zero(lt, else_bb, bind_bb);
                self.b.switch_to(bind_bb);
                let base = self.b.load_local(ptr_slot, LoadKind::I64);
                let esz = self.elem_size_of(elem_ty);
                let eaddr = if esz == 0 {
                    base
                } else {
                    let off = self.b.binop_imm(SsaBinOp::Mul, idx, esz as i64);
                    self.b.binop(SsaBinOp::Add, base, off)
                };
                if let Some(it) = args.iter_target {
                    if by_ptr {
                        self.bind_value(&it.dest, EvalVal::Scalar(eaddr), it.elem_ty);
                    } else {
                        let ev = self.read_val_from_addr_aligned(eaddr, elem_ty, elem_align);
                        self.bind_value(&it.dest, ev, elem_ty);
                    }
                }
                self.b.jmp(body_bb);
            }
            IterState::Iterator => {
                if let Some(it) = args.iter_target {
                    let iv = self.lower_expr(&it.source);
                    if self.b.is_block_open() {
                        let addr = self.materialize_addr(iv, it.source.ty);
                        let done_member = match &self.ts().get(self.ts().dealias(it.source.ty)).kind
                        {
                            TyKind::Tagged(ms) => ms
                                .iter()
                                .copied()
                                .find(|&m| self.ts().dealias(m) == TypeId::DONE)
                                .unwrap_or(TypeId::DONE),
                            _ => TypeId::DONE,
                        };
                        let is_done = self.emit_tag_matches(addr, it.source.ty, done_member);
                        let bind_bb = self.b.new_block();
                        self.b.branch_nonzero(is_done, else_bb, bind_bb);
                        self.b.switch_to(bind_bb);
                        let rem_ty = it.elem_ty;
                        let ev = self.extract_tagged_value(addr, it.source.ty, rem_ty);
                        self.bind_value(&it.dest, ev, rem_ty);
                        self.b.jmp(body_bb);
                    }
                }
            }
        }

        // Loop body (with its own per-iteration defer scope).
        self.b.switch_to(body_bb);
        let body_sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: ScopeId(u32::MAX - 1),
            break_bb: None,
            continue_bb: None,
            yield_bb: None,
            result_slot: None,
            defers: Vec::new(),
        });
        let _ = self.lower_expr(args.body);
        if self.b.is_block_open() {
            self.run_defers_down_to(body_sc_idx);
            if self.b.is_block_open() {
                self.b.jmp(step_bb);
            }
        }
        self.scopes.pop();

        // Afterthought / index increment.
        self.b.switch_to(step_bb);
        match iter_state {
            IterState::None => {
                if let Some(af) = args.afterthought {
                    let _ = self.lower_expr(af);
                }
            }
            IterState::SliceOrArr { idx_slot, .. } => {
                let idx = self.b.load_local(idx_slot, LoadKind::I64);
                let nxt = self.b.binop_imm(SsaBinOp::Add, idx, 1);
                self.b.store_local(idx_slot, nxt, StoreKind::I64);
            }
            IterState::Iterator => {}
        }
        if self.b.is_block_open() {
            self.b.jmp(cond_bb);
        }

        // Else branch (normal termination), unreachable for a loop without a condition.
        self.b.switch_to(else_bb);
        if args.kind == ForKind::Accumulator && args.cond.is_none() {
            self.b.unreachable();
        }
        self.run_defers_down_to(outer_sc_idx);
        if self.b.is_block_open() {
            if let Some(eb) = args.else_br {
                let ev = self.lower_expr(eb);
                if self.b.is_block_open() {
                    if let Some(slot) = res_slot {
                        self.store_coerced_to_slot(slot, ev, eb.ty, args.res_ty);
                    }
                    self.b.jmp(exit_bb);
                }
            } else {
                if let Some(slot) = res_slot {
                    self.store_coerced_to_slot(slot, EvalVal::Void, TypeId::VOID, args.res_ty);
                }
                self.b.jmp(exit_bb);
            }
        }

        self.scopes.pop();
        self.finish_scope_result(exit_bb, res_slot, args.res_ty)
    }

    fn eval_for_each_source(&mut self, src: &HirExpr) -> (ValueId, ValueId, TypeId, u8) {
        let mut cur_ty = self.ts().dealias(src.ty);
        let mut ptr_depth = 0usize;
        while let TyKind::Pointer { referent, .. } = self.ts().get(cur_ty).kind {
            cur_ty = self.ts().dealias(referent);
            ptr_depth += 1;
        }
        let packed_src = ptr_depth == 0 && self.is_packed_access(src);
        let base_addr = if ptr_depth > 0 {
            let sv = self.lower_expr(src);
            if !self.b.is_block_open() {
                return (self.b.imm(0), self.b.imm(0), TypeId::U8, 0);
            }
            let mut p = self.as_scalar(sv);
            let ptr_lk = self.ptr_load_kind();
            for _ in 1..ptr_depth {
                p = self.b.load(p, ptr_lk);
            }
            p
        } else {
            let a = self.lower_lvalue(src);
            if !self.b.is_block_open() {
                return (self.b.imm(0), self.b.imm(0), TypeId::U8, 0);
            }
            a
        };
        match self.ts().get(cur_ty).kind {
            TyKind::Slice(elem) => {
                let (dp, len) = self.load_slice_ptr_len(base_addr, u8::from(packed_src));
                (dp, len, elem, 0)
            }
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
            } => (base_addr, self.b.imm(n as i64), elem, u8::from(packed_src)),
            _ => {
                let t = self.ts().format_type(src.ty);
                self.internal_error(format!("for-each over '{t}'"));
                (base_addr, self.b.imm(0), TypeId::U8, 0)
            }
        }
    }

    pub(crate) fn lower_switch(
        &mut self,
        scope: ScopeId,
        value: &HirExpr,
        cases: &[HirSwitchCase],
        res_ty: TypeId,
    ) -> EvalVal {
        let sv = self.lower_expr(value);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let is_str = self.ts().dealias(value.ty) == TypeId::STR;
        let scrut_addr = if is_str {
            Some(self.materialize_addr(sv, value.ty))
        } else {
            None
        };
        let scrut_scalar = if is_str {
            None
        } else {
            Some(self.as_scalar(sv))
        };

        let end_bb = self.b.new_block();
        let res_slot = self.alloc_temp_for(res_ty);
        let sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: scope,
            break_bb: None,
            continue_bb: None,
            yield_bb: Some(end_bb),
            result_slot: res_slot.map(|s| (s, res_ty)),
            defers: Vec::new(),
        });

        let case_bbs: Vec<u32> = (0..cases.len()).map(|_| self.b.new_block()).collect();
        let mut default_bb = None;

        for (i, c) in cases.iter().enumerate() {
            if c.options.is_empty() {
                default_bb = Some(case_bbs[i]);
                continue;
            }
            for opt in &c.options {
                let eq = if let Some(sa) = scrut_addr {
                    let opt_off = self.db.stage_const_object(TypeId::STR, opt) as i64;
                    let opt_addr = self.b.imm_data(opt_off);
                    self.emit_rt_strcmp(sa, opt_addr)
                } else if let Some(ss) = scrut_scalar {
                    let ov_ev = self.lower_const(value.ty, opt);
                    let ov = self.as_scalar(ov_ev);
                    self.b.binop(SsaBinOp::Eq, ss, ov)
                } else {
                    self.b.imm(0)
                };
                let next_check = self.b.new_block();
                self.b.branch_nonzero(eq, case_bbs[i], next_check);
                self.b.switch_to(next_check);
            }
        }
        if let Some(dbb) = default_bb {
            self.b.jmp(dbb);
        } else {
            self.emit_abort_fixed(value.loc, FixedAbort::Unreachable);
        }

        for (i, c) in cases.iter().enumerate() {
            self.b.switch_to(case_bbs[i]);
            let cv = self.lower_expr(&c.body);
            if self.b.is_block_open() {
                if let Some(slot) = res_slot {
                    self.store_coerced_to_slot(slot, cv, c.body.ty, res_ty);
                }
                self.run_defers_down_to(sc_idx);
                if self.b.is_block_open() {
                    self.b.jmp(end_bb);
                }
            }
        }

        self.scopes.pop();
        self.finish_scope_result(end_bb, res_slot, res_ty)
    }

    pub(crate) fn lower_match(
        &mut self,
        scope: ScopeId,
        value: &HirExpr,
        cases: &[HirMatchCase],
        res_ty: TypeId,
    ) -> EvalVal {
        let mv = self.lower_expr(value);
        if !self.b.is_block_open() {
            return EvalVal::Void;
        }
        let vd = self.ts().dealias(value.ty);
        enum MatchScrut {
            Tagged {
                addr: ValueId,
                ty: TypeId,
            },
            PtrTagged {
                ptr: ValueId,
                nullable: bool,
                referent: TypeId,
            },
            NullablePtr {
                ptr: ValueId,
            },
        }
        let scrut = match self.ts().get(vd).kind {
            TyKind::Pointer { nullable, referent }
                if matches!(
                    self.ts().get(self.ts().dealias(referent)).kind,
                    TyKind::Tagged(_)
                ) =>
            {
                MatchScrut::PtrTagged {
                    ptr: self.as_scalar(mv),
                    nullable,
                    referent,
                }
            }
            TyKind::Pointer { nullable: true, .. } => MatchScrut::NullablePtr {
                ptr: self.as_scalar(mv),
            },
            TyKind::Pointer {
                nullable: false,
                referent,
            } => MatchScrut::PtrTagged {
                ptr: self.as_scalar(mv),
                nullable: false,
                referent,
            },
            _ => {
                let addr = self.materialize_addr(mv, value.ty);
                MatchScrut::Tagged { addr, ty: value.ty }
            }
        };

        let end_bb = self.b.new_block();
        let res_slot = self.alloc_temp_for(res_ty);
        let sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: scope,
            break_bb: None,
            continue_bb: None,
            yield_bb: Some(end_bb),
            result_slot: res_slot.map(|s| (s, res_ty)),
            defers: Vec::new(),
        });

        let case_bbs: Vec<u32> = (0..cases.len()).map(|_| self.b.new_block()).collect();
        let mut default_bb = None;
        // A nullable pointer is null or not: with a case for each, the last
        // typed case takes what the tests before it leave, and no value
        // falls through to the abort.
        let is_null = |ty| self.ts().dealias(ty) == TypeId::NULL;
        let typed = || cases.iter().filter_map(|c| c.ty);
        let complete = matches!(scrut, MatchScrut::NullablePtr { .. })
            && typed().any(is_null)
            && typed().any(|ty| !is_null(ty));
        let last_typed = cases.iter().rposition(|c| c.ty.is_some());

        for (i, c) in cases.iter().enumerate() {
            let Some(cty) = c.ty else {
                default_bb = Some(case_bbs[i]);
                continue;
            };
            if complete && Some(i) == last_typed {
                self.b.jmp(case_bbs[i]);
                continue;
            }
            let matched = match scrut {
                MatchScrut::NullablePtr { ptr } => {
                    let z = self.b.imm(0);
                    if self.ts().dealias(cty) == TypeId::NULL {
                        self.b.binop(SsaBinOp::Eq, ptr, z)
                    } else {
                        self.b.binop(SsaBinOp::Ne, ptr, z)
                    }
                }
                MatchScrut::PtrTagged {
                    ptr,
                    nullable,
                    referent,
                } => self.emit_ptr_tagged_test(ptr, nullable, referent, cty),
                MatchScrut::Tagged { addr, ty } => self.emit_tag_matches(addr, ty, cty),
            };
            let next_check = self.b.new_block();
            self.b.branch_nonzero(matched, case_bbs[i], next_check);
            self.b.switch_to(next_check);
        }
        match default_bb {
            _ if complete => {}
            Some(dbb) => self.b.jmp(dbb),
            None => self.emit_abort_fixed(value.loc, FixedAbort::Unreachable),
        }

        for (i, c) in cases.iter().enumerate() {
            self.b.switch_to(case_bbs[i]);
            if let (Some(lid), Some(cty)) = (c.local, c.ty) {
                let bound = match scrut {
                    MatchScrut::NullablePtr { ptr } => {
                        if abi::is_zero_sized(self.ts(), cty) {
                            EvalVal::Void
                        } else {
                            EvalVal::Scalar(ptr)
                        }
                    }
                    MatchScrut::Tagged { addr, ty } => self.extract_tagged_value(addr, ty, cty),
                    MatchScrut::PtrTagged { ptr, referent, .. } => {
                        self.emit_ptr_tagged_extract(ptr, referent, cty)
                    }
                };
                self.store_local_var(lid, bound, cty);
            }
            let cv = self.lower_expr(&c.body);
            if self.b.is_block_open() {
                if let Some(slot) = res_slot {
                    self.store_coerced_to_slot(slot, cv, c.body.ty, res_ty);
                }
                self.run_defers_down_to(sc_idx);
                if self.b.is_block_open() {
                    self.b.jmp(end_bb);
                }
            }
        }

        self.scopes.pop();
        self.finish_scope_result(end_bb, res_slot, res_ty)
    }

    pub(crate) fn lower_scope_exit(
        &mut self,
        target: ScopeId,
        value: Option<&HirExpr>,
        is_yield: bool,
    ) {
        let Some(idx) = self.scopes.iter().rposition(|s| s.id == target) else {
            return;
        };
        let dest_bb_opt = if is_yield {
            self.scopes[idx].yield_bb
        } else {
            self.scopes[idx].break_bb
        };
        let Some(dest_bb) = dest_bb_opt else {
            return;
        };
        let res_slot = self.scopes[idx].result_slot;
        if let Some(v) = value {
            let ev = self.lower_expr(v);
            if !self.b.is_block_open() {
                return;
            }
            if let Some((slot, rty)) = res_slot {
                self.store_coerced_to_slot(slot, ev, v.ty, rty);
            }
        } else if let Some((slot, rty)) = res_slot {
            self.store_coerced_to_slot(slot, EvalVal::Void, TypeId::VOID, rty);
        }
        self.run_defers_down_to(idx);
        if self.b.is_block_open() {
            self.b.jmp(dest_bb);
        }
    }

    pub(crate) fn lower_continue(&mut self, target: ScopeId) {
        let Some(idx) = self.scopes.iter().rposition(|s| s.id == target) else {
            return;
        };
        let Some(dest_bb) = self.scopes[idx].continue_bb else {
            return;
        };
        if idx + 1 < self.scopes.len() {
            self.run_defers_down_to(idx + 1);
        }
        if self.b.is_block_open() {
            self.b.jmp(dest_bb);
        }
    }

    pub(crate) fn lower_return(&mut self, value: Option<&HirExpr>) {
        let ev = match value {
            Some(v) => self.lower_expr(v),
            None => EvalVal::Void,
        };
        if !self.b.is_block_open() {
            return;
        }
        self.emit_return_val(ev);
    }

    pub(crate) fn lower_assert(
        &mut self,
        loc: Loc,
        cond: Option<&HirExpr>,
        message: Option<&HirExpr>,
        fixed: FixedAbort,
    ) {
        let emit_fail = |fl: &mut Self| {
            if let Some(m) = message {
                let mv = fl.lower_expr(m);
                if !fl.b.is_block_open() {
                    return;
                }
                let maddr = fl.materialize_addr(mv, m.ty);
                fl.emit_abort_msg(loc, maddr);
            } else {
                fl.emit_abort_fixed(loc, fixed);
            }
        };
        let Some(c) = cond else {
            emit_fail(self);
            return;
        };
        let cv = self.lower_expr(c);
        if !self.b.is_block_open() {
            return;
        }
        let cs = self.as_scalar(cv);
        let ok_bb = self.b.new_block();
        let fail_bb = self.b.new_block();
        self.b.branch_zero(cs, fail_bb, ok_bb);
        self.b.switch_to(fail_bb);
        emit_fail(self);
        self.b.switch_to(ok_bb);
    }

    /// Store `val` (of type `from_ty`) into `slot` (of type `to_ty`), wrapping into
    /// a tagged union or converting scalar/array/slice representations when `from_ty != to_ty`.
    pub(crate) fn store_coerced_to_slot(
        &mut self,
        slot: i64,
        val: EvalVal,
        from_ty: TypeId,
        to_ty: TypeId,
    ) {
        if abi::is_zero_sized(self.ts(), to_ty) {
            return;
        }
        let from_d = self.ts().dealias(from_ty);
        let to_d = self.ts().dealias(to_ty);
        if from_d == to_d {
            self.store_val_to_slot(slot, val, to_ty);
            return;
        }
        if matches!(self.ts().get(to_d).kind, TyKind::Tagged(_)) {
            // A value the checker leaves unconverted (a yield, a branch) is
            // stored as the member it selects, as `store_as_member` stores it.
            let Some(matched) = self.ts().tagged_select_subtype(to_ty, from_ty) else {
                let ts = self.ts();
                if matches!(ts.get(from_d).kind, TyKind::Tagged(_))
                    && (ts.tagged_subset_compat(to_ty, from_ty)
                        || ts.tagged_subset_compat(from_ty, to_ty))
                {
                    let src = self.materialize_addr(val, from_ty);
                    let copied = self.copy_tagged_to_tagged(src, from_ty, to_ty);
                    self.store_val_to_slot(slot, copied, to_ty);
                } else {
                    let (t, f) = (ts.format_type(to_ty), ts.format_type(from_ty));
                    self.internal_error(format!("'{f}' stored in '{t}' selects no member"));
                }
                return;
            };
            let dst = self.b.local_addr(slot);
            let tag = self.b.imm(self.ts().hash_of(matched) as i64);
            self.b.store(dst, tag, StoreKind::I32);
            if !abi::is_zero_sized(self.ts(), matched) {
                let poff = self.ts().tagged_payload_offset(matched) as i64;
                let paddr = self.b.binop_imm(SsaBinOp::Add, dst, poff);
                let md = self.ts().dealias(matched);
                if md != from_d && matches!(self.ts().get(md).kind, TyKind::Tagged(_)) {
                    let msz = self.ts().size_of(matched) as i64;
                    let mal = self.ts().align_of(matched).max(1) as i64;
                    let sub_slot = self.b.alloc_synthetic_struct(msz, mal);
                    self.store_coerced_to_slot(sub_slot, val, from_ty, matched);
                    let sub_addr = self.b.local_addr(sub_slot);
                    self.b.mcpy(paddr, sub_addr, msz, mal as u32);
                } else {
                    let coerced = self.convert_eval_val(val, from_ty, matched);
                    self.write_val_to_addr(paddr, coerced, matched);
                }
            }
            return;
        }
        let converted = self.convert_eval_val(val, from_ty, to_ty);
        self.store_val_to_slot(slot, converted, to_ty);
    }
}

enum IfLetExtract {
    Ptr(ValueId),
    PtrTagged { ptr: ValueId, referent: TypeId },
    Tagged(ValueId),
    Val(EvalVal),
}
