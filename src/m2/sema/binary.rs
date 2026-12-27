//! Binary operators, operand promotion and comparison.

use super::{
    BinaryOp, Box, CompilationUnit, ErrorKind, ExprId, M2TypeId, M2TypeKind, OpenArraySource,
    OpenDimLen, Sema, Span, TypedArg, TypedBinaryOp, TypedExpr, TypedExprKind, Vec, format,
    is_relation,
};

impl Sema {
    /// The typed form of `lhs op rhs`, by the class of its operands: BOOLEAN
    /// for AND and OR, a set for IN, then sets, complex numbers, reals, the
    /// identity relations of pointers and procedures, the other ordinals,
    /// and whole numbers.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_binary_expr(
        &mut self,
        unit: &CompilationUnit,
        op: BinaryOp,
        lhs_id: ExprId,
        rhs_id: ExprId,
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            let lhs = self.check_bool_expr(unit, lhs_id);
            let rhs = self.check_bool_expr(unit, rhs_id);
            let top = if op == BinaryOp::And {
                TypedBinaryOp::BoolAnd
            } else {
                TypedBinaryOp::BoolOr
            };
            return self.binary(top, lhs, rhs, self.types.ty_boolean, span, line);
        }
        if op == BinaryOp::In {
            return self.check_set_membership(unit, lhs_id, rhs_id, span, line);
        }
        let mut lhs = self.check_expr(unit, lhs_id, expected);
        let mut rhs = self.check_expr(unit, rhs_id, Some(lhs.ty));
        if lhs.ty == self.types.ty_error || rhs.ty == self.types.ty_error {
            return self.error_expr(span, line);
        }
        if op == BinaryOp::Add
            && let Some(joined) = self.join_string_constants(&lhs, &rhs, span, line)
        {
            return joined;
        }
        lhs = self.scalar_operand(lhs);
        rhs = self.scalar_operand(rhs);
        if self.dialect.gm2() {
            (lhs, rhs) = self.gm2_enumeration_operands(lhs, rhs);
        }
        if self.types.is_set(lhs.ty) && self.types.is_set(rhs.ty) {
            return self.check_set_binary(op, lhs, rhs, span, line);
        }
        if self.types.is_complex(lhs.ty) && self.types.is_complex(rhs.ty) {
            return self.check_complex_binary(op, lhs, rhs, expected, span, line);
        }
        if self.types.is_real(lhs.ty) || self.types.is_real(rhs.ty) {
            return self.check_real_binary(op, lhs, rhs, span, line);
        }
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) && self.types.comparable(lhs.ty, rhs.ty) {
            let top = if op == BinaryOp::Eq {
                TypedBinaryOp::IntEq
            } else {
                TypedBinaryOp::IntNe
            };
            return self.binary(top, lhs, rhs, self.types.ty_boolean, span, line);
        }
        if self.is_address(lhs.ty) || self.is_address(rhs.ty) {
            return self.check_address_binary(op, lhs, rhs, span, line);
        }
        if is_relation(op)
            && !self.types.is_integer(lhs.ty)
            && self.types.is_ordinal(lhs.ty)
            && (self
                .types
                .same_type(self.types.base_type(lhs.ty), self.types.base_type(rhs.ty))
                || (self.types.is_boolean(lhs.ty) && self.types.is_boolean(rhs.ty)))
        {
            return self.check_ordinal_relation(op, lhs, rhs, span, line);
        }
        self.check_whole_binary(op, lhs, rhs, expected, span, line)
    }

    /// The whole number `to` holding the ordinal number of `e`, an
    /// enumeration, CHAR, or BOOLEAN value; any other `e` as it is.
    pub(super) fn ordinal_number(&self, e: TypedExpr, to: M2TypeId) -> TypedExpr {
        if self.types.is_integer(e.ty) || !self.types.is_ordinal(e.ty) {
            return e;
        }
        let (from, line, span) = (e.ty, e.line, e.span);
        let expr = Box::new(e);
        TypedExpr {
            kind: TypedExprKind::Convert { expr, from, to },
            ty: to,
            line,
            span,
        }
    }

    /// gm2 reads an enumeration operand beside an INTEGER or a whole-number
    /// literal as its ordinal number, an INTEGER.
    fn gm2_enumeration_operands(&self, lhs: TypedExpr, rhs: TypedExpr) -> (TypedExpr, TypedExpr) {
        let enumeration = |t: M2TypeId| {
            matches!(
                self.types.get(self.types.base_type(t)).kind,
                M2TypeKind::Enum { .. }
            )
        };
        let integer = |t: M2TypeId| {
            let b = self.types.base_type(t);
            b == self.types.ty_integer || b == self.types.ty_int_lit
        };
        let int = self.types.ty_integer;
        match (enumeration(lhs.ty), enumeration(rhs.ty)) {
            (true, false) if integer(rhs.ty) => (self.ordinal_number(lhs, int), rhs),
            (false, true) if integer(lhs.ty) => (lhs, self.ordinal_number(rhs, int)),
            _ => (lhs, rhs),
        }
    }

    /// `x IN s`: `s` a set, `x` compatible with its base type.
    fn check_set_membership(
        &mut self,
        unit: &CompilationUnit,
        lhs_id: ExprId,
        rhs_id: ExprId,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let lhs = self.check_expr(unit, lhs_id, None);
        let rhs = self.check_expr(unit, rhs_id, None);
        let (base_ty, low, high) = match self.types.get(self.types.resolve_opaque(rhs.ty)).kind {
            M2TypeKind::Set {
                base, low, high, ..
            } => (Some(base), low, high),
            _ => {
                self.error(
                    ErrorKind::Type,
                    rhs.span,
                    "right operand of IN must be a SET",
                );
                (None, 0, 63)
            }
        };
        let lhs = self.scalar_operand(lhs);
        if let Some(base) = base_ty
            && lhs.ty != self.types.ty_error
        {
            if !self.types.is_ordinal(lhs.ty) || !self.types.is_assignable(base, lhs.ty) {
                self.error(
                    ErrorKind::Type,
                    lhs.span,
                    "left operand of IN is incompatible with SET base type",
                );
            } else if self.dialect.gm2() {
                // Check the folded ordinal even when the set itself is a
                // variable. The bounds belong to its declared base type.
                let value = match lhs.kind {
                    TypedExprKind::Int(n) => Some(n),
                    TypedExprKind::Char(c) => Some(i128::from(c)),
                    TypedExprKind::Bool(b) => Some(i128::from(b)),
                    _ => None,
                };
                if let Some(n) = value
                    && !(low..=high).contains(&n)
                {
                    self.error(
                        ErrorKind::Semantic,
                        lhs.span,
                        format!("IN operand {n} is outside the set's range {low}..{high}"),
                    );
                }
            }
        }
        let top = TypedBinaryOp::SetIn { low, high };
        self.binary(top, lhs, rhs, self.types.ty_boolean, span, line)
    }

    /// `+` concatenates two string or character constants when at least
    /// one is a string. GNU Modula-2 also joins two CHAR constants.
    fn join_string_constants(
        &mut self,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        span: Span,
        line: u32,
    ) -> Option<TypedExpr> {
        let str_part = |e: &TypedExpr| -> Option<(Vec<u8>, bool)> {
            match &e.kind {
                TypedExprKind::String(s) => Some((s.clone(), true)),
                TypedExprKind::Char(c) => Some((alloc::vec![*c as u8], false)),
                _ => None,
            }
        };
        let (Some((mut combined, l_is_str)), Some((rs, r_is_str))) = (str_part(lhs), str_part(rhs))
        else {
            return None;
        };
        if !(l_is_str || r_is_str || self.dialect.gm2()) {
            return None;
        }
        combined.extend_from_slice(&rs);
        let len = combined.len() as u64;
        let sty = self.types.add(M2TypeKind::StringLit { len }, len + 1, 1);
        Some(TypedExpr {
            kind: TypedExprKind::String(combined),
            ty: sty,
            line,
            span,
        })
    }

    /// Set operators and relations of two sets of the same type.
    fn check_set_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if !self.types.same_type(lhs.ty, rhs.ty) {
            self.error(ErrorKind::Type, span, "incompatible SET operand types");
            return self.error_expr(span, line);
        }
        let (top, res_ty) = match op {
            BinaryOp::Add | BinaryOp::BitOr => (TypedBinaryOp::SetUnion, lhs.ty),
            BinaryOp::Sub => (TypedBinaryOp::SetDiff, lhs.ty),
            BinaryOp::Mul | BinaryOp::BitAnd => (TypedBinaryOp::SetInter, lhs.ty),
            BinaryOp::RealDiv | BinaryOp::BitXor => (TypedBinaryOp::SetSymDiff, lhs.ty),
            BinaryOp::Eq => (TypedBinaryOp::SetEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::SetNe, self.types.ty_boolean),
            BinaryOp::Le => (TypedBinaryOp::SetSubset, self.types.ty_boolean),
            BinaryOp::Ge => (TypedBinaryOp::SetSuperset, self.types.ty_boolean),
            BinaryOp::Lt => (TypedBinaryOp::SetStrictSubset, self.types.ty_boolean),
            BinaryOp::Gt => (TypedBinaryOp::SetStrictSuperset, self.types.ty_boolean),
            _ => {
                self.error(ErrorKind::Type, span, "invalid operator on SET operands");
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    /// Operators and relations of two complex numbers of the same type; a
    /// complex constant takes the other operand's type.
    fn check_complex_binary(
        &mut self,
        op: BinaryOp,
        mut lhs: TypedExpr,
        mut rhs: TypedExpr,
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let lit = self.types.ty_complex_lit;
        if lhs.ty == lit && rhs.ty != lit {
            lhs = self.coerce(lhs, rhs.ty);
        } else if rhs.ty == lit && lhs.ty != lit {
            rhs = self.coerce(rhs, lhs.ty);
        } else if lhs.ty == lit && rhs.ty == lit {
            let expected = expected.filter(|&t| {
                matches!(
                    self.types.get(self.types.resolve_opaque(t)).kind,
                    M2TypeKind::Complex(_)
                )
            });
            if let Some(target) = expected {
                lhs = self.coerce(lhs, target);
                rhs = self.coerce(rhs, target);
            }
        }
        if !self.types.same_type(lhs.ty, rhs.ty) {
            self.error(
                ErrorKind::Type,
                span,
                "incompatible COMPLEX/LONGCOMPLEX operand types",
            );
            return self.error_expr(span, line);
        }
        let (top, res_ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::ComplexAdd, lhs.ty),
            BinaryOp::Sub => (TypedBinaryOp::ComplexSub, lhs.ty),
            BinaryOp::Mul => (TypedBinaryOp::ComplexMul, lhs.ty),
            BinaryOp::RealDiv => (TypedBinaryOp::ComplexDiv, lhs.ty),
            BinaryOp::Eq => (TypedBinaryOp::ComplexEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::ComplexNe, self.types.ty_boolean),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "invalid operator on complex operands",
                );
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    /// Operators and relations with a real operand, in the operands'
    /// common real type.
    fn check_real_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let common = self
            .types
            .common_numeric(lhs.ty, rhs.ty)
            .unwrap_or_else(|| {
                self.error(ErrorKind::Type, span, "incompatible real operand types");
                self.types.ty_error
            });
        let lhs = self.coerce(lhs, common);
        let rhs = self.coerce(rhs, common);
        let boolean = self.types.ty_boolean;
        let (top, res_ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::RealAdd, common),
            BinaryOp::Sub => (TypedBinaryOp::RealSub, common),
            BinaryOp::Mul => (TypedBinaryOp::RealMul, common),
            BinaryOp::RealDiv => (TypedBinaryOp::RealDiv, common),
            BinaryOp::Eq => (TypedBinaryOp::RealEq, boolean),
            BinaryOp::Ne => (TypedBinaryOp::RealNe, boolean),
            BinaryOp::Lt => (TypedBinaryOp::RealLt, boolean),
            BinaryOp::Le => (TypedBinaryOp::RealLe, boolean),
            BinaryOp::Gt => (TypedBinaryOp::RealGt, boolean),
            BinaryOp::Ge => (TypedBinaryOp::RealGe, boolean),
            _ => {
                self.error(ErrorKind::Type, span, "invalid operator on real operands");
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    /// A string constant passed for an ARRAY OF parameter. GNU Modula-2
    /// appends a nul to it, so HIGH of an n-character string is n and its
    /// element n is 0C ("Behavior of the high procedure function"; PIM and
    /// ISO leave the question open); an element wider than a byte takes as
    /// many as the bytes and the nul fill.
    /// A string constant with its terminating 0C, padded with 0C to whole elements of `elem`.
    pub(super) fn string_open_arg(
        &self,
        mut value: Vec<u8>,
        elem: M2TypeId,
        is_var: bool,
    ) -> TypedArg {
        let unit_sz = self.types.get(elem).size.max(1);
        let count = (value.len() as u64 + 1).div_ceil(unit_sz);
        value.resize((count * unit_sz) as usize - 1, 0);
        TypedArg::OpenArray {
            source: OpenArraySource::StringLit(value),
            dims: alloc::vec![OpenDimLen::Const(count - 1)],
            elem_ty: elem,
            is_var,
        }
    }

    fn is_address(&self, ty: M2TypeId) -> bool {
        self.types.base_type(ty) == self.types.ty_address
    }

    /// An operator with an ADDRESS operand, `=` and `#` with a pointer or
    /// NIL having been taken as identity relations. ISO/IEC 10514-1 makes
    /// ADDRESS a pointer type, with no arithmetic and no ordering (its
    /// SYSTEM has ADDADR, SUBADR and DIFADR). PIM makes ADDRESS
    /// compatible with CARDINAL; under PIM GNU Modula-2 mixes an ADDRESS
    /// with an ADDRESS, an INTEGER, a CARDINAL or a whole-number constant
    /// in every whole-number operator, the result an ADDRESS, and orders
    /// two addresses by their values; under ISO it orders and subtracts
    /// two addresses.
    fn check_address_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let gm2_iso_pair = self.dialect.gm2()
            && self.is_address(lhs.ty)
            && self.is_address(rhs.ty)
            && matches!(
                op,
                BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge | BinaryOp::Sub
            );
        if self.dialect.iso() && !gm2_iso_pair {
            self.error(
                ErrorKind::Type,
                span,
                "ISO Modula-2 has no ADDRESS arithmetic or ordering: use SYSTEM.ADDADR, \
                 SUBADR or DIFADR, or compare with = or #",
            );
            return self.error_expr(span, line);
        }
        if is_relation(op) && !(self.is_address(lhs.ty) && self.is_address(rhs.ty)) {
            self.error(
                ErrorKind::Type,
                span,
                "an ADDRESS and a whole number cannot be compared directly",
            );
            return self.error_expr(span, line);
        }
        let mixes = |t: &Self, e: &TypedExpr| {
            let base = t.types.base_type(e.ty);
            base == t.types.ty_address
                || base == t.types.ty_integer
                || base == t.types.ty_cardinal
                || base == t.types.ty_int_lit
        };
        if !mixes(self, &lhs) || !mixes(self, &rhs) {
            self.error(
                ErrorKind::Type,
                span,
                "an ADDRESS mixes with an ADDRESS, INTEGER, CARDINAL or whole-number constant",
            );
            return self.error_expr(span, line);
        }
        let lhs = self.as_address(lhs);
        let rhs = self.as_address(rhs);
        let (top, ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::IntAdd, self.types.ty_address),
            BinaryOp::Sub => (TypedBinaryOp::IntSub, self.types.ty_address),
            BinaryOp::Mul => (TypedBinaryOp::IntMul, self.types.ty_address),
            BinaryOp::IntDiv => (TypedBinaryOp::UIntDiv, self.types.ty_address),
            BinaryOp::Mod => (TypedBinaryOp::UIntMod, self.types.ty_address),
            BinaryOp::Eq => (TypedBinaryOp::IntEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::IntNe, self.types.ty_boolean),
            BinaryOp::Lt => (TypedBinaryOp::UIntLt, self.types.ty_boolean),
            BinaryOp::Le => (TypedBinaryOp::UIntLe, self.types.ty_boolean),
            BinaryOp::Gt => (TypedBinaryOp::UIntGt, self.types.ty_boolean),
            BinaryOp::Ge => (TypedBinaryOp::UIntGe, self.types.ty_boolean),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "invalid operator on ADDRESS operands",
                );
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, ty, span, line)
    }

    /// `e`, an ADDRESS, INTEGER, CARDINAL or whole-number constant, as an
    /// ADDRESS: a whole number is extended to 64 bits by its signedness.
    fn as_address(&mut self, e: TypedExpr) -> TypedExpr {
        let address = self.types.ty_address;
        if self.is_address(e.ty) || matches!(e.kind, TypedExprKind::Int(_)) {
            return TypedExpr { ty: address, ..e };
        }
        let wide = if self.types.is_signed_int(e.ty) {
            self.types.ty_longint
        } else {
            self.types.ty_longcard
        };
        let wide = self.coerce(e, wide);
        TypedExpr {
            ty: address,
            ..wide
        }
    }

    /// A relation of two values of one ordinal type other than a whole
    /// number type, compared by ordinal number.
    fn check_ordinal_relation(
        &mut self,
        op: BinaryOp,
        mut lhs: TypedExpr,
        mut rhs: TypedExpr,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if self.types.is_boolean(lhs.ty) && self.types.is_boolean(rhs.ty) {
            lhs = self.coerce(lhs, self.types.ty_boolean);
            rhs = self.coerce(rhs, self.types.ty_boolean);
        }
        let top = match op {
            BinaryOp::Eq => TypedBinaryOp::IntEq,
            BinaryOp::Ne => TypedBinaryOp::IntNe,
            BinaryOp::Lt => TypedBinaryOp::UIntLt,
            BinaryOp::Le => TypedBinaryOp::UIntLe,
            BinaryOp::Gt => TypedBinaryOp::UIntGt,
            BinaryOp::Ge => TypedBinaryOp::UIntGe,
            _ => unreachable!(),
        };
        self.binary(top, lhs, rhs, self.types.ty_boolean, span, line)
    }

    /// Operators and relations of whole numbers, in the operands' common
    /// type: DIV and MOD floor a signed quotient, `/` and REM truncate it.
    fn check_whole_binary(
        &mut self,
        op: BinaryOp,
        mut lhs: TypedExpr,
        mut rhs: TypedExpr,
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if op == BinaryOp::RealDiv && self.dialect == super::Dialect::Pim {
            self.error(
                ErrorKind::Type,
                span,
                "use DIV for whole-number division in PIM",
            );
            return self.error_expr(span, line);
        }
        let unhosted = self.keeps_unhosted(lhs.ty, rhs.ty);
        let common_raw = if self.dialect.gm2()
            && self.types.base_type(lhs.ty) == self.types.ty_char
            && self.types.base_type(rhs.ty) == self.types.ty_char
            && matches!(
                op,
                BinaryOp::Add
                    | BinaryOp::Sub
                    | BinaryOp::Mul
                    | BinaryOp::RealDiv
                    | BinaryOp::IntDiv
                    | BinaryOp::Mod
                    | BinaryOp::Rem
            ) {
            // GNU Modula-2 computes in CHAR, including truncation to eight
            // bits. A pair of constants joined by `+` was handled earlier.
            Some(self.types.ty_char)
        } else if unhosted {
            self.unhosted_host(&lhs, &rhs)
        } else {
            (self.types.common_numeric(lhs.ty, rhs.ty))
                .or_else(|| self.unhosted_mixed(lhs.ty, rhs.ty))
        };
        let Some(common_raw) = common_raw else {
            self.error(ErrorKind::Type, span, "incompatible binary operand types");
            return self.error_expr(span, line);
        };
        // An operation on two whole number literals keeps the literal type,
        // which is expression compatible with every whole number type.
        let literals = matches!(
            (&lhs.kind, &rhs.kind),
            (TypedExprKind::Int(_), TypedExprKind::Int(_))
        );
        let common = if common_raw == self.types.ty_int_lit && literals {
            common_raw
        } else if common_raw == self.types.ty_int_lit {
            expected
                .filter(|&e| self.types.is_integer(e))
                .map(|e| self.types.base_type(e))
                .unwrap_or(self.types.ty_integer)
        } else {
            common_raw
        };
        let relational = is_relation(op);
        // GNU Modula-2 compares an unsigned operand with a literal at
        // the operand's width. For example, -1 denotes MAX(CARDINAL64)
        // in a comparison with a CARDINAL64.
        if relational
            && self.dialect.gm2()
            && matches!(
                self.types.get(common).kind,
                M2TypeKind::Int { signed: false, .. }
            )
        {
            for e in [&mut lhs, &mut rhs] {
                if e.ty == self.types.ty_int_lit
                    && let TypedExprKind::Int(n) = &mut e.kind
                {
                    *n = self.wrap(*n, common);
                }
            }
        }
        // Other literals outside a narrower type's range compare exactly,
        // in LONGINT.
        let outside = |e: &TypedExpr| match (&e.kind, self.types.ordinal_bounds(common)) {
            (TypedExprKind::Int(v), Some((lo, hi))) => {
                e.ty == self.types.ty_int_lit && !(lo..=hi).contains(v) && i64::try_from(*v).is_ok()
            }
            _ => false,
        };
        let common =
            if relational && (outside(&lhs) || outside(&rhs)) && self.types.get(common).size < 8 {
                self.types.ty_longint
            } else {
                common
            };
        let signed = self.types.is_signed_int(common);
        let lhs = self.coerce(lhs, common);
        let rhs = self.coerce(rhs, common);
        let (top, res_ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::IntAdd, common),
            BinaryOp::Sub => (TypedBinaryOp::IntSub, common),
            BinaryOp::Mul => (TypedBinaryOp::IntMul, common),
            BinaryOp::BitAnd => (TypedBinaryOp::BitAnd, common),
            BinaryOp::BitOr => (TypedBinaryOp::BitOr, common),
            BinaryOp::BitXor => (TypedBinaryOp::BitXor, common),
            BinaryOp::IntDiv => (
                if signed {
                    TypedBinaryOp::IntDivFloor
                } else {
                    TypedBinaryOp::UIntDiv
                },
                common,
            ),
            BinaryOp::Mod => (
                if signed {
                    TypedBinaryOp::IntModFloor
                } else {
                    TypedBinaryOp::UIntMod
                },
                common,
            ),
            BinaryOp::RealDiv => (
                if signed {
                    TypedBinaryOp::IntDivTrunc
                } else {
                    TypedBinaryOp::UIntDiv
                },
                common,
            ),
            BinaryOp::Rem => (
                if signed {
                    TypedBinaryOp::IntRem
                } else {
                    TypedBinaryOp::UIntMod
                },
                common,
            ),
            BinaryOp::Eq => (TypedBinaryOp::IntEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::IntNe, self.types.ty_boolean),
            BinaryOp::Lt => (
                if signed {
                    TypedBinaryOp::IntLt
                } else {
                    TypedBinaryOp::UIntLt
                },
                self.types.ty_boolean,
            ),
            BinaryOp::Le => (
                if signed {
                    TypedBinaryOp::IntLe
                } else {
                    TypedBinaryOp::UIntLe
                },
                self.types.ty_boolean,
            ),
            BinaryOp::Gt => (
                if signed {
                    TypedBinaryOp::IntGt
                } else {
                    TypedBinaryOp::UIntGt
                },
                self.types.ty_boolean,
            ),
            BinaryOp::Ge => (
                if signed {
                    TypedBinaryOp::IntGe
                } else {
                    TypedBinaryOp::UIntGe
                },
                self.types.ty_boolean,
            ),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "invalid operator on integer operands",
                );
                return self.error_expr(span, line);
            }
        };
        let res_ty = if unhosted && !relational {
            self.unhosted_of(res_ty)
        } else {
            res_ty
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    fn binary(
        &self,
        op: TypedBinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        ty: M2TypeId,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            ty,
            line,
            span,
        }
    }
}
