//! Constant folding of the typed tree. A node whose operands are constants
//! becomes the constant it denotes, computed as the run time computes it:
//! whole numbers exactly, then checked against the result type; reals
//! rounded to the result type after each operation. A result the run time
//! traps on is a compile-time error.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use super::{STDLIB_UNIT, Sema, floor_div_mod};
use crate::badc_codegen::softfloat::{F128, Format};
use crate::m2::diag::ErrorKind;
use crate::m2::hir::{
    Callee, ConstVal, OpenArraySource, TypedArg, TypedBinaryOp as Op, TypedExpr, TypedExprKind,
    TypedSetElem, TypedUnaryOp,
};
use crate::m2::span::Span;
use crate::m2::types::{M2TypeId, M2TypeKind, RealWidth};

/// Why a node has no constant value.
pub(super) enum NoConst {
    /// An operand is not a constant.
    Operand,
    /// An address must be resolved when the program is linked or run.
    Address(Span),
    /// Materializing this set in the compiler would require a large buffer.
    LargeSet(Span),
    /// The value is an error, already reported.
    Reported,
}

type Folded = Result<ConstVal, NoConst>;

fn ordinal(v: &ConstVal) -> Option<i128> {
    match *v {
        ConstVal::Int(n) => Some(n),
        ConstVal::Char(c) => Some(i128::from(c)),
        ConstVal::Bool(b) => Some(i128::from(b)),
        _ => None,
    }
}

fn real(v: &ConstVal) -> Option<F128> {
    match *v {
        ConstVal::Real(r) => Some(r),
        ConstVal::Int(n) => Some(F128::from_i128(n, Format::F128)),
        _ => None,
    }
}

fn set_words(v: &ConstVal) -> Option<Vec<u64>> {
    match v {
        ConstVal::Set(bits) => Some(vec![*bits]),
        ConstVal::WideSet(words) => Some(words.clone()),
        _ => None,
    }
}

/// A node that is itself a constant.
pub(super) fn is_constant_node(kind: &TypedExprKind) -> bool {
    matches!(
        kind,
        TypedExprKind::Int(_)
            | TypedExprKind::Real(_)
            | TypedExprKind::Char(_)
            | TypedExprKind::Bool(_)
            | TypedExprKind::Nil
            | TypedExprKind::String(_)
            | TypedExprKind::ConstAggregate(_)
    )
}

impl Sema {
    /// `e`, or the constant it denotes when its operands are constants.
    pub(super) fn fold_expr(&mut self, e: TypedExpr) -> TypedExpr {
        if is_constant_node(&e.kind) || e.ty == self.types.ty_error {
            return e;
        }
        match self.fold(&e) {
            Ok(v) => self.const_to_expr(v, e.ty, e.span, e.line),
            Err(NoConst::Operand | NoConst::Address(_) | NoConst::LargeSet(_)) => e,
            Err(NoConst::Reported) => self.error_expr(e.span, e.line),
        }
    }

    /// Require a constant, with the location of a non-constant address
    /// even when it occurs inside a structured constructor.
    pub(super) fn fold_required(&mut self, e: &TypedExpr) -> Result<ConstVal, ()> {
        let (span, msg) = match self.fold(e) {
            Ok(v) => return Ok(v),
            Err(NoConst::Reported) => return Err(()),
            Err(NoConst::Operand) => (e.span, "expression is not a compile-time constant"),
            Err(NoConst::LargeSet(at)) => (at, "a constant set exceeds 8388608 elements"),
            Err(NoConst::Address(at)) => (
                at,
                "a variable or procedure address is not a compile-time constant",
            ),
        };
        self.error(ErrorKind::Semantic, span, msg);
        Err(())
    }

