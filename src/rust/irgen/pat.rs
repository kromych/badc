//! Match-expression and pattern lowering onto `SsaBuilder` control flow.

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, BlockId, LoadKind, StoreKind, ValueId};
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::types::*;

use super::expr::{AggDst, FnIrGen, IrVal, Test, switch_key};
use super::int128::*;

/// The slot for what a match takes apart.
#[derive(Clone, Copy)]
enum Staged {
    /// With the pointer to a value without a size.
    Unsized(i64),
    /// With the address of a place, which can be packed. Names can refer to its parts.
    Place(i64, bool),
    /// With the value.
    Value(i64),
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn eval_match_into(
        &mut self,
        scrutinee: &HirExpr,
        arms: &[HirMatchArm],
        ty: TypeId,
        dst: Option<AggDst>,
    ) -> IrVal {
        let sty = scrutinee.ty;
        let bb_merge = self.b.new_block();
        let has_val = !self.types().is_zero_sized(ty);
        let (rslot, arm_dst) = if let Some(d) = dst {
            (0, Some(d))
        } else if has_val {
            let rs = self.alloc_temp_slot(ty);
            let ad = self
                .types()
                .is_aggregate(ty)
                .then_some(AggDst::FreshSlot(rs));
            (rs, ad)
        } else {
            (0, None)
        };

        // The names of an arm can get values before its body, and also if its guard fails then.
        self.open_scope();
        arms.iter().for_each(|a| self.record_names(&a.pat));
        self.open_scope();
        let staged = self.stage(scrutinee);
        let of_scrutinee = self.take_scope();
        let Some(staged) = staged else {
            self.close_scope();
            return IrVal::Void;
        };
        let mut any_reached_merge = false;
        let around = self.landings.live;

        let mut start_arm = 0usize;
        let mut emit_trailing_trap = true;
        let result = (rslot, arm_dst);
        let staged = (staged, of_scrutinee.as_slice());
        if let Some((next_arm, reached, need_trap)) =
            self.try_eval_match_switch(staged, sty, arms, ty, result, bb_merge)
        {
            any_reached_merge = reached;
            start_arm = next_arm;
            emit_trailing_trap = need_trap;
        }

        for arm in &arms[start_arm..] {
            let bb_next_arm = self.b.new_block();
            if let Some(guard) = &arm.guard
                && pat_has_or(&arm.pat)
            {
                // Backtrack across every expanded or-pattern alternative when a guard fails.
                let expanded = arm.pat.alternatives();
                let bb_body = self.b.new_block();
                let mut any_hit_body = false;
                for (ai, ep) in expanded.iter().enumerate() {
                    let is_last = ai + 1 == expanded.len();
                    let fail_target = if is_last {
                        bb_next_arm
                    } else {
                        self.b.new_block()
                    };
                    self.landings.live = around;
                    let (scrut_val, scrut_addr) = self.load_staged(staged.0, sty);
                    self.emit_pat_with_addr(scrut_val, scrut_addr, sty, ep, Some(fail_target));
                    if !self.terminated {
                        self.emit_branch_cond(guard, bb_body, fail_target);
                        any_hit_body = true;
                    }
                    if !is_last {
                        self.terminated = false;
                        self.b.switch_to(fail_target);
                    }
                }
                if any_hit_body {
                    self.terminated = false;
                    self.b.switch_to(bb_body);
                    self.end_slots(staged.1);
                    any_reached_merge |= self.eval_arm(&arm.body, ty, result, bb_merge);
                }
                self.terminated = false;
                self.b.switch_to(bb_next_arm);
                continue;
            }

            self.landings.live = around;
            let (scrut_val, scrut_addr) = self.load_staged(staged.0, sty);
            self.emit_pat_with_addr(scrut_val, scrut_addr, sty, &arm.pat, Some(bb_next_arm));
            if !self.terminated
                && let Some(guard) = &arm.guard
            {
                let bb_body = self.b.new_block();
                self.emit_branch_cond(guard, bb_body, bb_next_arm);
                self.terminated = false;
                self.b.switch_to(bb_body);
            }
            self.end_slots(staged.1);
            any_reached_merge |= self.eval_arm(&arm.body, ty, result, bb_merge);
            self.terminated = false;
            self.b.switch_to(bb_next_arm);
        }

        self.landings.live = around;
        // Exhaustive match: fallback block is unreachable.
        if emit_trailing_trap {
            self.trap();
        }

        if !any_reached_merge {
            self.terminated = true;
            self.close_scope();
            IrVal::Void
        } else {
            self.terminated = false;
            self.b.switch_to(bb_merge);
            self.close_scope();
            if let Some(d) = dst {
                IrVal::Addr(self.agg_dst_addr(d))
            } else if has_val {
                self.load_irval_from_slot(rslot, ty)
            } else {
                IrVal::Void
            }
        }
    }

