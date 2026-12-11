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
use super::super::{
    DeclRole, ExternalNameInfo, ModuleProcSig, ModuleVarSig, bind_procedure_decl_sig,
    check_derived_group_layout, check_entity_init_valid, coerce_compact_entity_init,
    coerce_data_vals_init, coerce_datavals_const, collect_attr_decls, collect_interface_members,
    collect_typed_decl_names, const_base_assignable, decls_have_generic_name,
    default_const_for_type, default_init_bytes_for_type, eval_data_vals_const, expand_data_vals,
    external_link_name, filter_assignment_members, filter_operator_members,
    finalize_parameter_const, finalize_pending_f77_param, init_bytes_or_default, is_null_ast_expr,
    populate_derived_type, record_f77_param, resolve_entity_char_len, resolve_procedure_decl_sig,
    validate_bind_c_name, validate_decl_storage_type,
};
use super::call::{base_types_compatible, char_const_lens_match};
use super::expr::{
    expr_has_paren_in_designator, hir_expr_has_vector_subscript, is_moldless_null_intrinsic,
    is_null_intrinsic,
};
use super::init::{collect_body_data, collect_data_target_names, root_var_name};
use super::sig::{
    check_self_spec_refs, collect_scope_proc_hints, compute_subprogram_sig_with_host,
    implicit_type_of, record_case_range,
};
use super::{
    ActiveLoop, ConstructVarShadow, ProcAnalyzer, SavedConstructVar, ShadowedBindings, StmtFuncDef,
};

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
        let kind = match &stmt.kind {
            StmtKind::Continue => HirStmtKind::Continue,
            StmtKind::Format { .. } | StmtKind::Data(_) | StmtKind::Entry { .. } => {
                if label.is_some() {
                    HirStmtKind::Continue
                } else {
                    return None;
                }
            }
            StmtKind::Assign { lhs, rhs } => {
                let hlhs = self.lower_lvalue(lhs);
                let hrhs = self.lower_expr(rhs);
                // Check for defined `INTERFACE ASSIGNMENT(=)` overload (`NULL(MOLD)` is valid
                // only when matched to a `POINTER, INTENT(IN)` / `OPTIONAL` RHS dummy).
                if !is_moldless_null_intrinsic(&hrhs)
                    && let Some(sig) = self.resolve_defined_assignment(&hlhs.ty, &hrhs.ty)
                {
                    let callee = self.callee_from_sig(&sig);
                    let rhs_is_paren = expr_has_paren_in_designator(rhs);
                    let args = self.marshal_explicit_args(
                        &sig,
                        &[(None, hlhs, false), (None, hrhs, rhs_is_paren)],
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
                            String::from(
                                "NULL() cannot be used as the right-hand side of assignment",
                            ),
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
            } => {
                let hcond = self.lower_expr(cond);
                if is_null_intrinsic(&hcond) || !hcond.ty.is_scalar() || !hcond.ty.base.is_logical()
                {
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
                        if is_null_intrinsic(&hc) || !hc.ty.is_scalar() || !hc.ty.base.is_logical()
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                c.span,
                                String::from(
                                    "ELSE IF condition must be a scalar LOGICAL expression",
                                ),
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
                    end_label: *end_label,
                }
            }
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
            } => {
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
                let mut seen_int_ranges: Vec<(Option<i64>, Option<i64>)> = Vec::new();
                let mut seen_log_vals = [false; 2];
                type CharCaseRange = (Option<Vec<u8>>, Option<Vec<u8>>);
                let mut seen_char_ranges: Vec<CharCaseRange> = Vec::new();
                let hcases = cases
                    .iter()
                    .map(|arm| {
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
                                    let check_sel =
                                        |se: &HirExpr, errors: &mut Vec<FortranError>| -> bool {
                                            if is_null_intrinsic(se) || !se.ty.is_scalar() {
                                                errors.push(FortranError::new(
                                                    Phase::Sema,
                                                    se.span,
                                                    String::from(
                                                        "CASE selector must be a scalar expression",
                                                    ),
                                                ));
                                                false
                                            } else if expr_ok
                                                && !((hexpr.ty.base.is_integer()
                                                    && se.ty.base.is_integer())
                                                    || (hexpr.ty.base.is_logical()
                                                        && se.ty.base.is_logical())
                                                    || (hexpr.ty.base.is_character()
                                                        && se.ty.base.is_character()))
                                            {
                                                errors.push(FortranError::new(
                                                    Phase::Sema,
                                                    se.span,
                                                    String::from(
                                                        "CASE selector type does not match SELECT CASE expression",
                                                    ),
                                                ));
                                                false
                                            } else {
                                                true
                                            }
                                        };
                                    let eval_case_const =
                                        |e: &Expr,
                                         sel_ok: bool,
                                         this: &mut Self|
                                         -> Option<ConstVal> {
                                            let cv = {
                                                let env = this.const_env();
                                                eval_const_expr(e, &env)
                                            };
                                            if sel_ok && cv.is_none() {
                                                this.ctx.errors.push(FortranError::new(
                                                    Phase::Sema,
                                                    e.span,
                                                    String::from(
                                                        "CASE selector must be a constant expression",
                                                    ),
                                                ));
                                            }
                                            cv
                                        };
                                    match s {
                                        CaseSelector::Single(e) => {
                                            let he = self.lower_expr(e);
                                            let sel_ok = check_sel(&he, &mut self.ctx.errors);
                                            let cv = eval_case_const(e, sel_ok, self);
                                            if expr_ok && sel_ok && let Some(cv) = cv {
                                                match (hexpr.ty.base, cv) {
                                                    (BaseType::Integer(_), ConstVal::Int(v, _)) => {
                                                        record_case_range(
                                                            &mut seen_int_ranges,
                                                            Some(v),
                                                            Some(v),
                                                            i64::cmp,
                                                            e.span,
                                                            &mut self.ctx.errors,
                                                        );
                                                    }
                                                    (BaseType::Logical(_), ConstVal::Logical(b, _)) => {
                                                        let idx = usize::from(b);
                                                        if seen_log_vals[idx] {
                                                            self.ctx.errors.push(FortranError::new(
                                                                Phase::Sema,
                                                                e.span,
                                                                String::from(
                                                                    "overlapping CASE selector in SELECT CASE",
                                                                ),
                                                            ));
                                                        } else {
                                                            seen_log_vals[idx] = true;
                                                        }
                                                    }
                                                    (BaseType::Character(_), ConstVal::Char(v)) => {
                                                        record_case_range(
                                                            &mut seen_char_ranges,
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
                                            hsels.push(HirCaseSelector::Single(he));
                                        }
                                        CaseSelector::Range { lo, hi } => {
                                            if hexpr.ty.base.is_logical() {
                                                self.ctx.errors.push(FortranError::new(
                                                    Phase::Sema,
                                                    span,
                                                    String::from(
                                                        "range CASE selector is not allowed for LOGICAL SELECT CASE",
                                                    ),
                                                ));
                                            }
                                            let mut lo_ok = true;
                                            let mut lo_cv = None;
                                            let hlo = lo.as_ref().map(|e| {
                                                let he = self.lower_expr(e);
                                                lo_ok = check_sel(&he, &mut self.ctx.errors);
                                                lo_cv = eval_case_const(e, lo_ok, self);
                                                he
                                            });
                                            let mut hi_ok = true;
                                            let mut hi_cv = None;
                                            let hhi = hi.as_ref().map(|e| {
                                                let he = self.lower_expr(e);
                                                hi_ok = check_sel(&he, &mut self.ctx.errors);
                                                hi_cv = eval_case_const(e, hi_ok, self);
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
                                                if hexpr.ty.base.is_integer() {
                                                    let la = lo_cv.as_ref().and_then(ConstVal::as_i64);
                                                    let hb = hi_cv.as_ref().and_then(ConstVal::as_i64);
                                                    record_case_range(
                                                        &mut seen_int_ranges,
                                                        la,
                                                        hb,
                                                        i64::cmp,
                                                        range_span,
                                                        &mut self.ctx.errors,
                                                    );
                                                } else if hexpr.ty.base.is_character() {
                                                    let la = match lo_cv {
                                                        Some(ConstVal::Char(v)) => Some(v),
                                                        _ => None,
                                                    };
                                                    let hb = match hi_cv {
                                                        Some(ConstVal::Char(v)) => Some(v),
                                                        _ => None,
                                                    };
                                                    record_case_range(
                                                        &mut seen_char_ranges,
                                                        la,
                                                        hb,
                                                        |a, b| fortran_str_cmp(a, b),
                                                        range_span,
                                                        &mut self.ctx.errors,
                                                    );
                                                }
                                            }
                                            hsels.push(HirCaseSelector::Range { lo: hlo, hi: hhi });
                                        }
                                    }
                                }
                                Some(hsels)
                            }
                        };
                        HirCaseArm {
                            selectors,
                            body: self.lower_stmts(&arm.body),
                        }
                    })
                    .collect();
                HirStmtKind::SelectCase {
                    expr: hexpr,
                    cases: hcases,
                    end_label: *end_label,
                }
            }
            StmtKind::Do {
                construct_name,
                end_label,
                header,
                body,
            } => {
                let loop_id = self.next_loop_id;
                self.next_loop_id += 1;
                let mut do_shadowed: Option<ConstructVarShadow> = None;
                let mut do_readonly_lid: Option<LocalId> = None;
                let hheader = match header {
                    DoHeader::Infinite => HirDoHeader::Infinite,
                    DoHeader::While(cond) => {
                        let hc = self.lower_expr(cond);
                        if is_null_intrinsic(&hc) || !hc.ty.is_scalar() || !hc.ty.base.is_logical()
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                cond.span,
                                String::from(
                                    "DO WHILE condition must be a scalar LOGICAL expression",
                                ),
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
                                BaseType::Integer(self.ctx.opts.default_int_kind),
                            );
                            let v_base = if raw_base.is_integer() {
                                raw_base
                            } else {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    String::from("DO CONCURRENT index type must be INTEGER"),
                                ));
                                BaseType::Integer(self.ctx.opts.default_int_kind)
                            };
                            let hs = Self::coerce_expr_base(
                                self.lower_scalar_int_index(start, "DO CONCURRENT bound"),
                                v_base,
                            );
                            let he = Self::coerce_expr_base(
                                self.lower_scalar_int_index(end, "DO CONCURRENT bound"),
                                v_base,
                            );
                            let hst = step.as_ref().map(|e| {
                                self.lower_step_expr(e, v_base, false, "DO CONCURRENT step")
                            });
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
                                    format!(
                                        "INTENT(IN) dummy `{var}` cannot be a DO control variable"
                                    ),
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
                                    format!(
                                        "DO control variable `{var}` must be a scalar INTEGER or REAL"
                                    ),
                                ));
                                BaseType::Integer(self.ctx.opts.default_int_kind)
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
                    end_label: *end_label,
                    header: hheader,
                    body: hbody,
                }
            }
            StmtKind::Block {
                construct_name,
                decls,
                body,
                end_label,
            } => {
                let block_id = self.next_loop_id;
                self.next_loop_id += 1;
                let mut shadowed = ShadowedBindings::new();
                struct BlockShadowedExtra {
                    derived_id: Option<DerivedId>,
                    generics: Option<Vec<ModuleProcSig>>,
                    mod_var: Option<ModuleVarSig>,
                    visible_proc: Option<ModuleProcSig>,
                    stmt_func: Option<StmtFuncDef>,
                    dim_specs: Option<Vec<DimSpec>>,
                    prev_external: Option<ExternalNameInfo>,
                    prev_intrinsic: Option<String>,
                    was_non_intr_entity: bool,
                    was_shadowed_host: bool,
                }
                let mut shadowed_extra: BTreeMap<String, BlockShadowedExtra> = BTreeMap::new();
                let mut saved_operators: Option<BTreeMap<String, Vec<ModuleProcSig>>> = None;
                let mut saved_assignments: Option<Vec<ModuleProcSig>> = None;
                let mut block_generic_names: BTreeSet<String> = BTreeSet::new();
                let mut block_init_stmts: Vec<(Option<LocalId>, HirStmt)> = Vec::new();
                let mut block_pending_inits: Vec<(LocalId, String, FType, EntityInit, bool, Span)> =
                    Vec::new();
                let mut scoped_allocs: Vec<LocalId> = Vec::new();
                let mut scoped_allocatables: Vec<LocalId> = Vec::new();
                let mut block_decl_types: BTreeMap<String, FType> = BTreeMap::new();
                let mut block_f77_params: BTreeSet<String> = BTreeSet::new();
                let block_typed_names = collect_typed_decl_names(decls);
                let mut block_pending_f77: BTreeMap<String, (ConstVal, Span)> = BTreeMap::new();
                let mut block_saved_names: BTreeSet<String> = BTreeSet::new();
                let mut block_non_common_decls: Vec<DeclStmt> = Vec::with_capacity(decls.len());
                let mut block_ext_names: BTreeSet<String> = BTreeSet::new();
                let mut block_intr_names: BTreeSet<String> = BTreeSet::new();
                let mut block_proc_names: BTreeSet<String> = BTreeSet::new();
                let mut block_const_non_intr: BTreeSet<String> = BTreeSet::new();
                let mut block_non_var_names: BTreeSet<String> = BTreeSet::new();
                for d in decls {
                    match d {
                        DeclStmt::Common { span: dsp, .. }
                        | DeclStmt::Equivalence { span: dsp, .. }
                        | DeclStmt::Implicit { span: dsp, .. }
                        | DeclStmt::ImplicitNone { span: dsp }
                        | DeclStmt::Intent { span: dsp, .. }
                        | DeclStmt::Optional { span: dsp, .. }
                        | DeclStmt::Value { span: dsp, .. } => {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *dsp,
                                String::from(
                                    "COMMON, EQUIVALENCE, IMPLICIT, INTENT, OPTIONAL, and VALUE declarations are not allowed inside BLOCK",
                                ),
                            ));
                        }
                        DeclStmt::External { names, .. } => {
                            for n in names {
                                block_ext_names.insert(n.clone());
                                block_const_non_intr.insert(n.clone());
                            }
                            block_non_common_decls.push(d.clone());
                        }
                        DeclStmt::Intrinsic { names, .. } => {
                            for n in names {
                                block_intr_names.insert(n.clone());
                            }
                            block_non_common_decls.push(d.clone());
                        }
                        DeclStmt::Procedure { entities, .. } => {
                            for ent in entities {
                                block_const_non_intr.insert(ent.name.clone());
                            }
                            block_non_common_decls.push(d.clone());
                        }
                        DeclStmt::Interface(ib) => {
                            if !ib.is_abstract
                                && let Some(GenericSpec::Name(gname)) = &ib.spec
                            {
                                block_non_var_names.insert(gname.clone());
                            }
                            for b in &ib.bodies {
                                block_const_non_intr.insert(b.name.clone());
                            }
                            block_non_common_decls.push(d.clone());
                        }
                        DeclStmt::TypeDecl {
                            attrs, entities, ..
                        } => {
                            let has_ext = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                            let has_intr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                            if has_ext || has_intr {
                                for ent in entities {
                                    if has_ext {
                                        block_ext_names.insert(ent.name.clone());
                                        block_const_non_intr.insert(ent.name.clone());
                                    }
                                    if has_intr {
                                        block_intr_names.insert(ent.name.clone());
                                    }
                                }
                            }
                            block_non_common_decls.push(d.clone());
                        }
                        _ => block_non_common_decls.push(d.clone()),
                    }
                }
                let saved_const_extra_non_intr =
                    core::mem::replace(&mut self.const_extra_non_intr, block_const_non_intr);
                let saved_const_extra_intr =
                    core::mem::replace(&mut self.const_extra_intr, block_intr_names.clone());
                let saved_const_non_var_names = self.const_non_var_names.clone();
                self.const_non_var_names.extend(block_non_var_names);
                let saved_const_ptr_alloc_vars = self.const_ptr_alloc_vars.clone();
                let block_attrs = collect_attr_decls(&block_non_common_decls);
                let block_alloc_names = block_attrs.alloc;
                let block_ptr_names = block_attrs.ptr;
                let block_target_names = block_attrs.target;
                let block_extra_dims = block_attrs.dims;
                let mut block_type_defs: Vec<DerivedId> = Vec::new();
                let mut block_pending_specs: Vec<(
                    LocalId,
                    Vec<DimSpec>,
                    Option<CharLenSpec>,
                    BaseType,
                )> = Vec::new();
                let mut block_save_all = false;
                macro_rules! save_block_shadow {
                    ($name:expr) => {{
                        let nm: &str = $name;
                        shadowed.entry(String::from(nm)).or_insert_with(|| {
                            (
                                self.local_map.get(nm).copied(),
                                self.var_types.get(nm).cloned(),
                                self.constants.get(nm).cloned(),
                            )
                        });
                        if !shadowed_extra.contains_key(nm) {
                            shadowed_extra.insert(
                                String::from(nm),
                                BlockShadowedExtra {
                                    derived_id: self.derived_map.get(nm).copied(),
                                    generics: self.generics.get(nm).cloned(),
                                    mod_var: self.mod_vars.get(nm).cloned(),
                                    visible_proc: self.visible_procs.get(nm).cloned(),
                                    stmt_func: self.stmt_funcs.get(nm).cloned(),
                                    dim_specs: self.dim_specs_map.get(nm).cloned(),
                                    prev_external: self.external_names.get(nm).cloned(),
                                    prev_intrinsic: self.intrinsic_names.get(nm).cloned(),
                                    was_non_intr_entity: self.non_intr_entities.contains(nm),
                                    was_shadowed_host: self.shadowed_host_names.contains(nm),
                                },
                            );
                        }
                    }};
                }
                macro_rules! shadow_block_name {
                    ($name:expr, $keep_derived:expr, $keep_generic:expr) => {{
                        let nm: &str = $name;
                        save_block_shadow!(nm);
                        if !$keep_derived {
                            self.derived_map.remove(nm);
                        }
                        if !$keep_generic {
                            self.generics.remove(nm);
                            self.const_non_var_names.remove(nm);
                        }
                        self.mod_vars.remove(nm);
                        self.visible_procs.remove(nm);
                        self.stmt_funcs.remove(nm);
                        self.dim_specs_map.remove(nm);
                        self.external_names.remove(nm);
                        self.intrinsic_names.remove(nm);
                        self.non_intr_entities.remove(nm);
                        self.const_ptr_alloc_vars.remove(nm);
                        self.shadowed_host_names.insert(String::from(nm));
                    }};
                }
                macro_rules! register_block_stack_local {
                    ($name:expr, $ftype:expr, $eff_alloc:expr, $eff_ptr:expr, $dims_vec:expr, $eff_cl:expr, $eb:expr, $allow_default:expr, $vspan:expr) => {{
                        let lid = self.alloc_local(
                            format!("__blk{block_id}_{}", $name),
                            $ftype.clone(),
                            LocalStorage::Stack,
                            $eff_alloc,
                            $eff_ptr,
                        );
                        self.locals[lid.0 as usize].is_block_scoped = true;
                        let dims_v: Vec<DimSpec> = $dims_vec;
                        if !dims_v.is_empty()
                            || matches!($eb, BaseType::Character(CharLen::Dynamic))
                        {
                            block_pending_specs.push((lid, dims_v, $eff_cl, $eb));
                        }
                        let has_dyn_char = matches!($eb, BaseType::Character(CharLen::Dynamic));
                        let needs_dyn_alloc =
                            !$eff_alloc
                                && !$eff_ptr
                                && ($ftype.array.as_ref().is_some_and(|a| {
                                    a.const_len().is_none() && !a.uses_descriptor()
                                }) || has_dyn_char);
                        if needs_dyn_alloc || has_dyn_char {
                            scoped_allocs.push(lid);
                        }
                        if $eff_alloc || (!$eff_ptr && self.ctx.types.type_has_allocatable(&$ftype))
                        {
                            scoped_allocatables.push(lid);
                        }
                        if $allow_default
                            && !$eff_alloc
                            && !$eff_ptr
                            && let Some(def_cv) = default_const_for_type(&$ftype, &self.ctx.types)
                        {
                            block_init_stmts.push((
                                Some(lid),
                                HirStmt {
                                    label: None,
                                    kind: HirStmtKind::Assign {
                                        lhs: HirExpr::new(
                                            $ftype.clone(),
                                            HirExprKind::Local(lid),
                                            $vspan,
                                        ),
                                        rhs: HirExpr::new(
                                            FType::scalar($ftype.base),
                                            HirExprKind::Const(def_cv),
                                            $vspan,
                                        ),
                                    },
                                    span: $vspan,
                                },
                            ));
                        }
                        lid
                    }};
                }
                let mut block_declared_type_names: BTreeSet<String> = BTreeSet::new();
                for d in decls {
                    match d {
                        DeclStmt::Parameter { items, .. } => {
                            for (n, _) in items {
                                block_f77_params.insert(n.clone());
                            }
                        }
                        DeclStmt::TypeDef(td) => {
                            block_declared_type_names.insert(td.name.clone());
                            shadow_block_name!(
                                &td.name,
                                true,
                                decls_have_generic_name(decls, &td.name)
                            );
                            self.local_map.remove(&td.name);
                            self.constants.remove(&td.name);
                            self.var_types.remove(&td.name);
                            let did = self.ctx.types.alloc_derived(
                                td.name.clone(),
                                None,
                                td.is_sequence,
                                td.bind_c,
                            );
                            self.derived_map.insert(td.name.clone(), did);
                        }
                        DeclStmt::Procedure {
                            attrs, entities, ..
                        } => {
                            let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                            for ent in entities {
                                shadow_block_name!(
                                    &ent.name,
                                    false,
                                    !is_ptr && decls_have_generic_name(decls, &ent.name)
                                );
                                self.local_map.remove(&ent.name);
                                self.constants.remove(&ent.name);
                                self.var_types.remove(&ent.name);
                            }
                        }
                        DeclStmt::Interface(ib) => {
                            for sub in &ib.bodies {
                                shadow_block_name!(
                                    &sub.name,
                                    false,
                                    !ib.is_abstract && decls_have_generic_name(decls, &sub.name)
                                );
                                self.local_map.remove(&sub.name);
                                self.constants.remove(&sub.name);
                                self.var_types.remove(&sub.name);
                            }
                            if !ib.is_abstract
                                && let Some(GenericSpec::Name(gname)) = &ib.spec
                            {
                                save_block_shadow!(gname);
                                self.local_map.remove(gname);
                                self.constants.remove(gname);
                                self.mod_vars.remove(gname);
                                self.var_types.remove(gname);
                                self.stmt_funcs.remove(gname);
                                self.const_ptr_alloc_vars.remove(gname);
                                self.shadowed_host_names.insert(gname.clone());
                            }
                        }
                        DeclStmt::Save { items, .. } => {
                            if items.is_empty() {
                                block_save_all = true;
                            } else {
                                for it in items {
                                    if let SaveItem::Var(v) = it {
                                        block_saved_names.insert(v.clone());
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }

                // Register block-local constants, derived types, and variable declarations.
                let mut block_attr_shadowed: BTreeSet<String> = BTreeSet::new();
                let mut block_seen_ptr_alloc: BTreeSet<String> = BTreeSet::new();
                let mut block_declared_params: BTreeSet<String> = BTreeSet::new();
                let mut block_local_inits: BTreeMap<String, Option<ConstVal>> = BTreeMap::new();
                let mut block_save_attr_vars: BTreeSet<String> = BTreeSet::new();
                macro_rules! shadow_block_attr {
                    ($name:expr, $dims:expr, $sp:expr) => {{
                        let n: &str = $name;
                        let ds: &[DimSpec] = $dims;
                        if block_declared_type_names.contains(n) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                $sp,
                                format!(
                                    "derived type `{n}` cannot have variable attributes or storage association"
                                ),
                            ));
                        } else {
                            let ap = block_alloc_names.contains(n) || block_ptr_names.contains(n);
                            if !block_decl_types.contains_key(n) {
                                if block_attr_shadowed.insert(String::from(n)) {
                                    shadow_block_name!(n, false, false);
                                    if block_seen_ptr_alloc.contains(n) {
                                        self.const_ptr_alloc_vars.insert(String::from(n));
                                    }
                                    if !block_f77_params.contains(n)
                                        && !block_declared_params.contains(n)
                                    {
                                        self.constants.remove(n);
                                        self.non_intr_entities.insert(String::from(n));
                                    }
                                    self.local_map.remove(n);
                                    self.var_types.remove(n);
                                }
                                if !ds.is_empty()
                                    && let Some(bt) = implicit_type_of(&self.implicit, n)
                                {
                                    let env = self.const_env();
                                    if let Some(array) = self.ctx.resolve_dims(ds, ap, &env) {
                                        self.var_types.insert(
                                            String::from(n),
                                            FType {
                                                base: bt,
                                                array: Some(array),
                                            },
                                        );
                                    }
                                }
                            } else if !ds.is_empty()
                                && !block_declared_params.contains(n)
                                && !block_proc_names.contains(n)
                                && let Some(cur_ty) = block_decl_types.get(n).cloned()
                            {
                                let env = self.const_env();
                                if let Some(new_ty) =
                                    self.ctx.try_refine_attr_type(&cur_ty, ds, ap, &env)
                                {
                                    block_decl_types.insert(String::from(n), new_ty.clone());
                                    self.var_types.insert(String::from(n), new_ty.clone());
                                    if let Some(&lid) = self.local_map.get(n) {
                                        self.locals[lid.0 as usize].ty = new_ty.clone();
                                        let is_const_len = new_ty
                                            .array
                                            .as_ref()
                                            .is_some_and(|a| a.const_len().is_some());
                                        let is_dyn_char = matches!(
                                            new_ty.base,
                                            BaseType::Character(
                                                CharLen::Dynamic | CharLen::Assumed
                                            )
                                        );
                                        if is_const_len && !is_dyn_char {
                                            scoped_allocs.retain(|&id| id != lid);
                                        }
                                        if is_const_len
                                            && !is_dyn_char
                                            && (block_save_all
                                                || block_saved_names.contains(n)
                                                || block_save_attr_vars.contains(n))
                                        {
                                            let eff_alloc =
                                                self.locals[lid.0 as usize].is_allocatable;
                                            let eff_ptr = self.locals[lid.0 as usize].is_pointer;
                                            let gname = format!("__blk{block_id}_{n}");
                                            let gid = self.create_static_local_global(
                                                &gname, &new_ty, eff_alloc, eff_ptr,
                                            );
                                            let explicit_cv =
                                                block_local_inits.get(n).and_then(|o| o.as_ref());
                                            self.ctx.globals[gid.0 as usize].init_bytes =
                                                init_bytes_or_default(
                                                    explicit_cv,
                                                    &new_ty,
                                                    eff_alloc || eff_ptr,
                                                    &self.ctx.types,
                                                );
                                            self.locals[lid.0 as usize].storage =
                                                LocalStorage::Global(gid);
                                            block_init_stmts.retain(|(ol, _)| *ol != Some(lid));
                                            let has_const = block_local_inits
                                                .get(n)
                                                .is_some_and(Option::is_some);
                                            if has_const {
                                                block_pending_inits.retain(|pi| pi.0 != lid);
                                            } else {
                                                for pi in &mut block_pending_inits {
                                                    if pi.0 == lid {
                                                        pi.2 = new_ty.clone();
                                                        pi.4 = true;
                                                    }
                                                }
                                            }
                                        } else {
                                            for pi in &mut block_pending_inits {
                                                if pi.0 == lid {
                                                    pi.2 = new_ty.clone();
                                                }
                                            }
                                            for (ol, stmt) in &mut block_init_stmts {
                                                if *ol == Some(lid)
                                                    && let HirStmtKind::Assign { lhs, rhs } =
                                                        &mut stmt.kind
                                                {
                                                    lhs.ty = new_ty.clone();
                                                    if let HirExprKind::Const(cv) = &mut rhs.kind
                                                        && matches!(cv, ConstVal::Array { .. })
                                                    {
                                                        *cv = coerce_datavals_const(
                                                            cv.clone(),
                                                            &new_ty,
                                                            &self.ctx.types,
                                                        );
                                                        rhs.ty = cv.ftype();
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }};
                }
                let mut block_type_spans: Vec<(DerivedId, Span)> = Vec::new();
                let mut block_type_names: BTreeSet<String> = BTreeSet::new();
                let mut block_vars: BTreeSet<String> = BTreeSet::new();
                let mut block_var_meta: Vec<(String, Vec<DimSpec>, bool, Span)> = Vec::new();
                let mut block_evaluated_params: BTreeSet<String> = BTreeSet::new();
                let mut block_non_ptr_procs: BTreeSet<String> = BTreeSet::new();
                let mut block_seen_iface_bodies: BTreeSet<String> = BTreeSet::new();
                for d in decls {
                    match d {
                        DeclStmt::TypeDef(td) => {
                            if block_vars.contains(&td.name)
                                || block_evaluated_params.contains(&td.name)
                                || block_decl_types.contains_key(&td.name)
                                || block_proc_names.contains(&td.name)
                                || block_ext_names.contains(&td.name)
                                || block_intr_names.contains(&td.name)
                                || block_attr_shadowed.contains(&td.name)
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    td.span,
                                    format!("duplicate declaration for derived type `{}`", td.name),
                                ));
                                continue;
                            }
                            let Some(&did) = self
                                .derived_map
                                .get(&td.name)
                                .filter(|id| !block_type_defs.contains(id))
                            else {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    td.span,
                                    format!("duplicate declaration for derived type `{}`", td.name),
                                ));
                                continue;
                            };
                            populate_derived_type(
                                self.ctx,
                                did,
                                td,
                                &self.constants,
                                &self.var_types,
                                &self.derived_map,
                                Some(&self.implicit),
                                proc_scope!(self),
                                true,
                            );
                            block_type_defs.push(did);
                            block_type_spans.push((did, td.span));
                            block_type_names.insert(td.name.clone());
                            self.ctx.types.relayout_derived_group(&block_type_defs);
                        }
                        DeclStmt::Dimension { items, span: dspan }
                        | DeclStmt::Allocatable { items, span: dspan }
                        | DeclStmt::Pointer { items, span: dspan }
                        | DeclStmt::Target { items, span: dspan } => {
                            let is_ap = matches!(
                                d,
                                DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. }
                            );
                            for (n, ds) in items {
                                check_self_spec_refs(
                                    n,
                                    None,
                                    None,
                                    ds,
                                    *dspan,
                                    &mut self.ctx.errors,
                                );
                                shadow_block_attr!(n, ds, *dspan);
                                if is_ap && !block_declared_type_names.contains(n) {
                                    block_seen_ptr_alloc.insert(n.clone());
                                    self.const_ptr_alloc_vars.insert(n.clone());
                                }
                            }
                        }
                        DeclStmt::Save { items, span: sspan } => {
                            for it in items {
                                if let SaveItem::Var(n) = it {
                                    shadow_block_attr!(n, &[], *sspan);
                                }
                            }
                        }
                        DeclStmt::Data {
                            groups,
                            span: dspan,
                        } => {
                            let mut dnames = BTreeSet::new();
                            for grp in groups {
                                collect_data_target_names(&grp.targets, &mut dnames);
                            }
                            for n in dnames {
                                shadow_block_attr!(&n, &[], *dspan);
                            }
                        }
                        DeclStmt::Parameter { items, span } => {
                            for (pname, expr) in items {
                                if block_evaluated_params.contains(pname)
                                    || block_vars.contains(pname)
                                    || block_type_names.contains(pname)
                                    || block_ext_names.contains(pname)
                                    || block_intr_names.contains(pname)
                                    || block_proc_names.contains(pname)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        *span,
                                        format!("duplicate declaration for `{pname}`"),
                                    ));
                                    continue;
                                }
                                if block_alloc_names.contains(pname)
                                    || block_ptr_names.contains(pname)
                                    || block_saved_names.contains(pname)
                                    || block_target_names.contains(pname)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        *span,
                                        format!(
                                            "PARAMETER `{pname}` cannot have ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                                        ),
                                    ));
                                }
                                shadow_block_name!(pname, false, false);
                                self.local_map.remove(pname);
                                self.constants.remove(pname);
                                self.var_types.remove(pname);
                                self.non_intr_entities.insert(pname.clone());
                                if let Some(dt) = block_decl_types.get(pname) {
                                    self.var_types.insert(pname.clone(), dt.clone());
                                }
                                let raw = {
                                    let env = self.const_env();
                                    eval_const_expr(expr, &env)
                                };
                                let mut eff_ty = block_decl_types.get(pname).cloned();
                                let imp_bt = implicit_type_of(&self.implicit, pname);
                                if eff_ty.is_none()
                                    && !block_typed_names.contains(pname)
                                    && let Some(ds) = block_extra_dims.get(pname)
                                    && !ds.is_empty()
                                    && let Some(bt) = imp_bt
                                {
                                    let env = self.const_env();
                                    let array = self.ctx.resolve_dims(ds, false, &env);
                                    eff_ty = Some(FType { base: bt, array });
                                }
                                if let Some(val) = record_f77_param(
                                    pname,
                                    *span,
                                    raw,
                                    eff_ty.as_mut(),
                                    block_typed_names.contains(pname),
                                    imp_bt,
                                    &mut block_pending_f77,
                                    &self.ctx.types,
                                    &mut self.ctx.errors,
                                ) {
                                    self.local_map.remove(pname);
                                    self.constants.insert(pname.clone(), val);
                                    if let Some(ty) = eff_ty {
                                        self.var_types.insert(pname.clone(), ty);
                                    } else {
                                        self.var_types.remove(pname);
                                    }
                                } else {
                                    self.local_map.remove(pname);
                                    self.constants.remove(pname);
                                    if !block_decl_types.contains_key(pname) {
                                        self.var_types.remove(pname);
                                    }
                                }
                                block_declared_params.insert(pname.clone());
                                block_evaluated_params.insert(pname.clone());
                            }
                        }
                        DeclStmt::TypeDecl {
                            ty,
                            attrs,
                            entities,
                            span,
                        } => {
                            let is_param = attrs.iter().any(|a| matches!(a, AttrSpec::Parameter));
                            let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                            let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                            let is_save_attr = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                            let is_target_attr =
                                attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                            let is_ext_attr = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                            let is_intr_attr =
                                attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                            if attrs.iter().any(|a| {
                                matches!(
                                    a,
                                    AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
                                )
                            }) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    String::from(
                                        "INTENT, OPTIONAL, and VALUE attributes are not allowed inside BLOCK",
                                    ),
                                ));
                            }
                            let bind_c = attrs.iter().find_map(|a| match a {
                                AttrSpec::BindC(n) => Some(n.clone()),
                                _ => None,
                            });
                            if bind_c.as_ref().is_some_and(|opt| opt.is_some())
                                && entities.len() > 1
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    String::from(
                                        "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                                    ),
                                ));
                            }
                            let base_dims: Vec<DimSpec> = attrs
                                .iter()
                                .find_map(|a| match a {
                                    AttrSpec::Dimension(ds) => Some(ds.clone()),
                                    _ => None,
                                })
                                .unwrap_or_default();
                            let type_char_len = match ty {
                                TypeSpec::Character { len: Some(cl), .. } => Some(cl.clone()),
                                _ => None,
                            };
                            let base_ty = self.resolve_type_spec_or(
                                ty,
                                *span,
                                BaseType::Real(self.ctx.opts.default_real_kind),
                            );
                            for ent in entities {
                                let is_dup = block_vars.contains(&ent.name)
                                    || block_decl_types.contains_key(&ent.name)
                                    || block_type_names.contains(&ent.name)
                                    || ((is_param || !block_f77_params.contains(&ent.name))
                                        && block_evaluated_params.contains(&ent.name));
                                if is_dup {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!("duplicate declaration for `{}`", ent.name),
                                    ));
                                    continue;
                                }
                                let eff_alloc = is_alloc || block_alloc_names.contains(&ent.name);
                                let eff_ptr = is_ptr || block_ptr_names.contains(&ent.name);
                                let eff_ext = is_ext_attr || block_ext_names.contains(&ent.name);
                                let eff_intr = is_intr_attr || block_intr_names.contains(&ent.name);
                                shadow_block_name!(
                                    &ent.name,
                                    false,
                                    (eff_ext || eff_intr)
                                        && decls_have_generic_name(decls, &ent.name)
                                );
                                self.local_map.remove(&ent.name);
                                self.constants.remove(&ent.name);
                                self.var_types.remove(&ent.name);
                                let dims_slice: &[DimSpec] = if !ent.dims.is_empty() {
                                    &ent.dims
                                } else if !base_dims.is_empty() {
                                    &base_dims
                                } else if let Some(ed) = block_extra_dims.get(&ent.name) {
                                    ed.as_slice()
                                } else {
                                    &[]
                                };
                                if eff_ext || eff_intr {
                                    let mut cl_errs = Vec::new();
                                    let eb = {
                                        let env = self.const_env();
                                        if let Some(cl) = &ent.char_len {
                                            resolve_entity_char_len(
                                                base_ty,
                                                cl,
                                                &env,
                                                ent.span,
                                                &mut cl_errs,
                                            )
                                        } else {
                                            base_ty
                                        }
                                    };
                                    self.ctx.errors.extend(cl_errs);
                                    if matches!(eb, BaseType::Character(CharLen::Deferred)) {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "EXTERNAL/INTRINSIC function `{}` cannot have deferred CHARACTER length",
                                                ent.name
                                            ),
                                        ));
                                    }
                                    if bind_c.is_some() && !eff_ext {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            String::from(
                                                "BIND(C) variable attribute is only allowed in a MODULE",
                                            ),
                                        ));
                                    }
                                    if eff_ext && eff_intr {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "`{}` cannot have both EXTERNAL and INTRINSIC attributes",
                                                ent.name
                                            ),
                                        ));
                                    }
                                    if eff_alloc
                                        || eff_ptr
                                        || !dims_slice.is_empty()
                                        || is_param
                                        || block_f77_params.contains(&ent.name)
                                        || is_save_attr
                                        || block_saved_names.contains(&ent.name)
                                        || is_target_attr
                                        || block_target_names.contains(&ent.name)
                                        || ent.init.is_some()
                                    {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "EXTERNAL/INTRINSIC procedure `{}` cannot have array, ALLOCATABLE, POINTER, PARAMETER, SAVE, TARGET, or initializer attributes",
                                                ent.name
                                            ),
                                        ));
                                    }
                                    block_proc_names.insert(ent.name.clone());
                                    let ft = FType::scalar(eb);
                                    self.var_types.insert(ent.name.clone(), ft.clone());
                                    block_decl_types.insert(ent.name.clone(), ft.clone());
                                    if eff_ext {
                                        self.external_names.insert(
                                            ent.name.clone(),
                                            ExternalNameInfo::local(ent.name.clone()),
                                        );
                                        if bind_c.is_some() {
                                            let norm_bind_c = validate_bind_c_name(
                                                &bind_c,
                                                ent.span,
                                                &mut self.ctx.errors,
                                            );
                                            if let Some(sig) = bind_procedure_decl_sig(
                                                &ent.name,
                                                false,
                                                false,
                                                &norm_bind_c,
                                                None,
                                                Some(&ft),
                                            ) {
                                                self.visible_procs.insert(ent.name.clone(), sig);
                                            }
                                        }
                                    }
                                    if eff_intr {
                                        self.intrinsic_names
                                            .insert(ent.name.clone(), ent.name.clone());
                                    }
                                    continue;
                                }
                                if bind_c.is_some() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        String::from(
                                            "BIND(C) variable attribute is only allowed in a MODULE",
                                        ),
                                    ));
                                }
                                let own_dims = if !ent.dims.is_empty() {
                                    ent.dims.as_slice()
                                } else {
                                    base_dims.as_slice()
                                };
                                check_self_spec_refs(
                                    &ent.name,
                                    Some(ty),
                                    ent.char_len.as_ref(),
                                    own_dims,
                                    ent.span,
                                    &mut self.ctx.errors,
                                );
                                let (eb, array, cl_errs) = {
                                    let env = self.const_env();
                                    let mut cl_errs = Vec::new();
                                    let mut eb = base_ty;
                                    if let Some(cl) = &ent.char_len {
                                        eb = resolve_entity_char_len(
                                            base_ty,
                                            cl,
                                            &env,
                                            ent.span,
                                            &mut cl_errs,
                                        );
                                    }
                                    let array = self.ctx.resolve_dims(
                                        dims_slice,
                                        eff_alloc || eff_ptr,
                                        &env,
                                    );
                                    (eb, array, cl_errs)
                                };
                                self.ctx.errors.extend(cl_errs);
                                let mut ftype = FType { base: eb, array };
                                if is_param || block_f77_params.contains(&ent.name) {
                                    if is_save_attr
                                        || block_saved_names.contains(&ent.name)
                                        || is_target_attr
                                        || block_target_names.contains(&ent.name)
                                    {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "PARAMETER `{}` cannot have SAVE or TARGET attributes",
                                                ent.name
                                            ),
                                        ));
                                    }
                                    validate_decl_storage_type(
                                        &ent.name,
                                        &ftype,
                                        dims_slice,
                                        eff_alloc,
                                        eff_ptr,
                                        false,
                                        DeclRole::Parameter,
                                        ent.span,
                                        &mut self.ctx.errors,
                                    );
                                } else {
                                    if eff_ptr
                                        && (is_target_attr
                                            || block_target_names.contains(&ent.name))
                                    {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "`{}` cannot have both POINTER and TARGET attributes",
                                                ent.name
                                            ),
                                        ));
                                    }
                                    block_var_meta.push((
                                        ent.name.clone(),
                                        dims_slice.to_vec(),
                                        ent.init.is_some(),
                                        ent.span,
                                    ));
                                }
                                block_decl_types.insert(ent.name.clone(), ftype.clone());
                                self.var_types.insert(ent.name.clone(), ftype.clone());
                                if is_param || block_f77_params.contains(&ent.name) {
                                    self.non_intr_entities.insert(ent.name.clone());
                                } else if is_alloc
                                    || is_ptr
                                    || block_seen_ptr_alloc.contains(&ent.name)
                                {
                                    block_seen_ptr_alloc.insert(ent.name.clone());
                                    self.const_ptr_alloc_vars.insert(ent.name.clone());
                                }
                                if is_param {
                                    block_declared_params.insert(ent.name.clone());
                                    block_evaluated_params.insert(ent.name.clone());
                                    let raw = {
                                        let env = self.const_env();
                                        match &ent.init {
                                            Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                                            Some(EntityInit::DataVals(dv)) => {
                                                eval_data_vals_const(dv, &env)
                                            }
                                            _ => None,
                                        }
                                    };
                                    self.local_map.remove(&ent.name);
                                    let valid_init = ent.init.as_ref().is_none_or(|init| {
                                        check_entity_init_valid(
                                            &ent.name,
                                            ent.span,
                                            init,
                                            eff_alloc,
                                            eff_ptr,
                                            &mut self.ctx.errors,
                                        )
                                    });
                                    if valid_init
                                        && let Some(coerced) = finalize_parameter_const(
                                            &ent.name,
                                            ent.span,
                                            raw,
                                            Some(&mut ftype),
                                            None,
                                            &self.ctx.types,
                                            &mut self.ctx.errors,
                                        )
                                    {
                                        self.constants.insert(ent.name.clone(), coerced);
                                    }
                                    self.var_types.insert(ent.name.clone(), ftype);
                                } else if block_f77_params.contains(&ent.name) {
                                    if ent.init.is_some() {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "PARAMETER `{}` cannot also have an entity initializer",
                                                ent.name
                                            ),
                                        ));
                                    }
                                    self.local_map.remove(&ent.name);
                                    if let Some(coerced) = finalize_pending_f77_param(
                                        &ent.name,
                                        &mut ftype,
                                        &mut block_pending_f77,
                                        &self.ctx.types,
                                        &mut self.ctx.errors,
                                    ) {
                                        self.constants.insert(ent.name.clone(), coerced);
                                    } else {
                                        self.constants.remove(&ent.name);
                                    }
                                    self.var_types.insert(ent.name.clone(), ftype);
                                } else {
                                    block_vars.insert(ent.name.clone());
                                    self.non_intr_entities.insert(ent.name.clone());
                                    let mut init_errs = Vec::new();
                                    let valid_init = ent.init.as_ref().filter(|init| {
                                        check_entity_init_valid(
                                            &ent.name,
                                            ent.span,
                                            init,
                                            eff_alloc,
                                            eff_ptr,
                                            &mut init_errs,
                                        )
                                    });
                                    let raw_const_init = {
                                        let env = self.const_env();
                                        match valid_init {
                                            Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                                            Some(EntityInit::Pointer(e)) => {
                                                is_null_ast_expr(e, &env).then_some(ConstVal::Null)
                                            }
                                            Some(EntityInit::DataVals(dv)) => {
                                                coerce_data_vals_init(dv, &ftype, &env)
                                            }
                                            None => None,
                                        }
                                    };
                                    let const_init = match (valid_init, raw_const_init) {
                                        (Some(EntityInit::Value(e)), Some(cv)) => {
                                            let c = coerce_compact_entity_init(
                                                cv,
                                                &ftype,
                                                &self.ctx.types,
                                            );
                                            if c.is_none() {
                                                init_errs.push(FortranError::new(
                                                    Phase::Sema,
                                                    e.span,
                                                    format!(
                                                        "incompatible initializer for `{}`",
                                                        ent.name
                                                    ),
                                                ));
                                            }
                                            c
                                        }
                                        (Some(EntityInit::DataVals(_)), None) => {
                                            init_errs.push(FortranError::new(
                                                Phase::Sema,
                                                ent.span,
                                                format!(
                                                    "invalid or non-constant DATA initializer for `{}`",
                                                    ent.name
                                                ),
                                            ));
                                            None
                                        }
                                        (_, other) => other,
                                    };
                                    self.ctx.errors.extend(init_errs);
                                    block_local_inits.insert(ent.name.clone(), const_init.clone());
                                    let has_static_save = is_save_attr
                                        || const_init.is_some()
                                        || matches!(valid_init, Some(EntityInit::Pointer(_)));
                                    if has_static_save {
                                        block_save_attr_vars.insert(ent.name.clone());
                                    }
                                    // Block-local variable shadows any outer PARAMETER of the same name.
                                    self.constants.remove(&ent.name);
                                    // Only promote to static global if explicit SAVE or constant initializer
                                    // (F2008: explicit initialization in BLOCK implies SAVE; non-constant init
                                    // stays stack-allocated so runtime expression runs on entry).
                                    let use_static = (has_static_save
                                        || block_save_all
                                        || block_saved_names.contains(&ent.name))
                                        && ftype.array.as_ref().is_none_or(|a| {
                                            a.const_len().is_some() || a.uses_descriptor()
                                        })
                                        && !matches!(
                                            eb,
                                            BaseType::Character(
                                                CharLen::Dynamic | CharLen::Assumed
                                            )
                                        );
                                    if use_static {
                                        let gname = format!("__blk{block_id}_{}", ent.name);
                                        let gid = self.create_static_local_global(
                                            &gname, &ftype, eff_alloc, eff_ptr,
                                        );
                                        let has_const = const_init.is_some();
                                        self.ctx.globals[gid.0 as usize].init_bytes =
                                            init_bytes_or_default(
                                                const_init.as_ref(),
                                                &ftype,
                                                eff_alloc || eff_ptr,
                                                &self.ctx.types,
                                            );
                                        let lid = self.alloc_local(
                                            gname,
                                            ftype.clone(),
                                            LocalStorage::Global(gid),
                                            eff_alloc,
                                            eff_ptr,
                                        );
                                        self.locals[lid.0 as usize].is_block_scoped = true;
                                        self.local_map.insert(ent.name.clone(), lid);
                                        self.var_types.insert(ent.name.clone(), ftype.clone());
                                        // Defer non-constant / pointer initializers until all BLOCK
                                        // declarations are registered so forward targets resolve locally.
                                        if !has_const && let Some(init) = valid_init {
                                            block_pending_inits.push((
                                                lid,
                                                ent.name.clone(),
                                                ftype.clone(),
                                                init.clone(),
                                                true,
                                                ent.span,
                                            ));
                                        }
                                    } else {
                                        let has_explicit_init = matches!(
                                            valid_init,
                                            Some(EntityInit::Value(_) | EntityInit::Pointer(_))
                                        ) || const_init.is_some();
                                        let eff_cl = ent
                                            .char_len
                                            .as_ref()
                                            .or(type_char_len.as_ref())
                                            .cloned();
                                        let lid = register_block_stack_local!(
                                            &ent.name,
                                            ftype,
                                            eff_alloc,
                                            eff_ptr,
                                            dims_slice.to_vec(),
                                            eff_cl,
                                            eb,
                                            !has_explicit_init,
                                            ent.span
                                        );
                                        self.local_map.insert(ent.name.clone(), lid);
                                        self.var_types.insert(ent.name.clone(), ftype.clone());
                                        if let Some(
                                            init @ (EntityInit::Value(_) | EntityInit::Pointer(_)),
                                        ) = valid_init
                                        {
                                            block_pending_inits.push((
                                                lid,
                                                ent.name.clone(),
                                                ftype.clone(),
                                                init.clone(),
                                                false,
                                                ent.span,
                                            ));
                                        } else if let Some(cv) = const_init {
                                            let coerced =
                                                coerce_datavals_const(cv, &ftype, &self.ctx.types);
                                            let rhs_ty = coerced.ftype();
                                            block_init_stmts.push((
                                                Some(lid),
                                                HirStmt {
                                                    label: None,
                                                    kind: HirStmtKind::Assign {
                                                        lhs: HirExpr::new(
                                                            ftype.clone(),
                                                            HirExprKind::Local(lid),
                                                            ent.span,
                                                        ),
                                                        rhs: HirExpr::new(
                                                            rhs_ty,
                                                            HirExprKind::Const(coerced),
                                                            ent.span,
                                                        ),
                                                    },
                                                    span: ent.span,
                                                },
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        DeclStmt::External { names, span: espan } => {
                            for n in names {
                                if block_intr_names.contains(n) {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        *espan,
                                        format!(
                                            "`{n}` cannot have both EXTERNAL and INTRINSIC attributes"
                                        ),
                                    ));
                                    block_proc_names.insert(n.clone());
                                    continue;
                                }
                                if block_alloc_names.contains(n)
                                    || block_ptr_names.contains(n)
                                    || block_extra_dims.contains_key(n)
                                    || block_saved_names.contains(n)
                                    || block_target_names.contains(n)
                                    || block_vars.contains(n)
                                    || block_evaluated_params.contains(n)
                                    || block_f77_params.contains(n)
                                    || block_type_names.contains(n)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        *espan,
                                        format!(
                                            "EXTERNAL procedure `{n}` cannot be an array, ALLOCATABLE, POINTER, PARAMETER, or variable"
                                        ),
                                    ));
                                    block_proc_names.insert(n.clone());
                                    continue;
                                }
                                if !block_proc_names.contains(n) {
                                    shadow_block_name!(n, false, decls_have_generic_name(decls, n));
                                    self.var_types.remove(n);
                                }
                                self.local_map.remove(n);
                                self.constants.remove(n);
                                block_proc_names.insert(n.clone());
                                self.external_names
                                    .insert(n.clone(), ExternalNameInfo::local(n.clone()));
                            }
                        }
                        DeclStmt::Intrinsic { names, span: ispan } => {
                            for n in names {
                                if block_ext_names.contains(n) {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        *ispan,
                                        format!(
                                            "`{n}` cannot have both EXTERNAL and INTRINSIC attributes"
                                        ),
                                    ));
                                    block_proc_names.insert(n.clone());
                                    continue;
                                }
                                if block_alloc_names.contains(n)
                                    || block_ptr_names.contains(n)
                                    || block_extra_dims.contains_key(n)
                                    || block_saved_names.contains(n)
                                    || block_target_names.contains(n)
                                    || block_vars.contains(n)
                                    || block_evaluated_params.contains(n)
                                    || block_f77_params.contains(n)
                                    || block_type_names.contains(n)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        *ispan,
                                        format!(
                                            "INTRINSIC procedure `{n}` conflicts with local entity in BLOCK"
                                        ),
                                    ));
                                    block_proc_names.insert(n.clone());
                                    continue;
                                }
                                if !block_proc_names.contains(n) {
                                    shadow_block_name!(n, false, decls_have_generic_name(decls, n));
                                    self.var_types.remove(n);
                                }
                                self.local_map.remove(n);
                                self.constants.remove(n);
                                block_proc_names.insert(n.clone());
                                self.intrinsic_names.insert(n.clone(), n.clone());
                            }
                        }
                        DeclStmt::Procedure {
                            attrs, entities, ..
                        } => {
                            let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                            for ent in entities {
                                if is_ptr || block_seen_ptr_alloc.contains(&ent.name) {
                                    block_seen_ptr_alloc.insert(ent.name.clone());
                                    self.const_ptr_alloc_vars.insert(ent.name.clone());
                                }
                            }
                        }
                        _ => {}
                    }
                }
                check_derived_group_layout(self.ctx, &block_type_spans);

                // Pass A: register explicit/abstract/generic `INTERFACE` bodies into `visible_procs`.
                let block_iface_hints = collect_scope_proc_hints(
                    &self.visible_procs,
                    decls,
                    &block_ptr_names,
                    &BTreeSet::new(),
                    true,
                    &BTreeSet::new(),
                );
                let mut block_iface_body_sigs: Vec<Vec<ModuleProcSig>> = Vec::new();
                for d in decls {
                    let mut body_sigs = Vec::new();
                    if let DeclStmt::Interface(ib) = d {
                        for sub in &ib.bodies {
                            if sub.is_module_proc {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    sub.span,
                                    format!(
                                        "MODULE prefix on INTERFACE body `{}` is only allowed in a non-ABSTRACT MODULE/SUBMODULE interface",
                                        sub.name
                                    ),
                                ));
                                continue;
                            }
                            if !block_seen_iface_bodies.insert(sub.name.clone())
                                || block_vars.contains(&sub.name)
                                || block_evaluated_params.contains(&sub.name)
                                || block_f77_params.contains(&sub.name)
                                || block_type_names.contains(&sub.name)
                                || block_ext_names.contains(&sub.name)
                                || block_intr_names.contains(&sub.name)
                                || block_attr_shadowed.contains(&sub.name)
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    sub.span,
                                    format!(
                                        "INTERFACE body `{}` conflicts with local entity in BLOCK",
                                        sub.name
                                    ),
                                ));
                                continue;
                            }
                            let norm_bind_c =
                                validate_bind_c_name(&sub.bind_c, sub.span, &mut self.ctx.errors);
                            let link = external_link_name(&sub.name, &norm_bind_c);
                            let mut sig = compute_subprogram_sig_with_host(
                                self.ctx,
                                sub,
                                self.enclosing_module.as_deref(),
                                Some((
                                    &self.constants,
                                    &self.derived_map,
                                    &self.var_types,
                                    &self.const_ptr_alloc_vars,
                                )),
                                None,
                                Some(&block_iface_hints),
                                None,
                                None,
                                false,
                                true,
                                &link,
                            );
                            sig.is_abstract = ib.is_abstract;
                            shadow_block_name!(
                                &sub.name,
                                false,
                                !ib.is_abstract && decls_have_generic_name(decls, &sub.name)
                            );
                            self.local_map.remove(&sub.name);
                            self.constants.remove(&sub.name);
                            self.var_types.remove(&sub.name);
                            block_proc_names.insert(sub.name.clone());
                            self.visible_procs.insert(sub.name.clone(), sig.clone());
                            body_sigs.push(sig);
                        }
                    }
                    block_iface_body_sigs.push(body_sigs);
                }

                // Shadow host-associated ABSTRACT INTERFACEs before Pass B when a BLOCK non-abstract
                // generic INTERFACE declares the same name; keep BLOCK-local ones so Pass C diagnoses conflicts.
                for d in decls {
                    if let DeclStmt::Interface(ib) = d
                        && !ib.is_abstract
                        && let Some(GenericSpec::Name(gname)) = &ib.spec
                        && self.visible_procs.get(gname).is_some_and(|p| p.is_abstract)
                        && !block_seen_iface_bodies.contains(gname)
                    {
                        save_block_shadow!(gname);
                        self.visible_procs.remove(gname);
                    }
                }

                // Pass B: process `PROCEDURE(...)` declarations (now seeing all BLOCK `INTERFACE` bodies).
                for d in decls {
                    if let DeclStmt::Procedure {
                        interface,
                        ret_type,
                        attrs,
                        entities,
                        span: pspan,
                    } = d
                    {
                        let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                        let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                        let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                        let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                        let has_attr_dim =
                            attrs.iter().any(|a| matches!(a, AttrSpec::Dimension(_)));
                        if attrs.iter().any(|a| {
                            matches!(
                                a,
                                AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
                            )
                        }) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *pspan,
                                String::from(
                                    "INTENT, OPTIONAL, and VALUE attributes are not allowed inside BLOCK",
                                ),
                            ));
                        }
                        let bind_c = attrs.iter().find_map(|a| match a {
                            AttrSpec::BindC(n) => Some(n.clone()),
                            _ => None,
                        });
                        if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *pspan,
                                String::from(
                                    "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                                ),
                            ));
                        }
                        let (iface_sig, explicit_ret) = resolve_procedure_decl_sig(
                            self.ctx,
                            interface.as_deref(),
                            ret_type.as_ref(),
                            &self.visible_procs,
                            &self.constants,
                            &self.var_types,
                            &self.derived_map,
                            &self.implicit,
                            proc_scope!(self),
                            false,
                            *pspan,
                        );
                        for ent in entities {
                            let eff_ptr = is_ptr || block_ptr_names.contains(&ent.name);
                            let eff_alloc = is_alloc || block_alloc_names.contains(&ent.name);
                            let has_dims = has_attr_dim
                                || !ent.dims.is_empty()
                                || block_extra_dims.contains_key(&ent.name);
                            if eff_alloc || has_dims {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "PROCEDURE `{}` cannot be an array or ALLOCATABLE",
                                        ent.name
                                    ),
                                ));
                            }
                            let norm_bind_c =
                                validate_bind_c_name(&bind_c, ent.span, &mut self.ctx.errors);
                            if eff_ptr {
                                if is_target || block_target_names.contains(&ent.name) {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "`{}` cannot have both POINTER and TARGET attributes",
                                            ent.name
                                        ),
                                    ));
                                }
                                if block_ext_names.contains(&ent.name)
                                    || block_intr_names.contains(&ent.name)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "EXTERNAL/INTRINSIC procedure `{}` cannot have POINTER attribute",
                                            ent.name
                                        ),
                                    ));
                                    continue;
                                }
                                if bind_c.is_some() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "BIND(C) on local PROCEDURE pointer `{}` is only allowed in a MODULE",
                                            ent.name
                                        ),
                                    ));
                                }
                                if block_vars.contains(&ent.name)
                                    || block_decl_types.contains_key(&ent.name)
                                    || block_type_names.contains(&ent.name)
                                    || block_evaluated_params.contains(&ent.name)
                                    || block_f77_params.contains(&ent.name)
                                    || block_non_ptr_procs.contains(&ent.name)
                                    || block_seen_iface_bodies.contains(&ent.name)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!("duplicate declaration for `{}`", ent.name),
                                    ));
                                    continue;
                                }
                                shadow_block_name!(&ent.name, false, false);
                                self.constants.remove(&ent.name);
                                block_vars.insert(ent.name.clone());
                                self.non_intr_entities.insert(ent.name.clone());
                                let ftype = FType::scalar(BaseType::Procedure);
                                let is_static = block_save_all
                                    || is_save
                                    || block_saved_names.contains(&ent.name)
                                    || ent.init.is_some();
                                let lid = if is_static {
                                    let gname = format!("__blk{block_id}_{}", ent.name);
                                    let gid = self
                                        .create_static_local_global(&gname, &ftype, false, true);
                                    self.ctx.globals[gid.0 as usize].init_bytes =
                                        Some(alloc::vec![0u8; 8]);
                                    let lid = self.alloc_local(
                                        gname,
                                        ftype.clone(),
                                        LocalStorage::Global(gid),
                                        false,
                                        true,
                                    );
                                    self.locals[lid.0 as usize].is_block_scoped = true;
                                    lid
                                } else {
                                    register_block_stack_local!(
                                        &ent.name,
                                        ftype,
                                        false,
                                        true,
                                        Vec::new(),
                                        None,
                                        BaseType::Procedure,
                                        false,
                                        ent.span
                                    )
                                };
                                self.local_map.insert(ent.name.clone(), lid);
                                self.var_types.insert(ent.name.clone(), ftype.clone());
                                block_decl_types.insert(ent.name.clone(), ftype.clone());
                                self.const_ptr_alloc_vars.insert(ent.name.clone());
                                if let Some(init) = &ent.init {
                                    if !matches!(init, EntityInit::Pointer(_)) {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "PROCEDURE `{}` initializer requires POINTER attribute and `=>` syntax",
                                                ent.name
                                            ),
                                        ));
                                    } else {
                                        block_pending_inits.push((
                                            lid,
                                            ent.name.clone(),
                                            ftype,
                                            init.clone(),
                                            is_static,
                                            ent.span,
                                        ));
                                    }
                                }
                            } else {
                                if ent.init.is_some() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "PROCEDURE `{}` initializer requires POINTER attribute and `=>` syntax",
                                            ent.name
                                        ),
                                    ));
                                }
                                if is_save
                                    || block_saved_names.contains(&ent.name)
                                    || is_target
                                    || block_target_names.contains(&ent.name)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "non-POINTER PROCEDURE `{}` cannot have SAVE or TARGET attributes",
                                            ent.name
                                        ),
                                    ));
                                }
                                if block_ext_names.contains(&ent.name)
                                    || block_intr_names.contains(&ent.name)
                                    || block_vars.contains(&ent.name)
                                    || block_decl_types.contains_key(&ent.name)
                                    || block_evaluated_params.contains(&ent.name)
                                    || block_f77_params.contains(&ent.name)
                                    || block_type_names.contains(&ent.name)
                                    || block_seen_iface_bodies.contains(&ent.name)
                                    || !block_non_ptr_procs.insert(ent.name.clone())
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "duplicate or conflicting PROCEDURE declaration for `{}`",
                                            ent.name
                                        ),
                                    ));
                                    continue;
                                }
                                shadow_block_name!(
                                    &ent.name,
                                    false,
                                    decls_have_generic_name(decls, &ent.name)
                                );
                                self.local_map.remove(&ent.name);
                                self.constants.remove(&ent.name);
                                self.var_types.remove(&ent.name);
                                block_proc_names.insert(ent.name.clone());
                                self.external_names.insert(
                                    ent.name.clone(),
                                    ExternalNameInfo::local(ent.name.clone()),
                                );
                            }
                            if eff_ptr && iface_sig.as_ref().is_some_and(|s| s.is_elemental) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "procedure pointer `{}` cannot have an ELEMENTAL interface",
                                        ent.name
                                    ),
                                ));
                            }
                            if let Some(sig) = bind_procedure_decl_sig(
                                &ent.name,
                                eff_ptr,
                                eff_ptr,
                                &norm_bind_c,
                                iface_sig.as_ref(),
                                explicit_ret.as_ref(),
                            ) {
                                self.visible_procs.insert(ent.name.clone(), sig);
                            }
                        }
                    }
                }

                // Pass C: resolve generic/operator/assignment `INTERFACE` blocks in BLOCK.
                for (d, body_sigs) in decls.iter().zip(block_iface_body_sigs) {
                    if let DeclStmt::Interface(ib) = d {
                        let mut m_errs = Vec::new();
                        let members = collect_interface_members(
                            ib,
                            body_sigs,
                            &self.visible_procs,
                            |mp| {
                                block_ptr_names.contains(mp)
                                    || self.is_proc_pointer_name(mp)
                                    || self.is_dummy_proc_name(mp)
                            },
                            &mut m_errs,
                        );
                        self.ctx.errors.extend(m_errs);
                        if !ib.is_abstract
                            && let Some(spec) = &ib.spec
                        {
                            match spec {
                                GenericSpec::Name(gname) => {
                                    let collides_block_abs = self
                                        .visible_procs
                                        .get(gname)
                                        .is_some_and(|p| p.is_abstract)
                                        && block_seen_iface_bodies.contains(gname);
                                    if block_vars.contains(gname)
                                        || collides_block_abs
                                        || block_evaluated_params.contains(gname)
                                        || block_f77_params.contains(gname)
                                        || block_attr_shadowed.contains(gname)
                                    {
                                        self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ib.span,
                                            format!(
                                                "generic INTERFACE `{gname}` conflicts with local entity or ABSTRACT INTERFACE in BLOCK"
                                            ),
                                        ));
                                        continue;
                                    }
                                    save_block_shadow!(gname);
                                    self.local_map.remove(gname);
                                    self.constants.remove(gname);
                                    self.mod_vars.remove(gname);
                                    self.var_types.remove(gname);
                                    self.stmt_funcs.remove(gname);
                                    self.shadowed_host_names.insert(gname.clone());
                                    block_generic_names.insert(gname.clone());
                                    let entry = self.generics.entry(gname.clone()).or_default();
                                    entry.splice(0..0, members);
                                }
                                GenericSpec::Operator(op) => {
                                    let valid = filter_operator_members(
                                        op,
                                        members,
                                        ib.span,
                                        &mut self.ctx.errors,
                                    );
                                    if !valid.is_empty() {
                                        if saved_operators.is_none() {
                                            saved_operators = Some(self.operators.clone());
                                        }
                                        let entry = self.operators.entry(op.clone()).or_default();
                                        entry.splice(0..0, valid);
                                    }
                                }
                                GenericSpec::Assignment => {
                                    let valid = filter_assignment_members(
                                        members,
                                        ib.span,
                                        &mut self.ctx.errors,
                                    );
                                    if !valid.is_empty() {
                                        if saved_assignments.is_none() {
                                            saved_assignments = Some(self.assignments.clone());
                                        }
                                        self.assignments.splice(0..0, valid);
                                    }
                                }
                            }
                        }
                    }
                }
                for (vname, raw_ds, has_init, vspan) in block_var_meta {
                    if let Some(&lid) = self.local_map.get(&vname) {
                        let loc_ty = self.locals[lid.0 as usize].ty.clone();
                        let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
                        let loc_ptr = self.locals[lid.0 as usize].is_pointer;
                        validate_decl_storage_type(
                            &vname,
                            &loc_ty,
                            &raw_ds,
                            loc_alloc,
                            loc_ptr,
                            false,
                            DeclRole::LocalVar,
                            vspan,
                            &mut self.ctx.errors,
                        );
                        if has_init
                            && !loc_alloc
                            && !loc_ptr
                            && (matches!(loc_ty.base, BaseType::Character(CharLen::Dynamic))
                                || loc_ty
                                    .array
                                    .as_ref()
                                    .is_some_and(|a| a.const_len().is_none()))
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                vspan,
                                format!(
                                    "automatic object `{vname}` cannot have an explicit initializer"
                                ),
                            ));
                        } else if let Some(Some(ConstVal::Array { elems, .. })) =
                            block_local_inits.get(&vname)
                            && let Some(expected_len) =
                                loc_ty.array.as_ref().and_then(ArrayType::const_len)
                            && elems.len() != expected_len
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                vspan,
                                format!(
                                    "initializer element count ({}) does not match array `{vname}` size ({expected_len})",
                                    elems.len()
                                ),
                            ));
                        }
                    }
                }

                // Materialize attribute-only BLOCK declarations (`DIMENSION`, `ALLOCATABLE`,
                // `POINTER`, `TARGET`, `SAVE`) with no `TypeDecl`.
                let mut attr_only_names: BTreeSet<String> = BTreeSet::new();
                for n in block_extra_dims
                    .keys()
                    .chain(block_alloc_names.iter())
                    .chain(block_ptr_names.iter())
                    .chain(block_target_names.iter())
                    .chain(block_saved_names.iter())
                {
                    if !block_decl_types.contains_key(n)
                        && !block_f77_params.contains(n)
                        && !block_proc_names.contains(n)
                        && !block_type_names.contains(n)
                    {
                        attr_only_names.insert(n.clone());
                    }
                }
                for name in attr_only_names {
                    shadow_block_name!(&name, false, false);
                    self.constants.remove(&name);
                    self.non_intr_entities.insert(name.clone());
                    let eff_alloc = block_alloc_names.contains(&name);
                    let eff_ptr = block_ptr_names.contains(&name);
                    if eff_alloc || eff_ptr {
                        self.const_ptr_alloc_vars.insert(name.clone());
                    }
                    if eff_ptr && block_target_names.contains(&name) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` cannot have both POINTER and TARGET attributes"),
                        ));
                    }
                    let eb = match implicit_type_of(&self.implicit, &name) {
                        Some(bt) => bt,
                        None => {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                format!("undeclared variable `{name}` (IMPLICIT NONE)"),
                            ));
                            BaseType::Real(self.ctx.opts.default_real_kind)
                        }
                    };
                    let dims_vec = block_extra_dims.get(&name).cloned().unwrap_or_default();
                    let env = self.const_env();
                    let array = self.ctx.resolve_dims(&dims_vec, eff_alloc || eff_ptr, &env);
                    let ftype = FType { base: eb, array };
                    validate_decl_storage_type(
                        &name,
                        &ftype,
                        &dims_vec,
                        eff_alloc,
                        eff_ptr,
                        false,
                        DeclRole::LocalVar,
                        span,
                        &mut self.ctx.errors,
                    );
                    block_decl_types.insert(name.clone(), ftype.clone());
                    let is_save = block_save_all || block_saved_names.contains(&name);
                    let use_static = is_save
                        && ftype
                            .array
                            .as_ref()
                            .is_none_or(|a| a.const_len().is_some() || a.uses_descriptor())
                        && !matches!(eb, BaseType::Character(CharLen::Dynamic | CharLen::Assumed));
                    let lid = if use_static {
                        let gname = format!("__blk{block_id}_{name}");
                        let gid =
                            self.create_static_local_global(&gname, &ftype, eff_alloc, eff_ptr);
                        if !eff_alloc && !eff_ptr {
                            self.ctx.globals[gid.0 as usize].init_bytes =
                                default_init_bytes_for_type(&ftype, &self.ctx.types);
                        }
                        let lid = self.alloc_local(
                            gname,
                            ftype.clone(),
                            LocalStorage::Global(gid),
                            eff_alloc,
                            eff_ptr,
                        );
                        self.locals[lid.0 as usize].is_block_scoped = true;
                        lid
                    } else {
                        register_block_stack_local!(
                            &name, ftype, eff_alloc, eff_ptr, dims_vec, None, eb, true, span
                        )
                    };
                    self.local_map.insert(name.clone(), lid);
                    self.var_types.insert(name, ftype);
                }

                for (lid, vname, ftype, init, is_static, ispan) in block_pending_inits {
                    let init_stmt_opt = match &init {
                        EntityInit::Pointer(e) => {
                            let rhs = self.lower_pointer_rhs(ftype.base, e);
                            if is_null_intrinsic(&rhs) && !is_moldless_null_intrinsic(&rhs) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    String::from(
                                        "NULL() in pointer initializer cannot have MOLD argument",
                                    ),
                                ));
                            }
                            let lhs = HirExpr::new(ftype, HirExprKind::Local(lid), ispan);
                            self.check_pointer_assign_compat(
                                &lhs,
                                &rhs,
                                expr_has_paren_in_designator(e),
                                ispan,
                            );
                            Some(HirStmt {
                                label: None,
                                kind: HirStmtKind::PointerAssign { lhs, rhs },
                                span: ispan,
                            })
                        }
                        EntityInit::Value(e) => {
                            let he = self.lower_expr(e);
                            self.reject_assumed_size(&he, "variable initializer");
                            if is_null_intrinsic(&he)
                                || !const_base_assignable(he.ty.base, ftype.base, &self.ctx.types)
                                || (he.ty.is_array() && he.ty.rank() != ftype.rank())
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    format!("incompatible initializer for `{vname}`"),
                                ));
                            }
                            let rhs = if (ftype.base.is_numeric() && he.ty.base.is_numeric())
                                || (ftype.base.is_logical() && he.ty.base.is_logical())
                            {
                                Self::coerce_expr_base(he, ftype.base)
                            } else {
                                he
                            };
                            Some(HirStmt {
                                label: None,
                                kind: HirStmtKind::Assign {
                                    lhs: HirExpr::new(ftype, HirExprKind::Local(lid), ispan),
                                    rhs,
                                },
                                span: ispan,
                            })
                        }
                        _ => None,
                    };
                    if let Some(init_stmt) = init_stmt_opt {
                        let stmt = if is_static {
                            let tag = format!("__blk{block_id}_{vname}");
                            self.emit_once_guarded_init(&tag, init_stmt, ispan)
                        } else {
                            init_stmt
                        };
                        block_init_stmts.push((None, stmt));
                    }
                }

                for (lid, dims_vec, eff_cl, eb) in block_pending_specs {
                    if !dims_vec.is_empty() {
                        let hdims = self.lower_dim_specs(&dims_vec);
                        self.locals[lid.0 as usize].dim_exprs = hdims;
                    }
                    if matches!(eb, BaseType::Character(CharLen::Dynamic))
                        && let Some(CharLenSpec::Expr(le)) = eff_cl
                    {
                        self.locals[lid.0 as usize].char_len_expr =
                            Some(self.lower_scalar_int_index(&le, "CHARACTER length"));
                    }
                }
                self.const_extra_non_intr.clear();
                self.const_extra_intr.clear();
                self.const_non_var_names
                    .retain(|n| saved_const_non_var_names.contains(n));

                let mut block_data_groups: Vec<(&DataGroup, bool)> = Vec::new();
                for d in decls {
                    if let DeclStmt::Data { groups, .. } = d {
                        for g in groups {
                            block_data_groups.push((g, false));
                        }
                    }
                }
                let mut block_body_data: Vec<&DataGroup> = Vec::new();
                collect_body_data(body, &mut block_body_data);
                for g in block_body_data {
                    block_data_groups.push((g, true));
                }
                let mut block_data_names = BTreeSet::new();
                for (grp, _) in &block_data_groups {
                    collect_data_target_names(&grp.targets, &mut block_data_names);
                }
                for dname in block_data_names {
                    if !block_decl_types.contains_key(&dname)
                        && !block_f77_params.contains(&dname)
                        && !block_type_names.contains(&dname)
                        && !block_proc_names.contains(&dname)
                        && !block_generic_names.contains(&dname)
                    {
                        shadow_block_name!(&dname, false, false);
                        self.local_map.remove(&dname);
                        self.var_types.remove(&dname);
                        self.constants.remove(&dname);
                        self.non_intr_entities.insert(dname);
                    }
                }
                for (grp, from_body) in block_data_groups {
                    let mut dv_errs = Vec::new();
                    let expanded = {
                        let env = self.const_env();
                        expand_data_vals(&grp.values, &env, &mut dv_errs)
                    };
                    self.ctx.errors.extend(dv_errs);
                    let mut vi = 0usize;
                    for tgt in &grp.targets {
                        self.apply_data_target(
                            tgt,
                            &expanded,
                            &mut vi,
                            &block_decl_types,
                            &block_alloc_names,
                            &block_ptr_names,
                            &block_type_names,
                            from_body,
                            true,
                        );
                    }
                }
                scoped_allocatables.retain(|lid| {
                    matches!(self.locals[lid.0 as usize].storage, LocalStorage::Stack)
                });

                self.loop_stack.push(ActiveLoop {
                    id: block_id,
                    construct_name: construct_name.clone(),
                    is_block: true,
                });
                let mut hbody: Vec<HirStmt> = block_init_stmts
                    .into_iter()
                    .filter_map(|(def_lid, stmt)| {
                        def_lid
                            .is_none_or(|lid| {
                                matches!(self.locals[lid.0 as usize].storage, LocalStorage::Stack)
                            })
                            .then_some(stmt)
                    })
                    .collect();
                hbody.extend(self.lower_stmts(body));
                self.loop_stack.pop();

                self.restore_shadowed_names(shadowed);
                for (name, prev) in shadowed_extra {
                    match prev.derived_id {
                        Some(did) => {
                            self.derived_map.insert(name.clone(), did);
                        }
                        None => {
                            self.derived_map.remove(&name);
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
                    match prev.visible_proc {
                        Some(vp) => {
                            self.visible_procs.insert(name.clone(), vp);
                        }
                        None => {
                            self.visible_procs.remove(&name);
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
                    match prev.dim_specs {
                        Some(ds) => {
                            self.dim_specs_map.insert(name.clone(), ds);
                        }
                        None => {
                            self.dim_specs_map.remove(&name);
                        }
                    }
                    if let Some(target) = prev.prev_external {
                        self.external_names.insert(name.clone(), target);
                    } else {
                        self.external_names.remove(&name);
                    }
                    if let Some(target) = prev.prev_intrinsic {
                        self.intrinsic_names.insert(name.clone(), target);
                    } else {
                        self.intrinsic_names.remove(&name);
                    }
                    if prev.was_non_intr_entity {
                        self.non_intr_entities.insert(name.clone());
                    } else {
                        self.non_intr_entities.remove(&name);
                    }
                    if !prev.was_shadowed_host {
                        self.shadowed_host_names.remove(&name);
                    }
                }
                if let Some(ops) = saved_operators {
                    self.operators = ops;
                }
                if let Some(asgs) = saved_assignments {
                    self.assignments = asgs;
                }
                self.const_extra_non_intr = saved_const_extra_non_intr;
                self.const_extra_intr = saved_const_extra_intr;
                self.const_non_var_names = saved_const_non_var_names;
                self.const_ptr_alloc_vars = saved_const_ptr_alloc_vars;

                HirStmtKind::Block {
                    loop_id: block_id,
                    end_label: *end_label,
                    scoped_allocs,
                    scoped_allocatables,
                    body: hbody,
                }
            }
            StmtKind::Associate {
                construct_name,
                bindings,
                body,
                end_label,
            } => {
                let block_id = self.next_loop_id;
                self.next_loop_id += 1;
                // Evaluate all selector expressions in the enclosing scope before binding aliases.
                let mut evaled: Vec<(String, HirExpr, bool, Span)> =
                    Vec::with_capacity(bindings.len());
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
                    end_label: *end_label,
                    scoped_allocs: Vec::new(),
                    scoped_allocatables,
                    body: hbody,
                }
            }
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
            StmtKind::Stop { code, is_error } => {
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
                HirStmtKind::Stop {
                    code: hcode,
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
            } => {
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
                let tmpl = hsource.as_ref().or(hmold.as_ref());
                let hobjs = objects
                    .iter()
                    .map(|obj| {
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
                                        String::from(
                                            "array ALLOCATE requires explicit bounds or SOURCE/MOLD",
                                        ),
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
                        if let Some(src) = hsource.as_ref()
                            && (!base_types_compatible(target.ty.base, src.ty.base, &self.ctx.types)
                                || !char_const_lens_match(target.ty.base, src.ty.base))
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                obj.target.span,
                                String::from("incompatible types in ALLOCATE SOURCE="),
                            ));
                        }
                        if let Some(m) = hmold.as_ref()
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
                    })
                    .collect();
                let hstat = stat
                    .as_ref()
                    .map(|e| self.lower_io_out_var(e, false, "ALLOCATE STAT="));
                HirStmtKind::Allocate {
                    char_len,
                    objects: hobjs,
                    stat: hstat,
                    source: hsource,
                    mold: hmold,
                }
            }
            StmtKind::Deallocate { objects, stat } => {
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
                    .map(|e| self.lower_io_out_var(e, false, "DEALLOCATE STAT="));
                HirStmtKind::Deallocate {
                    objects: hobjs,
                    stat: hstat,
                }
            }
            StmtKind::Nullify { objects } => {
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
            StmtKind::Where {
                mask,
                then_body,
                else_wheres,
            } => {
                let hmask = self.lower_expr(mask);
                if is_null_intrinsic(&hmask) || !hmask.ty.is_array() || !hmask.ty.base.is_logical()
                {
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
                            if is_null_intrinsic(&he)
                                || !he.ty.is_array()
                                || !he.ty.base.is_logical()
                            {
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
            StmtKind::Forall {
                type_spec,
                headers,
                mask,
                body,
            } => {
                // Evaluate bounds in outer scope, then bind construct-local FORALL indices.
                let explicit_vb = type_spec.as_ref().map(|ts| {
                    let b = self.resolve_type_spec_or(
                        ts,
                        span,
                        BaseType::Integer(self.ctx.opts.default_int_kind),
                    );
                    if !b.is_integer() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("FORALL index type must be INTEGER"),
                        ));
                        BaseType::Integer(self.ctx.opts.default_int_kind)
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
                                BaseType::Integer(self.ctx.opts.default_int_kind)
                            }
                            None => match implicit_type_of(&self.implicit, &t.var) {
                                Some(bt) if bt.is_integer() => bt,
                                Some(_) => {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        t.start.span,
                                        format!(
                                            "FORALL index `{}` must be a scalar INTEGER",
                                            t.var
                                        ),
                                    ));
                                    BaseType::Integer(self.ctx.opts.default_int_kind)
                                }
                                None => BaseType::Integer(self.ctx.opts.default_int_kind),
                            },
                        },
                    };
                    let hs = Self::coerce_expr_base(
                        self.lower_scalar_int_index(&t.start, "FORALL bound"),
                        vb,
                    );
                    let he = Self::coerce_expr_base(
                        self.lower_scalar_int_index(&t.end, "FORALL bound"),
                        vb,
                    );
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
                    iostat: None,
                    advance_no: false,
                    rec: None,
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

pub(super) fn collect_body_formats(stmts: &[Stmt], out: &mut BTreeMap<u32, String>) {
    walk_stmts(stmts, true, &mut |s| {
        if let StmtKind::Format { spec } = &s.kind
            && let Some(lbl) = s.label
        {
            out.insert(lbl, spec.clone());
        }
    });
}