    /// A SET OF CARDINAL is 512 MiB. Keep such operations in the run-time
    /// tree instead of allocating a buffer for each folded operand. Check
    /// enclosing constructors before they allocate their own result.
    fn contains_large_set(&self, ty: M2TypeId) -> bool {
        const MAX_FOLDED_SET_BYTES: u64 = 1024 * 1024;
        let large = |id| self.types.get(self.types.resolve_opaque(id)).size > MAX_FOLDED_SET_BYTES;
        if !large(ty) {
            return false;
        }
        let mut pending = vec![ty];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            let id = self.types.resolve_opaque(id);
            if !seen.insert(id) {
                continue;
            }
            match &self.types.get(id).kind {
                M2TypeKind::Set { .. } => return true,
                M2TypeKind::Array { elem, .. } if large(*elem) => pending.push(*elem),
                M2TypeKind::Record { fields, .. } => {
                    pending.extend(fields.iter().filter(|f| large(f.ty)).map(|f| f.ty));
                }
                _ => {}
            }
        }
        false
    }

    /// The value of `e` when every operand is a constant.
    pub(super) fn fold(&mut self, e: &TypedExpr) -> Folded {
        if e.ty == self.types.ty_error {
            return Err(NoConst::Reported);
        }
        let span = e.span;
        if matches!(
            e.kind,
            TypedExprKind::SetCtor { .. }
                | TypedExprKind::ArrayCtor { .. }
                | TypedExprKind::RecordCtor { .. }
                | TypedExprKind::Convert { .. }
                | TypedExprKind::BitCast { .. }
        ) && self.contains_large_set(e.ty)
        {
            return Err(NoConst::LargeSet(span));
        }
        match &e.kind {
            TypedExprKind::Int(n) if self.types.is_set(e.ty) => Ok(ConstVal::Set(*n as u64)),
            TypedExprKind::Int(n) if self.outside_subrange(*n, e.ty).is_some() => {
                Err(NoConst::Operand)
            }
            TypedExprKind::Int(n) => Ok(self.ordinal_const(*n, e.ty)),
            TypedExprKind::Real(r) => Ok(ConstVal::Real(self.round_real(*r, e.ty))),
            TypedExprKind::Char(c) => Ok(ConstVal::Char(*c)),
            TypedExprKind::Bool(b) => Ok(ConstVal::Bool(*b)),
            TypedExprKind::Nil => Ok(ConstVal::Nil),
            TypedExprKind::AddrOf(_)
            | TypedExprKind::ProcAddr(_)
            | TypedExprKind::ForeignProcAddr(_) => Err(NoConst::Address(span)),
            TypedExprKind::String(s) => Ok(ConstVal::String(s.clone())),
            TypedExprKind::ConstAggregate(bytes) => Ok(self.aggregate_const(bytes, e.ty)),
            // GNU permits the library square root in a constant. Require
            // both the declaration and the body from the bundled library,
            // so a user-defined sqrt is never evaluated as an intrinsic.
            TypedExprKind::Call {
                callee: Callee::Direct { proc, .. },
                args,
            } if self.dialect.gm2() => {
                let p = &self.procs[proc.index()];
                let [TypedArg::Value(arg)] = args.as_slice() else {
                    return Err(NoConst::Operand);
                };
                if !p.defined
                    || p.span.unit != STDLIB_UNIT
                    || !p.params.first().is_some_and(|v| v.span.unit == STDLIB_UNIT)
                    || !matches!(p.name.as_str(), "RealMath__sqrt" | "LongMath__sqrt")
                {
                    return Err(NoConst::Operand);
                }
                let ConstVal::Real(value) = self.fold(arg)? else {
                    return Err(NoConst::Operand);
                };
                // Both modules call __M2RT.Sqrt at LONGREAL precision.
                let width = self.types.real_width(self.types.ty_longreal).unwrap();
                let root = value.sqrt(width.format());
                Ok(ConstVal::Real(self.round_real(root, e.ty)))
            }
            TypedExprKind::Unary { op, operand } => {
                let v = self.fold(operand)?;
                self.fold_unary(*op, v, e.ty, span)
            }
            TypedExprKind::Binary { op, lhs, rhs } => {
                let a = self.fold(lhs)?;
                let b = self.fold(rhs)?;
                self.fold_binary(*op, &a, &b, e.ty, span)
            }
            TypedExprKind::Convert { expr, from, to } => {
                let v = self.fold(expr)?;
                self.fold_convert(v, *from, *to, span)
            }
            TypedExprKind::BitCast { expr, from, to } => {
                let v = self.fold(expr)?;
                self.fold_bitcast(&v, *from, *to)
            }
            TypedExprKind::SetCtor { elements, .. } => self.fold_set_ctor(elements, e.ty),
            TypedExprKind::RecordCtor { fields } => {
                let mut buf =
                    vec![0; self.types.get(self.types.resolve_opaque(e.ty)).size as usize];
                for (offset, ty, packed, fe) in fields {
                    let v = self.fold(fe)?;
                    if let Some(field) = packed {
                        let value = ordinal(&v).ok_or(NoConst::Operand)?;
                        for (byte, shift, from, mask) in field.chunks() {
                            buf[*offset as usize + byte as usize] |=
                                ((value >> from) as u8 & mask) << shift;
                        }
                    } else {
                        self.write_const(&mut buf, *offset as usize, *ty, &v)?;
                    }
                }
                Ok(ConstVal::Aggregate(buf))
            }
            TypedExprKind::ArrayCtor {
                elem_ty,
                elem_stride,
                elements,
            } => {
                let mut buf =
                    vec![0; self.types.get(self.types.resolve_opaque(e.ty)).size as usize];
                let mut at = 0usize;
                for (el, count) in elements {
                    let v = self.fold(el)?;
                    for _ in 0..*count {
                        self.write_const(&mut buf, at, *elem_ty, &v)?;
                        at += *elem_stride as usize;
                    }
                }
                Ok(ConstVal::Aggregate(buf))
            }
            TypedExprKind::ComplexCtor { re, im } => {
                let (re, im) = (self.fold(re)?, self.fold(im)?);
                let (Some(re), Some(im)) = (real(&re), real(&im)) else {
                    return Err(NoConst::Operand);
                };
                let w = self.types.complex_width(e.ty);
                Ok(ConstVal::Complex(round(re, w), round(im, w)))
            }
            TypedExprKind::ComplexRe(z) | TypedExprKind::ComplexIm(z) => match self.fold(z)? {
                ConstVal::Complex(re, im) => Ok(ConstVal::Real(
                    if matches!(e.kind, TypedExprKind::ComplexRe(_)) {
                        re
                    } else {
                        im
                    },
                )),
                _ => Err(NoConst::Operand),
            },
            TypedExprKind::SetShift {
                set,
                shift,
                bits,
                rotate,
            } => {
                let s = self.fold(set)?;
                let n = self.fold(shift)?;
                let (Some(words), Some(n)) = (set_words(&s), ordinal(&n)) else {
                    return Err(NoConst::Operand);
                };
                Ok(self.set_const(shift_set(&words, n, *bits, *rotate), e.ty))
            }
            TypedExprKind::Abs(x) => {
                let v = self.fold(x)?;
                self.fold_abs(v, e.ty, span)
            }
            TypedExprKind::Cap(x) => {
                let c = ordinal(&self.fold(x)?).ok_or(NoConst::Operand)?;
                let lower = (i128::from(b'a')..=i128::from(b'z')).contains(&c);
                Ok(ConstVal::Char((if lower { c - 32 } else { c }) as u32))
            }
            TypedExprKind::Odd(x) => {
                let n = ordinal(&self.fold(x)?).ok_or(NoConst::Operand)?;
                Ok(ConstVal::Bool(n & 1 != 0))
            }
            TypedExprKind::Length {
                source: OpenArraySource::StringLit(s),
                ..
            } => Ok(ConstVal::Int(
                s.iter().position(|&b| b == 0).unwrap_or(s.len()) as i128,
            )),
            _ => Err(NoConst::Operand),
        }
    }
}