    /// Evaluates what a match takes apart, or returns `None` if that does not end.
    fn stage(&mut self, e: &HirExpr) -> Option<Staged> {
        let of_unsized = match &e.kind {
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } if self.types().is_unsized(e.ty) && self.types().is_fat_ptr(expr.ty) => Some(expr),
            _ => None,
        };
        if of_unsized.is_none() && e.is_place() && !self.types().is_zero_sized(e.ty) {
            let (at, is_packed) = self.eval_lvalue_addr(e);
            if self.terminated {
                return None;
            }
            let slot = self.b.alloc_synthetic_local();
            self.b.store_local(slot, at, StoreKind::I64);
            return Some(Staged::Place(slot, is_packed));
        }
        let e = of_unsized.map_or(e, |e| &**e);
        let value = self.eval_expr(e);
        if self.terminated {
            return None;
        }
        let slot = self.alloc_temp_slot(e.ty);
        self.store_irval_to_slot(slot, value, e.ty);
        Some(match of_unsized {
            Some(_) => Staged::Unsized(slot),
            None => Staged::Value(slot),
        })
    }

    /// What a match takes apart, and its address.
    fn load_staged(&mut self, staged: Staged, ty: TypeId) -> (IrVal, Option<ValueId>) {
        match staged {
            Staged::Unsized(slot) => {
                let at = self.b.local_addr(slot);
                (IrVal::Addr(at), Some(at))
            }
            Staged::Place(slot, is_packed) => {
                let at = self.b.load_local(slot, LoadKind::I64);
                (self.load_irval_from_addr(at, ty, is_packed), Some(at))
            }
            Staged::Value(slot) => {
                let value = self.load_irval_from_slot(slot, ty);
                (value, (slot != 0).then(|| self.b.local_addr(slot)))
            }
        }
    }

    /// Evaluates the body of an arm into the slot or the memory for the value of the match.
    /// Returns whether the code goes on at `bb_merge`.
    fn eval_arm(
        &mut self,
        body: &HirExpr,
        ty: TypeId,
        (slot, dst): (i64, Option<AggDst>),
        bb_merge: BlockId,
    ) -> bool {
        self.open_scope();
        let value = self.eval_expr_into(body, dst);
        if !self.terminated && dst.is_none() {
            self.store_irval_to_slot(slot, value, ty);
        }
        self.close_scope();
        if !self.terminated {
            self.b.jmp(bb_merge);
        }
        !self.terminated
    }

    pub(super) fn emit_pat(
        &mut self,
        val: IrVal,
        ty: TypeId,
        pat: &HirPat,
        fail_bb: Option<BlockId>,
    ) {
        self.emit_pat_with_addr(val, None, ty, pat, fail_bb);
    }

    /// Matches `val`, which is also at `src_addr` if that is known, with `pat`, and gives the names
    /// in it their values. If it does not match, the code goes on at `fail_bb`; without that, it
    /// does match.
    pub(super) fn emit_pat_with_addr(
        &mut self,
        val: IrVal,
        src_addr: Option<ValueId>,
        ty: TypeId,
        pat: &HirPat,
        fail_bb: Option<BlockId>,
    ) {
        if self.terminated {
            return;
        }
        match &pat.kind {
            HirPatKind::Wildcard => {}
            HirPatKind::Binding { local, by, subpat } => {
                if let Some(sub) = subpat {
                    self.emit_pat_with_addr(val, src_addr, ty, sub, fail_bb);
                    if self.terminated {
                        return;
                    }
                }
                self.bind(*local, by.is_ref(), val, src_addr, ty);
            }
            HirPatKind::BoolLit(b) => self.test(fail_bb, |ir| {
                let s = ir.as_scalar(val, TY_BOOL);
                ir.b.binop_imm(BinOp::Eq, s, i64::from(*b))
            }),
            HirPatKind::IntLit(v) => self.test(fail_bb, |ir| ir.equals_int(val, *v, ty)),
            HirPatKind::FloatLit(v) => self.test(fail_bb, |ir| {
                let (s, v) = (ir.as_scalar(val, ty), ir.float_constant(*v, ty));
                ir.b.binop(BinOp::Feq, s, v)
            }),
            HirPatKind::StrLit(s) => {
                self.test(fail_bb, |ir| ir.emit_str_lit_eq(val, ty, s.as_bytes()));
            }
            HirPatKind::ByteStrLit(bytes) => {
                self.test(fail_bb, |ir| ir.emit_str_lit_eq(val, ty, bytes));
            }
            HirPatKind::IntRange(range) => {
                self.test(fail_bb, |ir| ir.is_in_range(val, range, ty));
            }
            HirPatKind::FloatRange { lo, hi, inclusive } => self.test(fail_bb, |ir| {
                let s = ir.as_scalar(val, ty);
                let (lo, hi) = (ir.float_constant(*lo, ty), ir.float_constant(*hi, ty));
                let from = ir.b.binop(BinOp::Fge, s, lo);
                let below = if *inclusive { BinOp::Fle } else { BinOp::Flt };
                let to = ir.b.binop(below, s, hi);
                ir.b.binop(BinOp::And, from, to)
            }),
            HirPatKind::EnumVariant(ev) => {
                let index = ev.variant_idx;
                if let Some(fail) = fail_bb {
                    match self.test_variant(val, src_addr, ty, index) {
                        Test::Always => {}
                        Test::Never => {
                            self.b.jmp(fail);
                            self.terminated = true;
                            return;
                        }
                        Test::If(is_it) => self.test(fail_bb, |_| is_it),
                    }
                }
                for (field, pat) in &ev.fields {
                    let (v, at, ty) = self.variant_field(val, src_addr, ty, index, *field);
                    self.emit_pat_with_addr(v, at, ty, pat, fail_bb);
                }
            }
            HirPatKind::Struct { fields } if fields.is_empty() => {}
            HirPatKind::Struct { fields } => {
                let at = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                self.emit_struct_pat(at, ty, fields, fail_bb);
            }
            HirPatKind::Tuple { elems } if elems.is_empty() => {}
            HirPatKind::Tuple { elems } => {
                let TypeKind::Tuple(tuple) = self.types().get(ty).clone() else {
                    self.no_such_parts(ty)
                };
                let at = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                for (i, pat) in elems {
                    let part = (tuple.offsets[*i], tuple.elems[*i], false);
                    self.emit_part(at, part, pat, fail_bb);
                }
            }
            HirPatKind::Array { elems } => {
                let TypeKind::Array { elem, .. } = *self.types().get(ty) else {
                    self.no_such_parts(ty)
                };
                let size = self.types().size_of(elem);
                let at = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                for (i, pat) in elems {
                    self.emit_part(at, (*i as u64 * size, elem, false), pat, fail_bb);
                }
            }
            HirPatKind::Slice(slice) => {
                let at = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                self.emit_slice_pat(at, ty, slice, fail_bb);
            }
            HirPatKind::Deref(inner) => {
                let target = self.types().deref_inner(ty).unwrap_or(inner.ty);
                if self.types().is_fat_ptr(ty) {
                    let at = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                    self.emit_pat_with_addr(val, Some(at), target, inner, fail_bb);
                } else {
                    let at = self.as_scalar(val, ty);
                    self.emit_part(at, (0, target, false), inner, fail_bb);
                }
            }
            HirPatKind::Overloaded { deref, pat: inner } => {
                let place = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                let mut callee = self.callee(*deref);
                callee.first = Some(place);
                let pointer = self.emit_call(callee, &[], inner.ty, None);
                self.emit_pat_with_addr(pointer, None, inner.ty, inner, fail_bb);
            }
            HirPatKind::Or(alts) => self.emit_or_pat(val, src_addr, ty, alts, fail_bb),
        }
    }

    fn no_such_parts(&self, ty: TypeId) -> ! {
        panic!("a pattern takes `{}` apart", self.types().type_name(ty))
    }

    /// Goes on at `fail` if `holds` is 0. Without `fail` it is known not to be.
    fn test(&mut self, fail: Option<BlockId>, holds: impl FnOnce(&mut Self) -> ValueId) {
        let Some(fail) = fail else {
            return;
        };
        let holds = holds(self);
        let bb_ok = self.b.new_block();
        self.b.branch_nonzero(holds, bb_ok, fail);
        self.b.switch_to(bb_ok);
    }

    /// Matches the part of the value at `base` that has this offset and type. The value may be a
    /// packed one.
    fn emit_part(
        &mut self,
        base: ValueId,
        (offset, ty, is_packed): (u64, TypeId, bool),
        pat: &HirPat,
        fail_bb: Option<BlockId>,
    ) {
        if self.terminated {
            return;
        }
        let at = self.after(base, offset);
        let value = self.load_irval_from_addr(at, ty, is_packed);
        self.emit_pat_with_addr(value, Some(at), ty, pat, fail_bb);
    }

    /// Gives the variable `local` the value `val`, or a reference to the place `src_addr` of it.
    fn bind(
        &mut self,
        local: LocalId,
        by_ref: bool,
        val: IrVal,
        src_addr: Option<ValueId>,
        ty: TypeId,
    ) {
        if !by_ref {
            return self.store_local_val(local, val, ty);
        }
        let of_local = self.f.locals[local.0 as usize].ty;
        let has_storage = self.local_has_storage(local);
        if !self.types().is_fat_ptr(of_local) {
            let at = src_addr.unwrap_or_else(|| self.materialize_fresh_temp_addr(val, ty));
            if has_storage {
                self.store_local_val(local, IrVal::Scalar(at), of_local);
            }
        } else if let (Some(pointer), true) = (src_addr, has_storage) {
            let to = self.local_addr_of(local);
            self.b.mcpy(to, pointer, 16, 8);
        }
    }

    /// Whether `val` is the integer or the character `v`.
    fn equals_int(&mut self, val: IrVal, v: i128, ty: TypeId) -> ValueId {
        if self.types().is_int128(ty) {
            let at = self.materialize_addr(val, ty);
            let (low, high) = load_pair(&mut self.b, at);
            let (v_low, v_high) = imm_i128(&mut self.b, v);
            return cmp128(&mut self.b, BinOpKind::Eq, low, high, v_low, v_high, false);
        }
        let (s, v) = (self.as_scalar(val, ty), self.int_constant(v, ty));
        self.b.binop(BinOp::Eq, s, v)
    }

    fn is_in_range(&mut self, val: IrVal, range: &HirIntRangePat, ty: TypeId) -> ValueId {
        let is_signed = self.types().is_signed_int(ty);
        if self.types().is_int128(ty) {
            let at = self.materialize_addr(val, ty);
            let (low, high) = load_pair(&mut self.b, at);
            let below = match range.inclusive {
                true => BinOpKind::Le,
                false => BinOpKind::Lt,
            };
            let mut compare = |op, v| {
                let (v_low, v_high) = imm_i128(&mut self.b, v);
                cmp128(&mut self.b, op, low, high, v_low, v_high, is_signed)
            };
            let (from, to) = (compare(BinOpKind::Ge, range.lo), compare(below, range.hi));
            return self.b.binop(BinOp::And, from, to);
        }
        let s = self.as_scalar(val, ty);
        let (lo, hi) = (
            self.int_constant(range.lo, ty),
            self.int_constant(range.hi, ty),
        );
        let below = match (is_signed, range.inclusive) {
            (true, true) => BinOp::Le,
            (true, false) => BinOp::Lt,
            (false, true) => BinOp::Ule,
            (false, false) => BinOp::Ult,
        };
        let from = if is_signed { BinOp::Ge } else { BinOp::Uge };
        let (from, to) = (self.b.binop(from, s, lo), self.b.binop(below, s, hi));
        self.b.binop(BinOp::And, from, to)
    }

    /// Matches the fields of a struct or a union at `at`. If the type has no size, the pointer to
    /// the value is there.
    fn emit_struct_pat(
        &mut self,
        at: ValueId,
        ty: TypeId,
        pats: &[(usize, HirPat)],
        fail_bb: Option<BlockId>,
    ) {
        let (fields, packed) = match self.types().get(ty) {
            TypeKind::Struct(s) => (s.fields.clone(), s.repr.packed),
            TypeKind::Union(u) => (u.fields.clone(), u.repr.packed),
            _ => self.no_such_parts(ty),
        };
        let part = |f: &StructFieldInfo| (f.offset, f.ty, packed.is_some());
        if !self.types().is_unsized(ty) {
            for (i, pat) in pats {
                self.emit_part(at, part(&fields[*i]), pat, fail_bb);
            }
            return;
        }
        let cap = packed.map(|p| u64::from(p.max(1)));
        let (data, metadata) = load_pair(&mut self.b, at);
        for (i, pat) in pats {
            let f = &fields[*i];
            if !self.types().is_unsized(f.ty) {
                self.emit_part(data, part(f), pat, fail_bb);
                continue;
            }
            // The alignment of an object is known at run time only.
            let is_moved = cap != Some(1) && self.types().unsized_tail_is_dyn(f.ty);
            let tail = if is_moved && f.offset != 0 {
                let offset = self.align_up_dyn_offset(f.offset, metadata, cap);
                self.b.binop(BinOp::Add, data, offset)
            } else {
                self.after(data, f.offset)
            };
            let pointer = self.alloc_temp_addr(TY_STR_REF);
            store_pair(&mut self.b, pointer, tail, metadata);
            self.emit_pat_with_addr(IrVal::Addr(pointer), Some(pointer), f.ty, pat, fail_bb);
        }
    }

    /// Matches the elements of the array at `at`, or of the slice whose pointer is there.
    fn emit_slice_pat(
        &mut self,
        at: ValueId,
        ty: TypeId,
        pat: &HirSlicePat,
        fail_bb: Option<BlockId>,
    ) {
        let (data, len, elem) = match *self.types().get(ty) {
            TypeKind::Array { elem, len } => (at, self.b.imm(len as i64), elem),
            TypeKind::Slice(elem) => {
                let (data, len) = load_pair(&mut self.b, at);
                (data, len, elem)
            }
            _ => self.no_such_parts(ty),
        };
        let (prefix, suffix) = (&pat.prefix, &pat.suffix);
        let least = (prefix.len() + suffix.len()) as i64;
        self.test(fail_bb, |ir| {
            let fits = match pat.rest {
                HirRest::Absent => BinOp::Eq,
                _ => BinOp::Uge,
            };
            ir.b.binop_imm(fits, len, least)
        });
        let size = self.types().size_of(elem);
        for (i, pat) in prefix.iter().enumerate() {
            self.emit_part(data, (i as u64 * size, elem, false), pat, fail_bb);
        }
        if let HirRest::Named { local, by } = pat.rest {
            let first = self.after(data, prefix.len() as u64 * size);
            self.bind_rest(local, by, first, (len, least));
        }
        for (i, pat) in suffix.iter().enumerate() {
            if self.terminated {
                return;
            }
            let from_end = (suffix.len() - i) as i64;
            let index = self.b.binop_imm(BinOp::Sub, len, from_end);
            let offset = self.b.binop_imm(BinOp::Mul, index, size as i64);
            let at = self.b.binop(BinOp::Add, data, offset);
            self.emit_part(at, (0, elem, false), pat, fail_bb);
        }
    }

    /// Gives `local` the elements from `first` on, or a reference to them. There are `len` in the
    /// whole value, `others` of which have patterns of their own.
    fn bind_rest(
        &mut self,
        local: LocalId,
        by: BindBy,
        first: ValueId,
        (len, others): (ValueId, i64),
    ) {
        let ty = self.f.locals[local.0 as usize].ty;
        if !by.is_ref() {
            let to = self.local_addr_of(local);
            let size = self.types().size_of(ty) as i64;
            let align = self.types().align_of(ty).max(1) as u32;
            if size > 0 {
                self.b.mcpy(to, first, size, align);
            }
        } else if self.types().is_fat_ptr(ty) {
            let to = self.local_addr_of(local);
            let len = self.b.binop_imm(BinOp::Sub, len, others);
            store_pair(&mut self.b, to, first, len);
        } else {
            self.store_local_val(local, IrVal::Scalar(first), ty);
        }
    }

    /// Goes on if one of `alts` matches.
    fn emit_or_pat(
        &mut self,
        val: IrVal,
        src_addr: Option<ValueId>,
        ty: TypeId,
        alts: &[HirPat],
        fail_bb: Option<BlockId>,
    ) {
        let is_signed = match self.types().get(ty) {
            TypeKind::Char => Some(false),
            TypeKind::Int(k) if k.bits() <= 64 => Some(k.signed()),
            _ => None,
        };
        if alts.len() >= 4
            && let Some(is_signed) = is_signed
            && let Some(ranges) = merge_scalar_or_ranges(alts, is_signed)
        {
            let value = self.as_scalar(val, ty);
            return self.emit_ranges(value, &ranges, is_signed, fail_bb);
        }
        let bb_ok = self.b.new_block();
        let mut any_ok = false;
        for (i, alt) in alts.iter().enumerate() {
            let next = (i + 1 < alts.len()).then(|| self.b.new_block());
            self.emit_pat_with_addr(val, src_addr, ty, alt, next.or(fail_bb));
            if !self.terminated {
                self.b.jmp(bb_ok);
                any_ok = true;
            }
            if let Some(next) = next {
                self.terminated = false;
                self.b.switch_to(next);
            }
        }
        self.terminated = !any_ok;
        if any_ok {
            self.b.switch_to(bb_ok);
        }
    }

    /// Goes on if `value` is in one of `ranges`, which include both ends.
    fn emit_ranges(
        &mut self,
        value: ValueId,
        ranges: &[(i64, i64)],
        is_signed: bool,
        fail_bb: Option<BlockId>,
    ) {
        let bb_ok = self.b.new_block();
        let (ge, le) = match is_signed {
            true => (BinOp::Ge, BinOp::Le),
            false => (BinOp::Uge, BinOp::Ule),
        };
        for (i, &(lo, hi)) in ranges.iter().enumerate() {
            let is_in = if lo == hi {
                self.b.binop_imm(BinOp::Eq, value, lo)
            } else {
                let from = self.b.binop_imm(ge, value, lo);
                let to = self.b.binop_imm(le, value, hi);
                self.b.binop(BinOp::And, from, to)
            };
            let next = (i + 1 < ranges.len()).then(|| self.b.new_block());
            match next.or(fail_bb) {
                Some(next) => self.b.branch_nonzero(is_in, bb_ok, next),
                None => self.b.jmp(bb_ok),
            }
            if let Some(next) = next {
                self.b.switch_to(next);
            }
        }
        self.b.switch_to(bb_ok);
    }

    fn try_eval_match_switch(
        &mut self,
        (staged, of_scrutinee): (Staged, &[i64]),
        sty: TypeId,
        arms: &[HirMatchArm],
        res_ty: TypeId,
        result: (i64, Option<AggDst>),
        bb_merge: BlockId,
    ) -> Option<(usize, bool, bool)> {
        if arms.is_empty() {
            return None;
        }
        let around = self.landings.live;
        let mut cur_ty = sty;
        let mut deref_depth = 0usize;
        while let TypeKind::Ref { inner, .. } = self.types().get(cur_ty) {
            if self.types().is_unsized(*inner) {
                break;
            }
            cur_ty = *inner;
            deref_depth += 1;
        }

        let target = match self.types().get(cur_ty) {
            TypeKind::Enum(e) => {
                switch_key(e, 0)?;
                SwitchTarget::Enum(e.clone())
            }
            TypeKind::Int(k) if k.bits() <= 64 => SwitchTarget::Scalar {
                val_ty: cur_ty,
                signed: k.signed(),
            },
            TypeKind::Char => SwitchTarget::Scalar {
                val_ty: cur_ty,
                signed: false,
            },
            _ => return None,
        };
        let signed = target.signed();

        let mut key_entries: BTreeMap<u64, Vec<SwitchEntry<'_>>> = BTreeMap::new();
        let mut catch_all_arm: Option<usize> = None;
        let mut prefix_end = 0usize;

        for (arm_idx, arm) in arms.iter().enumerate() {
            let mut extracted = Vec::new();
            let mut is_catch_all = false;
            if !extract_arm_switch(
                &arm.pat,
                deref_depth,
                0,
                &target,
                self.types(),
                arm_idx,
                arm.guard.is_some(),
                &mut Vec::new(),
                &mut extracted,
                &mut is_catch_all,
            ) {
                break;
            }
            if is_catch_all {
                if arm.guard.is_some() {
                    break;
                }
                catch_all_arm = Some(arm_idx);
                prefix_end = arms.len();
                break;
            }
            for (raw_key, entry) in extracted {
                let sk = sort_key_for(raw_key, signed);
                key_entries.entry(sk).or_default().push(entry);
            }
            prefix_end = arm_idx + 1;
        }

        if key_entries.len() < 3 {
            return None;
        }

        let (scrut_val, scrut_addr) = self.load_staged(staged, sty);
        let (inner_val, inner_addr) = if deref_depth == 0 {
            (scrut_val, scrut_addr)
        } else {
            let mut ptr = self.as_scalar(scrut_val, sty);
            for _ in 1..deref_depth {
                ptr = self.b.load(ptr, LoadKind::I64);
            }
            (self.load_irval_from_addr(ptr, cur_ty, false), Some(ptr))
        };

        let (disc, niche) = match target {
            SwitchTarget::Enum(..) => self.switch_value(inner_val, inner_addr, cur_ty),
            SwitchTarget::Scalar { val_ty, .. } => {
                let raw = self.as_scalar(inner_val, val_ty);
                let norm = if val_ty == TY_CHAR {
                    self.b.binop_imm(BinOp::And, raw, 0xffff_ffff)
                } else {
                    self.normalize_int(raw, val_ty)
                };
                (norm, None)
            }
        };

        let mut arm_body_bbs: Vec<Option<BlockId>> = vec![None; arms.len()];
        let get_body_bb = |b: &mut super::SsaBuilder,
                           bbs: &mut [Option<BlockId>],
                           idx: usize|
         -> BlockId { *bbs[idx].get_or_insert_with(|| b.new_block()) };

        let (deflt_bb, catch_all_bind_bb, fallback_bb, trap_bb) = if let Some(ci) = catch_all_arm {
            let body_bb = get_body_bb(&mut self.b, &mut arm_body_bbs, ci);
            if matches!(arms[ci].pat.kind, HirPatKind::Wildcard) {
                (body_bb, None, None, None)
            } else {
                let bind_bb = self.b.new_block();
                (bind_bb, Some((bind_bb, ci, body_bb)), None, None)
            }
        } else if prefix_end < arms.len() {
            let fb = self.b.new_block();
            (fb, None, Some(fb), None)
        } else {
            let tb = self.b.new_block();
            (tb, None, None, Some(tb))
        };

        let mut cases: Vec<(i64, BlockId)> = Vec::with_capacity(key_entries.len());
        let mut deferred_chains: Vec<(BlockId, Vec<SwitchEntry<'_>>)> = Vec::new();

        for (sk, mut entries) in key_entries {
            if let Some(irref_pos) = entries.iter().position(|e| e.is_irrefutable(arms)) {
                entries.truncate(irref_pos + 1);
            }
            let raw_val = unsort_key(sk, signed);
            if entries.len() == 1 && entries[0].is_direct(arms) {
                let body_bb = get_body_bb(&mut self.b, &mut arm_body_bbs, entries[0].arm_idx);
                cases.push((raw_val, body_bb));
            } else {
                for e in &entries {
                    let _ = get_body_bb(&mut self.b, &mut arm_body_bbs, e.arm_idx);
                }
                let chain_bb = self.b.new_block();
                cases.push((raw_val, chain_bb));
                deferred_chains.push((chain_bb, entries));
            }
        }

        // A value of the niche tells one of the variants from `first` to `last`; the others
        // belong to `main`.
        if let Some((n, is_one)) = niche {
            let (main, first, last) = (n.main as i64, n.first as i64, n.last as i64);
            let of_main = cases.iter().find(|(key, _)| *key == main);
            let of_main = of_main.map_or(deflt_bb, |(_, bb)| *bb);
            cases.retain(|(key, _)| *key != main && (first..=last).contains(key));
            cases.iter_mut().for_each(|(key, _)| *key -= first);
            let bb_one = self.b.new_block();
            self.b.branch_nonzero(is_one, bb_one, of_main);
            self.b.switch_to(bb_one);
        }
        let lt_op = if signed { BinOp::Lt } else { BinOp::Ult };
        if !self.emit_rust_switch_bit_test(disc, &cases, deflt_bb)
            && !self.emit_rust_switch_table(disc, &cases, deflt_bb)
        {
            self.emit_rust_switch_search(disc, &cases, lt_op, deflt_bb);
        }

        for (chain_bb, entries) in deferred_chains {
            self.terminated = false;
            self.landings.live = around;
            self.b.switch_to(chain_bb);
            for (ei, entry) in entries.iter().enumerate() {
                let is_last = ei + 1 == entries.len();
                let fail_bb = if is_last {
                    deflt_bb
                } else {
                    self.b.new_block()
                };
                if let Some((index, fields)) = entry.variant_fields {
                    for (field, pat) in fields {
                        if self.terminated || matches!(pat.kind, HirPatKind::Wildcard) {
                            continue;
                        }
                        let (v, at, ty) =
                            self.variant_field(inner_val, inner_addr, cur_ty, index, *field);
                        self.emit_pat_with_addr(v, at, ty, pat, Some(fail_bb));
                    }
                }
                if !self.terminated && !entry.outer_bindings.is_empty() {
                    let (sv, sa) = self.load_staged(staged, sty);
                    for &(local, by_ref, at_inner) in entry.outer_bindings.iter().rev() {
                        let (bval, baddr, bty) = if at_inner {
                            (inner_val, inner_addr, cur_ty)
                        } else {
                            (sv, sa, sty)
                        };
                        self.bind(local, by_ref, bval, baddr, bty);
                    }
                }
                if !self.terminated
                    && let Some(guard) = &arms[entry.arm_idx].guard
                {
                    let bb_pass = self.b.new_block();
                    self.emit_branch_cond(guard, bb_pass, fail_bb);
                    self.terminated = false;
                    self.b.switch_to(bb_pass);
                }
                if !self.terminated {
                    let body_bb = arm_body_bbs[entry.arm_idx].unwrap();
                    self.b.jmp(body_bb);
                }
                if !is_last {
                    self.terminated = false;
                    self.landings.live = around;
                    self.b.switch_to(fail_bb);
                }
            }
        }

        if let Some((bind_bb, ci, body_bb)) = catch_all_bind_bb {
            self.terminated = false;
            self.landings.live = around;
            self.b.switch_to(bind_bb);
            let (sv, sa) = self.load_staged(staged, sty);
            self.emit_pat_with_addr(sv, sa, sty, &arms[ci].pat, None);
            if !self.terminated {
                self.b.jmp(body_bb);
            }
        }

        let mut any_reached_merge = false;
        for (arm_idx, maybe_bb) in arm_body_bbs.into_iter().enumerate() {
            let Some(body_bb) = maybe_bb else {
                continue;
            };
            self.terminated = false;
            self.landings.live = around;
            self.b.switch_to(body_bb);
            self.end_slots(of_scrutinee);
            let body = &arms[arm_idx].body;
            any_reached_merge |= self.eval_arm(body, res_ty, result, bb_merge);
        }

        if let Some(tb) = trap_bb {
            self.terminated = false;
            self.b.switch_to(tb);
            self.trap();
            return Some((arms.len(), any_reached_merge, false));
        }
        if let Some(fb) = fallback_bb {
            self.terminated = false;
            self.b.switch_to(fb);
            return Some((prefix_end, any_reached_merge, true));
        }
        Some((arms.len(), any_reached_merge, false))
    }

    fn emit_rust_switch_table(
        &mut self,
        disc: ValueId,
        cases: &[(i64, BlockId)],
        deflt: BlockId,
    ) -> bool {
        const MIN_CASES: usize = 6;
        if cases.len() < MIN_CASES {
            return false;
        }
        let lo = cases[0].0;
        let hi = cases[cases.len() - 1].0;
        let span = (hi as u64).wrapping_sub(lo as u64);
        if span >= 2 * cases.len() as u64 || span > 65535 {
            return false;
        }
        let mut targets = vec![deflt; span as usize + 1];
        for &(v, blk) in cases {
            targets[(v as u64).wrapping_sub(lo as u64) as usize] = blk;
        }
        let idx = if lo != 0 {
            self.b.binop_imm(BinOp::Sub, disc, lo)
        } else {
            disc
        };
        let inb = self.b.binop_imm(BinOp::Ult, idx, span as i64 + 1);
        let dispatch = self.b.new_block();
        self.b.branch_zero(inb, deflt, dispatch);
        self.b.switch_to(dispatch);
        self.b.jump_table(idx, targets);
        true
    }

    fn emit_rust_switch_bit_test(
        &mut self,
        disc: ValueId,
        cases: &[(i64, BlockId)],
        deflt: BlockId,
    ) -> bool {
        let active: Vec<(i64, BlockId)> = cases
            .iter()
            .copied()
            .filter(|&(_, blk)| blk != deflt)
            .collect();
        if active.len() < 3 {
            return false;
        }
        let lo = active[0].0;
        let hi = active[active.len() - 1].0;
        let span = (hi as u64).wrapping_sub(lo as u64);
        if span >= 64 {
            return false;
        }
        let mut groups: Vec<(BlockId, u64)> = Vec::new();
        for &(val, blk) in &active {
            let bit = 1u64 << (val as u64).wrapping_sub(lo as u64);
            if let Some(entry) = groups.iter_mut().find(|(t, _)| *t == blk) {
                entry.1 |= bit;
            } else {
                if groups.len() >= 3 {
                    return false;
                }
                groups.push((blk, bit));
            }
        }
        if active.len() < groups.len() + 2 {
            return false;
        }
        groups.sort_by_key(|&(_, mask)| core::cmp::Reverse(mask.count_ones()));
        let idx = if lo != 0 {
            self.b.binop_imm(BinOp::Sub, disc, lo)
        } else {
            disc
        };
        let inb = self.b.binop_imm(BinOp::Ult, idx, span as i64 + 1);
        let check = self.b.new_block();
        self.b.branch_zero(inb, deflt, check);
        self.b.switch_to(check);
        for (i, &(tgt, mask)) in groups.iter().enumerate() {
            let miss = if i + 1 < groups.len() {
                self.b.new_block()
            } else {
                deflt
            };
            let hit = if mask.count_ones() == 1 {
                self.b
                    .binop_imm(BinOp::Eq, idx, mask.trailing_zeros() as i64)
            } else {
                let m = self.b.imm(mask as i64);
                let shifted = self.b.binop(BinOp::Shru, m, idx);
                self.b.binop_imm(BinOp::And, shifted, 1)
            };
            self.b.branch_nonzero(hit, tgt, miss);
            if i + 1 < groups.len() {
                self.b.switch_to(miss);
            }
        }
        true
    }

    fn emit_rust_switch_search(
        &mut self,
        disc: ValueId,
        cases: &[(i64, BlockId)],
        lt_op: BinOp,
        deflt: BlockId,
    ) {
        if self.emit_rust_switch_bit_test(disc, cases, deflt) {
            return;
        }
        match cases {
            [] => self.b.jmp(deflt),
            [(val, blk)] => {
                let eq = self.b.binop_imm(BinOp::Eq, disc, *val);
                self.b.branch_nonzero(eq, *blk, deflt);
            }
            _ => {
                let mid = cases.len() / 2;
                let pivot = cases[mid].0;
                let lt = self.b.binop_imm(lt_op, disc, pivot);
                let left = self.b.new_block();
                let ge = self.b.new_block();
                self.b.branch_nonzero(lt, left, ge);
                self.b.switch_to(left);
                self.emit_rust_switch_search(disc, &cases[..mid], lt_op, deflt);
                self.b.switch_to(ge);
                self.emit_rust_switch_search(disc, &cases[mid..], lt_op, deflt);
            }
        }
    }
}

