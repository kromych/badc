//! Strict C3 implicit/explicit cast, narrowing, widening-simplicity, and comparison rules.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use super::Analyzer;
use crate::c3::ast::BinaryOp;
use crate::c3::hir::{LocalId, TypedExpr, TypedExprKind, TypedStmtKind, TypedUnaryOp};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind, TypeTable};

#[derive(Debug, Clone, Copy)]
pub(crate) enum EvalNum {
    Signed(i128),
    Unsigned(u128),
    Float(f64),
}

pub(crate) fn unwrap_inline_numeric(types: &TypeTable, mut ty: TypeId) -> TypeId {
    for _ in 0..16 {
        match &types.get(ty).kind {
            TypeKind::Distinct {
                inner,
                is_inline: true,
                ..
            } => ty = *inner,
            TypeKind::Enum(el) if el.is_inline_backing => ty = el.backing,
            _ => break,
        }
    }
    ty
}

pub(crate) fn may_convert_int_float(types: &TypeTable, raw_from: TypeId, raw_to: TypeId) -> bool {
    let from = unwrap_inline_numeric(types, raw_from);
    let to = unwrap_inline_numeric(types, raw_to);
    if !matches!(
        types.get(from).kind,
        TypeKind::Int { .. } | TypeKind::Float { .. }
    ) || !matches!(
        types.get(to).kind,
        TypeKind::Int { .. } | TypeKind::Float { .. }
    ) {
        return false;
    }
    if from == to {
        return true;
    }
    if types.is_int(from) && types.is_float(to) {
        return true;
    }
    if types.is_float(from) {
        if !types.is_float(to) {
            return false;
        }
        let sf = types.size_of(from);
        let st = types.size_of(to);
        if sf == st {
            return false;
        }
        return sf < st;
    }
    let (Some((fb, fs)), Some((tb, ts))) = (types.int_info(from), types.int_info(to)) else {
        return false;
    };
    if fs && !ts {
        return false;
    }
    if !fs && ts {
        return tb > fb;
    }
    tb >= fb
}

pub(crate) fn signed_int_fits_type(types: &TypeTable, v: i128, raw_to: TypeId) -> bool {
    let to = types.underlying_repr(raw_to);
    let Some((bits, signed)) = types.int_info(to) else {
        return types.is_float(to);
    };
    if signed {
        match bits {
            8 => v >= i128::from(i8::MIN) && v <= i128::from(i8::MAX),
            16 => v >= i128::from(i16::MIN) && v <= i128::from(i16::MAX),
            32 => v >= i128::from(i32::MIN) && v <= i128::from(i32::MAX),
            64 => v >= i128::from(i64::MIN) && v <= i128::from(i64::MAX),
            _ => true,
        }
    } else {
        if v < 0 {
            return false;
        }
        let u = v as u128;
        unsigned_int_fits_bits(u, bits, false)
    }
}

pub(crate) fn unsigned_int_fits_type(types: &TypeTable, u: u128, raw_to: TypeId) -> bool {
    let to = types.underlying_repr(raw_to);
    let Some((bits, signed)) = types.int_info(to) else {
        return types.is_float(to);
    };
    unsigned_int_fits_bits(u, bits, signed)
}

fn unsigned_int_fits_bits(u: u128, bits: u8, signed: bool) -> bool {
    if signed {
        match bits {
            8 => u <= i8::MAX as u128,
            16 => u <= i16::MAX as u128,
            32 => u <= i32::MAX as u128,
            64 => u <= i64::MAX as u128,
            _ => u <= i128::MAX as u128,
        }
    } else {
        match bits {
            8 => u <= u8::MAX as u128,
            16 => u <= u16::MAX as u128,
            32 => u <= u32::MAX as u128,
            64 => u <= u64::MAX as u128,
            _ => true,
        }
    }
}

pub(crate) fn const_num_fits_type(types: &TypeTable, num: EvalNum, raw_to: TypeId) -> bool {
    let to = types.underlying_repr(raw_to);
    if types.is_float(to) {
        return match num {
            EvalNum::Float(f) => const_float_fits_float(types, f, to),
            EvalNum::Signed(_) | EvalNum::Unsigned(_) => true,
        };
    }
    match num {
        EvalNum::Signed(v) => signed_int_fits_type(types, v, to),
        EvalNum::Unsigned(u) => unsigned_int_fits_type(types, u, to),
        EvalNum::Float(_) => false,
    }
}

pub(crate) fn const_float_fits_float(types: &TypeTable, f: f64, raw_to: TypeId) -> bool {
    let to = types.underlying_repr(raw_to);
    if !f.is_finite() {
        return true;
    }
    use crate::c3::float16::FloatKind;
    match types.float_kind(to) {
        Some(FloatKind::F64) => true,
        Some(FloatKind::F32) | Some(FloatKind::Bf16) => (f as f32).is_finite(),
        Some(FloatKind::F16) => (-65504.0..=65504.0).contains(&f),
        None => false,
    }
}

pub(crate) fn const_float_fits_int(types: &TypeTable, d: f64, raw_int_ty: TypeId) -> bool {
    if !d.is_finite() {
        return false;
    }
    let to = types.underlying_repr(raw_int_ty);
    let Some((bits, signed)) = types.int_info(to) else {
        return false;
    };
    let t = trunc_f64(d);
    if signed {
        let bound = pow2_f64(i32::from(bits) - 1);
        t >= -bound && t < bound
    } else {
        let bound = pow2_f64(i32::from(bits));
        t >= 0.0 && t < bound
    }
}

fn trunc_f64(d: f64) -> f64 {
    if !d.is_finite() || d == 0.0 {
        return d;
    }
    let abs = if d < 0.0 { -d } else { d };
    // >= 2^52 is already an exact integer in IEEE-754 f64.
    if abs >= 4503599627370496.0 {
        return d;
    }
    let i = d as i64;
    i as f64
}

fn pow2_f64(exp: i32) -> f64 {
    // Exact power of 2 in IEEE-754 f64 for exp in 0..=128.
    let biased = u64::try_from(1023 + exp).unwrap_or(0);
    f64::from_bits(biased << 52)
}