/// `r` rounded to a real of width `w`.
fn round(r: F128, w: Option<RealWidth>) -> F128 {
    r.to_format(w.unwrap_or(RealWidth::F64).format())
}

/// SHIFT or ROTATE of the `bits` low elements of a set, as the run time
/// computes them.
fn shift_set(words: &[u64], n: i128, bits: u64, rotate: bool) -> Vec<u64> {
    let bits = i128::from(bits.max(1));
    let test = |i: i128| {
        words
            .get((i / 64) as usize)
            .is_some_and(|w| w >> (i % 64) & 1 != 0)
    };
    let mut out = vec![0u64; words.len()];
    for i in (0..bits).filter(|&i| test(i)) {
        let to = if rotate {
            Some((i + n).rem_euclid(bits))
        } else {
            Some(i + n)
        };
        if let Some(t) = to.filter(|t| (0..bits).contains(t)) {
            out[(t / 64) as usize] |= 1 << (t % 64);
        }
    }
    out
}

impl Sema {
    /// The constant of ordinal type `ty` whose ordinal is `n`. A BOOLEAN
    /// other than 0 or 1, which only a CAST forms, keeps its value.
    fn ordinal_const(&self, n: i128, ty: M2TypeId) -> ConstVal {
        match self.types.get(self.types.base_type(ty)).kind {
            M2TypeKind::Char => ConstVal::Char(n as u32),
            M2TypeKind::Boolean if n == 0 || n == 1 => ConstVal::Bool(n != 0),
            _ => ConstVal::Int(n),
        }
    }

    fn round_real(&self, r: F128, ty: M2TypeId) -> F128 {
        round(r, self.types.real_width(ty))
    }

