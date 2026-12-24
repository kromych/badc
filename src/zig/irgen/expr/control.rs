//! Control flow, switch dispatch, and returns.

use super::super::abi::ZigReturnAbi;
use super::super::wide_int::*;
use super::{ControlTarget, FnIrGen, IntWords, IrVal};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::ir::{BinOp, LoadKind, ValueId};
use crate::zig::hir::*;
use crate::zig::types::*;
use alloc::vec::Vec;

impl<'a, 'b> FnIrGen<'a, 'b> {
    pub(super) fn lower_if(
        &mut self,
        cond: &HirExpr,
        then_expr: &HirExpr,
        else_expr: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let cv = self.lower_expr(cond);
        if self.terminated {
            return IrVal::Void;
        }
        let cond_s = self.as_scalar(cv, cond.ty);
        let need_res = else_expr.is_some() && !self.types().is_zero_sized(ty);
        let res_slot = if need_res {
            Some(self.alloc_temp_slot(ty))
        } else {
            None
        };
        let bb_then = self.b.new_block();
        let bb_else = self.b.new_block();
        let bb_merge = self.b.new_block();

        self.b.branch_nonzero(cond_s, bb_then, bb_else);

        self.b.switch_to(bb_then);
        self.terminated = false;
        let tv = self.lower_expr(then_expr);
        let then_term = self.terminated;
        if !then_term {
            if let Some(slot) = res_slot {
                let dst = self.b.local_addr(slot);
                self.copy_val_to_addr(tv, dst, ty);
            }
            self.b.jmp(bb_merge);
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        let else_term = if let Some(ee) = else_expr {
            let ev = self.lower_expr(ee);
            let et = self.terminated;
            if !et {
                if let Some(slot) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(ev, dst, ty);
                }
                self.b.jmp(bb_merge);
            }
            et
        } else {
            self.b.jmp(bb_merge);
            false
        };

        self.b.switch_to(bb_merge);
        if then_term && else_term {
            self.terminated = true;
            return IrVal::Void;
        }
        self.terminated = false;
        if let Some(slot) = res_slot {
            let addr = self.b.local_addr(slot);
            self.load_val_from_addr(addr, ty)
        } else {
            IrVal::Void
        }
    }

    pub(super) fn lower_while(
        &mut self,
        label: u32,
        cond: &HirExpr,
        cont: Option<&HirExpr>,
        body: &HirExpr,
        else_expr: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let bb_head = self.b.new_block();
        let bb_body = self.b.new_block();
        let bb_cont = self.b.new_block();
        let bb_else = self.b.new_block();
        let bb_exit = self.b.new_block();

        let res_slot = if !self.types().is_zero_sized(ty) {
            Some((self.alloc_temp_slot(ty), ty))
        } else {
            None
        };
        self.targets.insert(
            label,
            ControlTarget {
                break_bb: bb_exit,
                continue_bb: Some(bb_cont),
                result_slot: res_slot,
            },
        );

        self.b.jmp(bb_head);
        self.b.switch_to(bb_head);
        self.terminated = false;
        let cv = self.lower_expr(cond);
        let cond_s = self.as_scalar(cv, cond.ty);
        self.b.branch_nonzero(cond_s, bb_body, bb_else);

        self.b.switch_to(bb_body);
        self.terminated = false;
        let _ = self.lower_expr(body);
        if !self.terminated {
            self.b.jmp(bb_cont);
        }

        self.b.switch_to(bb_cont);
        self.terminated = false;
        if let Some(ce) = cont {
            let _ = self.lower_expr(ce);
        }
        if !self.terminated {
            self.b.jmp(bb_head);
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        if let Some(ee) = else_expr {
            let ev = self.lower_expr(ee);
            if !self.terminated {
                if let Some((slot, rty)) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(ev, dst, rty);
                }
                self.b.jmp(bb_exit);
            }
        } else {
            self.b.jmp(bb_exit);
        }

        self.targets.remove(&label);
        self.b.switch_to(bb_exit);
        self.terminated = false;
        if let Some((slot, rty)) = res_slot {
            let addr = self.b.local_addr(slot);
            self.load_val_from_addr(addr, rty)
        } else {
            IrVal::Void
        }
    }

