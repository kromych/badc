//! Unary operators and casts (C99 6.5.3, 6.5.4).

use super::super::access::{load_kind_for, load_place, store_kind_for};
use super::super::types::{is_bool_scalar, is_float_ty, is_floating_scalar};
use super::super::*;
use crate::c5::ast::expr_ty;
impl<'a> Walker<'a> {
    /// Walk an `Expr::Unary` rvalue. AddrOf hands off to the lvalue
    /// walk and Deref loads through the address; Neg lowers to the
    /// negate node of its operand's bank, BitNot to a binop against an
    /// immediate.
    pub(super) fn walk_unary(
        &mut self,
        b: &mut SsaBuilder,
        id: ExprId,
        op: UnOp,
        child: ExprId,
        ty: i64,
    ) -> Result<ValueId, WalkError> {
        // GNU C vector extension: `-v` / `~v` are element-wise.
        if matches!(op, UnOp::Neg | UnOp::BitNot) && is_vector_ty(self.structs, ty) {
            return self.walk_vector_unary(b, op, child, ty);
        }
        match op {
            UnOp::Neg => {
                // A 128-bit operand negates as a pair and yields the
                // address of a fresh 16-byte object, as every other
                // 128-bit value-producing operator does.
                if self.expr_is_int128_value(child) {
                    let a = self.int128_operand(b, child)?;
                    let pair = Self::int128_neg(b, a);
                    return Ok(self.int128_materialize(b, pair));
                }
                let v = self.walk_expr_rvalue(b, child)?;
                if self.wide_ld(ty) {
                    return Ok(self.ld_sign(b, v, false));
                }
                if is_floating_scalar(ty) {
                    // C99 6.5.3.3: `-x` keeps the operand's type, so a
                    // `float` negation stays single precision.
                    let neg = b.fneg(v);
                    if is_float_ty(ty) {
                        return Ok(b.mark_f32(neg));
                    }
                    Ok(neg)
                } else {
                    Ok(b.neg(v))
                }
            }
            UnOp::BitNot => {
                let v = self.walk_expr_rvalue(b, child)?;
                Ok(b.binop_imm(BinOp::Xor, v, -1))
            }
            UnOp::Renormalize { nsw } => {
                let v = self.walk_expr_rvalue(b, child)?;
                // The mark over a `/` or `%` is what `passes::narrow` reads at
                // -O; the default level's 64-bit divide leaves it in range.
                let divmod = matches!(
                    self.ast.expr(child),
                    Expr::Binary {
                        op: BinOp::Div | BinOp::Mod,
                        ..
                    }
                );
                if nsw && divmod && !self.optimize {
                    return Ok(v);
                }
                Ok(match load_kind_for(ty, self.target) {
                    kind @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => {
                        b.extend_marked(v, kind, nsw)
                    }
                    _ => v,
                })
            }
            UnOp::AddrOf => self.walk_expr_lvalue(b, child),
            UnOp::Deref => {
                let addr = self.walk_expr_rvalue(b, child)?;
                self.check_access(b, id, addr);
                // C99 6.5.3.2p4 with the address-as-value rule for
                // struct rvalues: the dereference yields the struct's
                // address, which the enclosing site consumes, so there
                // is no load.
                if is_struct_value_ty(ty) {
                    return Ok(addr);
                }
                if self.wide_ld(ty) {
                    return self.read_wide_ld(b, id, addr, ty);
                }
                let kind = load_kind_for(ty, self.target);
                let seg = self.access_seg(child, ty)?;
                let align = self.lvalue_align(id, u32::from(kind.bytes()));
                Ok(load_place(b, addr, kind, seg, is_volatile_ty(ty), align))
            }
        }
    }

    /// C99 6.5.4 cast operator.
    pub(super) fn walk_cast(
        &mut self,
        b: &mut SsaBuilder,
        child: ExprId,
        to_ty: i64,
    ) -> Result<ValueId, WalkError> {
        // An asm statement yields no value, and is never a cast operand.
        let src_ty = expr_ty(self.ast.expr(child)).unwrap_or(Ty::Int as i64);
        if self.wide_ld(src_ty)
            && !self.wide_ld(to_ty)
            && !(is_void_ty(to_ty) || is_pointer_ty(to_ty) || is_struct_ty(to_ty))
            && let Some(v) = self.ld_fold_convert(b, child, to_ty)
        {
            return Ok(v);
        }
        let v = self.walk_expr_rvalue(b, child)?;
        // C99 6.3.2.2p1: a cast to void discards the value.
        if is_void_ty(to_ty) {
            return Ok(v);
        }
        // GNU C: a vector cast keeps the bits of an operand of the same size.
        // A vector or 128-bit value is carried as its address, which passes
        // through; a scalar integer is stored into a fresh object or loaded.
        if is_vector_ty(self.structs, to_ty) || is_vector_ty(self.structs, src_ty) {
            return Ok(match (is_struct_ty(src_ty), is_struct_ty(to_ty)) {
                (true, true) => v,
                (true, false) => {
                    let v = self.flatten_copy_operand(b, child, v)?;
                    b.load(v, load_kind_for(to_ty, self.target))
                }
                _ => {
                    let size = self.struct_size(to_ty);
                    let slot = b.alloc_synthetic_struct(size, i64::from(self.struct_align(to_ty)));
                    let addr = b.local_addr(slot);
                    b.store(addr, v, store_kind_for(src_ty, self.target));
                    addr
                }
            });
        }
        // A 128-bit rvalue is carried as its address, so a cast to an
        // integer or pointer loads the low 8 bytes -- the value mod
        // 2^64 -- and the convert narrows that to `to_ty`. A floating
        // target converts the whole 128-bit value (C99 6.3.1.4), and
        // `_Bool` tests it (6.3.1.2).
        if self.is_int128_value_ty(src_ty) && !is_struct_value_ty(to_ty) {
            let v = self.flatten_copy_operand(b, child, v)?;
            let align = self.int128_align(child);
            if self.wide_ld(to_ty) {
                return Ok(self.ld_from_int128(b, v, src_ty));
            }
            if is_floating_scalar(to_ty) {
                let pair = Self::int128_load_at(b, v, false, align);
                let signed = !is_unsigned_ty(src_ty);
                return Ok(self.int128_to_fp(b, pair, signed, is_float_ty(to_ty)));
            }
            if is_bool_scalar(to_ty) {
                let pair = Self::int128_load_at(b, v, false, align);
                return Ok(Self::int128_to_bool(b, pair));
            }
            let low_ty = unsigned_ty(Ty::LongLong as i64);
            let low = b.load_at(v, load_kind_for(low_ty, self.target), false, align);
            return Ok(self.convert_scalar_value(b, low, low_ty, to_ty));
        }
        // The reverse: a scalar cast to a 128-bit type materializes a
        // 16-byte object, whose address is the value.
        if self.wide_ld(src_ty) && self.is_int128_value_ty(to_ty) {
            return Ok(self.ld_to_int128(b, v, to_ty));
        }
        if !is_struct_value_ty(src_ty) && self.is_int128_value_ty(to_ty) {
            let slot = b.alloc_synthetic_struct(16, 8);
            let addr = b.local_addr(slot);
            self.store_scalar_as_int128(b, addr, v, src_ty, to_ty);
            return Ok(addr);
        }
        Ok(self.convert_scalar_value(b, v, src_ty, to_ty))
    }
}
