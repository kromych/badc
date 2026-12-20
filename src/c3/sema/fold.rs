//! Folding of checked constant expressions. Integer arithmetic is exact and
//! each node's value is wrapped to the width of its type, as c3c folds
//! (bigint.c); a floating-point value is rounded to its type.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use super::Analyzer;
use crate::c3::ast::{BinaryOp, Expr};
use crate::c3::float16::{self as fp, FloatKind};
use crate::c3::hir::{LocalId, TypedExpr, TypedExprKind, TypedStmtKind, TypedUnaryOp};
use crate::c3::types::{ConstVal, TypeId, TypeKind};
use crate::c5::bigint::BigInt;

/// The values of the temporaries a folded block expression binds.
pub(crate) type FoldTemps = BTreeMap<LocalId, ConstVal>;

/// The representation of a scalar type.
#[derive(Clone, Copy)]
enum Scalar {
    Int { bits: u8, signed: bool },
    Float(FloatKind),
    Bool,
}

/// A scalar operand; an integer is exact.
#[derive(Clone)]
enum Num {
    Int(BigInt),
    Float(f64),
    Bool(bool),
}

const TWO_64: f64 = 18_446_744_073_709_551_616.0;
const MAX_DEPTH: u8 = 64;

fn num_of(cv: &ConstVal) -> Option<Num> {
    match *cv {
        ConstVal::Int(n) => Some(Num::Int(BigInt::from_i128(n))),
        ConstVal::Uint(n) => Some(Num::Int(BigInt::from_u128(n))),
        ConstVal::Float(f) => Some(Num::Float(f)),
        ConstVal::Bool(b) => Some(Num::Bool(b)),
        _ => None,
    }
}

fn int_of(v: &BigInt, bits: u8, signed: bool) -> ConstVal {
    let raw = v.low_u128();
    let shift = 128 - u32::from(bits);
    if signed {
        ConstVal::Int(((raw << shift) as i128) >> shift)
    } else {
        ConstVal::Uint((raw << shift) >> shift)
    }
}

fn round_float(f: f64, kind: FloatKind) -> f64 {
    match kind {
        FloatKind::F64 => f,
        FloatKind::F32 => f64::from(f as f32),
        FloatKind::F16 => fp::f16_bits_to_f64(fp::f64_to_f16_bits(f)),
        FloatKind::Bf16 => fp::bf16_bits_to_f64(fp::f64_to_bf16_bits(f)),
    }
}

fn float_of_int(v: &BigInt, kind: FloatKind) -> f64 {
    let (mag, neg) = (v.abs().low_u128(), v.is_neg());
    match kind {
        FloatKind::F64 => fp::u128_to_f64_exact(mag, neg),
        FloatKind::F32 => f64::from(fp::u128_to_f32_exact(mag, neg)),
        FloatKind::F16 => fp::f16_bits_to_f64(fp::u128_to_f16_bits_exact(mag, neg)),
        FloatKind::Bf16 => fp::bf16_bits_to_f64(fp::u128_to_bf16_bits_exact(mag, neg)),
    }
}

/// c3c's `int_from_real`: the conversion saturates each 64-bit half, and a
/// signed target converts the magnitude of a negative value.
fn int_of_float(d: f64, signed: bool) -> BigInt {
    let unsigned = |x: f64| -> BigInt {
        if x >= TWO_64 {
            let hi = (x / TWO_64) as u64;
            let lo = (x - hi as f64 * TWO_64) as u64;
            BigInt::from_u128(u128::from(hi) << 64 | u128::from(lo))
        } else {
            BigInt::from_u128(u128::from(x as u64))
        }
    };
    if signed && d < 0.0 {
        unsigned(-d).neg()
    } else {
        unsigned(d)
    }
}

fn truthy(n: &Num) -> bool {
    match n {
        Num::Int(v) => v.bit_len() != 0,
        Num::Float(f) => *f != 0.0,
        Num::Bool(b) => *b,
    }
}

