//! Control-flow, defer, `@naked`, stack-size, switch/`$switch`, reachability, and stack-escape checks.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::validate_casts::EvalNum;
use super::{Analyzer, LoopTarget, OperatorKind};
use crate::c3c::ast::{Attribute, BinaryOp, CasePattern, Expr, ExprKind, SwitchCase, UnaryOp};
use crate::c3c::hir::{
    C3Builtin, Callee, LocalId, TypedCasePattern, TypedExpr, TypedExprKind, TypedStmt,
    TypedStmtKind, TypedSwitchCase,
};
use crate::c3c::span::Span;
use crate::c3c::types::{ConstVal, TypeId, TypeKind};

pub(crate) const DEFAULT_STACK_OBJECT_SIZE: u64 = 64 * 1024;

impl Analyzer {
    pub(crate) fn check_stack_object_size(&mut self, ty: TypeId, is_local_var: bool, span: Span) {
        if self.in_global_init || self.in_unevaluated_context || self.cur_fn_id.is_none() {
            return;
        }
        let sz = self.types.size_of(ty);
        if sz > DEFAULT_STACK_OBJECT_SIZE {
            let kb = sz.div_ceil(1024);
            if is_local_var {
                self.err(
                    span,
                    format!(
                        "The size of this local variable ({kb} Kb) exceeds the maximum allowed (64 Kb)."
                    ),
                );
            } else {
                self.err(
                    span,
                    format!(
                        "The size of this stack allocated expression ({kb} Kb) exceeds the maximum allowed (64 Kb)."
                    ),
                );
            }
        }
    }

    pub(crate) fn check_defer_return(&mut self, span: Span) -> bool {
        if let Some(&(_, mfloor)) = self.defer_stack.last()
            && self.macro_ret_stack.len() <= mfloor
        {
            self.err(span, "Return is not allowed inside of a defer.");
            return true;
        }
        false
    }

    pub(crate) fn check_defer_rethrow(&mut self, span: Span) -> bool {
        if let Some(&(_, mfloor)) = self.defer_stack.last()
            && self.macro_ret_stack.len() <= mfloor
        {
            self.err(span, "Rethrows are not allowed inside of defers.");
            return true;
        }
        false
    }

    pub(crate) fn check_naked_rethrow(&mut self, span: Span) -> bool {
        if self.cur_fn_is_naked {
            self.err(span, "Rethrow is not allowed in a '@naked' function.");
            return true;
        }
        false
    }

    pub(crate) fn check_naked_param_access(&mut self, lid: LocalId, span: Span) {
        if !self.in_unevaluated_context
            && self.cur_fn_is_naked
            && !self.in_inline_asm
            && self.cur_fn_param_locals.contains(&lid)
        {
            self.err(
                span,
                "Parameters may not be directly accessed in '@naked' functions.",
            );
        }
    }

    pub(crate) fn resolve_loop_target_checked(
        &mut self,
        label: Option<&str>,
        allow_switch: bool,
        is_break: bool,
        span: Span,
    ) -> Option<u32> {
        let defer_floor = self.defer_stack.last().map_or(0, |&(lf, _)| lf);
        let kw = if is_break { "break" } else { "continue" };
        for (idx, l) in self.loop_stack.iter().enumerate().rev() {
            if !allow_switch && (l.is_switch || l.is_break_only) {
                continue;
            }
            if l.is_break_only && label.is_none() {
                continue;
            }
            let matched = match label {
                Some(want) => l.label.as_deref() == Some(want),
                None => true,
            };
            if matched {
                if idx < defer_floor {
                    if label.is_some() {
                        self.err(span, format!("You cannot {kw} out of a defer."));
                    } else {
                        self.err(span, format!("There is no valid target for '{kw}'."));
                    }
                    return None;
                }
                return Some(l.label_id);
            }
        }
        self.err(span, format!("There is no valid target for '{kw}'."));
        None
    }

    pub(crate) fn find_nextcase_switch(
        &mut self,
        label: Option<&str>,
        span: Span,
    ) -> Option<LoopTarget> {
        let defer_floor = self.defer_stack.last().map_or(0, |&(lf, _)| lf);
        for (idx, l) in self.loop_stack.iter().enumerate().rev() {
            if !l.is_switch {
                continue;
            }
            let matched = match label {
                Some(name) => l.label.as_deref() == Some(name),
                None => true,
            };
            if matched {
                if idx < defer_floor {
                    self.err(span, "No matching switch could be found.");
                    return None;
                }
                return Some(l.clone());
            }
        }
        self.err(span, "No matching switch could be found.");
        None
    }

    pub(crate) fn has_direct_eq_overload(&self, tid: TypeId) -> bool {
        self.operators.contains_key(&(tid, OperatorKind::Eq))
            || self
                .macro_operators
                .contains_key(&(tid, OperatorKind::Eq, false))
            || self
                .macro_operators
                .contains_key(&(tid, OperatorKind::Eq, true))
    }

    pub(crate) fn is_type_switchable(&self, tid: TypeId) -> bool {
        if self.has_direct_eq_overload(tid) {
            return true;
        }
        let mut cur = tid;
        for _ in 0..16 {
            match &self.types.get(cur).kind {
                TypeKind::Distinct {
                    inner, is_inline, ..
                } => {
                    if *is_inline {
                        cur = *inner;
                        continue;
                    }
                    // Plain non-inline typedef of a primitive/enum/pointer/slice/bitstruct/vector
                    // supports built-in equality, EXCEPT when the underlying type is a Struct/Union!
                    let unw = self.types.unwrap_distinct(*inner);
                    return !matches!(
                        self.types.get(unw).kind,
                        TypeKind::Struct(_) | TypeKind::Void | TypeKind::Optional(_)
                    ) && !tid.is_ct_only();
                }
                TypeKind::Struct(_) | TypeKind::Void | TypeKind::Optional(_) => return false,
                _ => return !cur.is_ct_only(),
            }
        }
        false
    }

    fn is_int_or_enum_switch_type(&self, tid: TypeId) -> bool {
        if self.has_direct_eq_overload(tid) {
            return false;
        }
        let unw = self.types.unwrap_distinct(tid);
        self.types.is_int(unw) || matches!(self.types.get(unw).kind, TypeKind::Enum(_))
    }

