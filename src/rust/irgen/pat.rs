//! Match-expression and pattern lowering onto `SsaBuilder` control flow.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, BlockId, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::types::*;

use super::call::CallTarget;
use super::expr::{AggDst, FnIrGen, IrVal, collect_pat_local_ids};
use super::int128::*;
use super::load_kind_for;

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

        let match_scope = self.push_scope();
        // Stage either a live place address (for place scrutinees / unsized fat-pointer derefs so
        // `ref` / `ref mut` bindings alias the original place) or a temporary value slot.
        enum ScrutStorage {
            UnsizedFat(i64),
            PlaceAddr(i64, bool /*packed*/),
            TempVal(i64),
        }
        let storage = if self.types().is_unsized(sty)
            && let HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr: ptr_inner,
            } = &scrutinee.kind
            && self.types().is_fat_ptr(ptr_inner.ty)
        {
            let fv = self.eval_expr(ptr_inner);
            if self.terminated {
                self.scopes.pop();
                return IrVal::Void;
            }
            let fslot = self.alloc_temp_slot(ptr_inner.ty);
            self.store_irval_to_slot(fslot, fv, ptr_inner.ty);
            ScrutStorage::UnsizedFat(fslot)
        } else if scrutinee.is_place() && !self.types().is_zero_sized(sty) {
            let (paddr, packed) = self.eval_lvalue_addr(scrutinee);
            if self.terminated {
                self.scopes.pop();
                return IrVal::Void;
            }
            let aslot = self.b.alloc_synthetic_local();
            self.b.store_local(aslot, paddr, StoreKind::I64);
            ScrutStorage::PlaceAddr(aslot, packed)
        } else {
            let sv = self.eval_expr(scrutinee);
            if self.terminated {
                self.scopes.pop();
                return IrVal::Void;
            }
            let scrut_slot = self.alloc_temp_slot(sty);
            self.store_irval_to_slot(scrut_slot, sv, sty);
            ScrutStorage::TempVal(scrut_slot)
        };

        let mut any_reached_merge = false;

        let load_scrut = |this: &mut Self| match storage {
            ScrutStorage::UnsizedFat(fslot) => {
                let fa = this.local_addr_tracked(fslot);
                (IrVal::Addr(fa), Some(fa))
            }
            ScrutStorage::PlaceAddr(aslot, packed) => {
                let pa = this.b.load_local(aslot, LoadKind::I64);
                (this.load_irval_from_addr(pa, sty, packed), Some(pa))
            }
            ScrutStorage::TempVal(slot) => {
                let v = this.load_irval_from_slot(slot, sty);
                let a = (slot != 0).then(|| this.local_addr_tracked(slot));
                (v, a)
            }
        };

        let mut start_arm = 0usize;
        let mut emit_trailing_trap = true;
        if let Some((next_arm, reached, need_trap)) = self.try_eval_match_switch(
            sty,
            arms,
            ty,
            has_val,
            rslot,
            arm_dst,
            bb_merge,
            &load_scrut,
        ) {
            if reached {
                any_reached_merge = true;
            }
            start_arm = next_arm;
            emit_trailing_trap = need_trap;
        }

        for arm in &arms[start_arm..] {
            let bb_next_arm = self.b.new_block();
            let mut pat_locals = Vec::new();
            collect_pat_local_ids(&arm.pat, &mut pat_locals);
            if let Some(guard) = &arm.guard
                && pat_has_or(&arm.pat)
            {
                // Backtrack across every expanded or-pattern alternative when a guard fails.
                let expanded = expand_or_pats(&arm.pat);
                let bb_body = self.b.new_block();
                let mut any_hit_body = false;
                for (ai, ep) in expanded.iter().enumerate() {
                    let is_last = ai + 1 == expanded.len();
                    let fail_target = if is_last {
                        bb_next_arm
                    } else {
                        self.b.new_block()
                    };
                    let (scrut_val, scrut_addr) = load_scrut(self);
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
                    let arm_scope = self.push_scope();
                    for &lid in &pat_locals {
                        self.record_local_binding(lid);
                    }
                    let bv = self.eval_expr_into(&arm.body, arm_dst);
                    if !self.terminated {
                        if has_val && arm_dst.is_none() {
                            self.store_irval_to_slot(rslot, bv, ty);
                        }
                        self.end_scope(arm_scope, None);
                        self.b.jmp(bb_merge);
                        any_reached_merge = true;
                    } else {
                        self.scopes.pop();
                    }
                }
                self.terminated = false;
                self.b.switch_to(bb_next_arm);
                continue;
            }

            let (scrut_val, scrut_addr) = load_scrut(self);
            self.emit_pat_with_addr(scrut_val, scrut_addr, sty, &arm.pat, Some(bb_next_arm));
            if !self.terminated
                && let Some(guard) = &arm.guard
            {
                let bb_body = self.b.new_block();
                self.emit_branch_cond(guard, bb_body, bb_next_arm);
                self.terminated = false;
                self.b.switch_to(bb_body);
            }
            if !self.terminated {
                let arm_scope = self.push_scope();
                for &lid in &pat_locals {
                    self.record_local_binding(lid);
                }
                let bv = self.eval_expr_into(&arm.body, arm_dst);
                if !self.terminated {
                    if has_val && arm_dst.is_none() {
                        self.store_irval_to_slot(rslot, bv, ty);
                    }
                    self.end_scope(arm_scope, None);
                    self.b.jmp(bb_merge);
                    any_reached_merge = true;
                } else {
                    self.scopes.pop();
                }
            }
            self.terminated = false;
            self.b.switch_to(bb_next_arm);
        }

        // Exhaustive match: fallback block is unreachable.
        if emit_trailing_trap {
            let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
            self.b.unreachable();
        }

        if !any_reached_merge {
            self.scopes.pop();
            self.terminated = true;
            IrVal::Void
        } else {
            self.terminated = false;
            self.b.switch_to(bb_merge);
            self.end_scope(match_scope, None);
            if let Some(d) = dst {
                IrVal::Addr(self.agg_dst_addr(d))
            } else if has_val {
                self.load_irval_from_slot(rslot, ty)
            } else {
                IrVal::Void
            }
        }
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
            HirPatKind::Binding {
                local,
                by_ref,
                subpat,
            } => {
                if let Some(sub) = subpat {
                    self.emit_pat_with_addr(val, src_addr, ty, sub, fail_bb);
                    if self.terminated {
                        return;
                    }
                }
                let local_ty = self.f.locals[local.0 as usize].ty;
                let has_storage = self.local_has_storage(*local);
                if *by_ref {
                    if self.types().is_fat_ptr(local_ty) {
                        if let Some(fat_addr) = src_addr
                            && has_storage
                        {
                            let dst = self.local_addr_of(*local);
                            self.b.mcpy(dst, fat_addr, 16, 8);
                        }
                    } else {
                        let addr =
                            src_addr.unwrap_or_else(|| self.materialize_fresh_temp_addr(val, ty));
                        if has_storage {
                            self.store_local_val(*local, IrVal::Scalar(addr), local_ty);
                        }
                    }
                } else {
                    self.store_local_val(*local, val, ty);
                }
            }
            HirPatKind::BoolLit(bval) => {
                if let Some(fb) = fail_bb {
                    let s = self.as_scalar(val, TY_BOOL);
                    let cmp = self.b.binop_imm(BinOp::Eq, s, i64::from(*bval));
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(cmp, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
            }
            HirPatKind::IntLit(v) => {
                if let Some(fb) = fail_bb {
                    let cmp = if matches!(
                        self.types().int_kind(ty),
                        Some(IntKind::I128 | IntKind::U128)
                    ) {
                        let a = self.materialize_addr(val, ty);
                        let (alo, ahi) = load_i128(&mut self.b, a);
                        let (blo, bhi) = imm_i128(&mut self.b, *v);
                        cmp128(&mut self.b, BinOpKind::Eq, alo, ahi, blo, bhi, false)
                    } else {
                        let s = self.as_scalar(val, ty);
                        let raw_lit = self.b.imm(*v as i64);
                        let lit = self.normalize_int(raw_lit, ty);
                        self.b.binop(BinOp::Eq, s, lit)
                    };
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(cmp, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
            }
            HirPatKind::FloatLit(f) => {
                if let Some(fb) = fail_bb {
                    let s = self.as_scalar(val, ty);
                    let lit = if ty == TY_F32 {
                        self.b.imm_f32((*f as f32).to_bits())
                    } else {
                        let iv = self.b.imm(f.to_bits() as i64);
                        self.b.fp_cast(FpCastKind::BitsFp, iv)
                    };
                    let cmp = self.b.binop(BinOp::Feq, s, lit);
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(cmp, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
            }
            HirPatKind::StrLit(s) => {
                if let Some(fb) = fail_bb {
                    let cmp = self.emit_str_lit_eq(val, ty, s.as_bytes());
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(cmp, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
            }
            HirPatKind::ByteStrLit(bytes) => {
                if let Some(fb) = fail_bb {
                    let cmp = self.emit_str_lit_eq(val, ty, bytes);
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(cmp, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
            }
            HirPatKind::IntRange(ir) => {
                let HirIntRangePat { lo, hi, inclusive } = ir.as_ref();
                if let Some(fb) = fail_bb {
                    let signed = self.types().is_signed_int(ty);
                    let in_range = if matches!(
                        self.types().int_kind(ty),
                        Some(IntKind::I128 | IntKind::U128)
                    ) {
                        let a = self.materialize_addr(val, ty);
                        let (vlo, vhi) = load_i128(&mut self.b, a);
                        let (llo, lhi) = imm_i128(&mut self.b, *lo);
                        let (hlo, hhi) = imm_i128(&mut self.b, *hi);
                        let ge = cmp128(&mut self.b, BinOpKind::Ge, vlo, vhi, llo, lhi, signed);
                        let hi_op = if *inclusive {
                            BinOpKind::Le
                        } else {
                            BinOpKind::Lt
                        };
                        let le = cmp128(&mut self.b, hi_op, vlo, vhi, hlo, hhi, signed);
                        self.b.binop(BinOp::And, ge, le)
                    } else {
                        let s = self.as_scalar(val, ty);
                        let raw_lo = self.b.imm(*lo as i64);
                        let lo_v = self.normalize_int(raw_lo, ty);
                        let raw_hi = self.b.imm(*hi as i64);
                        let hi_v = self.normalize_int(raw_hi, ty);
                        let ge_op = if signed { BinOp::Ge } else { BinOp::Uge };
                        let le_op = match (signed, *inclusive) {
                            (true, true) => BinOp::Le,
                            (true, false) => BinOp::Lt,
                            (false, true) => BinOp::Ule,
                            (false, false) => BinOp::Ult,
                        };
                        let c1 = self.b.binop(ge_op, s, lo_v);
                        let c2 = self.b.binop(le_op, s, hi_v);
                        self.b.binop(BinOp::And, c1, c2)
                    };
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(in_range, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
            }
            HirPatKind::FloatRange { lo, hi, inclusive } => {
                if let Some(fb) = fail_bb {
                    let s = self.as_scalar(val, ty);
                    let is_f32 = ty == TY_F32;
                    let lo_v = if is_f32 {
                        let v = self.b.imm((*lo as f32).to_bits() as i64);
                        self.b.mark_f32(v)
                    } else {
                        self.b.imm(lo.to_bits() as i64)
                    };
                    let hi_v = if is_f32 {
                        let v = self.b.imm((*hi as f32).to_bits() as i64);
                        self.b.mark_f32(v)
                    } else {
                        self.b.imm(hi.to_bits() as i64)
                    };
                    let c1 = self.b.binop(BinOp::Fge, s, lo_v);
                    let hi_op = if *inclusive { BinOp::Fle } else { BinOp::Flt };
                    let c2 = self.b.binop(hi_op, s, hi_v);
                    let in_range = self.b.binop(BinOp::And, c1, c2);
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(in_range, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
            }
            HirPatKind::EnumVariant(ev) => {
                let HirEnumVariantPat {
                    variant_idx,
                    discriminant,
                    fields,
                } = ev.as_ref();
                let (has_payload, tag_ty, payload_off, vfields, niche, tagless_zst) =
                    match self.types().get(ty).clone() {
                        TypeKind::Enum(e) => (
                            e.has_payload,
                            e.tag_ty,
                            e.payload_offset,
                            e.variants[*variant_idx].fields.clone(),
                            e.niche,
                            e.tagless_zst,
                        ),
                        _ => return,
                    };
                if let Some(niche) = niche {
                    if let Some(fb) = fail_bb {
                        let is_none = self.emit_niche_is_none(val, src_addr, ty, niche);
                        let bb_ok = self.b.new_block();
                        if *variant_idx == niche.none_idx {
                            self.b.branch_nonzero(is_none, bb_ok, fb);
                        } else {
                            self.b.branch_zero(is_none, bb_ok, fb);
                        }
                        self.b.switch_to(bb_ok);
                    }
                    if !fields.is_empty() {
                        let enum_is_agg = self.types().is_aggregate(ty);
                        let base_addr = if enum_is_agg {
                            Some(src_addr.unwrap_or_else(|| self.materialize_addr(val, ty)))
                        } else {
                            None
                        };
                        for (fidx, fpat) in fields {
                            let fi = &vfields[*fidx];
                            if self.types().is_zero_sized(fi.ty) {
                                self.emit_pat_with_addr(
                                    IrVal::Void,
                                    src_addr,
                                    fi.ty,
                                    fpat,
                                    fail_bb,
                                );
                            } else if let Some(baddr) = base_addr {
                                let faddr = if fi.offset == 0 {
                                    baddr
                                } else {
                                    self.b.binop_imm(BinOp::Add, baddr, fi.offset as i64)
                                };
                                let fv = if self.types().is_aggregate(fi.ty) {
                                    IrVal::Addr(faddr)
                                } else {
                                    self.load_irval_from_addr(faddr, fi.ty, false)
                                };
                                self.emit_pat_with_addr(fv, Some(faddr), fi.ty, fpat, fail_bb);
                            } else {
                                let sv = self.as_scalar(val, fi.ty);
                                self.emit_pat_with_addr(
                                    IrVal::Scalar(sv),
                                    src_addr,
                                    fi.ty,
                                    fpat,
                                    fail_bb,
                                );
                            }
                        }
                    }
                    return;
                }
                if tagless_zst {
                    if vfields.iter().any(|f| self.types().is_uninhabited(f.ty))
                        && let Some(fb) = fail_bb
                    {
                        self.b.jmp(fb);
                        self.terminated = true;
                        return;
                    }
                    for (fidx, fpat) in fields {
                        let fi = &vfields[*fidx];
                        self.emit_pat_with_addr(IrVal::Void, src_addr, fi.ty, fpat, fail_bb);
                    }
                    return;
                }
                if let Some(fb) = fail_bb
                    && tag_ty != TY_UNIT
                {
                    let eq = if matches!(
                        self.types().int_kind(tag_ty),
                        Some(IntKind::I128 | IntKind::U128)
                    ) {
                        let a = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                        let (tlo, thi) = load_i128(&mut self.b, a);
                        let (dlo, dhi) = imm_i128(&mut self.b, *discriminant);
                        cmp128(&mut self.b, BinOpKind::Eq, tlo, thi, dlo, dhi, false)
                    } else {
                        let tag_val = if !has_payload {
                            self.as_scalar(val, ty)
                        } else {
                            let a = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                            self.b.load(a, load_kind_for(self.types(), tag_ty))
                        };
                        let raw_disc = self.b.imm(*discriminant as i64);
                        let disc_v = self.normalize_int(raw_disc, tag_ty);
                        self.b.binop(BinOp::Eq, tag_val, disc_v)
                    };
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(eq, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
                if !fields.is_empty() {
                    let base_addr = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                    for (fidx, fpat) in fields {
                        let fi = &vfields[*fidx];
                        let off = (payload_off + fi.offset) as i64;
                        let faddr = if off == 0 {
                            base_addr
                        } else {
                            self.b.binop_imm(BinOp::Add, base_addr, off)
                        };
                        let fv = self.load_irval_from_addr(faddr, fi.ty, false);
                        self.emit_pat_with_addr(fv, Some(faddr), fi.ty, fpat, fail_bb);
                    }
                }
            }
            HirPatKind::Struct { fields } => {
                let (sfields, packed, pack_cap) = match self.types().get(ty).clone() {
                    TypeKind::Struct(s) => (
                        s.fields.clone(),
                        s.repr.packed.is_some(),
                        s.repr.packed.map(|p| u64::from(p.max(1))),
                    ),
                    TypeKind::Union(u) => (
                        u.fields,
                        u.repr.packed.is_some(),
                        u.repr.packed.map(|p| u64::from(p.max(1))),
                    ),
                    _ => return,
                };
                if fields.is_empty() {
                    return;
                }
                if self.types().is_unsized(ty) {
                    let fat_addr = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                    let data = self.b.load(fat_addr, LoadKind::I64);
                    let maddr = self.b.binop_imm(BinOp::Add, fat_addr, 8);
                    let meta = self.b.load(maddr, LoadKind::I64);
                    for (fidx, fpat) in fields {
                        let fi = &sfields[*fidx];
                        if self.types().is_unsized(fi.ty) {
                            let fdata = if fi.offset == 0 {
                                data
                            } else if pack_cap != Some(1) && self.types().unsized_tail_is_dyn(fi.ty)
                            {
                                let aoff = self.align_up_dyn_offset(fi.offset, meta, pack_cap);
                                self.b.binop(BinOp::Add, data, aoff)
                            } else {
                                self.b.binop_imm(BinOp::Add, data, fi.offset as i64)
                            };
                            let sub_fat_addr = self.alloc_temp_addr(TY_STR_REF);
                            self.b.store(sub_fat_addr, fdata, StoreKind::I64);
                            let sub_maddr = self.b.binop_imm(BinOp::Add, sub_fat_addr, 8);
                            self.b.store(sub_maddr, meta, StoreKind::I64);
                            self.emit_pat_with_addr(
                                IrVal::Addr(sub_fat_addr),
                                Some(sub_fat_addr),
                                fi.ty,
                                fpat,
                                fail_bb,
                            );
                        } else {
                            let faddr = if fi.offset == 0 {
                                data
                            } else {
                                self.b.binop_imm(BinOp::Add, data, fi.offset as i64)
                            };
                            let fv = self.load_irval_from_addr(faddr, fi.ty, packed);
                            self.emit_pat_with_addr(fv, Some(faddr), fi.ty, fpat, fail_bb);
                        }
                    }
                    return;
                }
                let base_addr = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                for (fidx, fpat) in fields {
                    let fi = &sfields[*fidx];
                    let faddr = if fi.offset == 0 {
                        base_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, base_addr, fi.offset as i64)
                    };
                    let fv = self.load_irval_from_addr(faddr, fi.ty, packed);
                    self.emit_pat_with_addr(fv, Some(faddr), fi.ty, fpat, fail_bb);
                }
            }
            HirPatKind::Tuple { elems } => {
                if elems.is_empty() {
                    return;
                }
                let (offsets, etys) = match self.types().get(ty).clone() {
                    TypeKind::Tuple(t) => (t.offsets, t.elems),
                    _ => return,
                };
                let base_addr = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                for (eidx, epat) in elems {
                    let off = offsets[*eidx] as i64;
                    let eaddr = if off == 0 {
                        base_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, base_addr, off)
                    };
                    let ev = self.load_irval_from_addr(eaddr, etys[*eidx], false);
                    self.emit_pat_with_addr(ev, Some(eaddr), etys[*eidx], epat, fail_bb);
                }
            }
            HirPatKind::Array { elems } => {
                let elem_ty = match self.types().get(ty) {
                    TypeKind::Array { elem, .. } => *elem,
                    _ => return,
                };
                let esz = self.types().size_of(elem_ty) as i64;
                let base_addr = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                for (idx, epat) in elems {
                    let off = (*idx as i64) * esz;
                    let eaddr = if off == 0 {
                        base_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, base_addr, off)
                    };
                    let ev = self.load_irval_from_addr(eaddr, elem_ty, false);
                    self.emit_pat_with_addr(ev, Some(eaddr), elem_ty, epat, fail_bb);
                }
            }
            HirPatKind::Slice(sp) => {
                let HirSlicePat {
                    prefix,
                    has_rest,
                    rest_binding,
                    suffix,
                } = sp.as_ref();
                let (data_ptr, len_v, elem_ty) = match self.types().get(ty).clone() {
                    TypeKind::Array { elem, len } => {
                        let a = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                        (a, self.b.imm(len as i64), elem)
                    }
                    TypeKind::Struct(st) => {
                        let a = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                        if st.fields.len() == 1
                            && let Some(elem) = self.types().fat_ptr_elem(st.fields[0].ty)
                        {
                            let off = st.fields[0].offset as i64;
                            let base = if off == 0 {
                                a
                            } else {
                                self.b.binop_imm(BinOp::Add, a, off)
                            };
                            let p = self.b.load(base, LoadKind::I64);
                            let la = self.b.binop_imm(BinOp::Add, base, 8);
                            let l = self.b.load(la, LoadKind::I64);
                            (p, l, elem)
                        } else if let (Some(pf), Some(lf)) = (
                            st.fields.iter().find(|f| f.name == "__ptr"),
                            st.fields.iter().find(|f| f.name == "__len"),
                        ) && let Some(elem) = self.types().deref_inner(pf.ty)
                        {
                            let pa = if pf.offset == 0 {
                                a
                            } else {
                                self.b.binop_imm(BinOp::Add, a, pf.offset as i64)
                            };
                            let la = if lf.offset == 0 {
                                a
                            } else {
                                self.b.binop_imm(BinOp::Add, a, lf.offset as i64)
                            };
                            let p = self.b.load(pa, LoadKind::I64);
                            let l = self.b.load(la, LoadKind::I64);
                            (p, l, elem)
                        } else {
                            let p = self.b.load(a, LoadKind::I64);
                            let la = self.b.binop_imm(BinOp::Add, a, 8);
                            let l = self.b.load(la, LoadKind::I64);
                            (p, l, TY_U8)
                        }
                    }
                    _ => {
                        let a = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                        let p = self.b.load(a, LoadKind::I64);
                        let la = self.b.binop_imm(BinOp::Add, a, 8);
                        let l = self.b.load(la, LoadKind::I64);
                        let e = match self.types().get(ty) {
                            TypeKind::Slice(elem) => *elem,
                            _ => self.types().fat_ptr_elem(ty).unwrap_or(TY_U8),
                        };
                        (p, l, e)
                    }
                };
                let min_len = (prefix.len() + suffix.len()) as i64;
                if let Some(fb) = fail_bb {
                    let cmp_op = if *has_rest { BinOp::Uge } else { BinOp::Eq };
                    let cmp = self.b.binop_imm(cmp_op, len_v, min_len);
                    let bb_ok = self.b.new_block();
                    self.b.branch_nonzero(cmp, bb_ok, fb);
                    self.b.switch_to(bb_ok);
                }
                let esz = self.types().size_of(elem_ty) as i64;
                for (i, pp) in prefix.iter().enumerate() {
                    let off = (i as i64) * esz;
                    let eaddr = if off == 0 {
                        data_ptr
                    } else {
                        self.b.binop_imm(BinOp::Add, data_ptr, off)
                    };
                    let ev = self.load_irval_from_addr(eaddr, elem_ty, false);
                    self.emit_pat_with_addr(ev, Some(eaddr), elem_ty, pp, fail_bb);
                }
                if let Some(rlid) = *rest_binding {
                    let pre_bytes = (prefix.len() as i64) * esz;
                    let rptr = if pre_bytes == 0 {
                        data_ptr
                    } else {
                        self.b.binop_imm(BinOp::Add, data_ptr, pre_bytes)
                    };
                    let rty = self.f.locals[rlid.0 as usize].ty;
                    if matches!(self.types().get(rty), TypeKind::Array { .. }) {
                        let raddr = self.local_addr_of(rlid);
                        let copy_sz = self.types().size_of(rty) as i64;
                        let copy_al = self.types().align_of(rty).max(1) as u32;
                        if copy_sz > 0 {
                            self.b.mcpy(raddr, rptr, copy_sz, copy_al);
                        }
                    } else if self.types().is_fat_ptr(rty) {
                        let raddr = self.local_addr_of(rlid);
                        let rlen = self.b.binop_imm(BinOp::Sub, len_v, min_len);
                        self.b.store(raddr, rptr, StoreKind::I64);
                        let rladdr = self.b.binop_imm(BinOp::Add, raddr, 8);
                        self.b.store(rladdr, rlen, StoreKind::I64);
                    } else {
                        self.store_local_val(rlid, IrVal::Scalar(rptr), rty);
                    }
                }
                let suf_n = suffix.len() as i64;
                for (j, sp) in suffix.iter().enumerate() {
                    let idx_from_end = suf_n - (j as i64);
                    let idx = self.b.binop_imm(BinOp::Sub, len_v, idx_from_end);
                    let off = self.b.binop_imm(BinOp::Mul, idx, esz);
                    let eaddr = self.b.binop(BinOp::Add, data_ptr, off);
                    let ev = self.load_irval_from_addr(eaddr, elem_ty, false);
                    self.emit_pat_with_addr(ev, Some(eaddr), elem_ty, sp, fail_bb);
                }
            }
            HirPatKind::Deref(inner) => {
                let pointee_ty = self.types().deref_inner(ty).unwrap_or(inner.ty);
                if self.types().is_fat_ptr(ty) {
                    let fat_addr = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                    self.emit_pat_with_addr(val, Some(fat_addr), pointee_ty, inner, fail_bb);
                } else {
                    let ptr = self.as_scalar(val, ty);
                    let loaded = self.load_irval_from_addr(ptr, pointee_ty, false);
                    self.emit_pat_with_addr(loaded, Some(ptr), pointee_ty, inner, fail_bb);
                }
            }
            HirPatKind::Overloaded { deref, pat: inner } => {
                let place = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                let abi = self.m.fn_abis[deref].clone();
                let target = CallTarget::Direct(self.m.fn_ent_pcs[deref]);
                let conv = CallConv::Target;
                let pointer = self.emit_call_with_first_ptr(
                    target,
                    &abi,
                    &[ty],
                    Some(place),
                    &[],
                    inner.ty,
                    false,
                    conv,
                    None,
                );
                self.emit_pat_with_addr(pointer, None, inner.ty, inner, fail_bb);
            }
            HirPatKind::Or(alts) => {
                if alts.len() >= 4
                    && let Some(signed) = match self.types().get(ty) {
                        TypeKind::Char => Some(false),
                        TypeKind::Int(k) if k.bits() <= 64 => Some(k.signed()),
                        _ => None,
                    }
                    && let Some(merged) = merge_scalar_or_ranges(alts, signed)
                {
                    let sv = self.as_scalar(val, ty);
                    let bb_ok = self.b.new_block();
                    let (ge_op, le_op) = if signed {
                        (BinOp::Ge, BinOp::Le)
                    } else {
                        (BinOp::Uge, BinOp::Ule)
                    };
                    for (i, &(lo, hi)) in merged.iter().enumerate() {
                        let is_last = i + 1 == merged.len();
                        let cond = if lo == hi {
                            self.b.binop_imm(BinOp::Eq, sv, lo)
                        } else {
                            let c1 = self.b.binop_imm(ge_op, sv, lo);
                            let c2 = self.b.binop_imm(le_op, sv, hi);
                            self.b.binop(BinOp::And, c1, c2)
                        };
                        if is_last {
                            if let Some(fb) = fail_bb {
                                self.b.branch_nonzero(cond, bb_ok, fb);
                            } else {
                                self.b.jmp(bb_ok);
                            }
                        } else {
                            let next_bb = self.b.new_block();
                            self.b.branch_nonzero(cond, bb_ok, next_bb);
                            self.b.switch_to(next_bb);
                        }
                    }
                    self.terminated = false;
                    self.b.switch_to(bb_ok);
                } else {
                    let bb_ok = self.b.new_block();
                    let mut any_ok = false;
                    for (i, alt) in alts.iter().enumerate() {
                        let is_last = i + 1 == alts.len();
                        let alt_fail = if is_last {
                            fail_bb
                        } else {
                            Some(self.b.new_block())
                        };
                        self.emit_pat_with_addr(val, src_addr, ty, alt, alt_fail);
                        if !self.terminated {
                            self.b.jmp(bb_ok);
                            any_ok = true;
                        }
                        if !is_last {
                            self.terminated = false;
                            self.b.switch_to(alt_fail.unwrap());
                        }
                    }
                    if any_ok {
                        self.terminated = false;
                        self.b.switch_to(bb_ok);
                    } else {
                        self.terminated = true;
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn try_eval_match_switch<F>(
        &mut self,
        sty: TypeId,
        arms: &[HirMatchArm],
        res_ty: TypeId,
        has_val: bool,
        rslot: i64,
        arm_dst: Option<AggDst>,
        bb_merge: BlockId,
        load_scrut: &F,
    ) -> Option<(usize, bool, bool)>
    where
        F: Fn(&mut Self) -> (IrVal, Option<ValueId>),
    {
        if arms.is_empty() {
            return None;
        }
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
                if e.niche.is_some() {
                    return None;
                }
                let ok_tag = match self.types().get(e.tag_ty) {
                    TypeKind::Bool => true,
                    TypeKind::Int(k) => k.bits() <= 64,
                    _ => false,
                };
                if !ok_tag {
                    return None;
                }
                SwitchTarget::Enum {
                    enum_ty: cur_ty,
                    tag_ty: e.tag_ty,
                    has_payload: e.has_payload,
                    payload_off: e.payload_offset,
                    signed: self.types().is_signed_int(e.tag_ty),
                }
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
        let disc_ty = target.disc_ty();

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

        let (scrut_val, scrut_addr) = load_scrut(self);
        let (inner_val, inner_addr) = if deref_depth == 0 {
            (scrut_val, scrut_addr)
        } else {
            let mut ptr = self.as_scalar(scrut_val, sty);
            for _ in 1..deref_depth {
                ptr = self.b.load(ptr, LoadKind::I64);
            }
            let iv = match target {
                SwitchTarget::Enum {
                    has_payload: true, ..
                } => IrVal::Addr(ptr),
                _ => self.load_irval_from_addr(ptr, cur_ty, false),
            };
            (iv, Some(ptr))
        };

        let (disc, enum_addr) = match target {
            SwitchTarget::Enum {
                enum_ty,
                tag_ty,
                has_payload: true,
                ..
            } => {
                let a = inner_addr.unwrap_or_else(|| self.materialize_addr(inner_val, enum_ty));
                let raw = self.b.load(a, load_kind_for(self.types(), tag_ty));
                (raw, Some(a))
            }
            SwitchTarget::Enum {
                enum_ty,
                tag_ty,
                has_payload: false,
                ..
            } => {
                let raw = self.as_scalar(inner_val, enum_ty);
                (self.normalize_int(raw, tag_ty), inner_addr)
            }
            SwitchTarget::Scalar { val_ty, .. } => {
                let raw = self.as_scalar(inner_val, val_ty);
                let norm = if val_ty == TY_CHAR {
                    self.b.binop_imm(BinOp::And, raw, 0xffff_ffff)
                } else {
                    self.normalize_int(raw, val_ty)
                };
                (norm, inner_addr)
            }
        };
        let _ = disc_ty;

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

        let lt_op = if signed { BinOp::Lt } else { BinOp::Ult };
        if !self.emit_rust_switch_bit_test(disc, &cases, deflt_bb)
            && !self.emit_rust_switch_table(disc, &cases, deflt_bb)
        {
            self.emit_rust_switch_search(disc, &cases, lt_op, deflt_bb);
        }

        for (chain_bb, entries) in deferred_chains {
            self.terminated = false;
            self.b.switch_to(chain_bb);
            for (ei, entry) in entries.iter().enumerate() {
                let is_last = ei + 1 == entries.len();
                let fail_bb = if is_last {
                    deflt_bb
                } else {
                    self.b.new_block()
                };
                if let Some((vidx, fields)) = entry.variant_fields
                    && let SwitchTarget::Enum {
                        enum_ty,
                        payload_off,
                        ..
                    } = target
                {
                    let vfields = match self.types().get(enum_ty) {
                        TypeKind::Enum(e) => e.variants[vidx].fields.clone(),
                        _ => Vec::new(),
                    };
                    let base_addr =
                        enum_addr.unwrap_or_else(|| self.materialize_addr(inner_val, enum_ty));
                    for (fidx, fpat) in fields {
                        if matches!(fpat.kind, HirPatKind::Wildcard) {
                            continue;
                        }
                        let fi = &vfields[*fidx];
                        let off = (payload_off + fi.offset) as i64;
                        let faddr = if off == 0 {
                            base_addr
                        } else {
                            self.b.binop_imm(BinOp::Add, base_addr, off)
                        };
                        let fv = self.load_irval_from_addr(faddr, fi.ty, false);
                        self.emit_pat_with_addr(fv, Some(faddr), fi.ty, fpat, Some(fail_bb));
                        if self.terminated {
                            break;
                        }
                    }
                }
                if !self.terminated && !entry.outer_bindings.is_empty() {
                    let (sv, sa) = load_scrut(self);
                    for &(local, by_ref, at_inner) in entry.outer_bindings.iter().rev() {
                        let (bval, baddr, bty) = if at_inner {
                            (inner_val, inner_addr, cur_ty)
                        } else {
                            (sv, sa, sty)
                        };
                        self.bind_switch_local(local, by_ref, bval, baddr, bty);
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
                    self.b.switch_to(fail_bb);
                }
            }
        }

        if let Some((bind_bb, ci, body_bb)) = catch_all_bind_bb {
            self.terminated = false;
            self.b.switch_to(bind_bb);
            let (sv, sa) = load_scrut(self);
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
            self.b.switch_to(body_bb);
            let arm_scope = self.push_scope();
            let mut pat_locals = Vec::new();
            collect_pat_local_ids(&arms[arm_idx].pat, &mut pat_locals);
            for &lid in &pat_locals {
                self.record_local_binding(lid);
            }
            let bv = self.eval_expr_into(&arms[arm_idx].body, arm_dst);
            if !self.terminated {
                if has_val && arm_dst.is_none() {
                    self.store_irval_to_slot(rslot, bv, res_ty);
                }
                self.end_scope(arm_scope, None);
                self.b.jmp(bb_merge);
                any_reached_merge = true;
            } else {
                self.scopes.pop();
            }
        }

        if let Some(tb) = trap_bb {
            self.terminated = false;
            self.b.switch_to(tb);
            let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
            self.b.unreachable();
            return Some((arms.len(), any_reached_merge, false));
        }
        if let Some(fb) = fallback_bb {
            self.terminated = false;
            self.b.switch_to(fb);
            return Some((prefix_end, any_reached_merge, true));
        }
        Some((arms.len(), any_reached_merge, false))
    }

    fn bind_switch_local(
        &mut self,
        local: LocalId,
        by_ref: bool,
        val: IrVal,
        src_addr: Option<ValueId>,
        ty: TypeId,
    ) {
        let local_ty = self.f.locals[local.0 as usize].ty;
        let has_storage = self.local_has_storage(local);
        if by_ref {
            if self.types().is_fat_ptr(local_ty) {
                if let Some(fat_addr) = src_addr
                    && has_storage
                {
                    let dst = self.local_addr_of(local);
                    self.b.mcpy(dst, fat_addr, 16, 8);
                }
            } else {
                let addr = src_addr.unwrap_or_else(|| self.materialize_fresh_temp_addr(val, ty));
                if has_storage {
                    self.store_local_val(local, IrVal::Scalar(addr), local_ty);
                }
            }
        } else {
            self.store_local_val(local, val, ty);
        }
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

#[derive(Clone, Copy)]
enum SwitchTarget {
    Enum {
        enum_ty: TypeId,
        tag_ty: TypeId,
        has_payload: bool,
        payload_off: u64,
        signed: bool,
    },
    Scalar {
        val_ty: TypeId,
        signed: bool,
    },
}

impl SwitchTarget {
    fn signed(self) -> bool {
        match self {
            SwitchTarget::Enum { signed, .. } | SwitchTarget::Scalar { signed, .. } => signed,
        }
    }

    fn disc_ty(self) -> TypeId {
        match self {
            SwitchTarget::Enum { tag_ty, .. } => tag_ty,
            SwitchTarget::Scalar { val_ty, .. } => val_ty,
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
        HirPatKind::Binding {
            local,
            by_ref,
            subpat,
        } => {
            if subpat.is_none() {
                if cur_depth == 0 && outer_binds.is_empty() {
                    *is_catch_all = true;
                    true
                } else {
                    false
                }
            } else if cur_depth == 0 || cur_depth == deref_depth {
                outer_binds.push((*local, *by_ref, cur_depth == deref_depth && deref_depth > 0));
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
                discriminant,
                fields,
            } = ev.as_ref();
            if cur_depth != deref_depth {
                return false;
            }
            let SwitchTarget::Enum { tag_ty, .. } = *target else {
                return false;
            };
            if has_guard && fields.iter().any(|(_, p)| pat_has_or(p)) {
                return false;
            }
            let has_real_fields = fields
                .iter()
                .any(|(_, p)| !matches!(p.kind, HirPatKind::Wildcard));
            let key = normalize_disc_const(*discriminant, tag_ty, types);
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

fn expand_or_pats(pat: &HirPat) -> Vec<HirPat> {
    if !pat_has_or(pat) {
        return vec![pat.clone()];
    }
    match &pat.kind {
        HirPatKind::Or(alts) => alts.iter().flat_map(expand_or_pats).collect(),
        HirPatKind::Binding {
            local,
            by_ref,
            subpat: Some(sub),
        } => expand_or_pats(sub)
            .into_iter()
            .map(|s| HirPat {
                kind: HirPatKind::Binding {
                    local: *local,
                    by_ref: *by_ref,
                    subpat: Some(Box::new(s)),
                },
                ty: pat.ty,
                span: pat.span,
            })
            .collect(),
        HirPatKind::Deref(inner) => expand_or_pats(inner)
            .into_iter()
            .map(|p| HirPat {
                kind: HirPatKind::Deref(Box::new(p)),
                ty: pat.ty,
                span: pat.span,
            })
            .collect(),
        HirPatKind::Overloaded { deref, pat: inner } => expand_or_pats(inner)
            .into_iter()
            .map(|p| HirPat {
                kind: HirPatKind::Overloaded {
                    deref: *deref,
                    pat: Box::new(p),
                },
                ty: pat.ty,
                span: pat.span,
            })
            .collect(),
        HirPatKind::EnumVariant(ev) => expand_indexed_pats(&ev.fields)
            .into_iter()
            .map(|fs| HirPat {
                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                    variant_idx: ev.variant_idx,
                    discriminant: ev.discriminant,
                    fields: fs,
                })),
                ty: pat.ty,
                span: pat.span,
            })
            .collect(),
        HirPatKind::Struct { fields } => expand_indexed_pats(fields)
            .into_iter()
            .map(|fs| HirPat {
                kind: HirPatKind::Struct { fields: fs },
                ty: pat.ty,
                span: pat.span,
            })
            .collect(),
        HirPatKind::Tuple { elems } => expand_indexed_pats(elems)
            .into_iter()
            .map(|es| HirPat {
                kind: HirPatKind::Tuple { elems: es },
                ty: pat.ty,
                span: pat.span,
            })
            .collect(),
        HirPatKind::Array { elems } => expand_indexed_pats(elems)
            .into_iter()
            .map(|es| HirPat {
                kind: HirPatKind::Array { elems: es },
                ty: pat.ty,
                span: pat.span,
            })
            .collect(),
        _ => vec![pat.clone()],
    }
}

fn expand_indexed_pats(items: &[(usize, HirPat)]) -> Vec<Vec<(usize, HirPat)>> {
    let mut acc: Vec<Vec<(usize, HirPat)>> = vec![Vec::new()];
    for (idx, p) in items {
        let alts = expand_or_pats(p);
        let mut next = Vec::with_capacity(acc.len() * alts.len());
        for prefix in &acc {
            for a in &alts {
                let mut row = prefix.clone();
                row.push((*idx, a.clone()));
                next.push(row);
            }
        }
        acc = next;
    }
    acc
}