enum SwitchTarget {
    Enum(Rc<EnumType>),
    Scalar { val_ty: TypeId, signed: bool },
}

impl SwitchTarget {
    /// Whether the keys are signed numbers.
    fn signed(&self) -> bool {
        match self {
            SwitchTarget::Enum(e) => matches!(*e.tag, Tag::Direct(kind) if kind.signed()),
            SwitchTarget::Scalar { signed, .. } => *signed,
        }
    }
}

struct SwitchEntry<'p> {
    arm_idx: usize,
    outer_bindings: Vec<(LocalId, bool, bool)>,
    variant_fields: Option<(usize, &'p [(usize, HirPat)])>,
}

impl<'p> SwitchEntry<'p> {
    fn is_direct(&self, arms: &[HirMatchArm]) -> bool {
        arms[self.arm_idx].guard.is_none()
            && self.outer_bindings.is_empty()
            && self.variant_fields.is_none()
    }

    fn is_irrefutable(&self, arms: &[HirMatchArm]) -> bool {
        arms[self.arm_idx].guard.is_none()
            && self
                .variant_fields
                .is_none_or(|(_, fs)| fs.iter().all(|(_, p)| is_irrefutable_pat(p)))
    }
}

fn is_irrefutable_pat(pat: &HirPat) -> bool {
    match &pat.kind {
        HirPatKind::Wildcard => true,
        HirPatKind::Binding { subpat, .. } => subpat.as_deref().is_none_or(is_irrefutable_pat),
        HirPatKind::Deref(inner) | HirPatKind::Overloaded { pat: inner, .. } => {
            is_irrefutable_pat(inner)
        }
        HirPatKind::Struct { fields } => fields.iter().all(|(_, p)| is_irrefutable_pat(p)),
        HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
            elems.iter().all(|(_, p)| is_irrefutable_pat(p))
        }
        _ => false,
    }
}