    fn is_jump_table_eligible_switch_type(&self, tid: TypeId) -> bool {
        if self.has_direct_eq_overload(tid) {
            return false;
        }
        let unw = self.types.unwrap_distinct(tid);
        self.types.is_int(unw)
            || self.types.is_bool(unw)
            || matches!(self.types.get(unw).kind, TypeKind::Enum(_))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn validate_switch_stmt(
        &mut self,
        scrut_ty: Option<TypeId>,
        scrut_span: Span,
        attrs: &[Attribute],
        ast_cases: &[SwitchCase],
        typed_cases: &[TypedSwitchCase],
        default_idx: Option<usize>,
        nextcases: &[(TypedExpr, Span)],
        sw_span: Span,
    ) {
        let exp_attrs = self.expand_attrs(attrs);
        if let Some(sty) = scrut_ty {
            if !self.is_type_switchable(sty) {
                self.err(
                    scrut_span,
                    format!(
                        "You cannot switch over '{}'. Only types that support '==' may be used.",
                        self.types.type_name(sty)
                    ),
                );
                return;
            }
            if super::has_attr(&exp_attrs, "jump") && !self.is_jump_table_eligible_switch_type(sty)
            {
                self.err(
                    sw_span,
                    "Switch with overloaded '==' cannot use a jump table.",
                );
            }
        } else if super::has_attr(&exp_attrs, "jump") {
            self.err(sw_span, "Expressionless switch cannot use a jump table.");
        }

        let is_int_enum = scrut_ty.is_some_and(|t| self.is_int_or_enum_switch_type(t));
        let is_unsigned_int_enum = scrut_ty.is_some_and(|t| self.is_unsigned_switch_type(t));
        let is_if_chain = scrut_ty.is_none_or(|t| !self.is_jump_table_eligible_switch_type(t));

        let mut int_intervals: Vec<(i128, i128)> = Vec::new();
        let mut uint_intervals: Vec<(u128, u128)> = Vec::new();
        let mut seen_bools: BTreeSet<bool> = BTreeSet::new();
        let mut seen_strings: BTreeSet<Vec<u8>> = BTreeSet::new();
        let mut seen_floats: BTreeSet<u64> = BTreeSet::new();
        let mut seen_faults: BTreeSet<u32> = BTreeSet::new();
        let mut seen_typeids: BTreeSet<u64> = BTreeSet::new();
        let mut seen_null = false;
        let mut any_runtime_case = false;

        for (ast_c, ty_c) in ast_cases.iter().zip(typed_cases.iter()) {
            for (ast_p, ty_p) in ast_c.patterns.iter().zip(ty_c.patterns.iter()) {
                match (ast_p, ty_p) {
                    (CasePattern::Range(lo_ast, hi_ast), TypedCasePattern::Range(vlo, vhi)) => {
                        if scrut_ty == Some(TypeId::TYPEID) {
                            self.err(
                                lo_ast.span.merge(hi_ast.span),
                                "Case ranges are not allowed when switching on a typeid.",
                            );
                            continue;
                        }
                        if !is_int_enum {
                            let tname = scrut_ty
                                .map(|t| self.types.type_name(t))
                                .unwrap_or_else(|| String::from("bool"));
                            self.err(
                                lo_ast.span.merge(hi_ast.span),
                                format!(
                                    "Ranges are not supported for switching over '{tname}'; ranges must be constant integers or enum values."
                                ),
                            );
                            continue;
                        }
                        if is_unsigned_int_enum {
                            let lo_num = self.eval_case_uint_const(vlo);
                            let hi_num = self.eval_case_uint_const(vhi);
                            let (Some(lo_v), Some(hi_v)) = (lo_num, hi_num) else {
                                self.err(
                                    lo_ast.span.merge(hi_ast.span),
                                    "Ranges must be constant integers or enum values, but this is not an integer.",
                                );
                                any_runtime_case = true;
                                continue;
                            };
                            if lo_v > hi_v {
                                self.err(
                                    lo_ast.span.merge(hi_ast.span),
                                    format!(
                                        "The range is not valid because the first value ({lo_v}) is greater than the second ({hi_v})."
                                    ),
                                );
                                continue;
                            }
                            if uint_intervals.iter().any(|&(a, b)| lo_v <= b && hi_v >= a) {
                                self.err(
                                    lo_ast.span.merge(hi_ast.span),
                                    "The same case value appears more than once.",
                                );
                            } else {
                                uint_intervals.push((lo_v, hi_v));
                            }
                        } else {
                            let lo_num = self.eval_case_int_const(vlo);
                            let hi_num = self.eval_case_int_const(vhi);
                            let (Some(lo_v), Some(hi_v)) = (lo_num, hi_num) else {
                                self.err(
                                    lo_ast.span.merge(hi_ast.span),
                                    "Ranges must be constant integers or enum values, but this is not an integer.",
                                );
                                any_runtime_case = true;
                                continue;
                            };
                            if lo_v > hi_v {
                                self.err(
                                    lo_ast.span.merge(hi_ast.span),
                                    format!(
                                        "The range is not valid because the first value ({lo_v}) is greater than the second ({hi_v})."
                                    ),
                                );
                                continue;
                            }
                            if int_intervals.iter().any(|&(a, b)| lo_v <= b && hi_v >= a) {
                                self.err(
                                    lo_ast.span.merge(hi_ast.span),
                                    "The same case value appears more than once.",
                                );
                            } else {
                                int_intervals.push((lo_v, hi_v));
                            }
                        }
                    }
                    (_, TypedCasePattern::Value(ve)) => {
                        let pspan = ve.span;
                        if is_int_enum {
                            if is_unsigned_int_enum {
                                if let Some(v) = self.eval_case_uint_const(ve) {
                                    if uint_intervals.iter().any(|&(a, b)| v >= a && v <= b) {
                                        self.err(
                                            pspan,
                                            "The same case value appears more than once.",
                                        );
                                    } else {
                                        uint_intervals.push((v, v));
                                    }
                                } else {
                                    any_runtime_case = true;
                                }
                            } else if let Some(v) = self.eval_case_int_const(ve) {
                                if int_intervals.iter().any(|&(a, b)| v >= a && v <= b) {
                                    self.err(pspan, "The same case value appears more than once.");
                                } else {
                                    int_intervals.push((v, v));
                                }
                            } else {
                                any_runtime_case = true;
                            }
                            continue;
                        }
                        let unw_sty = scrut_ty.map(|t| self.types.unwrap_distinct(t));
                        if unw_sty.is_some_and(|t| self.types.is_float(t)) {
                            if let Some(EvalNum::Float(f)) = self.eval_typed_const_num(ve)
                                && f.is_nan()
                            {
                                self.err(pspan, "A NaN case can never match.");
                                continue;
                            }
                            if let CasePattern::Single(raw_e) = ast_p
                                && let Some(f) = direct_float_literal(raw_e)
                            {
                                let bits = if f == 0.0 {
                                    0.0f64.to_bits()
                                } else {
                                    f.to_bits()
                                };
                                if !seen_floats.insert(bits) {
                                    self.err(pspan, "The same case value appears more than once.");
                                }
                            } else {
                                any_runtime_case = true;
                            }
                            continue;
                        }
                        if unw_sty == Some(TypeId::BOOL) || scrut_ty.is_none() {
                            if let CasePattern::Single(raw_e) = ast_p
                                && let ExprKind::BoolLit(b) = raw_e.kind
                            {
                                if !seen_bools.insert(b) {
                                    self.err(pspan, "The same case value appears more than once.");
                                }
                            } else {
                                any_runtime_case = true;
                            }
                            continue;
                        }
                        if unw_sty == Some(TypeId::FAULT) {
                            if let TypedExprKind::Const(ConstVal::Fault(fid)) = ve.kind {
                                if !seen_faults.insert(fid) {
                                    self.err(pspan, "The same case value appears more than once.");
                                }
                            } else {
                                any_runtime_case = true;
                            }
                            continue;
                        }
                        if unw_sty == Some(TypeId::TYPEID) {
                            if let TypedExprKind::Const(ConstVal::Typeid(tid)) = ve.kind {
                                if !seen_typeids.insert(tid) {
                                    self.err(pspan, "The same case value appears more than once.");
                                }
                            } else {
                                any_runtime_case = true;
                            }
                            continue;
                        }
                        if unw_sty.is_some_and(|t| self.types.is_slice(t)) {
                            if let CasePattern::Single(raw_e) = ast_p
                                && let ExprKind::StringLit(ref b) | ExprKind::BytesLit(ref b) =
                                    raw_e.kind
                            {
                                if !seen_strings.insert(b.clone()) {
                                    self.err(pspan, "The same case value appears more than once.");
                                }
                            } else {
                                any_runtime_case = true;
                            }
                            continue;
                        }
                        if unw_sty.is_some_and(|t| self.types.is_ptr(t)) {
                            if let CasePattern::Single(raw_e) = ast_p
                                && matches!(raw_e.kind, ExprKind::Null)
                            {
                                if seen_null {
                                    self.err(pspan, "The same case value appears more than once.");
                                }
                                seen_null = true;
                            } else {
                                any_runtime_case = true;
                            }
                            continue;
                        }
                        any_runtime_case = true;
                    }
                    _ => {}
                }
            }
        }

        if let Some(di) = default_idx
            && di + 1 < ast_cases.len()
            && (is_if_chain || any_runtime_case)
        {
            self.err(
                ast_cases[di + 1].span,
                "'default' must be the last case in this switch because its cases are evaluated in order.",
            );
        }

        // Validate `nextcase <const>` against non-default constant cases when switch has no
        // overloaded `==` and no runtime `case` expressions (`sema_stmts.c:2367-2383`).
        if let Some(sty) = scrut_ty
            && !self.has_direct_eq_overload(sty)
            && !any_runtime_case
        {
            for (nc_expr, nc_span) in nextcases {
                if is_int_enum && is_unsigned_int_enum {
                    if let Some(v) = self.eval_case_uint_const(nc_expr)
                        && !uint_intervals.iter().any(|&(a, b)| v >= a && v <= b)
                    {
                        self.err(
                            *nc_span,
                            format!(
                                "There is no 'case {v}' in the switch, please check if a case is missing or if this value is incorrect."
                            ),
                        );
                    }
                } else if is_int_enum
                    && let Some(v) = self.eval_case_int_const(nc_expr)
                    && !int_intervals.iter().any(|&(a, b)| v >= a && v <= b)
                {
                    self.err(
                        *nc_span,
                        format!(
                            "There is no 'case {v}' in the switch, please check if a case is missing or if this value is incorrect."
                        ),
                    );
                } else if self.types.unwrap_distinct(sty) == TypeId::TYPEID
                    && let TypedExprKind::Const(ConstVal::Typeid(tid)) = nc_expr.kind
                    && !seen_typeids.contains(&tid)
                {
                    self.err(*nc_span, "There is no matching type case in the switch.");
                }
            }
        }
    }

    fn is_unsigned_switch_type(&self, tid: TypeId) -> bool {
        let unw = self.types.unwrap_distinct(tid);
        let repr = match &self.types.get(unw).kind {
            TypeKind::Enum(el) => self.types.underlying_repr(el.backing),
            _ => unw,
        };
        matches!(
            self.types.get(repr).kind,
            TypeKind::Int { signed: false, .. }
        )
    }

    pub(crate) fn eval_case_int_const(&self, e: &TypedExpr) -> Option<i128> {
        match self.eval_typed_const_num(e)? {
            EvalNum::Signed(v) => Some(v),
            EvalNum::Unsigned(u) => Some(u as i128),
            EvalNum::Float(_) => None,
        }
    }

    fn eval_case_uint_const(&self, e: &TypedExpr) -> Option<u128> {
        match self.eval_typed_const_num(e)? {
            EvalNum::Unsigned(u) => Some(u),
            EvalNum::Signed(v) => Some(v as u128),
            EvalNum::Float(_) => None,
        }
    }

    pub(crate) fn validate_ct_switch<T>(
        &mut self,
        expr: Option<&Expr>,
        cases: &[(Vec<CasePattern>, Vec<T>)],
        span: Span,
    ) {
        let Some(scrut) = expr else {
            return;
        };
        let err_mark = self.errors.len();
        let scrut_eval = self.eval_const_typed(scrut);
        if self.errors.len() > err_mark {
            return;
        }
        let Some((sty, sv)) = scrut_eval else {
            if let Some(tid) = self.try_resolve_expr_as_type_id(scrut) {
                self.validate_ct_type_switch_cases(cases, Some(tid));
                return;
            }
            self.err(
                scrut.span,
                "Compile time switch expression must evaluate to a constant.",
            );
            return;
        };
        if matches!(sv, ConstVal::List(_) | ConstVal::Member { .. })
            || matches!(
                self.types.get(self.types.unwrap_distinct(sty)).kind,
                TypeKind::Struct(_) | TypeKind::Array { .. } | TypeKind::Vector { .. }
            )
        {
            self.err(
                scrut.span,
                "Only types, strings, enums, integers, floats and booleans may be used in a '$switch'.",
            );
            return;
        }
        if matches!(sv, ConstVal::Typeid(_)) {
            let init_tid = if let ConstVal::Typeid(raw) = sv {
                self.find_type_by_stable_id(raw)
            } else {
                None
            };
            self.validate_ct_type_switch_cases(cases, init_tid);
            return;
        }

        let unw_sty = self.types.unwrap_distinct(sty);
        let is_int_or_enum =
            self.types.is_int(unw_sty) || matches!(self.types.get(unw_sty).kind, TypeKind::Enum(_));
        let is_unsigned_int = self
            .types
            .int_info(self.types.underlying_repr(unw_sty))
            .is_some_and(|(_, signed)| !signed);
        let mut int_ranges: Vec<(i128, i128)> = Vec::new();
        let mut uint_ranges: Vec<(u128, u128)> = Vec::new();
        let mut seen_strs: BTreeSet<Vec<u8>> = BTreeSet::new();
        let mut seen_bools: BTreeSet<bool> = BTreeSet::new();
        let mut seen_floats: BTreeSet<u64> = BTreeSet::new();

        for (pats, _) in cases {
            for p in pats {
                match p {
                    CasePattern::Range(lo, hi) => {
                        if !is_int_or_enum {
                            self.err(
                                lo.span.merge(hi.span),
                                "$case ranges are only allowed for integers or enums.",
                            );
                            continue;
                        }
                        let (Some((lty, lv)), Some((hty, hv))) =
                            (self.eval_const_typed(lo), self.eval_const_typed(hi))
                        else {
                            self.err(lo.span, "$case range bounds must be constant integers.");
                            continue;
                        };
                        if !self.ct_case_type_matches(unw_sty, lty, &lv)
                            || !self.ct_case_type_matches(unw_sty, hty, &hv)
                        {
                            self.err(
                                lo.span.merge(hi.span),
                                format!(
                                    "$case value does not match '$switch' type '{}'.",
                                    self.types.type_name(sty)
                                ),
                            );
                            continue;
                        }
                        if is_unsigned_int {
                            let (Some(a), Some(b)) = (const_to_u128(&lv), const_to_u128(&hv))
                            else {
                                continue;
                            };
                            if a > b {
                                self.err(lo.span.merge(hi.span), "Invalid '$case' range.");
                            } else if uint_ranges.iter().any(|&(x, y)| a <= y && b >= x) {
                                self.err(
                                    lo.span.merge(hi.span),
                                    format!("'{a}' appears more than once in '$switch'."),
                                );
                            } else {
                                uint_ranges.push((a, b));
                            }
                        } else {
                            let (Some(a), Some(b)) = (const_to_i128(&lv), const_to_i128(&hv))
                            else {
                                continue;
                            };
                            if a > b {
                                self.err(lo.span.merge(hi.span), "Invalid '$case' range.");
                            } else if int_ranges.iter().any(|&(x, y)| a <= y && b >= x) {
                                self.err(
                                    lo.span.merge(hi.span),
                                    format!("'{a}' appears more than once in '$switch'."),
                                );
                            } else {
                                int_ranges.push((a, b));
                            }
                        }
                    }
                    CasePattern::Single(ce) => {
                        if let Some((cty, cv)) = self.eval_const_typed(ce) {
                            if !self.ct_case_type_matches(unw_sty, cty, &cv) {
                                self.err(
                                    ce.span,
                                    format!(
                                        "$case type '{}' does not match '$switch' type '{}'.",
                                        self.types.type_name(cty),
                                        self.types.type_name(sty)
                                    ),
                                );
                                continue;
                            }
                            if is_int_or_enum {
                                if is_unsigned_int {
                                    if let Some(v) = const_to_u128(&cv) {
                                        if uint_ranges.iter().any(|&(x, y)| v >= x && v <= y) {
                                            self.err(
                                                ce.span,
                                                format!(
                                                    "'{v}' appears more than once in '$switch'."
                                                ),
                                            );
                                        } else {
                                            uint_ranges.push((v, v));
                                        }
                                    }
                                } else if let Some(v) = const_to_i128(&cv) {
                                    if int_ranges.iter().any(|&(x, y)| v >= x && v <= y) {
                                        self.err(
                                            ce.span,
                                            format!("'{v}' appears more than once in '$switch'."),
                                        );
                                    } else {
                                        int_ranges.push((v, v));
                                    }
                                }
                            } else if let ConstVal::String(b) | ConstVal::Bytes(b) = cv {
                                if !seen_strs.insert(b) {
                                    self.err(ce.span, "Duplicate '$case' value in '$switch'.");
                                }
                            } else if let ConstVal::Bool(b) = cv {
                                if !seen_bools.insert(b) {
                                    self.err(ce.span, "Duplicate '$case' value in '$switch'.");
                                }
                            } else if let ConstVal::Float(f) = cv {
                                let bits = if f == 0.0 {
                                    0.0f64.to_bits()
                                } else {
                                    f.to_bits()
                                };
                                if !seen_floats.insert(bits) {
                                    self.err(ce.span, "Duplicate '$case' value in '$switch'.");
                                }
                            }
                        } else if let ExprKind::Ident(ref vname) = ce.kind
                            && let TypeKind::Enum(ref el) = self.types.get(unw_sty).kind
                            && let Some(v) = el.variants.iter().find(|v| &v.name == vname)
                        {
                            let val = v.value;
                            if int_ranges.iter().any(|&(x, y)| val >= x && val <= y) {
                                self.err(
                                    ce.span,
                                    format!("'{vname}' appears more than once in '$switch'."),
                                );
                            } else {
                                int_ranges.push((val, val));
                            }
                        }
                    }
                    CasePattern::Type(te) => {
                        self.err(
                            te.span,
                            format!(
                                "Unexpected type in '$case' for '$switch' of type '{}'.",
                                self.types.type_name(sty)
                            ),
                        );
                    }
                }
            }
        }
        let _ = span;
    }

    fn ct_case_type_matches(&self, scrut_unw: TypeId, case_ty: TypeId, cv: &ConstVal) -> bool {
        let cu = self.types.unwrap_distinct(case_ty);
        if self.types.is_int(scrut_unw)
            || matches!(self.types.get(scrut_unw).kind, TypeKind::Enum(_))
        {
            return (self.types.is_int(cu) || matches!(self.types.get(cu).kind, TypeKind::Enum(_)))
                && matches!(cv, ConstVal::Int(_) | ConstVal::Uint(_));
        }
        if self.types.is_float(scrut_unw) {
            return self.types.is_float(cu) || self.types.is_int(cu);
        }
        if self.types.is_bool(scrut_unw) {
            return self.types.is_bool(cu) && matches!(cv, ConstVal::Bool(_));
        }
        if self.types.is_slice(scrut_unw) {
            return matches!(cv, ConstVal::String(_) | ConstVal::Bytes(_));
        }
        true
    }

    fn validate_ct_type_switch_cases<T>(
        &mut self,
        cases: &[(Vec<CasePattern>, Vec<T>)],
        _scrut_tid: Option<TypeId>,
    ) {
        let mut seen_tids: BTreeSet<u64> = BTreeSet::new();
        for (pats, _) in cases {
            for p in pats {
                match p {
                    CasePattern::Range(lo, hi) => {
                        self.err(
                            lo.span.merge(hi.span),
                            "$case ranges are only allowed for integers or enums.",
                        );
                    }
                    CasePattern::Type(te) => {
                        let tid = self.resolve_type(te);
                        let is_f128 = (tid == TypeId::DOUBLE
                            && te.span.end.saturating_sub(te.span.start) == 8
                            && matches!(
                                te.kind,
                                crate::c3c::ast::TypeExprKind::Prim(
                                    crate::c3c::ast::PrimType::Double
                                )
                            ))
                            || matches!(
                                &te.kind,
                                crate::c3c::ast::TypeExprKind::Named { path, generic_args }
                                    if generic_args.is_empty() && path.len() == 1 && path[0] == "float128"
                            );
                        let raw = if is_f128 {
                            u64::MAX - 1
                        } else {
                            self.types.stable_typeid(tid)
                        };
                        if !seen_tids.insert(raw) {
                            self.err(
                                te.span,
                                format!(
                                    "'{}' appears more than once in '$switch'.",
                                    self.types.type_name(tid)
                                ),
                            );
                        }
                    }
                    CasePattern::Single(ce) => {
                        if let Some(tid) = self.try_resolve_expr_as_type_id(ce) {
                            let is_f128 = (tid == TypeId::DOUBLE
                                && ce.span.end.saturating_sub(ce.span.start) == 8)
                                || matches!(
                                    &ce.kind,
                                    ExprKind::Ident(n) if n == "float128"
                                )
                                || matches!(
                                    &ce.kind,
                                    ExprKind::TypeProp { ty, .. }
                                        if matches!(
                                            &ty.kind,
                                            crate::c3c::ast::TypeExprKind::Named { path, generic_args }
                                                if generic_args.is_empty() && path.len() == 1 && path[0] == "float128"
                                        )
                                );
                            let raw = if is_f128 {
                                u64::MAX - 1
                            } else {
                                self.types.stable_typeid(tid)
                            };
                            if !seen_tids.insert(raw) {
                                self.err(
                                    ce.span,
                                    format!(
                                        "'{}' appears more than once in '$switch'.",
                                        self.types.type_name(tid)
                                    ),
                                );
                            }
                        } else if let Some((_, ConstVal::Typeid(raw))) = self.eval_const_typed(ce) {
                            if !seen_tids.insert(raw) {
                                let tname = self
                                    .find_type_by_stable_id(raw)
                                    .map(|t| self.types.type_name(t))
                                    .unwrap_or_else(|| String::from("type"));
                                self.err(
                                    ce.span,
                                    format!("'{tname}' appears more than once in '$switch'."),
                                );
                            }
                        } else {
                            let got = self
                                .eval_const_typed(ce)
                                .map(|(t, _)| self.types.type_name(t))
                                .unwrap_or_else(|| String::from("value"));
                            self.err(ce.span, format!("A type was expected here not '{got}'."));
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn check_fn_missing_return(&mut self, body: &[TypedStmt], span: Span) {
        if !self.stmts_always_exit_fn(body) {
            self.err(
                span,
                format!(
                    "Missing return statement at the end of function '{}'.",
                    self.cur_fn_name
                ),
            );
        }
    }

    pub(crate) fn stmts_always_exit_fn(&self, stmts: &[TypedStmt]) -> bool {
        let mut enclosed = BTreeSet::new();
        self.stmts_always_exit_fn_with(stmts, &mut enclosed)
    }

    fn stmts_always_exit_fn_with(&self, stmts: &[TypedStmt], enclosed: &mut BTreeSet<u32>) -> bool {
        for s in stmts {
            if stmt_has_unescaped_jump(s, enclosed) {
                return false;
            }
            if self.stmt_always_exits_fn_with(s, enclosed) {
                return true;
            }
        }
        false
    }

    fn stmt_always_exits_fn_with(&self, stmt: &TypedStmt, enclosed: &mut BTreeSet<u32>) -> bool {
        match &stmt.kind {
            TypedStmtKind::Return(_) | TypedStmtKind::Trap => true,
            TypedStmtKind::Expr(e) | TypedStmtKind::VarInit { init: Some(e), .. } => {
                !expr_has_unescaped_jump(e, enclosed) && self.expr_always_exits_fn(e)
            }
            TypedStmtKind::Block(ss) | TypedStmtKind::FlatBlock(ss) => {
                self.stmts_always_exit_fn_with(ss, enclosed)
            }
            TypedStmtKind::If {
                label_id,
                cond,
                then_br,
                else_br,
            } => {
                if let Some(lid) = label_id
                    && (stmt_has_break_to(then_br, *lid)
                        || else_br
                            .as_deref()
                            .is_some_and(|eb| stmt_has_break_to(eb, *lid)))
                {
                    return false;
                }
                let inserted = label_id.is_some_and(|lid| enclosed.insert(lid));
                let out = if self.is_const_truthy_cond(cond) {
                    self.stmt_always_exits_fn_with(then_br, enclosed)
                } else if self.is_const_falsy_cond(cond) {
                    else_br
                        .as_deref()
                        .is_some_and(|eb| self.stmt_always_exits_fn_with(eb, enclosed))
                } else {
                    else_br.as_deref().is_some_and(|eb| {
                        self.stmt_always_exits_fn_with(then_br, enclosed)
                            && self.stmt_always_exits_fn_with(eb, enclosed)
                    })
                };
                if inserted && let Some(lid) = label_id {
                    enclosed.remove(lid);
                }
                out
            }
            TypedStmtKind::Loop {
                label_id,
                cond,
                body,
                ..
            } => {
                let always_true = cond.as_ref().is_none_or(|c| self.is_const_truthy_cond(c));
                always_true && !stmt_has_break_to(body, *label_id)
            }
            TypedStmtKind::DoWhile {
                label_id,
                body,
                cond,
            } => {
                let always_true = cond.as_ref().is_some_and(|c| self.is_const_truthy_cond(c));
                if always_true && !stmt_has_break_to(body, *label_id) {
                    return true;
                }
                if stmt_has_break_to(body, *label_id) || stmt_has_continue_to(body, *label_id) {
                    return false;
                }
                let inserted = enclosed.insert(*label_id);
                let out = self.stmt_always_exits_fn_with(body, enclosed);
                if inserted {
                    enclosed.remove(label_id);
                }
                out
            }
            TypedStmtKind::Switch {
                label_id,
                expr,
                cases,
                default_idx,
            } => {
                if !self.is_switch_exhaustive(expr.as_ref(), cases, *default_idx)
                    || cases.is_empty()
                {
                    return false;
                }
                let inserted = enclosed.insert(*label_id);
                let mut all_exit = true;
                for (i, c) in cases.iter().enumerate() {
                    if c.stmts.is_empty() && i + 1 < cases.len() {
                        continue;
                    }
                    if stmt_list_has_break_to(&c.stmts, *label_id) {
                        all_exit = false;
                        break;
                    }
                    let ends_nextcase = c
                        .stmts
                        .last()
                        .is_some_and(|ls| matches!(ls.kind, TypedStmtKind::Nextcase { .. }));
                    if !ends_nextcase && !self.stmts_always_exit_fn_with(&c.stmts, enclosed) {
                        all_exit = false;
                        break;
                    }
                }
                if inserted {
                    enclosed.remove(label_id);
                }
                all_exit
            }
            _ => false,
        }
    }

    pub(crate) fn is_const_truthy_cond(&self, cond: &TypedExpr) -> bool {
        let inner = match &cond.kind {
            TypedExprKind::Cast {
                expr,
                to: TypeId::BOOL,
                ..
            } => expr.as_ref(),
            _ => cond,
        };
        if matches!(inner.kind, TypedExprKind::Const(ConstVal::Bool(true))) {
            return true;
        }
        self.eval_typed_const_num(inner).is_some_and(|n| match n {
            super::validate_casts::EvalNum::Signed(v) => v != 0,
            super::validate_casts::EvalNum::Unsigned(v) => v != 0,
            super::validate_casts::EvalNum::Float(v) => v != 0.0,
        })
    }

    pub(crate) fn is_const_falsy_cond(&self, cond: &TypedExpr) -> bool {
        let inner = match &cond.kind {
            TypedExprKind::Cast {
                expr,
                to: TypeId::BOOL,
                ..
            } => expr.as_ref(),
            _ => cond,
        };
        if matches!(inner.kind, TypedExprKind::Const(ConstVal::Bool(false))) {
            return true;
        }
        self.eval_typed_const_num(inner).is_some_and(|n| match n {
            super::validate_casts::EvalNum::Signed(v) => v == 0,
            super::validate_casts::EvalNum::Unsigned(v) => v == 0,
            super::validate_casts::EvalNum::Float(v) => v == 0.0,
        })
    }

    fn expr_always_exits_fn(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Builtin {
                kind: C3Builtin::Trap,
                ..
            }
            | TypedExprKind::Rethrow(_) => true,
            TypedExprKind::ForceUnwrap(sub) => {
                matches!(sub.kind, TypedExprKind::OptionalErr(_)) || self.expr_always_exits_fn(sub)
            }
            TypedExprKind::OptionalOk(sub)
            | TypedExprKind::OptionalErr(sub)
            | TypedExprKind::OptionalVal(sub)
            | TypedExprKind::Cast { expr: sub, .. }
            | TypedExprKind::Bitcast(sub)
            | TypedExprKind::VectorSplat(sub)
            | TypedExprKind::SliceLen(sub)
            | TypedExprKind::SlicePtr(sub)
            | TypedExprKind::AddrOf(sub)
            | TypedExprKind::Deref(sub)
            | TypedExprKind::Unary { expr: sub, .. }
            | TypedExprKind::Field { base: sub, .. } => self.expr_always_exits_fn(sub),
            TypedExprKind::ArrayLit(items) => items.iter().any(|it| self.expr_always_exits_fn(it)),
            TypedExprKind::StructLit { fields } => fields
                .iter()
                .any(|(_, _, fe)| self.expr_always_exits_fn(fe)),
            TypedExprKind::SliceMake { ptr, len } => {
                self.expr_always_exits_fn(ptr) || self.expr_always_exits_fn(len)
            }
            TypedExprKind::AnyMake { ptr, typeid } => {
                self.expr_always_exits_fn(ptr) || self.expr_always_exits_fn(typeid)
            }
            TypedExprKind::Index { base, index, .. } => {
                self.expr_always_exits_fn(base) || self.expr_always_exits_fn(index)
            }
            TypedExprKind::Assign { lhs, rhs } => {
                self.expr_always_exits_fn(lhs) || self.expr_always_exits_fn(rhs)
            }
            TypedExprKind::Binary {
                op: BinaryOp::LogAnd | BinaryOp::LogOr,
                lhs,
                ..
            } => self.expr_always_exits_fn(lhs),
            TypedExprKind::Binary { lhs, rhs, .. } => {
                self.expr_always_exits_fn(lhs) || self.expr_always_exits_fn(rhs)
            }
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.expr_always_exits_fn(cond)
                    || (self.expr_always_exits_fn(then_expr)
                        && self.expr_always_exits_fn(else_expr))
            }
            TypedExprKind::Call {
                callee: Callee::Direct(fid) | Callee::Extern(fid),
                args,
                ..
            } => {
                self.fn_sigs
                    .get(fid.0 as usize)
                    .is_some_and(|s| s.is_noreturn)
                    || args.iter().any(|a| self.expr_always_exits_fn(a))
            }
            TypedExprKind::Call { args, .. } => args.iter().any(|a| self.expr_always_exits_fn(a)),
            TypedExprKind::BlockExpr { stmts, value } => {
                self.stmts_always_exit_fn(stmts)
                    || value
                        .as_deref()
                        .is_some_and(|v| self.expr_always_exits_fn(v))
            }
            _ => false,
        }
    }

    fn is_switch_exhaustive(
        &self,
        expr: Option<&TypedExpr>,
        cases: &[TypedSwitchCase],
        default_idx: Option<usize>,
    ) -> bool {
        if default_idx.is_some() {
            return true;
        }
        let Some(scrut) = expr else {
            return false;
        };
        let unw = self.types.unwrap_distinct(scrut.ty);
        if unw == TypeId::BOOL {
            let mut has_t = false;
            let mut has_f = false;
            for c in cases {
                for p in &c.patterns {
                    if let TypedCasePattern::Value(ve) = p
                        && let TypedExprKind::Const(ConstVal::Bool(b)) = ve.kind
                    {
                        if b {
                            has_t = true;
                        } else {
                            has_f = true;
                        }
                    }
                }
            }
            return has_t && has_f;
        }
        if let TypeKind::Enum(ref el) = self.types.get(unw).kind
            && !el.is_inline_backing
        {
            let mut ranges: Vec<(i128, i128)> = Vec::new();
            for c in cases {
                for p in &c.patterns {
                    match p {
                        TypedCasePattern::Value(ve) => {
                            if let Some(v) = self.eval_case_int_const(ve) {
                                ranges.push((v, v));
                            }
                        }
                        TypedCasePattern::Range(lo, hi) => {
                            if let (Some(a), Some(b)) =
                                (self.eval_case_int_const(lo), self.eval_case_int_const(hi))
                            {
                                ranges.push((a, b));
                            }
                        }
                    }
                }
            }
            return el
                .variants
                .iter()
                .all(|v| ranges.iter().any(|&(a, b)| v.value >= a && v.value <= b));
        }
        false
    }

    pub(crate) fn check_return_stack_escape(
        &mut self,
        raw_expr: &Expr,
        coerced: &TypedExpr,
        span: Span,
    ) {
        if !self.macro_ret_stack.is_empty() || self.cur_fn_id.is_none() {
            return;
        }
        if matches!(&raw_expr.kind, ExprKind::InitList(es) if !es.is_empty())
            && self.types.is_slice(coerced.ty)
        {
            self.err(
                span,
                "A slice literal is allocated on the stack and will be invalid once the function returns.",
            );
            return;
        }
        if matches!(&raw_expr.kind, ExprKind::InitList(es) if es.is_empty()) {
            return;
        }
        if let Some(is_temp) = self.expr_escapes_stack_local(coerced) {
            if is_temp {
                self.err(
                    span,
                    "A pointer to a temporary value will be invalid once the function returns.",
                );
            } else {
                self.err(
                    span,
                    "A pointer to a local variable will be invalid once the function returns. Allocate the data on the heap or temp memory to return a pointer.",
                );
            }
        }
    }

    fn expr_escapes_stack_local(&self, expr: &TypedExpr) -> Option<bool> {
        match &expr.kind {
            TypedExprKind::Cast { expr: sub, .. }
            | TypedExprKind::Bitcast(sub)
            | TypedExprKind::OptionalOk(sub) => self.expr_escapes_stack_local(sub),
            TypedExprKind::SliceMake { ptr, .. } | TypedExprKind::AnyMake { ptr, .. } => {
                self.expr_escapes_stack_local(ptr)
            }
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.expr_escapes_stack_local(val),
            TypedExprKind::Ternary {
                then_expr,
                else_expr,
                ..
            } => self
                .expr_escapes_stack_local(then_expr)
                .or_else(|| self.expr_escapes_stack_local(else_expr)),
            TypedExprKind::Binary {
                op: bop @ (BinaryOp::Add | BinaryOp::Sub),
                lhs,
                rhs,
            } if self.types.is_ptr(expr.ty) => self.expr_escapes_stack_local(lhs).or_else(|| {
                (*bop == BinaryOp::Add)
                    .then(|| self.expr_escapes_stack_local(rhs))
                    .flatten()
            }),
            TypedExprKind::AddrOf(inner) => self.lvalue_rooted_at_stack_local(inner),
            _ => None,
        }
    }

    fn lvalue_rooted_at_stack_local(&self, expr: &TypedExpr) -> Option<bool> {
        match &expr.kind {
            TypedExprKind::Local(lid) => Some(self.temp_stack_locals.contains(lid)),
            TypedExprKind::Field { base, .. } => self.lvalue_rooted_at_stack_local(base),
            TypedExprKind::Index { base, .. } => {
                // `Index` on an array/vector takes a sub-object of `base`; `Index` on a `Ptr` or
                // `SlicePtr` dereferences a pointer stored in `base`, which is NOT `base`'s stack slot!
                if self.types.is_ptr(base.ty) || matches!(base.kind, TypedExprKind::SlicePtr(_)) {
                    self.expr_escapes_stack_local(base)
                } else {
                    self.lvalue_rooted_at_stack_local(base)
                }
            }
            TypedExprKind::Cast { expr: sub, .. } => {
                if self.types.is_ptr(expr.ty) {
                    self.expr_escapes_stack_local(sub)
                } else {
                    self.lvalue_rooted_at_stack_local(sub)
                }
            }
            TypedExprKind::Deref(ptr) => self.expr_escapes_stack_local(ptr),
            _ => None,
        }
    }
}

fn direct_float_literal(e: &Expr) -> Option<f64> {
    match &e.kind {
        ExprKind::FloatLit(f, _) => Some(*f),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr: sub,
        } => direct_float_literal(sub).map(|f| -f),
        ExprKind::Unary {
            op: UnaryOp::Pos,
            expr: sub,
        } => direct_float_literal(sub),
        _ => None,
    }
}

fn const_to_i128(cv: &ConstVal) -> Option<i128> {
    match cv {
        ConstVal::Int(v) => Some(*v),
        ConstVal::Uint(u) => Some(*u as i128),
        _ => None,
    }
}

fn const_to_u128(cv: &ConstVal) -> Option<u128> {
    match cv {
        ConstVal::Uint(u) => Some(*u),
        ConstVal::Int(v) if *v >= 0 => Some(*v as u128),
        _ => None,
    }
}

fn stmt_has_unescaped_jump(stmt: &TypedStmt, enclosed: &mut BTreeSet<u32>) -> bool {
    match &stmt.kind {
        TypedStmtKind::Break(l) | TypedStmtKind::BreakCatch(l) | TypedStmtKind::Continue(l) => {
            !enclosed.contains(l)
        }
        TypedStmtKind::Nextcase { .. } => enclosed.is_empty(),
        TypedStmtKind::Block(ss) | TypedStmtKind::FlatBlock(ss) => {
            ss.iter().any(|s| stmt_has_unescaped_jump(s, enclosed))
        }
        TypedStmtKind::If {
            label_id,
            cond,
            then_br,
            else_br,
        } => {
            let c_has = expr_has_unescaped_jump(cond, enclosed);
            let inserted = label_id.is_some_and(|lid| enclosed.insert(lid));
            let br_has = stmt_has_unescaped_jump(then_br, enclosed)
                || else_br
                    .as_deref()
                    .is_some_and(|eb| stmt_has_unescaped_jump(eb, enclosed));
            if inserted && let Some(lid) = label_id {
                enclosed.remove(lid);
            }
            c_has || br_has
        }
        TypedStmtKind::Loop {
            label_id,
            cond,
            step,
            body,
        } => {
            let inserted = enclosed.insert(*label_id);
            let has = cond
                .as_ref()
                .is_some_and(|c| expr_has_unescaped_jump(c, enclosed))
                || step
                    .as_ref()
                    .is_some_and(|s| expr_has_unescaped_jump(s, enclosed))
                || stmt_has_unescaped_jump(body, enclosed);
            if inserted {
                enclosed.remove(label_id);
            }
            has
        }
        TypedStmtKind::DoWhile {
            label_id,
            body,
            cond,
        } => {
            let inserted = enclosed.insert(*label_id);
            let has = stmt_has_unescaped_jump(body, enclosed)
                || cond
                    .as_ref()
                    .is_some_and(|c| expr_has_unescaped_jump(c, enclosed));
            if inserted {
                enclosed.remove(label_id);
            }
            has
        }
        TypedStmtKind::Switch {
            label_id,
            expr,
            cases,
            ..
        } => {
            let e_has = expr
                .as_ref()
                .is_some_and(|e| expr_has_unescaped_jump(e, enclosed));
            let inserted = enclosed.insert(*label_id);
            let c_has = cases
                .iter()
                .any(|c| c.stmts.iter().any(|s| stmt_has_unescaped_jump(s, enclosed)));
            if inserted {
                enclosed.remove(label_id);
            }
            e_has || c_has
        }
        TypedStmtKind::Expr(e)
        | TypedStmtKind::VarInit { init: Some(e), .. }
        | TypedStmtKind::Return(Some(e))
        | TypedStmtKind::Assert { cond: e, .. } => expr_has_unescaped_jump(e, enclosed),
        _ => false,
    }
}

fn expr_has_unescaped_jump(expr: &TypedExpr, enclosed: &mut BTreeSet<u32>) -> bool {
    expr_any_jump(expr, |stmt| stmt_has_unescaped_jump(stmt, enclosed))
}

fn stmt_list_has_break_to(stmts: &[TypedStmt], target: u32) -> bool {
    stmts.iter().any(|s| stmt_has_break_to(s, target))
}

fn stmt_has_break_to(stmt: &TypedStmt, target: u32) -> bool {
    stmt_any_jump_to(stmt, target, false)
}

fn stmt_has_continue_to(stmt: &TypedStmt, target: u32) -> bool {
    stmt_any_jump_to(stmt, target, true)
}

fn stmt_any_jump_to(stmt: &TypedStmt, target: u32, is_continue: bool) -> bool {
    match &stmt.kind {
        TypedStmtKind::Break(l) | TypedStmtKind::BreakCatch(l) if !is_continue => *l == target,
        TypedStmtKind::Continue(l) if is_continue => *l == target,
        TypedStmtKind::Block(ss) | TypedStmtKind::FlatBlock(ss) => {
            ss.iter().any(|s| stmt_any_jump_to(s, target, is_continue))
        }
        TypedStmtKind::If {
            cond,
            then_br,
            else_br,
            ..
        } => {
            expr_any_jump_to(cond, target, is_continue)
                || stmt_any_jump_to(then_br, target, is_continue)
                || else_br
                    .as_deref()
                    .is_some_and(|eb| stmt_any_jump_to(eb, target, is_continue))
        }
        TypedStmtKind::Loop {
            cond, step, body, ..
        } => {
            cond.as_ref()
                .is_some_and(|c| expr_any_jump_to(c, target, is_continue))
                || step
                    .as_ref()
                    .is_some_and(|s| expr_any_jump_to(s, target, is_continue))
                || stmt_any_jump_to(body, target, is_continue)
        }
        TypedStmtKind::DoWhile { body, cond, .. } => {
            stmt_any_jump_to(body, target, is_continue)
                || cond
                    .as_ref()
                    .is_some_and(|c| expr_any_jump_to(c, target, is_continue))
        }
        TypedStmtKind::Switch { expr, cases, .. } => {
            expr.as_ref()
                .is_some_and(|e| expr_any_jump_to(e, target, is_continue))
                || cases.iter().any(|c| {
                    c.stmts
                        .iter()
                        .any(|s| stmt_any_jump_to(s, target, is_continue))
                })
        }
        TypedStmtKind::Expr(e)
        | TypedStmtKind::VarInit { init: Some(e), .. }
        | TypedStmtKind::Return(Some(e))
        | TypedStmtKind::Assert { cond: e, .. } => expr_any_jump_to(e, target, is_continue),
        TypedStmtKind::Defer { body, .. } => stmt_any_jump_to(body, target, is_continue),
        _ => false,
    }
}

fn expr_any_jump_to(expr: &TypedExpr, target: u32, is_continue: bool) -> bool {
    expr_any_jump(expr, |stmt| stmt_any_jump_to(stmt, target, is_continue))
}

fn expr_any_jump(expr: &TypedExpr, mut on_stmt: impl FnMut(&TypedStmt) -> bool) -> bool {
    fn rec(expr: &TypedExpr, on_stmt: &mut impl FnMut(&TypedStmt) -> bool) -> bool {
        match &expr.kind {
            TypedExprKind::BlockExpr { stmts, value } => {
                stmts.iter().any(&mut *on_stmt) || value.as_deref().is_some_and(|v| rec(v, on_stmt))
            }
            TypedExprKind::OptionalOk(sub)
            | TypedExprKind::OptionalErr(sub)
            | TypedExprKind::OptionalVal(sub)
            | TypedExprKind::OptionalFault(sub)
            | TypedExprKind::Rethrow(sub)
            | TypedExprKind::ForceUnwrap(sub)
            | TypedExprKind::Cast { expr: sub, .. }
            | TypedExprKind::Bitcast(sub)
            | TypedExprKind::VectorSplat(sub)
            | TypedExprKind::VectorSwizzle { base: sub, .. }
            | TypedExprKind::SliceLen(sub)
            | TypedExprKind::SlicePtr(sub)
            | TypedExprKind::AnyPtr(sub)
            | TypedExprKind::AnyTypeid(sub)
            | TypedExprKind::AddrOf(sub)
            | TypedExprKind::Deref(sub)
            | TypedExprKind::Unary { expr: sub, .. }
            | TypedExprKind::IncDec { target: sub, .. }
            | TypedExprKind::Field { base: sub, .. }
            | TypedExprKind::TryBind { expr: sub, .. }
            | TypedExprKind::CatchBind { expr: sub, .. }
            | TypedExprKind::EnumAssoc { expr: sub, .. } => rec(sub, on_stmt),
            TypedExprKind::Binary { lhs: a, rhs: b, .. }
            | TypedExprKind::Assign { lhs: a, rhs: b }
            | TypedExprKind::OptionalOr { lhs: a, rhs: b }
            | TypedExprKind::SliceMake { ptr: a, len: b }
            | TypedExprKind::AnyMake { ptr: a, typeid: b }
            | TypedExprKind::Index {
                base: a, index: b, ..
            }
            | TypedExprKind::VectorSwizzleAssign {
                base: a, rhs: b, ..
            } => rec(a, on_stmt) || rec(b, on_stmt),
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => rec(cond, on_stmt) || rec(then_expr, on_stmt) || rec(else_expr, on_stmt),
            TypedExprKind::Call { callee, args } => {
                (if let Callee::Indirect(e) = callee {
                    rec(e, on_stmt)
                } else {
                    false
                }) || args.iter().any(|a| rec(a, on_stmt))
            }
            TypedExprKind::InterfaceCall { receiver, args, .. } => {
                rec(receiver, on_stmt) || args.iter().any(|a| rec(a, on_stmt))
            }
            TypedExprKind::StructLit { fields } => fields.iter().any(|(_, _, fe)| rec(fe, on_stmt)),
            TypedExprKind::ArrayLit(es) | TypedExprKind::Builtin { args: es, .. } => {
                es.iter().any(|e| rec(e, on_stmt))
            }
            _ => false,
        }
    }
    rec(expr, &mut on_stmt)
}