    /// The integer or enum `v` of type `ty` as its words, and whether it
    /// is signed.
    pub(super) fn int_words(&mut self, v: IrVal, ty: TypeId) -> (IntWords, bool) {
        if self.types().is_packed(ty) {
            return self.packed_words(v, ty);
        }
        if let Some(signed) = self.types().wide_int_signed(ty) {
            let addr = self.as_addr(v, ty);
            return (IntWords::Limbs(self.load_int_limbs(addr, ty)), signed);
        }
        let int_ty = match self.types().get(ty) {
            TypeKind::Enum(e) => e.backing_ty,
            _ => ty,
        };
        let signed = self.types().int_info(int_ty).is_some_and(|(s, _)| s);
        (IntWords::Word(self.as_scalar(v, ty)), signed)
    }

    /// The packed struct or union `v` of type `ty` as the words of its
    /// backing integer, and whether that is signed.
    fn packed_words(&mut self, v: IrVal, ty: TypeId) -> (IntWords, bool) {
        let backing = match self.types().get(ty) {
            TypeKind::Struct(s) => s.backing_ty,
            TypeKind::Union(u) => u.backing_ty,
            _ => None,
        };
        let signed = backing
            .and_then(|b| self.types().int_info(b))
            .is_some_and(|(s, _)| s);
        let (size, bits) = (self.types().size_of(ty), self.types().bit_size_of(ty));
        let bits = bits.clamp(1, 65535) as u16;
        let addr = self.as_addr(v, ty);
        if size <= 8 {
            let w = self.b.load(addr, LoadKind::int_of_width(size.max(1) as u8));
            return (
                IntWords::Word(normalize_int(&mut self.b, w, signed, bits)),
                signed,
            );
        }
        let limbs = load_limbs(&mut self.b, addr, size.div_ceil(8) as usize);
        (
            IntWords::Limbs(normalize_limbs(&mut self.b, &limbs, signed, bits)),
            signed,
        )
    }

    /// Whether `disc` lies in `lo..=hi`.
    pub(super) fn words_match(
        &mut self,
        disc: &IntWords,
        lo: &BigInt,
        hi: &BigInt,
        signed: bool,
    ) -> ValueId {
        let (lt, gt) = match signed {
            true => (BinOp::Le, BinOp::Ge),
            false => (BinOp::Ule, BinOp::Uge),
        };
        let word = |v: &BigInt| v.low_u128() as i64;
        match disc {
            &IntWords::Word(v) if lo == hi => self.b.binop_imm(BinOp::Eq, v, word(lo)),
            &IntWords::Word(v) => {
                let ge = self.b.binop_imm(gt, v, word(lo));
                let le = self.b.binop_imm(lt, v, word(hi));
                self.b.binop(BinOp::And, ge, le)
            }
            IntWords::Limbs(v) => {
                let lo_w = big_limbs(&mut self.b, lo, v.len());
                if lo == hi {
                    return cmp_limbs(&mut self.b, BinOp::Eq, v, &lo_w, signed);
                }
                let hi_w = big_limbs(&mut self.b, hi, v.len());
                let ge = cmp_limbs(&mut self.b, BinOp::Ge, v, &lo_w, signed);
                let le = cmp_limbs(&mut self.b, BinOp::Le, v, &hi_w, signed);
                self.b.binop(BinOp::And, ge, le)
            }
        }
    }