fn fit(n: Num, to: Scalar) -> ConstVal {
    match to {
        Scalar::Bool => ConstVal::Bool(truthy(&n)),
        Scalar::Int { bits, signed } => match n {
            Num::Int(v) => int_of(&v, bits, signed),
            Num::Float(f) => int_of(&int_of_float(f, signed), bits, signed),
            Num::Bool(b) => int_of(&BigInt::from_i128(i128::from(b)), bits, signed),
        },
        Scalar::Float(kind) => ConstVal::Float(match n {
            Num::Int(v) => float_of_int(&v, kind),
            Num::Float(f) => round_float(f, kind),
            Num::Bool(b) => f64::from(u8::from(b)),
        }),
    }
}

fn compare(op: BinaryOp, ord: Option<Ordering>) -> Option<bool> {
    let ord = match (op, ord) {
        (BinaryOp::Ne, None) => return Some(true),
        (_, None) => return Some(false),
        (_, Some(o)) => o,
    };
    Some(match op {
        BinaryOp::Eq => ord.is_eq(),
        BinaryOp::Ne => ord.is_ne(),
        BinaryOp::Lt => ord.is_lt(),
        BinaryOp::Le => ord.is_le(),
        BinaryOp::Gt => ord.is_gt(),
        BinaryOp::Ge => ord.is_ge(),
        _ => return None,
    })
}

fn int_binop(op: BinaryOp, l: &BigInt, r: &BigInt, bits: u8) -> Option<BigInt> {
    Some(match op {
        BinaryOp::Add => l.add(r),
        BinaryOp::Sub => l.sub(r),
        BinaryOp::Mul => l.mul(r),
        BinaryOp::Div => l.div_rem(r)?.0,
        BinaryOp::Mod => l.div_rem(r)?.1,
        BinaryOp::BitAnd => l.bitwise(r, |a, b| a & b),
        BinaryOp::BitOr => l.bitwise(r, |a, b| a | b),
        BinaryOp::BitXor => l.bitwise(r, |a, b| a ^ b),
        BinaryOp::Shl | BinaryOp::Shr => {
            let n = r
                .to_i128()
                .filter(|&n| (0..i128::from(bits)).contains(&n))? as u64;
            if op == BinaryOp::Shl {
                l.shl(n)
            } else {
                l.shr(n)
            }
        }
        _ => return None,
    })
}

fn float_binop(op: BinaryOp, l: f64, r: f64) -> Option<f64> {
    Some(match op {
        BinaryOp::Add => l + r,
        BinaryOp::Sub => l - r,
        BinaryOp::Mul => l * r,
        BinaryOp::Div => l / r,
        BinaryOp::Mod => l % r,
        _ => return None,
    })
}

impl Analyzer {
    fn scalar(&self, ty: TypeId) -> Option<Scalar> {
        let u = self.types.underlying_repr(ty);
        match self.types.get(u).kind {
            TypeKind::Int { bits, signed } => Some(Scalar::Int { bits, signed }),
            TypeKind::Bool => Some(Scalar::Bool),
            TypeKind::Float { .. } => self.types.float_kind(u).map(Scalar::Float),
            _ => None,
        }
    }

    /// `cv` as a value of type `ty`, wrapped or rounded to it when both are scalars.
    pub(crate) fn fit_to(&self, cv: ConstVal, ty: TypeId) -> ConstVal {
        match (self.scalar(ty), num_of(&cv)) {
            (Some(s), Some(n)) => fit(n, s),
            _ => cv,
        }
    }

    /// The value of the checked expression `e`; `None` when it is not a
    /// compile-time constant.
    pub(crate) fn fold_const(&self, e: &TypedExpr) -> Option<ConstVal> {
        self.fold_const_in(e, &mut FoldTemps::new(), 0)
    }