    fn set_const(&self, words: Vec<u64>, ty: M2TypeId) -> ConstVal {
        if self.types.is_wide_set(ty) {
            ConstVal::WideSet(words)
        } else {
            ConstVal::Set(words.first().copied().unwrap_or(0))
        }
    }

    fn aggregate_const(&self, bytes: &[u8], ty: M2TypeId) -> ConstVal {
        match self.types.complex_width(ty) {
            Some(w) if bytes.len() >= 2 * w.bytes() as usize => {
                let n = w.bytes() as usize;
                let part = |i: usize| {
                    let mut b = [0; 16];
                    b[..n].copy_from_slice(&bytes[i..i + n]);
                    F128::from_image(u128::from_le_bytes(b), w.format())
                };
                ConstVal::Complex(part(0), part(n))
            }
            _ if self.types.is_wide_set(ty) => ConstVal::WideSet(
                bytes
                    .chunks(8)
                    .map(|c| {
                        let mut w = [0u8; 8];
                        w[..c.len()].copy_from_slice(c);
                        u64::from_le_bytes(w)
                    })
                    .collect(),
            ),
            _ => ConstVal::Aggregate(bytes.to_vec()),
        }
    }

    /// `n` reduced to the width of `ty`, as a store and reload of a type
    /// without a range check gives it.
    pub(super) fn wrap(&self, n: i128, ty: M2TypeId) -> i128 {
        if self.types.base_type(ty) == self.types.ty_int_lit {
            return n;
        }
        let Some((w, signed)) = self.types.load_width(ty) else {
            return n;
        };
        let bits = w.bits();
        let m = n & ((1i128 << bits) - 1);
        if signed && m >> (bits - 1) != 0 {
            m - (1i128 << bits)
        } else {
            m
        }
    }

