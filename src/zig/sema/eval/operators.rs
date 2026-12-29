//! Compile-time scalar and vector operators, equality, and comparisons.

use super::super::comptime_val::*;
use super::super::{EvalSite, Peer, Sema};
use super::{EvalFlow, EvalFrame, EvalLoc, cat_sentinel, exact_small};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::{F128, Format};
use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

impl Sema {
    pub(in crate::zig::sema) fn check_negation(
        &mut self,
        file: FileId,
        at: Span,
        ty: TypeId,
    ) -> bool {
        let elem = self.types.scalar_type(ty);
        if elem == TypeId::COMPTIME_INT
            || self.types.is_float(elem)
            || matches!(self.types.int_info(elem), Some((true, _)))
        {
            return true;
        }
        let tn = self.types.type_name(ty);
        self.err(file, at, format!("negation of type `{tn}`"));
        false
    }

    pub(in crate::zig::sema) fn eval_unary_val(
        &mut self,
        file: FileId,
        span: Span,
        op: UnaryOp,
        val: TypedComptime,
    ) -> EvalFlow {
        if op == UnaryOp::Neg && !self.check_negation(file, span, val.ty) {
            return EvalFlow::Err;
        }
        let is_vector = matches!(self.types.get(val.ty), TypeKind::Vector(_));
        if matches!(val.val, ComptimeVal::RuntimeValue) {
            let res_ty = if op == UnaryOp::Not && !is_vector {
                TypeId::BOOL
            } else {
                val.ty
            };
            return EvalFlow::Value(TypedComptime::new(res_ty, ComptimeVal::RuntimeValue));
        }
        if let (TypeKind::Vector(vt), ComptimeVal::Vector(elems)) =
            (self.types.get(val.ty), &val.val)
            && op != UnaryOp::AddrOf
        {
            return self.eval_unary_lanes(file, span, op, (vt.len, vt.child), elems.to_vec());
        }
        match op {
            UnaryOp::Not => match val.val.as_bool() {
                Some(b) => EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(!b))),
                None => EvalFlow::Err,
            },
            UnaryOp::Neg | UnaryOp::NegWrap => match val.val {
                ComptimeVal::Int(_) | ComptimeVal::BigInt(_) => {
                    let Some(v) = int_value(&self.types, &val.val, val.ty).map(|v| v.neg()) else {
                        return EvalFlow::Err;
                    };
                    match int_of_type(&self.types, &v, val.ty, op == UnaryOp::NegWrap) {
                        Some(r) => EvalFlow::Value(TypedComptime::new(val.ty, r)),
                        None => {
                            self.int_overflow(file, span, val.ty, &v);
                            EvalFlow::Err
                        }
                    }
                }
                ComptimeVal::Float(f) => {
                    EvalFlow::Value(TypedComptime::new(val.ty, ComptimeVal::Float(-f)))
                }
                _ => EvalFlow::Err,
            },
            UnaryOp::BitNot => match val.val {
                ComptimeVal::Bool(b) => {
                    EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(!b)))
                }
                ComptimeVal::Int(i) if self.types.int_info(val.ty).is_none_or(|t| t.1 <= 128) => {
                    let r = if let Some((signed, bits)) = self.types.int_info(val.ty) {
                        wrap_int(!i, signed, bits)
                    } else {
                        !i
                    };
                    EvalFlow::Value(TypedComptime::new(val.ty, ComptimeVal::Int(r)))
                }
                ComptimeVal::Int(_) | ComptimeVal::BigInt(_) => {
                    let v = int_value(&self.types, &val.val, val.ty);
                    match v.and_then(|v| int_of_type(&self.types, &v.not(), val.ty, true)) {
                        Some(r) => EvalFlow::Value(TypedComptime::new(val.ty, r)),
                        None => EvalFlow::Err,
                    }
                }
                _ => EvalFlow::Err,
            },
            UnaryOp::AddrOf => EvalFlow::Err,
        }
    }

    /// `op` of the vector `elems` of `len` lanes of `child`, each lane by the
    /// scalar rule; an undefined lane stays undefined, as in Zig's `zirBitNot`
    /// and `zirNegate`.
    fn eval_unary_lanes(
        &mut self,
        file: FileId,
        span: Span,
        op: UnaryOp,
        (len, child): (u32, TypeId),
        elems: Vec<ComptimeVal>,
    ) -> EvalFlow {
        let mut elem_ty = if op == UnaryOp::Not {
            TypeId::BOOL
        } else {
            child
        };
        let mut out = Vec::with_capacity(elems.len());
        for e in elems {
            if matches!(e, ComptimeVal::Undef) {
                out.push(e);
                continue;
            }
            match self.eval_unary_val(file, span, op, TypedComptime::new(child, e)) {
                EvalFlow::Value(v) => {
                    elem_ty = v.ty;
                    out.push(v.val);
                }
                other => return other,
            }
        }
        let ty = self.types.intern_vector(len, elem_ty);
        EvalFlow::Value(TypedComptime::new(ty, ComptimeVal::Vector(out.into())))
    }

    /// A known count can fit `Log2Int` and still reach the bit width of a
    /// non-power-of-two integer, even when the shifted value is runtime-known.
    pub(in crate::zig::sema) fn check_builtin_shift(
        &mut self,
        file: FileId,
        at: Span,
        ty: TypeId,
        count: &ComptimeVal,
    ) -> bool {
        let elem = self.types.scalar_type(ty);
        let mut valid = |v: &ComptimeVal| match v {
            ComptimeVal::Int(n) => self.check_shift(file, at, *n, elem),
            _ => true,
        };
        match count {
            ComptimeVal::Vector(lanes) => lanes.iter().all(valid),
            _ => valid(count),
        }
    }

    /// Reports a shift Zig rejects at comptime: a negative amount, or an
    /// nonzero amount at or above the width of a sized operand.
    fn check_shift(&mut self, file: FileId, span: Span, y: i128, ty: TypeId) -> bool {
        if y < 0 {
            self.err(file, span, format!("shift by negative amount `{y}`"));
            return false;
        }
        match self.types.int_info(ty) {
            Some((_, bits)) if y >= i128::from(bits.max(1)) => {
                self.shift_too_large(file, span, &y, ty);
                false
            }
            _ => true,
        }
    }

    fn shift_too_large(
        &mut self,
        file: FileId,
        span: Span,
        y: &dyn core::fmt::Display,
        ty: TypeId,
    ) {
        let name = self.types.type_name(ty);
        let msg = format!("shift amount `{y}` is too large for operand type `{name}`");
        self.err(file, span, msg);
    }

    pub(super) fn eval_binary_expr(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        op: BinaryOp,
        lhs_expr: ExprId,
        rhs_expr: ExprId,
        rl: &EvalLoc,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        // Short-circuit operators first.
        match op {
            BinaryOp::And | BinaryOp::Or => {
                // The value that decides the result: `false` for `and`, `true` for `or`.
                let decides = op == BinaryOp::Or;
                let bool_val = |v| EvalFlow::Value(TypedComptime::new(TypeId::BOOL, v));
                let lv = match self.eval_expr_flow(file, cid, frame, lhs_expr, Some(TypeId::BOOL)) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                if matches!(lv.val, ComptimeVal::RuntimeValue) {
                    // A comptime-known right operand that decides the result
                    // makes it comptime-known, as Zig's `zirBoolBr` does.
                    let cp = self.begin_speculation();
                    let rv = self.eval_expr_flow(file, cid, frame, rhs_expr, Some(TypeId::BOOL));
                    let known = match rv {
                        EvalFlow::Value(v) => v.val.as_bool().filter(|&b| b == decides),
                        _ => None,
                    }
                    .filter(|_| !self.reported_since(cp) && !self.heap.speculation_wrote());
                    self.end_speculation(cp, known.is_some());
                    return bool_val(known.map_or(ComptimeVal::RuntimeValue, ComptimeVal::Bool));
                }
                let lspan = self.expr_span(file, lhs_expr);
                let Some(lb) = self.comptime_cond(file, lspan, &lv) else {
                    return EvalFlow::Err;
                };
                if lb == decides {
                    return bool_val(ComptimeVal::Bool(lb));
                }
                let rv = match self.eval_expr_flow(file, cid, frame, rhs_expr, Some(TypeId::BOOL)) {
                    EvalFlow::Value(v) => v,
                    other => return other,
                };
                if matches!(rv.val, ComptimeVal::RuntimeValue) {
                    return bool_val(ComptimeVal::RuntimeValue);
                }
                let rspan = self.expr_span(file, rhs_expr);
                return match self.comptime_cond(file, rspan, &rv) {
                    Some(b) => bool_val(ComptimeVal::Bool(b)),
                    None => EvalFlow::Err,
                };
            }
            BinaryOp::Orelse => {
                let lv = match self.eval_expr_flow(file, cid, frame, lhs_expr, None) {
                    EvalFlow::Value(v) => self.null_tested(v),
                    other => return other,
                };
                let lv = self.c_pointer_optional(lv);
                let inner_ty = match self.types.get(lv.ty) {
                    TypeKind::Optional(c) => Some(*c),
                    TypeKind::Null => None,
                    _ => Some(lv.ty),
                };
                let payload_ty = inner_ty.unwrap_or(lv.ty);
                return match lv.val {
                    ComptimeVal::Optional(Some(inner)) => {
                        self.give(file, span, TypedComptime::new(payload_ty, *inner), rl)
                    }
                    // The handler of a comptime-known null keeps its own type.
                    ComptimeVal::Optional(None) | ComptimeVal::Null => {
                        self.eval_flow_in(file, cid, frame, rhs_expr, rl, false)
                    }
                    ComptimeVal::RuntimeValue if frame.mode.type_only => {
                        let payload = (lhs_expr, payload_ty);
                        self.typeof_handled((file, cid), frame, payload, None, rhs_expr, rl)
                    }
                    ComptimeVal::RuntimeValue => {
                        let v = TypedComptime::new(payload_ty, ComptimeVal::RuntimeValue);
                        self.give(file, span, v, rl)
                    }
                    _ => self.give(file, span, lv, rl),
                };
            }
            _ => {}
        }

        let lv = match self.eval_expr_flow(file, cid, frame, lhs_expr, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        // The amount of `<<` and `>>` has the result type `Log2Int(@TypeOf(lhs))`.
        let shift = matches!(op, BinaryOp::Shl | BinaryOp::Shr);
        let amount_ty = shift.then(|| self.types.log2_int_type(lv.ty)).flatten();
        let right = if op == BinaryOp::ArrayMul {
            self.eval_usize_operand(file, cid, frame, rhs_expr)
        } else {
            self.eval_expr_flow(file, cid, frame, rhs_expr, amount_ty)
        };
        let rv = match right {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let at = [lhs_expr, rhs_expr].map(|e| self.expr_span(file, e));
        self.eval_binary_at(file, (span, at), op, lv, rv)
    }

    /// The comparison of a run-time integer with an integer constant that
    /// every value of the run-time operand's type gives, as Zig's
    /// `compareIntsOnlyPossibleResult` decides it.
    pub(in crate::zig::sema) fn cmp_over_type(
        &self,
        op: BinaryOp,
        lv: &TypedComptime,
        rv: &TypedComptime,
    ) -> Option<bool> {
        // A comparison decided for the entire range never reads an
        // undefined operand. Its type is enough, just like a runtime one.
        let unknown = |v: &ComptimeVal| matches!(v, ComptimeVal::RuntimeValue | ComptimeVal::Undef);
        let (c, other_ty, c_left) = match (unknown(&lv.val), unknown(&rv.val)) {
            (true, false) => (rv, lv.ty, false),
            (false, true) => (lv, rv.ty, true),
            _ => return None,
        };
        let holds: fn(Ordering) -> bool = match op {
            BinaryOp::Eq => |o| o.is_eq(),
            BinaryOp::Ne => |o| o.is_ne(),
            BinaryOp::Lt => |o| o.is_lt(),
            BinaryOp::Le => |o| o.is_le(),
            BinaryOp::Gt => |o| o.is_gt(),
            BinaryOp::Ge => |o| o.is_ge(),
            _ => return None,
        };
        known_number_comparison(&self.types, c, c_left, other_ty, op == BinaryOp::Ne, holds)
    }

    /// A signed division needs an explicit rounding direction once either
    /// operand is unknown. Remainder needs a sign rule only if an original
    /// operand can be negative, even when its peer is signed.
    pub(in crate::zig::sema) fn check_runtime_division(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        operands: [(TypeId, Option<&ComptimeVal>); 2],
        peer: TypeId,
    ) -> bool {
        if !matches!(op, BinaryOp::Div | BinaryOp::Rem) {
            return true;
        }
        let scalar = self.types.scalar_type(peer);
        let signed = matches!(self.types.int_info(scalar), Some((true, _)));
        if !(signed || op == BinaryOp::Rem && self.types.is_float(scalar)) {
            return true;
        }
        if op == BinaryOp::Rem {
            let nonnegative = |v: &ComptimeVal| match v {
                ComptimeVal::Int(x) => *x >= 0,
                ComptimeVal::BigInt(x) => !x.is_neg(),
                ComptimeVal::Float(x) => x.compare(F128::ZERO).is_some_and(Ordering::is_ge),
                _ => false,
            };
            if operands.into_iter().all(|(ty, value)| {
                let elem = self.types.scalar_type(ty);
                matches!(self.types.int_info(elem), Some((false, _)))
                    || match value {
                        Some(ComptimeVal::Vector(lanes)) => lanes.iter().all(nonnegative),
                        Some(v) => nonnegative(v),
                        None => false,
                    }
            }) {
                return true;
            }
        }
        self.report_division(file, span, op, (operands[0].0, operands[1].0));
        false
    }

    fn report_division(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        (left, right): (TypeId, TypeId),
    ) {
        let l = self.types.type_name(left);
        let r = self.types.type_name(right);
        let msg = match op {
            BinaryOp::Div => format!(
                "division with `{l}` and `{r}`: signed integers must use @divTrunc, @divFloor, or @divExact"
            ),
            _ => format!(
                "remainder division with `{l}` and `{r}`: signed integers and floats must use @rem or @mod"
            ),
        };
        self.err(file, span, msg);
    }

    /// What Zig says of the operand types `l` and `r` of `op` before it looks
    /// for the type of both, in `analyzeArithmetic` and `zirCmpEq`.
    pub(in crate::zig::sema) fn operand_fault(
        &self,
        op: BinaryOp,
        l: TypeId,
        r: TypeId,
    ) -> Option<String> {
        let t = &self.types;
        let size = |ty| match t.get(ty) {
            TypeKind::Pointer(p) => Some(p.size),
            _ => None,
        };
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            let other = match (l == TypeId::NULL, r == TypeId::NULL) {
                (true, false) => r,
                (false, true) => l,
                _ => return None,
            };
            let nullable = matches!(t.get(other), TypeKind::Optional(_) | TypeKind::Undefined)
                || matches!(size(other), Some(PtrSize::C));
            let name = t.type_name(other);
            return (!nullable).then(|| format!("comparison of `{name}` with null"));
        }
        if !op.is_arithmetic() {
            return None;
        }
        let offset = matches!(op, BinaryOp::Add | BinaryOp::Sub);
        match (size(l)?, size(r)) {
            (PtrSize::Slice, Some(_)) | (_, Some(PtrSize::Slice)) => None,
            (_, Some(_)) if op == BinaryOp::Sub => None,
            (_, Some(_)) => Some("invalid pointer-pointer arithmetic operator".into()),
            (PtrSize::Many | PtrSize::C, None) if offset => None,
            (PtrSize::Many | PtrSize::C, None) => {
                Some("invalid pointer-integer arithmetic operator".into())
            }
            (PtrSize::One | PtrSize::Slice, None) => {
                let (l, r) = (t.type_name(l), t.type_name(r));
                Some(format!("incompatible types: `{l}` and `{r}`"))
            }
        }
    }

    /// What Zig says of the operands of the types `l` and `r` of `op`, whose
    /// common type is `peer`, in `checkArithmeticOp`, `zirBitwise`, and
    /// `analyzeCmp`.
    pub(in crate::zig::sema) fn peer_fault(
        &self,
        op: BinaryOp,
        (l, r): (TypeId, TypeId),
        peer: TypeId,
    ) -> Option<String> {
        let t = &self.types;
        let scalar = t.scalar_type(peer);
        let (is_int, is_float) = (t.is_int(scalar), t.is_float(scalar));
        let is_plain = matches!(
            op,
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem
        );
        let kind = match op {
            _ if peer == TypeId::NORETURN || peer == TypeId::UNDEFINED => return None,
            _ if op.is_arithmetic() && !(is_int || is_float && is_plain) => "",
            BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor
                if !(is_int || scalar == TypeId::BOOL) =>
            {
                "bitwise "
            }
            BinaryOp::Eq | BinaryOp::Ne if !t.equality_comparable(peer) => {
                return Some(self.not_comparable(op, peer));
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                if !(is_int
                    || is_float
                    || matches!(t.get(peer), TypeKind::Pointer(p) if p.size == PtrSize::C)) =>
            {
                return Some(self.not_comparable(op, peer));
            }
            _ => return None,
        };
        let (l, r) = (t.type_name(l), t.type_name(r));
        Some(format!(
            "invalid operands to binary {kind}expression: `{l}` and `{r}`"
        ))
    }

    fn not_comparable(&self, op: BinaryOp, ty: TypeId) -> String {
        let symbol = match op {
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            _ => ">=",
        };
        let name = self.types.type_name(ty);
        format!("operator {symbol} not allowed for type `{name}`")
    }

    /// Whether the operands `l` and `r` take `op`; an error says why not.
    fn check_operands(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        l: &TypedComptime,
        r: &TypedComptime,
    ) -> bool {
        let t = &self.types;
        let number = |ty| t.is_int(ty) || t.is_float(ty);
        let is_bitwise = matches!(op, BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor);
        let is_equality = matches!(op, BinaryOp::Eq | BinaryOp::Ne);
        let is_order = matches!(
            op,
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        if t.is_int(l.ty) && t.is_int(r.ty)
            || (is_equality || is_order) && number(l.ty) && number(r.ty)
            || !(op.is_arithmetic() || is_bitwise || is_equality || is_order)
        {
            return true;
        }
        if let Some(msg) = self.operand_fault(op, l.ty, r.ty) {
            self.err(file, span, msg);
            return false;
        }
        let t = &self.types;
        let is_pointer = |ty| matches!(t.get(ty), TypeKind::Pointer(p) if p.size != PtrSize::Slice);
        let is_vector = |ty| matches!(t.get(ty), TypeKind::Vector(_));
        // Those that Zig compares, or offsets, without a common type.
        let apart = match (t.get(l.ty), t.get(r.ty)) {
            _ if op.is_arithmetic() && is_pointer(l.ty) => true,
            _ if is_vector(l.ty) != is_vector(r.ty) => true,
            (TypeKind::Null | TypeKind::Undefined, _)
            | (_, TypeKind::Null | TypeKind::Undefined) => true,
            (TypeKind::Union(_), TypeKind::Enum(_) | TypeKind::EnumLiteral)
            | (TypeKind::Enum(_) | TypeKind::EnumLiteral, TypeKind::Union(_)) => is_equality,
            (
                TypeKind::ErrorSet(_) | TypeKind::AnyError | TypeKind::ErrorUnion { .. },
                TypeKind::ErrorSet(_) | TypeKind::AnyError,
            )
            | (TypeKind::ErrorSet(_) | TypeKind::AnyError, TypeKind::ErrorUnion { .. }) => {
                is_equality
            }
            _ => false,
        };
        if apart {
            return true;
        }
        let cp = self.checkpoint();
        let peer = self.peer_type_at(file, span, Peer::valued(l, None), Peer::valued(r, None));
        if self.reported_since(cp) {
            return false;
        }
        match self.peer_fault(op, (l.ty, r.ty), peer) {
            Some(msg) => {
                self.err(file, span, msg);
                false
            }
            None => true,
        }
    }

    /// `lv op rv` over comptime values, for every operator but the
    /// short-circuiting ones and `orelse`.
    pub(crate) fn eval_binary_values(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        lv: TypedComptime,
        rv: TypedComptime,
    ) -> EvalFlow {
        self.eval_binary_at(file, (span, [span; 2]), op, lv, rv)
    }

    /// The numbers `l` and `r` at `at` coerced to the type of both, as Zig
    /// does before it computes anything. `None` when one does not fit, which
    /// is reported.
    pub(in crate::zig::sema) fn coerce_operands(
        &mut self,
        file: FileId,
        at: [Span; 2],
        l: TypedComptime,
        r: TypedComptime,
    ) -> Option<(TypedComptime, TypedComptime)> {
        let number = |ty| {
            let t = self.types.scalar_type(ty);
            self.types.is_int(t) || self.types.is_float(t)
        };
        if l.ty == r.ty || !(number(l.ty) && number(r.ty)) {
            return Some((l, r));
        }
        let cp = self.checkpoint();
        let peers = (Peer::valued(&l, Some(at[0])), Peer::valued(&r, Some(at[1])));
        let ty = self.peer_type_at(file, at[1], peers.0, peers.1);
        let l = self.coerce_comptime(file, at[0], l, ty);
        let r = self.coerce_comptime(file, at[1], r, ty);
        (!self.reported_since(cp)).then_some((l, r))
    }

    /// `eval_binary_values` for the operator at `span` with operands at `at`.
    fn eval_binary_at(
        &mut self,
        file: FileId,
        (span, at): (Span, [Span; 2]),
        op: BinaryOp,
        lv: TypedComptime,
        rv: TypedComptime,
    ) -> EvalFlow {
        if !self.check_operands(file, span, op, &lv, &rv) {
            return EvalFlow::Err;
        }
        let (mut lv, mut rv) = (lv, rv);
        if op.is_arithmetic() || matches!(op, BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor)
        {
            let Some((l, r)) = self.coerce_operands(file, at, lv.clone(), rv.clone()) else {
                return EvalFlow::Err;
            };
            // The rules for a division look at the types that run-time operands have.
            let unknown = |v: &TypedComptime| matches!(v.val, ComptimeVal::RuntimeValue);
            if !(unknown(&lv) || unknown(&rv)) {
                (lv, rv) = (l, r);
            }
        }
        let (mut lv, mut rv) = match op {
            BinaryOp::Eq | BinaryOp::Ne => (self.null_tested(lv), self.null_tested(rv)),
            _ => (lv, rv),
        };
        if let Some(b) = self.cmp_over_type(op, &lv, &rv) {
            return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(b)));
        }
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
            && (lv.ty == TypeId::UNDEFINED || rv.ty == TypeId::UNDEFINED)
        {
            return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Undef));
        }
        if matches!(lv.val, ComptimeVal::RuntimeValue)
            || matches!(rv.val, ComptimeVal::RuntimeValue)
        {
            let res_ty = if matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
            ) {
                match self.types.get(lv.ty) {
                    TypeKind::Vector(v) => {
                        let len = v.len;
                        self.types.intern_vector(len, TypeId::BOOL)
                    }
                    _ => TypeId::BOOL,
                }
            } else if matches!(op, BinaryOp::Shl | BinaryOp::ShlSat | BinaryOp::Shr) {
                lv.ty
            } else if op == BinaryOp::Sub
                && self.is_non_slice_ptr(lv.ty)
                && self.is_non_slice_ptr(rv.ty)
            {
                TypeId::USIZE
            } else if matches!(op, BinaryOp::Add | BinaryOp::Sub) && self.is_non_slice_ptr(lv.ty) {
                let index = rv.val.as_int().and_then(|v| u64::try_from(v).ok());
                self.ensure_pointee_layout(lv.ty);
                self.types.offset_ptr(lv.ty, index)
            } else {
                self.peer_type_at(file, span, Peer::valued(&lv, None), Peer::valued(&rv, None))
            };
            let operands = [(lv.ty, Some(&lv.val)), (rv.ty, Some(&rv.val))];
            if !self.check_runtime_division(file, span, op, operands, res_ty) {
                return EvalFlow::Err;
            }
            return EvalFlow::Value(TypedComptime::new(res_ty, ComptimeVal::RuntimeValue));
        }
        if let Some(flow) = self.eval_vector_binary(file, span, op, &lv, &rv) {
            return flow;
        }
        if op == BinaryOp::Sub && self.is_non_slice_ptr(lv.ty) && self.is_non_slice_ptr(rv.ty) {
            return self.eval_ptr_diff(file, span, &lv, &rv);
        }
        if matches!(op, BinaryOp::Add | BinaryOp::Sub)
            && let TypeKind::Pointer(p) = self.types.get(lv.ty)
            && matches!(p.size, PtrSize::Many | PtrSize::C)
        {
            let elem = p.child;
            let n = self
                .checked_integer(file, span, rv, TypeId::USIZE)
                .and_then(|v| v.as_int())
                .map(|n| if op == BinaryOp::Sub { -n } else { n });
            let index = n.and_then(|v| u64::try_from(v.unsigned_abs()).ok());
            return match n.and_then(|n| self.offset_comptime_ptr(&lv.val, elem, n)) {
                Some(v) => {
                    EvalFlow::Value(TypedComptime::new(self.types.offset_ptr(lv.ty, index), v))
                }
                None => EvalFlow::Err,
            };
        }

        // Error set merge: `E1 || E2`.
        if op == BinaryOp::ErrorMerge {
            let (Some(ta), Some(tb)) = (lv.val.as_type(), rv.val.as_type()) else {
                return EvalFlow::Err;
            };
            let merged = match (self.error_set_members(ta), self.error_set_members(tb)) {
                (Some(na), Some(nb)) => self.types.intern_error_set([na, nb].concat()),
                _ => TypeId::ANYERROR,
            };
            return EvalFlow::Value(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(merged)));
        }

        // Array concatenation `++` and repetition `**`: an array, or a constant
        // pointer to one when an operand (`**`: the left one) is a pointer, with
        // the sentinel both operands (`**`: the left one) have.
        if matches!(op, BinaryOp::ArrayCat | BinaryOp::ArrayMul)
            && let Some(flow) = self.eval_tuple_cat(op, &lv, &rv)
        {
            return flow;
        }
        if matches!(op, BinaryOp::ArrayCat | BinaryOp::ArrayMul) {
            let (le, ls, lp) = self.seq_shape(lv.ty);
            let (elem_ty, sentinel, by_ptr) = if op == BinaryOp::ArrayCat {
                let (re, rs, rp) = self.seq_shape(rv.ty);
                // A tuple operand takes the other's element type, as Zig's `getArrayCatInfo`.
                let elem = match (self.is_tuple(lv.ty), self.is_tuple(rv.ty)) {
                    (true, _) => re,
                    (_, true) => le,
                    _ => {
                        self.peer_type_at(file, span, Peer::typed(le, None), Peer::typed(re, None))
                    }
                };
                (elem, cat_sentinel(ls, rs), lp || rp)
            } else {
                (le, ls, lp)
            };
            let count = if op == BinaryOp::ArrayMul {
                let Some(n) = rv.as_usize() else {
                    return EvalFlow::Err;
                };
                Some(n)
            } else {
                None
            };
            let bytes = match count {
                _ if elem_ty != TypeId::U8 => None,
                Some(k) => lv
                    .val
                    .as_bytes(&self.heap, &self.types)
                    .map(|ba| ba.repeat(k)),
                None => (lv.val.as_bytes(&self.heap, &self.types))
                    .zip(rv.val.as_bytes(&self.heap, &self.types))
                    .map(|(ba, bb)| [ba, bb].concat()),
            };
            if let Some(ba) = bytes {
                let arr_ty = self
                    .types
                    .intern_array(ba.len() as u64, TypeId::U8, sentinel);
                return EvalFlow::Value(if !by_ptr {
                    TypedComptime::new(arr_ty, ComptimeVal::Bytes(ba.into()))
                } else if matches!(sentinel, None | Some(Sentinel::ZERO)) {
                    let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
                    let bytes = ComptimePtr::Bytes {
                        bytes: ba.into(),
                        offset: 0,
                        nul_terminated: sentinel.is_some(),
                        within: None,
                    };
                    TypedComptime::new(ptr_ty, ComptimeVal::Ptr(bytes))
                } else {
                    let elems = ba
                        .iter()
                        .map(|&x| ComptimeVal::Int(i128::from(x)))
                        .collect();
                    self.array_result(arr_ty, elems, true)
                });
            }
            let elems = match count {
                Some(k) => (self.seq_elems(&lv))
                    .map(|la| (0..k).flat_map(|_| la.iter().cloned()).collect::<Vec<_>>()),
                None => (self.cat_elems(file, span, &lv, elem_ty))
                    .zip(self.cat_elems(file, span, &rv, elem_ty))
                    .map(|(la, lb)| [la, lb].concat()),
            };
            if let Some(la) = elems {
                let arr_ty = self.types.intern_array(la.len() as u64, elem_ty, sentinel);
                return EvalFlow::Value(self.array_result(arr_ty, la, by_ptr));
            }
            let bad = match op == BinaryOp::ArrayCat && self.seq_elems(&lv).is_some() {
                true => rv.ty,
                false => lv.ty,
            };
            let name = self.types.type_name(bad);
            self.err(file, span, format!("expected indexable; found `{name}`"));
            return EvalFlow::Err;
        }

        // A `comptime_float` compared with a fixed-width float coerces to
        // its type, as Zig's `cmpNumeric`; other operands compare exactly.
        let cmp = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        let fixed = |t: TypeId| matches!(self.types.get(t), TypeKind::Float { .. });
        let (lt, rt) = (lv.ty, rv.ty);
        for (v, other) in [(&mut lv, rt), (&mut rv, lt)] {
            if cmp
                && v.ty == TypeId::COMPTIME_FLOAT
                && fixed(other)
                && let ComptimeVal::Float(x) = v.val
            {
                *v = TypedComptime::new(other, ComptimeVal::Float(self.round_float(other, x)));
            }
        }

        // Equality / inequality (handles types, enums, tagged unions vs enum literals, optionals, ints, floats, bools, errors).
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            let eq = self.comptime_eq(&lv, &rv);
            let res = if op == BinaryOp::Eq { eq } else { !eq };
            return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(res)));
        }

        // Ordering comparisons.
        if matches!(
            op,
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        ) {
            // NaN is unordered. All four ordered comparisons are false.
            let is_nan = |v: &TypedComptime| matches!(v.val, ComptimeVal::Float(x) if x.is_nan());
            if is_nan(&lv) || is_nan(&rv) {
                return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(false)));
            }
            if let Some(ord) = cmp_comptime(&self.types, &lv.val, lv.ty, &rv.val, rv.ty) {
                let res = match op {
                    BinaryOp::Lt => ord == Ordering::Less,
                    BinaryOp::Le => ord != Ordering::Greater,
                    BinaryOp::Gt => ord == Ordering::Greater,
                    BinaryOp::Ge => ord != Ordering::Less,
                    _ => false,
                };
                return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(res)));
            }
            return EvalFlow::Err;
        }

        if let (ComptimeVal::Bool(a), ComptimeVal::Bool(b)) = (&lv.val, &rv.val) {
            let result = match op {
                BinaryOp::BitAnd => a & b,
                BinaryOp::BitOr => a | b,
                BinaryOp::BitXor => a ^ b,
                _ => return EvalFlow::Err,
            };
            return EvalFlow::Value(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(result)));
        }
        // Arithmetic & bitwise on ints/floats.
        let pty = self.peer_type_at(file, span, Peer::valued(&lv, None), Peer::valued(&rv, None));
        if self.types.is_float(pty) {
            let (Some(x), Some(y)) = (self.float_value(&lv, pty), self.float_value(&rv, pty))
            else {
                return EvalFlow::Err;
            };
            let fmt = float_format(&self.types, pty);
            let r = match op {
                BinaryOp::Add => x.add(y, fmt),
                BinaryOp::Sub => x.sub(y, fmt),
                BinaryOp::Mul => x.mul(y, fmt),
                BinaryOp::Div => x.div(y, fmt),
                BinaryOp::Rem => {
                    let r = x.rem_in(y, fmt);
                    if !r.is_zero() && (x.is_sign_negative() || y.is_sign_negative()) {
                        self.report_division(file, span, op, (lt, rt));
                        return EvalFlow::Err;
                    }
                    r
                }
                _ => {
                    self.err(file, span, "invalid float operator at comptime");
                    return EvalFlow::Err;
                }
            };
            return EvalFlow::Value(TypedComptime::new(pty, ComptimeVal::Float(r)));
        }
        if let Some(flow) = self.eval_int_binary(file, span, op, &mut lv, &mut rv, pty) {
            return flow;
        }

        EvalFlow::Err
    }

    /// `lv op rv` lane by lane when an operand is a vector, a scalar operand
    /// splatted: each lane follows the scalar rules, and a comparison gives
    /// a vector of `bool`.
    fn eval_vector_binary(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        lv: &TypedComptime,
        rv: &TypedComptime,
    ) -> Option<EvalFlow> {
        let shape = |s: &Self, t: TypeId| match s.types.get(t) {
            TypeKind::Vector(v) => Some((v.len, v.child)),
            _ => None,
        };
        let (len, child) = shape(self, lv.ty).or_else(|| shape(self, rv.ty))?;
        let lanes = |v: &TypedComptime, s: &Self| match (&v.val, shape(s, v.ty)) {
            (ComptimeVal::Vector(es), Some((_, c))) => Some(
                es.iter()
                    .map(|e| TypedComptime::new(c, e.clone()))
                    .collect::<Vec<_>>(),
            ),
            (_, None) => Some(vec![v.clone(); len as usize]),
            _ => None,
        };
        let (a, b) = (lanes(lv, self)?, lanes(rv, self)?);
        let compare = matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        let mut elem_ty = if compare { TypeId::BOOL } else { child };
        let mut out = Vec::with_capacity(len as usize);
        for (x, y) in a.into_iter().zip(b) {
            match self.eval_binary_values(file, span, op, x, y) {
                EvalFlow::Value(v) => {
                    elem_ty = v.ty;
                    out.push(v.val);
                }
                other => return Some(other),
            }
        }
        let ty = self.types.intern_vector(len, elem_ty);
        Some(EvalFlow::Value(TypedComptime::new(
            ty,
            ComptimeVal::Vector(out.into()),
        )))
    }

    /// `lv op rv` on integers: the exact result, computed in i128 when it and
    /// the operands fit and as a big integer otherwise, then wrapped,
    /// saturated, or reported as an overflow of the result type; `None` for a
    /// non-integer operand. A big operand of a sized operation is first
    /// coerced to the operation's type.
    fn eval_int_binary(
        &mut self,
        file: FileId,
        span: Span,
        op: BinaryOp,
        lv: &mut TypedComptime,
        rv: &mut TypedComptime,
        pty: TypeId,
    ) -> Option<EvalFlow> {
        use BinaryOp::*;
        let shift = matches!(op, Shl | ShlSat | Shr);
        let out_ty = if shift { lv.ty } else { pty };
        let info = self.types.int_info(out_ty);
        if info.is_some_and(|(_, bits)| bits <= 128) {
            if shift && let ComptimeVal::BigInt(y) = &rv.val {
                self.shift_too_large(file, span, y, out_ty);
                return Some(EvalFlow::Err);
            }
            for v in [&mut *lv, &mut *rv] {
                if matches!(v.val, ComptimeVal::BigInt(_)) {
                    *v = self.coerce_comptime(file, span, v.clone(), out_ty);
                }
            }
        }
        if let (Some(a), Some(b)) = (self.small_int(lv), self.small_int(rv)) {
            if matches!(op, Shl | Shr) && !self.check_shift(file, span, b, out_ty) {
                return Some(EvalFlow::Err);
            }
            let fits = |r: i128| info.is_none_or(|(signed, bits)| int_fits(r, signed, bits));
            if let Some(r) = exact_small(op, a, b).filter(|&r| fits(r)) {
                if op == Rem && r != 0 && (a < 0 || b < 0) {
                    self.report_division(file, span, op, (lv.ty, rv.ty));
                    return Some(EvalFlow::Err);
                }
                return Some(EvalFlow::Value(TypedComptime::new(
                    out_ty,
                    ComptimeVal::Int(r),
                )));
            }
        }
        let x = int_value(&self.types, &lv.val, lv.ty)?;
        let y = int_value(&self.types, &rv.val, rv.ty)?;
        let r = match op {
            Add | AddWrap | AddSat => x.add(&y),
            Sub | SubWrap | SubSat => x.sub(&y),
            Mul | MulWrap | MulSat => x.mul(&y),
            Div | Rem => {
                let Some((q, r)) = x.div_rem(&y) else {
                    self.div_by_zero(file, span);
                    return Some(EvalFlow::Err);
                };
                if op == Rem && r.bit_len() != 0 && (x.is_neg() || y.is_neg()) {
                    self.report_division(file, span, op, (lv.ty, rv.ty));
                    return Some(EvalFlow::Err);
                }
                if op == Div { q } else { r }
            }
            BitAnd => x.bitwise(&y, |a, b| a & b),
            BitOr => x.bitwise(&y, |a, b| a | b),
            BitXor => x.bitwise(&y, |a, b| a ^ b),
            Shl | ShlSat | Shr => {
                // No integer type is wider than 65535 bits; a saturating shift
                // by more than the width saturates as by the width plus one.
                let limit = info.map_or(i128::from(u16::MAX), |(_, bits)| match op {
                    ShlSat => i128::from(bits),
                    _ => i128::from(bits) - 1,
                });
                let n = match y.to_i128() {
                    Some(n) if (0..=limit).contains(&n) => n as u64,
                    Some(_) | None if op == ShlSat && !y.is_neg() => limit as u64 + 1,
                    _ if y.is_neg() => {
                        self.err(file, span, format!("shift by negative amount `{y}`"));
                        return Some(EvalFlow::Err);
                    }
                    _ => {
                        self.shift_too_large(file, span, &y, out_ty);
                        return Some(EvalFlow::Err);
                    }
                };
                if op == Shr { x.shr(n) } else { x.shl(n) }
            }
            _ => return None,
        };
        let r = match info {
            Some((signed, bits)) if !r.fits(signed, bits) => match op {
                AddSat | SubSat | MulSat | ShlSat => {
                    let (lo, hi) = BigInt::int_range(signed, bits);
                    if r.is_neg() { lo } else { hi }
                }
                Add | Sub | Mul | Div => {
                    self.int_overflow(file, span, out_ty, &r);
                    return Some(EvalFlow::Err);
                }
                _ => r,
            },
            _ => r,
        };
        let v = int_of_type(&self.types, &r, out_ty, true)?;
        Some(EvalFlow::Value(TypedComptime::new(out_ty, v)))
    }

    /// The value of the integer `v` when it fits i128.
    fn small_int(&self, v: &TypedComptime) -> Option<i128> {
        match v.val {
            ComptimeVal::Int(i) if !int_key(&self.types, i, v.ty).0 => Some(i),
            _ => None,
        }
    }

    /// `@abs(v)`: the magnitude of an integer, of the unsigned type of its
    /// width, or of a float; element by element for a vector.
    pub(crate) fn comptime_abs(&mut self, v: TypedComptime) -> Option<TypedComptime> {
        let ty = self.abs_type(v.ty);
        let val = match (self.types.get(v.ty).clone(), v.val) {
            (_, ComptimeVal::RuntimeValue) => ComptimeVal::RuntimeValue,
            (TypeKind::Vector(vt), ComptimeVal::Vector(elems)) => {
                let lane =
                    |s: &mut Self, e| Some(s.comptime_abs(TypedComptime::new(vt.child, e))?.val);
                let lanes = elems.into_iter().map(|e| lane(self, e));
                ComptimeVal::Vector(lanes.collect::<Option<_>>()?)
            }
            (_, ComptimeVal::Float(f)) => ComptimeVal::Float(f.abs()),
            (_, val) => {
                let n = int_value(&self.types, &val, v.ty)?.abs();
                int_of_type(&self.types, &n, ty, false)?
            }
        };
        Some(TypedComptime::new(ty, val))
    }

    /// The type of `@abs` of an operand of type `ty`: the unsigned integer of
    /// a signed one's width, element by element for a vector.
    pub(crate) fn abs_type(&mut self, ty: TypeId) -> TypeId {
        match ty {
            TypeId::ISIZE => return TypeId::USIZE,
            TypeId::C_SHORT => return TypeId::C_USHORT,
            TypeId::C_INT => return TypeId::C_UINT,
            TypeId::C_LONG => return TypeId::C_ULONG,
            TypeId::C_LONGLONG => return TypeId::C_ULONGLONG,
            _ => {}
        }
        match self.types.get(ty) {
            TypeKind::Vector(vt) => {
                let (len, child) = (vt.len, vt.child);
                let child = self.abs_type(child);
                self.types.intern_vector(len, child)
            }
            _ => match self.types.int_info(ty) {
                Some((true, bits)) => self.types.intern_int(false, bits),
                _ => ty,
            },
        }
    }

    /// `@name(v)` of a float math builtin, converted to the integer type
    /// `int_dst` for a rounding builtin with an integer result type.
    pub(crate) fn unary_math_value(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        v: TypedComptime,
        int_dst: Option<TypeId>,
    ) -> Option<TypedComptime> {
        if matches!(v.val, ComptimeVal::RuntimeValue) {
            let float =
                self.types.is_float(v.ty) || matches!(self.types.get(v.ty), TypeKind::Vector(_));
            let ty = int_dst.unwrap_or(if float { v.ty } else { TypeId::COMPTIME_FLOAT });
            return Some(TypedComptime::new(ty, ComptimeVal::RuntimeValue));
        }
        if let (TypeKind::Vector(vt), ComptimeVal::Vector(es)) = (self.types.get(v.ty), &v.val) {
            let (child, es) = (vt.child, es.clone());
            let elem_dst = int_dst.map(|t| self.types.scalar_type(t));
            let mut out = Vec::with_capacity(es.len());
            for e in es {
                let r = self.unary_math_value(
                    file,
                    span,
                    name,
                    TypedComptime::new(child, e),
                    elem_dst,
                )?;
                out.push(r.val);
            }
            return Some(TypedComptime::new(
                int_dst.unwrap_or(v.ty),
                ComptimeVal::Vector(out.into()),
            ));
        }
        let rty = if self.types.is_float(v.ty) {
            v.ty
        } else {
            TypeId::COMPTIME_FLOAT
        };
        let fmt = float_format(&self.types, rty);
        let f = self.float_value(&v, rty)?;
        // A `comptime_float` operand is an `f128`.
        let bits = (self.types.float_bits(rty)).or((rty == TypeId::COMPTIME_FLOAT).then_some(128));
        let r = match name {
            "sin" | "cos" | "tan" | "exp" | "exp2" | "log" | "log2" | "log10" => {
                self.eval_float_routine(name, f, bits?, file, span)?
            }
            "sqrt" => f.sqrt(fmt),
            "floor" => f.integral_in(F128::floor, fmt),
            "ceil" => f.integral_in(F128::ceil, fmt),
            "trunc" => f.integral_in(F128::trunc, fmt),
            "round" => f.integral_in(F128::round, fmt),
            _ => f,
        };
        if let Some(dst) = int_dst {
            let v = self.int_from_float(file, span, r, dst, false)?;
            return Some(TypedComptime::new(dst, v));
        }
        Some(TypedComptime::new(rty, ComptimeVal::Float(r)))
    }

    /// `v` rounded to the float type `ty`, as each comptime float operation is.
    pub(crate) fn round_float(&self, ty: TypeId, v: F128) -> F128 {
        super::super::comptime_val::round_float(&self.types, ty, v)
    }

    /// The float or integer `v` rounded to the float type `ty`.
    pub(crate) fn float_value(&self, v: &TypedComptime, ty: TypeId) -> Option<F128> {
        let fmt = float_format(&self.types, ty);
        match &v.val {
            ComptimeVal::Float(f) => Some(convert_float(&self.types, *f, v.ty, ty)),
            val => Some(F128::from_big(&int_value(&self.types, val, v.ty)?, fmt)),
        }
    }

    pub fn comptime_eq(&self, a: &TypedComptime, b: &TypedComptime) -> bool {
        // A packed value compares by its backing integer, even when the
        // active fields of two unions differ.
        if a.ty == b.ty && self.types.is_packed(a.ty) {
            let image = |v: &TypedComptime| {
                let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
                serialize_comptime(
                    &self.types,
                    &self.heap,
                    v.ty,
                    &v.val,
                    &mut bytes,
                    &mut relocs,
                )?;
                let n = self.types.bit_size_of(v.ty) as usize;
                bytes.truncate(n.div_ceil(8));
                if !n.is_multiple_of(8)
                    && let Some(last) = bytes.last_mut()
                {
                    *last &= (1 << (n % 8)) - 1;
                }
                relocs.is_empty().then_some(bytes)
            };
            if let (Some(x), Some(y)) = (image(a), image(b)) {
                return x == y;
            }
        }
        match (&a.val, &b.val) {
            (ComptimeVal::BigInt(_), ComptimeVal::Int(_) | ComptimeVal::BigInt(_))
            | (ComptimeVal::Int(_), ComptimeVal::BigInt(_)) => {
                int_value(&self.types, &a.val, a.ty) == int_value(&self.types, &b.val, b.ty)
            }
            // An integer compares as its value rounded to binary128, as Zig's `order`.
            (ComptimeVal::Float(x), ComptimeVal::Float(y)) => x.eq_value(*y),
            (ComptimeVal::Float(x), ComptimeVal::Int(_) | ComptimeVal::BigInt(_))
            | (ComptimeVal::Int(_) | ComptimeVal::BigInt(_), ComptimeVal::Float(x)) => {
                let (iv, ity) = if matches!(a.val, ComptimeVal::Float(_)) {
                    (&b.val, b.ty)
                } else {
                    (&a.val, a.ty)
                };
                int_value(&self.types, iv, ity)
                    .is_some_and(|v| F128::from_big(&v, Format::F128).eq_value(*x))
            }
            // A checked function body keeps the identity of its declaration.
            // A specialization with bound arguments is a distinct value.
            (ComptimeVal::FnTemplate(key), ComptimeVal::FnConcrete(id))
            | (ComptimeVal::FnConcrete(id), ComptimeVal::FnTemplate(key)) => {
                a.ty == b.ty
                    && self.fn_origins.get(id).is_some_and(|(origin, bound)| {
                        origin == key && bound.iter().all(Option::is_none)
                    })
            }
            (ComptimeVal::Ptr(a), ComptimeVal::Ptr(b)) => {
                match (
                    self.heap.pointer_place(&self.types, a),
                    self.heap.pointer_place(&self.types, b),
                ) {
                    (Some(x), Some(y)) => x == y,
                    _ => a.to_key() == b.to_key(),
                }
            }
            (ComptimeVal::Type(ta), ComptimeVal::Type(tb)) => ta == tb,
            (ComptimeVal::Bool(x), ComptimeVal::Bool(y)) => x == y,
            (ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                int_key(&self.types, *x, a.ty) == int_key(&self.types, *y, b.ty)
            }
            (ComptimeVal::Error(x), ComptimeVal::Error(y)) => x == y,
            (ComptimeVal::Error(x), ComptimeVal::ErrorUnion(r))
            | (ComptimeVal::ErrorUnion(r), ComptimeVal::Error(x)) => r.as_ref().err() == Some(x),
            (ComptimeVal::Null, ComptimeVal::Null) => true,
            (ComptimeVal::Optional(None), ComptimeVal::Null)
            | (ComptimeVal::Null, ComptimeVal::Optional(None)) => true,
            (ComptimeVal::Optional(Some(_)), ComptimeVal::Null)
            | (ComptimeVal::Null, ComptimeVal::Optional(Some(_))) => false,
            // An optional equals a value of its child type when it holds an equal one.
            (ComptimeVal::Optional(x), ComptimeVal::Optional(y)) => match (x, y) {
                (Some(x), Some(y)) => {
                    self.comptime_eq(&self.optional_payload(a, x), &self.optional_payload(b, y))
                }
                _ => x.is_none() && y.is_none(),
            },
            (ComptimeVal::Optional(x), _) => x
                .as_ref()
                .is_some_and(|x| self.comptime_eq(&self.optional_payload(a, x), b)),
            (_, ComptimeVal::Optional(y)) => y
                .as_ref()
                .is_some_and(|y| self.comptime_eq(a, &self.optional_payload(b, y))),
            (ComptimeVal::EnumLiteral(sa), ComptimeVal::EnumLiteral(sb)) => sa == sb,
            // Enum / tagged union compared with `.enum_lit`
            (ComptimeVal::Int(_) | ComptimeVal::BigInt(_), ComptimeVal::EnumLiteral(lit)) => {
                self.enum_val_matches_lit(a, lit)
            }
            (ComptimeVal::EnumLiteral(lit), ComptimeVal::Int(_) | ComptimeVal::BigInt(_)) => {
                self.enum_val_matches_lit(b, lit)
            }
            (ComptimeVal::Union { field_idx, .. }, ComptimeVal::EnumLiteral(lit)) => {
                if let TypeKind::Union(u) = self.types.get(a.ty) {
                    u.fields.get(*field_idx).is_some_and(|f| &f.name == lit)
                } else {
                    false
                }
            }
            (ComptimeVal::EnumLiteral(lit), ComptimeVal::Union { field_idx, .. }) => {
                if let TypeKind::Union(u) = self.types.get(b.ty) {
                    u.fields.get(*field_idx).is_some_and(|f| &f.name == lit)
                } else {
                    false
                }
            }
            (
                ComptimeVal::Union { field_idx, .. },
                v @ (ComptimeVal::Int(_) | ComptimeVal::BigInt(_)),
            )
            | (
                v @ (ComptimeVal::Int(_) | ComptimeVal::BigInt(_)),
                ComptimeVal::Union { field_idx, .. },
            ) => {
                let uty = if matches!(a.val, ComptimeVal::Union { .. }) {
                    a.ty
                } else {
                    b.ty
                };
                let TypeKind::Union(u) = self.types.get(uty) else {
                    return false;
                };
                let (Some(tag_ty), Some(f)) = (u.tag_ty, u.fields.get(*field_idx)) else {
                    return false;
                };
                int_eq(&self.types, self.types.tag_int_ty(tag_ty), f.tag(), v)
            }
            _ => a.val.to_key() == b.val.to_key(),
        }
    }

    fn optional_payload(&self, opt: &TypedComptime, payload: &ComptimeVal) -> TypedComptime {
        let ty = match self.types.get(opt.ty) {
            TypeKind::Optional(c) => *c,
            _ => opt.ty,
        };
        TypedComptime::new(ty, payload.clone())
    }

    fn enum_val_matches_lit(&self, v: &TypedComptime, lit: &str) -> bool {
        if let TypeKind::Enum(e) = self.types.get(v.ty) {
            e.field_with(&self.types, &v.val)
                .is_some_and(|f| f.name == lit)
        } else {
            false
        }
    }
}