    pub(crate) fn fold_const_in(
        &self,
        e: &TypedExpr,
        temps: &mut FoldTemps,
        depth: u8,
    ) -> Option<ConstVal> {
        if depth > MAX_DEPTH {
            return None;
        }
        let d = depth + 1;
        let value = match &e.kind {
            TypedExprKind::Const(cv) => cv.clone(),
            TypedExprKind::StringLit(b) => ConstVal::String(b.clone()),
            TypedExprKind::Local(lid) => match temps.get(lid) {
                Some(cv) => cv.clone(),
                None => self.local_const_vals.get(lid)?.clone(),
            },
            TypedExprKind::Cast { expr, to, .. } => {
                let cv = self.fold_const_in(expr, temps, d)?;
                match (self.scalar(*to), num_of(&cv)) {
                    (Some(s), Some(n)) => fit(n, s),
                    (None, None) if self.same_repr(expr.ty, *to) => cv,
                    (None, None) if cv == ConstVal::Null && self.types.is_ptr(*to) => cv,
                    _ => return None,
                }
            }
            TypedExprKind::Unary { op, expr } => {
                let n = num_of(&self.fold_const_in(expr, temps, d)?)?;
                match (op, n) {
                    (TypedUnaryOp::Neg, Num::Int(v)) => fit(Num::Int(v.neg()), self.scalar(e.ty)?),
                    (TypedUnaryOp::Neg, Num::Float(f)) => ConstVal::Float(-f),
                    (TypedUnaryOp::BitNot, Num::Int(v)) => {
                        fit(Num::Int(v.not()), self.scalar(e.ty)?)
                    }
                    (TypedUnaryOp::BitNot | TypedUnaryOp::LogNot, n) => ConstVal::Bool(!truthy(&n)),
                    _ => return None,
                }
            }
            TypedExprKind::Binary { op, lhs, rhs } => {
                let l = self.fold_const_in(lhs, temps, d)?;
                let r = self.fold_const_in(rhs, temps, d)?;
                self.fold_binary(*op, l, r, e.ty)?
            }
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let c = num_of(&self.fold_const_in(cond, temps, d)?)?;
                let pick = if truthy(&c) { then_expr } else { else_expr };
                self.fold_const_in(pick, temps, d)?
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                for st in stmts {
                    match &st.kind {
                        TypedStmtKind::VarInit {
                            local,
                            init: Some(ie),
                            ..
                        } => {
                            let v = self.fold_const_in(ie, temps, d)?;
                            temps.insert(*local, v);
                        }
                        TypedStmtKind::If {
                            cond,
                            else_br: None,
                            ..
                        } => {
                            if self.fold_const_in(cond, temps, d)? != ConstVal::Bool(false) {
                                return None;
                            }
                        }
                        TypedStmtKind::Nop => {}
                        _ => return None,
                    }
                }
                self.fold_const_in(value.as_deref()?, temps, d)?
            }
            _ => return None,
        };
        Some(self.fit_to(value, e.ty))
    }

    fn same_repr(&self, a: TypeId, b: TypeId) -> bool {
        self.types.underlying_repr(a) == self.types.underlying_repr(b)
    }

    fn fold_binary(&self, op: BinaryOp, l: ConstVal, r: ConstVal, ty: TypeId) -> Option<ConstVal> {
        let (ln, rn) = match (num_of(&l), num_of(&r)) {
            (Some(a), Some(b)) => (a, b),
            _ if matches!(op, BinaryOp::Eq | BinaryOp::Ne) => {
                return Some(ConstVal::Bool((l == r) == (op == BinaryOp::Eq)));
            }
            _ => return None,
        };
        let is_cmp = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        let out = self.scalar(ty)?;
        Some(match (ln, rn) {
            (Num::Int(a), Num::Int(b)) if is_cmp => ConstVal::Bool(compare(op, Some(a.cmp(&b)))?),
            (Num::Int(a), Num::Int(b)) => {
                let Scalar::Int { bits, .. } = out else {
                    return None;
                };
                fit(Num::Int(int_binop(op, &a, &b, bits)?), out)
            }
            (Num::Bool(a), Num::Bool(b)) => ConstVal::Bool(match op {
                BinaryOp::Eq => a == b,
                BinaryOp::Ne | BinaryOp::BitXor => a != b,
                BinaryOp::BitAnd | BinaryOp::LogAnd => a && b,
                BinaryOp::BitOr | BinaryOp::LogOr => a || b,
                _ => return None,
            }),
            (Num::Float(a), Num::Float(b)) if is_cmp => {
                ConstVal::Bool(compare(op, a.partial_cmp(&b))?)
            }
            (Num::Float(a), Num::Float(b)) => fit(Num::Float(float_binop(op, a, b)?), out),
            _ => return None,
        })
    }

    /// The bytes of the checked constant `e` of a scalar, array, vector or
    /// struct type; `None` when a member is not a constant scalar.
    pub(crate) fn fold_const_bytes(
        &self,
        e: &TypedExpr,
        temps: &mut FoldTemps,
        depth: u8,
    ) -> Option<Vec<u8>> {
        if depth > MAX_DEPTH {
            return None;
        }
        let d = depth + 1;
        if self.scalar(e.ty).is_some() {
            let cv = self.fold_const_in(e, temps, d)?;
            return self.serialize_const_bytes(&cv, e.ty);
        }
        let size = self.types.size_of(e.ty) as usize;
        let mut buf = vec![0u8; size];
        let put = |buf: &mut Vec<u8>, off: usize, bytes: &[u8]| -> Option<()> {
            buf.get_mut(off..off.checked_add(bytes.len())?)?
                .copy_from_slice(bytes);
            Some(())
        };
        match &e.kind {
            TypedExprKind::StructLit { fields } => {
                for (off, bf, x) in fields {
                    let off = usize::try_from(*off).ok()?;
                    match bf {
                        Some(bf) => {
                            let raw = match num_of(&self.fold_const_in(x, temps, d)?)? {
                                Num::Int(v) => v.low_u128(),
                                Num::Bool(b) => u128::from(b),
                                Num::Float(_) => return None,
                            };
                            let bsz = self.types.size_of(bf.backing) as usize;
                            let is_arr = self.types.array_info(bf.backing).is_some();
                            super::eval::pack_const_bitfield(&mut buf, off, *bf, bsz, is_arr, raw);
                        }
                        None => put(&mut buf, off, &self.fold_const_bytes(x, temps, d)?)?,
                    }
                }
            }
            TypedExprKind::ArrayLit(items) => {
                let (elem, _) =
                    (self.types.array_info(e.ty)).or_else(|| self.types.vector_info(e.ty))?;
                let esz = self.types.size_of(elem) as usize;
                for (i, x) in items.iter().enumerate() {
                    put(&mut buf, i * esz, &self.fold_const_bytes(x, temps, d)?)?;
                }
            }
            TypedExprKind::VectorSplat(x) => {
                let (elem, len) = self.types.vector_info(e.ty)?;
                let lane = self.fold_const_bytes(x, temps, d)?;
                let esz = self.types.size_of(elem) as usize;
                for i in 0..len as usize {
                    put(&mut buf, i * esz, &lane)?;
                }
            }
            TypedExprKind::Cast { expr, to, .. } if self.same_repr(expr.ty, *to) => {
                return self.fold_const_bytes(expr, temps, d);
            }
            TypedExprKind::Const(ConstVal::Bytes(b)) if b.len() == size => buf.clone_from(b),
            _ => return None,
        }
        Some(buf)
    }

    /// The compile-time value of an initializer of type `ty`, checked as
    /// `init` from the source `src`.
    pub(crate) fn fold_initializer(
        &mut self,
        init: &TypedExpr,
        src: &Expr,
        ty: TypeId,
    ) -> Option<ConstVal> {
        let mut temps = FoldTemps::new();
        let folded = if self.scalar(ty).is_some() {
            self.fold_const_in(init, &mut temps, 0)
        } else {
            self.fold_const_bytes(init, &mut temps, 0)
                .map(ConstVal::Bytes)
        };
        // TODO(#3158): strings, addresses and the aggregates holding them
        // are still folded from the AST.
        folded.or_else(|| self.eval_const_for_type(src, ty))
    }
}