fn truncate_eval_num(types: &TypeTable, num: EvalNum, to_raw: TypeId) -> Option<EvalNum> {
    let to = types.underlying_repr(to_raw);
    if types.is_float(to) {
        let f = match num {
            EvalNum::Signed(v) => v as f64,
            EvalNum::Unsigned(u) => u as f64,
            EvalNum::Float(d) => d,
        };
        return Some(EvalNum::Float(f));
    }
    let (bits, signed) = types.int_info(to)?;
    let raw_u: u128 = match num {
        EvalNum::Signed(v) => v as u128,
        EvalNum::Unsigned(u) => u,
        EvalNum::Float(d) => {
            if !d.is_finite() {
                return None;
            }
            if signed {
                (trunc_f64(d) as i128) as u128
            } else {
                trunc_f64(d) as u128
            }
        }
    };
    if signed {
        let v = match bits {
            8 => i128::from(raw_u as i8),
            16 => i128::from(raw_u as i16),
            32 => i128::from(raw_u as i32),
            64 => i128::from(raw_u as i64),
            _ => raw_u as i128,
        };
        Some(EvalNum::Signed(v))
    } else {
        let u = match bits {
            8 => u128::from(raw_u as u8),
            16 => u128::from(raw_u as u16),
            32 => u128::from(raw_u as u32),
            64 => u128::from(raw_u as u64),
            _ => raw_u,
        };
        Some(EvalNum::Unsigned(u))
    }
}

impl Analyzer {
    /// Internal unchecked HIR cast for compiler-generated desugarings (`safety.rs`, `builtins.rs`).
    pub(crate) fn cast_internal(&self, expr: TypedExpr, to: TypeId) -> TypedExpr {
        if expr.ty == to {
            return expr;
        }
        let from = expr.ty;
        let span = expr.span;
        TypedExpr {
            kind: TypedExprKind::Cast {
                expr: Box::new(expr),
                from,
                to,
            },
            ty: to,
            span,
        }
    }

    /// c3c's `cast_to_index_len`: validates an index/length expression (`<= 64`-bit int or enum)
    /// and casts it to `target` (`ISZ` or `USZ`).
    pub(crate) fn coerce_index_expr(
        &mut self,
        expr: TypedExpr,
        target: TypeId,
        is_len: bool,
    ) -> TypedExpr {
        if self.is_diverging_expr(&expr) {
            return self.coerce_expr(expr, target);
        }
        let span = expr.span;
        let u = unwrap_inline_numeric(&self.types, expr.ty);
        if let TypeKind::Int { bits, signed } = self.types.get(u).kind {
            if bits > (self.types.ptr_size() * 8) as u8 {
                self.err(
                    span,
                    if signed {
                        "You need to explicitly cast this to an int or long."
                    } else {
                        "You need to explicitly cast this to a uint or ulong."
                    },
                );
            }
            return self.cast_internal(expr, target);
        }
        if matches!(self.types.get(u).kind, TypeKind::Enum(ref el) if !el.is_constset && self.types.is_int(self.types.underlying_repr(el.backing)))
        {
            return self.cast_internal(expr, target);
        }
        self.err(
            span,
            format!(
                "An integer value was expected here, but got '{}' which cannot be used as an integer {}.",
                self.types.type_name(expr.ty),
                if is_len { "length" } else { "index" }
            ),
        );
        self.cast_internal(expr, target)
    }

    /// C3 pointer offset conversion (`ptr + off`, `ptr - off`, `ptr += off`, `ptr -= off`):
    /// `ptr + off` (`!is_sub`) uses explicit-cast-to-`sz` rules; `ptr - off` (`is_sub`) uses implicit-binary-to-`sz` rules.
    pub(crate) fn coerce_ptr_offset(
        &mut self,
        off: TypedExpr,
        is_sub: bool,
        span: Span,
    ) -> TypedExpr {
        if self.is_diverging_expr(&off) {
            return self.coerce_expr(off, TypeId::ISZ);
        }
        if self.types.is_non_inline_distinct(off.ty) {
            self.err(
                span,
                format!(
                    "Cannot use '{}' as a pointer offset without an explicit cast.",
                    self.types.type_name(off.ty)
                ),
            );
            return self.cast_internal(off, TypeId::ISZ);
        }
        let u = unwrap_inline_numeric(&self.types, off.ty);
        let TypeKind::Int { bits, signed } = self.types.get(u).kind else {
            self.err(
                span,
                format!(
                    "Expected an integer pointer offset, got '{}'.",
                    self.types.type_name(off.ty)
                ),
            );
            return self.cast_internal(off, TypeId::ISZ);
        };
        let ptr_bits = (self.types.ptr_size() * 8) as u8;
        if is_sub && bits > ptr_bits {
            self.err(
                span,
                format!(
                    "'{}' cannot implicitly be narrowed to 'sz' for pointer arithmetic.",
                    self.types.type_name(off.ty)
                ),
            );
            return self.cast_internal(off, TypeId::ISZ);
        }
        if is_sub && bits < ptr_bits && !self.typed_expr_is_simple(&off, false) {
            self.err(
                span,
                "This conversion requires an explicit cast to 'sz', because the widening of the expression may be done in more than one way.",
            );
        }
        let _ = signed;
        self.cast_internal(off, TypeId::ISZ)
    }

    pub(crate) fn eval_typed_const_num(&self, e: &TypedExpr) -> Option<EvalNum> {
        let mut locals = BTreeMap::new();
        self.eval_typed_const_num_rec(e, &mut locals, 0)
    }

    /// The lanes of a constant vector expression.
    pub(crate) fn eval_typed_const_lanes(&self, e: &TypedExpr) -> Option<Vec<EvalNum>> {
        let (elem, len) = self.types.vector_info(e.ty)?;
        let elem_u = self.types.underlying_repr(elem);
        let list = |items: &[ConstVal]| -> Option<Vec<EvalNum>> {
            (items.iter())
                .map(|cv| self.const_val_to_eval_num(cv, elem_u))
                .collect()
        };
        match &e.kind {
            TypedExprKind::Const(ConstVal::List(items)) => list(items),
            TypedExprKind::Local(lid) => match self.local_const_vals.get(lid)? {
                ConstVal::List(items) => list(items),
                _ => None,
            },
            TypedExprKind::ArrayLit(items) => {
                items.iter().map(|x| self.eval_typed_const_num(x)).collect()
            }
            TypedExprKind::VectorSplat(x) => {
                Some(alloc::vec![self.eval_typed_const_num(x)?; len as usize])
            }
            TypedExprKind::StructLit { fields } => {
                let esz = self.types.size_of(elem).max(1);
                let mut lanes = alloc::vec![EvalNum::Signed(0); len as usize];
                for (off, bits, x) in fields {
                    let lane = lanes
                        .get_mut((off / esz) as usize)
                        .filter(|_| bits.is_none())?;
                    *lane = self.eval_typed_const_num(x)?;
                }
                Some(lanes)
            }
            TypedExprKind::Global(gid) if self.globals.get(gid.0 as usize)?.is_const => {
                match self.global_inits.get(gid.0 as usize)?.as_ref()? {
                    crate::c3::hir::GlobalInit::Bytes(b) => (0..len as usize)
                        .map(|i| {
                            let cv = self.decode_const_elem(b, i, elem)?;
                            self.const_val_to_eval_num(&cv, elem_u)
                        })
                        .collect(),
                    _ => None,
                }
            }
            TypedExprKind::Cast { expr, .. } => (self.eval_typed_const_lanes(expr)?.into_iter())
                .map(|v| truncate_eval_num(&self.types, v, elem_u))
                .collect(),
            _ => None,
        }
    }

