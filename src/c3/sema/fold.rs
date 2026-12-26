//! Folding of checked constant expressions. Integer arithmetic is exact and
//! each node's value is wrapped to the width of its type, as c3c folds
//! (bigint.c); a floating-point value is rounded to its type.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use super::Analyzer;
use crate::badc_codegen::bigint::BigInt;
use crate::c3::ast::BinaryOp;
use crate::c3::float16::{self as fp, FloatKind};
use crate::c3::hir::{
    C3Builtin, GlobalInit, LocalId, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind,
    TypedUnaryOp, UnionPick,
};
use crate::c3::types::{ConstVal, TypeId, TypeKind};

/// The state of one fold: the values of the temporaries a folded block
/// expression binds, and the innermost construct found to have no value.
#[derive(Default)]
pub(crate) struct FoldTemps {
    locals: BTreeMap<LocalId, ConstVal>,
    returned_list: Option<ConstVal>,
    pub(super) refused: Option<&'static str>,
}

impl FoldTemps {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn insert(&mut self, local: LocalId, v: ConstVal) {
        self.locals.insert(local, v);
    }
}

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

/// A constant object a member read projects from: the checked initializer
/// of a constant, or a folded value.
enum Obj<'a> {
    Expr(&'a TypedExpr),
    Val(ConstVal, TypeId),
}