    pub(super) fn lower_switch(
        &mut self,
        label: Option<u32>,
        cond: &HirExpr,
        cases: &[HirSwitchCase],
        else_expr: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let disc_ty = cond.ty;
        let bb_dispatch = self.b.new_block();
        let bb_exit = self.b.new_block();
        let res_slot = if !self.types().is_zero_sized(ty) {
            Some((self.alloc_temp_slot(ty), ty))
        } else {
            None
        };

        if let Some(lid) = label {
            self.targets.insert(
                lid,
                ControlTarget {
                    break_bb: bb_exit,
                    continue_bb: Some(bb_dispatch),
                    result_slot: res_slot,
                },
            );
        }

        // The operand is read at each dispatch: a labeled switch's
        // `continue` stores the next operand where `cond` reads it.
        self.b.jmp(bb_dispatch);
        self.b.switch_to(bb_dispatch);
        let cv = self.lower_expr(cond);
        if self.terminated {
            if let Some(lid) = label {
                self.targets.remove(&lid);
            }
            return IrVal::Void;
        }
        let (disc, signed) = self.int_words(cv, disc_ty);

        let mut case_bbs = Vec::with_capacity(cases.len());
        for _ in cases {
            case_bbs.push(self.b.new_block());
        }
        let bb_else = self.b.new_block();

        for (i, c) in cases.iter().enumerate() {
            for (lo, hi) in &c.ranges {
                let matched = self.words_match(&disc, lo, hi, signed);
                let bb_next = self.b.new_block();
                self.b.branch_nonzero(matched, case_bbs[i], bb_next);
                self.b.switch_to(bb_next);
            }
        }
        self.b.jmp(bb_else);

        let mut any_falls_through = false;
        for (i, c) in cases.iter().enumerate() {
            self.b.switch_to(case_bbs[i]);
            self.terminated = false;
            let v = self.lower_expr(&c.body);
            if !self.terminated {
                if let Some((slot, rty)) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(v, dst, rty);
                }
                self.b.jmp(bb_exit);
                any_falls_through = true;
            }
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        // The safe modes panic on an operand no prong names, as Zig's
        // `corrupt_switch`: one an exhaustive enum does not name, before an
        // `else`, and any, with none.
        let corrupt = PanicFn::CorruptSwitch;
        let exhaustive = match self.types().get(disc_ty).clone() {
            TypeKind::Enum(e) if !e.non_exhaustive => Some(e),
            _ => None,
        };
        if let (Some(_), Some(e), true) = (else_expr, exhaustive, self.safety) {
            let named = self.names_enum_value(&disc, signed, disc_ty, &e);
            let out = self.b.binop_imm(BinOp::Eq, named, 0);
            self.check_or_panic(out, corrupt);
        }
        if let Some(ee) = else_expr {
            let v = self.lower_expr(ee);
            if !self.terminated {
                if let Some((slot, rty)) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(v, dst, rty);
                }
                self.b.jmp(bb_exit);
                any_falls_through = true;
            }
        } else if self.safety {
            self.raise(corrupt);
        } else {
            self.b.unreachable();
        }

        if let Some(lid) = label {
            self.targets.remove(&lid);
        }
        self.b.switch_to(bb_exit);
        self.terminated = !any_falls_through && label.is_none();
        if self.terminated {
            return IrVal::Void;
        }
        if let Some((slot, rty)) = res_slot {
            let addr = self.b.local_addr(slot);
            self.load_val_from_addr(addr, rty)
        } else {
            IrVal::Void
        }
    }

    pub(super) fn lower_return(&mut self, val_opt: Option<&HirExpr>) {
        if self.types().is_zero_sized(self.ret_ty) {
            if let Some(e) = val_opt {
                let _ = self.lower_expr(e);
            }
            if !self.terminated {
                self.b.return_none();
                self.terminated = true;
            }
            return;
        }
        if !matches!(self.ret_abi, ZigReturnAbi::Scalar) {
            let v = match val_opt {
                Some(e) => self.lower_expr(e),
                None => IrVal::Void,
            };
            if self.terminated {
                return;
            }
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, self.m.ptr_load_kind());
                self.copy_val_to_addr(v, out_ptr, self.ret_ty);
                self.b.return_(out_ptr);
            } else {
                let tmp = self.alloc_temp_addr(self.ret_ty);
                self.copy_val_to_addr(v, tmp, self.ret_ty);
                self.b.return_(tmp);
            }
            self.terminated = true;
            return;
        }
        let sv = match val_opt {
            Some(e) => {
                let v = self.lower_expr(e);
                if self.terminated {
                    return;
                }
                self.as_scalar(v, self.ret_ty)
            }
            None => self.b.imm(0),
        };
        let sv = match self.types().float_bits(self.ret_ty) {
            Some(16) => self.emit_u32_bits_to_f32(sv),
            _ => sv,
        };
        self.b.return_(sv);
        self.terminated = true;
    }

    pub(super) fn emit_default_return(&mut self) {
        if self.types().is_zero_sized(self.ret_ty) {
            self.b.return_none();
        } else if !matches!(self.ret_abi, ZigReturnAbi::Scalar) {
            let sz = self.types().size_of(self.ret_ty) as i64;
            let al = self.types().align_of(self.ret_ty).max(1) as u32;
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, self.m.ptr_load_kind());
                self.b.mzero(out_ptr, sz, al);
                self.b.return_(out_ptr);
            } else {
                let tmp = self.alloc_temp_addr(self.ret_ty);
                self.b.mzero(tmp, sz, al);
                self.b.return_(tmp);
            }
        } else {
            let z = self.b.imm(0);
            self.b.return_(z);
        }
        self.terminated = true;
    }
}