    /// `n` when it lies in the range of `ty`; a value outside it is the
    /// error the run time traps on.
    fn fit(&mut self, n: i128, ty: M2TypeId, span: Span) -> Result<i128, NoConst> {
        match self.types.ordinal_bounds(self.types.resolve_opaque(ty)) {
            Some((lo, hi)) if !(lo..=hi).contains(&n) => {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    format!("the constant {n} is outside the type's range {lo}..{hi}"),
                );
                Err(NoConst::Reported)
            }
            Some(_) => Ok(n),
            None => Ok(self.wrap(n, ty)),
        }
    }

    fn fit_real(&mut self, r: F128, ty: M2TypeId, span: Span) -> Folded {
        let r = self.round_real(r, ty);
        if !r.is_finite() {
            self.error(
                ErrorKind::Semantic,
                span,
                "real overflow in constant expression",
            );
            return Err(NoConst::Reported);
        }
        Ok(ConstVal::Real(r))
    }

    fn fold_unary(&mut self, op: TypedUnaryOp, v: ConstVal, ty: M2TypeId, span: Span) -> Folded {
        match (op, v) {
            (TypedUnaryOp::RealNeg, ConstVal::Real(r)) => Ok(ConstVal::Real(-r)),
            (TypedUnaryOp::ComplexNeg, ConstVal::Complex(re, im)) => {
                Ok(ConstVal::Complex(-re, -im))
            }
            (TypedUnaryOp::BoolNot, ConstVal::Bool(b)) => Ok(ConstVal::Bool(!b)),
            (
                TypedUnaryOp::SetComplement | TypedUnaryOp::BitNot,
                v @ (ConstVal::Set(_) | ConstVal::WideSet(_)),
            ) => {
                let (lo, hi, words) = self.types.set_info(ty).ok_or(NoConst::Operand)?;
                let mut out: Vec<u64> = set_words(&v)
                    .unwrap_or_default()
                    .iter()
                    .map(|w| !w)
                    .collect();
                out.resize(words as usize, u64::MAX);
                let n = (hi - lo + 1) as u64;
                if (words == 1 && n < 64) || (words > 1 && !n.is_multiple_of(64)) {
                    let last = out.len() - 1;
                    out[last] &= (1u64 << (n % 64)) - 1;
                }
                Ok(self.set_const(out, ty))
            }
            (TypedUnaryOp::IntNeg, v) => {
                let n = ordinal(&v).ok_or(NoConst::Operand)?;
                self.whole_result(n.checked_neg(), ty, span)
            }
            (TypedUnaryOp::BitNot, v) => {
                let n = ordinal(&v).ok_or(NoConst::Operand)?;
                Ok(self.ordinal_const(self.wrap(!n, ty), ty))
            }
            _ => Err(NoConst::Operand),
        }
    }

    fn whole_result(&mut self, r: Option<i128>, ty: M2TypeId, span: Span) -> Folded {
        let Some(n) = r else {
            self.error(
                ErrorKind::Semantic,
                span,
                "integer overflow in constant expression",
            );
            return Err(NoConst::Reported);
        };
        let n = self.fit(n, ty, span)?;
        Ok(self.ordinal_const(n, ty))
    }

    fn fold_abs(&mut self, v: ConstVal, ty: M2TypeId, span: Span) -> Folded {
        match v {
            ConstVal::Real(r) => Ok(ConstVal::Real(r.abs())),
            ConstVal::Complex(re, im) => {
                let fmt = self.types.real_width(ty).unwrap().format();
                let (re, im) = (re.abs(), im.abs());
                let (mx, mn) = (re.max(im), re.min(im));
                if mx.is_zero() {
                    return Ok(ConstVal::Real(F128::ZERO));
                }
                let ratio = mn.div(mx, fmt);
                let sum = F128::ONE.add(ratio.mul(ratio, fmt), fmt);
                self.fit_real(mx.mul(sum.sqrt(fmt), fmt), ty, span)
            }
            v => {
                let n = ordinal(&v).ok_or(NoConst::Operand)?;
                self.whole_result(n.checked_abs(), ty, span)
            }
        }
    }

    fn fold_binary(
        &mut self,
        op: Op,
        a: &ConstVal,
        b: &ConstVal,
        ty: M2TypeId,
        span: Span,
    ) -> Folded {
        let cmp = |o: core::cmp::Ordering| {
            ConstVal::Bool(match op {
                Op::IntEq | Op::RealEq => o.is_eq(),
                Op::IntNe | Op::RealNe => o.is_ne(),
                Op::IntLt | Op::UIntLt | Op::RealLt => o.is_lt(),
                Op::IntLe | Op::UIntLe | Op::RealLe => o.is_le(),
                Op::IntGt | Op::UIntGt | Op::RealGt => o.is_gt(),
                _ => o.is_ge(),
            })
        };
        match op {
            Op::RealAdd | Op::RealSub | Op::RealMul | Op::RealDiv => {
                let (Some(x), Some(y)) = (real(a), real(b)) else {
                    return Err(NoConst::Operand);
                };
                if op == Op::RealDiv && y.is_zero() {
                    self.error(ErrorKind::Semantic, span, "division by zero in constant");
                    return Err(NoConst::Reported);
                }
                let fmt = self.types.real_width(ty).unwrap().format();
                let r = match op {
                    Op::RealAdd => x.add(y, fmt),
                    Op::RealSub => x.sub(y, fmt),
                    Op::RealMul => x.mul(y, fmt),
                    _ => x.div(y, fmt),
                };
                self.fit_real(r, ty, span)
            }
            Op::RealEq | Op::RealNe | Op::RealLt | Op::RealLe | Op::RealGt | Op::RealGe => {
                let (Some(x), Some(y)) = (real(a), real(b)) else {
                    return Err(NoConst::Operand);
                };
                Ok(match x.compare(y) {
                    Some(o) => cmp(o),
                    None => ConstVal::Bool(op == Op::RealNe),
                })
            }
            Op::ComplexAdd | Op::ComplexSub | Op::ComplexMul | Op::ComplexDiv => {
                self.fold_complex(op, a, b, ty, span)
            }
            Op::ComplexEq | Op::ComplexNe => match (a, b) {
                (ConstVal::Complex(ar, ai), ConstVal::Complex(br, bi)) => {
                    let eq = ar.eq_value(*br) && ai.eq_value(*bi);
                    Ok(ConstVal::Bool(eq == (op == Op::ComplexEq)))
                }
                _ => Err(NoConst::Operand),
            },
            Op::SetUnion
            | Op::SetDiff
            | Op::SetInter
            | Op::SetSymDiff
            | Op::SetEq
            | Op::SetNe
            | Op::SetSubset
            | Op::SetSuperset
            | Op::SetStrictSubset
            | Op::SetStrictSuperset => {
                let (Some(x), Some(y)) = (set_words(a), set_words(b)) else {
                    return Err(NoConst::Operand);
                };
                Ok(self.fold_set_op(op, &x, &y, ty))
            }
            Op::SetIn { low, high } => {
                let (Some(x), Some(words)) = (ordinal(a), set_words(b)) else {
                    return Err(NoConst::Operand);
                };
                let i = x - low;
                let bit = (0..=high - low).contains(&i)
                    && words
                        .get((i / 64) as usize)
                        .is_some_and(|w| w >> (i % 64) & 1 != 0);
                Ok(ConstVal::Bool(bit))
            }
            Op::BoolAnd | Op::BoolOr => match (a, b) {
                (ConstVal::Bool(x), ConstVal::Bool(y)) => {
                    Ok(ConstVal::Bool(if op == Op::BoolAnd {
                        *x && *y
                    } else {
                        *x || *y
                    }))
                }
                _ => Err(NoConst::Operand),
            },
            Op::IntEq
            | Op::IntNe
            | Op::IntLt
            | Op::IntLe
            | Op::IntGt
            | Op::IntGe
            | Op::UIntLt
            | Op::UIntLe
            | Op::UIntGt
            | Op::UIntGe => {
                let scalar = |v: &ConstVal| match v {
                    ConstVal::Nil => Some(0),
                    ConstVal::Set(bits) => Some(i128::from(*bits)),
                    v => ordinal(v),
                };
                let (Some(x), Some(y)) = (scalar(a), scalar(b)) else {
                    return Err(NoConst::Operand);
                };
                Ok(cmp(x.cmp(&y)))
            }
            _ => {
                let (Some(x), Some(y)) = (ordinal(a), ordinal(b)) else {
                    return Err(NoConst::Operand);
                };
                self.fold_whole(op, x, y, ty, span)
            }
        }
    }

    fn fold_whole(&mut self, op: Op, x: i128, y: i128, ty: M2TypeId, span: Span) -> Folded {
        if y == 0
            && matches!(
                op,
                Op::IntDivFloor
                    | Op::IntDivTrunc
                    | Op::UIntDiv
                    | Op::IntModFloor
                    | Op::IntRem
                    | Op::UIntMod
            )
        {
            let msg = match op {
                Op::IntModFloor | Op::UIntMod => "modulo by zero in constant",
                Op::IntRem => "remainder by zero in constant",
                _ => "division by zero in constant",
            };
            self.error(ErrorKind::Semantic, span, msg);
            return Err(NoConst::Reported);
        }
        // GNU Modula-2 folds unsigned arithmetic at the operand width.
        // A LONGCARD product can exceed i128 before the low bits are taken.
        if self.dialect.gm2()
            && matches!(
                self.types.get(ty).kind,
                M2TypeKind::Char | M2TypeKind::Int { signed: false, .. }
            )
        {
            let n = match op {
                Op::IntAdd => Some(x.wrapping_add(y)),
                Op::IntSub => Some(x.wrapping_sub(y)),
                Op::IntMul => Some(x.wrapping_mul(y)),
                _ => None,
            };
            if let Some(n) = n {
                return Ok(self.ordinal_const(self.wrap(n, ty), ty));
            }
        }
        let r = match op {
            Op::IntAdd => x.checked_add(y),
            Op::IntSub => x.checked_sub(y),
            Op::IntMul => x.checked_mul(y),
            Op::BitAnd => Some(x & y),
            Op::BitOr => Some(x | y),
            Op::BitXor => Some(x ^ y),
            Op::IntDivFloor => floor_div_mod(x, y).map(|(q, _)| q),
            Op::IntModFloor => floor_div_mod(x, y).map(|(_, r)| r),
            Op::IntDivTrunc | Op::UIntDiv => x.checked_div(y),
            Op::IntRem | Op::UIntMod => x.checked_rem(y),
            _ => return Err(NoConst::Operand),
        };
        self.whole_result(r, ty, span)
    }

    fn fold_complex(
        &mut self,
        op: Op,
        a: &ConstVal,
        b: &ConstVal,
        ty: M2TypeId,
        span: Span,
    ) -> Folded {
        let (&ConstVal::Complex(ar, ai), &ConstVal::Complex(br, bi)) = (a, b) else {
            return Err(NoConst::Operand);
        };
        let f = self.types.complex_width(ty).unwrap().format();
        let (re, im) = match op {
            Op::ComplexAdd => (ar.add(br, f), ai.add(bi, f)),
            Op::ComplexSub => (ar.sub(br, f), ai.sub(bi, f)),
            Op::ComplexMul => (
                ar.mul(br, f).sub(ai.mul(bi, f), f),
                ar.mul(bi, f).add(ai.mul(br, f), f),
            ),
            Op::ComplexDiv => {
                if br.is_zero() && bi.is_zero() {
                    self.error(ErrorKind::Semantic, span, "division by zero in constant");
                    return Err(NoConst::Reported);
                }
                if br.abs().compare(bi.abs()).is_some_and(|c| c.is_ge()) {
                    let q = bi.div(br, f);
                    let d = br.add(bi.mul(q, f), f);
                    (
                        ar.add(ai.mul(q, f), f).div(d, f),
                        ai.sub(ar.mul(q, f), f).div(d, f),
                    )
                } else {
                    let q = br.div(bi, f);
                    let d = bi.add(br.mul(q, f), f);
                    (
                        ar.mul(q, f).add(ai, f).div(d, f),
                        ai.mul(q, f).sub(ar, f).div(d, f),
                    )
                }
            }
            _ => unreachable!("expected complex arithmetic"),
        };
        if !re.is_finite() || !im.is_finite() {
            self.error(
                ErrorKind::Semantic,
                span,
                "complex overflow in constant expression",
            );
            return Err(NoConst::Reported);
        }
        Ok(ConstVal::Complex(re, im))
    }

    fn fold_set_op(&self, op: Op, x: &[u64], y: &[u64], ty: M2TypeId) -> ConstVal {
        let n = x.len().max(y.len());
        let at = |s: &[u64], i: usize| s.get(i).copied().unwrap_or(0);
        let words = |f: &dyn Fn(u64, u64) -> u64| -> Vec<u64> {
            (0..n).map(|i| f(at(x, i), at(y, i))).collect()
        };
        let all = |f: &dyn Fn(u64, u64) -> bool| (0..n).all(|i| f(at(x, i), at(y, i)));
        let subset = || all(&|a, b| a & !b == 0);
        let superset = || all(&|a, b| b & !a == 0);
        let equal = || all(&|a, b| a == b);
        match op {
            Op::SetUnion => self.set_const(words(&|a, b| a | b), ty),
            Op::SetDiff => self.set_const(words(&|a, b| a & !b), ty),
            Op::SetInter => self.set_const(words(&|a, b| a & b), ty),
            Op::SetSymDiff => self.set_const(words(&|a, b| a ^ b), ty),
            Op::SetEq => ConstVal::Bool(equal()),
            Op::SetNe => ConstVal::Bool(!equal()),
            Op::SetSubset => ConstVal::Bool(subset()),
            Op::SetSuperset => ConstVal::Bool(superset()),
            Op::SetStrictSubset => ConstVal::Bool(subset() && !equal()),
            Op::SetStrictSuperset => ConstVal::Bool(superset() && !equal()),
            _ => unreachable!("expected a set operation"),
        }
    }

    fn fold_set_ctor(&mut self, elements: &[TypedSetElem], ty: M2TypeId) -> Folded {
        let (lo, hi, words) = self.types.set_info(ty).ok_or(NoConst::Operand)?;
        let mut out = vec![0u64; words.max(1) as usize];
        for el in elements {
            let (a, b) = match el {
                TypedSetElem::Single(e) => (e, e),
                TypedSetElem::Range(a, b) => (a, b),
            };
            let (va, vb) = (self.fold(a)?, self.fold(b)?);
            let (Some(first), Some(last)) = (ordinal(&va), ordinal(&vb)) else {
                return Err(NoConst::Operand);
            };
            if first > last {
                continue;
            }
            for (v, e) in [(first, a), (last, b)] {
                if !(lo..=hi).contains(&v) {
                    self.error(
                        ErrorKind::Semantic,
                        e.span,
                        format!("the set element {v} is outside the set's range {lo}..{hi}"),
                    );
                    return Err(NoConst::Reported);
                }
            }
            for i in (first - lo)..=(last - lo) {
                out[(i / 64) as usize] |= 1 << (i % 64);
            }
        }
        Ok(self.set_const(out, ty))
    }

    fn fold_convert(&mut self, v: ConstVal, from: M2TypeId, to: M2TypeId, span: Span) -> Folded {
        let to_real = self.types.real_width(to);
        match (v, to_real) {
            (ConstVal::Real(r), Some(w)) => {
                let fw = self.types.real_width(from).unwrap_or(w);
                if w.bytes() < fw.bytes() {
                    self.fit_real(r, to, span)
                } else {
                    Ok(ConstVal::Real(r))
                }
            }
            (ConstVal::Complex(re, im), None) if self.types.is_complex(to) => {
                let w = self.types.complex_width(to);
                Ok(ConstVal::Complex(round(re, w), round(im, w)))
            }
            (ConstVal::Real(r), None) => {
                if !r.is_finite() {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        "non-finite real in constant conversion",
                    );
                    return Err(NoConst::Reported);
                }
                let value =
                    r.to_big()
                        .and_then(|i| i.to_i128())
                        .unwrap_or(if r.is_sign_negative() {
                            i128::MIN
                        } else {
                            i128::MAX
                        });
                let n = self.fit(value, to, span)?;
                Ok(self.ordinal_const(n, to))
            }
            (ConstVal::Set(bits), None) => {
                Ok(self.ordinal_const(self.wrap(i128::from(bits), to), to))
            }
            (ConstVal::Char(c), None) if self.types.is_structured(to) => {
                let mut buf = vec![0; self.types.get(self.types.resolve_opaque(to)).size as usize];
                if let Some(b) = buf.first_mut() {
                    *b = c as u8;
                }
                Ok(ConstVal::Aggregate(buf))
            }
            (v, w) => {
                let n = ordinal(&v).ok_or(NoConst::Operand)?;
                match w {
                    Some(w) => Ok(ConstVal::Real(F128::from_i128(n, w.format()))),
                    None => {
                        let n = self.fit(n, to, span)?;
                        Ok(self.ordinal_const(n, to))
                    }
                }
            }
        }
    }

    /// SYSTEM.CAST and a type transfer: the bytes of `v` as a `from`, read
    /// back as a `to`, as the run time stores and reloads them.
    fn fold_bitcast(&mut self, v: &ConstVal, from: M2TypeId, to: M2TypeId) -> Folded {
        let size = |t: M2TypeId| self.types.get(self.types.resolve_opaque(t)).size as usize;
        let (from_size, to_size) = (size(from), size(to));
        let mut buf = vec![0u8; from_size.max(to_size).max(8)];
        self.write_const(&mut buf, 0, from, v)?;
        buf[from_size..].fill(0);
        buf.truncate(to_size);
        let to_res = self.types.resolve_opaque(to);
        let word = |b: &[u8]| {
            let mut w = [0u8; 16];
            let n = b.len().min(16);
            w[..n].copy_from_slice(&b[..n]);
            i128::from_le_bytes(w)
        };
        match self.types.get(self.types.base_type(to_res)).kind {
            M2TypeKind::Real(w) => Ok(ConstVal::Real(F128::from_image(
                word(&buf) as u128,
                w.format(),
            ))),
            M2TypeKind::Complex(_) | M2TypeKind::Array { .. } | M2TypeKind::Record { .. } => {
                Ok(self.aggregate_const(&buf, to))
            }
            M2TypeKind::Set { words: 1, .. } => Ok(ConstVal::Set(word(&buf) as u64)),
            M2TypeKind::Set { .. } => Ok(self.aggregate_const(&buf, to)),
            M2TypeKind::Pointer { .. } | M2TypeKind::Address | M2TypeKind::Opaque { .. }
                if buf.iter().all(|&b| b == 0) =>
            {
                Ok(ConstVal::Nil)
            }
            _ => Ok(self.ordinal_const(self.wrap(word(&buf), to), to)),
        }
    }

    /// Store `v`, a value of type `ty`, at `offset` in `buf` as the run time
    /// lays it out.
    fn write_const(
        &mut self,
        buf: &mut [u8],
        offset: usize,
        ty: M2TypeId,
        v: &ConstVal,
    ) -> Result<(), NoConst> {
        let res = self.types.resolve_opaque(ty);
        let size = self.types.get(res).size as usize;
        let bytes: Vec<u8> = match (&self.types.get(self.types.base_type(res)).kind, v) {
            (M2TypeKind::Real(_) | M2TypeKind::RealLit, ConstVal::Real(r)) => {
                let w = self.types.real_width(res).unwrap();
                r.image(w.format()).to_le_bytes().to_vec()
            }
            (M2TypeKind::Complex(w), ConstVal::Complex(re, im)) => w.complex_bytes(*re, *im),
            (_, ConstVal::Set(bits)) => bits.to_le_bytes().to_vec(),
            (_, ConstVal::WideSet(words)) => words.iter().flat_map(|w| w.to_le_bytes()).collect(),
            (_, ConstVal::Nil) => Vec::new(),
            (_, ConstVal::String(s) | ConstVal::Aggregate(s)) => s.clone(),
            (_, v) => match ordinal(v) {
                Some(n) => n.to_le_bytes().to_vec(),
                None => return Err(NoConst::Operand),
            },
        };
        let end = (offset + size).min(buf.len());
        let n = bytes.len().min(end.saturating_sub(offset));
        buf[offset..offset + n].copy_from_slice(&bytes[..n]);
        buf[offset + n..end].fill(0);
        Ok(())
    }
}