const TWO_64: f64 = 18_446_744_073_709_551_616.0;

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

    /// A pointer's address as an unsigned integer of the pointer's width.
    fn address_scalar(&self, ty: TypeId) -> Option<Scalar> {
        let bits = u8::try_from(self.types.size_of(ty) * 8).ok()?;
        self.types.is_ptr(ty).then_some(Scalar::Int {
            bits,
            signed: false,
        })
    }

    /// `cv` as a value of type `ty`, wrapped or rounded to it when both are scalars.
    pub(crate) fn fit_to(&self, cv: ConstVal, ty: TypeId) -> ConstVal {
        match (self.scalar(ty), num_of(&cv)) {
            (Some(s), Some(n)) => fit(n, s),
            _ => self.bytes_as_scalar(cv, ty),
        }
    }

    fn is_bitstruct(&self, ty: TypeId) -> bool {
        matches!(
            self.types.get(self.types.unwrap_distinct(ty)).kind,
            TypeKind::Bitstruct(_)
        )
    }

    /// Whether bitstruct value `e` is a cast of an integer, directly or as
    /// a constant's initializer: c3c recasts a bitstruct to an integer, and
    /// only a recast of an integer constant is a compile-time integer.
    pub(super) fn int_recast(&self, e: &TypedExpr) -> bool {
        match &e.kind {
            TypedExprKind::Cast { expr, .. } if self.is_bitstruct(expr.ty) => self.int_recast(expr),
            TypedExprKind::Cast { expr, .. } => self.scalar(expr.ty).is_some(),
            TypedExprKind::Global(g) => (self.globals.get(g.0 as usize))
                .and_then(|info| info.const_init.as_ref())
                .is_some_and(|init| self.int_recast(init)),
            _ => false,
        }
    }

    /// The bytes of a value of an integer type as that integer. A bitstruct
    /// stays bytes: c3c recasts it to an integer, which is a constant
    /// initializer and not a compile-time integer.
    pub(crate) fn bytes_as_scalar(&self, cv: ConstVal, ty: TypeId) -> ConstVal {
        if self.is_bitstruct(ty) {
            cv
        } else {
            self.bytes_as_backing(cv, ty)
        }
    }

    /// The bytes of a value with an integer representation, an integer or a
    /// bitstruct's backing, as that integer: they are its memory image.
    pub(crate) fn bytes_as_backing(&self, cv: ConstVal, ty: TypeId) -> ConstVal {
        match (self.scalar(ty), &cv) {
            (Some(s @ Scalar::Int { .. }), ConstVal::Bytes(b))
                if b.len() <= 16 && b.len() as u64 == self.types.size_of(ty) =>
            {
                let v = b
                    .iter()
                    .rev()
                    .fold(0u128, |acc, &x| (acc << 8) | u128::from(x));
                fit(Num::Int(BigInt::from_u128(v)), s)
            }
            _ => cv,
        }
    }

    /// The value of the checked expression `e`; `None` when it is not a
    /// compile-time constant.
    pub(crate) fn fold_const(&self, e: &TypedExpr) -> Option<ConstVal> {
        self.fold_const_in(e, &mut FoldTemps::new())
    }

    /// The value of `e`; on `None`, `temps.refused` names the innermost
    /// construct of `e` without a value.
    pub(crate) fn fold_const_in(&self, e: &TypedExpr, temps: &mut FoldTemps) -> Option<ConstVal> {
        let outer = temps.refused.take();
        let v = self.fold_node(e, temps);
        if v.is_some() {
            temps.refused = outer;
        } else if temps.refused.is_none() {
            temps.refused = Some(e.kind.description());
        }
        v
    }

    fn fold_node(&self, e: &TypedExpr, temps: &mut FoldTemps) -> Option<ConstVal> {
        let value = match &e.kind {
            TypedExprKind::Const(cv) => cv.clone(),
            TypedExprKind::FnRef(id) => ConstVal::Fn(id.0),
            TypedExprKind::Bitcast(source) => {
                // Use the same target representation as a checked initializer.
                // Never truncate a failed size check or fold a relocation.
                let size = self.types.size_of(e.ty);
                if size == 0 || size != self.types.size_of(source.ty) {
                    return None;
                }
                let bytes = self.fold_const_bytes(source, temps)?;
                self.decode_const_elem(&bytes, 0, e.ty)?
            }
            TypedExprKind::StringLit(b) | TypedExprKind::CStringLit(b) => {
                ConstVal::String(b.clone())
            }
            TypedExprKind::BytesLit(b) => ConstVal::Bytes(b.clone()),
            TypedExprKind::Field {
                base,
                bitfield: Some(bf),
                ..
            } if !matches!(base.kind, TypedExprKind::Cast { .. }) => {
                // An integer recast has a backing value but no constant
                // field initializer. Its fields are read at run time.
                if self.int_recast(base) {
                    return None;
                }
                let value = self.fold_const_in(base, temps)?;
                self.read_bitfield(&value, e.ty, bf.bit_lo, bf.bit_width)?
            }
            TypedExprKind::Global(_)
            | TypedExprKind::Field { .. }
            | TypedExprKind::Index { .. }
            | TypedExprKind::Deref(_) => {
                let (obj, off, picks) = self.fold_place(e, temps)?;
                self.read_const(&obj, off, e.ty, &picks, temps)?
            }
            TypedExprKind::AddrOf(p) => {
                let (gid, offset) = self.const_address(p, temps)?;
                ConstVal::GlobalAddr { gid, offset }
            }
            TypedExprKind::SliceLen(x) => self.fold_slice_len(x, temps)?,
            TypedExprKind::SliceMake { ptr, len } => {
                let Num::Int(n) = num_of(&self.fold_const_in(len, temps)?)? else {
                    return None;
                };
                let len = u64::try_from(n.to_i128()?).ok()?;
                match self.fold_const_in(ptr, temps) {
                    Some(ConstVal::Null) if len == 0 => ConstVal::List(Vec::new()),
                    Some(ConstVal::Null) => ConstVal::GlobalSlice { gid: u32::MAX, len },
                    Some(ConstVal::GlobalAddr { gid, offset })
                        if matches!(ptr.kind, TypedExprKind::Binary { .. })
                            && self.globals.get(gid as usize).is_some_and(|g| {
                                g.is_const && self.types.array_info(g.ty).is_some()
                            }) =>
                    {
                        // A slice of a constant array has its own backing storage.
                        let elem = self.types.slice_elem(e.ty)?;
                        let stride = self.types.size_of(elem).max(1);
                        let start = u64::try_from(offset).ok()?;
                        let end = start.checked_add(len.checked_mul(stride)?)?;
                        if end > self.types.size_of(self.globals[gid as usize].ty) {
                            return None;
                        }
                        let object = self.const_global(gid)?;
                        ConstVal::List(
                            (0..len)
                                .map(|i| {
                                    self.read_const(&object, start + i * stride, elem, &[], temps)
                                })
                                .collect::<Option<_>>()?,
                        )
                    }
                    Some(ConstVal::GlobalAddr { gid, offset: 0 }) => {
                        ConstVal::GlobalSlice { gid, len }
                    }
                    _ => {
                        // An array converted to a slice lives in a temporary.
                        // Keep its elements without taking a run-time address.
                        let addr = match &ptr.kind {
                            TypedExprKind::Cast { expr, .. } => expr,
                            _ => ptr,
                        };
                        let TypedExprKind::AddrOf(arr) = &addr.kind else {
                            return None;
                        };
                        let (elem, n) = self.types.array_info(arr.ty)?;
                        if n != len || self.types.slice_elem(e.ty) != Some(elem) {
                            return None;
                        }
                        let value = self.fold_const_in(arr, temps)?;
                        match value {
                            ConstVal::List(_) => value,
                            ConstVal::Bytes(bytes) => ConstVal::List(
                                (0..len as usize)
                                    .map(|i| self.decode_const_elem(&bytes, i, elem))
                                    .collect::<Option<_>>()?,
                            ),
                            _ => return None,
                        }
                    }
                }
            }
            TypedExprKind::ArrayLit(items) => {
                let mut vals: Vec<ConstVal> = (items.iter())
                    .map(|x| self.fold_const_in(x, temps))
                    .collect::<Option<_>>()?;
                if let Some((elem, len)) = self.types.array_info(e.ty) {
                    vals.resize(len as usize, self.zero_value(elem));
                }
                ConstVal::List(vals)
            }
            TypedExprKind::StructLit { .. } if self.elem_of(e.ty).is_some() => {
                self.read_const(&Obj::Expr(e), 0, e.ty, &[], temps)?
            }
            TypedExprKind::StructLit { .. } => ConstVal::Bytes(self.fold_const_bytes(e, temps)?),
            TypedExprKind::VectorSplat(x) => {
                let (_, len) = self.types.vector_info(e.ty)?;
                ConstVal::List(vec![self.fold_const_in(x, temps)?; len as usize])
            }
            TypedExprKind::EnumAssoc {
                enum_ty,
                expr,
                assoc_idx,
            } => {
                let Num::Int(ord) = num_of(&self.fold_const_in(expr, temps)?)? else {
                    return None;
                };
                let TypeKind::Enum(layout) = &self.types.get(*enum_ty).kind else {
                    return None;
                };
                let variant = layout.variants.get(usize::try_from(ord.to_i128()?).ok()?)?;
                variant.assoc_values.get(*assoc_idx)?.clone()
            }
            TypedExprKind::Local(lid) => match temps.locals.get(lid) {
                Some(cv) => cv.clone(),
                None => self.local_const_vals.get(lid)?.clone(),
            },
            TypedExprKind::Cast { expr, to, .. } => {
                // c3c folds any constant bitstruct to a bool, and only an
                // integer recast to an integer.
                let to_int =
                    !self.is_bitstruct(*to) && !matches!(self.scalar(*to), Some(Scalar::Bool));
                if self.is_bitstruct(expr.ty) && to_int && !self.int_recast(expr) {
                    return None;
                }
                let cv = self.fold_const_in(expr, temps)?;
                self.cast_const(cv, expr.ty, *to)?
            }
            TypedExprKind::Builtin { kind, args } => {
                self.fold_scalar_builtin(*kind, args, e.ty, temps)?
            }
            TypedExprKind::Unary { op, expr } => {
                let n = num_of(&self.fold_const_in(expr, temps)?)?;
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
                let l = self.fold_const_in(lhs, temps)?;
                let r = self.fold_const_in(rhs, temps)?;
                self.fold_binary(*op, l, r, e.ty)?
            }
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let c = num_of(&self.fold_const_in(cond, temps)?)?;
                let pick = if truthy(&c) { then_expr } else { else_expr };
                self.fold_const_in(pick, temps)?
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                if self.fold_stmts(stmts, temps)?.is_some() {
                    return None;
                }
                if e.ty == TypeId::CT_UNTYPED_LIST && value.is_none() {
                    temps.returned_list.take()?
                } else {
                    self.fold_const_in(value.as_deref()?, temps)?
                }
            }
            _ => return None,
        };
        Some(self.lanes_of(self.fit_to(value, e.ty), e.ty))
    }

    /// The length of a slice can be constant even when its data pointer is
    /// not. Fold the checked bounds without reading through that pointer.
    fn fold_slice_len(&self, slice: &TypedExpr, temps: &mut FoldTemps) -> Option<ConstVal> {
        match &slice.kind {
            TypedExprKind::SliceMake { len, .. } => return self.fold_const_in(len, temps),
            TypedExprKind::BlockExpr {
                stmts,
                value: Some(value),
            } => {
                // The temporaries for a dynamic base or start in a[i:n]
                // contribute only to the pointer when n folds in isolation.
                if let TypedExprKind::SliceMake { len, .. } = &value.kind
                    && stmts
                        .iter()
                        .all(|s| matches!(s.kind, TypedStmtKind::VarInit { .. }))
                    && let Some(n) = self.fold_const(len)
                {
                    return Some(n);
                }
                if self.fold_stmts(stmts, temps)?.is_some() {
                    return None;
                }
                return self.fold_slice_len(value, temps);
            }
            _ => {}
        }
        let len = match self.fold_const_in(slice, temps)? {
            ConstVal::String(b) => b.len() as u64,
            ConstVal::Bytes(b) => {
                let elem = self.types.slice_elem(slice.ty)?;
                b.len() as u64 / self.types.size_of(elem).max(1)
            }
            ConstVal::List(items) => items.len() as u64,
            ConstVal::GlobalSlice { len, .. } => len,
            _ => return None,
        };
        Some(ConstVal::Uint(u128::from(len)))
    }

    /// Fold only the pure numeric builtins. The result is fitted to
    /// its declared type by the same path as other arithmetic nodes.
    fn fold_scalar_builtin(
        &self,
        kind: C3Builtin,
        args: &[TypedExpr],
        ty: TypeId,
        temps: &mut FoldTemps,
    ) -> Option<ConstVal> {
        use crate::badc_codegen::softfloat::{F128, Format};
        use crate::math;
        use C3Builtin as B;
        use ConstVal::{Float, Int, Uint};
        let mut arg = |e: &TypedExpr| self.fold_const_in(e, temps);
        match (kind, args) {
            (B::Abs, [x]) => Some(match arg(x)? {
                Int(n) => Int(n.wrapping_abs()),
                Uint(n) => Uint(n),
                Float(f) => Float(math::fabs(f)),
                _ => return None,
            }),
            (B::Min | B::Max, [x, y]) => {
                let min = kind == B::Min;
                Some(match (arg(x)?, arg(y)?) {
                    (Int(x), Int(y)) => Int(if min { x.min(y) } else { x.max(y) }),
                    (Uint(x), Uint(y)) => Uint(if min { x.min(y) } else { x.max(y) }),
                    (Float(x), Float(y)) => Float(if min { x.min(y) } else { x.max(y) }),
                    _ => return None,
                })
            }
            (B::Ceil | B::Floor | B::Round | B::Trunc, [x]) => {
                let Float(f) = arg(x)? else {
                    return None;
                };
                Some(Float(match kind {
                    B::Ceil => math::ceil(f),
                    B::Floor => math::floor(f),
                    B::Round => math::round(f),
                    _ => math::trunc(f),
                }))
            }
            (B::Copysign, [x, y]) => {
                let (Float(x), Float(y)) = (arg(x)?, arg(y)?) else {
                    return None;
                };
                Some(Float(math::copysign(x, y)))
            }
            (B::Fma, [x, y, z]) => {
                let (Float(x), Float(y), Float(z)) = (arg(x)?, arg(y)?, arg(z)?) else {
                    return None;
                };
                // Half formats use the same widened F32 operation as IRgen.
                let fmt = match self.types.float_kind(ty)? {
                    FloatKind::F64 => Format::F64,
                    _ => Format::F32,
                };
                let fused = F128::from_f64(x).mul_add(F128::from_f64(y), F128::from_f64(z), fmt);
                Some(Float(fused.to_f64()))
            }
            _ => None,
        }
    }

    pub(super) fn folded_void_block(&self, e: &TypedExpr) -> bool {
        e.ty == TypeId::VOID
            && matches!(&e.kind, TypedExprKind::BlockExpr { stmts, value: None }
                if matches!(self.fold_stmts(stmts, &mut FoldTemps::new()), Some(None)))
    }

    /// Runs the statements a macro body with `return` lowers to: local
    /// initializers, assignments to locals, the block its returns leave, and
    /// the breaks out of it; an `if` whose condition is constant false is
    /// skipped. Gives the label a break leaves to, or None at the end of
    /// `stmts`; fails on any other statement, any other `if` among them, as
    /// c3c does not run one in a constant.
    fn fold_stmts(&self, stmts: &[TypedStmt], temps: &mut FoldTemps) -> Option<Option<u32>> {
        for st in stmts {
            let exit = match &st.kind {
                TypedStmtKind::VarInit { local, init, .. } => {
                    // Ordinary macro arguments and declared locals require
                    // a run-time binding, even when the initializer is a literal.
                    if self
                        .cur_locals
                        .get(local.0 as usize)
                        .is_some_and(|l| l.is_runtime_binding)
                    {
                        temps.refused = Some("a run-time binding");
                        return None;
                    }
                    if let Some(ie) = init {
                        let v = self.fold_const_in(ie, temps)?;
                        temps.insert(*local, v);
                    }
                    None
                }
                // An untyped list has no run-time result local. Its
                // return leaves the list itself before the exit jump.
                TypedStmtKind::Expr(e) if e.ty == TypeId::CT_UNTYPED_LIST => {
                    temps.returned_list = Some(self.fold_const_in(e, temps)?);
                    None
                }
                TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign { lhs, rhs },
                    ..
                }) => {
                    let TypedExprKind::Local(lid) = lhs.kind else {
                        temps.refused = Some("an assignment to a run-time variable");
                        return None;
                    };
                    let v = self.fold_const_in(rhs, temps)?;
                    temps.insert(lid, v);
                    None
                }
                TypedStmtKind::If {
                    label_id: Some(label),
                    cond:
                        TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Bool(true)),
                            ..
                        },
                    then_br,
                    else_br: None,
                } if self.macro_exit_labels.contains(label) => {
                    let exit = self.fold_stmts(core::slice::from_ref(then_br), temps)?;
                    exit.filter(|l| l != label)
                }
                // A check whose condition is constant false, such as a shift guard.
                TypedStmtKind::If {
                    label_id: None,
                    cond,
                    else_br: None,
                    then_br,
                } if (matches!(then_br.kind, TypedStmtKind::Trap)
                    || matches!(&then_br.kind, TypedStmtKind::Block(body)
                        if body.last().is_some_and(|st| matches!(st.kind, TypedStmtKind::Trap))))
                    && self.fold_const_in(cond, temps)? == ConstVal::Bool(false) =>
                {
                    None
                }
                TypedStmtKind::Block(body) | TypedStmtKind::FlatBlock(body) => {
                    self.fold_stmts(body, temps)?
                }
                TypedStmtKind::Break(label) => Some(*label),
                TypedStmtKind::Assert { cond, .. }
                    if self.fold_const_in(cond, temps)? == ConstVal::Bool(true) =>
                {
                    None
                }
                TypedStmtKind::Nop => None,
                other => {
                    temps.refused = Some(stmt_construct(other));
                    return None;
                }
            };
            if exit.is_some() {
                return Some(exit);
            }
        }
        Some(None)
    }

    /// A run-time read of member `e` of a constant object, from its bytes.
    pub(crate) fn read_const_bytes(&self, e: &TypedExpr) -> Option<ConstVal> {
        let (mut cur, mut off) = (e, 0u64);
        while let TypedExprKind::Field {
            base,
            offset,
            bitfield: None,
            ..
        } = &cur.kind
        {
            off = off.checked_add(*offset)?;
            cur = base;
        }
        let TypedExprKind::Global(g) = cur.kind else {
            return None;
        };
        let init = self.globals[g.0 as usize].const_init.as_ref()?;
        let bytes = self.fold_const_bytes(init, &mut FoldTemps::new())?;
        let at = usize::try_from(off).ok()?;
        let end = at.checked_add(self.types.size_of(e.ty) as usize)?;
        self.decode_const_elem(bytes.get(at..end)?, 0, e.ty)
    }

    /// `cv` of an array or vector type as a list of its elements.
    pub(crate) fn lanes_of(&self, cv: ConstVal, ty: TypeId) -> ConstVal {
        let (ConstVal::Bytes(b), Some((elem, len))) = (
            &cv,
            (self.types.array_info(ty)).or_else(|| self.types.vector_info(ty)),
        ) else {
            return cv;
        };
        let lanes = (0..len as usize).map(|i| self.decode_const_elem(b, i, elem));
        match lanes.collect::<Option<Vec<_>>>() {
            Some(items) => {
                ConstVal::List(items.into_iter().map(|x| self.lanes_of(x, elem)).collect())
            }
            None => cv,
        }
    }

    fn is_union(&self, ty: TypeId) -> bool {
        let repr = self.types.underlying_repr(ty);
        matches!(&self.types.get(repr).kind, TypeKind::Struct(l) if l.is_union)
    }

    /// A direct member read from a constant compound literal must select
    /// the last initialized member of each union along the path. An unset
    /// union is zero, and a named object can still be read at run time.
    pub(super) fn inactive_literal_member(&self, obj: &TypedExpr, name: &str) -> bool {
        let TypedExprKind::StructLit { fields } = &obj.kind else {
            return false;
        };
        if fields.iter().all(|f| f.unions.is_empty()) {
            return false;
        }
        let mut read = Vec::new();
        self.union_picks(obj.ty, name, 0, false, &mut read);
        let inactive = read.iter().enumerate().any(|(i, pick)| {
            fields
                .iter()
                .rev()
                .filter(|f| f.unions.starts_with(&read[..i]))
                .filter_map(|f| f.unions.get(i))
                .find(|w| w.offset == pick.offset)
                .is_some_and(|w| w.member != pick.member)
        });
        inactive && self.constant_literal(obj)
    }

    fn constant_literal(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::StructLit { fields } => {
                fields.iter().all(|f| self.constant_literal(&f.value))
            }
            TypedExprKind::ArrayLit(items) => items.iter().all(|e| self.constant_literal(e)),
            TypedExprKind::FnRef(_) | TypedExprKind::CStringLit(_) => true,
            TypedExprKind::AddrOf(_) => self.is_runtime_const_typed_expr(expr, None),
            _ => self.fold_const(expr).is_some(),
        }
    }

    /// Appends the unions the member `name` of `owner` lies in, in path
    /// order at offsets from `base`; false when `owner` has no such member.
    /// A read takes no member of a union when it reaches into an anonymous
    /// member of it, as c3c reads a union constant only through the direct
    /// member it was initialized through; an initializer takes the direct
    /// member holding the one it sets.
    pub(crate) fn union_picks(
        &self,
        owner: TypeId,
        name: &str,
        base: u64,
        write: bool,
        out: &mut Vec<UnionPick>,
    ) -> bool {
        let ty = self.types.unwrap_distinct(owner);
        let TypeKind::Struct(l) = &self.types.get(ty).kind else {
            return false;
        };
        let Some(direct) = self.struct_direct_members.get(&ty) else {
            return false;
        };
        let is_inline = |m: &str| l.fields.iter().any(|f| f.is_inline && f.name == m);
        for pass in 0..2 {
            for (i, m) in direct.iter().enumerate() {
                let named = pass == 0 && !m.is_anonymous && m.name == name;
                let inner = if pass == 0 {
                    m.is_anonymous
                } else {
                    is_inline(&m.name)
                };
                if !named && !inner {
                    continue;
                }
                let mark = out.len();
                if l.is_union {
                    let taken = named || write || !m.is_anonymous;
                    let member = taken.then(|| u32::try_from(i).ok()).flatten();
                    out.push(UnionPick {
                        offset: base,
                        member,
                    });
                }
                if named || self.union_picks(m.ty, name, base + m.offset, write, out) {
                    return true;
                }
                out.truncate(mark);
            }
        }
        false
    }

    /// Whether `a` and `b` hold the same bytes the same way: one
    /// representation, or arrays or vectors of one length whose elements do.
    fn same_repr(&self, a: TypeId, b: TypeId) -> bool {
        let (a, b) = (self.types.underlying_repr(a), self.types.underlying_repr(b));
        let t = &self.types;
        a == b
            || match (
                t.array_info(a).zip(t.array_info(b)),
                t.vector_info(a).zip(t.vector_info(b)),
            ) {
                (Some(((x, n), (y, m))), _) | (_, Some(((x, n), (y, m)))) => {
                    n == m && self.same_repr(x, y)
                }
                _ => false,
            }
    }

    /// The element type of an array, vector or slice type.
    pub(super) fn elem_of(&self, ty: TypeId) -> Option<TypeId> {
        let ty = self.types.underlying_repr(ty);
        (self
            .types
            .array_info(ty)
            .or_else(|| self.types.vector_info(ty)))
        .map(|(elem, _)| elem)
        .or_else(|| self.types.slice_elem(ty))
    }

    /// The elements of a constant byte string or global slice of element
    /// type `elem`.
    pub(super) fn const_elems(&self, cv: &ConstVal, elem: TypeId) -> Option<Vec<ConstVal>> {
        let esz = self.types.size_of(elem).max(1);
        match cv {
            ConstVal::Bytes(b) | ConstVal::String(b) => (0..b.len() / esz as usize)
                .map(|i| self.decode_const_elem(b, i, elem))
                .collect(),
            ConstVal::GlobalSlice { gid, len } => {
                let obj = self.const_global(*gid)?;
                (0..*len)
                    .map(|i| self.read_const(&obj, i * esz, elem, &[], &mut FoldTemps::new()))
                    .collect()
            }
            _ => None,
        }
    }

    fn cast_const(&self, cv: ConstVal, from: TypeId, to: TypeId) -> Option<ConstVal> {
        if let (Some(s), Some(n)) = (self.scalar(to), num_of(&cv)) {
            return Some(fit(n, s));
        }
        if let (Some(s), Some(n @ Num::Int(_))) = (self.address_scalar(to), num_of(&cv)) {
            return Some(fit(n, s));
        }
        if self.same_repr(from, to) {
            return Some(cv);
        }
        let to_bool = matches!(self.scalar(to), Some(Scalar::Bool));
        Some(match cv {
            ConstVal::Null | ConstVal::GlobalAddr { .. } if self.types.is_ptr(to) => cv,
            ConstVal::Typeid(id) if self.types.is_ptr(to) => ConstVal::Uint(u128::from(id)),
            ConstVal::Null if to_bool => ConstVal::Bool(false),
            ConstVal::GlobalAddr { .. } if to_bool => ConstVal::Bool(true),
            ConstVal::String(b) if to_bool => {
                ConstVal::Bool(self.types.is_ptr(from) || !b.is_empty())
            }
            ConstVal::Bytes(b) if to_bool => ConstVal::Bool(b.iter().any(|&x| x != 0)),
            ConstVal::List(items) if to_bool => ConstVal::Bool(!items.is_empty()),
            ConstVal::GlobalSlice { len, .. } if to_bool => ConstVal::Bool(len != 0),
            ConstVal::GlobalSlice { gid: u32::MAX, .. } if self.types.is_slice(to) => cv,
            ConstVal::Bytes(_) | ConstVal::String(_) | ConstVal::GlobalSlice { .. }
                if self.types.vector_info(to).is_some() =>
            {
                let list = ConstVal::List(self.const_elems(&cv, self.elem_of(from)?)?);
                return self.cast_const(list, from, to);
            }
            ConstVal::List(items)
                if self.types.vector_info(to).is_some() || self.types.array_info(to).is_some() =>
            {
                let (src, elem) = (self.elem_of(from)?, self.elem_of(to)?);
                // A true bool lane is all ones in an integer lane (c3c).
                let mask = self.types.is_bool(self.types.underlying_repr(src))
                    && matches!(self.scalar(elem), Some(Scalar::Int { .. }));
                let lanes = items.into_iter().map(|x| match x {
                    ConstVal::Bool(b) if mask => {
                        let n = BigInt::from_i128(-i128::from(b));
                        Some(fit(Num::Int(n), self.scalar(elem)?))
                    }
                    x => self.cast_const(x, src, elem),
                });
                ConstVal::List(lanes.collect::<Option<_>>()?)
            }
            ConstVal::List(_) | ConstVal::String(_) if self.types.is_slice(to) => cv,
            _ => return None,
        })
    }

    /// The zero of `ty` as a checked constant: a number of its signedness,
    /// false, null for a pointer, or null for an aggregate, which stores as
    /// zero bytes.
    pub(crate) fn zero_const(&self, ty: TypeId) -> ConstVal {
        match self.types.get(self.types.underlying_repr(ty)).kind {
            TypeKind::Int { signed: false, .. } => ConstVal::Uint(0),
            TypeKind::Int { .. } => ConstVal::Int(0),
            TypeKind::Bool => ConstVal::Bool(false),
            TypeKind::Float { .. } => ConstVal::Float(0.0),
            TypeKind::Fault => ConstVal::Fault(0),
            _ if self.types.is_aggregate(ty) => ConstVal::Null,
            TypeKind::Ptr(_) | TypeKind::FnPtr { .. } => ConstVal::Null,
            _ => ConstVal::Int(0),
        }
    }

    /// The zero value of `ty`: a scalar, a null pointer, a list of zero
    /// elements, or zero bytes.
    fn zero_value(&self, ty: TypeId) -> ConstVal {
        if self.types.is_ptr(ty) {
            return ConstVal::Null;
        }
        if let Some(s) = self.scalar(ty) {
            return fit(Num::Int(BigInt::from_i128(0)), s);
        }
        match (self.types.array_info(ty)).or_else(|| self.types.vector_info(ty)) {
            Some((elem, len)) => ConstVal::List(vec![self.zero_value(elem); len as usize]),
            None => ConstVal::Bytes(vec![0; self.types.size_of(ty) as usize]),
        }
    }

    /// The initializer of the constant global `g`.
    fn const_global(&self, g: u32) -> Option<Obj<'_>> {
        let info = self.globals.get(g as usize)?;
        if !info.is_const {
            return None;
        }
        if let Some(init) = &info.const_init {
            return Some(Obj::Expr(init));
        }
        let val = match self.global_inits.get(g as usize)?.as_ref()? {
            GlobalInit::Bytes(b) => ConstVal::Bytes(b.clone()),
            GlobalInit::Zero => ConstVal::Bytes(vec![0; self.types.size_of(info.ty) as usize]),
            GlobalInit::StringSlice(b) => ConstVal::String(b.clone()),
            GlobalInit::RuntimeExpr { expr, .. } => return Some(Obj::Expr(expr)),
            _ => return None,
        };
        Some(Obj::Val(val, info.ty))
    }

    /// The constant object `e` designates, the byte offset into it, and
    /// the unions the path to it takes: a constant global, a folded local,
    /// or a member or element of one.
    fn fold_place<'a>(
        &'a self,
        e: &'a TypedExpr,
        temps: &mut FoldTemps,
    ) -> Option<(Obj<'a>, u64, Vec<UnionPick>)> {
        match &e.kind {
            TypedExprKind::Global(g) => Some((self.const_global(g.0)?, 0, Vec::new())),
            TypedExprKind::Field {
                base,
                offset,
                bitfield,
                member,
            } => {
                let (obj, off, mut picks) = self.fold_place(base, temps)?;
                let name = match &self.types.get(self.types.unwrap_distinct(base.ty)).kind {
                    TypeKind::Struct(l) => member.and_then(|m| l.fields.get(m as usize)),
                    _ => None,
                }
                .map(|f| f.name.as_str());
                let known = match name {
                    Some(n) => self.union_picks(base.ty, n, off, false, &mut picks),
                    None => !self.is_union(base.ty),
                };
                if bitfield.is_some() || !known {
                    return None;
                }
                Some((obj, off.checked_add(*offset)?, picks))
            }
            TypedExprKind::Index {
                base,
                index,
                elem_size,
                bound,
            } => {
                let i = match num_of(&self.fold_const_in(index, temps)?)? {
                    Num::Int(v) => u64::try_from(v.to_i128()?).ok()?,
                    _ => return None,
                };
                if bound.is_some_and(|b| i >= b) {
                    return None;
                }
                let step = i.checked_mul(*elem_size)?;
                let (obj, off, picks) = match &base.kind {
                    TypedExprKind::AddrOf(p) => self.fold_place(p, temps)?,
                    TypedExprKind::SlicePtr(slice) => {
                        let cv = self.fold_const_in(slice, temps)?;
                        let obj = match cv {
                            ConstVal::GlobalSlice { gid, len } if i < len => {
                                self.const_global(gid)?
                            }
                            ConstVal::List(ref items) if i < items.len() as u64 => {
                                Obj::Val(cv, slice.ty)
                            }
                            ConstVal::String(ref b) | ConstVal::Bytes(ref b)
                                if step < b.len() as u64 =>
                            {
                                Obj::Val(cv, slice.ty)
                            }
                            _ => return None,
                        };
                        (obj, 0, Vec::new())
                    }
                    _ => {
                        let cv = self.fold_const_in(base, temps)?;
                        (Obj::Val(cv, base.ty), 0, Vec::new())
                    }
                };
                Some((obj, off.checked_add(step)?, picks))
            }
            TypedExprKind::Deref(p) => self.pointee_place(p, temps),
            TypedExprKind::Local(_) => {
                let cv = self.fold_const_in(e, temps)?;
                Some((Obj::Val(cv, e.ty), 0, Vec::new()))
            }
            _ => Some((Obj::Expr(e), 0, Vec::new())),
        }
    }

    /// The constant object a constant pointer `p` points into, and the
    /// offset: a place whose address is taken, a C string literal, or a
    /// constant global's address.
    fn pointee_place<'a>(
        &'a self,
        p: &'a TypedExpr,
        temps: &mut FoldTemps,
    ) -> Option<(Obj<'a>, u64, Vec<UnionPick>)> {
        match &p.kind {
            TypedExprKind::AddrOf(x) => self.fold_place(x, temps),
            TypedExprKind::Cast { expr, .. } if self.types.is_ptr(expr.ty) => {
                self.pointee_place(expr, temps)
            }
            TypedExprKind::CStringLit(b) => {
                let mut z = b.clone();
                z.push(0);
                Some((Obj::Val(ConstVal::Bytes(z), p.ty), 0, Vec::new()))
            }
            TypedExprKind::Global(g) => match self.const_global(g.0)? {
                Obj::Expr(init) => self.pointee_place(init, temps),
                Obj::Val(..) => None,
            },
            _ => match self.fold_const_in(p, temps)? {
                ConstVal::GlobalAddr { gid, offset } => Some((
                    self.const_global(gid)?,
                    u64::try_from(offset).ok()?,
                    Vec::new(),
                )),
                _ => None,
            },
        }
    }

    /// The constant global and byte offset of the place `e` designates:
    /// a member, or an element at a constant index in bounds, past the
    /// safe-mode checks a constant index passes.
    pub(crate) fn const_place(&self, e: &TypedExpr) -> Option<(u32, u64)> {
        self.const_place_in(e, &mut FoldTemps::new())
    }

    fn const_place_in(&self, e: &TypedExpr, temps: &mut FoldTemps) -> Option<(u32, u64)> {
        match &e.kind {
            TypedExprKind::Global(g) => self.globals[g.0 as usize].is_const.then_some((g.0, 0)),
            TypedExprKind::Field {
                base,
                offset,
                bitfield: None,
                ..
            } => {
                let (g, at) = self.const_place_in(base, temps)?;
                Some((g, at.checked_add(*offset)?))
            }
            TypedExprKind::Index {
                base,
                index,
                elem_size,
                ..
            } => {
                let i = match num_of(&self.fold_const_in(index, temps)?)? {
                    Num::Int(v) => u64::try_from(v.to_i128()?).ok()?,
                    _ => return None,
                };
                let (g, at, len) = match &base.kind {
                    TypedExprKind::AddrOf(a) => {
                        let (_, len) = (self.types.array_info(a.ty))
                            .or_else(|| self.types.vector_info(a.ty))?;
                        let (g, at) = self.const_place_in(a, temps)?;
                        (g, at, len)
                    }
                    TypedExprKind::SlicePtr(s) => match self.fold_const_in(s, temps)? {
                        ConstVal::GlobalSlice { gid, len } if gid != u32::MAX => (gid, 0, len),
                        _ => return None,
                    },
                    _ => return None,
                };
                (i < len).then_some((g, at.checked_add(i.checked_mul(*elem_size)?)?))
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                if self.fold_stmts(stmts, temps)?.is_some() {
                    return None;
                }
                self.const_place_in(value.as_deref()?, temps)
            }
            _ => None,
        }
    }

    /// The value of type `ty` at byte offset `off` of the constant object
    /// `obj`, reached through the unions `picks`; `None` when that is not a
    /// constant, as a union member other than the one initialized is not.
    fn read_const(
        &self,
        obj: &Obj,
        off: u64,
        ty: TypeId,
        picks: &[UnionPick],
        temps: &mut FoldTemps,
    ) -> Option<ConstVal> {
        let oty = match obj {
            Obj::Expr(x) => x.ty,
            Obj::Val(_, t) => *t,
        };
        if let Obj::Expr(x) = obj
            && matches!(
                x.kind,
                TypedExprKind::Global(_)
                    | TypedExprKind::Field { .. }
                    | TypedExprKind::Index { .. }
                    | TypedExprKind::Deref(_)
                    | TypedExprKind::Local(_)
            )
        {
            let (inner, at, mut path) = self.fold_place(x, temps)?;
            path.extend(picks.iter().map(|p| UnionPick {
                offset: p.offset + at,
                ..*p
            }));
            return self.read_const(&inner, at + off, ty, &path, temps);
        }
        // An object held by a constant global of its own.
        if let Obj::Expr(TypedExpr {
            kind:
                TypedExprKind::Const(ConstVal::GlobalValue {
                    gid: g, offset: at, ..
                }),
            ..
        })
        | Obj::Val(
            ConstVal::GlobalValue {
                gid: g, offset: at, ..
            },
            _,
        ) = obj
            && (off, picks.is_empty(), self.same_repr(oty, ty)) != (0, true, true)
        {
            let off = off.checked_add(*at)?;
            return self.read_const(&self.const_global(*g)?, off, ty, picks, temps);
        }
        if off == 0 && picks.is_empty() && self.same_repr(oty, ty) {
            match obj {
                Obj::Val(cv, _) => return Some(cv.clone()),
                Obj::Expr(x) => match &x.kind {
                    TypedExprKind::StructLit { .. } if self.elem_of(x.ty).is_some() => {}
                    TypedExprKind::StructLit { .. } => {
                        return self.fold_const_bytes(x, temps).map(ConstVal::Bytes);
                    }
                    // A cast out of a bitstruct can share the storage
                    // layout yet still be a run-time operation. Check it
                    // with the same rule used at the cast itself.
                    TypedExprKind::Cast { expr, to, .. }
                        if !self.is_bitstruct(expr.ty) && self.same_repr(expr.ty, *to) => {}
                    _ => return self.fold_const_in(x, temps),
                },
            }
        }
        if let Some((elem, len)) =
            (self.types.array_info(ty)).or_else(|| self.types.vector_info(ty))
        {
            let esz = self.types.size_of(elem);
            return (0..len)
                .map(|i| self.read_const(obj, off + i * esz, elem, picks, temps))
                .collect::<Option<_>>()
                .map(ConstVal::List);
        }
        let size = self.types.size_of(ty);
        let x = match obj {
            Obj::Expr(x) => x,
            Obj::Val(..) if !picks.is_empty() => return None,
            Obj::Val(ConstVal::Bytes(b) | ConstVal::String(b), _) => {
                let mut chunk = vec![0u8; size as usize];
                for (i, c) in chunk.iter_mut().enumerate() {
                    *c = b.get(usize::try_from(off).ok()? + i).copied().unwrap_or(0);
                }
                return self.decode_const_elem(&chunk, 0, ty);
            }
            Obj::Val(ConstVal::List(items), _) => {
                let elem = self.elem_of(oty)?;
                let esz = self.types.size_of(elem).max(1);
                let item = items.get(usize::try_from(off / esz).ok()?)?;
                let obj = Obj::Val(item.clone(), elem);
                return self.read_const(&obj, off % esz, ty, picks, temps);
            }
            Obj::Val(..) => return None,
        };
        let shift = |by: u64, from: usize| -> Option<Vec<UnionPick>> {
            (picks.get(from..)?.iter())
                .map(|p| {
                    Some(UnionPick {
                        offset: p.offset.checked_sub(by)?,
                        ..*p
                    })
                })
                .collect()
        };
        match &x.kind {
            TypedExprKind::StructLit { fields } => {
                let covering = fields.iter().rev().find(|fi| {
                    let fsz = self.types.size_of(fi.value.ty);
                    off < fi.offset + fsz && fi.offset < off + size
                });
                let Some(fi) = covering else {
                    return Some(self.zero_value(ty));
                };
                let (n, fsz) = (fi.unions.len(), self.types.size_of(fi.value.ty));
                let contained = off >= fi.offset && off + size <= fi.offset + fsz;
                let same_member = picks.get(..n) == Some(&fi.unions[..]);
                if fi.bitfield.is_some() || !contained || !same_member {
                    return None;
                }
                if self.is_union(x.ty) && n == 0 {
                    return None;
                }
                let obj = Obj::Expr(&fi.value);
                self.read_const(&obj, off - fi.offset, ty, &shift(fi.offset, n)?, temps)
            }
            TypedExprKind::ArrayLit(items) => {
                let elem = self.elem_of(x.ty)?;
                let esz = self.types.size_of(elem).max(1);
                let at = off / esz * esz;
                match items.get(usize::try_from(off / esz).ok()?) {
                    Some(item) => {
                        self.read_const(&Obj::Expr(item), off - at, ty, &shift(at, 0)?, temps)
                    }
                    None => Some(self.zero_value(ty)),
                }
            }
            TypedExprKind::VectorSplat(v) => {
                let esz = self.types.size_of(v.ty).max(1);
                let at = off / esz * esz;
                self.read_const(&Obj::Expr(v), off - at, ty, &shift(at, 0)?, temps)
            }
            TypedExprKind::Cast { expr, to, .. } if self.same_repr(expr.ty, *to) => {
                self.read_const(&Obj::Expr(expr), off, ty, picks, temps)
            }
            TypedExprKind::StringLit(b) | TypedExprKind::BytesLit(b) if picks.is_empty() => {
                let obj = Obj::Val(ConstVal::Bytes(b.clone()), x.ty);
                self.read_const(&obj, off, ty, picks, temps)
            }
            _ if picks.is_empty() => {
                let v = self.fold_const_in(x, temps)?;
                self.read_const(&Obj::Val(v, x.ty), off, ty, picks, temps)
            }
            _ => None,
        }
    }

    /// The global and byte offset of the constant place `p`.
    fn const_address(&self, p: &TypedExpr, temps: &mut FoldTemps) -> Option<(u32, i64)> {
        match &p.kind {
            TypedExprKind::Global(g) => {
                let info = self.globals.get(g.0 as usize)?;
                (!info.is_tlocal).then_some((g.0, 0))
            }
            TypedExprKind::Field {
                base,
                offset,
                bitfield: None,
                member: _,
            } => {
                let (g, off) = self.const_address(base, temps)?;
                Some((g, off.checked_add(i64::try_from(*offset).ok()?)?))
            }
            TypedExprKind::Index {
                base,
                index,
                elem_size,
                ..
            } => {
                let TypedExprKind::AddrOf(q) = &base.kind else {
                    return None;
                };
                let Num::Int(i) = num_of(&self.fold_const_in(index, temps)?)? else {
                    return None;
                };
                let step = i64::try_from(i.to_i128()?)
                    .ok()?
                    .checked_mul(i64::try_from(*elem_size).ok()?)?;
                let (g, off) = self.const_address(q, temps)?;
                Some((g, off.checked_add(step)?))
            }
            _ => None,
        }
    }

    pub(super) fn fold_binary(
        &self,
        op: BinaryOp,
        l: ConstVal,
        r: ConstVal,
        ty: TypeId,
    ) -> Option<ConstVal> {
        let is_eq = matches!(op, BinaryOp::Eq | BinaryOp::Ne);
        if is_eq && let Some(equal) = self.eval_const_global_val_eq(&l, &r) {
            return Some(ConstVal::Bool(equal == (op == BinaryOp::Eq)));
        }
        // A pointer plus or minus a byte offset, as pointer arithmetic is checked.
        if matches!(l, ConstVal::Null)
            && matches!(r, ConstVal::Uint(0) | ConstVal::Int(0))
            && matches!(op, BinaryOp::Add | BinaryOp::Sub)
            && self.types.is_ptr(ty)
        {
            return Some(ConstVal::Null);
        }
        if let (ConstVal::GlobalAddr { gid, offset }, Some(Num::Int(n))) = (&l, num_of(&r))
            && matches!(op, BinaryOp::Add | BinaryOp::Sub)
            && self.types.is_ptr(ty)
        {
            let n = i64::try_from(n.to_i128()?).ok()?;
            let n = if op == BinaryOp::Sub {
                n.checked_neg()?
            } else {
                n
            };
            let offset = offset.checked_add(n)?;
            return Some(ConstVal::GlobalAddr { gid: *gid, offset });
        }
        let (ln, rn) = match (num_of(&l), num_of(&r)) {
            (Some(a), Some(b)) => (a, b),
            (None, None) => match (l, r) {
                // c3c folds an equality of vectors, and no vector arithmetic.
                (ConstVal::List(a), ConstVal::List(b)) if is_eq && a.len() == b.len() => {
                    return self.fold_lanes(op, a, b, ty);
                }
                (ConstVal::Bytes(a), ConstVal::Bytes(b)) if !is_eq && a.len() == b.len() => {
                    let f: fn(u8, u8) -> u8 = match op {
                        BinaryOp::BitAnd => |x, y| x & y,
                        BinaryOp::BitOr => |x, y| x | y,
                        BinaryOp::BitXor => |x, y| x ^ y,
                        _ => return None,
                    };
                    return Some(ConstVal::Bytes(
                        a.iter().zip(&b).map(|(&x, &y)| f(x, y)).collect(),
                    ));
                }
                (l, r) if is_eq => return Some(ConstVal::Bool((l == r) == (op == BinaryOp::Eq))),
                _ => return None,
            },
            _ if is_eq => return Some(ConstVal::Bool((l == r) == (op == BinaryOp::Eq))),
            _ => return None,
        };
        let is_cmp = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        let out = self.scalar(ty).or_else(|| self.address_scalar(ty))?;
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

    /// Lane-wise `op` on two vectors; an equality of type `bool` compares
    /// all lanes.
    fn fold_lanes(
        &self,
        op: BinaryOp,
        a: Vec<ConstVal>,
        b: Vec<ConstVal>,
        ty: TypeId,
    ) -> Option<ConstVal> {
        let lane_ty = self.elem_of(ty);
        let lanes: Vec<ConstVal> = (a.into_iter().zip(b))
            .map(|(x, y)| self.fold_binary(op, x, y, lane_ty.unwrap_or(TypeId::BOOL)))
            .collect::<Option<_>>()?;
        if lane_ty.is_some() {
            return Some(ConstVal::List(lanes));
        }
        if !matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            return None;
        }
        let all_eq = lanes.iter().all(|v| *v == ConstVal::Bool(true));
        let any_ne = lanes.contains(&ConstVal::Bool(true));
        Some(ConstVal::Bool(if op == BinaryOp::Eq {
            all_eq
        } else {
            any_ne
        }))
    }

    /// The bytes of the checked constant `e` of a scalar, array, vector or
    /// struct type; `None` when a member is not a constant scalar.
    pub(crate) fn fold_const_bytes(&self, e: &TypedExpr, temps: &mut FoldTemps) -> Option<Vec<u8>> {
        // A bitstruct has an integer representation, but its literal is
        // composed of individual fields and must be packed below.
        if self.scalar(e.ty).is_some() && !matches!(e.kind, TypedExprKind::StructLit { .. }) {
            let cv = self.fold_const_in(e, temps)?;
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
                for crate::c3::hir::FieldInit {
                    offset: off,
                    bitfield: bf,
                    value: x,
                    ..
                } in fields
                {
                    let off = usize::try_from(*off).ok()?;
                    match bf {
                        Some(bf) => {
                            let raw = match num_of(&self.fold_const_in(x, temps)?)? {
                                Num::Int(v) => v.low_u128(),
                                Num::Bool(b) => u128::from(b),
                                Num::Float(_) => return None,
                            };
                            let bsz = self.types.size_of(bf.backing) as usize;
                            let is_arr = self.types.array_info(bf.backing).is_some();
                            super::eval::pack_const_bitfield(&mut buf, off, *bf, bsz, is_arr, raw);
                        }
                        None => put(&mut buf, off, &self.fold_const_bytes(x, temps)?)?,
                    }
                }
            }
            TypedExprKind::ArrayLit(items) => {
                let (elem, _) =
                    (self.types.array_info(e.ty)).or_else(|| self.types.vector_info(e.ty))?;
                let esz = self.types.size_of(elem) as usize;
                for (i, x) in items.iter().enumerate() {
                    put(&mut buf, i * esz, &self.fold_const_bytes(x, temps)?)?;
                }
            }
            TypedExprKind::VectorSplat(x) => {
                let (elem, len) = self.types.vector_info(e.ty)?;
                let lane = self.fold_const_bytes(x, temps)?;
                let esz = self.types.size_of(elem) as usize;
                for i in 0..len as usize {
                    put(&mut buf, i * esz, &lane)?;
                }
            }
            TypedExprKind::Cast { expr, to, .. } if self.same_repr(expr.ty, *to) => {
                return self.fold_const_bytes(expr, temps);
            }
            TypedExprKind::Const(ConstVal::Bytes(b)) if b.len() == size => buf.clone_from(b),
            _ => return None,
        }
        Some(buf)
    }

    /// Fold the checked initializer without checking its syntax again.
    /// Try the target byte image first for aggregates, and retain a typed
    /// constant for an expression that contains addresses or strings.
    pub(crate) fn fold_initializer(&self, init: &TypedExpr) -> Option<ConstVal> {
        let ty = init.ty;
        if self.types.is_aggregate(ty)
            && self.scalar(ty).is_none()
            && !self.types.is_slice(ty)
            && let Some(bytes) = self.fold_const_bytes(init, &mut FoldTemps::new())
        {
            return Some(ConstVal::Bytes(bytes));
        }
        self.fold_const(init).filter(|v| self.holds_form(v, ty))
    }

    /// Relocatable aggregates need their own object so member access can
    /// read the checked fields even when no byte image exists.
    pub(crate) fn fold_init_or_object(&mut self, init: TypedExpr) -> Option<ConstVal> {
        if let Some(value) = self.fold_initializer(&init) {
            return Some(value);
        }
        let ty = init.ty;
        if !self.types.is_aggregate(ty) || !self.is_runtime_const_typed_expr(&init, None) {
            return None;
        }
        let gid = self.alloc_const_object(ty, init);
        Some(ConstVal::GlobalValue { gid, offset: 0, ty })
    }

    /// Whether `v`, and each element or member of it, has a form a constant
    /// of its type stores; only a constant's object, or a place in one,
    /// holds the type id of an interface or `any`.
    pub(crate) fn holds_form(&self, v: &ConstVal, ty: TypeId) -> bool {
        let boxed = self.types.is_interface(ty) || self.types.underlying_repr(ty) == TypeId::ANY;
        match v {
            ConstVal::Null | ConstVal::GlobalValue { .. } => true,
            ConstVal::Member { .. } => false,
            ConstVal::GlobalAddr { .. } => !self.types.is_aggregate(ty),
            ConstVal::List(items) if !boxed => match self.elem_of(ty) {
                Some(elem) => items.iter().all(|x| self.holds_form(x, elem)),
                None => match &self.types.get(self.types.underlying_repr(ty)).kind {
                    TypeKind::Struct(s) => {
                        (s.fields.iter().zip(items)).all(|(f, x)| self.holds_form(x, f.ty))
                    }
                    _ => true,
                },
            },
            _ => !boxed,
        }
    }
}

/// The statement `k` names, for a diagnostic about a block without a value.
fn stmt_construct(k: &TypedStmtKind) -> &'static str {
    use TypedStmtKind as S;
    match k {
        S::If { .. } => "an `if` with a run-time condition",
        S::Loop { .. } | S::DoWhile { .. } => "a loop",
        S::Switch { .. } | S::Nextcase { .. } => "a `switch`",
        S::Return(..) => "a `return`",
        S::Defer { .. } => "a `defer`",
        S::Assert { .. } | S::Trap => "an assertion",
        S::InlineAsm { .. } => "inline assembly",
        S::Expr(..) => "an expression statement",
        _ => "a statement",
    }
}
