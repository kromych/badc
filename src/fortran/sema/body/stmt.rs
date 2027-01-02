//! Executable statement lowering, construct scoping, and AST statement walkers.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::const_eval::{eval_const_expr, fortran_str_cmp, trunc_int_kind};
use super::super::format::format_diagnostic;
use super::super::{ModuleVarSig, const_base_assignable};
use super::call::{base_types_compatible, char_const_lens_match};
use super::expr::{
    expr_has_paren_in_designator, hir_expr_has_vector_subscript, is_moldless_null_intrinsic,
    is_null_intrinsic,
};
use super::init::{collect_body_data, collect_data_target_names, root_var_name};
use super::io::IoVar;
use super::sig::{implicit_type_of, record_case_range};
use super::{ActiveLoop, ConstructVarShadow, ProcAnalyzer, SavedConstructVar, ShadowedBindings};

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) fn lower_stmts(&mut self, stmts: &[Stmt]) -> Vec<HirStmt> {
        let mut out = Vec::with_capacity(stmts.len());
        for s in stmts {
            if let Some(hs) = self.lower_stmt(s) {
                out.push(hs);
            }
        }
        out
    }

    pub(super) fn lower_stmt(&mut self, stmt: &Stmt) -> Option<HirStmt> {
        let span = stmt.span;
        let label = stmt.label;
        self.note_branch_labels(stmt);
        if let StmtKind::Entry { name, .. } = &stmt.kind
            && let Some(label) = self.entry_label(name)
        {
            let kind = HirStmtKind::Continue;
            return Some(HirStmt {
                label: Some(label),
                kind,
                span,
            });
        }
        let kind = match &stmt.kind {
            StmtKind::Continue => HirStmtKind::Continue,
            StmtKind::Format { .. } | StmtKind::Data(_) | StmtKind::Entry { .. } => {
                if label.is_some() {
                    HirStmtKind::Continue
                } else {
                    return None;
                }
            }
            StmtKind::Assign { lhs, rhs } => self.lower_assign_stmt(lhs, rhs, span),
            StmtKind::PointerAssign { lhs, rhs } => {
                let hlhs = self.lower_slot_designator(lhs);
                let hrhs = self.lower_pointer_rhs(hlhs.ty.base, rhs);
                self.check_pointer_assign_compat(
                    &hlhs,
                    &hrhs,
                    expr_has_paren_in_designator(rhs),
                    span,
                );
                HirStmtKind::PointerAssign {
                    lhs: hlhs,
                    rhs: hrhs,
                }
            }
            StmtKind::If {
                cond,
                then_body,
                else_ifs,
                else_body,
                end_label,
                ..
            } => self.lower_if_stmt(cond, then_body, else_ifs, else_body, *end_label),
            StmtKind::ArithmeticIf {
                cond,
                neg_label,
                zero_label,
                pos_label,
            } => {
                let hc = self.lower_expr(cond);
                if is_null_intrinsic(&hc)
                    || !hc.ty.is_scalar()
                    || !(hc.ty.base.is_integer() || hc.ty.base.is_real())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        cond.span,
                        String::from("arithmetic IF expression must be a scalar INTEGER or REAL"),
                    ));
                }
                HirStmtKind::ArithmeticIf {
                    cond: hc,
                    neg_label: *neg_label,
                    zero_label: *zero_label,
                    pos_label: *pos_label,
                }
            }
            StmtKind::SelectCase {
                expr,
                cases,
                end_label,
                ..
            } => self.lower_select_case(expr, cases, *end_label, span),
            StmtKind::Do {
                construct_name,
                end_label,
                header,
                body,
            } => self.lower_do_stmt(construct_name, *end_label, header, body, span),
            StmtKind::Block {
                construct_name,
                decls,
                body,
                end_label,
            } => self.lower_block_construct(construct_name, decls, body, *end_label, span),
            StmtKind::Associate {
                construct_name,
                bindings,
                body,
                end_label,
            } => self.lower_associate(construct_name, bindings, body, *end_label),
            StmtKind::Exit { construct_name } => {
                let id = self.find_active_loop(construct_name.as_deref(), true, span);
                HirStmtKind::Exit { loop_id: id }
            }
            StmtKind::Cycle { construct_name } => {
                let id = self.find_active_loop(construct_name.as_deref(), false, span);
                HirStmtKind::Cycle { loop_id: id }
            }
            StmtKind::Goto(lbl) => HirStmtKind::Goto(*lbl),
            StmtKind::ComputedGoto { labels, expr } => {
                let he = self.lower_expr(expr);
                if is_null_intrinsic(&he) || !he.ty.is_scalar() || !he.ty.base.is_integer() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        String::from("computed GOTO expression must be a scalar INTEGER"),
                    ));
                }
                HirStmtKind::ComputedGoto {
                    labels: labels.clone(),
                    expr: he,
                }
            }
            StmtKind::AssignLabel { label: target, var } => {
                let lid = self.resolve_or_implicit_var(var, span);
                let ty = self.locals[lid.0 as usize].ty.clone();
                if self.active_do_lids.contains(&lid) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("active DO control variable `{var}` cannot be modified by ASSIGN"),
                    ));
                } else if self.intent_in_lids.contains(&lid)
                    && !self.locals[lid.0 as usize].is_pointer
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("INTENT(IN) dummy `{var}` cannot be modified by ASSIGN"),
                    ));
                }
                if !ty.is_scalar() || !ty.base.is_integer() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("ASSIGN variable `{var}` must be a scalar INTEGER"),
                    ));
                }
                HirStmtKind::AssignLabel {
                    label: *target,
                    var: HirExpr::new(ty, HirExprKind::Local(lid), span),
                }
            }
            StmtKind::AssignedGoto { var, labels } => {
                let lid = self.resolve_or_implicit_var(var, span);
                let ty = self.locals[lid.0 as usize].ty.clone();
                if !ty.is_scalar() || !ty.base.is_integer() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("assigned GOTO variable `{var}` must be a scalar INTEGER"),
                    ));
                }
                HirStmtKind::AssignedGoto {
                    var: HirExpr::new(ty, HirExprKind::Local(lid), span),
                    labels: labels.clone(),
                }
            }
            StmtKind::Stop {
                code,
                quiet,
                is_error,
            } => {
                let hcode = code.as_ref().map(|e| {
                    let he = self.lower_expr(e);
                    if is_null_intrinsic(&he)
                        || !he.ty.is_scalar()
                        || !(he.ty.base.is_integer() || he.ty.base.is_character())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("STOP code must be a scalar INTEGER or CHARACTER"),
                        ));
                    }
                    he
                });
                let hquiet = quiet.as_ref().map(|e| {
                    let he = self.lower_expr(e);
                    if !he.ty.is_scalar() || !he.ty.base.is_logical() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("QUIET= must be a scalar LOGICAL"),
                        ));
                    }
                    he
                });
                HirStmtKind::Stop {
                    code: hcode,
                    quiet: hquiet,
                    is_error: *is_error,
                }
            }
            StmtKind::Return { alt } => {
                let halt = alt.as_ref().map(|e| {
                    let he = self.lower_expr(e);
                    if self.proc_kind != SubprogramKind::Subroutine {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("alternate RETURN is only valid in a SUBROUTINE"),
                        ));
                    } else if is_null_intrinsic(&he)
                        || !he.ty.is_scalar()
                        || !he.ty.base.is_integer()
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("alternate RETURN specifier must be a scalar INTEGER"),
                        ));
                    }
                    he
                });
                HirStmtKind::Return { alt: halt }
            }
            StmtKind::Call { name, args } => self.lower_call_stmt(name, args, span),
            StmtKind::Allocate {
                type_spec,
                objects,
                stat,
                source,
                mold,
            } => self.lower_allocate_stmt(type_spec, objects, stat, source, mold, span),
            StmtKind::Deallocate { objects, stat } => self.lower_deallocate_stmt(objects, stat),
            StmtKind::Nullify { objects } => self.lower_nullify_stmt(objects),
            StmtKind::Where {
                mask,
                then_body,
                else_wheres,
            } => self.lower_where_stmt(mask, then_body, else_wheres),
            StmtKind::Forall {
                type_spec,
                headers,
                mask,
                body,
            } => self.lower_forall_stmt(type_spec, headers, mask, body, span),
            StmtKind::Print { fmt, items } => {
                let hfmt = match fmt {
                    IoFmt::ListDirected => HirIoFmt::ListDirected,
                    IoFmt::Expr(e) => self.lower_io_fmt(e),
                };
                let hitems = items
                    .iter()
                    .map(|it| self.lower_io_item(it, false))
                    .collect();
                HirStmtKind::Write {
                    unit: HirIoUnit::Stdout,
                    fmt: hfmt,
                    cond: HirIoCond::default(),
                    advance_no: false,
                    rec: None,
                    modes: HirIoModes::default(),
                    items: hitems,
                }
            }
            StmtKind::Write { controls, items } => {
                self.lower_write_or_read(controls, items, false, span)
            }
            StmtKind::Read { controls, items } => {
                self.lower_write_or_read(controls, items, true, span)
            }
            StmtKind::Open { controls } => self.lower_open(controls, span),
            StmtKind::Close { controls } => self.lower_close(controls, span),
            StmtKind::Rewind { controls } => self.lower_file_pos(FilePosOp::Rewind, controls, span),
            StmtKind::Backspace { controls } => {
                self.lower_file_pos(FilePosOp::Backspace, controls, span)
            }
            StmtKind::Endfile { controls } => {
                self.lower_file_pos(FilePosOp::Endfile, controls, span)
            }
            StmtKind::Flush { controls } => self.lower_file_pos(FilePosOp::Flush, controls, span),
            StmtKind::Inquire { controls } => self.lower_inquire(controls, span),
        };
        Some(HirStmt { label, kind, span })
    }

    /// Whether two designators may have storage in common. A pointer leads to
    /// any of them. Of two variables, both have to be members of an EQUIVALENCE
    /// group, lie in one COMMON block, or be what a dummy argument with the
    /// TARGET attribute may stand for (Fortran 2018, 15.5.2.13).
    fn may_share(&self, a: &HirExpr, b: &HirExpr) -> bool {
        /// The designator, and the ones that it selects a part of.
        fn parts(e: &HirExpr) -> impl Iterator<Item = &HirExpr> {
            core::iter::successors(Some(e), |e| match &e.kind {
                HirExprKind::ArrayIndex { base, .. }
                | HirExprKind::ArraySection { base, .. }
                | HirExprKind::Substring { base, .. }
                | HirExprKind::Field { base, .. } => Some(&**base),
                _ => None,
            })
        }
        if [a, b]
            .map(parts)
            .into_iter()
            .flatten()
            .any(|e| self.hir_expr_is_pointer(e))
        {
            return true;
        }
        // The storage of the variable, and whether other names may stand for it.
        let variable = |e| match parts(e).last()?.kind {
            HirExprKind::Local(id) => {
                let storage = &self.locals[id.0 as usize].storage;
                Some((Some(id), storage.clone(), self.shared_lids.contains(&id)))
            }
            HirExprKind::Global(id) => Some((None, LocalStorage::Global(id), false)),
            _ => None,
        };
        let (Some(a), Some(b)) = (variable(a), variable(b)) else {
            return false;
        };
        let common = |s: &LocalStorage| match s {
            LocalStorage::Common { block, .. } => Some(*block),
            LocalStorage::Global(id) => (self.ctx.globals[id.0 as usize].common_alias).map(|c| c.0),
            _ => None,
        };
        use LocalStorage::{Global, HostVar, Param, Stack};
        match (&a.1, &b.1) {
            _ if a.0.is_some() && a.0 == b.0 => true,
            (Stack, Stack) | (Param { .. }, Param { .. }) | (HostVar { .. }, HostVar { .. }) => {
                a.2 && b.2
            }
            (Stack, _) | (_, Stack) => false,
            (Param { .. }, _) => a.2,
            (_, Param { .. }) => b.2,
            (HostVar { .. }, _) => a.2,
            (_, HostVar { .. }) => b.2,
            (Global(a), Global(b)) if a == b => true,
            (a, b) => common(a).is_some_and(|c| common(b) == Some(c)),
        }
    }

    fn lower_assign_stmt(&mut self, lhs: &Expr, rhs: &Expr, span: Span) -> HirStmtKind {
        let hlhs = self.lower_lvalue(lhs);
        let hrhs = self.lower_expr(rhs);
        // Check for defined `INTERFACE ASSIGNMENT(=)` overload (`NULL(MOLD)` is valid
        // only when matched to a `POINTER, INTENT(IN)` / `OPTIONAL` RHS dummy).
        if !is_moldless_null_intrinsic(&hrhs)
            && let Some(sig) = self.resolve_defined_assignment(&hlhs.ty, &hrhs.ty)
        {
            let callee = self.callee_from_sig(&sig);
            // The second argument is the right side in parentheses, so a value,
            // which matters where the call can change it through the first.
            let takes_value =
                (sig.params.get(1)).is_some_and(|p| !p.is_pointer && !p.is_allocatable);
            let is_value =
                expr_has_paren_in_designator(rhs) || takes_value && self.may_share(&hlhs, &hrhs);
            let args = self.marshal_explicit_args(
                &sig,
                &[(None, hlhs, false), (None, hrhs, is_value)],
                span,
            );
            HirStmtKind::Call {
                callee,
                args,
                alt_returns: Vec::new(),
                is_elemental: sig.is_elemental,
            }
        } else {
            if is_null_intrinsic(&hrhs) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    rhs.span,
                    String::from("NULL() cannot be used as the right-hand side of assignment"),
                ));
            }
            self.reject_assumed_size(&hlhs, "whole-array assignment");
            self.reject_assumed_size(&hrhs, "whole-array assignment");
            if !const_base_assignable(hrhs.ty.base, hlhs.ty.base, &self.ctx.types) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("incompatible types in assignment"),
                ));
            } else if hrhs.ty.is_array() && hlhs.ty.rank() != hrhs.ty.rank() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("incompatible array ranks in assignment"),
                ));
            }
            let needs_coerce = (hlhs.ty.base.is_numeric() && hrhs.ty.base.is_numeric()
                || hlhs.ty.base.is_logical() && hrhs.ty.base.is_logical())
                && hlhs.ty.base != hrhs.ty.base;
            let hrhs = if needs_coerce {
                Self::coerce_expr_base(hrhs, hlhs.ty.base)
            } else {
                hrhs
            };
            HirStmtKind::Assign {
                lhs: hlhs,
                rhs: hrhs,
            }
        }
    }

    fn lower_if_stmt(
        &mut self,
        cond: &Expr,
        then_body: &[Stmt],
        else_ifs: &[(Expr, Vec<Stmt>)],
        else_body: &[Stmt],
        end_label: Option<u32>,
    ) -> HirStmtKind {
        let hcond = self.lower_expr(cond);
        if is_null_intrinsic(&hcond) || !hcond.ty.is_scalar() || !hcond.ty.base.is_logical() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                cond.span,
                String::from("IF condition must be a scalar LOGICAL expression"),
            ));
        }
        let hthen = self.lower_stmts(then_body);
        let helifs = else_ifs
            .iter()
            .map(|(c, b)| {
                let hc = self.lower_expr(c);
                if is_null_intrinsic(&hc) || !hc.ty.is_scalar() || !hc.ty.base.is_logical() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        c.span,
                        String::from("ELSE IF condition must be a scalar LOGICAL expression"),
                    ));
                }
                (hc, self.lower_stmts(b))
            })
            .collect();
        let helse = self.lower_stmts(else_body);
        HirStmtKind::If {
            cond: hcond,
            then_body: hthen,
            else_ifs: helifs,
            else_body: helse,
            end_label,
        }
    }

    fn lower_select_case(
        &mut self,
        expr: &Expr,
        cases: &[CaseArm],
        end_label: Option<u32>,
        span: Span,
    ) -> HirStmtKind {
        let hexpr = self.lower_expr(expr);
        let expr_ok = !is_null_intrinsic(&hexpr)
            && hexpr.ty.is_scalar()
            && (hexpr.ty.base.is_integer()
                || hexpr.ty.base.is_logical()
                || hexpr.ty.base.is_character());
        if !expr_ok {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                String::from(
                    "SELECT CASE expression must be scalar INTEGER, LOGICAL, or CHARACTER",
                ),
            ));
        }
        let mut default_count = 0usize;
        let mut seen = CaseValuesSeen::default();
        let mut hcases = Vec::with_capacity(cases.len());
        for arm in cases {
            let selectors = match &arm.selectors {
                None => {
                    default_count += 1;
                    if default_count > 1 {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("duplicate CASE DEFAULT in SELECT CASE"),
                        ));
                    }
                    None
                }
                Some(sels) => {
                    let mut hsels = Vec::with_capacity(sels.len());
                    for s in sels {
                        hsels.push(self.lower_case_selector(
                            s,
                            hexpr.ty.base,
                            expr_ok,
                            span,
                            &mut seen,
                        ));
                    }
                    Some(hsels)
                }
            };
            hcases.push(HirCaseArm {
                selectors,
                body: self.lower_stmts(&arm.body),
            });
        }
        HirStmtKind::SelectCase {
            expr: hexpr,
            cases: hcases,
            end_label,
        }
    }

    /// Lowers one CASE selector of a SELECT CASE on a `select_base` expression and diagnoses
    /// values that overlap earlier selectors.
    fn lower_case_selector(
        &mut self,
        s: &CaseSelector,
        select_base: BaseType,
        expr_ok: bool,
        span: Span,
        seen: &mut CaseValuesSeen,
    ) -> HirCaseSelector {
        match s {
            CaseSelector::Single(e) => {
                let he = self.lower_expr(e);
                let sel_ok = check_case_selector(&he, select_base, expr_ok, &mut self.ctx.errors);
                let cv = self.eval_case_const(e, sel_ok);
                if expr_ok
                    && sel_ok
                    && let Some(cv) = cv
                {
                    match (select_base, cv) {
                        (BaseType::Integer(_), ConstVal::Int(v, _)) => {
                            record_case_range(
                                &mut seen.ints,
                                Some(v),
                                Some(v),
                                i64::cmp,
                                e.span,
                                &mut self.ctx.errors,
                            );
                        }
                        (BaseType::Logical(_), ConstVal::Logical(b, _)) => {
                            let idx = usize::from(b);
                            if seen.logicals[idx] {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    String::from("overlapping CASE selector in SELECT CASE"),
                                ));
                            } else {
                                seen.logicals[idx] = true;
                            }
                        }
                        (BaseType::Character(_), ConstVal::Char(v)) => {
                            record_case_range(
                                &mut seen.chars,
                                Some(v.clone()),
                                Some(v),
                                |a, b| fortran_str_cmp(a, b),
                                e.span,
                                &mut self.ctx.errors,
                            );
                        }
                        _ => {}
                    }
                }
                HirCaseSelector::Single(he)
            }
            CaseSelector::Range { lo, hi } => {
                if select_base.is_logical() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("range CASE selector is not allowed for LOGICAL SELECT CASE"),
                    ));
                }
                let mut lo_ok = true;
                let mut lo_cv = None;
                let hlo = lo.as_ref().map(|e| {
                    let he = self.lower_expr(e);
                    lo_ok = check_case_selector(&he, select_base, expr_ok, &mut self.ctx.errors);
                    lo_cv = self.eval_case_const(e, lo_ok);
                    he
                });
                let mut hi_ok = true;
                let mut hi_cv = None;
                let hhi = hi.as_ref().map(|e| {
                    let he = self.lower_expr(e);
                    hi_ok = check_case_selector(&he, select_base, expr_ok, &mut self.ctx.errors);
                    hi_cv = self.eval_case_const(e, hi_ok);
                    he
                });
                let range_span = lo
                    .as_ref()
                    .map(|e| e.span)
                    .or_else(|| hi.as_ref().map(|e| e.span))
                    .unwrap_or(span);
                if expr_ok
                    && lo_ok
                    && hi_ok
                    && (lo.is_none() || lo_cv.is_some())
                    && (hi.is_none() || hi_cv.is_some())
                {
                    if select_base.is_integer() {
                        let la = lo_cv.as_ref().and_then(ConstVal::as_i64);
                        let hb = hi_cv.as_ref().and_then(ConstVal::as_i64);
                        record_case_range(
                            &mut seen.ints,
                            la,
                            hb,
                            i64::cmp,
                            range_span,
                            &mut self.ctx.errors,
                        );
                    } else if select_base.is_character() {
                        let la = match lo_cv {
                            Some(ConstVal::Char(v)) => Some(v),
                            _ => None,
                        };
                        let hb = match hi_cv {
                            Some(ConstVal::Char(v)) => Some(v),
                            _ => None,
                        };
                        record_case_range(
                            &mut seen.chars,
                            la,
                            hb,
                            |a, b| fortran_str_cmp(a, b),
                            range_span,
                            &mut self.ctx.errors,
                        );
                    }
                }
                HirCaseSelector::Range { lo: hlo, hi: hhi }
            }
        }
    }

    /// Value of CASE selector `e`; diagnoses a valid selector that is not constant.
    fn eval_case_const(&mut self, e: &Expr, sel_ok: bool) -> Option<ConstVal> {
        let cv = {
            let env = self.const_env();
            eval_const_expr(e, &env)
        };
        if sel_ok && cv.is_none() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                String::from("CASE selector must be a constant expression"),
            ));
        }
        cv
    }

    fn lower_do_stmt(
        &mut self,
        construct_name: &Option<String>,
        end_label: Option<u32>,
        header: &DoHeader,
        body: &[Stmt],
        span: Span,
    ) -> HirStmtKind {
        let loop_id = self.next_loop_id;
        self.next_loop_id += 1;
        let mut do_shadowed: Option<ConstructVarShadow> = None;
        let mut do_readonly_lid: Option<LocalId> = None;
        let hheader = match header {
            DoHeader::Infinite => HirDoHeader::Infinite,
            DoHeader::While(cond) => {
                let hc = self.lower_expr(cond);
                if is_null_intrinsic(&hc) || !hc.ty.is_scalar() || !hc.ty.base.is_logical() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        cond.span,
                        String::from("DO WHILE condition must be a scalar LOGICAL expression"),
                    ));
                }
                HirDoHeader::While(hc)
            }
            DoHeader::Range {
                var,
                start,
                end,
                step,
                local_type,
            } => {
                if let Some(ts) = local_type {
                    // Evaluate bounds in enclosing scope before binding construct-local index.
                    let raw_base = self.resolve_type_spec_or(
                        ts,
                        span,
                        BaseType::Integer(self.ctx.opts.kinds.int),
                    );
                    let v_base = if raw_base.is_integer() {
                        raw_base
                    } else {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("DO CONCURRENT index type must be INTEGER"),
                        ));
                        BaseType::Integer(self.ctx.opts.kinds.int)
                    };
                    let hs = Self::coerce_expr_base(
                        self.lower_scalar_int_index(start, "DO CONCURRENT bound"),
                        v_base,
                    );
                    let he = Self::coerce_expr_base(
                        self.lower_scalar_int_index(end, "DO CONCURRENT bound"),
                        v_base,
                    );
                    let hst = step
                        .as_ref()
                        .map(|e| self.lower_step_expr(e, v_base, false, "DO CONCURRENT step"));
                    let mut sh = ConstructVarShadow::new();
                    let v_lid = self.bind_construct_loop_var(var, v_base, "__dc", &mut sh);
                    if self.active_do_lids.insert(v_lid) {
                        do_readonly_lid = Some(v_lid);
                    }
                    do_shadowed = Some(sh);
                    HirDoHeader::Range {
                        var: v_lid,
                        start: hs,
                        end: he,
                        step: hst,
                    }
                } else {
                    let v_lid = self.resolve_or_implicit_var(var, span);
                    if self.active_do_lids.contains(&v_lid) {
                        self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    format!(
                                        "DO control variable `{var}` is already active in an enclosing DO loop"
                                    ),
                                ));
                    } else if self.intent_in_lids.contains(&v_lid)
                        && !self.locals[v_lid.0 as usize].is_pointer
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("INTENT(IN) dummy `{var}` cannot be a DO control variable"),
                        ));
                    }
                    let v_ty = self.locals[v_lid.0 as usize].ty.clone();
                    let v_base = if v_ty.is_scalar()
                        && (v_ty.base.is_integer() || v_ty.base.is_real())
                    {
                        v_ty.base
                    } else {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("DO control variable `{var}` must be a scalar INTEGER or REAL"),
                        ));
                        BaseType::Integer(self.ctx.opts.kinds.int)
                    };
                    let hs = self.lower_do_bound(start, v_base);
                    let he = self.lower_do_bound(end, v_base);
                    let hst = step
                        .as_ref()
                        .map(|e| self.lower_step_expr(e, v_base, true, "DO loop step"));
                    if self.active_do_lids.insert(v_lid) {
                        do_readonly_lid = Some(v_lid);
                    }
                    HirDoHeader::Range {
                        var: v_lid,
                        start: hs,
                        end: he,
                        step: hst,
                    }
                }
            }
        };
        self.loop_stack.push(ActiveLoop {
            id: loop_id,
            construct_name: construct_name.clone(),
            is_block: false,
        });
        let hbody = self.lower_stmts(body);
        self.loop_stack.pop();
        if let Some(lid) = do_readonly_lid {
            self.active_do_lids.remove(&lid);
        }
        if let Some(sh) = do_shadowed {
            self.restore_construct_loop_vars(sh);
        }
        HirStmtKind::Do {
            id: loop_id,
            end_label,
            header: hheader,
            body: hbody,
        }
    }

    /// Records that another name can reach the storage of the variable that `e` selects from.
    fn mark_shared_root(&mut self, e: &HirExpr) {
        match &e.kind {
            HirExprKind::Local(lid) => self.locals[lid.0 as usize].is_shared = true,
            HirExprKind::Global(gid) => self.ctx.globals[gid.0 as usize].is_shared = true,
            HirExprKind::ArrayIndex { base, .. }
            | HirExprKind::ArraySection { base, .. }
            | HirExprKind::Substring { base, .. }
            | HirExprKind::Field { base, .. } => self.mark_shared_root(base),
            _ => {}
        }
    }

    fn lower_associate(
        &mut self,
        construct_name: &Option<String>,
        bindings: &[(String, Expr)],
        body: &[Stmt],
        end_label: Option<u32>,
    ) -> HirStmtKind {
        let block_id = self.next_loop_id;
        self.next_loop_id += 1;
        // Evaluate all selector expressions in the enclosing scope before binding aliases.
        let mut evaled: Vec<(String, HirExpr, bool, Span)> = Vec::with_capacity(bindings.len());
        for (alias, sel) in bindings {
            let is_paren = expr_has_paren_in_designator(sel);
            let hsel = self.lower_expr(sel);
            let is_lval = !is_paren
                && !is_null_intrinsic(&hsel)
                && self.hir_expr_value_is_modifiable(&hsel)
                && !hir_expr_has_vector_subscript(&hsel)
                && hsel.ty.base != BaseType::Procedure;
            evaled.push((alias.clone(), hsel, is_lval, sel.span));
        }
        let mut shadowed = ShadowedBindings::new();
        let mut prev_mod_vars: BTreeMap<String, Option<ModuleVarSig>> = BTreeMap::new();
        let mut prev_dim_specs: BTreeMap<String, Option<Vec<DimSpec>>> = BTreeMap::new();
        let mut added_intent_in: Vec<LocalId> = Vec::new();
        let mut scoped_allocatables: Vec<LocalId> = Vec::new();
        let mut init_stmts: Vec<HirStmt> = Vec::with_capacity(evaled.len());

        for (alias, hsel, is_lval, sp) in evaled {
            shadowed.entry(alias.clone()).or_insert_with(|| {
                (
                    self.local_map.get(&alias).copied(),
                    self.var_types.get(&alias).cloned(),
                    self.constants.get(&alias).cloned(),
                )
            });
            prev_mod_vars
                .entry(alias.clone())
                .or_insert_with(|| self.mod_vars.remove(&alias));
            prev_dim_specs
                .entry(alias.clone())
                .or_insert_with(|| self.dim_specs_map.remove(&alias));
            self.constants.remove(&alias);

            if is_lval {
                let ptr_ty = if let Some(ref arr) = hsel.ty.array {
                    FType {
                        base: hsel.ty.base,
                        array: Some(ArrayType {
                            kind: ArrayKind::Deferred,
                            dims: alloc::vec![
                                StaticDim::Deferred { lower_const: None };
                                arr.dims.len()
                            ],
                        }),
                    }
                } else if hsel.ty.base.is_character() {
                    FType::scalar(BaseType::Character(CharLen::Deferred))
                } else {
                    hsel.ty.clone()
                };
                self.mark_shared_root(&hsel);
                let lid = self.alloc_local(
                    alias.clone(),
                    ptr_ty.clone(),
                    LocalStorage::Stack,
                    false,
                    true,
                );
                self.locals[lid.0 as usize].is_block_scoped = true;
                self.var_types.insert(alias, ptr_ty.clone());
                init_stmts.push(HirStmt {
                    label: None,
                    kind: HirStmtKind::PointerAssign {
                        lhs: HirExpr::new(ptr_ty, HirExprKind::Local(lid), sp),
                        rhs: hsel,
                    },
                    span: sp,
                });
            } else {
                let needs_alloc = hsel.ty.is_array()
                    || matches!(
                        hsel.ty.base,
                        BaseType::Character(
                            CharLen::Assumed | CharLen::Deferred | CharLen::Dynamic
                        )
                    );
                let loc_ty = if needs_alloc {
                    let base = if hsel.ty.base.is_character() {
                        BaseType::Character(CharLen::Deferred)
                    } else {
                        hsel.ty.base
                    };
                    let array = hsel.ty.array.as_ref().map(|arr| ArrayType {
                        kind: ArrayKind::Deferred,
                        dims: alloc::vec![
                            StaticDim::Deferred { lower_const: None };
                            arr.dims.len()
                        ],
                    });
                    FType { base, array }
                } else {
                    hsel.ty.clone()
                };
                let lid = self.alloc_local(
                    alias.clone(),
                    loc_ty.clone(),
                    LocalStorage::Stack,
                    needs_alloc,
                    false,
                );
                self.locals[lid.0 as usize].is_block_scoped = true;
                if needs_alloc {
                    scoped_allocatables.push(lid);
                }
                self.var_types.insert(alias, loc_ty.clone());
                init_stmts.push(HirStmt {
                    label: None,
                    kind: HirStmtKind::Assign {
                        lhs: HirExpr::new(loc_ty, HirExprKind::Local(lid), sp),
                        rhs: hsel,
                    },
                    span: sp,
                });
                self.intent_in_lids.insert(lid);
                added_intent_in.push(lid);
            }
        }

        self.loop_stack.push(ActiveLoop {
            id: block_id,
            construct_name: construct_name.clone(),
            is_block: true,
        });
        let mut hbody = init_stmts;
        hbody.extend(self.lower_stmts(body));
        self.loop_stack.pop();

        for lid in added_intent_in {
            self.intent_in_lids.remove(&lid);
        }
        self.restore_shadowed_names(shadowed);
        for (name, mv) in prev_mod_vars {
            if let Some(v) = mv {
                self.mod_vars.insert(name, v);
            }
        }
        for (name, ds) in prev_dim_specs {
            if let Some(d) = ds {
                self.dim_specs_map.insert(name, d);
            }
        }

        HirStmtKind::Block {
            loop_id: block_id,
            end_label,
            scoped_allocs: Vec::new(),
            scoped_allocatables,
            body: hbody,
        }
    }

    fn lower_allocate_stmt(
        &mut self,
        type_spec: &Option<TypeSpec>,
        objects: &[AllocObject],
        stat: &Option<Expr>,
        source: &Option<Expr>,
        mold: &Option<Expr>,
        span: Span,
    ) -> HirStmtKind {
        let alloc_ts_base = type_spec.as_ref().and_then(|ts| {
                    if matches!(
                        ts,
                        TypeSpec::Character {
                            len: Some(CharLenSpec::Assumed | CharLenSpec::Deferred),
                            ..
                        }
                    ) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from(
                                "ALLOCATE type-spec cannot have assumed (*) or deferred (:) CHARACTER length",
                            ),
                        ));
                    }
                    let res = {
                        let env = self.const_env();
                        self.ctx.resolve_type_spec(ts, &env, span)
                    };
                    match res {
                        Ok(bt) => Some(bt),
                        Err(e) => {
                            self.ctx.errors.push(e);
                            None
                        }
                    }
                });
        let char_len = match type_spec {
            Some(TypeSpec::Character {
                len: Some(CharLenSpec::Expr(le)),
                ..
            }) => Some(self.lower_scalar_int_index(le, "ALLOCATE CHARACTER length")),
            Some(TypeSpec::Character { len: None, .. }) => Some(HirExpr::new(
                FType::scalar(BaseType::INT8),
                HirExprKind::Const(ConstVal::Int(1, 8)),
                span,
            )),
            _ => None,
        };
        let hsource = source.as_ref().map(|e| {
            let he = self.lower_expr(e);
            if is_null_intrinsic(&he) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    e.span,
                    String::from("NULL() cannot be used in ALLOCATE SOURCE="),
                ));
            }
            self.reject_assumed_size(&he, "ALLOCATE SOURCE=");
            he
        });
        let hmold = mold.as_ref().map(|e| {
            let he = self.lower_expr(e);
            if is_null_intrinsic(&he) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    e.span,
                    String::from("NULL() cannot be used in ALLOCATE MOLD="),
                ));
            }
            self.reject_assumed_size(&he, "ALLOCATE MOLD=");
            he
        });
        if hsource.is_some() && hmold.is_some() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("ALLOCATE cannot specify both SOURCE and MOLD"),
            ));
        }
        if type_spec.is_some() && (hsource.is_some() || hmold.is_some()) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("ALLOCATE cannot specify type-spec with SOURCE or MOLD"),
            ));
        }
        let hobjs = objects
            .iter()
            .map(|obj| {
                self.lower_allocate_object(obj, alloc_ts_base, hsource.as_ref(), hmold.as_ref())
            })
            .collect();
        let hstat = stat
            .as_ref()
            .map(|e| self.lower_io_out_var(e, IoVar::Int, "ALLOCATE STAT="));
        HirStmtKind::Allocate {
            char_len,
            objects: hobjs,
            stat: hstat,
            source: hsource,
            mold: hmold,
        }
    }

    /// Lowers one ALLOCATE object and checks it against the type-spec, SOURCE=, and MOLD=.
    fn lower_allocate_object(
        &mut self,
        obj: &AllocObject,
        alloc_ts_base: Option<BaseType>,
        hsource: Option<&HirExpr>,
        hmold: Option<&HirExpr>,
    ) -> HirAllocObj {
        let tmpl = hsource.or(hmold);
        let target = self.lower_slot_designator(&obj.target);
        let bounds = self.lower_dim_specs(&obj.bounds);
        let (is_alloc, is_ptr) = self.hir_expr_alloc_ptr(&target);
        if !(is_alloc || is_ptr) || !self.hir_expr_slot_is_modifiable(&target) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                String::from("ALLOCATE object must be a modifiable ALLOCATABLE or POINTER"),
            ));
        } else if target.ty.base == BaseType::Procedure {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                String::from("cannot ALLOCATE a procedure pointer"),
            ));
        }
        if bounds.iter().any(|b| b.upper.is_none()) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                String::from("ALLOCATE array bounds must specify upper bounds"),
            ));
        }
        if !bounds.is_empty() && bounds.len() != target.ty.rank() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                format!(
                    "ALLOCATE bounds rank ({}) does not match object rank ({})",
                    bounds.len(),
                    target.ty.rank()
                ),
            ));
        }
        if bounds.is_empty() && target.ty.is_array() {
            match tmpl {
                Some(t) if t.ty.rank() == target.ty.rank() => {}
                Some(t) => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        obj.target.span,
                        format!(
                            "ALLOCATE SOURCE/MOLD rank ({}) does not match object rank ({})",
                            t.ty.rank(),
                            target.ty.rank()
                        ),
                    ));
                }
                None => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        obj.target.span,
                        String::from("array ALLOCATE requires explicit bounds or SOURCE/MOLD"),
                    ));
                }
            }
        } else if let Some(t) = tmpl
            && t.ty.is_array()
            && t.ty.rank() != target.ty.rank()
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                format!(
                    "ALLOCATE SOURCE/MOLD rank ({}) does not match object rank ({})",
                    t.ty.rank(),
                    target.ty.rank()
                ),
            ));
        }
        if matches!(target.ty.base, BaseType::Character(CharLen::Deferred))
            && alloc_ts_base.is_none()
            && tmpl.is_none()
        {
            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                obj.target.span,
                                String::from(
                                    "ALLOCATE of deferred-length CHARACTER object requires type-spec, SOURCE=, or MOLD=",
                                ),
                            ));
        }
        if let Some(ts_base) = alloc_ts_base
            && (!base_types_compatible(target.ty.base, ts_base, &self.ctx.types)
                || !char_const_lens_match(target.ty.base, ts_base))
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                String::from("incompatible type-spec in ALLOCATE"),
            ));
        }
        if let Some(src) = hsource
            && (!base_types_compatible(target.ty.base, src.ty.base, &self.ctx.types)
                || !char_const_lens_match(target.ty.base, src.ty.base))
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                String::from("incompatible types in ALLOCATE SOURCE="),
            ));
        }
        if let Some(m) = hmold
            && (!base_types_compatible(target.ty.base, m.ty.base, &self.ctx.types)
                || !char_const_lens_match(target.ty.base, m.ty.base))
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                obj.target.span,
                String::from("incompatible types in ALLOCATE MOLD="),
            ));
        }
        HirAllocObj { target, bounds }
    }

    fn lower_deallocate_stmt(&mut self, objects: &[Expr], stat: &Option<Expr>) -> HirStmtKind {
        let hobjs = objects
            .iter()
            .map(|e| {
                let target = self.lower_slot_designator(e);
                let (is_alloc, is_ptr) = self.hir_expr_alloc_ptr(&target);
                if !(is_alloc || is_ptr) || !self.hir_expr_slot_is_modifiable(&target) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from(
                            "DEALLOCATE object must be a modifiable ALLOCATABLE or POINTER",
                        ),
                    ));
                } else if target.ty.base == BaseType::Procedure {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from("cannot DEALLOCATE a procedure pointer"),
                    ));
                }
                target
            })
            .collect();
        let hstat = stat
            .as_ref()
            .map(|e| self.lower_io_out_var(e, IoVar::Int, "DEALLOCATE STAT="));
        HirStmtKind::Deallocate {
            objects: hobjs,
            stat: hstat,
        }
    }

    fn lower_nullify_stmt(&mut self, objects: &[Expr]) -> HirStmtKind {
        let hobjs = objects
            .iter()
            .map(|e| {
                let target = self.lower_slot_designator(e);
                let (_, is_ptr) = self.hir_expr_alloc_ptr(&target);
                if !is_ptr || !self.hir_expr_slot_is_modifiable(&target) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from("NULLIFY object must be a modifiable POINTER"),
                    ));
                }
                target
            })
            .collect();
        HirStmtKind::Nullify { objects: hobjs }
    }

    fn lower_where_stmt(
        &mut self,
        mask: &Expr,
        then_body: &[Stmt],
        else_wheres: &[(Option<Expr>, Vec<Stmt>)],
    ) -> HirStmtKind {
        let hmask = self.lower_expr(mask);
        if is_null_intrinsic(&hmask) || !hmask.ty.is_array() || !hmask.ty.base.is_logical() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                mask.span,
                String::from("WHERE mask must be a LOGICAL array"),
            ));
        }
        self.reject_assumed_size(&hmask, "WHERE mask");
        self.validate_where_ast_body(then_body);
        for (_, eb) in else_wheres {
            self.validate_where_ast_body(eb);
        }
        let hthen = self.lower_stmts(then_body);
        let helse_wheres: Vec<(Option<HirExpr>, Vec<HirStmt>)> = else_wheres
            .iter()
            .map(|(m, b)| {
                let hm = m.as_ref().map(|e| {
                    let he = self.lower_expr(e);
                    if is_null_intrinsic(&he) || !he.ty.is_array() || !he.ty.base.is_logical() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("ELSEWHERE mask must be a LOGICAL array"),
                        ));
                    } else if hmask.ty.is_array() && he.ty.rank() != hmask.ty.rank() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            format!(
                                "ELSEWHERE mask rank ({}) does not match WHERE mask rank ({})",
                                he.ty.rank(),
                                hmask.ty.rank()
                            ),
                        ));
                    }
                    self.reject_assumed_size(&he, "ELSEWHERE mask");
                    he
                });
                (hm, self.lower_stmts(b))
            })
            .collect();
        if hmask.ty.is_array() {
            let mr = hmask.ty.rank();
            self.validate_where_body(&hthen, mr);
            for (_, eb) in &helse_wheres {
                self.validate_where_body(eb, mr);
            }
        }
        HirStmtKind::Where {
            mask: hmask,
            then_body: hthen,
            else_wheres: helse_wheres,
        }
    }

    fn lower_forall_stmt(
        &mut self,
        type_spec: &Option<TypeSpec>,
        headers: &[ForallTriplet],
        mask: &Option<Expr>,
        body: &[Stmt],
        span: Span,
    ) -> HirStmtKind {
        // Evaluate bounds in outer scope, then bind construct-local FORALL indices.
        let explicit_vb = type_spec.as_ref().map(|ts| {
            let b = self.resolve_type_spec_or(ts, span, BaseType::Integer(self.ctx.opts.kinds.int));
            if !b.is_integer() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("FORALL index type must be INTEGER"),
                ));
                BaseType::Integer(self.ctx.opts.kinds.int)
            } else {
                b
            }
        });
        let mut evaluated = Vec::with_capacity(headers.len());
        let mut seen_forall_vars: BTreeSet<&str> = BTreeSet::new();
        for t in headers {
            if !seen_forall_vars.insert(t.var.as_str()) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    t.start.span,
                    format!("duplicate FORALL index variable `{}`", t.var),
                ));
            }
            let vb = match explicit_vb {
                Some(b) => b,
                None => match self.var_types.get(&t.var) {
                    Some(ft) if ft.is_scalar() && ft.base.is_integer() => ft.base,
                    Some(_) => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            t.start.span,
                            format!("FORALL index `{}` must be a scalar INTEGER", t.var),
                        ));
                        BaseType::Integer(self.ctx.opts.kinds.int)
                    }
                    None => match implicit_type_of(&self.implicit, &t.var) {
                        Some(bt) if bt.is_integer() => bt,
                        Some(_) => {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                t.start.span,
                                format!("FORALL index `{}` must be a scalar INTEGER", t.var),
                            ));
                            BaseType::Integer(self.ctx.opts.kinds.int)
                        }
                        None => BaseType::Integer(self.ctx.opts.kinds.int),
                    },
                },
            };
            let hs =
                Self::coerce_expr_base(self.lower_scalar_int_index(&t.start, "FORALL bound"), vb);
            let he =
                Self::coerce_expr_base(self.lower_scalar_int_index(&t.end, "FORALL bound"), vb);
            let hst = t
                .step
                .as_ref()
                .map(|e| self.lower_step_expr(e, vb, false, "FORALL stride"));
            evaluated.push((t.var.clone(), vb, hs, he, hst));
        }
        let mut shadowed = ConstructVarShadow::new();
        let mut hheaders = Vec::with_capacity(evaluated.len());
        for (var, vb, hs, he, hst) in evaluated {
            let lid = self.bind_construct_loop_var(&var, vb, "__forall", &mut shadowed);
            self.intent_in_lids.insert(lid);
            hheaders.push(HirForallTriplet {
                var: lid,
                start: hs,
                end: he,
                step: hst,
            });
        }
        let hmask = mask.as_ref().map(|e| {
            let hm = self.lower_expr(e);
            if is_null_intrinsic(&hm) || !hm.ty.is_scalar() || !hm.ty.base.is_logical() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    e.span,
                    String::from("FORALL mask must be a scalar LOGICAL expression"),
                ));
            }
            hm
        });
        self.validate_forall_ast_body(body);
        let hbody = self.lower_stmts(body);
        for h in &hheaders {
            self.intent_in_lids.remove(&h.var);
        }
        self.restore_construct_loop_vars(shadowed);
        HirStmtKind::Forall {
            headers: hheaders,
            mask: hmask,
            body: hbody,
        }
    }

    pub(super) fn validate_where_ast_body(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            match &stmt.kind {
                StmtKind::Assign { .. } | StmtKind::Where { .. } => {}
                _ => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        stmt.span,
                        String::from(
                            "only array assignments and nested WHERE are allowed inside WHERE",
                        ),
                    ));
                }
            }
        }
    }

    pub(super) fn validate_forall_ast_body(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            match &stmt.kind {
                StmtKind::Assign { .. }
                | StmtKind::PointerAssign { .. }
                | StmtKind::Where { .. }
                | StmtKind::Forall { .. } => {}
                _ => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        stmt.span,
                        String::from(
                            "only assignments, pointer assignments, WHERE, and FORALL are allowed inside FORALL",
                        ),
                    ));
                }
            }
        }
    }

    pub(super) fn validate_where_body(&mut self, stmts: &[HirStmt], mask_rank: usize) {
        for stmt in stmts {
            match &stmt.kind {
                HirStmtKind::Assign { lhs, .. } => {
                    if !lhs.ty.is_array() || lhs.ty.rank() != mask_rank {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            stmt.span,
                            format!(
                                "WHERE assignment LHS rank ({}) must match mask rank ({mask_rank})",
                                lhs.ty.rank()
                            ),
                        ));
                    }
                }
                HirStmtKind::Call {
                    args,
                    is_elemental: true,
                    ..
                } => {
                    let lhs_rank = args
                        .first()
                        .and_then(|a| match a {
                            HirCallArg::Expr { expr, .. } => Some(expr.ty.rank()),
                            HirCallArg::Absent { .. } => None,
                        })
                        .unwrap_or(0);
                    if lhs_rank != mask_rank {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            stmt.span,
                            format!(
                                "WHERE defined assignment LHS rank ({lhs_rank}) must match mask rank ({mask_rank})"
                            ),
                        ));
                    }
                }
                HirStmtKind::Where {
                    mask,
                    then_body,
                    else_wheres,
                } => {
                    if mask.ty.is_array() && mask.ty.rank() != mask_rank {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            mask.span,
                            format!(
                                "nested WHERE mask rank ({}) must match outer WHERE mask rank ({mask_rank})",
                                mask.ty.rank()
                            ),
                        ));
                    }
                    self.validate_where_body(then_body, mask_rank);
                    for (_, eb) in else_wheres {
                        self.validate_where_body(eb, mask_rank);
                    }
                }
                _ => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        stmt.span,
                        String::from(
                            "only array assignments and nested WHERE are allowed inside WHERE",
                        ),
                    ));
                }
            }
        }
    }

    pub(super) fn find_active_loop(
        &mut self,
        construct_name: Option<&str>,
        allow_block: bool,
        span: Span,
    ) -> u32 {
        if let Some(cname) = construct_name {
            for l in self.loop_stack.iter().rev() {
                if l.construct_name.as_deref() == Some(cname) && (allow_block || !l.is_block) {
                    return l.id;
                }
            }
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("no enclosing DO loop named `{cname}`"),
            ));
            return 0;
        }
        if let Some(l) = self.loop_stack.iter().rev().find(|l| !l.is_block) {
            l.id
        } else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                "EXIT/CYCLE outside of a DO loop",
            ));
            0
        }
    }

    pub(super) fn lower_do_bound(&mut self, expr: &Expr, target_base: BaseType) -> HirExpr {
        let he = self.lower_expr(expr);
        if is_null_intrinsic(&he)
            || !he.ty.is_scalar()
            || !(he.ty.base.is_integer() || he.ty.base.is_real())
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                String::from("DO loop bound/step must be a scalar INTEGER or REAL"),
            ));
            let cv = match target_base {
                BaseType::Real(k) => ConstVal::Real(1.0, k),
                BaseType::Integer(k) => ConstVal::Int(1, k),
                _ => ConstVal::Int(1, 4),
            };
            return HirExpr::new(
                FType::scalar(target_base),
                HirExprKind::Const(cv),
                expr.span,
            );
        }
        Self::coerce_expr_base(he, target_base)
    }

    pub(super) fn lower_step_expr(
        &mut self,
        expr: &Expr,
        target_base: BaseType,
        allow_real: bool,
        what: &str,
    ) -> HirExpr {
        let he = self.lower_expr(expr);
        let ok = !is_null_intrinsic(&he)
            && he.ty.is_scalar()
            && (he.ty.base.is_integer() || (allow_real && he.ty.base.is_real()));
        if !ok {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                if allow_real {
                    format!("{what} must be a scalar INTEGER or REAL")
                } else {
                    format!("{what} must be a scalar INTEGER expression")
                },
            ));
            let cv = match target_base {
                BaseType::Real(k) => ConstVal::Real(1.0, k),
                BaseType::Integer(k) => ConstVal::Int(1, k),
                _ => ConstVal::Int(1, 8),
            };
            return HirExpr::new(
                FType::scalar(target_base),
                HirExprKind::Const(cv),
                expr.span,
            );
        }
        let cv = match &he.kind {
            HirExprKind::Const(c) => Some(c.clone()),
            _ => {
                let env = self.const_env();
                eval_const_expr(expr, &env)
            }
        };
        let is_zero = match cv {
            Some(ConstVal::Int(n, _)) => match target_base {
                BaseType::Integer(k) => trunc_int_kind(n, k) == 0,
                _ => n == 0,
            },
            Some(ConstVal::Real(v, _)) => match target_base {
                BaseType::Integer(k) => trunc_int_kind(v as i64, k) == 0,
                BaseType::Real(_) => v == 0.0,
                _ => false,
            },
            _ => false,
        };
        if is_zero {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                format!("{what} cannot be zero"),
            ));
        }
        Self::coerce_expr_base(he, target_base)
    }

    pub(super) fn lower_scalar_int_index(&mut self, expr: &Expr, what: &str) -> HirExpr {
        let he = self.lower_expr(expr);
        if is_null_intrinsic(&he) || !he.ty.is_scalar() || !he.ty.base.is_integer() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                format!("{what} must be a scalar INTEGER expression"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT8),
                HirExprKind::Const(ConstVal::Int(1, 8)),
                expr.span,
            );
        }
        Self::coerce_expr_base(he, BaseType::INT8)
    }

    /// Lower an ALLOCATABLE/POINTER slot designator (`=>`, `ALLOCATE`, `DEALLOCATE`, `NULLIFY`,
    /// `MOVE_ALLOC`, `C_F_POINTER`); callers validate slot modifiability via
    /// [`Self::hir_expr_slot_is_modifiable`].
    pub(super) fn lower_slot_designator(&mut self, expr: &Expr) -> HirExpr {
        if expr_has_paren_in_designator(expr) {
            let he = self.lower_expr(expr);
            return HirExpr::new(he.ty, HirExprKind::Const(ConstVal::Int(0, 4)), expr.span);
        }
        match &expr.kind {
            ExprKind::Var(name) => {
                if !self.local_map.contains_key(name) && self.constants.contains_key(name) {
                    let lid = self.resolve_or_implicit_var(name, expr.span);
                    let ty = self.locals[lid.0 as usize].ty.clone();
                    return HirExpr::new(ty, HirExprKind::Local(lid), expr.span);
                }
                if let Some(he) = self.try_lookup_existing_var(name, expr.span) {
                    return he;
                }
                let lid = self.resolve_or_implicit_var(name, expr.span);
                let ty = self.locals[lid.0 as usize].ty.clone();
                HirExpr::new(ty, HirExprKind::Local(lid), expr.span)
            }
            _ => self.lower_expr(expr),
        }
    }

    /// Lower a value-modifiable lvalue expression (assignment target, `READ` target, output arg).
    pub(super) fn lower_lvalue(&mut self, expr: &Expr) -> HirExpr {
        let is_paren = expr_has_paren_in_designator(expr);
        let he = match &expr.kind {
            ExprKind::Var(name) => {
                if !self.local_map.contains_key(name) && self.constants.contains_key(name) {
                    let lid = self.resolve_or_implicit_var(name, expr.span);
                    let ty = self.locals[lid.0 as usize].ty.clone();
                    return HirExpr::new(ty, HirExprKind::Local(lid), expr.span);
                }
                if let Some(he) = self.try_lookup_existing_var(name, expr.span) {
                    he
                } else {
                    let lid = self.resolve_or_implicit_var(name, expr.span);
                    let ty = self.locals[lid.0 as usize].ty.clone();
                    HirExpr::new(ty, HirExprKind::Local(lid), expr.span)
                }
            }
            _ => self.lower_expr(expr),
        };
        if is_paren || !self.hir_expr_value_is_modifiable(&he) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                String::from(
                    "cannot assign to or modify an INTENT(IN) dummy or non-variable expression",
                ),
            ));
        }
        he
    }

    pub(super) fn bind_construct_loop_var(
        &mut self,
        var: &str,
        v_base: BaseType,
        prefix: &str,
        shadowed: &mut ConstructVarShadow,
    ) -> LocalId {
        shadowed
            .entry(String::from(var))
            .or_insert_with(|| SavedConstructVar {
                local_id: self.local_map.get(var).copied(),
                var_type: self.var_types.get(var).cloned(),
                const_val: self.constants.get(var).cloned(),
                stmt_func: self.stmt_funcs.get(var).cloned(),
                derived_id: self.derived_map.get(var).copied(),
                external_name: self.external_names.get(var).cloned(),
                intrinsic_name: self.intrinsic_names.get(var).cloned(),
                visible_proc: self.visible_procs.get(var).cloned(),
                generics: self.generics.get(var).cloned(),
                mod_var: self.mod_vars.get(var).cloned(),
                was_non_intr: self.non_intr_entities.contains(var),
                was_shadowed_host: self.shadowed_host_names.contains(var),
                was_const_non_var: self.const_non_var_names.contains(var),
                was_const_ptr_alloc: self.const_ptr_alloc_vars.contains(var),
            });
        let uid = self.ctx.next_anon_id;
        self.ctx.next_anon_id += 1;
        let vty = FType::scalar(v_base);
        let lid = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id: lid,
            name: format!("{prefix}_{var}_{uid}"),
            ty: vty.clone(),
            storage: LocalStorage::Stack,
            is_allocatable: false,
            is_pointer: false,
            is_shared: false,
            is_block_scoped: true,
            dim_exprs: Vec::new(),
            char_len_expr: None,
            init_expr: None,
        });
        self.local_map.insert(String::from(var), lid);
        self.var_types.insert(String::from(var), vty);
        self.constants.remove(var);
        self.stmt_funcs.remove(var);
        self.derived_map.remove(var);
        self.external_names.remove(var);
        self.intrinsic_names.remove(var);
        self.visible_procs.remove(var);
        self.generics.remove(var);
        self.mod_vars.remove(var);
        self.const_non_var_names.remove(var);
        self.const_ptr_alloc_vars.remove(var);
        self.non_intr_entities.insert(String::from(var));
        self.shadowed_host_names.insert(String::from(var));
        lid
    }

    pub(super) fn restore_construct_loop_vars(&mut self, shadowed: ConstructVarShadow) {
        for (name, prev) in shadowed {
            match prev.local_id {
                Some(lid) => {
                    self.local_map.insert(name.clone(), lid);
                }
                None => {
                    self.local_map.remove(&name);
                }
            }
            match prev.var_type {
                Some(ty) => {
                    self.var_types.insert(name.clone(), ty);
                }
                None => {
                    self.var_types.remove(&name);
                }
            }
            match prev.const_val {
                Some(cv) => {
                    self.constants.insert(name.clone(), cv);
                }
                None => {
                    self.constants.remove(&name);
                }
            }
            match prev.stmt_func {
                Some(sf) => {
                    self.stmt_funcs.insert(name.clone(), sf);
                }
                None => {
                    self.stmt_funcs.remove(&name);
                }
            }
            match prev.derived_id {
                Some(did) => {
                    self.derived_map.insert(name.clone(), did);
                }
                None => {
                    self.derived_map.remove(&name);
                }
            }
            match prev.external_name {
                Some(ext) => {
                    self.external_names.insert(name.clone(), ext);
                }
                None => {
                    self.external_names.remove(&name);
                }
            }
            match prev.intrinsic_name {
                Some(intr) => {
                    self.intrinsic_names.insert(name.clone(), intr);
                }
                None => {
                    self.intrinsic_names.remove(&name);
                }
            }
            match prev.visible_proc {
                Some(vp) => {
                    self.visible_procs.insert(name.clone(), vp);
                }
                None => {
                    self.visible_procs.remove(&name);
                }
            }
            match prev.generics {
                Some(g) => {
                    self.generics.insert(name.clone(), g);
                }
                None => {
                    self.generics.remove(&name);
                }
            }
            match prev.mod_var {
                Some(mv) => {
                    self.mod_vars.insert(name.clone(), mv);
                }
                None => {
                    self.mod_vars.remove(&name);
                }
            }
            if prev.was_non_intr {
                self.non_intr_entities.insert(name.clone());
            } else {
                self.non_intr_entities.remove(&name);
            }
            if prev.was_const_non_var {
                self.const_non_var_names.insert(name.clone());
            } else {
                self.const_non_var_names.remove(&name);
            }
            if prev.was_const_ptr_alloc {
                self.const_ptr_alloc_vars.insert(name.clone());
            } else {
                self.const_ptr_alloc_vars.remove(&name);
            }
            if prev.was_shadowed_host {
                self.shadowed_host_names.insert(name);
            } else {
                self.shadowed_host_names.remove(&name);
            }
        }
    }

    pub(super) fn restore_shadowed_names(&mut self, shadowed: ShadowedBindings) {
        for (name, (prev_loc, prev_ty, prev_const)) in shadowed {
            match prev_loc {
                Some(lid) => {
                    self.local_map.insert(name.clone(), lid);
                }
                None => {
                    self.local_map.remove(&name);
                }
            }
            match prev_ty {
                Some(ty) => {
                    self.var_types.insert(name.clone(), ty);
                }
                None => {
                    self.var_types.remove(&name);
                }
            }
            match prev_const {
                Some(cv) => {
                    self.constants.insert(name, cv);
                }
                None => {
                    self.constants.remove(&name);
                }
            }
        }
    }
}

