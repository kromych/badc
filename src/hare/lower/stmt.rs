//! Statement and control-flow lowering from Hare HIR to `badc` SSA.

use alloc::vec::Vec;

use crate::c5::ir::{BinOp as SsaBinOp, LoadKind, StoreKind, ValueId};

use super::super::ast::{BinOp, ForKind};
use super::super::error::Loc;
use super::super::hir::{
    ConstVal, FixedAbort, HirBindDest, HirBinding, HirExpr, HirExprKind, HirIterTarget,
    HirMatchCase, HirSwitchCase, LocalId, ScopeId,
};
use super::super::types::{ArrayKind, TyKind, TypeId};
use super::abi;
use super::{EvalVal, FuncLowerer, LocalStorage, ScopeLower};

impl<'a, 'b> FuncLowerer<'a, 'b> {
    pub(crate) fn lower_compound(
        &mut self,
        scope: ScopeId,
        stmts: &[HirExpr],
        res_ty: TypeId,
    ) -> EvalVal {
        let yield_bb = self.b.new_block();
        let res_slot = self.alloc_temp_for(res_ty).map(|s| (s, res_ty));
        let sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: scope,
            break_bb: None,
            continue_bb: None,
            yield_bb: Some(yield_bb),
            result_slot: res_slot,
            defers: Vec::new(),
        });

        for s in stmts {
            if !self.b.is_block_open() {
                break;
            }
            let _ = self.lower_expr(s);
        }

        if self.b.is_block_open() {
            // Fall off end of block: implicit `void` result if block yields a value (e.g. `(int | void)`).
            if let Some((slot, rty)) = res_slot {
                self.store_coerced_to_slot(slot, EvalVal::Void, TypeId::VOID, rty);
            }
            self.run_defers_down_to(sc_idx);
            if self.b.is_block_open() {
                self.b.jmp(yield_bb);
            }
        }
        self.scopes.pop();
        self.b.switch_to(yield_bb);

        if res_ty == TypeId::NEVER {
            return EvalVal::Void;
        }
        match res_slot {
            Some((slot, rty)) => self.load_val_from_slot(slot, rty),
            None => EvalVal::Void,
        }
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
                    if let Some(lid) = lid_opt {
                        let (l_ty, storage) = match self.locals[lid.0 as usize] {
                            LocalStorage::ZeroSized => continue,
                            LocalStorage::Scalar { ty, .. } => (ty, self.locals[lid.0 as usize]),
                            LocalStorage::Aggregate { ty, .. } => (ty, self.locals[lid.0 as usize]),
                        };
                        let faddr = if *off == 0 {
                            base
                        } else {
                            self.b.binop_imm(SsaBinOp::Add, base, *off as i64)
                        };
                        let fv = self.read_val_from_addr(faddr, l_ty);
                        match storage {
                            LocalStorage::Scalar { slot, ty }
                            | LocalStorage::Aggregate { slot, ty, .. } => {
                                self.store_val_to_slot(slot, fv, ty);
                            }
                            LocalStorage::ZeroSized => {}
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn store_local_var(&mut self, lid: LocalId, val: EvalVal, val_ty: TypeId) {
        match self.locals[lid.0 as usize] {
            LocalStorage::ZeroSized => {}
            LocalStorage::Scalar { slot, ty } | LocalStorage::Aggregate { slot, ty, .. } => {
                self.store_coerced_to_slot(slot, val, val_ty, ty);
            }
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
        let align = if self.is_packed_access(targ) { 1 } else { 0 };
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

        // Short-circuit `&&=` / `||=`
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
        let new_val = self.eval_scalar_binop(targ.ty, bop, ls, rs);
        let sk = abi::store_kind(self.ts(), targ.ty);
        self.b.store_at(addr, new_val, sk, false, align);
    }

    fn lower_slice_assign(&mut self, targ: &HirExpr, value: &HirExpr) {
        let lhs_ev = self.lower_expr(targ);
        let lhs_addr = self.materialize_addr(lhs_ev, targ.ty);
        let rhs_ev = self.lower_expr(value);
        if !self.b.is_block_open() {
            return;
        }
        let elem_ty = match self.ts().get(self.ts().dealias(targ.ty)).kind {
            TyKind::Slice(e) => e,
            _ => TypeId::U8,
        };
        let esz = self.elem_size_of(elem_ty);
        let dst_ptr = self.b.load(lhs_addr, LoadKind::I64);
        let dla = self.b.binop_imm(SsaBinOp::Add, lhs_addr, 8);
        let dst_len = self.b.load(dla, LoadKind::I64);

        match self.ts().get(self.ts().dealias(value.ty)).kind {
            TyKind::Array {
                kind: ArrayKind::Expandable(n),
                ..
            } => {
                let src_base = self.materialize_addr(rhs_ev, value.ty);
                let min_n = self.b.imm(n as i64);
                let ok = self.b.binop(SsaBinOp::Uge, dst_len, min_n);
                self.emit_assert_cond_fixed(targ.loc, ok, FixedAbort::Oob);
                if esz > 0 {
                    let i_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(i_slot, z, StoreKind::I64);
                    let hdr = self.b.new_block();
                    let body = self.b.new_block();
                    let done = self.b.new_block();
                    self.b.jmp(hdr);
                    self.b.switch_to(hdr);
                    let cur = self.b.load_local(i_slot, LoadKind::I64);
                    let lt = self.b.binop(SsaBinOp::Ult, cur, dst_len);
                    self.b.branch_zero(lt, done, body);
                    self.b.switch_to(body);
                    let last_i = self.b.imm(n.saturating_sub(1) as i64);
                    let in_init = self.b.binop(SsaBinOp::Ult, cur, last_i);
                    let sidx_slot = self.b.alloc_synthetic_local();
                    let b1 = self.b.new_block();
                    let b2 = self.b.new_block();
                    let b3 = self.b.new_block();
                    self.b.branch_zero(in_init, b2, b1);
                    self.b.switch_to(b1);
                    self.b.store_local(sidx_slot, cur, StoreKind::I64);
                    self.b.jmp(b3);
                    self.b.switch_to(b2);
                    self.b.store_local(sidx_slot, last_i, StoreKind::I64);
                    self.b.jmp(b3);
                    self.b.switch_to(b3);
                    let sidx = self.b.load_local(sidx_slot, LoadKind::I64);
                    let soff = self.b.binop_imm(SsaBinOp::Mul, sidx, esz as i64);
                    let doff = self.b.binop_imm(SsaBinOp::Mul, cur, esz as i64);
                    let sp = self.b.binop(SsaBinOp::Add, src_base, soff);
                    let dp = self.b.binop(SsaBinOp::Add, dst_ptr, doff);
                    let eb = self.b.imm(esz as i64);
                    self.emit_rt_memcpy(dp, sp, eb);
                    let nxt = self.b.binop_imm(SsaBinOp::Add, cur, 1);
                    self.b.store_local(i_slot, nxt, StoreKind::I64);
                    self.b.jmp(hdr);
                    self.b.switch_to(done);
                }
            }
            _ => {
                let rhs_addr = self.materialize_addr(rhs_ev, value.ty);
                let src_ptr = self.b.load(rhs_addr, LoadKind::I64);
                let rla = self.b.binop_imm(SsaBinOp::Add, rhs_addr, 8);
                let src_len = self.b.load(rla, LoadKind::I64);
                let eq = self.b.binop(SsaBinOp::Eq, dst_len, src_len);
                self.emit_assert_cond_fixed(targ.loc, eq, FixedAbort::Oob);
                if esz > 0 {
                    let bytes = self.b.binop_imm(SsaBinOp::Mul, dst_len, esz as i64);
                    let z = self.b.imm(0);
                    let nz = self.b.binop(SsaBinOp::Ne, bytes, z);
                    let cp = self.b.new_block();
                    let done = self.b.new_block();
                    self.b.branch_zero(nz, done, cp);
                    self.b.switch_to(cp);
                    self.emit_rt_memmove(dst_ptr, src_ptr, bytes);
                    self.b.jmp(done);
                    self.b.switch_to(done);
                }
            }
        }
    }

    fn eval_scalar_binop(&mut self, ty: TypeId, op: BinOp, ls: ValueId, rs: ValueId) -> ValueId {
        if op == BinOp::Lxor {
            return self.b.binop(SsaBinOp::Ne, ls, rs);
        }
        if abi::is_float(self.ts(), ty) {
            let fop = match op {
                BinOp::Add => SsaBinOp::Fadd,
                BinOp::Sub => SsaBinOp::Fsub,
                BinOp::Mul => SsaBinOp::Fmul,
                BinOp::Div => SsaBinOp::Fdiv,
                _ => SsaBinOp::Fadd,
            };
            let r = self.b.binop(fop, ls, rs);
            return if abi::is_f32(self.ts(), ty) {
                self.b.mark_f32(r)
            } else {
                r
            };
        }
        let signed = self.ts().is_signed(ty);
        let sz = self.ts().size_of(self.ts().enum_storage(ty));
        let r = match op {
            BinOp::Shl => {
                let mask = if sz <= 4 { 31 } else { 63 };
                let sh = self.b.binop_imm(SsaBinOp::And, rs, mask);
                self.b.binop(SsaBinOp::Shl, ls, sh)
            }
            BinOp::Shr => {
                let mask = if sz <= 4 { 31 } else { 63 };
                let sh = self.b.binop_imm(SsaBinOp::And, rs, mask);
                let sop = if signed {
                    SsaBinOp::Shr
                } else {
                    SsaBinOp::Shru
                };
                self.b.binop(sop, ls, sh)
            }
            _ => {
                let sop = match op {
                    BinOp::Add => SsaBinOp::Add,
                    BinOp::Sub => SsaBinOp::Sub,
                    BinOp::Mul => SsaBinOp::Mul,
                    BinOp::Div => {
                        if signed {
                            SsaBinOp::Div
                        } else {
                            SsaBinOp::Divu
                        }
                    }
                    BinOp::Mod => {
                        if signed {
                            SsaBinOp::Mod
                        } else {
                            SsaBinOp::Modu
                        }
                    }
                    BinOp::Band => SsaBinOp::And,
                    BinOp::Bor => SsaBinOp::Or,
                    BinOp::Bxor => SsaBinOp::Xor,
                    _ => SsaBinOp::Add,
                };
                self.b.binop(sop, ls, rs)
            }
        };
        self.normalize_scalar(r, ty)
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

        self.b.switch_to(merge_bb);
        match res_slot {
            Some(slot) if res_ty != TypeId::NEVER => self.load_val_from_slot(slot, res_ty),
            _ => EvalVal::Void,
        }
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
                if self.ts().dealias(expected_ty) == TypeId::NULL {
                    let z = self.b.imm(0);
                    let ok = self.b.binop(SsaBinOp::Eq, p, z);
                    (ok, IfLetExtract::Ptr(p))
                } else {
                    let want = match self.ts().get(self.ts().dealias(expected_ty)).kind {
                        TyKind::Pointer { referent: r2, .. } => r2,
                        _ => expected_ty,
                    };
                    let ok = if nullable {
                        let ok_slot = self.b.alloc_synthetic_local();
                        let z = self.b.imm(0);
                        self.b.store_local(ok_slot, z, StoreKind::I64);
                        let nn_bb = self.b.new_block();
                        let done_bb = self.b.new_block();
                        let nn = self.b.binop(SsaBinOp::Ne, p, z);
                        self.b.branch_zero(nn, done_bb, nn_bb);
                        self.b.switch_to(nn_bb);
                        let m = if self.ts().dealias(want) == self.ts().dealias(referent) {
                            self.b.imm(1)
                        } else {
                            self.emit_tag_matches(p, referent, want)
                        };
                        self.b.store_local(ok_slot, m, StoreKind::I64);
                        self.b.jmp(done_bb);
                        self.b.switch_to(done_bb);
                        self.b.load_local(ok_slot, LoadKind::I64)
                    } else if self.ts().dealias(want) == self.ts().dealias(referent) {
                        self.b.imm(1)
                    } else {
                        self.emit_tag_matches(p, referent, want)
                    };
                    let ptr_val = if self.ts().dealias(want) == self.ts().dealias(referent) {
                        p
                    } else {
                        self.tagged_member_ptr(p, referent, want)
                    };
                    (ok, IfLetExtract::Ptr(ptr_val))
                }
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

        self.b.switch_to(merge_bb);
        match res_slot {
            Some(slot) if res_ty != TypeId::NEVER => self.load_val_from_slot(slot, res_ty),
            _ => EvalVal::Void,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_for(
        &mut self,
        scope: ScopeId,
        kind: ForKind,
        bindings: Option<&HirExpr>,
        cond: Option<&HirExpr>,
        afterthought: Option<&HirExpr>,
        body: &HirExpr,
        else_br: Option<&HirExpr>,
        iter_target: Option<&HirIterTarget>,
        res_ty: TypeId,
    ) -> EvalVal {
        let res_slot = self.alloc_temp_for(res_ty).map(|s| (s, res_ty));
        let cond_bb = self.b.new_block();
        let body_bb = self.b.new_block();
        let step_bb = self.b.new_block();
        let else_bb = self.b.new_block();
        let exit_bb = self.b.new_block();

        let outer_sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: scope,
            break_bb: Some(exit_bb),
            continue_bb: Some(step_bb),
            yield_bb: None,
            result_slot: res_slot,
            defers: Vec::new(),
        });

        // Pre-loop setup according to loop kind.
        enum IterState {
            None,
            SliceOrArr {
                ptr_slot: i64,
                len_slot: i64,
                idx_slot: i64,
                elem_ty: TypeId,
                by_ptr: bool,
            },
            Iterator,
        }

        let iter_state = match kind {
            ForKind::Accumulator => {
                if let Some(b_expr) = bindings {
                    let _ = self.lower_expr(b_expr);
                }
                IterState::None
            }
            ForKind::EachValue | ForKind::EachPointer => {
                let it = iter_target.unwrap();
                let src = &it.source;
                let (data_ptr, len_val, elem_ty) = self.eval_for_each_source(src);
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
                    by_ptr: kind == ForKind::EachPointer,
                }
            }
            ForKind::EachIterator => IterState::Iterator,
        };

        if self.b.is_block_open() {
            self.b.jmp(cond_bb);
        }

        // Loop condition / iterator step header.
        self.b.switch_to(cond_bb);
        match iter_state {
            IterState::None => {
                if let Some(c) = cond {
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
                let it = iter_target.unwrap();
                if by_ptr {
                    let pty = self.ts().dealias(elem_ty);
                    let _ = pty;
                    self.bind_value(&it.dest, EvalVal::Scalar(eaddr), TypeId::UINTPTR);
                } else {
                    let ev = self.read_val_from_addr(eaddr, elem_ty);
                    self.bind_value(&it.dest, ev, elem_ty);
                }
                self.b.jmp(body_bb);
            }
            IterState::Iterator => {
                let it = iter_target.unwrap();
                let iv = self.lower_expr(&it.source);
                if self.b.is_block_open() {
                    let addr = self.materialize_addr(iv, it.source.ty);
                    let done_member = match &self.ts().get(self.ts().dealias(it.source.ty)).kind {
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
                    let rem_ty = self.iter_elem_ty(it.source.ty);
                    let ev = self.extract_tagged_value(addr, it.source.ty, rem_ty);
                    self.bind_value(&it.dest, ev, rem_ty);
                    self.b.jmp(body_bb);
                }
            }
        }

        // Loop body (with its own per-iteration defer scope!).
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
        let _ = self.lower_expr(body);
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
                if let Some(af) = afterthought {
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

        // Else branch (normal loop termination without `break`).
        self.b.switch_to(else_bb);
        self.run_defers_down_to(outer_sc_idx);
        if self.b.is_block_open() {
            if let Some(eb) = else_br {
                let ev = self.lower_expr(eb);
                if self.b.is_block_open() {
                    if let Some((slot, rty)) = res_slot {
                        self.store_coerced_to_slot(slot, ev, eb.ty, rty);
                    }
                    self.b.jmp(exit_bb);
                }
            } else {
                if let Some((slot, rty)) = res_slot {
                    self.store_coerced_to_slot(slot, EvalVal::Void, TypeId::VOID, rty);
                }
                self.b.jmp(exit_bb);
            }
        }

        self.scopes.pop();
        self.b.switch_to(exit_bb);
        if res_ty == TypeId::NEVER {
            return EvalVal::Void;
        }
        match res_slot {
            Some((slot, rty)) => self.load_val_from_slot(slot, rty),
            None => EvalVal::Void,
        }
    }

    fn eval_for_each_source(&mut self, src: &HirExpr) -> (ValueId, ValueId, TypeId) {
        let mut cur_ty = self.ts().dealias(src.ty);
        let mut is_ptr = false;
        let mut ptr_depth = 0usize;
        while let TyKind::Pointer { referent, .. } = self.ts().get(cur_ty).kind {
            cur_ty = self.ts().dealias(referent);
            is_ptr = true;
            ptr_depth += 1;
        }
        let base_addr = if is_ptr {
            let sv = self.lower_expr(src);
            let mut p = self.as_scalar(sv);
            for _ in 1..ptr_depth {
                p = self.b.load(p, LoadKind::I64);
            }
            p
        } else {
            self.lower_lvalue(src)
        };
        match self.ts().get(cur_ty).kind {
            TyKind::Slice(elem) => {
                let dp = self.b.load(base_addr, LoadKind::I64);
                let la = self.b.binop_imm(SsaBinOp::Add, base_addr, 8);
                let len = self.b.load(la, LoadKind::I64);
                (dp, len, elem)
            }
            TyKind::Array {
                elem,
                kind: ArrayKind::Bounded(n) | ArrayKind::Expandable(n),
            } => (base_addr, self.b.imm(n as i64), elem),
            _ => (base_addr, self.b.imm(0), TypeId::U8),
        }
    }

    fn iter_elem_ty(&self, tagged_ty: TypeId) -> TypeId {
        let TyKind::Tagged(ref ms) = self.ts().get(self.ts().dealias(tagged_ty)).kind else {
            return TypeId::VOID;
        };
        let rem: Vec<TypeId> = ms
            .iter()
            .copied()
            .filter(|&m| self.ts().dealias(m) != TypeId::DONE)
            .collect();
        if rem.len() == 1 { rem[0] } else { tagged_ty }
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
        let res_slot = self.alloc_temp_for(res_ty).map(|s| (s, res_ty));
        let sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: scope,
            break_bb: None,
            continue_bb: None,
            yield_bb: Some(end_bb),
            result_slot: res_slot,
            defers: Vec::new(),
        });

        let case_bbs: Vec<u32> = (0..cases.len()).map(|_| self.b.new_block()).collect();
        let mut default_bb = None;

        // Dispatch chain.
        for (i, c) in cases.iter().enumerate() {
            if c.options.is_empty() {
                default_bb = Some(case_bbs[i]);
                continue;
            }
            for opt in &c.options {
                let eq = if is_str {
                    let opt_off = self.db.stage_const_object(TypeId::STR, opt) as i64;
                    let opt_addr = self.b.imm_data(opt_off);
                    self.emit_rt_strcmp(scrut_addr.unwrap(), opt_addr)
                } else {
                    let oval = self.const_to_imm(opt);
                    let ov = self.b.imm(oval);
                    self.b.binop(SsaBinOp::Eq, scrut_scalar.unwrap(), ov)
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

        // Case bodies.
        for (i, c) in cases.iter().enumerate() {
            self.b.switch_to(case_bbs[i]);
            let cv = self.lower_expr(&c.body);
            if self.b.is_block_open() {
                if let Some((slot, rty)) = res_slot {
                    self.store_coerced_to_slot(slot, cv, c.body.ty, rty);
                }
                self.run_defers_down_to(sc_idx);
                if self.b.is_block_open() {
                    self.b.jmp(end_bb);
                }
            }
        }

        self.scopes.pop();
        self.b.switch_to(end_bb);
        if res_ty == TypeId::NEVER {
            return EvalVal::Void;
        }
        match res_slot {
            Some((slot, rty)) => self.load_val_from_slot(slot, rty),
            None => EvalVal::Void,
        }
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
            Tagged { addr: ValueId, ty: TypeId },
            PtrTagged { ptr: ValueId, referent: TypeId },
            NullablePtr { ptr: ValueId },
            NullablePtrTagged { ptr: ValueId, referent: TypeId },
        }
        let scrut = match self.ts().get(vd).kind {
            TyKind::Pointer {
                nullable: true,
                referent,
            } if matches!(
                self.ts().get(self.ts().dealias(referent)).kind,
                TyKind::Tagged(_)
            ) =>
            {
                MatchScrut::NullablePtrTagged {
                    ptr: self.as_scalar(mv),
                    referent,
                }
            }
            TyKind::Pointer { nullable: true, .. } => MatchScrut::NullablePtr {
                ptr: self.as_scalar(mv),
            },
            TyKind::Pointer {
                nullable: false,
                referent,
            } => {
                let ptr = self.as_scalar(mv);
                MatchScrut::PtrTagged { ptr, referent }
            }
            _ => {
                let addr = self.materialize_addr(mv, value.ty);
                MatchScrut::Tagged { addr, ty: value.ty }
            }
        };

        let end_bb = self.b.new_block();
        let res_slot = self.alloc_temp_for(res_ty).map(|s| (s, res_ty));
        let sc_idx = self.scopes.len();
        self.scopes.push(ScopeLower {
            id: scope,
            break_bb: None,
            continue_bb: None,
            yield_bb: Some(end_bb),
            result_slot: res_slot,
            defers: Vec::new(),
        });

        let case_bbs: Vec<u32> = (0..cases.len()).map(|_| self.b.new_block()).collect();
        let mut default_bb = None;

        for (i, c) in cases.iter().enumerate() {
            let Some(cty) = c.ty else {
                default_bb = Some(case_bbs[i]);
                continue;
            };
            let matched = match scrut {
                MatchScrut::NullablePtr { ptr } => {
                    let z = self.b.imm(0);
                    if self.ts().dealias(cty) == TypeId::NULL {
                        self.b.binop(SsaBinOp::Eq, ptr, z)
                    } else {
                        self.b.binop(SsaBinOp::Ne, ptr, z)
                    }
                }
                MatchScrut::NullablePtrTagged { ptr, referent } => {
                    let z = self.b.imm(0);
                    if self.ts().dealias(cty) == TypeId::NULL {
                        self.b.binop(SsaBinOp::Eq, ptr, z)
                    } else {
                        let want = match self.ts().get(self.ts().dealias(cty)).kind {
                            TyKind::Pointer { referent: r2, .. } => r2,
                            _ => cty,
                        };
                        if self.ts().dealias(want) == self.ts().dealias(referent) {
                            self.b.binop(SsaBinOp::Ne, ptr, z)
                        } else {
                            let ok_slot = self.b.alloc_synthetic_local();
                            self.b.store_local(ok_slot, z, StoreKind::I64);
                            let nn_bb = self.b.new_block();
                            let after_bb = self.b.new_block();
                            let nn = self.b.binop(SsaBinOp::Ne, ptr, z);
                            self.b.branch_zero(nn, after_bb, nn_bb);
                            self.b.switch_to(nn_bb);
                            let m = self.emit_tag_matches(ptr, referent, want);
                            self.b.store_local(ok_slot, m, StoreKind::I64);
                            self.b.jmp(after_bb);
                            self.b.switch_to(after_bb);
                            self.b.load_local(ok_slot, LoadKind::I64)
                        }
                    }
                }
                MatchScrut::Tagged { addr, ty } => self.emit_tag_matches(addr, ty, cty),
                MatchScrut::PtrTagged { ptr, referent } => {
                    let want = match self.ts().get(self.ts().dealias(cty)).kind {
                        TyKind::Pointer { referent: r2, .. } => r2,
                        _ => cty,
                    };
                    self.emit_tag_matches(ptr, referent, want)
                }
            };
            let next_check = self.b.new_block();
            self.b.branch_nonzero(matched, case_bbs[i], next_check);
            self.b.switch_to(next_check);
        }
        if let Some(dbb) = default_bb {
            self.b.jmp(dbb);
        } else {
            self.emit_abort_fixed(value.loc, FixedAbort::Unreachable);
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
                    MatchScrut::PtrTagged { ptr, referent }
                    | MatchScrut::NullablePtrTagged { ptr, referent } => {
                        if abi::is_zero_sized(self.ts(), cty)
                            || self.ts().dealias(cty) == TypeId::NULL
                        {
                            EvalVal::Void
                        } else {
                            let want = match self.ts().get(self.ts().dealias(cty)).kind {
                                TyKind::Pointer { referent: r2, .. } => r2,
                                _ => cty,
                            };
                            if self.ts().dealias(want) == self.ts().dealias(referent) {
                                EvalVal::Scalar(ptr)
                            } else {
                                EvalVal::Scalar(self.tagged_member_ptr(ptr, referent, want))
                            }
                        }
                    }
                };
                self.store_local_var(lid, bound, cty);
            }
            let cv = self.lower_expr(&c.body);
            if self.b.is_block_open() {
                if let Some((slot, rty)) = res_slot {
                    self.store_coerced_to_slot(slot, cv, c.body.ty, rty);
                }
                self.run_defers_down_to(sc_idx);
                if self.b.is_block_open() {
                    self.b.jmp(end_bb);
                }
            }
        }

        self.scopes.pop();
        self.b.switch_to(end_bb);
        if res_ty == TypeId::NEVER {
            return EvalVal::Void;
        }
        match res_slot {
            Some((slot, rty)) => self.load_val_from_slot(slot, rty),
            None => EvalVal::Void,
        }
    }

    pub(crate) fn lower_break(&mut self, target: ScopeId, value: Option<&HirExpr>) {
        let Some(idx) = self.scopes.iter().rposition(|s| s.id == target) else {
            return;
        };
        let dest_bb = self.scopes[idx].break_bb.unwrap();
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
        let dest_bb = self.scopes[idx].continue_bb.unwrap();
        // Run defers inside the loop body (strictly inner to `idx`).
        if idx + 1 < self.scopes.len() {
            self.run_defers_down_to(idx + 1);
        }
        if self.b.is_block_open() {
            self.b.jmp(dest_bb);
        }
    }

    pub(crate) fn lower_yield(&mut self, target: ScopeId, value: Option<&HirExpr>) {
        let Some(idx) = self.scopes.iter().rposition(|s| s.id == target) else {
            return;
        };
        let dest_bb = self.scopes[idx].yield_bb.unwrap();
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

    pub(crate) fn lower_return(&mut self, value: Option<&HirExpr>) {
        let (ev, vty) = match value {
            Some(v) => (self.lower_expr(v), v.ty),
            None => (EvalVal::Void, TypeId::VOID),
        };
        if !self.b.is_block_open() {
            return;
        }
        self.emit_return_val(ev, vty);
    }

    pub(crate) fn lower_assert(
        &mut self,
        loc: Loc,
        cond: Option<&HirExpr>,
        message: Option<&HirExpr>,
        fixed: FixedAbort,
    ) {
        let Some(c) = cond else {
            if let Some(m) = message {
                let mv = self.lower_expr(m);
                let maddr = self.materialize_addr(mv, m.ty);
                self.emit_abort_msg(loc, maddr);
            } else {
                self.emit_abort_fixed(loc, fixed);
            }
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
        if let Some(m) = message {
            let mv = self.lower_expr(m);
            let maddr = self.materialize_addr(mv, m.ty);
            self.emit_abort_msg(loc, maddr);
        } else {
            self.emit_abort_fixed(loc, fixed);
        }
        self.b.switch_to(ok_bb);
    }

    /// Store `val` (of type `from_ty`) into `slot` (of type `to_ty`), wrapping into
    /// a tagged union or converting scalar widths when `from_ty != to_ty`.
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
            let direct_member = self.ts().tagged_direct_member(to_ty, from_ty);
            if direct_member.is_none()
                && matches!(self.ts().get(from_d).kind, TyKind::Tagged(_))
                && (self.ts().tagged_subset_compat(to_ty, from_ty)
                    || self.ts().tagged_subset_compat(from_ty, to_ty))
            {
                let src = self.materialize_addr(val, from_ty);
                let copied = self.copy_tagged_to_tagged(src, from_ty, to_ty);
                self.store_val_to_slot(slot, copied, to_ty);
                return;
            }
            let matched = direct_member
                .or_else(|| self.ts().tagged_select_subtype(to_ty, from_ty, true))
                .unwrap_or(from_ty);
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
                    let coerced =
                        if abi::is_zero_sized(self.ts(), from_ty) && from_d == TypeId::NULL {
                            EvalVal::Scalar(self.b.imm(0))
                        } else {
                            val
                        };
                    self.write_val_to_addr(paddr, coerced, matched);
                }
            }
            return;
        }
        // Null -> nullable pointer.
        if from_d == TypeId::NULL && matches!(self.ts().get(to_d).kind, TyKind::Pointer { .. }) {
            let z = self.b.imm(0);
            self.b.store_local(slot, z, StoreKind::I64);
            return;
        }
        // Tagged union reduced to a member / nullable pointer (e.g. `(*int | nullable *int)` -> `nullable *int`).
        if matches!(self.ts().get(from_d).kind, TyKind::Tagged(_)) {
            let src = self.materialize_addr(val, from_ty);
            let extracted = self.extract_tagged_value(src, from_ty, to_ty);
            self.store_val_to_slot(slot, extracted, to_ty);
            return;
        }
        // Fallback: direct store.
        self.store_val_to_slot(slot, val, to_ty);
    }

    fn const_to_imm(&self, cv: &ConstVal) -> i64 {
        match cv {
            ConstVal::Bool(b) => *b as i64,
            ConstVal::Int(n) => *n as i64,
            ConstVal::Uint(n) => *n as i64,
            ConstVal::Rune(r) => *r as i64,
            ConstVal::Null => 0,
            _ => 0,
        }
    }
}

enum IfLetExtract {
    Ptr(ValueId),
    Tagged(ValueId),
    Val(EvalVal),
}
