//! Compile-time statements and operators: `$if`, `$assert`, `$error`,
//! `$echo`, `$switch`, `???`, `&&&` and `|||`. Each checks its operands as
//! run-time code is checked and folds the result; an operand without a
//! value is an error naming the construct that has none.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Analyzer;
use super::fold::FoldTemps;
use crate::c3::ast::{Attribute, BinaryOp, CasePattern, Expr};
use crate::c3::hir::{TypedExpr, TypedExprKind};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind};

/// The refusal of a compile-time condition without a value (c3c).
pub(crate) const CT_EVAL: &str = "Compile time evaluation requires a compile time constant value";

impl Analyzer {
    /// A compile-time condition, checked as a run-time condition is
    /// (c3c sema_check_comp_time_bool), then folded; `refusal` is the
    /// error for a condition without a value.
    pub(crate) fn ct_condition(&mut self, cond: &Expr, refusal: &str) -> Option<bool> {
        let mark = self.errors.len();
        let ce = self.check_expr(cond, Some(TypeId::BOOL));
        let ce = self.coerce_to_bool(ce);
        if self.errors.len() > mark {
            return None;
        }
        match self.ct_fold(&ce, refusal)? {
            ConstVal::Bool(b) => Some(b),
            other => panic!(
                "internal compiler error: a condition folds to a constant {} at {}",
                other.form_name(),
                self.source_position(ce.span)
            ),
        }
    }

    /// Local `@if` conditions admit an explicit conversion to bool. A
    /// declaration selected before function checking requires a bool.
    pub(crate) fn decl_attrs_enabled(&mut self, attrs: &[Attribute], local: bool) -> bool {
        for a in &self.expand_attrs(attrs) {
            let holds = match (a.name.as_str(), a.args.first()) {
                ("feat", Some(_)) => a.args.iter().any(|arg| self.eval_feature_expr(arg)),
                ("if", _) if a.args.len() != 1 => {
                    self.err(a.span, "'@if' requires one constant condition.");
                    false
                }
                ("if", Some(c)) if local => self.ct_condition(c, BOOL_ATTR) == Some(true),
                ("if", Some(c)) => match self.ct_value(c, None, BOOL_ATTR) {
                    Some((_, ConstVal::Bool(b))) => b,
                    Some((ty, _)) => {
                        self.err(
                            c.span,
                            format!(
                                "Expected a boolean value not '{}'.",
                                self.types.type_name(ty)
                            ),
                        );
                        false
                    }
                    None => false,
                },
                _ => true,
            };
            if !holds {
                return false;
            }
        }
        true
    }

    /// `$assert cond : msg, args;`, or `$error msg, args;` without a
    /// condition: the message is a constant string, and a false condition is
    /// reported with it, formatted with the arguments, at the condition or
    /// at `span` (c3c sema_analyse_ct_assert_stmt).
    pub(crate) fn check_ct_assert(
        &mut self,
        cond: Option<&Expr>,
        msg: Option<&Expr>,
        args: &[Expr],
        span: Span,
    ) {
        let fmt = match msg {
            Some(m) => match self.ct_value(m, None, "Expected a string as the error message") {
                Some((_, ConstVal::String(b))) => Some((m, b)),
                Some(_) => {
                    self.err(m.span, "Expected a string as the error message.");
                    return;
                }
                None => return,
            },
            None => None,
        };
        let holds = match cond {
            Some(c) => match self.ct_condition(c, CT_EVAL) {
                Some(b) => b,
                None => return,
            },
            None => false,
        };
        if holds {
            return;
        }
        let text = match fmt {
            Some((m, b)) if !args.is_empty() => match self.ct_sprintf(m, &b, args) {
                Some(t) => t,
                None => return,
            },
            Some((_, b)) => String::from_utf8_lossy(&b).into_owned(),
            None => String::from("Compile time assert failed."),
        };
        self.err(cond.map_or(span, |c| c.span), text);
    }

    /// `$echo e;`: `e` is a constant (c3c sema_analyse_ct_echo_stmt).
    pub(crate) fn check_ct_echo(&mut self, e: &Expr) {
        let mark = self.errors.len();
        let checked = self.check_expr(e, None);
        if self.errors.len() == mark && !self.folded_void_block(&checked) {
            let _ = self.ct_fold(&checked, "Expected a constant value");
        }
    }