fn normalize_disc_const(v: i128, ty: TypeId, types: &TypeTable) -> i64 {
    match types.get(ty) {
        TypeKind::Bool => i64::from(v != 0),
        TypeKind::Char => (v as u32) as i64,
        TypeKind::Int(IntKind::I8) => (v as i8) as i64,
        TypeKind::Int(IntKind::U8) => (v as u8) as i64,
        TypeKind::Int(IntKind::I16) => (v as i16) as i64,
        TypeKind::Int(IntKind::U16) => (v as u16) as i64,
        TypeKind::Int(IntKind::I32) => (v as i32) as i64,
        TypeKind::Int(IntKind::U32) => (v as u32) as i64,
        _ => v as i64,
    }
}

fn sort_key_for(v: i64, signed: bool) -> u64 {
    if signed {
        (v as u64) ^ (1u64 << 63)
    } else {
        v as u64
    }
}

fn unsort_key(k: u64, signed: bool) -> i64 {
    if signed {
        (k ^ (1u64 << 63)) as i64
    } else {
        k as i64
    }
}

#[allow(clippy::too_many_arguments)]
fn extract_arm_switch<'p>(
    pat: &'p HirPat,
    deref_depth: usize,
    cur_depth: usize,
    target: &SwitchTarget,
    types: &TypeTable,
    arm_idx: usize,
    has_guard: bool,
    outer_binds: &mut Vec<(LocalId, bool, bool)>,
    out: &mut Vec<(i64, SwitchEntry<'p>)>,
    is_catch_all: &mut bool,
) -> bool {
    match &pat.kind {
        HirPatKind::Wildcard => {
            if cur_depth == 0 && outer_binds.is_empty() {
                *is_catch_all = true;
                true
            } else {
                false
            }
        }
        HirPatKind::Binding { local, by, subpat } => {
            if subpat.is_none() {
                if cur_depth == 0 && outer_binds.is_empty() {
                    *is_catch_all = true;
                    true
                } else {
                    false
                }
            } else if cur_depth == 0 || cur_depth == deref_depth {
                outer_binds.push((
                    *local,
                    by.is_ref(),
                    cur_depth == deref_depth && deref_depth > 0,
                ));
                let ok = extract_arm_switch(
                    subpat.as_deref().unwrap(),
                    deref_depth,
                    cur_depth,
                    target,
                    types,
                    arm_idx,
                    has_guard,
                    outer_binds,
                    out,
                    is_catch_all,
                );
                outer_binds.pop();
                ok
            } else {
                false
            }
        }
        HirPatKind::Or(alts) => {
            for alt in alts {
                if !extract_arm_switch(
                    alt,
                    deref_depth,
                    cur_depth,
                    target,
                    types,
                    arm_idx,
                    has_guard,
                    outer_binds,
                    out,
                    is_catch_all,
                ) || *is_catch_all
                {
                    return false;
                }
            }
            true
        }
        HirPatKind::Deref(inner) => {
            if cur_depth < deref_depth {
                extract_arm_switch(
                    inner,
                    deref_depth,
                    cur_depth + 1,
                    target,
                    types,
                    arm_idx,
                    has_guard,
                    outer_binds,
                    out,
                    is_catch_all,
                )
            } else {
                false
            }
        }
        HirPatKind::EnumVariant(ev) => {
            let HirEnumVariantPat {
                variant_idx,
                fields,
            } = ev.as_ref();
            if cur_depth != deref_depth {
                return false;
            }
            let SwitchTarget::Enum(e) = target else {
                return false;
            };
            if has_guard && fields.iter().any(|(_, p)| pat_has_or(p)) {
                return false;
            }
            let has_real_fields = fields
                .iter()
                .any(|(_, p)| !matches!(p.kind, HirPatKind::Wildcard));
            let Some(key) = switch_key(e, *variant_idx) else {
                return false;
            };
            out.push((
                key,
                SwitchEntry {
                    arm_idx,
                    outer_bindings: outer_binds.clone(),
                    variant_fields: has_real_fields.then_some((*variant_idx, fields.as_slice())),
                },
            ));
            true
        }
        HirPatKind::IntLit(v) => {
            if cur_depth != deref_depth {
                return false;
            }
            let SwitchTarget::Scalar { val_ty, .. } = *target else {
                return false;
            };
            let key = normalize_disc_const(*v, val_ty, types);
            out.push((
                key,
                SwitchEntry {
                    arm_idx,
                    outer_bindings: outer_binds.clone(),
                    variant_fields: None,
                },
            ));
            true
        }
        HirPatKind::IntRange(ir) => {
            let HirIntRangePat { lo, hi, inclusive } = ir.as_ref();
            if cur_depth != deref_depth {
                return false;
            }
            let SwitchTarget::Scalar { val_ty, .. } = *target else {
                return false;
            };
            let end = if *inclusive {
                *hi
            } else {
                hi.saturating_sub(1)
            };
            if *lo > end {
                return true;
            }
            if end.saturating_sub(*lo) >= 64 {
                return false;
            }
            let mut cur = *lo;
            loop {
                let key = normalize_disc_const(cur, val_ty, types);
                out.push((
                    key,
                    SwitchEntry {
                        arm_idx,
                        outer_bindings: outer_binds.clone(),
                        variant_fields: None,
                    },
                ));
                if cur == end {
                    break;
                }
                cur += 1;
            }
            true
        }
        _ => false,
    }
}