    fn eval_typed_const_num_rec(
        &self,
        e: &TypedExpr,
        temp_locals: &mut BTreeMap<LocalId, EvalNum>,
        depth: u8,
    ) -> Option<EvalNum> {
        if depth > 32 {
            return None;
        }
        let u_ty = self.types.underlying_repr(e.ty);
        match &e.kind {
            TypedExprKind::Const(cv) => self.const_val_to_eval_num(cv, u_ty),
            TypedExprKind::Local(lid) => {
                if let Some(&v) = temp_locals.get(lid) {
                    return Some(v);
                }
                let cv = self.local_const_vals.get(lid)?;
                self.const_val_to_eval_num(cv, u_ty)
            }
            TypedExprKind::Cast { expr: sub, to, .. } => {
                let inner = self.eval_typed_const_num_rec(sub, temp_locals, depth + 1)?;
                truncate_eval_num(&self.types, inner, *to)
            }
            TypedExprKind::Unary { op, expr: sub } => {
                let v = self.eval_typed_const_num_rec(sub, temp_locals, depth + 1)?;
                match (op, v) {
                    (TypedUnaryOp::Neg, EvalNum::Signed(n)) => {
                        truncate_eval_num(&self.types, EvalNum::Signed(n.wrapping_neg()), u_ty)
                    }
                    (TypedUnaryOp::Neg, EvalNum::Unsigned(n)) => truncate_eval_num(
                        &self.types,
                        EvalNum::Signed((n as i128).wrapping_neg()),
                        u_ty,
                    ),
                    (TypedUnaryOp::Neg, EvalNum::Float(f)) => Some(EvalNum::Float(-f)),
                    (TypedUnaryOp::BitNot, EvalNum::Signed(n)) => {
                        truncate_eval_num(&self.types, EvalNum::Signed(!n), u_ty)
                    }
                    (TypedUnaryOp::BitNot, EvalNum::Unsigned(n)) => {
                        truncate_eval_num(&self.types, EvalNum::Unsigned(!n), u_ty)
                    }
                    _ => None,
                }
            }
            TypedExprKind::Binary { op, lhs, rhs } => {
                let lv = self.eval_typed_const_num_rec(lhs, temp_locals, depth + 1)?;
                let rv = self.eval_typed_const_num_rec(rhs, temp_locals, depth + 1)?;
                eval_typed_binop(&self.types, *op, lv, rv, u_ty)
            }
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cv = self.eval_typed_const_num_rec(cond, temp_locals, depth + 1)?;
                let take_then = match cv {
                    EvalNum::Signed(n) => n != 0,
                    EvalNum::Unsigned(u) => u != 0,
                    EvalNum::Float(f) => f != 0.0,
                };
                if take_then {
                    self.eval_typed_const_num_rec(then_expr, temp_locals, depth + 1)
                } else {
                    self.eval_typed_const_num_rec(else_expr, temp_locals, depth + 1)
                }
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                let val = value.as_deref()?;
                for st in stmts {
                    if let TypedStmtKind::VarInit {
                        local,
                        init: Some(ie),
                        ..
                    } = &st.kind
                        && let Some(iv) = self.eval_typed_const_num_rec(ie, temp_locals, depth + 1)
                    {
                        temp_locals.insert(*local, iv);
                    }
                }
                self.eval_typed_const_num_rec(val, temp_locals, depth + 1)
            }
            _ => None,
        }
    }

    fn const_val_to_eval_num(&self, cv: &ConstVal, u_ty: TypeId) -> Option<EvalNum> {
        match cv {
            ConstVal::Int(n) => {
                if self.types.int_info(u_ty).is_some_and(|(_, s)| !s) && *n >= 0 {
                    Some(EvalNum::Unsigned(*n as u128))
                } else {
                    Some(EvalNum::Signed(*n))
                }
            }
            ConstVal::Uint(u) => {
                if self.types.int_info(u_ty).is_some_and(|(_, s)| s) {
                    truncate_eval_num(&self.types, EvalNum::Unsigned(*u), u_ty)
                } else {
                    Some(EvalNum::Unsigned(*u))
                }
            }
            ConstVal::Bool(b) => Some(EvalNum::Unsigned(u128::from(*b))),
            ConstVal::Float(f) => Some(EvalNum::Float(*f)),
            _ => None,
        }
    }

    pub(crate) fn typed_expr_is_simple(&self, e: &TypedExpr, to_float: bool) -> bool {
        let mut temp_inits = BTreeMap::new();
        self.typed_expr_is_simple_rec(e, to_float, &mut temp_inits, 0)
    }

    fn typed_expr_is_simple_rec<'a>(
        &self,
        e: &'a TypedExpr,
        to_float: bool,
        temp_inits: &mut BTreeMap<LocalId, &'a TypedExpr>,
        depth: u8,
    ) -> bool {
        if depth > 32 {
            return true;
        }
        if self.eval_typed_const_num(e).is_some() {
            return true;
        }
        match &e.kind {
            TypedExprKind::Local(lid) => {
                if let Some(&init_e) = temp_inits.get(lid) {
                    return self.typed_expr_is_simple_rec(init_e, to_float, temp_inits, depth + 1);
                }
                true
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                for st in stmts {
                    if let TypedStmtKind::VarInit {
                        local,
                        init: Some(ie),
                        ..
                    } = &st.kind
                    {
                        temp_inits.insert(*local, ie);
                    }
                }
                match value {
                    Some(v) => self.typed_expr_is_simple_rec(v, to_float, temp_inits, depth + 1),
                    None => true,
                }
            }
            TypedExprKind::Binary { op, lhs, rhs } => match op {
                BinaryOp::Mod | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::BitAnd => {
                    self.typed_expr_is_simple_rec(lhs, to_float, temp_inits, depth + 1)
                        && self.typed_expr_is_simple_rec(rhs, to_float, temp_inits, depth + 1)
                }
                BinaryOp::Div => {
                    !to_float
                        && self.typed_expr_is_simple_rec(lhs, to_float, temp_inits, depth + 1)
                        && self.typed_expr_is_simple_rec(rhs, to_float, temp_inits, depth + 1)
                }
                BinaryOp::Shl | BinaryOp::Shr => to_float,
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul => false,
                _ => true,
            },
            TypedExprKind::OptionalOr { lhs, rhs } => {
                self.typed_expr_is_simple_rec(lhs, to_float, temp_inits, depth + 1)
                    && self.typed_expr_is_simple_rec(rhs, to_float, temp_inits, depth + 1)
            }
            TypedExprKind::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                self.typed_expr_is_simple_rec(then_expr, to_float, temp_inits, depth + 1)
                    && self.typed_expr_is_simple_rec(else_expr, to_float, temp_inits, depth + 1)
            }
            TypedExprKind::Unary { op, .. } => match op {
                TypedUnaryOp::BitNot => to_float,
                TypedUnaryOp::Neg => false,
                TypedUnaryOp::LogNot => true,
            },
            _ => true,
        }
    }

    /// Returns `Some(problem_expr)` if `e` cannot implicitly narrow to `to_ty`, or `None` if safe.
    pub(crate) fn recursive_may_narrow<'a>(
        &self,
        e: &'a TypedExpr,
        to_ty: TypeId,
    ) -> Option<&'a TypedExpr> {
        let mut temp_inits = BTreeMap::new();
        self.recursive_may_narrow_rec(e, to_ty, &mut temp_inits, 0)
    }

    fn recursive_may_narrow_rec<'a>(
        &self,
        e: &'a TypedExpr,
        to_ty: TypeId,
        temp_inits: &mut BTreeMap<LocalId, &'a TypedExpr>,
        depth: u8,
    ) -> Option<&'a TypedExpr> {
        if depth > 32 {
            return None;
        }
        if let Some(num) = self.eval_typed_const_num(e) {
            return (!const_num_fits_type(&self.types, num, to_ty)).then_some(e);
        }
        match &e.kind {
            TypedExprKind::Local(lid) => {
                if let Some(&init_e) = temp_inits.get(lid) {
                    return self.recursive_may_narrow_rec(init_e, to_ty, temp_inits, depth + 1);
                }
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                for st in stmts {
                    if let TypedStmtKind::VarInit {
                        local,
                        init: Some(ie),
                        ..
                    } = &st.kind
                    {
                        temp_inits.insert(*local, ie);
                    }
                }
                if let Some(v) = value {
                    return self.recursive_may_narrow_rec(v, to_ty, temp_inits, depth + 1);
                }
            }
            TypedExprKind::Binary { op, lhs, rhs } => match op {
                BinaryOp::Sub if self.types.is_ptr(lhs.ty) && self.types.is_ptr(rhs.ty) => {
                    if self.types.size_of(to_ty) < self.types.size_of(TypeId::ISZ) {
                        return Some(e);
                    }
                    return if may_convert_int_float(&self.types, TypeId::ISZ, to_ty) {
                        None
                    } else {
                        Some(e)
                    };
                }
                BinaryOp::Add
                | BinaryOp::Sub
                | BinaryOp::Mul
                | BinaryOp::Div
                | BinaryOp::Mod
                | BinaryOp::BitOr
                | BinaryOp::BitXor
                | BinaryOp::BitAnd => {
                    if let Some(p) =
                        self.recursive_may_narrow_rec(lhs, to_ty, temp_inits, depth + 1)
                    {
                        return Some(p);
                    }
                    return self.recursive_may_narrow_rec(rhs, to_ty, temp_inits, depth + 1);
                }
                BinaryOp::Shl | BinaryOp::Shr => {
                    return self.recursive_may_narrow_rec(lhs, to_ty, temp_inits, depth + 1);
                }
                BinaryOp::LogAnd
                | BinaryOp::LogOr
                | BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge => return None,
                _ => {}
            },
            TypedExprKind::OptionalOr { lhs, rhs } => {
                let l_inner = self.types.unwrap_optional(lhs.ty);
                if l_inner != TypeId::VOID && !may_convert_int_float(&self.types, l_inner, to_ty) {
                    return Some(lhs);
                }
                return self.recursive_may_narrow_rec(rhs, to_ty, temp_inits, depth + 1);
            }
            TypedExprKind::SliceLen(_) => {
                return (self.types.size_of(to_ty) < self.types.size_of(TypeId::INT)).then_some(e);
            }
            TypedExprKind::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                if let Some(p) =
                    self.recursive_may_narrow_rec(then_expr, to_ty, temp_inits, depth + 1)
                {
                    return Some(p);
                }
                return self.recursive_may_narrow_rec(else_expr, to_ty, temp_inits, depth + 1);
            }
            TypedExprKind::Cast { expr: inner, .. } => {
                if may_convert_int_float(&self.types, e.ty, to_ty) {
                    return None;
                }
                return self.recursive_may_narrow_rec(inner, to_ty, temp_inits, depth + 1);
            }
            TypedExprKind::ForceUnwrap(inner) | TypedExprKind::Rethrow(inner) => {
                if may_convert_int_float(&self.types, e.ty, to_ty) {
                    return None;
                }
                let _ = inner;
            }
            TypedExprKind::Unary { op, expr: inner } => match op {
                TypedUnaryOp::Neg | TypedUnaryOp::BitNot => {
                    return self.recursive_may_narrow_rec(inner, to_ty, temp_inits, depth + 1);
                }
                TypedUnaryOp::LogNot => {}
            },
            TypedExprKind::Assign { lhs, .. } => {
                return self.recursive_may_narrow_rec(lhs, to_ty, temp_inits, depth + 1);
            }
            _ => {}
        }
        if (unwrap_inline_numeric(&self.types, e.ty) == TypeId::BOOL && self.types.is_int(to_ty))
            || may_convert_int_float(&self.types, e.ty, to_ty)
        {
            None
        } else {
            Some(e)
        }
    }

    /// Check C3's implicit numeric (`Int`/`Float`) conversion rules (`rule_widen_narrow` + `rule_int_to_float`).
    pub(crate) fn check_implicit_numeric_cast(
        &mut self,
        expr: &TypedExpr,
        target_ty: TypeId,
    ) -> bool {
        let from = unwrap_inline_numeric(&self.types, expr.ty);
        let to = unwrap_inline_numeric(&self.types, target_ty);
        if from == to {
            if self.types.is_float(to)
                && let Some(EvalNum::Float(f)) = self.eval_typed_const_num(expr)
                && !const_float_fits_float(&self.types, f, to)
            {
                self.err(
                    expr.span,
                    format!(
                        "The value '{f:e}' is out of range for '{}', so you need an explicit cast to truncate the value.",
                        self.types.type_name(target_ty)
                    ),
                );
                return false;
            }
            return true;
        }
        // `Float -> Int` is never implicit.
        if self.types.is_float(from) && self.types.is_int(to) {
            self.err(
                expr.span,
                format!(
                    "'{}' cannot implicitly be converted to '{}', but you may use a cast.",
                    self.types.type_name(expr.ty),
                    self.types.type_name(target_ty)
                ),
            );
            return false;
        }
        // `Int -> Float`: allowed if `typed_expr_is_simple(expr, true)`.
        if self.types.is_int(from) && self.types.is_float(to) {
            if !self.typed_expr_is_simple(expr, true) {
                self.err(
                    expr.span,
                    format!(
                        "This conversion requires an explicit cast to '{}', because the widening of the expression may be done in more than one way.",
                        self.types.type_name(target_ty)
                    ),
                );
                return false;
            }
            return true;
        }
        let from_sz = self.types.size_of(from);
        let to_sz = self.types.size_of(to);
        let const_num = self.eval_typed_const_num(expr);

        // Widening (`to_sz > from_sz`): require `typed_expr_is_simple`.
        if to_sz > from_sz {
            if !self.typed_expr_is_simple(expr, self.types.is_float(to)) {
                self.err(
                    expr.span,
                    format!(
                        "This conversion requires an explicit cast to '{}', because the widening of the expression may be done in more than one way.",
                        self.types.type_name(target_ty)
                    ),
                );
                return false;
            }
            if let (Some((_, true)), Some((_, false))) =
                (self.types.int_info(from), self.types.int_info(to))
            {
                match const_num {
                    None => {
                        self.err(
                            expr.span,
                            format!(
                                "Implicitly casting '{}' to '{}' is not allowed, use an explicit cast.",
                                self.types.type_name(expr.ty),
                                self.types.type_name(target_ty)
                            ),
                        );
                        return false;
                    }
                    Some(EvalNum::Signed(v)) if v < 0 => {
                        self.err(
                            expr.span,
                            format!(
                                "The value '{v}' is out of range for '{}', so an explicit cast is needed.",
                                self.types.type_name(target_ty)
                            ),
                        );
                        return false;
                    }
                    _ => {}
                }
            }
            return true;
        }

        // Same-size or narrowing: if constant, check exact value range.
        if let Some(num) = const_num {
            if !const_num_fits_type(&self.types, num, to) {
                self.err(
                    expr.span,
                    format!(
                        "The value '{}' is out of range for '{}', so an explicit cast is needed.",
                        format_eval_num(num),
                        self.types.type_name(target_ty)
                    ),
                );
                return false;
            }
            return true;
        }

        // Non-constant same-size or narrowing: check `recursive_may_narrow`.
        if let Some(problem) = self.recursive_may_narrow(expr, to) {
            let is_ptr_diff = matches!(
                &problem.kind,
                TypedExprKind::Binary {
                    op: BinaryOp::Sub,
                    lhs,
                    rhs,
                } if self.types.is_ptr(lhs.ty) && self.types.is_ptr(rhs.ty)
            );
            if is_ptr_diff {
                self.err(
                    expr.span,
                    format!(
                        "A pointer diff cannot implicitly be narrowed to '{}', but you may use an explicit cast.",
                        self.types.type_name(target_ty)
                    ),
                );
            } else {
                self.err(
                    problem.span,
                    format!(
                        "'{}' cannot implicitly be narrowed to '{}', but you may use a cast.",
                        self.types.type_name(problem.ty),
                        self.types.type_name(target_ty)
                    ),
                );
            }
            return false;
        }
        true
    }

    /// Validate an explicit cast `(to)inner` for rules that even explicit casts cannot violate.
    pub(crate) fn validate_explicit_cast_rules(
        &mut self,
        inner: &TypedExpr,
        to: TypeId,
        span: Span,
    ) {
        if to == TypeId::VOID || inner.ty == to {
            return;
        }
        // `(Bitstruct)val`: backing size / constant range check.
        if let TypeKind::Bitstruct(ref bl) =
            self.types.get(self.types.unwrap_distinct(to)).kind.clone()
        {
            if self.types.unwrap_distinct(inner.ty) == self.types.unwrap_distinct(to) {
                return;
            }
            let b_repr = self.types.underlying_repr(bl.backing);
            if self.types.is_int(b_repr) && self.types.is_int(self.types.underlying_repr(inner.ty))
            {
                if let Some(num) = self.eval_typed_const_num(inner) {
                    let fits_signed_container = matches!(num, EvalNum::Signed(v) if {
                        let bits = self.types.int_info(b_repr).map_or(32, |(b, _)| b);
                        match bits {
                            8 => v >= i128::from(i8::MIN) && v <= i128::from(i8::MAX),
                            16 => v >= i128::from(i16::MIN) && v <= i128::from(i16::MAX),
                            32 => v >= i128::from(i32::MIN) && v <= i128::from(i32::MAX),
                            64 => v >= i128::from(i64::MIN) && v <= i128::from(i64::MAX),
                            _ => true,
                        }
                    });
                    if !const_num_fits_type(&self.types, num, b_repr) && !fits_signed_container {
                        self.err(
                            span,
                            format!(
                                "The value '{}' does not fit in the container type of the bitstruct '{}'.",
                                format_eval_num(num),
                                self.types.type_name(to)
                            ),
                        );
                    }
                    return;
                }
                if self.types.size_of(inner.ty) != self.types.size_of(b_repr) {
                    self.err(
                        span,
                        format!(
                            "Cannot cast '{}' to bitstruct '{}' of different size.",
                            self.types.type_name(inner.ty),
                            self.types.type_name(to)
                        ),
                    );
                }
                return;
            }
            if self.types.size_of(inner.ty) != self.types.size_of(to) {
                self.err(
                    span,
                    format!(
                        "Cannot cast '{}' to bitstruct '{}'.",
                        self.types.type_name(inner.ty),
                        self.types.type_name(to)
                    ),
                );
            }
            return;
        }

        let from_u = self.types.unwrap_distinct(inner.ty);
        let to_u = self.types.unwrap_distinct(to);

        // An integer vector cast to an enum vector checks each constant lane.
        if let (Some((from_elem, _)), Some((to_elem, _))) =
            (self.types.vector_info(inner.ty), self.types.vector_info(to))
            && let TypeKind::Enum(ref el) = self.types.get(self.types.unwrap_distinct(to_elem)).kind
            && !el.is_constset
            && self.types.is_int(self.types.underlying_repr(from_elem))
        {
            let max_ord = el.variants.len().saturating_sub(1) as u128;
            let empty = el.variants.is_empty();
            for lane in self.eval_typed_const_lanes(inner).unwrap_or_default() {
                let v = match lane {
                    EvalNum::Signed(v) if v < 0 => {
                        self.err(span, "Casting a negative number cannot yield a valid enum.");
                        return;
                    }
                    EvalNum::Signed(v) => v as u128,
                    EvalNum::Unsigned(u) => u,
                    EvalNum::Float(_) => continue,
                };
                if empty || v > max_ord {
                    self.err(
                        span,
                        format!("The value '{v}' exceeds the max ordinal '{max_ord}'."),
                    );
                    return;
                }
            }
            return;
        }
        // True `enum` explicit cast rules (`!is_constset`).
        if let TypeKind::Enum(ref el) = self.types.get(to_u).kind.clone()
            && !el.is_constset
        {
            if from_u == to_u {
                return;
            }
            if !self.types.is_int(self.types.underlying_repr(inner.ty)) {
                self.err(
                    span,
                    format!(
                        "Cannot cast '{}' to enum '{}'.",
                        self.types.type_name(inner.ty),
                        self.types.type_name(to)
                    ),
                );
                return;
            }
            if let Some(num) = self.eval_typed_const_num(inner) {
                let v_opt = match num {
                    EvalNum::Signed(v) => {
                        if v < 0 {
                            self.err(span, "Cannot cast a negative number to an enum.");
                            return;
                        }
                        Some(v as u128)
                    }
                    EvalNum::Unsigned(u) => Some(u),
                    EvalNum::Float(_) => None,
                };
                if let Some(u) = v_opt {
                    let max_ord = el.variants.len().saturating_sub(1) as u128;
                    if el.variants.is_empty() || u > max_ord {
                        self.err(
                            span,
                            format!(
                                "The value '{u}' exceeds the max ordinal '{max_ord}' for '{}'.",
                                self.types.type_name(to)
                            ),
                        );
                    }
                }
            }
            return;
        }
        if let TypeKind::Enum(ref el) = self.types.get(from_u).kind.clone()
            && !el.is_constset
        {
            if from_u != to_u
                && !self.types.is_bool(to_u)
                && !self.types.is_int(self.types.underlying_repr(to))
            {
                self.err(
                    span,
                    format!(
                        "Cannot cast enum '{}' to '{}'.",
                        self.types.type_name(inner.ty),
                        self.types.type_name(to)
                    ),
                );
            }
            return;
        }

        // Explicit `expr -> Interface`: only non-distinct pointers, `inline` distinct pointers,
        // `any`, or interfaces may be explicitly cast to an interface (`cast_distinct_to_interface.c3`).
        if self.types.is_interface(to_u) {
            if self.types.is_non_inline_distinct(inner.ty)
                || (!self.types.is_ptr(inner.ty)
                    && inner.ty != TypeId::ANY
                    && !self.types.is_interface(inner.ty))
            {
                self.err(
                    span,
                    format!(
                        "You can only convert pointers to an interface like '{}'.",
                        self.types.type_name(to)
                    ),
                );
            }
            return;
        }

        // `(T[])arr` / `(String)arr`: non-constant array/vector cannot be cast directly to a slice.
        if self.types.is_slice(to_u)
            && (self.types.array_info(from_u).is_some() || self.types.vector_info(from_u).is_some())
            && !self.is_runtime_const_typed_expr(inner, None)
        {
            self.err(
                span,
                format!(
                    "To convert a '{}' array to a '{}', you first have to take its address.",
                    self.types.type_name(inner.ty),
                    self.types.type_name(to)
                ),
            );
            return;
        }

        // Pointer <-> Integer explicit cast: non-constant integer must match pointer byte size;
        // constant integer must fit in 64-bit pointer range.
        let ptr_like = |t: TypeId| {
            self.types.is_ptr(t) || matches!(self.types.get(t).kind, TypeKind::FnPtr { .. })
        };
        if ptr_like(to_u) && self.types.is_int(from_u) {
            let ptr_sz = self.types.size_of(TypeId::VOID_PTR);
            if let Some(num) = self.eval_typed_const_num(inner) {
                let fits = match num {
                    EvalNum::Signed(v) => {
                        if ptr_sz == 8 {
                            v >= i128::from(i64::MIN) && v <= i128::from(u64::MAX)
                        } else {
                            v >= i128::from(i32::MIN) && v <= i128::from(u32::MAX)
                        }
                    }
                    EvalNum::Unsigned(u) => {
                        if ptr_sz == 8 {
                            u <= u128::from(u64::MAX)
                        } else {
                            u <= u128::from(u32::MAX)
                        }
                    }
                    EvalNum::Float(_) => false,
                };
                if !fits {
                    self.err(
                        span,
                        format!(
                            "The value '{}' is out of range for pointer type '{}'.",
                            format_eval_num(num),
                            self.types.type_name(to)
                        ),
                    );
                }
            } else if self.types.size_of(from_u) != ptr_sz {
                self.err(
                    span,
                    format!(
                        "Cannot cast integer '{}' of size {} to pointer '{}' of size {ptr_sz}.",
                        self.types.type_name(inner.ty),
                        self.types.size_of(from_u),
                        self.types.type_name(to)
                    ),
                );
            }
            return;
        }
        if self.types.is_int(to_u) && ptr_like(from_u) {
            let ptr_sz = self.types.size_of(TypeId::VOID_PTR);
            if !matches!(inner.kind, TypedExprKind::Const(ConstVal::Null))
                && self.types.size_of(to_u) < ptr_sz
            {
                self.err(
                    span,
                    format!(
                        "Cannot cast pointer '{}' to narrower integer '{}'.",
                        self.types.type_name(inner.ty),
                        self.types.type_name(to)
                    ),
                );
            }
            return;
        }

        // Constant Float -> Int explicit cast range check (`cast_const_float_to_int_out_of_range.c3`).
        if self.types.is_float(from_u)
            && self.types.is_int(to_u)
            && let Some(EvalNum::Float(d)) = self.eval_typed_const_num(inner)
            && !const_float_fits_int(&self.types, d, to_u)
        {
            self.err(
                span,
                format!(
                    "The float value '{d}' is out of range for '{}'.",
                    self.types.type_name(to)
                ),
            );
            return;
        }

        // Constant Float vector/array -> Int vector explicit cast range check (`const_float_vec_cast_range_typedef.c3`).
        if let Some((te, _)) = self.types.vector_info(to_u)
            && self.types.is_int(self.types.underlying_repr(te))
            && let Some((fe, _)) = self
                .types
                .vector_info(from_u)
                .or_else(|| self.types.array_info(from_u))
            && self.types.is_float(self.types.underlying_repr(fe))
        {
            self.check_const_float_lanes_to_int(inner, te, span);
            return;
        }

        // Struct / Array explicit casts (`cast_struct.c3`, `cast_empty_string_to_array.c3`).
        if matches!(self.types.get(from_u).kind, TypeKind::Struct(_))
            || matches!(self.types.get(to_u).kind, TypeKind::Struct(_))
        {
            // Explicit cast on structs is only valid along distinct chains of the SAME underlying struct
            // or inline substruct upcast (`Child -> Parent`).
            if from_u != to_u && self.find_inline_struct_offset(inner.ty, to).is_none() {
                self.err(
                    span,
                    format!(
                        "It is not possible to cast '{}' to '{}'.",
                        self.types.type_name(inner.ty),
                        self.types.type_name(to)
                    ),
                );
            }
            return;
        }
        if !self.types.is_vector(from_u)
            && !self.types.is_vector(to_u)
            && let (Some((fe, fl)), Some((te, tl))) =
                (self.types.array_info(from_u), self.types.array_info(to_u))
        {
            let f_repr = self.types.underlying_repr(fe);
            let t_repr = self.types.underlying_repr(te);
            let same_size_int = self.types.size_of(from_u) == self.types.size_of(to_u)
                && (self.types.is_int(f_repr) || self.types.is_bool(f_repr))
                && (self.types.is_int(t_repr) || self.types.is_bool(t_repr));
            if (fl != tl || f_repr != t_repr) && !same_size_int {
                self.err(
                    span,
                    format!(
                        "It is not possible to cast '{}' to '{}'.",
                        self.types.type_name(inner.ty),
                        self.types.type_name(to)
                    ),
                );
            }
            return;
        }
        // `Slice -> Array` / `Slice -> Vector` requires a compile-time known slice length.
        if self.types.is_slice(from_u)
            && (self.types.array_info(to_u).is_some() || self.types.vector_info(to_u).is_some())
            && self.const_slice_len(inner).is_none()
        {
            self.err(
                span,
                format!(
                    "Non-constant slice '{}' cannot be cast to '{}'.",
                    self.types.type_name(inner.ty),
                    self.types.type_name(to)
                ),
            );
        }
    }

    pub(crate) fn const_slice_len(&self, e: &TypedExpr) -> Option<u64> {
        let mut locals = BTreeMap::new();
        self.const_slice_len_rec(e, &mut locals, 0)
    }

    fn const_slice_len_rec(
        &self,
        e: &TypedExpr,
        temp_locals: &mut BTreeMap<LocalId, EvalNum>,
        depth: u8,
    ) -> Option<u64> {
        if depth > 32 {
            return None;
        }
        match &e.kind {
            TypedExprKind::StringLit(b)
            | TypedExprKind::BytesLit(b)
            | TypedExprKind::Const(ConstVal::String(b) | ConstVal::Bytes(b)) => {
                Some(b.len() as u64)
            }
            TypedExprKind::Const(ConstVal::GlobalSlice { len, .. }) => Some(*len),
            TypedExprKind::Cast { expr: sub, .. } => {
                if let Some(pe) = self.types.ptr_elem(sub.ty)
                    && let Some((_, n)) = self.types.array_info(pe)
                    && n > 0
                {
                    return Some(n);
                }
                self.const_slice_len_rec(sub, temp_locals, depth + 1)
            }
            TypedExprKind::SliceMake { len, .. } => {
                match self.eval_typed_const_num_rec(len, temp_locals, depth + 1)? {
                    EvalNum::Signed(v) if v >= 0 => Some(v as u64),
                    EvalNum::Unsigned(u) => Some(u as u64),
                    _ => None,
                }
            }
            TypedExprKind::BlockExpr { stmts, value } => {
                for st in stmts {
                    if let TypedStmtKind::VarInit {
                        local,
                        init: Some(ie),
                        ..
                    } = &st.kind
                        && let Some(n) = self.eval_typed_const_num_rec(ie, temp_locals, depth + 1)
                    {
                        temp_locals.insert(*local, n);
                    }
                }
                value
                    .as_ref()
                    .and_then(|v| self.const_slice_len_rec(v, temp_locals, depth + 1))
            }
            _ => None,
        }
    }

    fn check_const_float_lanes_to_int(&mut self, e: &TypedExpr, elem_int_ty: TypeId, span: Span) {
        match &e.kind {
            TypedExprKind::ArrayLit(lanes) => {
                for lane in lanes {
                    if let Some(EvalNum::Float(d)) = self.eval_typed_const_num(lane)
                        && !const_float_fits_int(&self.types, d, elem_int_ty)
                    {
                        self.err(
                            span,
                            format!(
                                "The float element '{d}' is out of range for '{}'.",
                                self.types.type_name(elem_int_ty)
                            ),
                        );
                        return;
                    }
                }
            }
            TypedExprKind::VectorSplat(sub) | TypedExprKind::Cast { expr: sub, .. } => {
                if let Some(EvalNum::Float(d)) = self.eval_typed_const_num(sub)
                    && !const_float_fits_int(&self.types, d, elem_int_ty)
                {
                    self.err(
                        span,
                        format!(
                            "The float value '{d}' is out of range for '{}'.",
                            self.types.type_name(elem_int_ty)
                        ),
                    );
                } else {
                    self.check_const_float_lanes_to_int(sub, elem_int_ty, span);
                }
            }
            TypedExprKind::Global(gid) => {
                let sz = self.types.size_of(e.ty) as usize;
                if let Some(Some(crate::c3::hir::GlobalInit::Bytes(b))) =
                    self.global_inits.get(gid.0 as usize)
                    && !b.is_empty()
                {
                    let (_, n) = self
                        .types
                        .vector_info(self.types.unwrap_distinct(e.ty))
                        .or_else(|| self.types.array_info(self.types.unwrap_distinct(e.ty)))
                        .unwrap_or((TypeId::FLOAT, 0));
                    if n > 0 {
                        let lsz = sz / (n as usize);
                        for chunk in b.chunks_exact(lsz.max(1)) {
                            let d = match chunk.len() {
                                4 => f64::from(f32::from_le_bytes([
                                    chunk[0], chunk[1], chunk[2], chunk[3],
                                ])),
                                8 => f64::from_le_bytes([
                                    chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5],
                                    chunk[6], chunk[7],
                                ]),
                                _ => continue,
                            };
                            if !const_float_fits_int(&self.types, d, elem_int_ty) {
                                self.err(
                                    span,
                                    format!(
                                        "The float element '{d}' is out of range for '{}'.",
                                        self.types.type_name(elem_int_ty)
                                    ),
                                );
                                return;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// c3c's `sema_binary_is_unsigned_always_same_comparison` (outside macro expansions).
    pub(crate) fn check_unsigned_zero_comparison(
        &mut self,
        op: BinaryOp,
        l: &TypedExpr,
        r: &TypedExpr,
        span: Span,
    ) {
        if self.macro_depth > 0 {
            return;
        }
        let l_u = unwrap_inline_numeric(&self.types, l.ty);
        let r_u = unwrap_inline_numeric(&self.types, r.ty);
        let l_unsigned = self.types.int_info(l_u).is_some_and(|(_, s)| !s);
        let r_unsigned = self.types.int_info(r_u).is_some_and(|(_, s)| !s);
        let l_num = self.eval_typed_const_num(l);
        let r_num = self.eval_typed_const_num(r);

        if l_unsigned
            && l_num.is_none()
            && let Some(rn) = r_num
        {
            if matches!(rn, EvalNum::Signed(v) if v < 0)
                && matches!(
                    op,
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                )
            {
                self.err(
                    span,
                    "Comparing an unsigned value with a negative constant is only allowed inside of macros.",
                );
                return;
            }
            if is_zero_eval_num(rn) {
                match op {
                    BinaryOp::Lt => self.err(
                        span,
                        "Comparing 'unsigned expression < 0' can never be true, and is only allowed inside of macro expansions.",
                    ),
                    BinaryOp::Le => self.err(
                        span,
                        "Comparing 'unsigned expression <= 0' is the same as expr == 0 and is only allowed inside of macro expansions.",
                    ),
                    BinaryOp::Ge => self.err(
                        span,
                        "Comparing 'unsigned expression >= 0' is always true and is only allowed inside of macro expansions.",
                    ),
                    _ => {}
                }
            }
        }
        if r_unsigned
            && r_num.is_none()
            && let Some(ln) = l_num
        {
            if matches!(ln, EvalNum::Signed(v) if v < 0)
                && matches!(
                    op,
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                )
            {
                self.err(
                    span,
                    "Comparing an unsigned value with a negative constant is only allowed inside of macros.",
                );
                return;
            }
            if is_zero_eval_num(ln) {
                match op {
                    BinaryOp::Gt => self.err(
                        span,
                        "Comparing '0 > unsigned expression' can never be true, and is only allowed inside of macro expansions.",
                    ),
                    BinaryOp::Ge => self.err(
                        span,
                        "Comparing '0 >= unsigned expression' is the same as 0 == expr and is only allowed inside of macro expansions.",
                    ),
                    BinaryOp::Le => self.err(
                        span,
                        "Comparing '0 <= unsigned expression' is always true and is only allowed inside of macro expansions.",
                    ),
                    _ => {}
                }
            }
        }
    }
}

fn is_zero_eval_num(n: EvalNum) -> bool {
    matches!(n, EvalNum::Signed(0) | EvalNum::Unsigned(0))
}

fn format_eval_num(n: EvalNum) -> alloc::string::String {
    match n {
        EvalNum::Signed(v) => format!("{v}"),
        EvalNum::Unsigned(u) => format!("{u}"),
        EvalNum::Float(f) => format!("{f}"),
    }
}

fn eval_typed_binop(
    types: &TypeTable,
    op: BinaryOp,
    l: EvalNum,
    r: EvalNum,
    out_ty: TypeId,
) -> Option<EvalNum> {
    if matches!(l, EvalNum::Float(_)) || matches!(r, EvalNum::Float(_)) {
        let lf = match l {
            EvalNum::Signed(v) => v as f64,
            EvalNum::Unsigned(u) => u as f64,
            EvalNum::Float(f) => f,
        };
        let rf = match r {
            EvalNum::Signed(v) => v as f64,
            EvalNum::Unsigned(u) => u as f64,
            EvalNum::Float(f) => f,
        };
        let res = match op {
            BinaryOp::Add => lf + rf,
            BinaryOp::Sub => lf - rf,
            BinaryOp::Mul => lf * rf,
            BinaryOp::Div => lf / rf,
            _ => return None,
        };
        return Some(EvalNum::Float(res));
    }
    let is_unsigned = types.int_info(out_ty).is_some_and(|(_, s)| !s);
    if is_unsigned {
        let lu = match l {
            EvalNum::Signed(v) => v as u128,
            EvalNum::Unsigned(u) => u,
            EvalNum::Float(_) => unreachable!(),
        };
        let ru = match r {
            EvalNum::Signed(v) => v as u128,
            EvalNum::Unsigned(u) => u,
            EvalNum::Float(_) => unreachable!(),
        };
        let res = match op {
            BinaryOp::Add => lu.wrapping_add(ru),
            BinaryOp::Sub => lu.wrapping_sub(ru),
            BinaryOp::Mul => lu.wrapping_mul(ru),
            BinaryOp::Div => lu.checked_div(ru)?,
            BinaryOp::Mod => lu.checked_rem(ru)?,
            BinaryOp::BitAnd => lu & ru,
            BinaryOp::BitOr => lu | ru,
            BinaryOp::BitXor => lu ^ ru,
            BinaryOp::Shl => lu.wrapping_shl(ru as u32),
            BinaryOp::Shr => lu.wrapping_shr(ru as u32),
            _ => return None,
        };
        truncate_eval_num(types, EvalNum::Unsigned(res), out_ty)
    } else {
        let li = match l {
            EvalNum::Signed(v) => v,
            EvalNum::Unsigned(u) => u as i128,
            EvalNum::Float(_) => unreachable!(),
        };
        let ri = match r {
            EvalNum::Signed(v) => v,
            EvalNum::Unsigned(u) => u as i128,
            EvalNum::Float(_) => unreachable!(),
        };
        let res = match op {
            BinaryOp::Add => li.wrapping_add(ri),
            BinaryOp::Sub => li.wrapping_sub(ri),
            BinaryOp::Mul => li.wrapping_mul(ri),
            BinaryOp::Div => li.checked_div(ri)?,
            BinaryOp::Mod => li.checked_rem(ri)?,
            BinaryOp::BitAnd => li & ri,
            BinaryOp::BitOr => li | ri,
            BinaryOp::BitXor => li ^ ri,
            BinaryOp::Shl => li.wrapping_shl(ri as u32),
            BinaryOp::Shr => li.wrapping_shr(ri as u32),
            _ => return None,
        };
        truncate_eval_num(types, EvalNum::Signed(res), out_ty)
    }
}