    /// The format string `fmt` of `m` with each `%s` replaced by the next
    /// constant of `args` (c3c sema_expr_analyse_sprintf).
    fn ct_sprintf(&mut self, m: &Expr, fmt: &[u8], args: &[Expr]) -> Option<String> {
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.ct_value(a, None, "Expected a constant expression")?);
        }
        let (mut out, mut next, mut i) = (Vec::new(), vals.iter(), 0);
        while i < fmt.len() {
            if fmt[i] != b'%' {
                out.push(fmt[i]);
                i += 1;
                continue;
            }
            match fmt.get(i + 1) {
                Some(b'%') => out.push(b'%'),
                Some(b's') => match next.next() {
                    Some((ty, v)) => out.extend_from_slice(self.ct_text(*ty, v).as_bytes()),
                    None => {
                        self.err(m.span, "Too many arguments in format string.");
                        return None;
                    }
                },
                _ => {
                    self.err(m.span, "Only '%s' is supported for compile time sprintf.");
                    return None;
                }
            }
            i += 2;
        }
        if next.next().is_some() {
            self.err(m.span, "Too many arguments to sprintf.");
            return None;
        }
        Some(String::from_utf8_lossy(&out).into_owned())
    }

    /// The text of constant `cv` of type `ty` in a compile-time message
    /// (c3c expr_const_to_scratch_buffer).
    pub(crate) fn ct_text(&self, ty: TypeId, cv: &ConstVal) -> String {
        let flat = self.types.unwrap_distinct(ty);
        match (cv, &self.types.get(flat).kind) {
            (ConstVal::Int(_) | ConstVal::Uint(_), TypeKind::Enum(el)) => {
                let v = match cv {
                    ConstVal::Int(n) => Some(*n),
                    ConstVal::Uint(n) => i128::try_from(*n).ok(),
                    _ => None,
                };
                match el.variants.iter().find(|x| Some(x.value) == v) {
                    Some(x) => x.name.clone(),
                    None => format!("{}", v.unwrap_or(0)),
                }
            }
            (ConstVal::Int(n), _) => format!("{n}"),
            (ConstVal::Uint(n), _) => format!("{n}"),
            (ConstVal::Bool(b), _) => String::from(if *b { "true" } else { "false" }),
            (ConstVal::Float(f), _) => fmt_g(*f),
            (ConstVal::String(b), _) => String::from_utf8_lossy(b).into_owned(),
            (ConstVal::Bytes(_), _) => String::from("<binary data>"),
            (ConstVal::Null, _) => String::from("null"),
            (ConstVal::Typeid(raw), _) => match self.find_type_by_stable_id(*raw) {
                Some(t) => super::eval::short_type_display(&self.types, t),
                None => format!("{raw:#x}"),
            },
            (ConstVal::Fault(id), _) => id
                .checked_sub(1)
                .and_then(|i| self.faults.get(i as usize))
                .map_or_else(|| String::from("null"), |f| f.name.clone()),
            (ConstVal::List(items), _) if items.is_empty() => String::from("{}"),
            (ConstVal::List(items), _) => {
                let elem = (self
                    .types
                    .array_info(ty)
                    .or_else(|| self.types.vector_info(ty)))
                .map_or(ty, |(e, _)| e);
                let parts: Vec<String> = items.iter().map(|x| self.ct_text(elem, x)).collect();
                format!("{{ {} }}", parts.join(", "))
            }
            _ => String::from("<constant>"),
        }
    }

    /// `lhs &&& rhs` or `lhs ||| rhs`: the left side is a constant boolean,
    /// and the right side is checked only when the left does not decide, and
    /// is the result, folded when it is constant (c3c
    /// sema_expr_analyse_ct_and_or).
    pub(crate) fn check_ct_and_or(
        &mut self,
        is_and: bool,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> TypedExpr {
        let refusal = "Expected this to evaluate to a constant boolean";
        let bool_const = |b: bool| TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Bool(b)),
            ty: TypeId::BOOL,
            span,
        };
        let left = match self.ct_value(lhs, None, refusal) {
            Some((TypeId::BOOL, ConstVal::Bool(b))) => b,
            Some(_) => {
                self.err(lhs.span, alloc::format!("{refusal}."));
                return bool_const(false);
            }
            None => return bool_const(false),
        };
        if left != is_and {
            return bool_const(left);
        }
        let r = self.check_expr(rhs, Some(TypeId::BOOL));
        if r.ty == TypeId::BOOL
            && let Some(ConstVal::Bool(b)) = self.fold_const(&r)
        {
            return bool_const(b);
        }
        self.coerce_expr(r, TypeId::BOOL)
    }

    pub(super) fn check_const_input(
        &mut self,
        e: &Expr,
        expected: Option<TypeId>,
    ) -> Option<TypedExpr> {
        let mark = self.errors.len();
        let mut te = self.check_expr(e, expected);
        if let Some(ty) = expected {
            te = self.coerce_expr(te, ty);
        }
        (self.errors.len() == mark).then_some(te)
    }

    /// The type and value of `e` checked as run-time code is and folded,
    /// converted to `expected` when given; None after an error, and without
    /// one when `e` has no value.
    pub(crate) fn checked_const(
        &mut self,
        e: &Expr,
        expected: Option<TypeId>,
    ) -> Option<(TypeId, ConstVal)> {
        let te = self.check_const_input(e, expected)?;
        Some((te.ty, self.fold_const(&te)?))
    }

    /// A compile-time value of `e`, converted to `expected` when given.
    pub(crate) fn ct_value(
        &mut self,
        e: &Expr,
        expected: Option<TypeId>,
        refusal: &str,
    ) -> Option<(TypeId, ConstVal)> {
        let te = self.check_const_input(e, expected)?;
        let v = self.ct_fold(&te, refusal)?;
        Some((te.ty, v))
    }

    /// Folds the checked compile-time expression `te`; without a value,
    /// `refusal` is reported with the construct that has none.
    fn ct_fold(&mut self, te: &TypedExpr, refusal: &str) -> Option<ConstVal> {
        let mut temps = FoldTemps::new();
        if let Some(v) = self.fold_const_in(te, &mut temps) {
            return Some(v);
        }
        let what = temps.refused.unwrap_or("an operation");
        self.err(te.span, alloc::format!("{refusal}; {what} here has none."));
        None
    }

    /// The case a compile-time `$switch` takes, as an index into `cases`,
    /// `Some(None)` for its default, and `None` after an error (c3c
    /// sema_analyse_ct_switch_stmt). Every case of a scrutinee is checked; a
    /// `$switch` without one stops at the first true case.
    pub(crate) fn ct_switch_case<T>(
        &mut self,
        scrut: Option<&Expr>,
        cases: &[(Vec<CasePattern>, Vec<T>)],
    ) -> Option<Option<usize>> {
        let Some(scrut) = scrut else {
            for (i, (pats, _)) in cases.iter().enumerate() {
                for p in pats {
                    let CasePattern::Single(e) = p else {
                        self.err(
                            pattern_span(p),
                            "$case ranges are only allowed for integers.",
                        );
                        return None;
                    };
                    match self.ct_value(e, Some(TypeId::BOOL), CASE_CONST)? {
                        (_, ConstVal::Bool(true)) => return Some(Some(i)),
                        (_, ConstVal::Bool(false)) => {}
                        _ => {
                            self.err(e.span, "The $case must have a constant expression.");
                            return None;
                        }
                    }
                }
            }
            return Some(None);
        };
        if let Some(t) = self.try_resolve_expr_as_type_id(scrut) {
            return self.ct_type_switch_case(t, cases);
        }
        let (ty, v) = self.ct_value(scrut, None, CT_EVAL)?;
        if let ConstVal::Typeid(raw) = v
            && let Some(t) = self.find_type_by_stable_id(raw)
        {
            return self.ct_type_switch_case(t, cases);
        }
        let flat = self.types.unwrap_distinct(ty);
        let (is_int, ok) = match &self.types.get(flat).kind {
            TypeKind::Enum(el) => (el.is_constset, true),
            TypeKind::Int { .. } => (true, true),
            TypeKind::Float { .. } | TypeKind::Bool => (false, true),
            _ => (
                false,
                matches!(v, ConstVal::String(_)) && self.types.is_slice(flat),
            ),
        };
        if !ok {
            let msg = "Only types, strings, enums, integers, floats and booleans may be used with '$switch'.";
            self.err(scrut.span, msg);
            return None;
        }
        let (mut seen, mut taken) = (Vec::<(ConstVal, ConstVal)>::new(), None);
        for (i, (pats, _)) in cases.iter().enumerate() {
            for p in pats {
                let (lo_e, hi_e) = match p {
                    CasePattern::Single(e) => (e, None),
                    CasePattern::Range(lo, hi) if is_int => (lo, Some(hi)),
                    CasePattern::Range(_, hi) => {
                        self.err(hi.span, "$case ranges are only allowed for integers.");
                        return None;
                    }
                    CasePattern::Type(te) => {
                        let msg = format!(
                            "A value of type {} was expected here, not a type.",
                            self.types.type_name(ty)
                        );
                        self.err(te.span, msg);
                        return None;
                    }
                };
                let (_, lo) = self.ct_value(lo_e, Some(ty), CASE_CONST)?;
                let hi = match hi_e {
                    Some(h) => {
                        let (_, hv) = self.ct_value(h, Some(ty), CASE_CONST)?;
                        if self.ct_holds(BinaryOp::Gt, &lo, &hv) {
                            let msg = "The end of a range must be less or equal to the beginning.";
                            self.err(h.span, msg);
                            return None;
                        }
                        hv
                    }
                    None => lo.clone(),
                };
                if seen.iter().any(|(a, b)| self.ct_overlap(&lo, &hi, a, b)) {
                    let msg = format!("'{}' appears more than once.", self.ct_text(ty, &lo));
                    self.err(pattern_span(p), msg);
                    return None;
                }
                if taken.is_none() && self.ct_overlap(&v, &v, &lo, &hi) {
                    taken = Some(i);
                }
                seen.push((lo, hi));
            }
        }
        Some(taken)
    }

    /// The case a `$switch` over type `t` takes: the first whose type `t`
    /// is a subtype of.
    fn ct_type_switch_case<T>(
        &mut self,
        t: TypeId,
        cases: &[(Vec<CasePattern>, Vec<T>)],
    ) -> Option<Option<usize>> {
        let scrut = self.types.stable_typeid(t);
        let (mut seen, mut taken) = (Vec::new(), None);
        for (i, (pats, _)) in cases.iter().enumerate() {
            for p in pats {
                let case = match p {
                    CasePattern::Type(te) => Some(self.resolve_type(te)),
                    CasePattern::Single(e) => match self.try_resolve_expr_as_type_id(e) {
                        Some(c) => Some(c),
                        None => match self.ct_value(e, None, CASE_CONST)? {
                            (_, ConstVal::Typeid(raw)) => self.find_type_by_stable_id(raw),
                            (cty, _) => {
                                let msg = format!(
                                    "A type was expected here not '{}'.",
                                    self.types.type_name(cty)
                                );
                                self.err(e.span, msg);
                                return None;
                            }
                        },
                    },
                    CasePattern::Range(_, hi) => {
                        self.err(hi.span, "$case ranges are only allowed for integers.");
                        return None;
                    }
                };
                let case = case?;
                let raw = self.types.stable_typeid(case);
                if seen.contains(&raw) {
                    let msg = format!("'{}' appears more than once.", self.types.type_name(case));
                    self.err(pattern_span(p), msg);
                    return None;
                }
                if taken.is_none() && self.is_stable_typeid_subtype_of(scrut, raw) {
                    taken = Some(i);
                }
                seen.push(raw);
            }
        }
        Some(taken)
    }

    /// Whether `a op b` folds to true.
    fn ct_holds(&self, op: BinaryOp, a: &ConstVal, b: &ConstVal) -> bool {
        matches!(
            self.fold_binary(op, a.clone(), b.clone(), TypeId::BOOL),
            Some(ConstVal::Bool(true))
        )
    }

    /// Whether the ranges `lo..hi` and `a..b` share a value (c3c
    /// expr_const_in_range).
    fn ct_overlap(&self, lo: &ConstVal, hi: &ConstVal, a: &ConstVal, b: &ConstVal) -> bool {
        if lo == hi && a == b {
            return self.ct_holds(BinaryOp::Eq, lo, a);
        }
        !self.ct_holds(BinaryOp::Gt, lo, b) && !self.ct_holds(BinaryOp::Lt, hi, a)
    }
}

/// The refusal of an `@if` without a value (c3c).
const BOOL_ATTR: &str = "Expected a boolean compile time constant";

/// The refusal of a `$case` without a value (c3c).
const CASE_CONST: &str = "The $case must have a constant expression";

fn pattern_span(p: &CasePattern) -> Span {
    match p {
        CasePattern::Single(e) => e.span,
        CasePattern::Range(lo, hi) => lo.span.merge(hi.span),
        CasePattern::Type(te) => te.span,
    }
}

/// `f` as C's `%g` prints it: six significant digits, trailing zeros
/// removed, in exponent form below 1e-4 and from 1e6.
fn fmt_g(f: f64) -> String {
    if !f.is_finite() {
        return String::from(if f.is_nan() {
            "nan"
        } else if f < 0.0 {
            "-inf"
        } else {
            "inf"
        });
    }
    let e = format!("{f:.5e}");
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| {
        String::from(if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.')
        } else {
            s
        })
    };
    if (-4..6).contains(&exp) {
        trim(&format!("{f:.*}", (5 - exp) as usize))
    } else {
        format!(
            "{}e{}{:02}",
            trim(mant),
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        )
    }
}