fn merge_scalar_or_ranges(alts: &[HirPat], signed: bool) -> Option<Vec<(i64, i64)>> {
    let mut intervals: Vec<(i128, i128)> = Vec::with_capacity(alts.len());
    fn collect(p: &HirPat, out: &mut Vec<(i128, i128)>) -> bool {
        match &p.kind {
            HirPatKind::IntLit(v) => {
                out.push((*v, *v));
                true
            }
            HirPatKind::IntRange(ir) => {
                let HirIntRangePat { lo, hi, inclusive } = ir.as_ref();
                let end = if *inclusive {
                    *hi
                } else {
                    hi.saturating_sub(1)
                };
                if *lo <= end {
                    out.push((*lo, end));
                }
                true
            }
            HirPatKind::Or(sub) => sub.iter().all(|s| collect(s, out)),
            _ => false,
        }
    }
    for alt in alts {
        if !collect(alt, &mut intervals) {
            return None;
        }
    }
    if intervals.is_empty() {
        return None;
    }
    if signed {
        let mut s: Vec<(i64, i64)> = intervals
            .into_iter()
            .map(|(a, b)| (a as i64, b as i64))
            .collect();
        s.sort_unstable();
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for (lo, hi) in s {
            if let Some(last) = merged.last_mut()
                && (lo <= last.1 || last.1.checked_add(1) == Some(lo))
            {
                if hi > last.1 {
                    last.1 = hi;
                }
            } else {
                merged.push((lo, hi));
            }
        }
        Some(merged)
    } else {
        let mut u: Vec<(u64, u64)> = intervals
            .into_iter()
            .map(|(a, b)| (a as u64, b as u64))
            .collect();
        u.sort_unstable();
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for (lo, hi) in u {
            if let Some(last) = merged.last_mut() {
                let lhi = last.1 as u64;
                if lo <= lhi || lhi.checked_add(1) == Some(lo) {
                    if hi > lhi {
                        last.1 = hi as i64;
                    }
                    continue;
                }
            }
            merged.push((lo as i64, hi as i64));
        }
        Some(merged)
    }
}

fn pat_has_or(pat: &HirPat) -> bool {
    pat.any(&mut |p| matches!(p.kind, HirPatKind::Or(_)))
}
