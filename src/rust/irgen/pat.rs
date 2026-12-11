//! Match-expression and pattern lowering onto `SsaBuilder` control flow.

use alloc::vec;
use alloc::vec::Vec;

use crate::c5::ir::{BinOp, BlockId, FpCastKind, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::hir::*;
use crate::rust::types::*;

use super::expr::{FnIrGen, IrVal, is_place_expr};
use super::int128::*;
use super::load_kind_for;

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn eval_match(
        &mut self,
        scrutinee: &HirExpr,
        arms: &[HirMatchArm],
        ty: TypeId,
    ) -> IrVal {
        let sty = scrutinee.ty;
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
                return IrVal::Void;
            }
            let fslot = self.alloc_temp_slot(ptr_inner.ty);
            self.store_irval_to_slot(fslot, fv, ptr_inner.ty);
            ScrutStorage::UnsizedFat(fslot)
        } else if is_place_expr(scrutinee) && !self.types().is_zero_sized(sty) {
            let (paddr, packed) = self.eval_lvalue_addr(scrutinee);
            if self.terminated {
                return IrVal::Void;
            }
            let aslot = self.b.alloc_synthetic_local();
            self.b.store_local(aslot, paddr, StoreKind::I64);
            ScrutStorage::PlaceAddr(aslot, packed)
        } else {
            let sv = self.eval_expr(scrutinee);
            if self.terminated {
                return IrVal::Void;
            }
            let scrut_slot = self.alloc_temp_slot(sty);
            self.store_irval_to_slot(scrut_slot, sv, sty);
            ScrutStorage::TempVal(scrut_slot)
        };

        let bb_merge = self.b.new_block();
        let has_val = !self.types().is_zero_sized(ty);
        let rslot = if has_val { self.alloc_temp_slot(ty) } else { 0 };
        let mut any_reached_merge = false;

        let load_scrut = |this: &mut Self| match storage {
            ScrutStorage::UnsizedFat(fslot) => {
                let fa = this.b.local_addr(fslot);
                (IrVal::Addr(fa), Some(fa))
            }
            ScrutStorage::PlaceAddr(aslot, packed) => {
                let pa = this.b.load_local(aslot, LoadKind::I64);
                (this.load_irval_from_addr(pa, sty, packed), Some(pa))
            }
            ScrutStorage::TempVal(slot) => {
                let v = this.load_irval_from_slot(slot, sty);
                let a = (slot != 0).then(|| this.b.local_addr(slot));
                (v, a)
            }
        };

        for arm in arms {
            let bb_next_arm = self.b.new_block();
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
                        let gv = self.eval_expr(guard);
                        if !self.terminated {
                            let gs = self.as_scalar(gv, TY_BOOL);
                            self.b.branch_nonzero(gs, bb_body, fail_target);
                            any_hit_body = true;
                        }
                    }
                    if !is_last {
                        self.terminated = false;
                        self.b.switch_to(fail_target);
                    }
                }
                if any_hit_body {
                    self.terminated = false;
                    self.b.switch_to(bb_body);
                    let bv = self.eval_expr(&arm.body);
                    if !self.terminated {
                        if has_val {
                            self.store_irval_to_slot(rslot, bv, ty);
                        }
                        self.b.jmp(bb_merge);
                        any_reached_merge = true;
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
                let gv = self.eval_expr(guard);
                if !self.terminated {
                    let gs = self.as_scalar(gv, TY_BOOL);
                    let bb_body = self.b.new_block();
                    self.b.branch_nonzero(gs, bb_body, bb_next_arm);
                    self.b.switch_to(bb_body);
                }
            }
            if !self.terminated {
                let bv = self.eval_expr(&arm.body);
                if !self.terminated {
                    if has_val {
                        self.store_irval_to_slot(rslot, bv, ty);
                    }
                    self.b.jmp(bb_merge);
                    any_reached_merge = true;
                }
            }
            self.terminated = false;
            self.b.switch_to(bb_next_arm);
        }

        // Exhaustive match: fallback block is unreachable.
        let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.b.unreachable();

        if !any_reached_merge {
            self.terminated = true;
            IrVal::Void
        } else {
            self.terminated = false;
            self.b.switch_to(bb_merge);
            if has_val {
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
                let slot = self.local_slots[local.0 as usize];
                let local_ty = self.f.locals[local.0 as usize].ty;
                if *by_ref {
                    if self.types().is_fat_ptr(local_ty) {
                        if let Some(fat_addr) = src_addr
                            && slot != 0
                        {
                            let dst = self.b.local_addr(slot);
                            self.b.mcpy(dst, fat_addr, 16, 8);
                        }
                    } else {
                        let addr =
                            src_addr.unwrap_or_else(|| self.materialize_fresh_temp_addr(val, ty));
                        if slot != 0 {
                            self.b.store_local(slot, addr, StoreKind::I64);
                        }
                    }
                } else {
                    self.store_irval_to_slot(slot, val, ty);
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
            HirPatKind::IntRange { lo, hi, inclusive } => {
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
            HirPatKind::EnumVariant {
                variant_idx,
                discriminant,
                fields,
            } => {
                let (has_payload, tag_ty, payload_off, vfields) = match self.types().get(ty).clone()
                {
                    TypeKind::Enum(e) => (
                        e.has_payload,
                        e.tag_ty,
                        e.payload_offset,
                        e.variants[*variant_idx].fields.clone(),
                    ),
                    _ => return,
                };
                if let Some(fb) = fail_bb {
                    let tag_val = if !has_payload {
                        self.as_scalar(val, ty)
                    } else {
                        let a = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                        self.b.load(a, load_kind_for(self.types(), tag_ty))
                    };
                    let raw_disc = self.b.imm(*discriminant as i64);
                    let disc_v = self.normalize_int(raw_disc, tag_ty);
                    let eq = self.b.binop(BinOp::Eq, tag_val, disc_v);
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
                let (sfields, packed) = match self.types().get(ty).clone() {
                    TypeKind::Struct(s) => (s.fields, s.repr.packed.is_some()),
                    TypeKind::Union(u) => (u.fields, u.repr.packed.is_some()),
                    _ => return,
                };
                if fields.is_empty() {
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
            HirPatKind::Slice {
                prefix,
                has_rest,
                rest_binding,
                suffix,
            } => {
                let (data_ptr, len_v, elem_ty) = match self.types().get(ty).clone() {
                    TypeKind::Array { elem, len } => {
                        let a = src_addr.unwrap_or_else(|| self.materialize_addr(val, ty));
                        (a, self.b.imm(len as i64), elem)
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
                    let rslot = self.local_slots[rlid.0 as usize];
                    let pre_bytes = (prefix.len() as i64) * esz;
                    let rptr = if pre_bytes == 0 {
                        data_ptr
                    } else {
                        self.b.binop_imm(BinOp::Add, data_ptr, pre_bytes)
                    };
                    let rlen = self.b.binop_imm(BinOp::Sub, len_v, min_len);
                    let raddr = self.b.local_addr(rslot);
                    self.b.store(raddr, rptr, StoreKind::I64);
                    let rladdr = self.b.binop_imm(BinOp::Add, raddr, 8);
                    self.b.store(rladdr, rlen, StoreKind::I64);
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
}

fn merge_scalar_or_ranges(alts: &[HirPat], signed: bool) -> Option<Vec<(i64, i64)>> {
    let mut intervals: Vec<(i128, i128)> = Vec::with_capacity(alts.len());
    fn collect(p: &HirPat, out: &mut Vec<(i128, i128)>) -> bool {
        match &p.kind {
            HirPatKind::IntLit(v) => {
                out.push((*v, *v));
                true
            }
            HirPatKind::IntRange { lo, hi, inclusive } => {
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
    match &pat.kind {
        HirPatKind::Or(_) => true,
        HirPatKind::Binding { subpat, .. } => subpat.as_deref().is_some_and(pat_has_or),
        HirPatKind::Deref(inner) => pat_has_or(inner),
        HirPatKind::EnumVariant { fields, .. } | HirPatKind::Struct { fields } => {
            fields.iter().any(|(_, p)| pat_has_or(p))
        }
        HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
            elems.iter().any(|(_, p)| pat_has_or(p))
        }
        HirPatKind::Slice { prefix, suffix, .. } => {
            prefix.iter().any(pat_has_or) || suffix.iter().any(pat_has_or)
        }
        _ => false,
    }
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
        HirPatKind::EnumVariant {
            variant_idx,
            discriminant,
            fields,
        } => expand_indexed_pats(fields)
            .into_iter()
            .map(|fs| HirPat {
                kind: HirPatKind::EnumVariant {
                    variant_idx: *variant_idx,
                    discriminant: *discriminant,
                    fields: fs,
                },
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