pub(super) fn walk_stmts<'a>(stmts: &'a [Stmt], enter_blocks: bool, f: &mut impl FnMut(&'a Stmt)) {
    for s in stmts {
        f(s);
        match &s.kind {
            StmtKind::If {
                then_body,
                else_ifs,
                else_body,
                ..
            } => {
                walk_stmts(then_body, enter_blocks, f);
                for (_, b) in else_ifs {
                    walk_stmts(b, enter_blocks, f);
                }
                walk_stmts(else_body, enter_blocks, f);
            }
            StmtKind::Do { body, .. } | StmtKind::Forall { body, .. } => {
                walk_stmts(body, enter_blocks, f);
            }
            StmtKind::Block { body, .. } | StmtKind::Associate { body, .. } => {
                if enter_blocks {
                    walk_stmts(body, enter_blocks, f);
                }
            }
            StmtKind::SelectCase { cases, .. } => {
                for c in cases {
                    walk_stmts(&c.body, enter_blocks, f);
                }
            }
            StmtKind::Where {
                then_body,
                else_wheres,
                ..
            } => {
                walk_stmts(then_body, enter_blocks, f);
                for (_, b) in else_wheres {
                    walk_stmts(b, enter_blocks, f);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn collect_block_local_names(
    decls: &[DeclStmt],
    body: &[Stmt],
    shadowed: &mut BTreeSet<String>,
) {
    for d in decls {
        match d {
            DeclStmt::TypeDecl { entities, .. } | DeclStmt::Procedure { entities, .. } => {
                for e in entities {
                    shadowed.insert(e.name.clone());
                }
            }
            DeclStmt::Dimension { items, .. }
            | DeclStmt::Allocatable { items, .. }
            | DeclStmt::Pointer { items, .. }
            | DeclStmt::Target { items, .. } => {
                for (n, _) in items {
                    shadowed.insert(n.clone());
                }
            }
            DeclStmt::Save { items, .. } => {
                for it in items {
                    if let SaveItem::Var(n) = it {
                        shadowed.insert(n.clone());
                    }
                }
            }
            DeclStmt::Parameter { items, .. } => {
                for (n, _) in items {
                    shadowed.insert(n.clone());
                }
            }
            DeclStmt::Common { blocks, .. } => {
                for b in blocks {
                    for (n, _) in &b.items {
                        shadowed.insert(n.clone());
                    }
                }
            }
            DeclStmt::Equivalence { groups, .. } => {
                for grp in groups {
                    for item in grp {
                        if let Some(n) = root_var_name(item) {
                            shadowed.insert(n);
                        }
                    }
                }
            }
            DeclStmt::Data { groups, .. } => {
                for grp in groups {
                    collect_data_target_names(&grp.targets, shadowed);
                }
            }
            _ => {}
        }
    }
    let mut bdata = Vec::new();
    collect_body_data(body, &mut bdata);
    for grp in bdata {
        collect_data_target_names(&grp.targets, shadowed);
    }
}

pub(super) fn collect_assigned_names(stmts: &[Stmt], out: &mut BTreeSet<String>) {
    fn walk(stmts: &[Stmt], shadowed: &BTreeSet<String>, out: &mut BTreeSet<String>) {
        for s in stmts {
            match &s.kind {
                StmtKind::Assign { lhs, .. } | StmtKind::PointerAssign { lhs, .. } => {
                    if let Some(n) = root_var_name(lhs)
                        && !shadowed.contains(&n)
                    {
                        out.insert(n);
                    }
                }
                StmtKind::Do { header, body, .. } => {
                    if let DoHeader::Range {
                        var, local_type, ..
                    } = header
                    {
                        if local_type.is_some() {
                            let mut inner_shadowed = shadowed.clone();
                            inner_shadowed.insert(var.clone());
                            walk(body, &inner_shadowed, out);
                            continue;
                        }
                        if !shadowed.contains(var) {
                            out.insert(var.clone());
                        }
                    }
                    walk(body, shadowed, out);
                }
                StmtKind::Read { items, .. } => {
                    let mut tmp = BTreeSet::new();
                    for it in items {
                        collect_io_item_vars(it, &mut tmp);
                    }
                    for n in tmp {
                        if !shadowed.contains(&n) {
                            out.insert(n);
                        }
                    }
                }
                StmtKind::If {
                    then_body,
                    else_ifs,
                    else_body,
                    ..
                } => {
                    walk(then_body, shadowed, out);
                    for (_, b) in else_ifs {
                        walk(b, shadowed, out);
                    }
                    walk(else_body, shadowed, out);
                }
                StmtKind::Forall { body, .. } => walk(body, shadowed, out),
                StmtKind::Block { decls, body, .. } => {
                    let mut inner_shadowed = shadowed.clone();
                    collect_block_local_names(decls, body, &mut inner_shadowed);
                    walk(body, &inner_shadowed, out);
                }
                StmtKind::Associate { bindings, body, .. } => {
                    let mut inner_shadowed = shadowed.clone();
                    for (alias, _) in bindings {
                        inner_shadowed.insert(alias.clone());
                    }
                    walk(body, &inner_shadowed, out);
                }
                StmtKind::SelectCase { cases, .. } => {
                    for c in cases {
                        walk(&c.body, shadowed, out);
                    }
                }
                StmtKind::Where {
                    then_body,
                    else_wheres,
                    ..
                } => {
                    walk(then_body, shadowed, out);
                    for (_, b) in else_wheres {
                        walk(b, shadowed, out);
                    }
                }
                _ => {}
            }
        }
    }
    walk(stmts, &BTreeSet::new(), out);
}

pub(super) fn collect_io_item_vars(item: &IoItem, out: &mut BTreeSet<String>) {
    match item {
        IoItem::Expr(e) => {
            if let Some(n) = root_var_name(e) {
                out.insert(n);
            }
        }
        IoItem::ImpliedDo { items, var, .. } => {
            out.insert(var.clone());
            for it in items {
                collect_io_item_vars(it, out);
            }
        }
    }
}

/// How a statement refers to a label: as a branch target, as a FORMAT statement, or in
/// ASSIGN, which takes either.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LabelUse {
    Branch,
    Format,
    Assign,
}

impl ProcAnalyzer<'_, '_, '_> {
    /// Keep the labels the branch statement `stmt` refers to for `check_label_refs`.
    fn note_branch_labels(&mut self, stmt: &Stmt) {
        let span = stmt.span;
        let branch = |l: &u32| (*l, span, LabelUse::Branch);
        match &stmt.kind {
            StmtKind::Goto(l) => self.label_refs.push(branch(l)),
            StmtKind::ComputedGoto { labels, .. } | StmtKind::AssignedGoto { labels, .. } => {
                self.label_refs.extend(labels.iter().map(branch));
            }
            StmtKind::ArithmeticIf {
                neg_label,
                zero_label,
                pos_label,
                ..
            } => {
                let labels = [neg_label, zero_label, pos_label];
                self.label_refs.extend(labels.into_iter().map(branch));
            }
            StmtKind::AssignLabel { label, .. } => {
                self.label_refs.push((*label, span, LabelUse::Assign));
            }
            StmtKind::Call { args, .. } => {
                for a in args {
                    if let CallArg::AltReturn(l) = a {
                        self.label_refs.push(branch(l));
                    }
                }
            }
            _ => {}
        }
    }

    /// Report each label a statement refers to that names no statement of the unit `body`
    /// of the kind it needs: a branch target (F2018 C1169, C1170, C1214, C1536) or a FORMAT
    /// statement (C1230). `end_label` labels the unit's END statement.
    pub(super) fn check_label_refs(&mut self, body: &[Stmt], end_label: Option<u32>) {
        let mut targets: BTreeSet<u32> = end_label.into_iter().collect();
        walk_stmts(body, true, &mut |s| {
            if !matches!(s.kind, StmtKind::Format { .. }) {
                targets.extend(s.label);
            }
            if let StmtKind::If { end_label, .. }
            | StmtKind::SelectCase { end_label, .. }
            | StmtKind::Do { end_label, .. }
            | StmtKind::Block { end_label, .. }
            | StmtKind::Associate { end_label, .. } = &s.kind
            {
                targets.extend(*end_label);
            }
        });
        for (label, span, used) in core::mem::take(&mut self.label_refs) {
            let (target, format) = (targets.contains(&label), self.formats.contains_key(&label));
            let msg = match used {
                LabelUse::Branch if target => continue,
                LabelUse::Format if format => continue,
                LabelUse::Assign if target || format => continue,
                LabelUse::Branch if format => {
                    format!("label {label} is a FORMAT statement, not a branch target")
                }
                LabelUse::Format if target => format!("label {label} is not a FORMAT statement"),
                LabelUse::Format => format!("FORMAT label {label} is not defined"),
                _ => format!("label {label} is not defined"),
            };
            self.ctx
                .errors
                .push(FortranError::new(Phase::Sema, span, msg));
        }
    }
}

pub(super) fn collect_body_formats(
    stmts: &[Stmt],
    out: &mut BTreeMap<u32, String>,
    errors: &mut Vec<FortranError>,
) {
    walk_stmts(stmts, true, &mut |s| {
        if let StmtKind::Format { spec } = &s.kind {
            errors.extend(format_diagnostic(&format!("({spec})"), s.span));
            if let Some(lbl) = s.label {
                out.insert(lbl, spec.clone());
            }
        }
    });
}

type CharCaseRange = (Option<Vec<u8>>, Option<Vec<u8>>);

/// Constant CASE values of one SELECT CASE, kept to diagnose overlapping selectors.
#[derive(Default)]
struct CaseValuesSeen {
    ints: Vec<(Option<i64>, Option<i64>)>,
    logicals: [bool; 2],
    chars: Vec<CharCaseRange>,
}

/// Checks that lowered CASE selector `se` is a scalar of the SELECT CASE expression's type.
fn check_case_selector(
    se: &HirExpr,
    select_base: BaseType,
    expr_ok: bool,
    errors: &mut Vec<FortranError>,
) -> bool {
    if is_null_intrinsic(se) || !se.ty.is_scalar() {
        errors.push(FortranError::new(
            Phase::Sema,
            se.span,
            String::from("CASE selector must be a scalar expression"),
        ));
        false
    } else if expr_ok
        && !((select_base.is_integer() && se.ty.base.is_integer())
            || (select_base.is_logical() && se.ty.base.is_logical())
            || (select_base.is_character() && se.ty.base.is_character()))
    {
        errors.push(FortranError::new(
            Phase::Sema,
            se.span,
            String::from("CASE selector type does not match SELECT CASE expression"),
        ));
        false
    } else {
        true
    }
}
