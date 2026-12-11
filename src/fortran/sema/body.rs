//! Per-procedure semantic analysis: implicit typing, `COMMON`/`EQUIVALENCE`/`DATA`,
//! statement functions, overload resolution, intrinsics, I/O, and `CONTAINS` captures.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::const_eval::{
    ConstEnv, ConstProcScope, ac_bases_compatible, eval_const_expr, eval_const_intrinsic,
    eval_type_inquiry, fortran_str_cmp, normalize_int_kind, normalize_real_kind, parse_max_min_kw,
    promote_ac_base, substring_char_len, triplet_count, triplet_static_dim, trunc_int_kind,
    write_const_to_bytes,
};
use super::intrinsics::{is_compile_time_inquiry, lookup_intrinsic_fn, lookup_intrinsic_sub};
use super::{
    DeclRole, ExpandedDataVal, ExternalNameInfo, MAX_STATIC_OBJECT_BYTES, ModuleProcSig,
    ModuleVarSig, SemaCtx, StaticWriteMode, apply_data_target_with, apply_implicit_rules,
    bind_procedure_decl_sig, check_derived_group_layout, check_entity_init_valid,
    coerce_compact_entity_init, coerce_data_vals_init, coerce_datavals_const, collect_attr_decls,
    collect_interface_members, collect_typed_decl_names, compute_use_clear_mask,
    const_base_assignable, decls_have_generic_name, default_const_for_type,
    default_init_bytes_for_type, eval_data_vals_const, eval_equiv_offset, expand_data_vals,
    external_link_name, filter_assignment_members, filter_operator_members,
    finalize_parameter_const, finalize_pending_f77_param, init_bytes_or_default, is_null_ast_expr,
    merge_common_init_bytes, populate_derived_type, record_f77_param, resolve_entity_char_len,
    resolve_procedure_decl_sig, solve_equiv_components, try_coerce_scalar_const,
    validate_bind_c_name, validate_data_scalar_val, validate_decl_storage_type,
    validate_storage_assoc_var, visit_use_imports, write_const_to_common_in,
    write_const_to_global_in, zero_const_for_type,
};

enum ProcRefLookup {
    Found(HirCallee),
    InvalidIntrinsic,
    NotProc,
}

/// Enclosing procedure scope visible to internal `CONTAINS` procedures via host association.
pub(crate) struct HostView<'a> {
    pub host_locals: &'a mut Vec<HirLocal>,
    pub host_local_map: &'a BTreeMap<String, LocalId>,
    pub host_constants: &'a BTreeMap<String, ConstVal>,
    pub host_derived: &'a BTreeMap<String, DerivedId>,
    pub host_mod_vars: &'a BTreeMap<String, ModuleVarSig>,
    pub host_procs: &'a BTreeMap<String, ModuleProcSig>,
    pub host_generics: &'a BTreeMap<String, Vec<ModuleProcSig>>,
    pub host_operators: &'a BTreeMap<String, Vec<ModuleProcSig>>,
    pub host_assignments: &'a Vec<ModuleProcSig>,
    pub host_implicit: &'a BTreeMap<u8, BaseType>,
    pub host_external_names: &'a BTreeMap<String, ExternalNameInfo>,
    pub host_intrinsic_names: &'a BTreeMap<String, String>,
    pub host_non_intr_entities: &'a BTreeSet<String>,
    pub host_stmt_funcs: &'a BTreeMap<String, StmtFuncDef>,
    pub host_var_types: &'a BTreeMap<String, FType>,
    pub host_optional_lids: &'a BTreeSet<LocalId>,
    pub host_intent_in_lids: &'a BTreeSet<LocalId>,
    pub shared_captures: Vec<LocalId>,
    pub shared_capture_map: BTreeMap<LocalId, usize>,
}

/// Compute a subprogram's public [`ModuleProcSig`] from its header and specification statements.
pub(crate) fn compute_subprogram_sig(
    ctx: &mut SemaCtx,
    sub: &Subprogram,
    enclosing_module: Option<&str>,
    link_name: &str,
) -> ModuleProcSig {
    compute_subprogram_sig_with_host(
        ctx,
        sub,
        enclosing_module,
        None,
        None,
        None,
        None,
        None,
        true,
        false,
        link_name,
    )
}

#[allow(clippy::too_many_arguments)]
fn compute_header_ret_type(
    ctx: &SemaCtx,
    rname: &str,
    ts: &TypeSpec,
    span: Span,
    attr_shadowed: &BTreeSet<String>,
    dim_specs: Option<&[DimSpec]>,
    is_ap: bool,
    env: &ConstEnv<'_>,
) -> Option<FType> {
    let bt = ctx.resolve_type_spec(ts, env, span).ok()?;
    let array = attr_shadowed
        .contains(rname)
        .then_some(dim_specs)
        .flatten()
        .filter(|ds| !ds.is_empty())
        .and_then(|ds| ctx.resolve_dims(ds, is_ap, env))
        .or_else(|| env.var_types.get(rname).and_then(|t| t.array.clone()));
    Some(FType { base: bt, array })
}

pub(crate) struct ScopeProcHints {
    pub elem_procs: BTreeSet<String>,
    pub explicit_ifaces: BTreeSet<String>,
    pub abstract_ifaces: BTreeSet<String>,
}

pub(crate) fn expr_mentions_var(e: &Expr, name: &str) -> bool {
    match &e.kind {
        ExprKind::Var(v) => v == name,
        ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } => {
            expr_mentions_var(inner, name)
        }
        ExprKind::ComplexLit { re, im } => {
            expr_mentions_var(re, name) || expr_mentions_var(im, name)
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            expr_mentions_var(lhs, name) || expr_mentions_var(rhs, name)
        }
        ExprKind::Member { base, .. } => expr_mentions_var(base, name),
        ExprKind::Substring { base, start, end } => {
            expr_mentions_var(base, name)
                || start.as_ref().is_some_and(|s| expr_mentions_var(s, name))
                || end.as_ref().is_some_and(|s| expr_mentions_var(s, name))
        }
        ExprKind::CallOrIndex { base, args } => {
            expr_mentions_var(base, name)
                || args.iter().any(|a| match a {
                    CallArg::Value { expr, .. } => expr_mentions_var(expr, name),
                    CallArg::Triplet { start, end, stride } => {
                        start.as_ref().is_some_and(|s| expr_mentions_var(s, name))
                            || end.as_ref().is_some_and(|s| expr_mentions_var(s, name))
                            || stride.as_ref().is_some_and(|s| expr_mentions_var(s, name))
                    }
                    CallArg::AltReturn(_) => false,
                })
        }
        ExprKind::ArrayCtor { type_spec, items } => {
            type_spec.as_ref().is_some_and(|ts| match ts {
                TypeSpec::Integer { kind }
                | TypeSpec::Real { kind }
                | TypeSpec::Complex { kind, .. }
                | TypeSpec::Logical { kind } => {
                    kind.as_ref().is_some_and(|k| expr_mentions_var(k, name))
                }
                TypeSpec::Character { len, kind } => {
                    kind.as_ref().is_some_and(|k| expr_mentions_var(k, name))
                        || matches!(len, Some(CharLenSpec::Expr(le)) if expr_mentions_var(le, name))
                }
                _ => false,
            }) || items.iter().any(|it| ac_item_mentions_var(it, name))
        }
        _ => false,
    }
}

fn ac_item_mentions_var(it: &ArrayCtorItem, name: &str) -> bool {
    match it {
        ArrayCtorItem::Expr(e) => expr_mentions_var(e, name),
        ArrayCtorItem::ImpliedDo {
            items,
            var,
            start,
            end,
            step,
        } => {
            expr_mentions_var(start, name)
                || expr_mentions_var(end, name)
                || step.as_ref().is_some_and(|s| expr_mentions_var(s, name))
                || (var != name && items.iter().any(|sub| ac_item_mentions_var(sub, name)))
        }
    }
}

pub(crate) fn dim_specs_mention_var(dims: &[DimSpec], name: &str) -> bool {
    dims.iter().any(|d| match d {
        DimSpec::Explicit { lower, upper } => {
            lower.as_ref().is_some_and(|e| expr_mentions_var(e, name))
                || expr_mentions_var(upper, name)
        }
        DimSpec::AssumedSize { lower } | DimSpec::Deferred { lower } => {
            lower.as_ref().is_some_and(|e| expr_mentions_var(e, name))
        }
        DimSpec::AssumedRank => false,
    })
}

fn collect_implicit_dummy_procs(
    body: &[Stmt],
    params: &BTreeSet<String>,
) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<String>) {
    fn walk_expr(e: &Expr, params: &BTreeSet<String>, called_fn: &mut BTreeSet<String>) {
        match &e.kind {
            ExprKind::CallOrIndex { base, args } => {
                if let ExprKind::Var(n) = &base.kind
                    && params.contains(n)
                    && !args.iter().any(|a| matches!(a, CallArg::Triplet { .. }))
                {
                    called_fn.insert(n.clone());
                } else {
                    walk_expr(base, params, called_fn);
                }
                for a in args {
                    match a {
                        CallArg::Value { expr, .. } => walk_expr(expr, params, called_fn),
                        CallArg::Triplet { start, end, stride } => {
                            if let Some(s) = start {
                                walk_expr(s, params, called_fn);
                            }
                            if let Some(en) = end {
                                walk_expr(en, params, called_fn);
                            }
                            if let Some(st) = stride {
                                walk_expr(st, params, called_fn);
                            }
                        }
                        CallArg::AltReturn(_) => {}
                    }
                }
            }
            ExprKind::Member { base, .. }
            | ExprKind::Unary { expr: base, .. }
            | ExprKind::Paren(base) => walk_expr(base, params, called_fn),
            ExprKind::Substring { base, start, end } => {
                walk_expr(base, params, called_fn);
                if let Some(s) = start {
                    walk_expr(s, params, called_fn);
                }
                if let Some(en) = end {
                    walk_expr(en, params, called_fn);
                }
            }
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::ComplexLit { re: lhs, im: rhs } => {
                walk_expr(lhs, params, called_fn);
                walk_expr(rhs, params, called_fn);
            }
            ExprKind::ArrayCtor { items, .. } => {
                fn walk_ac(
                    items: &[ArrayCtorItem],
                    params: &BTreeSet<String>,
                    called_fn: &mut BTreeSet<String>,
                ) {
                    for it in items {
                        match it {
                            ArrayCtorItem::Expr(e) => walk_expr(e, params, called_fn),
                            ArrayCtorItem::ImpliedDo {
                                items,
                                start,
                                end,
                                step,
                                ..
                            } => {
                                walk_expr(start, params, called_fn);
                                walk_expr(end, params, called_fn);
                                if let Some(st) = step {
                                    walk_expr(st, params, called_fn);
                                }
                                walk_ac(items, params, called_fn);
                            }
                        }
                    }
                }
                walk_ac(items, params, called_fn);
            }
            ExprKind::IntLit { .. }
            | ExprKind::RealLit { .. }
            | ExprKind::BozLit { .. }
            | ExprKind::StringLit { .. }
            | ExprKind::LogicalLit { .. }
            | ExprKind::Var(_) => {}
        }
    }
    fn walk_io_items(
        items: &[IoItem],
        is_read: bool,
        params: &BTreeSet<String>,
        called_fn: &mut BTreeSet<String>,
        assigned: &mut BTreeSet<String>,
    ) {
        for it in items {
            match it {
                IoItem::Expr(e) => {
                    if is_read
                        && let ExprKind::Var(n) = &e.kind
                        && params.contains(n)
                    {
                        assigned.insert(n.clone());
                    } else {
                        walk_expr(e, params, called_fn);
                    }
                }
                IoItem::ImpliedDo {
                    items,
                    var,
                    start,
                    end,
                    step,
                } => {
                    if params.contains(var) {
                        assigned.insert(var.clone());
                    }
                    walk_expr(start, params, called_fn);
                    walk_expr(end, params, called_fn);
                    if let Some(st) = step {
                        walk_expr(st, params, called_fn);
                    }
                    walk_io_items(items, is_read, params, called_fn, assigned);
                }
            }
        }
    }
    fn walk_controls(
        controls: &[IoControl],
        params: &BTreeSet<String>,
        called_fn: &mut BTreeSet<String>,
    ) {
        for c in controls {
            if let IoControlVal::Expr(e) = &c.value {
                walk_expr(e, params, called_fn);
            }
        }
    }
    fn walk_stmts(
        stmts: &[Stmt],
        params: &BTreeSet<String>,
        called_sub: &mut BTreeSet<String>,
        called_fn: &mut BTreeSet<String>,
        assigned: &mut BTreeSet<String>,
    ) {
        for st in stmts {
            match &st.kind {
                StmtKind::Assign { lhs, rhs } | StmtKind::PointerAssign { lhs, rhs } => {
                    if let ExprKind::Var(n) = &lhs.kind
                        && params.contains(n)
                    {
                        assigned.insert(n.clone());
                    } else if let ExprKind::CallOrIndex { base, args } = &lhs.kind {
                        if let ExprKind::Var(n) = &base.kind
                            && params.contains(n)
                        {
                            assigned.insert(n.clone());
                        }
                        for a in args {
                            if let CallArg::Value { expr, .. } = a {
                                walk_expr(expr, params, called_fn);
                            }
                        }
                    } else {
                        walk_expr(lhs, params, called_fn);
                    }
                    walk_expr(rhs, params, called_fn);
                }
                StmtKind::Call { name, args } => {
                    if params.contains(name) {
                        called_sub.insert(name.clone());
                    }
                    for a in args {
                        if let CallArg::Value { expr, .. } = a {
                            walk_expr(expr, params, called_fn);
                        }
                    }
                }
                StmtKind::If {
                    cond,
                    then_body,
                    else_ifs,
                    else_body,
                    ..
                } => {
                    walk_expr(cond, params, called_fn);
                    walk_stmts(then_body, params, called_sub, called_fn, assigned);
                    for (c, b) in else_ifs {
                        walk_expr(c, params, called_fn);
                        walk_stmts(b, params, called_sub, called_fn, assigned);
                    }
                    walk_stmts(else_body, params, called_sub, called_fn, assigned);
                }
                StmtKind::ArithmeticIf { cond, .. } | StmtKind::ComputedGoto { expr: cond, .. } => {
                    walk_expr(cond, params, called_fn);
                }
                StmtKind::SelectCase { expr, cases, .. } => {
                    walk_expr(expr, params, called_fn);
                    for arm in cases {
                        if let Some(sels) = &arm.selectors {
                            for s in sels {
                                match s {
                                    CaseSelector::Single(e) => walk_expr(e, params, called_fn),
                                    CaseSelector::Range { lo, hi } => {
                                        if let Some(e) = lo {
                                            walk_expr(e, params, called_fn);
                                        }
                                        if let Some(e) = hi {
                                            walk_expr(e, params, called_fn);
                                        }
                                    }
                                }
                            }
                        }
                        walk_stmts(&arm.body, params, called_sub, called_fn, assigned);
                    }
                }
                StmtKind::Do { header, body, .. } => {
                    match header {
                        DoHeader::Infinite => {}
                        DoHeader::While(c) => walk_expr(c, params, called_fn),
                        DoHeader::Range {
                            var,
                            start,
                            end,
                            step,
                            ..
                        } => {
                            if params.contains(var) {
                                assigned.insert(var.clone());
                            }
                            walk_expr(start, params, called_fn);
                            walk_expr(end, params, called_fn);
                            if let Some(st) = step {
                                walk_expr(st, params, called_fn);
                            }
                        }
                    }
                    walk_stmts(body, params, called_sub, called_fn, assigned);
                }
                StmtKind::Where {
                    mask,
                    then_body,
                    else_wheres,
                } => {
                    walk_expr(mask, params, called_fn);
                    walk_stmts(then_body, params, called_sub, called_fn, assigned);
                    for (m, b) in else_wheres {
                        if let Some(me) = m {
                            walk_expr(me, params, called_fn);
                        }
                        walk_stmts(b, params, called_sub, called_fn, assigned);
                    }
                }
                StmtKind::Forall {
                    headers,
                    mask,
                    body,
                    ..
                } => {
                    for h in headers {
                        walk_expr(&h.start, params, called_fn);
                        walk_expr(&h.end, params, called_fn);
                        if let Some(st) = &h.step {
                            walk_expr(st, params, called_fn);
                        }
                    }
                    if let Some(me) = mask {
                        walk_expr(me, params, called_fn);
                    }
                    walk_stmts(body, params, called_sub, called_fn, assigned);
                }
                StmtKind::Block { body, .. } => {
                    walk_stmts(body, params, called_sub, called_fn, assigned);
                }
                StmtKind::Associate { bindings, body, .. } => {
                    for (_, sel) in bindings {
                        walk_expr(sel, params, called_fn);
                    }
                    walk_stmts(body, params, called_sub, called_fn, assigned);
                }
                StmtKind::Print { fmt, items } => {
                    if let IoFmt::Expr(e) = fmt {
                        walk_expr(e, params, called_fn);
                    }
                    walk_io_items(items, false, params, called_fn, assigned);
                }
                StmtKind::Write { controls, items } => {
                    walk_controls(controls, params, called_fn);
                    walk_io_items(items, false, params, called_fn, assigned);
                }
                StmtKind::Read { controls, items } => {
                    walk_controls(controls, params, called_fn);
                    walk_io_items(items, true, params, called_fn, assigned);
                }
                StmtKind::Open { controls }
                | StmtKind::Close { controls }
                | StmtKind::Rewind { controls }
                | StmtKind::Backspace { controls }
                | StmtKind::Endfile { controls }
                | StmtKind::Flush { controls }
                | StmtKind::Inquire { controls } => {
                    walk_controls(controls, params, called_fn);
                }
                StmtKind::Stop { code: Some(e), .. } | StmtKind::Return { alt: Some(e) } => {
                    walk_expr(e, params, called_fn);
                }
                StmtKind::Allocate {
                    objects,
                    stat,
                    source,
                    mold,
                    ..
                } => {
                    for o in objects {
                        if let ExprKind::Var(n) = &o.target.kind
                            && params.contains(n)
                        {
                            assigned.insert(n.clone());
                        }
                    }
                    if let Some(e) = stat {
                        walk_expr(e, params, called_fn);
                    }
                    if let Some(e) = source {
                        walk_expr(e, params, called_fn);
                    }
                    if let Some(e) = mold {
                        walk_expr(e, params, called_fn);
                    }
                }
                StmtKind::Deallocate { objects, .. } | StmtKind::Nullify { objects } => {
                    for o in objects {
                        if let ExprKind::Var(n) = &o.kind
                            && params.contains(n)
                        {
                            assigned.insert(n.clone());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut called_sub = BTreeSet::new();
    let mut called_fn = BTreeSet::new();
    let mut assigned = BTreeSet::new();
    if !params.is_empty() {
        walk_stmts(body, params, &mut called_sub, &mut called_fn, &mut assigned);
    }
    (called_sub, called_fn, assigned)
}

fn collect_entry_param_names(body: &[Stmt]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for st in body {
        if let StmtKind::Entry { params, .. } = &st.kind {
            for p in params {
                if let DummyParam::Name(n) = p {
                    out.insert(n.clone());
                }
            }
        }
    }
    out
}

pub(crate) fn type_spec_kind_expr(ts: &TypeSpec) -> Option<&Expr> {
    match ts {
        TypeSpec::Integer { kind }
        | TypeSpec::Real { kind }
        | TypeSpec::Complex { kind, .. }
        | TypeSpec::Logical { kind }
        | TypeSpec::Character { kind, .. } => kind.as_deref(),
        TypeSpec::DoublePrecision | TypeSpec::DoubleComplex | TypeSpec::Derived(_) => None,
    }
}

pub(crate) fn check_self_spec_refs(
    name: &str,
    type_spec: Option<&TypeSpec>,
    char_len: Option<&CharLenSpec>,
    dims: &[DimSpec],
    span: Span,
    errors: &mut Vec<FortranError>,
) {
    let kind_self = type_spec
        .and_then(type_spec_kind_expr)
        .is_some_and(|ke| expr_mentions_var(ke, name));
    let ts_cl_self = matches!(
        type_spec,
        Some(TypeSpec::Character {
            len: Some(CharLenSpec::Expr(le)),
            ..
        }) if expr_mentions_var(le, name)
    );
    let cl_self = matches!(char_len, Some(CharLenSpec::Expr(le)) if expr_mentions_var(le, name));
    if kind_self || ts_cl_self || cl_self || dim_specs_mention_var(dims, name) {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("specification expression for `{name}` cannot reference `{name}`"),
        ));
    }
}

fn record_case_range<T>(
    seen: &mut Vec<(Option<T>, Option<T>)>,
    lo: Option<T>,
    hi: Option<T>,
    cmp: impl Fn(&T, &T) -> core::cmp::Ordering,
    span: Span,
    errors: &mut Vec<FortranError>,
) {
    if matches!((&lo, &hi), (Some(a), Some(b)) if cmp(a, b).is_gt()) {
        return;
    }
    let overlaps = seen.iter().any(|(ea, eb)| {
        eb.as_ref()
            .is_none_or(|b| lo.as_ref().is_none_or(|a| !cmp(a, b).is_gt()))
            && hi
                .as_ref()
                .is_none_or(|b| ea.as_ref().is_none_or(|a| !cmp(a, b).is_gt()))
    });
    if overlaps {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            String::from("overlapping CASE selector in SELECT CASE"),
        ));
    } else {
        seen.push((lo, hi));
    }
}

fn propagate_proc_hints(
    decls: &[DeclStmt],
    elem_procs: &mut BTreeSet<String>,
    explicit_ifaces: &mut BTreeSet<String>,
    extra_ptr: &BTreeSet<String>,
    dummy_names: &BTreeSet<String>,
    allowed_proc_decls: Option<&BTreeSet<String>>,
) {
    loop {
        let mut changed = false;
        for d in decls {
            if let DeclStmt::Procedure {
                interface: Some(iname),
                attrs,
                entities,
                ..
            } = d
            {
                let is_elem = elem_procs.contains(iname);
                let is_explicit = explicit_ifaces.contains(iname);
                if !is_elem && !is_explicit {
                    continue;
                }
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                for ent in entities {
                    if allowed_proc_decls.is_some_and(|a| !a.contains(&ent.name)) {
                        continue;
                    }
                    if is_explicit && explicit_ifaces.insert(ent.name.clone()) {
                        changed = true;
                    }
                    let eff_ptr = is_ptr || extra_ptr.contains(&ent.name);
                    if is_elem
                        && !eff_ptr
                        && !dummy_names.contains(&ent.name)
                        && elem_procs.insert(ent.name.clone())
                    {
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
}

pub(crate) fn collect_scope_proc_hints(
    procs: &BTreeMap<String, ModuleProcSig>,
    decls: &[DeclStmt],
    extra_ptr: &BTreeSet<String>,
    dummy_names: &BTreeSet<String>,
    allow_shadow_abstract: bool,
    use_imported: &BTreeSet<String>,
) -> ScopeProcHints {
    let mut elem_procs: BTreeSet<String> = procs
        .iter()
        .filter(|(_, s)| s.is_elemental)
        .map(|(k, _)| k.clone())
        .collect();
    let mut explicit_ifaces: BTreeSet<String> = procs
        .iter()
        .filter(|(_, s)| s.has_explicit_interface)
        .map(|(k, _)| k.clone())
        .collect();
    let mut abstract_ifaces: BTreeSet<String> = procs
        .iter()
        .filter(|(_, s)| s.is_abstract)
        .map(|(k, _)| k.clone())
        .collect();
    let mut local_iface_bodies: BTreeSet<String> = BTreeSet::new();
    for d in decls {
        match d {
            DeclStmt::Interface(ib) => {
                for b in &ib.bodies {
                    local_iface_bodies.insert(b.name.clone());
                    if b.is_elemental {
                        elem_procs.insert(b.name.clone());
                    } else {
                        elem_procs.remove(&b.name);
                    }
                    explicit_ifaces.insert(b.name.clone());
                    if ib.is_abstract {
                        abstract_ifaces.insert(b.name.clone());
                    } else {
                        abstract_ifaces.remove(&b.name);
                    }
                }
            }
            DeclStmt::Procedure { entities, .. } => {
                for ent in entities {
                    elem_procs.remove(&ent.name);
                    explicit_ifaces.remove(&ent.name);
                    abstract_ifaces.remove(&ent.name);
                }
            }
            _ => {}
        }
    }
    if allow_shadow_abstract {
        for d in decls {
            if let DeclStmt::Interface(ib) = d
                && !ib.is_abstract
                && let Some(GenericSpec::Name(gname)) = &ib.spec
                && procs.get(gname).is_some_and(|p| p.is_abstract)
                && !local_iface_bodies.contains(gname)
                && !use_imported.contains(gname)
            {
                explicit_ifaces.remove(gname);
                elem_procs.remove(gname);
                abstract_ifaces.remove(gname);
            }
        }
    }
    propagate_proc_hints(
        decls,
        &mut elem_procs,
        &mut explicit_ifaces,
        extra_ptr,
        dummy_names,
        None,
    );
    ScopeProcHints {
        elem_procs,
        explicit_ifaces,
        abstract_ifaces,
    }
}

/// Compute a subprogram's [`ModuleProcSig`] with optional host-scope constants, derived types,
/// variable types, procedure/external/intrinsic tables, and (for internal `CONTAINS` procedures)
/// inherited `IMPLICIT` table.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn compute_subprogram_sig_with_host(
    ctx: &mut SemaCtx,
    sub: &Subprogram,
    enclosing_module: Option<&str>,
    host_scope: Option<(
        &BTreeMap<String, ConstVal>,
        &BTreeMap<String, DerivedId>,
        &BTreeMap<String, FType>,
        &BTreeSet<String>,
    )>,
    host_procs: Option<(
        &BTreeMap<String, ExternalNameInfo>,
        &BTreeMap<String, String>,
        &BTreeMap<String, ModuleProcSig>,
        &BTreeMap<String, ModuleVarSig>,
        &BTreeSet<String>,
    )>,
    enclosing_hints: Option<&ScopeProcHints>,
    host_const_extras: Option<(&BTreeSet<String>, &BTreeSet<String>, &BTreeSet<String>)>,
    host_implicit: Option<&BTreeMap<u8, BaseType>>,
    inherit_implicit: bool,
    emit_errors: bool,
    link_name: &str,
) -> ModuleProcSig {
    let mut constants: BTreeMap<String, ConstVal> = BTreeMap::new();
    let mut derived_map: BTreeMap<String, DerivedId> = BTreeMap::new();
    let mut var_types: BTreeMap<String, FType> = BTreeMap::new();
    let mut sig_ext_names: BTreeMap<String, ExternalNameInfo> = BTreeMap::new();
    let mut sig_intr_names: BTreeMap<String, String> = BTreeMap::new();
    let mut sig_procs: BTreeMap<String, ModuleProcSig> = BTreeMap::new();
    let mut sig_vars: BTreeMap<String, ModuleVarSig> = BTreeMap::new();
    let mut sig_non_intr: BTreeSet<String> = BTreeSet::new();
    let mut sig_non_var_names: BTreeSet<String> = BTreeSet::new();
    let mut sig_elem_procs: BTreeSet<String> = BTreeSet::new();
    let mut sig_valid_ifaces: BTreeSet<String> = BTreeSet::new();
    let mut sig_abstract_ifaces: BTreeSet<String> = BTreeSet::new();
    let mut sig_ptr_alloc: BTreeSet<String> = BTreeSet::new();

    // Inherit implicit typing table from host (for CONTAINS) or enclosing module, else default.
    let mut implicit = if let Some(hi) = host_implicit {
        hi.clone()
    } else if inherit_implicit
        && let Some(mname) = enclosing_module
        && let Some(m) = ctx.modules.get(mname)
    {
        m.implicit_rules.clone()
    } else if ctx.opts.implicit_none {
        BTreeMap::new()
    } else {
        default_implicit_table(ctx.opts.default_int_kind, ctx.opts.default_real_kind)
    };

    if let Some(hints) = enclosing_hints {
        sig_elem_procs.extend(hints.elem_procs.iter().cloned());
        sig_valid_ifaces.extend(hints.explicit_ifaces.iter().cloned());
        sig_abstract_ifaces.extend(hints.abstract_ifaces.iter().cloned());
    } else if host_procs.is_none()
        && let Some(mname) = enclosing_module
        && let Some(m) = ctx.modules.get(mname)
    {
        for (k, s) in &m.procs {
            if s.is_elemental {
                sig_elem_procs.insert(k.clone());
            }
            if s.has_explicit_interface {
                sig_valid_ifaces.insert(k.clone());
            }
            if s.is_abstract {
                sig_abstract_ifaces.insert(k.clone());
            }
        }
    }

    // Import enclosing module constants, derived types, and variable types (skipped when host_scope already includes them).
    if host_scope.is_none()
        && let Some(mname) = enclosing_module
        && let Some(m) = ctx.modules.get(mname)
    {
        for (k, v) in &m.constants {
            constants.insert(k.clone(), v.clone());
        }
        for (k, dt) in &m.derived_types {
            derived_map.insert(k.clone(), dt.id);
        }
        for (k, mv) in &m.vars {
            var_types.insert(k.clone(), mv.ty.clone());
            if mv.is_pointer || mv.is_allocatable {
                sig_ptr_alloc.insert(k.clone());
            }
        }
        if inherit_implicit {
            sig_ext_names.extend(m.external_names.clone());
            sig_intr_names.extend(m.intrinsic_names.clone());
            sig_procs.extend(m.procs.clone());
            sig_vars.extend(m.vars.clone());
            sig_non_var_names.extend(m.generics.keys().cloned());
        }
    }
    // Import enclosing host procedure constants, derived types, and variable types.
    if let Some((hconsts, hderived, hvar_types, hptr_alloc)) = host_scope {
        for (k, v) in hconsts {
            constants.insert(k.clone(), v.clone());
        }
        for (k, &did) in hderived {
            derived_map.insert(k.clone(), did);
        }
        for (k, vt) in hvar_types {
            var_types.insert(k.clone(), vt.clone());
        }
        sig_ptr_alloc.extend(hptr_alloc.iter().cloned());
    }
    if inherit_implicit && let Some((hext, hintr, hprocs, hvars, hnon_intr)) = host_procs {
        for k in hext
            .keys()
            .chain(hintr.keys())
            .chain(hvars.keys())
            .chain(hnon_intr.iter())
        {
            sig_elem_procs.remove(k);
            sig_valid_ifaces.remove(k);
            sig_abstract_ifaces.remove(k);
        }
        for (k, s) in hprocs {
            if s.is_elemental {
                sig_elem_procs.insert(k.clone());
            } else {
                sig_elem_procs.remove(k);
            }
            if s.has_explicit_interface {
                sig_valid_ifaces.insert(k.clone());
            } else {
                sig_valid_ifaces.remove(k);
            }
            if s.is_abstract {
                sig_abstract_ifaces.insert(k.clone());
            } else {
                sig_abstract_ifaces.remove(k);
            }
        }
        sig_ext_names.extend(hext.clone());
        sig_intr_names.extend(hintr.clone());
        sig_procs.extend(hprocs.clone());
        sig_vars.extend(hvars.clone());
        sig_non_intr.extend(hnon_intr.iter().cloned());
    }
    if inherit_implicit
        && let Some((hextra_non_intr, hextra_intr, hextra_non_var)) = host_const_extras
    {
        for n in hextra_non_intr {
            sig_intr_names.remove(n);
            constants.remove(n);
            var_types.remove(n);
            sig_ext_names
                .entry(n.clone())
                .or_insert_with(|| ExternalNameInfo::local(n.clone()));
        }
        for n in hextra_intr {
            if !hextra_non_intr.contains(n) {
                sig_non_intr.remove(n);
                sig_ext_names.remove(n);
                sig_procs.remove(n);
                sig_elem_procs.remove(n);
                sig_valid_ifaces.remove(n);
                sig_abstract_ifaces.remove(n);
                sig_intr_names.insert(n.clone(), n.clone());
            }
        }
        sig_non_var_names.extend(hextra_non_var.iter().cloned());
    }
    // Import `USE` constants, derived types, and variable types (shadowing stale host entities).
    let mut use_imported: BTreeSet<String> = BTreeSet::new();
    for u in &sub.uses {
        if let Some(m) = ctx.modules.get(&u.module_name) {
            visit_use_imports(
                m,
                Some(u),
                false,
                |local, remote| {
                    let has_c = m.constants.contains_key(remote);
                    let has_dt = m.derived_types.contains_key(remote);
                    let has_v = m.vars.contains_key(remote);
                    let ext_info = m.external_names.get(remote).cloned();
                    let intr_target = m.intrinsic_names.get(remote).cloned();
                    let proc_sig = m.procs.get(remote);
                    let has_p = proc_sig.is_some() || ext_info.is_some() || intr_target.is_some();
                    let has_g = m.generics.contains_key(remote);
                    let any = has_c || has_dt || has_v || has_p || has_g;
                    let first = any && use_imported.insert(String::from(local));
                    let clr = compute_use_clear_mask(first, has_c, has_dt, has_v, has_p, has_g);
                    if any {
                        sig_non_intr.remove(local);
                    }
                    if clr.consts {
                        constants.remove(local);
                    }
                    if clr.vars {
                        sig_vars.remove(local);
                        sig_ptr_alloc.remove(local);
                    }
                    if clr.derived {
                        derived_map.remove(local);
                    }
                    if clr.var_types {
                        var_types.remove(local);
                    }
                    if clr.procs || has_p {
                        sig_procs.remove(local);
                        sig_elem_procs.remove(local);
                        sig_valid_ifaces.remove(local);
                        sig_abstract_ifaces.remove(local);
                        sig_ext_names.remove(local);
                        sig_intr_names.remove(local);
                    }
                    if clr.generics {
                        sig_non_var_names.remove(local);
                    }
                    if has_g {
                        sig_non_var_names.insert(String::from(local));
                    }
                    if let Some(c) = m.constants.get(remote) {
                        constants.insert(String::from(local), c.clone());
                    }
                    if let Some(dt) = m.derived_types.get(remote) {
                        derived_map.insert(String::from(local), dt.id);
                    }
                    if let Some(mv) = m.vars.get(remote) {
                        sig_vars.insert(String::from(local), mv.clone());
                        var_types.insert(String::from(local), mv.ty.clone());
                        if mv.is_pointer || mv.is_allocatable {
                            sig_ptr_alloc.insert(String::from(local));
                        }
                    }
                    if let Some(p) = proc_sig {
                        sig_procs.insert(String::from(local), p.clone());
                        if p.is_elemental {
                            sig_elem_procs.insert(String::from(local));
                        }
                        if p.has_explicit_interface {
                            sig_valid_ifaces.insert(String::from(local));
                        }
                        if p.is_abstract {
                            sig_abstract_ifaces.insert(String::from(local));
                        }
                    }
                    if let Some(info) = ext_info {
                        sig_ext_names.insert(String::from(local), info);
                        sig_intr_names.remove(local);
                    }
                    if let Some(target) = intr_target {
                        sig_intr_names.insert(String::from(local), target);
                        sig_ext_names.remove(local);
                    }
                },
                |_, _| {},
                |_| {},
            );
        } else if emit_errors {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                u.span,
                format!("cannot find module `{}`", u.module_name),
            ));
        }
    }
    // Dummy parameters and function result shadow any outer PARAMETER or host/module variable.
    let mut sig_param_names: BTreeSet<String> = BTreeSet::new();
    for dp in &sub.params {
        if let DummyParam::Name(pname) = dp {
            sig_param_names.insert(pname.clone());
            constants.remove(pname);
            var_types.remove(pname);
            derived_map.remove(pname);
            sig_vars.remove(pname);
            sig_ptr_alloc.remove(pname);
            sig_non_intr.insert(pname.clone());
            sig_procs.remove(pname);
            sig_elem_procs.remove(pname);
            sig_valid_ifaces.remove(pname);
            sig_abstract_ifaces.remove(pname);
            sig_ext_names.remove(pname);
            sig_intr_names.remove(pname);
            sig_non_var_names.remove(pname);
        }
    }
    let sig_result_name: Option<&str> = (sub.kind == SubprogramKind::Function)
        .then(|| sub.result_name.as_deref().unwrap_or(&sub.name));
    let is_non_result_sub = |n: &str| n == sub.name && sig_result_name != Some(n);
    if let Some(rname) = sig_result_name {
        constants.remove(rname);
        var_types.remove(rname);
        derived_map.remove(rname);
        sig_vars.remove(rname);
        sig_ptr_alloc.remove(rname);
        sig_non_intr.insert(String::from(rname));
        sig_procs.remove(rname);
        sig_elem_procs.remove(rname);
        sig_valid_ifaces.remove(rname);
        sig_abstract_ifaces.remove(rname);
        sig_ext_names.remove(rname);
        sig_intr_names.remove(rname);
        sig_non_var_names.remove(rname);
    }

    let mut sig_local_type_names: BTreeSet<String> = BTreeSet::new();
    for d in &sub.decls {
        match d {
            DeclStmt::ImplicitNone { .. } => implicit.clear(),
            DeclStmt::TypeDef(td) => {
                if sig_param_names.contains(&td.name)
                    || sig_result_name == Some(td.name.as_str())
                    || is_non_result_sub(&td.name)
                {
                    continue;
                }
                let did = ctx
                    .types
                    .alloc_derived(td.name.clone(), None, td.is_sequence, td.bind_c);
                constants.remove(&td.name);
                var_types.remove(&td.name);
                sig_vars.remove(&td.name);
                sig_ptr_alloc.remove(&td.name);
                sig_non_intr.remove(&td.name);
                sig_procs.remove(&td.name);
                sig_elem_procs.remove(&td.name);
                sig_valid_ifaces.remove(&td.name);
                sig_abstract_ifaces.remove(&td.name);
                sig_ext_names.remove(&td.name);
                sig_intr_names.remove(&td.name);
                derived_map.insert(td.name.clone(), did);
                sig_local_type_names.insert(td.name.clone());
            }
            _ => {}
        }
    }

    macro_rules! shadow_sig_entity {
        ($n:expr, $keep_const:expr) => {{
            let nm: &str = $n;
            if !$keep_const {
                constants.remove(nm);
            }
            var_types.remove(nm);
            if !sig_local_type_names.contains(nm) {
                derived_map.remove(nm);
            }
            sig_vars.remove(nm);
            sig_ptr_alloc.remove(nm);
            sig_non_intr.remove(nm);
            sig_procs.remove(nm);
            sig_elem_procs.remove(nm);
            sig_valid_ifaces.remove(nm);
            sig_abstract_ifaces.remove(nm);
            sig_ext_names.remove(nm);
            sig_intr_names.remove(nm);
            sig_non_var_names.remove(nm);
        }};
    }

    // Collect local PARAMETERs and entity declarations for params & return variable.
    let mut param_char_lens: BTreeMap<String, CharLenSpec> = BTreeMap::new();
    let attr_decls = collect_attr_decls(&sub.decls);
    let mut param_dims = attr_decls.dims;
    let mut param_alloc = attr_decls.alloc;
    let mut param_ptr = attr_decls.ptr;
    let mut param_target = attr_decls.target;
    let mut param_save: BTreeSet<String> = BTreeSet::new();
    let mut param_intents: BTreeMap<String, IntentKind> = BTreeMap::new();
    let mut param_optional: BTreeSet<String> = BTreeSet::new();
    let mut param_value: BTreeSet<String> = BTreeSet::new();
    let mut param_external: BTreeSet<String> = BTreeSet::new();
    let mut param_external_attr: BTreeSet<String> = BTreeSet::new();
    let mut param_intrinsic: BTreeSet<String> = BTreeSet::new();
    let mut param_proc_decl: BTreeSet<String> = BTreeSet::new();
    let mut seen_iface_bodies: BTreeSet<String> = BTreeSet::new();

    for d in &sub.decls {
        match d {
            DeclStmt::Intent { intent, names, .. } => {
                for n in names {
                    param_intents.insert(n.clone(), *intent);
                }
            }
            DeclStmt::Optional { names, .. } => {
                for n in names {
                    param_optional.insert(n.clone());
                }
            }
            DeclStmt::Value { names, .. } => {
                for n in names {
                    param_value.insert(n.clone());
                }
            }
            DeclStmt::External { names, span } => {
                for n in names {
                    if is_non_result_sub(n) {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("EXTERNAL `{n}` conflicts with enclosing subprogram name"),
                            ));
                        }
                        continue;
                    }
                    shadow_sig_entity!(n, false);
                    param_external.insert(n.clone());
                    param_external_attr.insert(n.clone());
                }
            }
            DeclStmt::Intrinsic { names, span } => {
                for n in names {
                    if is_non_result_sub(n) {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("INTRINSIC `{n}` conflicts with enclosing subprogram name"),
                            ));
                        }
                        continue;
                    }
                    shadow_sig_entity!(n, false);
                    param_intrinsic.insert(n.clone());
                }
            }
            DeclStmt::Procedure {
                attrs, entities, ..
            } => {
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                let is_opt = attrs.iter().any(|a| matches!(a, AttrSpec::Optional));
                let is_val = attrs.iter().any(|a| matches!(a, AttrSpec::Value));
                let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                let has_attr_dim = attrs.iter().any(|a| matches!(a, AttrSpec::Dimension(_)));
                let intent = attrs.iter().find_map(|a| match a {
                    AttrSpec::Intent(k) => Some(*k),
                    _ => None,
                });
                for ent in entities {
                    if is_non_result_sub(&ent.name)
                        || (((!is_ptr && !param_ptr.contains(&ent.name))
                            || sub.return_type.is_some())
                            && sig_result_name == Some(ent.name.as_str()))
                    {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "PROCEDURE `{}` conflicts with enclosing subprogram or result name",
                                    ent.name
                                ),
                            ));
                        }
                        continue;
                    }
                    shadow_sig_entity!(&ent.name, false);
                    if emit_errors && (is_alloc || has_attr_dim || !ent.dims.is_empty()) {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("PROCEDURE `{}` cannot be an array or ALLOCATABLE", ent.name),
                        ));
                    }
                    if emit_errors && is_val {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("PROCEDURE `{}` cannot have VALUE attribute", ent.name),
                        ));
                    }
                    if is_ptr {
                        param_ptr.insert(ent.name.clone());
                    }
                    if is_save {
                        param_save.insert(ent.name.clone());
                    }
                    if is_target {
                        param_target.insert(ent.name.clone());
                    }
                    if is_opt {
                        param_optional.insert(ent.name.clone());
                    }
                    if let Some(ik) = intent {
                        param_intents.insert(ent.name.clone(), ik);
                    }
                    param_external.insert(ent.name.clone());
                    if (!param_proc_decl.insert(ent.name.clone())
                        || seen_iface_bodies.contains(&ent.name))
                        && emit_errors
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!(
                                "duplicate or conflicting PROCEDURE declaration for `{}`",
                                ent.name
                            ),
                        ));
                    }
                }
            }
            DeclStmt::Save { items, .. } => {
                for it in items {
                    if let SaveItem::Var(n) = it {
                        param_save.insert(n.clone());
                    }
                }
            }
            DeclStmt::Interface(ib) => {
                if emit_errors && ib.is_abstract && ib.spec.is_some() {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        ib.span,
                        String::from("ABSTRACT INTERFACE cannot have a generic specification"),
                    ));
                }
                if emit_errors
                    && (ib.spec.is_none() || ib.is_abstract)
                    && !ib.module_procedures.is_empty()
                {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        ib.span,
                        String::from(
                            "MODULE PROCEDURE / PROCEDURE statement is only allowed in a generic INTERFACE",
                        ),
                    ));
                }
                for b in &ib.bodies {
                    if b.is_module_proc {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                b.span,
                                format!(
                                    "MODULE prefix on INTERFACE body `{}` is only allowed in a non-ABSTRACT MODULE/SUBMODULE interface",
                                    b.name
                                ),
                            ));
                        }
                        continue;
                    }
                    if !seen_iface_bodies.insert(b.name.clone())
                        || param_proc_decl.contains(&b.name)
                        || b.name == sub.name
                        || sig_result_name == Some(b.name.as_str())
                        || ((ib.is_abstract || ib.spec.is_some())
                            && sig_param_names.contains(&b.name))
                    {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                b.span,
                                format!(
                                    "INTERFACE body `{}` conflicts with duplicate interface, PROCEDURE, enclosing subprogram, dummy, or result name",
                                    b.name
                                ),
                            ));
                        }
                        continue;
                    }
                    shadow_sig_entity!(&b.name, false);
                    sig_valid_ifaces.insert(b.name.clone());
                    if ib.is_abstract {
                        sig_abstract_ifaces.insert(b.name.clone());
                    }
                    if b.is_elemental {
                        sig_elem_procs.insert(b.name.clone());
                    }
                    if !ib.is_abstract {
                        if emit_errors && sig_param_names.contains(&b.name) && b.is_elemental {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                b.span,
                                format!(
                                    "dummy procedure `{}` cannot have an ELEMENTAL interface",
                                    b.name
                                ),
                            ));
                        }
                        param_external.insert(b.name.clone());
                        param_proc_decl.insert(b.name.clone());
                    }
                }
                if !ib.is_abstract
                    && let Some(GenericSpec::Name(gname)) = &ib.spec
                {
                    sig_non_var_names.insert(gname.clone());
                    if sig_result_name != Some(gname.as_str()) {
                        constants.remove(gname);
                        var_types.remove(gname);
                        sig_vars.remove(gname);
                        sig_ptr_alloc.remove(gname);
                    }
                }
            }
            _ => {}
        }
    }
    for d in &sub.decls {
        if let DeclStmt::Interface(ib) = d
            && !ib.is_abstract
            && let Some(GenericSpec::Name(gname)) = &ib.spec
            && !seen_iface_bodies.contains(gname)
            && !use_imported.contains(gname)
            && sig_abstract_ifaces.contains(gname)
        {
            sig_procs.remove(gname);
            sig_valid_ifaces.remove(gname);
            sig_elem_procs.remove(gname);
            sig_abstract_ifaces.remove(gname);
        }
    }

    let mut f77_param_names: BTreeSet<String> = BTreeSet::new();
    let mut sig_const_non_intr: BTreeSet<String> = BTreeSet::new();
    let mut sig_const_intr: BTreeSet<String> = BTreeSet::new();
    if is_non_result_sub(&sub.name) {
        sig_const_non_intr.insert(sub.name.clone());
    }
    if let Some(rname) = sig_result_name {
        sig_non_intr.insert(String::from(rname));
    }
    for pname in &sig_param_names {
        sig_non_intr.insert(pname.clone());
    }
    for csub in &sub.contains {
        sig_const_non_intr.insert(csub.name.clone());
    }
    for n in param_external
        .iter()
        .chain(param_proc_decl.iter())
        .chain(seen_iface_bodies.iter())
    {
        sig_const_non_intr.insert(n.clone());
    }
    for n in &param_intrinsic {
        sig_const_intr.insert(n.clone());
    }
    for d in &sub.decls {
        match d {
            DeclStmt::Parameter { items, .. } => {
                for (n, _) in items {
                    f77_param_names.insert(n.clone());
                }
            }
            DeclStmt::Procedure { entities, .. } => {
                for ent in entities {
                    sig_const_non_intr.insert(ent.name.clone());
                }
            }
            DeclStmt::TypeDecl {
                attrs, entities, ..
            } => {
                let has_ext = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                let has_intr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                if has_ext || has_intr {
                    for ent in entities {
                        if has_ext {
                            sig_const_non_intr.insert(ent.name.clone());
                        }
                        if has_intr {
                            sig_const_intr.insert(ent.name.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    macro_rules! sig_pscope {
        () => {
            ConstProcScope {
                external_names: Some(&sig_ext_names),
                intrinsic_names: Some(&sig_intr_names),
                procs: Some(&sig_procs),
                vars: Some(&sig_vars),
                non_intr_names: Some(&sig_non_intr),
                extra_non_intr: Some(&sig_const_non_intr),
                extra_intr: Some(&sig_const_intr),
                generics: None,
                stmt_funcs: None,
                non_var_names: Some(&sig_non_var_names),
                ptr_vars: Some(&sig_ptr_alloc),
            }
        };
    }

    let typed_decl_names = collect_typed_decl_names(&sub.decls);
    let mut pending_f77_params: BTreeMap<String, (ConstVal, Span)> = BTreeMap::new();
    let mut decl_types: BTreeMap<String, FType> = BTreeMap::new();
    let mut declared_param_names: BTreeSet<String> = BTreeSet::new();
    let mut attr_shadowed: BTreeSet<String> = BTreeSet::new();
    let mut sig_seen_ptr_alloc: BTreeSet<String> = BTreeSet::new();
    let mut local_type_defs: Vec<DerivedId> = Vec::new();
    macro_rules! seed_sig_header_ret {
        () => {
            if let Some(rname) = sig_result_name
                && let Some(ts) = &sub.return_type
                && !decl_types.contains_key(rname)
            {
                let resolved = {
                    let env = ctx
                        .const_env(&constants, &var_types, &derived_map)
                        .with_implicit(&implicit)
                        .with_proc_scope(sig_pscope!());
                    compute_header_ret_type(
                        ctx,
                        rname,
                        ts,
                        sub.span,
                        &attr_shadowed,
                        param_dims.get(rname).map(Vec::as_slice),
                        param_alloc.contains(rname) || param_ptr.contains(rname),
                        &env,
                    )
                };
                if let Some(ft) = resolved {
                    var_types.insert(String::from(rname), ft);
                } else {
                    var_types.remove(rname);
                }
            }
        };
    }
    macro_rules! shadow_sig_attr {
        ($name:expr, $dims:expr, $is_common:expr, $span:expr) => {{
            let n: &str = $name;
            let ds: &[DimSpec] = $dims;
            let is_common: bool = $is_common;
            if sig_local_type_names.contains(n) || is_non_result_sub(n) {
                if emit_errors {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        $span,
                        format!(
                            "subprogram or derived type `{n}` cannot have variable attributes or storage association"
                        ),
                    ));
                }
            } else {
                let ap = !is_common && (param_alloc.contains(n) || param_ptr.contains(n));
                if !f77_param_names.contains(n) && !declared_param_names.contains(n) {
                    constants.remove(n);
                }
                if !decl_types.contains_key(n) {
                    let keep_header_ret = (sig_result_name == Some(n) && sub.return_type.is_some())
                        .then(|| var_types.get(n).cloned())
                        .flatten();
                    if attr_shadowed.insert(String::from(n)) {
                        shadow_sig_entity!(
                            n,
                            f77_param_names.contains(n) || declared_param_names.contains(n)
                        );
                        if !is_common && sig_seen_ptr_alloc.contains(n) {
                            sig_ptr_alloc.insert(String::from(n));
                        }
                        if let Some(rt) = keep_header_ret {
                            var_types.insert(String::from(n), rt);
                        }
                    }
                    if !ds.is_empty()
                        && let Some(bt) = (sig_result_name == Some(n) && sub.return_type.is_some())
                            .then(|| var_types.get(n).map(|t| t.base))
                            .flatten()
                            .or_else(|| implicit_type_of(&implicit, n))
                    {
                        let env = ctx
                            .const_env(&constants, &var_types, &derived_map)
                            .with_implicit(&implicit)
                            .with_proc_scope(sig_pscope!());
                        if let Some(array) = ctx.resolve_dims(ds, ap, &env) {
                            var_types.insert(
                                String::from(n),
                                FType {
                                    base: bt,
                                    array: Some(array),
                                },
                            );
                        }
                    }
                } else if !declared_param_names.contains(n)
                    && !ds.is_empty()
                    && let Some(cur_ty) = decl_types.get(n).cloned()
                {
                    let env = ctx
                        .const_env(&constants, &var_types, &derived_map)
                        .with_implicit(&implicit)
                        .with_proc_scope(sig_pscope!());
                    if let Some(new_ty) = ctx.try_refine_attr_type(&cur_ty, ds, ap, &env) {
                        decl_types.insert(String::from(n), new_ty.clone());
                        var_types.insert(String::from(n), new_ty);
                    }
                }
                if !f77_param_names.contains(n)
                    && !declared_param_names.contains(n)
                    && !param_intrinsic.contains(n)
                {
                    sig_non_intr.insert(String::from(n));
                }
            }
        }};
    }
    for n in typed_decl_names.iter().chain(f77_param_names.iter()) {
        if !seen_iface_bodies.contains(n) {
            sig_elem_procs.remove(n);
            sig_valid_ifaces.remove(n);
            sig_abstract_ifaces.remove(n);
        }
    }
    let mut local_type_spans: Vec<(DerivedId, Span)> = Vec::new();
    seed_sig_header_ret!();
    for d in &sub.decls {
        match d {
            DeclStmt::TypeDef(td) => {
                if sig_param_names.contains(&td.name)
                    || sig_result_name == Some(td.name.as_str())
                    || is_non_result_sub(&td.name)
                {
                    if emit_errors {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            td.span,
                            format!(
                                "derived type `{}` conflicts with subprogram or dummy/result name",
                                td.name
                            ),
                        ));
                    }
                    continue;
                }
                let Some(&did) = derived_map
                    .get(&td.name)
                    .filter(|id| !local_type_defs.contains(id))
                else {
                    if emit_errors {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            td.span,
                            format!("duplicate declaration for derived type `{}`", td.name),
                        ));
                    }
                    continue;
                };
                populate_derived_type(
                    ctx,
                    did,
                    td,
                    &constants,
                    &var_types,
                    &derived_map,
                    Some(&implicit),
                    sig_pscope!(),
                    emit_errors,
                );
                local_type_defs.push(did);
                local_type_spans.push((did, td.span));
                ctx.types.relayout_derived_group(&local_type_defs);
                seed_sig_header_ret!();
            }
            DeclStmt::Implicit { rules, span } => {
                apply_implicit_rules(
                    ctx,
                    rules,
                    *span,
                    emit_errors,
                    &constants,
                    &var_types,
                    &derived_map,
                    sig_pscope!(),
                    &mut implicit,
                );
                seed_sig_header_ret!();
            }
            DeclStmt::Dimension { items, span }
            | DeclStmt::Allocatable { items, span }
            | DeclStmt::Pointer { items, span }
            | DeclStmt::Target { items, span } => {
                let is_ap = matches!(d, DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. });
                for (n, ds) in items {
                    if emit_errors {
                        check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                    }
                    shadow_sig_attr!(n, ds, false, *span);
                    if is_ap && !sig_local_type_names.contains(n) && !is_non_result_sub(n) {
                        sig_seen_ptr_alloc.insert(n.clone());
                        sig_ptr_alloc.insert(n.clone());
                    }
                }
            }
            DeclStmt::Save { items, span } => {
                for it in items {
                    if let SaveItem::Var(n) = it {
                        shadow_sig_attr!(n, &[], false, *span);
                    }
                }
            }
            DeclStmt::Common { blocks, span } => {
                for blk in blocks {
                    for (n, ds) in &blk.items {
                        if emit_errors && !ds.is_empty() {
                            check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                        }
                        shadow_sig_attr!(n, ds, true, *span);
                    }
                }
            }
            DeclStmt::Equivalence { groups, span } => {
                for grp in groups {
                    for item in grp {
                        if let Some(n) = root_var_name(item) {
                            shadow_sig_attr!(&n, &[], false, *span);
                        }
                    }
                }
            }
            DeclStmt::Data { groups, span } => {
                let mut dnames = BTreeSet::new();
                for grp in groups {
                    collect_data_target_names(&grp.targets, &mut dnames);
                }
                for n in dnames {
                    shadow_sig_attr!(&n, &[], false, *span);
                }
            }
            DeclStmt::Parameter { items, span } => {
                for (n, e) in items {
                    if sig_param_names.contains(n)
                        || sig_result_name == Some(n.as_str())
                        || is_non_result_sub(n)
                        || sig_local_type_names.contains(n)
                        || declared_param_names.contains(n)
                    {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("duplicate or invalid PARAMETER declaration for `{n}`"),
                            ));
                        }
                        continue;
                    }
                    constants.remove(n);
                    var_types.remove(n);
                    if let Some(dt) = decl_types.get(n) {
                        var_types.insert(n.clone(), dt.clone());
                    }
                    if !sig_local_type_names.contains(n) {
                        derived_map.remove(n);
                    }
                    sig_vars.remove(n);
                    sig_ptr_alloc.remove(n);
                    sig_non_intr.insert(n.clone());
                    sig_procs.remove(n);
                    sig_elem_procs.remove(n);
                    sig_valid_ifaces.remove(n);
                    sig_abstract_ifaces.remove(n);
                    sig_ext_names.remove(n);
                    sig_intr_names.remove(n);
                    sig_non_var_names.remove(n);
                    let (raw, mut eff_ty, imp_bt) = {
                        let env = ctx
                            .const_env(&constants, &var_types, &derived_map)
                            .with_implicit(&implicit)
                            .with_proc_scope(sig_pscope!());
                        let raw = eval_const_expr(e, &env);
                        let mut eff_ty = decl_types.get(n).cloned();
                        let imp_bt = implicit_type_of(&implicit, n);
                        if eff_ty.is_none()
                            && !typed_decl_names.contains(n)
                            && let Some(ds) = param_dims.get(n)
                            && !ds.is_empty()
                            && let Some(bt) = imp_bt
                        {
                            let array = ctx.resolve_dims(ds, false, &env);
                            eff_ty = Some(FType { base: bt, array });
                        }
                        (raw, eff_ty, imp_bt)
                    };
                    let mut sink_errs = Vec::new();
                    let err_dst = if emit_errors {
                        &mut ctx.errors
                    } else {
                        &mut sink_errs
                    };
                    if let Some(val) = record_f77_param(
                        n,
                        *span,
                        raw,
                        eff_ty.as_mut(),
                        typed_decl_names.contains(n),
                        imp_bt,
                        &mut pending_f77_params,
                        &ctx.types,
                        err_dst,
                    ) {
                        constants.insert(n.clone(), val);
                        if let Some(ty) = eff_ty {
                            var_types.insert(n.clone(), ty);
                        }
                    } else {
                        constants.remove(n);
                    }
                    declared_param_names.insert(n.clone());
                    seed_sig_header_ret!();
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
                let is_opt = attrs.iter().any(|a| matches!(a, AttrSpec::Optional));
                let is_val = attrs.iter().any(|a| matches!(a, AttrSpec::Value));
                let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                let is_ext = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                let is_intr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                let attr_intent = attrs.iter().find_map(|a| match a {
                    AttrSpec::Intent(i) => Some(*i),
                    _ => None,
                });
                let attr_dims: Option<&[DimSpec]> = attrs.iter().find_map(|a| match a {
                    AttrSpec::Dimension(ds) => Some(ds.as_slice()),
                    _ => None,
                });
                let type_char_len = match ty {
                    TypeSpec::Character { len: Some(cl), .. } => Some(cl.clone()),
                    _ => None,
                };
                let base_ty = {
                    let env = ctx
                        .const_env(&constants, &var_types, &derived_map)
                        .with_implicit(&implicit)
                        .with_proc_scope(sig_pscope!());
                    match ctx.resolve_type_spec(ty, &env, *span) {
                        Ok(bt) => bt,
                        Err(e) => {
                            if emit_errors {
                                ctx.errors.push(e);
                            }
                            BaseType::INT4
                        }
                    }
                };

                for ent in entities {
                    if is_non_result_sub(&ent.name) || sig_local_type_names.contains(&ent.name) {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "local declaration `{}` conflicts with enclosing subprogram or derived type name",
                                    ent.name
                                ),
                            ));
                        }
                        continue;
                    }
                    if decl_types.contains_key(&ent.name)
                        || (sub.return_type.is_some() && sig_result_name == Some(ent.name.as_str()))
                        || ((is_param || !f77_param_names.contains(&ent.name))
                            && declared_param_names.contains(&ent.name))
                    {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("duplicate declaration for `{}`", ent.name),
                            ));
                        }
                        continue;
                    }
                    if is_param
                        && (sig_param_names.contains(&ent.name)
                            || sig_result_name == Some(ent.name.as_str()))
                    {
                        if emit_errors {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "dummy argument or function result `{}` cannot be a PARAMETER",
                                    ent.name
                                ),
                            ));
                        }
                        continue;
                    }
                    if is_alloc {
                        param_alloc.insert(ent.name.clone());
                    }
                    if is_ptr {
                        param_ptr.insert(ent.name.clone());
                    }
                    constants.remove(&ent.name);
                    var_types.remove(&ent.name);
                    derived_map.remove(&ent.name);
                    sig_vars.remove(&ent.name);
                    sig_non_intr.remove(&ent.name);
                    sig_procs.remove(&ent.name);
                    sig_ext_names.remove(&ent.name);
                    sig_intr_names.remove(&ent.name);
                    sig_non_var_names.remove(&ent.name);
                    if !seen_iface_bodies.contains(&ent.name) {
                        sig_elem_procs.remove(&ent.name);
                        sig_valid_ifaces.remove(&ent.name);
                        sig_abstract_ifaces.remove(&ent.name);
                    }
                    sig_ptr_alloc.remove(&ent.name);
                    if is_opt {
                        param_optional.insert(ent.name.clone());
                    }
                    if is_val {
                        param_value.insert(ent.name.clone());
                    }
                    if is_save {
                        param_save.insert(ent.name.clone());
                    }
                    if is_target {
                        param_target.insert(ent.name.clone());
                    }
                    if is_ext {
                        param_external.insert(ent.name.clone());
                        param_external_attr.insert(ent.name.clone());
                    }
                    if is_intr {
                        param_intrinsic.insert(ent.name.clone());
                    }
                    if let Some(i) = attr_intent {
                        param_intents.insert(ent.name.clone(), i);
                    }
                    let ds_slice = if !ent.dims.is_empty() {
                        param_dims.insert(ent.name.clone(), ent.dims.clone());
                        ent.dims.as_slice()
                    } else if let Some(ad) = attr_dims {
                        param_dims.insert(ent.name.clone(), ad.to_vec());
                        ad
                    } else if let Some(ed) = param_dims.get(&ent.name) {
                        ed.as_slice()
                    } else {
                        &[]
                    };
                    if emit_errors {
                        let own_dims = if !ent.dims.is_empty() {
                            ent.dims.as_slice()
                        } else {
                            attr_dims.unwrap_or(&[])
                        };
                        check_self_spec_refs(
                            &ent.name,
                            Some(ty),
                            ent.char_len.as_ref(),
                            own_dims,
                            ent.span,
                            &mut ctx.errors,
                        );
                    }
                    let (eb, array, cl_errs) = {
                        let env = ctx
                            .const_env(&constants, &var_types, &derived_map)
                            .with_implicit(&implicit)
                            .with_proc_scope(sig_pscope!());
                        let mut cl_errs = Vec::new();
                        let mut eb = base_ty;
                        if let Some(cl) = &ent.char_len {
                            eb = resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs);
                            param_char_lens.insert(ent.name.clone(), cl.clone());
                        } else if let Some(cl) = &type_char_len {
                            param_char_lens.insert(ent.name.clone(), cl.clone());
                        }
                        let eff_ap =
                            param_alloc.contains(&ent.name) || param_ptr.contains(&ent.name);
                        let array = ctx.resolve_dims(ds_slice, eff_ap, &env);
                        (eb, array, cl_errs)
                    };
                    if emit_errors {
                        ctx.errors.extend(cl_errs);
                        let eff_ext = is_ext || param_external_attr.contains(&ent.name);
                        let eff_intr = is_intr || param_intrinsic.contains(&ent.name);
                        if (eff_ext || eff_intr)
                            && matches!(eb, BaseType::Character(CharLen::Deferred))
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "EXTERNAL/INTRINSIC function `{}` cannot have deferred CHARACTER length",
                                    ent.name
                                ),
                            ));
                        }
                    }
                    let mut ftype = FType { base: eb, array };
                    var_types.insert(ent.name.clone(), ftype.clone());
                    if is_param || f77_param_names.contains(&ent.name) {
                        sig_non_intr.insert(ent.name.clone());
                    } else if is_alloc || is_ptr || sig_seen_ptr_alloc.contains(&ent.name) {
                        sig_seen_ptr_alloc.insert(ent.name.clone());
                        sig_ptr_alloc.insert(ent.name.clone());
                    }
                    if is_param {
                        declared_param_names.insert(ent.name.clone());
                        let raw = {
                            let env = ctx
                                .const_env(&constants, &var_types, &derived_map)
                                .with_implicit(&implicit)
                                .with_proc_scope(sig_pscope!());
                            match &ent.init {
                                Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                                Some(EntityInit::DataVals(dv)) => eval_data_vals_const(dv, &env),
                                _ => None,
                            }
                        };
                        let mut sink_errs = Vec::new();
                        let err_dst = if emit_errors {
                            &mut ctx.errors
                        } else {
                            &mut sink_errs
                        };
                        if let Some(coerced) = finalize_parameter_const(
                            &ent.name,
                            ent.span,
                            raw,
                            Some(&mut ftype),
                            None,
                            &ctx.types,
                            err_dst,
                        ) {
                            constants.insert(ent.name.clone(), coerced);
                        } else {
                            constants.remove(&ent.name);
                        }
                    } else if f77_param_names.contains(&ent.name) {
                        let mut sink_errs = Vec::new();
                        let err_dst = if emit_errors {
                            &mut ctx.errors
                        } else {
                            &mut sink_errs
                        };
                        if let Some(coerced) = finalize_pending_f77_param(
                            &ent.name,
                            &mut ftype,
                            &mut pending_f77_params,
                            &ctx.types,
                            err_dst,
                        ) {
                            constants.insert(ent.name.clone(), coerced);
                        } else {
                            constants.remove(&ent.name);
                        }
                    } else {
                        constants.remove(&ent.name);
                    }
                    if !is_ext
                        && !is_intr
                        && !is_param
                        && !f77_param_names.contains(&ent.name)
                        && !param_external_attr.contains(&ent.name)
                        && !param_intrinsic.contains(&ent.name)
                        && (sig_param_names.contains(&ent.name)
                            || sig_result_name == Some(ent.name.as_str())
                            || is_alloc
                            || is_ptr
                            || is_save
                            || is_target
                            || param_alloc.contains(&ent.name)
                            || param_ptr.contains(&ent.name)
                            || param_save.contains(&ent.name)
                            || param_target.contains(&ent.name)
                            || ent.init.is_some())
                    {
                        sig_non_intr.insert(ent.name.clone());
                    }
                    var_types.insert(ent.name.clone(), ftype.clone());
                    decl_types.insert(ent.name.clone(), ftype);
                    seed_sig_header_ret!();
                }
            }
            DeclStmt::Procedure {
                ret_type,
                attrs,
                entities,
                span,
                ..
            } => {
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                for ent in entities {
                    if param_proc_decl.contains(&ent.name)
                        && (is_ptr || sig_seen_ptr_alloc.contains(&ent.name))
                    {
                        sig_seen_ptr_alloc.insert(ent.name.clone());
                        sig_ptr_alloc.insert(ent.name.clone());
                    }
                }
                if emit_errors && let Some(ts) = ret_type {
                    let env = ctx
                        .const_env(&constants, &var_types, &derived_map)
                        .with_implicit(&implicit)
                        .with_proc_scope(sig_pscope!());
                    match ctx.resolve_type_spec(ts, &env, *span) {
                        Ok(BaseType::Character(CharLen::Deferred)) => {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                String::from(
                                    "PROCEDURE declaration cannot have deferred CHARACTER length",
                                ),
                            ));
                        }
                        Ok(_) => {}
                        Err(e) => ctx.errors.push(e),
                    }
                }
            }
            _ => {}
        }
    }
    if emit_errors {
        check_derived_group_layout(ctx, &local_type_spans);
        propagate_proc_hints(
            &sub.decls,
            &mut sig_elem_procs,
            &mut sig_valid_ifaces,
            &param_ptr,
            &sig_param_names,
            Some(&param_proc_decl),
        );
        for d in &sub.decls {
            if let DeclStmt::Procedure {
                interface: Some(iname),
                attrs,
                entities,
                span,
                ..
            } = d
            {
                if !sig_valid_ifaces.contains(iname) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        format!("unknown or implicit PROCEDURE interface `{iname}`"),
                    ));
                } else if sig_elem_procs.contains(iname) {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    for ent in entities {
                        let eff_ptr = is_ptr || param_ptr.contains(&ent.name);
                        let is_dummy = sig_param_names.contains(&ent.name);
                        if eff_ptr || is_dummy {
                            let role = if eff_ptr {
                                "procedure pointer"
                            } else {
                                "dummy procedure"
                            };
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("{role} `{}` cannot have an ELEMENTAL interface", ent.name),
                            ));
                        }
                    }
                }
            }
        }
        let mut local_iface_sigs: BTreeMap<String, ModuleProcSig> = sig_procs.clone();
        let mut sig_explicit_map: BTreeMap<String, ModuleProcSig> = sig_procs
            .iter()
            .filter(|(_, s)| s.has_explicit_interface && !s.is_abstract)
            .map(|(k, s)| (k.clone(), s.clone()))
            .collect();
        for d in &sub.decls {
            if let DeclStmt::Interface(ib) = d {
                for b in &ib.bodies {
                    if seen_iface_bodies.contains(&b.name) {
                        let mut bsig = compute_subprogram_sig_with_host(
                            ctx,
                            b,
                            enclosing_module,
                            Some((&constants, &derived_map, &var_types, &sig_ptr_alloc)),
                            None,
                            None,
                            None,
                            None,
                            false,
                            false,
                            &b.name,
                        );
                        bsig.is_abstract = ib.is_abstract;
                        local_iface_sigs.insert(b.name.clone(), bsig.clone());
                        if !ib.is_abstract && !sig_param_names.contains(&b.name) {
                            sig_explicit_map.insert(b.name.clone(), bsig);
                        }
                    }
                }
            }
        }
        loop {
            let mut changed = false;
            for d in &sub.decls {
                if let DeclStmt::Procedure {
                    interface: Some(iname),
                    attrs,
                    entities,
                    ..
                } = d
                    && sig_valid_ifaces.contains(iname)
                    && let Some(base_sig) = local_iface_sigs.get(iname).cloned()
                {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    for ent in entities {
                        if param_proc_decl.contains(&ent.name)
                            && !local_iface_sigs.contains_key(&ent.name)
                        {
                            let eff_ptr = is_ptr || param_ptr.contains(&ent.name);
                            let is_dummy = sig_param_names.contains(&ent.name);
                            if let Some(psig) = bind_procedure_decl_sig(
                                &ent.name,
                                eff_ptr,
                                eff_ptr || is_dummy,
                                &None,
                                Some(&base_sig),
                                None,
                            ) {
                                local_iface_sigs.insert(ent.name.clone(), psig.clone());
                                if !eff_ptr && !is_dummy {
                                    sig_explicit_map.insert(ent.name.clone(), psig);
                                }
                                changed = true;
                            }
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let mut sig_explicit_names: BTreeSet<String> = sig_explicit_map.keys().cloned().collect();
        for d in &sub.decls {
            if let DeclStmt::Procedure {
                interface: Some(iname),
                attrs,
                entities,
                ..
            } = d
                && sig_valid_ifaces.contains(iname)
            {
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                for ent in entities {
                    if !is_ptr
                        && !param_ptr.contains(&ent.name)
                        && !sig_param_names.contains(&ent.name)
                        && param_proc_decl.contains(&ent.name)
                    {
                        sig_explicit_names.insert(ent.name.clone());
                    }
                }
            }
        }
        for d in &sub.decls {
            if let DeclStmt::Interface(ib) = d
                && !ib.is_abstract
                && let Some(spec) = &ib.spec
            {
                let mut members: Vec<ModuleProcSig> = Vec::new();
                for b in &ib.bodies {
                    if let Some(bsig) = local_iface_sigs.get(&b.name) {
                        members.push(bsig.clone());
                    }
                }
                for mp in &ib.module_procedures {
                    let is_ptr = param_ptr.contains(mp)
                        || sig_vars
                            .get(mp)
                            .is_some_and(|mv| mv.ty.base == BaseType::Procedure && mv.is_pointer);
                    if sig_param_names.contains(mp) || is_ptr {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ib.span,
                            format!(
                                "dummy procedure or procedure pointer `{mp}` cannot appear in generic INTERFACE"
                            ),
                        ));
                    } else if let Some(msig) = sig_explicit_map.get(mp) {
                        members.push(msig.clone());
                    } else if !sig_explicit_names.contains(mp) {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ib.span,
                            format!(
                                "generic INTERFACE member `{mp}` must be a visible non-abstract procedure with an explicit interface"
                            ),
                        ));
                    }
                }
                match spec {
                    GenericSpec::Name(gname) => {
                        if sig_param_names.contains(gname)
                            || gname == &sub.name
                            || sig_result_name == Some(gname.as_str())
                            || declared_param_names.contains(gname)
                            || f77_param_names.contains(gname)
                            || (param_proc_decl.contains(gname) && param_ptr.contains(gname))
                            || (decl_types.contains_key(gname)
                                && !param_external_attr.contains(gname)
                                && !param_intrinsic.contains(gname))
                            || ((seen_iface_bodies.contains(gname) || use_imported.contains(gname))
                                && sig_abstract_ifaces.contains(gname))
                            || attr_shadowed.contains(gname)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ib.span,
                                format!(
                                    "generic INTERFACE `{gname}` conflicts with local entity or ABSTRACT INTERFACE"
                                ),
                            ));
                        }
                    }
                    GenericSpec::Operator(op) => {
                        let _ = filter_operator_members(op, members, ib.span, &mut ctx.errors);
                    }
                    GenericSpec::Assignment => {
                        let _ = filter_assignment_members(members, ib.span, &mut ctx.errors);
                    }
                }
            }
        }
    }

    // Implicit F77 dummy procedures: a plain scalar dummy invoked via `CALL p(...)` or `p(...)`.
    if !sub.body.is_empty() && !sig_param_names.is_empty() {
        let (called_sub, called_fn, assigned) =
            collect_implicit_dummy_procs(&sub.body, &sig_param_names);
        for pname in &sig_param_names {
            if param_external.contains(pname)
                || param_alloc.contains(pname)
                || param_ptr.contains(pname)
                || param_value.contains(pname)
                || param_intents.contains_key(pname)
                || param_dims.contains_key(pname)
            {
                continue;
            }
            let decl_ty = decl_types.get(pname);
            if (called_sub.contains(pname) && decl_ty.is_none())
                || (called_fn.contains(pname)
                    && !assigned.contains(pname)
                    && decl_ty.is_none_or(|t| t.is_scalar() && !t.base.is_character()))
            {
                param_external.insert(pname.clone());
            }
        }
    }

    // Build parameter list.
    let mut params = Vec::with_capacity(sub.params.len());
    let mut seen_params: BTreeSet<&str> = BTreeSet::new();
    for dp in &sub.params {
        match dp {
            DummyParam::AltReturn => {
                if emit_errors && sub.kind != SubprogramKind::Subroutine {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        String::from("alternate-return dummy '*' is only valid in a SUBROUTINE"),
                    ));
                }
                params.push(ParamSig {
                    name: String::from("*"),
                    ty: FType::scalar(BaseType::INT4),
                    intent: None,
                    is_optional: false,
                    is_value: false,
                    is_allocatable: false,
                    is_pointer: false,
                    is_alt_return: true,
                });
            }
            DummyParam::Name(pname) => {
                if emit_errors && !seen_params.insert(pname.as_str()) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!("duplicate dummy argument `{pname}`"),
                    ));
                }
                if emit_errors
                    && pname == &sub.name
                    && (sub.kind == SubprogramKind::Subroutine || sub.result_name.is_some())
                {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!("dummy argument `{pname}` conflicts with subprogram name"),
                    ));
                }
                let is_alloc = param_alloc.contains(pname);
                let is_ptr = param_ptr.contains(pname);
                let is_val = param_value.contains(pname);
                let intent = param_intents.get(pname).copied();
                let ty = if param_external.contains(pname) {
                    FType::scalar(BaseType::Procedure)
                } else {
                    let mut ft = if let Some(ft) = decl_types.get(pname) {
                        ft.clone()
                    } else {
                        let base = match implicit_type_of(&implicit, pname) {
                            Some(b) => b,
                            None => {
                                if emit_errors {
                                    ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        sub.span,
                                        format!(
                                            "undeclared dummy argument `{pname}` (IMPLICIT NONE is active)"
                                        ),
                                    ));
                                }
                                BaseType::Real(ctx.opts.default_real_kind)
                            }
                        };
                        FType::scalar(base)
                    };
                    if ft.array.is_none()
                        && let Some(ds) = param_dims.get(pname)
                        && !ds.is_empty()
                    {
                        let env = ctx
                            .const_env(&constants, &var_types, &derived_map)
                            .with_implicit(&implicit)
                            .with_proc_scope(sig_pscope!());
                        ft.array = ctx.resolve_dims(ds, is_alloc || is_ptr, &env);
                    }
                    ft
                };
                if emit_errors {
                    let raw_ds = param_dims.get(pname).map(Vec::as_slice).unwrap_or(&[]);
                    validate_decl_storage_type(
                        pname,
                        &ty,
                        raw_ds,
                        is_alloc,
                        is_ptr,
                        is_val,
                        DeclRole::DummyParam,
                        sub.span,
                        &mut ctx.errors,
                    );
                    if is_val && matches!(intent, Some(IntentKind::Out | IntentKind::InOut)) {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sub.span,
                            format!(
                                "VALUE dummy `{pname}` cannot have INTENT(OUT) or INTENT(INOUT)"
                            ),
                        ));
                    }
                }
                params.push(ParamSig {
                    name: pname.clone(),
                    ty,
                    intent,
                    is_optional: param_optional.contains(pname),
                    is_value: is_val,
                    is_allocatable: is_alloc,
                    is_pointer: is_ptr,
                    is_alt_return: false,
                });
            }
        }
    }

    // Return type.
    let ret_type = if sub.kind == SubprogramKind::Subroutine {
        FType::scalar(BaseType::Void)
    } else {
        let rname = sub.result_name.as_deref().unwrap_or(&sub.name);
        if emit_errors && seen_params.contains(rname) {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!("function result `{rname}` cannot also be a dummy argument"),
            ));
        }
        if emit_errors && param_external.contains(rname) && !param_ptr.contains(rname) {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!("function result `{rname}` cannot be a non-POINTER PROCEDURE/EXTERNAL"),
            ));
        }
        let mut rty = if param_ptr.contains(rname) && param_proc_decl.contains(rname) {
            FType::scalar(BaseType::Procedure)
        } else if let Some(ft) = decl_types.get(rname) {
            ft.clone()
        } else if let Some(ts) = &sub.return_type {
            if emit_errors {
                check_self_spec_refs(rname, Some(ts), None, &[], sub.span, &mut ctx.errors);
            }
            if let TypeSpec::Character { len: Some(cl), .. } = ts {
                param_char_lens.insert(String::from(rname), cl.clone());
            }
            let res = {
                let env = ctx
                    .const_env(&constants, &var_types, &derived_map)
                    .with_implicit(&implicit)
                    .with_proc_scope(sig_pscope!());
                ctx.resolve_type_spec(ts, &env, sub.span)
            };
            let base = match res {
                Ok(b) => b,
                Err(e) => {
                    if emit_errors {
                        ctx.errors.push(e);
                    }
                    BaseType::Real(ctx.opts.default_real_kind)
                }
            };
            FType::scalar(base)
        } else {
            let base = match implicit_type_of(&implicit, rname) {
                Some(b) => b,
                None => {
                    if emit_errors
                        && !param_external.contains(rname)
                        && !param_intrinsic.contains(rname)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sub.span,
                            format!(
                                "undeclared function result `{rname}` (IMPLICIT NONE is active)"
                            ),
                        ));
                    }
                    BaseType::Real(ctx.opts.default_real_kind)
                }
            };
            FType::scalar(base)
        };
        if rty.array.is_none()
            && let Some(ds) = param_dims.get(rname)
            && !ds.is_empty()
        {
            let env = ctx
                .const_env(&constants, &var_types, &derived_map)
                .with_implicit(&implicit)
                .with_proc_scope(sig_pscope!());
            let eff_ap = param_alloc.contains(rname) || param_ptr.contains(rname);
            rty.array = ctx.resolve_dims(ds, eff_ap, &env);
        }
        rty
    };

    if emit_errors {
        let sig_rname = (sub.kind == SubprogramKind::Function)
            .then(|| sub.result_name.as_deref().unwrap_or(&sub.name));
        for ename in &param_external_attr {
            if param_alloc.contains(ename)
                || param_ptr.contains(ename)
                || param_dims.contains_key(ename)
                || param_save.contains(ename)
                || param_target.contains(ename)
                || param_proc_decl.contains(ename)
                || sig_local_type_names.contains(ename)
                || f77_param_names.contains(ename)
                || declared_param_names.contains(ename)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "EXTERNAL procedure `{ename}` cannot have array, ALLOCATABLE, POINTER, SAVE, TARGET, PROCEDURE, derived type, or PARAMETER attributes"
                    ),
                ));
            }
        }
        for pname in &param_proc_decl {
            if decl_types.contains_key(pname)
                || sig_local_type_names.contains(pname)
                || f77_param_names.contains(pname)
                || declared_param_names.contains(pname)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "PROCEDURE/INTERFACE entity `{pname}` conflicts with type, derived type, or PARAMETER declaration of the same name"
                    ),
                ));
            }
            if param_alloc.contains(pname) || param_dims.contains_key(pname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "PROCEDURE/INTERFACE entity `{pname}` cannot be an array or ALLOCATABLE"
                    ),
                ));
            }
            if !param_ptr.contains(pname)
                && (param_save.contains(pname) || param_target.contains(pname))
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "non-POINTER PROCEDURE `{pname}` cannot have SAVE or TARGET attributes"
                    ),
                ));
            }
        }
        for bname in &seen_iface_bodies {
            if param_ptr.contains(bname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("INTERFACE body `{bname}` cannot have POINTER attribute"),
                ));
            }
            if !param_proc_decl.contains(bname)
                && (decl_types.contains_key(bname)
                    || sig_local_type_names.contains(bname)
                    || f77_param_names.contains(bname)
                    || declared_param_names.contains(bname)
                    || param_external_attr.contains(bname)
                    || param_intrinsic.contains(bname)
                    || param_alloc.contains(bname)
                    || param_dims.contains_key(bname)
                    || param_save.contains(bname)
                    || param_target.contains(bname))
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "ABSTRACT INTERFACE body `{bname}` conflicts with type, attribute, EXTERNAL, or INTRINSIC declaration"
                    ),
                ));
            }
        }
        for pname in &param_ptr {
            if param_target.contains(pname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("`{pname}` cannot have both POINTER and TARGET attributes"),
                ));
            }
        }
        for sname in &param_save {
            if sig_param_names.contains(sname) || sig_rname == Some(sname.as_str()) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "dummy argument or function result `{sname}` cannot have SAVE attribute"
                    ),
                ));
            }
        }
        for iname in &param_intrinsic {
            if param_external_attr.contains(iname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("`{iname}` cannot have both EXTERNAL and INTRINSIC attributes"),
                ));
            }
            if sig_param_names.contains(iname) || sig_rname == Some(iname.as_str()) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "dummy argument or function result `{iname}` cannot have INTRINSIC attribute"
                    ),
                ));
            }
            if param_alloc.contains(iname)
                || param_ptr.contains(iname)
                || param_dims.contains_key(iname)
                || param_save.contains(iname)
                || param_target.contains(iname)
                || param_proc_decl.contains(iname)
                || sig_local_type_names.contains(iname)
                || f77_param_names.contains(iname)
                || declared_param_names.contains(iname)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "INTRINSIC procedure `{iname}` cannot have array, ALLOCATABLE, POINTER, SAVE, TARGET, PROCEDURE, derived type, or PARAMETER attributes"
                    ),
                ));
            }
        }
        for aname in param_optional
            .iter()
            .chain(param_value.iter())
            .chain(param_intents.keys())
        {
            if !sig_param_names.contains(aname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "INTENT, OPTIONAL, and VALUE attributes on `{aname}` are only allowed on dummy arguments"
                    ),
                ));
            }
        }
    }

    let (ret_is_pointer, ret_is_allocatable) = if sub.kind == SubprogramKind::Function {
        let rname = sub.result_name.as_deref().unwrap_or(&sub.name);
        (param_ptr.contains(rname), param_alloc.contains(rname))
    } else {
        (false, false)
    };
    if emit_errors && sub.kind == SubprogramKind::Function {
        let rname = sub.result_name.as_deref().unwrap_or(&sub.name);
        let raw_ds = param_dims.get(rname).map(Vec::as_slice).unwrap_or(&[]);
        validate_decl_storage_type(
            rname,
            &ret_type,
            raw_ds,
            ret_is_allocatable,
            ret_is_pointer,
            false,
            DeclRole::FuncResult,
            sub.span,
            &mut ctx.errors,
        );
    }

    let mut iface_names: BTreeSet<&str> = sub
        .params
        .iter()
        .filter_map(|dp| match dp {
            DummyParam::Name(n) => Some(n.as_str()),
            DummyParam::AltReturn => None,
        })
        .collect();
    if sub.kind == SubprogramKind::Function {
        iface_names.insert(sub.result_name.as_deref().unwrap_or(&sub.name));
    }
    let proc_iface_names: BTreeSet<&str> = params
        .iter()
        .filter(|p| p.ty.base == BaseType::Procedure)
        .map(|p| p.name.as_str())
        .chain(
            (sub.kind == SubprogramKind::Function && ret_type.base == BaseType::Procedure)
                .then(|| sub.result_name.as_deref().unwrap_or(&sub.name)),
        )
        .collect();
    param_dims
        .retain(|k, _| iface_names.contains(k.as_str()) && !proc_iface_names.contains(k.as_str()));
    param_char_lens
        .retain(|k, _| iface_names.contains(k.as_str()) && !proc_iface_names.contains(k.as_str()));

    if sub.is_elemental && emit_errors {
        for p in &params {
            if p.is_alt_return
                || p.ty.is_array()
                || p.is_allocatable
                || p.is_pointer
                || p.ty.base == BaseType::Procedure
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "ELEMENTAL procedure `{}` dummy argument `{}` must be a scalar non-ALLOCATABLE non-POINTER data object",
                        sub.name, p.name
                    ),
                ));
            }
        }
        if sub.kind == SubprogramKind::Function
            && (ret_type.is_array() || ret_is_allocatable || ret_is_pointer)
        {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!(
                    "ELEMENTAL function `{}` result must be scalar, non-ALLOCATABLE, and non-POINTER",
                    sub.name
                ),
            ));
        }
    }

    ModuleProcSig {
        name: sub.name.clone(),
        link_name: String::from(link_name),
        kind: sub.kind,
        result_name: sub.result_name.clone(),
        ret_type,
        params,
        is_elemental: sub.is_elemental,
        bind_c: sub.bind_c.is_some(),
        has_explicit_interface: true,
        is_same_file_implicit: false,
        is_abstract: false,
        is_separate_iface: false,
        ret_is_pointer,
        ret_is_allocatable,
        proc_id: None,
        param_dim_specs: param_dims,
        param_char_lens,
    }
}

pub(crate) fn default_implicit_table(int_kind: u8, real_kind: u8) -> BTreeMap<u8, BaseType> {
    let mut map = BTreeMap::new();
    for c in b'a'..=b'z' {
        let bt = if (b'i'..=b'n').contains(&c) {
            BaseType::Integer(int_kind)
        } else {
            BaseType::Real(real_kind)
        };
        map.insert(c, bt);
    }
    map
}

pub(crate) fn implicit_type_of(table: &BTreeMap<u8, BaseType>, name: &str) -> Option<BaseType> {
    let first = name.as_bytes().first()?.to_ascii_lowercase();
    table.get(&first).copied()
}

/// Saved outer lexical bindings restored on exit from `BLOCK`.
type ShadowedBindings = BTreeMap<String, (Option<LocalId>, Option<FType>, Option<ConstVal>)>;

/// Saved outer lexical bindings restored on exit from `DO CONCURRENT`, `FORALL`, or implied-DO.
struct SavedConstructVar {
    local_id: Option<LocalId>,
    var_type: Option<FType>,
    const_val: Option<ConstVal>,
    stmt_func: Option<StmtFuncDef>,
    derived_id: Option<DerivedId>,
    external_name: Option<ExternalNameInfo>,
    intrinsic_name: Option<String>,
    visible_proc: Option<ModuleProcSig>,
    generics: Option<Vec<ModuleProcSig>>,
    mod_var: Option<ModuleVarSig>,
    was_non_intr: bool,
    was_shadowed_host: bool,
    was_const_non_var: bool,
    was_const_ptr_alloc: bool,
}

type ConstructVarShadow = BTreeMap<String, SavedConstructVar>;

macro_rules! proc_scope {
    ($s:expr) => {
        ConstProcScope {
            external_names: Some(&$s.external_names),
            intrinsic_names: Some(&$s.intrinsic_names),
            procs: Some(&$s.visible_procs),
            vars: Some(&$s.mod_vars),
            non_intr_names: Some(&$s.non_intr_entities),
            extra_non_intr: (!$s.const_extra_non_intr.is_empty())
                .then_some(&$s.const_extra_non_intr),
            extra_intr: (!$s.const_extra_intr.is_empty()).then_some(&$s.const_extra_intr),
            generics: Some(&$s.generics),
            stmt_funcs: Some(&$s.stmt_funcs),
            non_var_names: (!$s.const_non_var_names.is_empty()).then_some(&$s.const_non_var_names),
            ptr_vars: Some(&$s.const_ptr_alloc_vars),
        }
    };
}

/// Active DO-loop entry for resolving `EXIT` and `CYCLE`.
struct ActiveLoop {
    id: u32,
    construct_name: Option<String>,
    is_block: bool,
}

/// Sentinel `LocalId` base reserved for pre-lowered statement function formal parameters.
const STMT_FN_PARAM_BASE: u32 = 0x8000_0000;

/// Pre-lowered statement function definition `f(x, y) = expr`.
#[derive(Clone)]
pub(crate) struct StmtFuncDef {
    param_types: Vec<BaseType>,
    body: HirExpr,
}

/// Semantic analyzer for one procedure, main program, or `BLOCK DATA`.
pub(crate) struct ProcAnalyzer<'a, 'h, 'hv> {
    ctx: &'a mut SemaCtx,
    proc_id: ProcId,
    proc_name: String,
    proc_link_name: String,
    proc_kind: SubprogramKind,
    is_elemental: bool,
    result_name: Option<String>,
    enclosing_module: Option<String>,
    host: Option<&'h mut HostView<'hv>>,

    implicit: BTreeMap<u8, BaseType>,
    save_all: bool,
    saved_vars: BTreeSet<String>,

    constants: BTreeMap<String, ConstVal>,
    derived_map: BTreeMap<String, DerivedId>,
    mod_vars: BTreeMap<String, ModuleVarSig>,
    visible_procs: BTreeMap<String, ModuleProcSig>,
    generics: BTreeMap<String, Vec<ModuleProcSig>>,
    operators: BTreeMap<String, Vec<ModuleProcSig>>,
    assignments: Vec<ModuleProcSig>,

    locals: Vec<HirLocal>,
    local_map: BTreeMap<String, LocalId>,
    result_local: Option<LocalId>,
    optional_param_lids: BTreeSet<LocalId>,
    intent_in_lids: BTreeSet<LocalId>,
    active_do_lids: BTreeSet<LocalId>,
    captured_host_locals: BTreeMap<LocalId, LocalId>,
    var_types: BTreeMap<String, FType>,
    dim_specs_map: BTreeMap<String, Vec<DimSpec>>,
    char_len_specs_map: BTreeMap<String, CharLenSpec>,
    init_exprs_map: BTreeMap<String, EntityInit>,

    external_names: BTreeMap<String, ExternalNameInfo>,
    intrinsic_names: BTreeMap<String, String>,
    non_intr_entities: BTreeSet<String>,
    const_extra_non_intr: BTreeSet<String>,
    const_extra_intr: BTreeSet<String>,
    const_non_var_names: BTreeSet<String>,
    const_ptr_alloc_vars: BTreeSet<String>,
    shadowed_host_names: BTreeSet<String>,
    use_imported_names: BTreeSet<String>,
    stmt_funcs: BTreeMap<String, StmtFuncDef>,
    expanding_stmt_fns: BTreeSet<String>,
    stmt_fn_expansions: usize,
    stmt_fn_node_budget: usize,
    assigned_vars: BTreeSet<String>,

    formats: BTreeMap<u32, String>,
    namelists: BTreeMap<String, Vec<String>>,
    equiv_groups: Vec<HirEquivGroup>,
    loop_stack: Vec<ActiveLoop>,
    next_loop_id: u32,
}

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub fn analyze_main_program(ctx: &'a mut SemaCtx, main: &MainProgram, pid: ProcId) {
        let mut pa = Self::new(
            ctx,
            pid,
            main.name
                .clone()
                .unwrap_or_else(|| String::from("__fortran_main")),
            String::from("__fortran_main"),
            SubprogramKind::Subroutine,
            false,
            None,
            None,
            None,
        );
        pa.process_unit(
            &main.uses,
            &main.decls,
            &[],
            None,
            &main.body,
            &main.contains,
            None,
        );
    }

    pub fn analyze_subprogram(
        ctx: &'a mut SemaCtx,
        sub: &Subprogram,
        enclosing_module: Option<&str>,
        host: Option<&'h mut HostView<'hv>>,
        pid: ProcId,
    ) {
        let link = ctx.procs[pid.0 as usize].link_name.clone();
        let inherited = if sub.is_separate_module_proc {
            enclosing_module
                .and_then(|mn| ctx.modules.get(mn))
                .and_then(|m| m.procs.get(&sub.name))
                .cloned()
        } else {
            None
        };
        let proc_kind = inherited.as_ref().map_or(sub.kind, |s| s.kind);
        let res_name = inherited
            .as_ref()
            .and_then(|s| s.result_name.clone())
            .or_else(|| sub.result_name.clone());
        let is_elem = inherited
            .as_ref()
            .map_or(sub.is_elemental, |s| s.is_elemental);
        let mut pa = Self::new(
            ctx,
            pid,
            sub.name.clone(),
            link,
            proc_kind,
            is_elem,
            res_name,
            enclosing_module.map(String::from),
            host,
        );
        let inherited_params: Vec<DummyParam>;
        let eff_params: &[DummyParam] = if let Some(ref isig) = inherited {
            inherited_params = isig
                .params
                .iter()
                .map(|p| {
                    if p.is_alt_return {
                        DummyParam::AltReturn
                    } else {
                        DummyParam::Name(p.name.clone())
                    }
                })
                .collect();
            &inherited_params
        } else {
            &sub.params
        };
        pa.process_unit(
            &sub.uses,
            &sub.decls,
            eff_params,
            sub.return_type.as_ref(),
            &sub.body,
            &sub.contains,
            inherited.as_ref(),
        );
    }

    pub fn analyze_block_data(ctx: &'a mut SemaCtx, bd: &BlockDataUnit, pid: ProcId) {
        let link = ctx.procs[pid.0 as usize].link_name.clone();
        let mut pa = Self::new(
            ctx,
            pid,
            bd.name
                .clone()
                .unwrap_or_else(|| String::from("__block_data")),
            link,
            SubprogramKind::Subroutine,
            false,
            None,
            None,
            None,
        );
        pa.process_unit(&bd.uses, &bd.decls, &[], None, &[], &[], None);
    }

    #[allow(clippy::too_many_arguments)]
    fn new(
        ctx: &'a mut SemaCtx,
        proc_id: ProcId,
        proc_name: String,
        proc_link_name: String,
        proc_kind: SubprogramKind,
        is_elemental: bool,
        result_name: Option<String>,
        enclosing_module: Option<String>,
        host: Option<&'h mut HostView<'hv>>,
    ) -> Self {
        // Inherit IMPLICIT / IMPLICIT NONE from host procedure or enclosing module (ISO 1539 5.3).
        let implicit = if let Some(h) = host.as_deref() {
            h.host_implicit.clone()
        } else if let Some(ref mname) = enclosing_module
            && let Some(m) = ctx.modules.get(mname)
        {
            m.implicit_rules.clone()
        } else if ctx.opts.implicit_none {
            BTreeMap::new()
        } else {
            default_implicit_table(ctx.opts.default_int_kind, ctx.opts.default_real_kind)
        };
        let mut const_ptr_alloc_vars = BTreeSet::new();
        if let Some(h) = host.as_deref() {
            for (k, &lid) in h.host_local_map {
                let hl = &h.host_locals[lid.0 as usize];
                if hl.is_pointer || hl.is_allocatable {
                    const_ptr_alloc_vars.insert(k.clone());
                }
            }
        }
        Self {
            ctx,
            proc_id,
            proc_name,
            proc_link_name,
            proc_kind,
            is_elemental,
            result_name,
            enclosing_module,
            host,
            implicit,
            save_all: false,
            saved_vars: BTreeSet::new(),
            constants: BTreeMap::new(),
            derived_map: BTreeMap::new(),
            mod_vars: BTreeMap::new(),
            visible_procs: BTreeMap::new(),
            generics: BTreeMap::new(),
            operators: BTreeMap::new(),
            assignments: Vec::new(),
            locals: Vec::new(),
            local_map: BTreeMap::new(),
            result_local: None,
            optional_param_lids: BTreeSet::new(),
            intent_in_lids: BTreeSet::new(),
            active_do_lids: BTreeSet::new(),
            captured_host_locals: BTreeMap::new(),
            var_types: BTreeMap::new(),
            dim_specs_map: BTreeMap::new(),
            char_len_specs_map: BTreeMap::new(),
            init_exprs_map: BTreeMap::new(),
            external_names: BTreeMap::new(),
            intrinsic_names: BTreeMap::new(),
            non_intr_entities: BTreeSet::new(),
            const_extra_non_intr: BTreeSet::new(),
            const_extra_intr: BTreeSet::new(),
            const_non_var_names: BTreeSet::new(),
            const_ptr_alloc_vars,
            shadowed_host_names: BTreeSet::new(),
            use_imported_names: BTreeSet::new(),
            stmt_funcs: BTreeMap::new(),
            expanding_stmt_fns: BTreeSet::new(),
            stmt_fn_expansions: 0,
            stmt_fn_node_budget: 65_536,
            assigned_vars: BTreeSet::new(),
            formats: BTreeMap::new(),
            namelists: BTreeMap::new(),
            equiv_groups: Vec::new(),
            loop_stack: Vec::new(),
            next_loop_id: 0,
        }
    }

    fn import_module(&mut self, mod_name: &str, u: Option<&UseStmt>, include_private: bool) {
        let Some(src) = self.ctx.modules.get(mod_name).cloned() else {
            if let Some(us) = u {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    us.span,
                    format!("cannot find module `{mod_name}`"),
                ));
            }
            return;
        };

        let explicit_use = u.is_some();
        let use_span = u.map_or(Span::DUMMY, |us| us.span);
        visit_use_imports(
            &src,
            u,
            include_private,
            |local, remote| {
                let has_c = src.constants.contains_key(remote);
                let has_dt = src.derived_types.contains_key(remote);
                let has_v = src.vars.contains_key(remote);
                let ext_info = src.external_names.get(remote).cloned();
                let intr_target = src.intrinsic_names.get(remote).cloned();
                let proc_sig = src.procs.get(remote);
                let has_p = proc_sig.is_some() || ext_info.is_some() || intr_target.is_some();
                let has_g = src.generics.contains_key(remote);
                if explicit_use && (has_c || has_dt || has_v || has_p || has_g) {
                    self.shadowed_host_names.insert(String::from(local));
                    self.non_intr_entities.remove(local);
                    self.const_non_var_names.remove(local);
                    self.const_ptr_alloc_vars.remove(local);
                    let first = self.use_imported_names.insert(String::from(local));
                    let clr = compute_use_clear_mask(first, has_c, has_dt, has_v, has_p, has_g);
                    let prev_is_abstract =
                        self.visible_procs.get(local).is_some_and(|p| p.is_abstract);
                    if clr.consts {
                        self.constants.remove(local);
                    }
                    if clr.vars {
                        self.mod_vars.remove(local);
                    }
                    if clr.var_types {
                        self.var_types.remove(local);
                    }
                    if clr.procs || has_p {
                        self.visible_procs.remove(local);
                        self.external_names.remove(local);
                        self.intrinsic_names.remove(local);
                    }
                    if clr.generics {
                        self.generics.remove(local);
                    }
                    if clr.derived {
                        self.derived_map.remove(local);
                    }
                    if has_g && prev_is_abstract {
                        if !first {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                use_span,
                                format!(
                                    "USE-associated generic INTERFACE `{local}` conflicts with ABSTRACT INTERFACE of the same name"
                                ),
                            ));
                        }
                        if !has_p {
                            self.visible_procs.remove(local);
                        }
                    }
                    if proc_sig.is_some_and(|p| p.is_abstract) && self.generics.contains_key(local)
                    {
                        if !first {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                use_span,
                                format!(
                                    "USE-associated ABSTRACT INTERFACE `{local}` conflicts with generic INTERFACE of the same name"
                                ),
                            ));
                        }
                        self.generics.remove(local);
                    }
                }
                if let Some(c) = src.constants.get(remote) {
                    self.constants.insert(String::from(local), c.clone());
                }
                if let Some(dt) = src.derived_types.get(remote) {
                    self.derived_map.insert(String::from(local), dt.id);
                }
                if let Some(v) = src.vars.get(remote) {
                    self.mod_vars.insert(String::from(local), v.clone());
                    self.var_types.insert(String::from(local), v.ty.clone());
                    if v.is_pointer || v.is_allocatable {
                        self.const_ptr_alloc_vars.insert(String::from(local));
                    }
                }
                if let Some(p) = proc_sig {
                    self.visible_procs.insert(String::from(local), p.clone());
                }
                if let Some(mut info) = ext_info {
                    info.fixed_implicit = true;
                    self.external_names.insert(String::from(local), info);
                    self.intrinsic_names.remove(local);
                }
                if let Some(target) = intr_target {
                    self.intrinsic_names.insert(String::from(local), target);
                    self.external_names.remove(local);
                }
                if let Some(g) = src.generics.get(remote) {
                    self.generics
                        .entry(String::from(local))
                        .or_default()
                        .extend(g.clone());
                }
            },
            |op, list| {
                self.operators
                    .entry(String::from(op))
                    .or_default()
                    .extend(list.iter().cloned());
            },
            |assigns| self.assignments.extend(assigns.iter().cloned()),
        );
    }

    fn is_main_program_name(&self, name: &str) -> bool {
        self.proc_link_name == "__fortran_main"
            && self.proc_name != "__fortran_main"
            && name == self.proc_name
            && !self.shadowed_host_names.contains(name)
    }

    fn is_non_result_proc_name(&self, name: &str) -> bool {
        name == self.proc_name
            && self.proc_name != "__fortran_main"
            && !self.is_func_result_name(name)
    }

    fn is_self_generic_name(&self, name: &str) -> bool {
        self.proc_link_name != "__fortran_main"
            && name == self.proc_name
            && self.generics.get(name).is_some_and(|list| {
                list.iter()
                    .any(|p| p.proc_id == Some(self.proc_id) || p.link_name == self.proc_link_name)
            })
    }

    fn shadow_host_entity(&mut self, name: &str, keep_self_proc: bool) {
        self.shadow_host_entity_with(name, keep_self_proc, false);
    }

    fn shadow_host_entity_with(&mut self, name: &str, keep_self_proc: bool, keep_generic: bool) {
        self.constants.remove(name);
        self.mod_vars.remove(name);
        self.var_types.remove(name);
        if !keep_self_proc {
            self.visible_procs.remove(name);
        }
        if !keep_generic {
            self.generics.remove(name);
            self.const_non_var_names.remove(name);
        }
        self.derived_map.remove(name);
        self.external_names.remove(name);
        self.intrinsic_names.remove(name);
        self.non_intr_entities.remove(name);
        self.const_ptr_alloc_vars.remove(name);
        self.use_imported_names.remove(name);
        self.shadowed_host_names.insert(String::from(name));
    }

    #[allow(clippy::too_many_arguments)]
    fn process_unit(
        &mut self,
        uses: &[UseStmt],
        decls: &[DeclStmt],
        dummy_params: &[DummyParam],
        header_ret_type: Option<&TypeSpec>,
        raw_body: &[Stmt],
        contains: &[Subprogram],
        inherited_sig: Option<&ModuleProcSig>,
    ) {
        // 1. Import enclosing module scope (skipped for internal procs whose HostView already carries it).
        if self.host.is_none()
            && let Some(mname) = self.enclosing_module.clone()
        {
            self.import_module(&mname, None, true);
        } else if self.host.is_none()
            && self.proc_link_name != "__fortran_main"
            && let Some(sig) = self
                .ctx
                .defined_ext_procs
                .get(&self.proc_name)
                .filter(|s| s.proc_id == Some(self.proc_id))
                .cloned()
        {
            self.visible_procs.insert(self.proc_name.clone(), sig);
        }
        // Import host scope constants, derived types, USE'd module vars, host locals, and procedures.
        if let Some(h) = self.host.as_deref() {
            for (k, v) in h.host_constants {
                self.constants.insert(k.clone(), v.clone());
            }
            for (k, &did) in h.host_derived {
                self.derived_map.insert(k.clone(), did);
            }
            for (k, v) in h.host_mod_vars {
                if !h.host_local_map.contains_key(k) && !h.host_constants.contains_key(k) {
                    self.mod_vars.insert(k.clone(), v.clone());
                    self.var_types.insert(k.clone(), v.ty.clone());
                    if v.is_pointer || v.is_allocatable {
                        self.const_ptr_alloc_vars.insert(k.clone());
                    }
                }
            }
            for (k, &hlid) in h.host_local_map {
                self.var_types
                    .insert(k.clone(), h.host_locals[hlid.0 as usize].ty.clone());
            }
            for (k, p) in h.host_procs {
                self.visible_procs.insert(k.clone(), p.clone());
            }
            for (k, g) in h.host_generics {
                self.generics.insert(k.clone(), g.clone());
            }
            for (k, o) in h.host_operators {
                self.operators.insert(k.clone(), o.clone());
            }
            self.assignments.extend(h.host_assignments.clone());
            for (n, info) in h.host_external_names {
                let child_info = if info.fixed_implicit {
                    info.clone()
                } else {
                    ExternalNameInfo::fixed(
                        info.target.clone(),
                        implicit_type_of(h.host_implicit, n),
                    )
                };
                let host_ext_ty = h
                    .host_var_types
                    .get(n)
                    .filter(|vt| vt.base != BaseType::Procedure)
                    .cloned()
                    .or_else(|| child_info.implicit_ret.map(FType::scalar));
                self.external_names.insert(n.clone(), child_info);
                if let Some(vt) = host_ext_ty
                    && (!self.var_types.contains_key(n)
                        || self
                            .var_types
                            .get(n)
                            .is_some_and(|cur| cur.base == BaseType::Procedure))
                {
                    self.var_types.insert(n.clone(), vt);
                }
            }
            for (n, target) in h.host_intrinsic_names {
                self.intrinsic_names.insert(n.clone(), target.clone());
            }
            for n in h.host_non_intr_entities {
                self.non_intr_entities.insert(n.clone());
            }
            for n in h.host_stmt_funcs.keys() {
                self.const_non_var_names.insert(n.clone());
            }
        }

        let self_proc_sig = (self.proc_link_name != "__fortran_main")
            .then(|| {
                self.visible_procs
                    .get(&self.proc_name)
                    .filter(|s| s.proc_id == Some(self.proc_id))
                    .cloned()
            })
            .flatten();
        let self_gen_list = self
            .is_self_generic_name(&self.proc_name)
            .then(|| self.generics.get(&self.proc_name).cloned())
            .flatten();

        // 2. Process `USE` statements.
        for u in uses {
            self.import_module(&u.module_name.clone(), Some(u), false);
        }

        // Preserve the subprogram's own name against USE-associated entities of the same name.
        if let Some(sig) = self_proc_sig {
            let pname = self.proc_name.clone();
            self.constants.remove(&pname);
            self.mod_vars.remove(&pname);
            self.const_ptr_alloc_vars.remove(&pname);
            self.var_types.remove(&pname);
            self.derived_map.remove(&pname);
            self.external_names.remove(&pname);
            self.intrinsic_names.remove(&pname);
            self.use_imported_names.remove(&pname);
            self.visible_procs.insert(pname.clone(), sig);
            if let Some(glist) = self_gen_list {
                if !self.is_self_generic_name(&pname) {
                    self.generics.insert(pname, glist);
                }
            } else {
                self.generics.remove(&pname);
            }
        }

        // 3. Pre-scan body to know which identifiers are ever assigned to (distinguishes
        // scalar F77 variables from external function declarations like `DOUBLE PRECISION DDOT`).
        collect_assigned_names(raw_body, &mut self.assigned_vars);

        // 4. First pass over decls: IMPLICIT, SAVE, EXTERNAL, INTRINSIC, DIMENSION,
        // OPTIONAL, ALLOCATABLE, POINTER, VALUE, TYPE names, FORMATs, INTERFACEs.
        let mut attr_optional: BTreeSet<String> = BTreeSet::new();
        let mut attr_value: BTreeSet<String> = BTreeSet::new();
        let mut attr_alloc: BTreeSet<String> = BTreeSet::new();
        let mut attr_ptr: BTreeSet<String> = BTreeSet::new();
        let mut attr_intent_in: BTreeSet<String> = BTreeSet::new();
        let mut attr_intent_out: BTreeSet<String> = BTreeSet::new();
        let mut attr_intent_out_or_inout: BTreeSet<String> = BTreeSet::new();
        let mut local_explicit_ext: BTreeSet<String> = BTreeSet::new();
        let mut local_explicit_ext_attr: BTreeSet<String> = BTreeSet::new();
        let mut local_explicit_intr: BTreeSet<String> = BTreeSet::new();
        let mut local_explicit_proc: BTreeSet<String> = BTreeSet::new();
        let mut local_declared_type_names: BTreeSet<String> = BTreeSet::new();
        for csub in contains {
            self.const_extra_non_intr.insert(csub.name.clone());
        }
        for d in decls {
            match d {
                DeclStmt::Procedure { entities, .. } => {
                    for ent in entities {
                        self.const_extra_non_intr.insert(ent.name.clone());
                    }
                }
                DeclStmt::Interface(ib) => {
                    if !ib.is_abstract
                        && let Some(GenericSpec::Name(gname)) = &ib.spec
                    {
                        self.const_non_var_names.insert(gname.clone());
                    }
                    for b in &ib.bodies {
                        self.const_extra_non_intr.insert(b.name.clone());
                    }
                }
                DeclStmt::TypeDecl {
                    attrs, entities, ..
                } => {
                    let has_ext = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                    let has_intr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                    if has_ext || has_intr {
                        for ent in entities {
                            if has_ext {
                                self.const_extra_non_intr.insert(ent.name.clone());
                            }
                            if has_intr {
                                self.const_extra_intr.insert(ent.name.clone());
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        for d in decls {
            match d {
                DeclStmt::ImplicitNone { .. } => {
                    self.implicit.clear();
                }
                DeclStmt::Save { items, .. } => {
                    if items.is_empty() {
                        self.save_all = true;
                    } else {
                        for it in items {
                            if let SaveItem::Var(v) = it {
                                self.saved_vars.insert(v.clone());
                            }
                        }
                    }
                }
                DeclStmt::External { names, span } => {
                    for n in names {
                        if self.is_non_result_proc_name(n) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!(
                                    "EXTERNAL `{n}` conflicts with enclosing program unit name"
                                ),
                            ));
                            continue;
                        }
                        self.shadow_host_entity_with(n, false, decls_have_generic_name(decls, n));
                        local_explicit_ext.insert(n.clone());
                        local_explicit_ext_attr.insert(n.clone());
                        self.external_names
                            .insert(n.clone(), ExternalNameInfo::local(n.clone()));
                    }
                }
                DeclStmt::Intent { intent, names, .. } => {
                    if *intent == IntentKind::In {
                        for n in names {
                            attr_intent_in.insert(n.clone());
                        }
                    } else {
                        for n in names {
                            if *intent == IntentKind::Out {
                                attr_intent_out.insert(n.clone());
                            }
                            attr_intent_out_or_inout.insert(n.clone());
                        }
                    }
                }
                DeclStmt::Procedure {
                    attrs, entities, ..
                } => {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    let is_opt = attrs.iter().any(|a| matches!(a, AttrSpec::Optional));
                    let is_val = attrs.iter().any(|a| matches!(a, AttrSpec::Value));
                    let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                    let has_attr_dim = attrs.iter().any(|a| matches!(a, AttrSpec::Dimension(_)));
                    let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                    let is_intent_in = attrs
                        .iter()
                        .any(|a| matches!(a, AttrSpec::Intent(IntentKind::In)));
                    let is_intent_out = attrs
                        .iter()
                        .any(|a| matches!(a, AttrSpec::Intent(IntentKind::Out)));
                    let is_intent_out_or_inout = attrs.iter().any(|a| {
                        matches!(a, AttrSpec::Intent(IntentKind::Out | IntentKind::InOut))
                    });
                    for ent in entities {
                        if !self.is_non_result_proc_name(&ent.name) {
                            self.shadow_host_entity_with(
                                &ent.name,
                                false,
                                !is_ptr && decls_have_generic_name(decls, &ent.name),
                            );
                        }
                        local_explicit_proc.insert(ent.name.clone());
                        if is_alloc || has_attr_dim || !ent.dims.is_empty() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "PROCEDURE `{}` cannot be an array or ALLOCATABLE",
                                    ent.name
                                ),
                            ));
                        }
                        if is_val {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("PROCEDURE `{}` cannot have VALUE attribute", ent.name),
                            ));
                        }
                        if is_ptr {
                            attr_ptr.insert(ent.name.clone());
                        } else {
                            local_explicit_ext.insert(ent.name.clone());
                            self.external_names.insert(
                                ent.name.clone(),
                                ExternalNameInfo::local(ent.name.clone()),
                            );
                        }
                        if is_opt {
                            attr_optional.insert(ent.name.clone());
                        }
                        if is_save && is_ptr {
                            self.saved_vars.insert(ent.name.clone());
                        }
                        if is_intent_in {
                            attr_intent_in.insert(ent.name.clone());
                        }
                        if is_intent_out {
                            attr_intent_out.insert(ent.name.clone());
                        }
                        if is_intent_out_or_inout {
                            attr_intent_out_or_inout.insert(ent.name.clone());
                        }
                    }
                }
                DeclStmt::Intrinsic { names, span } => {
                    for n in names {
                        if self.is_non_result_proc_name(n) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!(
                                    "INTRINSIC `{n}` conflicts with enclosing program unit name"
                                ),
                            ));
                            continue;
                        }
                        self.shadow_host_entity_with(n, false, decls_have_generic_name(decls, n));
                        local_explicit_intr.insert(n.clone());
                        self.intrinsic_names.insert(n.clone(), n.clone());
                    }
                }
                DeclStmt::Optional { names, .. } => {
                    for n in names {
                        attr_optional.insert(n.clone());
                    }
                }
                DeclStmt::Value { names, .. } => {
                    for n in names {
                        attr_value.insert(n.clone());
                    }
                }
                DeclStmt::TypeDef(td) => {
                    let collides_header = self.is_non_result_proc_name(&td.name)
                        || self.is_func_result_name(&td.name)
                        || dummy_params
                            .iter()
                            .any(|p| matches!(p, DummyParam::Name(n) if n == &td.name));
                    if !collides_header {
                        local_declared_type_names.insert(td.name.clone());
                        let did = self.ctx.types.alloc_derived(
                            td.name.clone(),
                            None,
                            td.is_sequence,
                            td.bind_c,
                        );
                        self.shadow_host_entity_with(
                            &td.name,
                            false,
                            decls_have_generic_name(decls, &td.name),
                        );
                        self.derived_map.insert(td.name.clone(), did);
                    }
                }
                DeclStmt::Interface(ib) => {
                    for sub in &ib.bodies {
                        if !self.is_non_result_proc_name(&sub.name) {
                            self.shadow_host_entity_with(
                                &sub.name,
                                false,
                                !ib.is_abstract && decls_have_generic_name(decls, &sub.name),
                            );
                        }
                    }
                    if !ib.is_abstract
                        && let Some(GenericSpec::Name(gname)) = &ib.spec
                        && !self.is_func_result_name(gname)
                    {
                        self.constants.remove(gname);
                        self.mod_vars.remove(gname);
                        self.var_types.remove(gname);
                        self.stmt_funcs.remove(gname);
                        self.const_ptr_alloc_vars.remove(gname);
                        self.shadowed_host_names.insert(gname.clone());
                    }
                }
                DeclStmt::Format {
                    label: Some(lbl),
                    spec,
                    ..
                } => {
                    self.formats.insert(*lbl, spec.clone());
                }
                DeclStmt::Namelist { groups, .. } => {
                    for (gname, vars) in groups {
                        let entry = self.namelists.entry(gname.clone()).or_default();
                        for v in vars {
                            if !entry.contains(v) {
                                entry.push(v.clone());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // Also collect FORMAT statements inside the executable body (they may appear anywhere!).
        collect_body_formats(raw_body, &mut self.formats);

        // Populate derived TYPE fields, PARAMETERs, and TypeDecls in source order.
        let mut declared_types: BTreeMap<String, FType> = BTreeMap::new();
        let mut declared_param_names: BTreeSet<String> = BTreeSet::new();
        let param_name_set: BTreeSet<String> = dummy_params
            .iter()
            .filter_map(|p| match p {
                DummyParam::Name(n) => Some(n.clone()),
                DummyParam::AltReturn => None,
            })
            .collect();
        // Dummy parameters and function result shadow outer PARAMETER, host var type,
        // outer procedures, generics, derived types, or EXTERNAL/INTRINSIC.
        for pname in &param_name_set {
            self.constants.remove(pname);
            self.mod_vars.remove(pname);
            self.var_types.remove(pname);
            self.visible_procs.remove(pname);
            self.generics.remove(pname);
            self.derived_map.remove(pname);
            self.const_non_var_names.remove(pname);
            self.const_ptr_alloc_vars.remove(pname);
            self.non_intr_entities.insert(pname.clone());
            self.shadowed_host_names.insert(pname.clone());
            if !local_explicit_ext.contains(pname) {
                self.external_names.remove(pname);
            }
            if !local_explicit_intr.contains(pname) {
                self.intrinsic_names.remove(pname);
            }
        }
        let func_result_name: Option<String> =
            (self.proc_kind == SubprogramKind::Function).then(|| {
                self.result_name
                    .clone()
                    .unwrap_or_else(|| self.proc_name.clone())
            });
        if let Some(rname) = &func_result_name {
            self.constants.remove(rname);
            self.mod_vars.remove(rname);
            self.var_types.remove(rname);
            if rname != &self.proc_name {
                self.visible_procs.remove(rname);
            }
            if rname != &self.proc_name || !self.is_self_generic_name(rname) {
                self.generics.remove(rname);
            }
            self.derived_map.remove(rname);
            self.const_non_var_names.remove(rname);
            self.const_ptr_alloc_vars.remove(rname);
            self.non_intr_entities.insert(rname.clone());
            self.shadowed_host_names.insert(rname.clone());
            if !local_explicit_ext.contains(rname) {
                self.external_names.remove(rname);
            }
            if !local_explicit_intr.contains(rname) {
                self.intrinsic_names.remove(rname);
            }
        }
        if self.host.is_none()
            && self.proc_link_name == "__fortran_main"
            && self.proc_name != "__fortran_main"
        {
            self.non_intr_entities.insert(self.proc_name.clone());
        }
        let mut seen_local_ptr_alloc: BTreeSet<String> = BTreeSet::new();
        if let Some(isig) = inherited_sig {
            for p in &isig.params {
                if !p.is_alt_return {
                    declared_types.insert(p.name.clone(), p.ty.clone());
                    self.var_types.insert(p.name.clone(), p.ty.clone());
                    self.constants.remove(&p.name);
                    self.mod_vars.remove(&p.name);
                    if p.is_optional {
                        attr_optional.insert(p.name.clone());
                    }
                    if p.is_value {
                        attr_value.insert(p.name.clone());
                    }
                    if p.is_allocatable {
                        attr_alloc.insert(p.name.clone());
                        seen_local_ptr_alloc.insert(p.name.clone());
                        self.const_ptr_alloc_vars.insert(p.name.clone());
                    }
                    if p.is_pointer {
                        attr_ptr.insert(p.name.clone());
                        seen_local_ptr_alloc.insert(p.name.clone());
                        self.const_ptr_alloc_vars.insert(p.name.clone());
                    }
                    if matches!(p.intent, Some(IntentKind::In)) {
                        attr_intent_in.insert(p.name.clone());
                    }
                    if matches!(p.intent, Some(IntentKind::Out)) {
                        attr_intent_out.insert(p.name.clone());
                    }
                    if matches!(p.intent, Some(IntentKind::Out | IntentKind::InOut)) {
                        attr_intent_out_or_inout.insert(p.name.clone());
                    }
                    if p.ty.base == BaseType::Procedure && !p.is_pointer {
                        local_explicit_ext.insert(p.name.clone());
                        self.external_names
                            .insert(p.name.clone(), ExternalNameInfo::local(p.name.clone()));
                    }
                }
            }
            if self.proc_kind == SubprogramKind::Function {
                let rname = self
                    .result_name
                    .clone()
                    .unwrap_or_else(|| self.proc_name.clone());
                declared_types.insert(rname.clone(), isig.ret_type.clone());
                self.var_types.insert(rname.clone(), isig.ret_type.clone());
                self.constants.remove(&rname);
                self.mod_vars.remove(&rname);
                if isig.ret_is_pointer {
                    attr_ptr.insert(rname.clone());
                    seen_local_ptr_alloc.insert(rname.clone());
                    self.const_ptr_alloc_vars.insert(rname.clone());
                }
                if isig.ret_is_allocatable {
                    attr_alloc.insert(rname.clone());
                    seen_local_ptr_alloc.insert(rname.clone());
                    self.const_ptr_alloc_vars.insert(rname);
                }
            }
            for (k, ds) in &isig.param_dim_specs {
                self.dim_specs_map.insert(k.clone(), ds.clone());
            }
            for (k, cl) in &isig.param_char_lens {
                self.char_len_specs_map.insert(k.clone(), cl.clone());
            }
        }
        // Pre-collect F77 `PARAMETER (...)` names so earlier `TypeDecl` doesn't treat them as shadowed locals.
        let mut f77_param_names: BTreeSet<String> = BTreeSet::new();
        for d in decls {
            if let DeclStmt::Parameter { items, .. } = d {
                for (n, _) in items {
                    f77_param_names.insert(n.clone());
                }
            }
        }

        let attr_decls = collect_attr_decls(decls);
        for (n, ds) in attr_decls.dims {
            self.dim_specs_map.insert(n, ds);
        }
        attr_alloc.extend(attr_decls.alloc);
        attr_ptr.extend(attr_decls.ptr);
        let mut attr_target = attr_decls.target;
        let typed_decl_names = collect_typed_decl_names(decls);
        let mut pending_f77_params: BTreeMap<String, (ConstVal, Span)> = BTreeMap::new();
        let mut attr_shadowed: BTreeSet<String> = BTreeSet::new();
        macro_rules! seed_header_ret {
            () => {
                if let Some(ref rname) = func_result_name
                    && let Some(ts) = header_ret_type
                    && !declared_types.contains_key(rname)
                {
                    let resolved = {
                        let env = self.const_env();
                        compute_header_ret_type(
                            self.ctx,
                            rname,
                            ts,
                            Span::DUMMY,
                            &attr_shadowed,
                            self.dim_specs_map.get(rname).map(Vec::as_slice),
                            attr_alloc.contains(rname) || attr_ptr.contains(rname),
                            &env,
                        )
                    };
                    if let Some(ft) = resolved {
                        self.var_types.insert(rname.clone(), ft);
                    } else {
                        self.var_types.remove(rname);
                    }
                }
            };
        }

        macro_rules! shadow_attr_var {
            ($name:expr, $dims:expr, $is_common:expr, $sp:expr) => {{
                let n: &str = $name;
                let ds: &[DimSpec] = $dims;
                let is_common: bool = $is_common;
                if local_declared_type_names.contains(n) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        $sp,
                        format!(
                            "derived type `{n}` cannot have variable attributes or storage association"
                        ),
                    ));
                } else if self.is_non_result_proc_name(n) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        $sp,
                        format!(
                            "program unit name `{n}` cannot have variable attributes or storage association"
                        ),
                    ));
                } else {
                    let ap = !is_common && (attr_alloc.contains(n) || attr_ptr.contains(n));
                    let is_header_ret =
                        func_result_name.as_deref() == Some(n) && header_ret_type.is_some();
                    if !f77_param_names.contains(n) && !declared_param_names.contains(n) {
                        self.constants.remove(n);
                    }
                    if !local_explicit_ext.contains(n) {
                        self.external_names.remove(n);
                    }
                    if !local_explicit_intr.contains(n) {
                        self.intrinsic_names.remove(n);
                    }
                    if !declared_types.contains_key(n) && attr_shadowed.insert(String::from(n)) {
                        if !is_header_ret {
                            self.var_types.remove(n);
                        }
                        self.mod_vars.remove(n);
                    }
                    self.derived_map.remove(n);
                    self.const_non_var_names.remove(n);
                    if !is_common && seen_local_ptr_alloc.contains(n) {
                        self.const_ptr_alloc_vars.insert(String::from(n));
                    } else {
                        self.const_ptr_alloc_vars.remove(n);
                    }
                    if !self.is_self_generic_name(n) {
                        self.generics.remove(n);
                    }
                    if n != self.proc_name && !local_explicit_ext.contains(n) {
                        self.visible_procs.remove(n);
                    }
                    if !f77_param_names.contains(n)
                        && !declared_param_names.contains(n)
                        && !local_explicit_intr.contains(n)
                    {
                        self.non_intr_entities.insert(String::from(n));
                    }
                    self.shadowed_host_names.insert(String::from(n));
                    if !ds.is_empty() {
                        if !declared_types.contains_key(n) {
                            let bt_opt = is_header_ret
                                .then(|| self.var_types.get(n).map(|t| t.base))
                                .flatten()
                                .or_else(|| implicit_type_of(&self.implicit, n));
                            if let Some(bt) = bt_opt {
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
                        } else if !declared_param_names.contains(n)
                            && !local_explicit_ext_attr.contains(n)
                            && !local_explicit_intr.contains(n)
                            && let Some(cur_ty) = declared_types.get(n).cloned()
                        {
                            let env = self.const_env();
                            if let Some(new_ty) =
                                self.ctx.try_refine_attr_type(&cur_ty, ds, ap, &env)
                            {
                                declared_types.insert(String::from(n), new_ty.clone());
                                self.var_types.insert(String::from(n), new_ty);
                            }
                        }
                    }
                }
            }};
        }

        let mut local_type_defs: Vec<DerivedId> = Vec::new();
        let mut local_type_spans: Vec<(DerivedId, Span)> = Vec::new();
        let mut local_type_names: BTreeSet<String> = BTreeSet::new();
        let mut local_vars: BTreeSet<String> = BTreeSet::new();
        let mut decl_spans: BTreeMap<String, Span> = BTreeMap::new();
        let mut evaluated_params: BTreeSet<String> = BTreeSet::new();
        seed_header_ret!();
        for d in decls {
            match d {
                DeclStmt::TypeDef(td) => {
                    if self.is_non_result_proc_name(&td.name)
                        || param_name_set.contains(&td.name)
                        || func_result_name.as_deref() == Some(td.name.as_str())
                        || local_vars.contains(&td.name)
                        || evaluated_params.contains(&td.name)
                        || declared_types.contains_key(&td.name)
                        || local_explicit_ext_attr.contains(&td.name)
                        || local_explicit_intr.contains(&td.name)
                        || attr_shadowed.contains(&td.name)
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
                        .filter(|id| !local_type_defs.contains(id))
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
                    local_type_defs.push(did);
                    local_type_spans.push((did, td.span));
                    local_type_names.insert(td.name.clone());
                    self.ctx.types.relayout_derived_group(&local_type_defs);
                    seed_header_ret!();
                }
                DeclStmt::Implicit { rules, span } => {
                    apply_implicit_rules(
                        self.ctx,
                        rules,
                        *span,
                        true,
                        &self.constants,
                        &self.var_types,
                        &self.derived_map,
                        proc_scope!(self),
                        &mut self.implicit,
                    );
                    seed_header_ret!();
                }
                DeclStmt::Dimension { items, span }
                | DeclStmt::Allocatable { items, span }
                | DeclStmt::Pointer { items, span }
                | DeclStmt::Target { items, span } => {
                    let is_ap =
                        matches!(d, DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. });
                    for (n, ds) in items {
                        check_self_spec_refs(n, None, None, ds, *span, &mut self.ctx.errors);
                        shadow_attr_var!(n, ds, false, *span);
                        if is_ap
                            && !local_declared_type_names.contains(n)
                            && !self.is_non_result_proc_name(n)
                        {
                            seen_local_ptr_alloc.insert(n.clone());
                            self.const_ptr_alloc_vars.insert(n.clone());
                        }
                    }
                }
                DeclStmt::Save { items, span } => {
                    for it in items {
                        if let SaveItem::Var(n) = it {
                            shadow_attr_var!(n, &[], false, *span);
                        }
                    }
                }
                DeclStmt::Common { blocks, span } => {
                    for blk in blocks {
                        for (n, ds) in &blk.items {
                            if !ds.is_empty() {
                                check_self_spec_refs(
                                    n,
                                    None,
                                    None,
                                    ds,
                                    *span,
                                    &mut self.ctx.errors,
                                );
                            }
                            shadow_attr_var!(n, ds, true, *span);
                        }
                    }
                }
                DeclStmt::Equivalence { groups, span } => {
                    for grp in groups {
                        for item in grp {
                            if let Some(n) = root_var_name(item) {
                                shadow_attr_var!(&n, &[], false, *span);
                            }
                        }
                    }
                }
                DeclStmt::Data { groups, span } => {
                    let mut dnames = BTreeSet::new();
                    for grp in groups {
                        collect_data_target_names(&grp.targets, &mut dnames);
                    }
                    for n in dnames {
                        shadow_attr_var!(&n, &[], false, *span);
                    }
                }
                DeclStmt::Parameter { items, span } => {
                    for (name, expr) in items {
                        if param_name_set.contains(name)
                            || func_result_name.as_deref() == Some(name.as_str())
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!(
                                    "dummy argument or function result `{name}` cannot be a PARAMETER"
                                ),
                            ));
                            continue;
                        }
                        if self.is_non_result_proc_name(name)
                            || evaluated_params.contains(name)
                            || local_vars.contains(name)
                            || local_type_names.contains(name)
                            || local_explicit_ext_attr.contains(name)
                            || local_explicit_intr.contains(name)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("duplicate declaration for `{name}`"),
                            ));
                            continue;
                        }
                        if attr_alloc.contains(name)
                            || attr_ptr.contains(name)
                            || self.saved_vars.contains(name)
                            || attr_target.contains(name)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!(
                                    "PARAMETER `{name}` cannot have ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                                ),
                            ));
                        }
                        self.shadow_host_entity(name, false);
                        self.non_intr_entities.insert(name.clone());
                        if let Some(dt) = declared_types.get(name) {
                            self.var_types.insert(name.clone(), dt.clone());
                        }
                        let raw = {
                            let env = self.const_env();
                            eval_const_expr(expr, &env)
                        };
                        let mut eff_ty = declared_types.get(name).cloned();
                        let imp_bt = implicit_type_of(&self.implicit, name);
                        if eff_ty.is_none()
                            && !typed_decl_names.contains(name)
                            && let Some(ds) = self.dim_specs_map.get(name).cloned()
                            && !ds.is_empty()
                            && let Some(bt) = imp_bt
                        {
                            let env = self.const_env();
                            let array = self.ctx.resolve_dims(&ds, false, &env);
                            eff_ty = Some(FType { base: bt, array });
                        }
                        if let Some(val) = record_f77_param(
                            name,
                            *span,
                            raw,
                            eff_ty.as_mut(),
                            typed_decl_names.contains(name),
                            imp_bt,
                            &mut pending_f77_params,
                            &self.ctx.types,
                            &mut self.ctx.errors,
                        ) {
                            self.constants.insert(name.clone(), val);
                            if let Some(ty) = eff_ty {
                                self.var_types.insert(name.clone(), ty);
                            }
                        }
                        declared_param_names.insert(name.clone());
                        evaluated_params.insert(name.clone());
                        seed_header_ret!();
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
                    let is_opt = attrs.iter().any(|a| matches!(a, AttrSpec::Optional));
                    let is_val = attrs.iter().any(|a| matches!(a, AttrSpec::Value));
                    let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                    let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                    let is_intent_in = attrs
                        .iter()
                        .any(|a| matches!(a, AttrSpec::Intent(IntentKind::In)));
                    let is_intent_out = attrs
                        .iter()
                        .any(|a| matches!(a, AttrSpec::Intent(IntentKind::Out)));
                    let is_intent_out_or_inout = attrs.iter().any(|a| {
                        matches!(a, AttrSpec::Intent(IntentKind::Out | IntentKind::InOut))
                    });
                    let is_ext = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                    let is_intr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                    let bind_c = attrs.iter().find_map(|a| match a {
                        AttrSpec::BindC(n) => Some(n.clone()),
                        _ => None,
                    });
                    if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            String::from(
                                "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                            ),
                        ));
                    }
                    let attr_dims: Option<&[DimSpec]> = attrs.iter().find_map(|a| match a {
                        AttrSpec::Dimension(ds) => Some(ds.as_slice()),
                        _ => None,
                    });
                    let base_ty = self.resolve_type_spec_or(ty, *span, BaseType::INT4);
                    let type_char_len = match ty {
                        TypeSpec::Character { len: Some(cl), .. } => Some(cl.clone()),
                        _ => None,
                    };

                    let proc_name = self.ctx.procs[self.proc_id.0 as usize].name.clone();
                    for ent in entities {
                        if is_param
                            && (param_name_set.contains(&ent.name)
                                || func_result_name.as_deref() == Some(ent.name.as_str()))
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "dummy argument or function result `{}` cannot be a PARAMETER",
                                    ent.name
                                ),
                            ));
                            continue;
                        }
                        let is_dup = self.is_non_result_proc_name(&ent.name)
                            || local_vars.contains(&ent.name)
                            || declared_types.contains_key(&ent.name)
                            || (header_ret_type.is_some()
                                && func_result_name.as_deref() == Some(ent.name.as_str()))
                            || local_type_names.contains(&ent.name)
                            || ((is_param || !f77_param_names.contains(&ent.name))
                                && evaluated_params.contains(&ent.name));
                        if is_dup {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("duplicate declaration for `{}`", ent.name),
                            ));
                            continue;
                        }
                        if is_alloc {
                            attr_alloc.insert(ent.name.clone());
                        }
                        if is_ptr {
                            attr_ptr.insert(ent.name.clone());
                        }
                        if is_opt {
                            attr_optional.insert(ent.name.clone());
                        }
                        if is_val {
                            attr_value.insert(ent.name.clone());
                        }
                        if is_save && !is_ext && !is_intr && !is_param {
                            self.saved_vars.insert(ent.name.clone());
                        }
                        if is_target && !is_ext && !is_intr && !is_param {
                            attr_target.insert(ent.name.clone());
                        }
                        if is_intent_in {
                            attr_intent_in.insert(ent.name.clone());
                        }
                        if is_intent_out {
                            attr_intent_out.insert(ent.name.clone());
                        }
                        if is_intent_out_or_inout {
                            attr_intent_out_or_inout.insert(ent.name.clone());
                        }
                        if is_ext {
                            self.shadow_host_entity_with(
                                &ent.name,
                                false,
                                decls_have_generic_name(decls, &ent.name),
                            );
                            local_explicit_ext.insert(ent.name.clone());
                            local_explicit_ext_attr.insert(ent.name.clone());
                            self.external_names.insert(
                                ent.name.clone(),
                                ExternalNameInfo::local(ent.name.clone()),
                            );
                        }
                        if is_intr {
                            self.shadow_host_entity_with(
                                &ent.name,
                                false,
                                decls_have_generic_name(decls, &ent.name),
                            );
                            local_explicit_intr.insert(ent.name.clone());
                            self.intrinsic_names
                                .insert(ent.name.clone(), ent.name.clone());
                        }
                        if !is_ext && !is_intr {
                            let keep_ext = local_explicit_ext.contains(&ent.name);
                            let keep_intr = local_explicit_intr.contains(&ent.name);
                            self.shadow_host_entity_with(
                                &ent.name,
                                ent.name == proc_name,
                                self.is_self_generic_name(&ent.name)
                                    || ((keep_ext || keep_intr)
                                        && decls_have_generic_name(decls, &ent.name)),
                            );
                            if param_name_set.contains(&ent.name)
                                || func_result_name.as_deref() == Some(ent.name.as_str())
                            {
                                self.non_intr_entities.insert(ent.name.clone());
                            }
                            if keep_ext {
                                self.external_names.insert(
                                    ent.name.clone(),
                                    ExternalNameInfo::local(ent.name.clone()),
                                );
                            }
                            if keep_intr {
                                self.intrinsic_names
                                    .insert(ent.name.clone(), ent.name.clone());
                            }
                        }

                        if !ent.dims.is_empty() {
                            self.dim_specs_map
                                .insert(ent.name.clone(), ent.dims.clone());
                        } else if let Some(ad) = attr_dims {
                            self.dim_specs_map.insert(ent.name.clone(), ad.to_vec());
                        }
                        if let Some(cl) = &ent.char_len {
                            self.char_len_specs_map.insert(ent.name.clone(), cl.clone());
                        } else if let Some(cl) = &type_char_len {
                            self.char_len_specs_map.insert(ent.name.clone(), cl.clone());
                        }

                        let dims_slice = self
                            .dim_specs_map
                            .get(&ent.name)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        let eff_alloc = attr_alloc.contains(&ent.name);
                        let eff_ptr = attr_ptr.contains(&ent.name);
                        let eff_ap = eff_alloc || eff_ptr;
                        let own_dims = if !ent.dims.is_empty() {
                            ent.dims.as_slice()
                        } else {
                            attr_dims.unwrap_or(&[])
                        };
                        check_self_spec_refs(
                            &ent.name,
                            Some(ty),
                            ent.char_len.as_ref(),
                            own_dims,
                            ent.span,
                            &mut self.ctx.errors,
                        );
                        self.const_ptr_alloc_vars.remove(&ent.name);
                        let (mut ftype, cl_errs) = {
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
                            let array = self.ctx.resolve_dims(dims_slice, eff_ap, &env);
                            (FType { base: eb, array }, cl_errs)
                        };
                        self.ctx.errors.extend(cl_errs);
                        decl_spans.insert(ent.name.clone(), ent.span);
                        let eff_ext_decl = is_ext || local_explicit_ext_attr.contains(&ent.name);
                        let eff_intr_decl = is_intr || local_explicit_intr.contains(&ent.name);
                        if eff_ext_decl || eff_intr_decl {
                            if is_param
                                || f77_param_names.contains(&ent.name)
                                || is_save
                                || self.saved_vars.contains(&ent.name)
                                || is_target
                                || attr_target.contains(&ent.name)
                                || ent.init.is_some()
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "EXTERNAL/INTRINSIC procedure `{}` cannot have PARAMETER, SAVE, TARGET, or initializer attributes",
                                        ent.name
                                    ),
                                ));
                            }
                            if bind_c.is_some() && !eff_ext_decl {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    String::from(
                                        "BIND(C) variable attribute is only allowed in a MODULE",
                                    ),
                                ));
                            }
                            if matches!(ftype.base, BaseType::Character(CharLen::Deferred)) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "EXTERNAL/INTRINSIC function `{}` cannot have deferred CHARACTER length",
                                        ent.name
                                    ),
                                ));
                            }
                            if eff_ext_decl && bind_c.is_some() {
                                let norm_bind_c =
                                    validate_bind_c_name(&bind_c, ent.span, &mut self.ctx.errors);
                                if let Some(sig) = bind_procedure_decl_sig(
                                    &ent.name,
                                    false,
                                    false,
                                    &norm_bind_c,
                                    None,
                                    Some(&ftype),
                                ) {
                                    self.visible_procs.insert(ent.name.clone(), sig);
                                }
                            }
                            self.var_types.insert(ent.name.clone(), ftype.clone());
                            declared_types.insert(ent.name.clone(), ftype);
                            continue;
                        }
                        self.var_types.insert(ent.name.clone(), ftype.clone());
                        if is_param || f77_param_names.contains(&ent.name) {
                            self.non_intr_entities.insert(ent.name.clone());
                        } else if is_alloc || is_ptr || seen_local_ptr_alloc.contains(&ent.name) {
                            seen_local_ptr_alloc.insert(ent.name.clone());
                            self.const_ptr_alloc_vars.insert(ent.name.clone());
                        }
                        let param_raw = if is_param {
                            let env = self.const_env();
                            match &ent.init {
                                Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                                Some(EntityInit::DataVals(dv)) => eval_data_vals_const(dv, &env),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        if is_param || f77_param_names.contains(&ent.name) {
                            if is_save
                                || self.saved_vars.contains(&ent.name)
                                || is_target
                                || attr_target.contains(&ent.name)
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
                                attr_value.contains(&ent.name),
                                DeclRole::Parameter,
                                ent.span,
                                &mut self.ctx.errors,
                            );
                        }

                        if is_param {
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
                                    param_raw,
                                    Some(&mut ftype),
                                    None,
                                    &self.ctx.types,
                                    &mut self.ctx.errors,
                                )
                            {
                                self.constants.insert(ent.name.clone(), coerced);
                            }
                            declared_param_names.insert(ent.name.clone());
                            evaluated_params.insert(ent.name.clone());
                        } else if f77_param_names.contains(&ent.name) {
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
                            if let Some(coerced) = finalize_pending_f77_param(
                                &ent.name,
                                &mut ftype,
                                &mut pending_f77_params,
                                &self.ctx.types,
                                &mut self.ctx.errors,
                            ) {
                                self.constants.insert(ent.name.clone(), coerced);
                            }
                        } else {
                            local_vars.insert(ent.name.clone());
                            if eff_alloc
                                || eff_ptr
                                || is_save
                                || is_target
                                || attr_target.contains(&ent.name)
                                || self.saved_vars.contains(&ent.name)
                                || ent.init.is_some()
                                || self.assigned_vars.contains(&ent.name)
                            {
                                self.non_intr_entities.insert(ent.name.clone());
                            }
                            if let Some(init) = &ent.init {
                                if param_name_set.contains(&ent.name)
                                    || self.is_func_result_name(&ent.name)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "dummy argument or function result `{}` cannot have an explicit initializer",
                                            ent.name
                                        ),
                                    ));
                                } else if check_entity_init_valid(
                                    &ent.name,
                                    ent.span,
                                    init,
                                    eff_alloc,
                                    eff_ptr,
                                    &mut self.ctx.errors,
                                ) {
                                    self.init_exprs_map.insert(ent.name.clone(), init.clone());
                                    // ISO 1539 5.2.10: variable initialization implies SAVE.
                                    self.saved_vars.insert(ent.name.clone());
                                }
                            }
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
                        self.var_types.insert(ent.name.clone(), ftype.clone());
                        declared_types.insert(ent.name.clone(), ftype);
                        seed_header_ret!();
                    }
                }
                DeclStmt::Procedure {
                    attrs, entities, ..
                } => {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    for ent in entities {
                        if is_ptr || seen_local_ptr_alloc.contains(&ent.name) {
                            seen_local_ptr_alloc.insert(ent.name.clone());
                            self.const_ptr_alloc_vars.insert(ent.name.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        check_derived_group_layout(self.ctx, &local_type_spans);

        // Pre-register internal `CONTAINS` subprogram signatures before `INTERFACE` / `PROCEDURE`
        // declarations so `PROCEDURE(internal_proc), POINTER` and `INTERFACE g; PROCEDURE :: p` see them.
        // Build a complete host `var_types` snapshot (including non-TypeDecl dummies, function result,
        // COMMON members, and DIMENSION-only locals) so caller and callee compute identical ABIs.
        let mut host_var_types = self.var_types.clone();
        if !contains.is_empty() {
            let resolve_quiet = |name: &str,
                                 inline_dims: Option<&[DimSpec]>,
                                 this: &ProcAnalyzer<'_, '_, '_>,
                                 types_map: &BTreeMap<String, FType>|
             -> Option<FType> {
                let is_ap = attr_alloc.contains(name) || attr_ptr.contains(name);
                let mut ft = if let Some(dt) = declared_types.get(name) {
                    dt.clone()
                } else {
                    FType::scalar(implicit_type_of(&this.implicit, name)?)
                };
                if ft.array.is_none() {
                    let ds = inline_dims.filter(|d| !d.is_empty()).or_else(|| {
                        this.dim_specs_map
                            .get(name)
                            .map(Vec::as_slice)
                            .filter(|d| !d.is_empty())
                    });
                    if let Some(ds) = ds {
                        let env = this
                            .ctx
                            .const_env(&this.constants, types_map, &this.derived_map)
                            .with_implicit(&this.implicit)
                            .with_proc_scope(this.proc_scope());
                        ft.array = this.ctx.resolve_dims(ds, is_ap, &env);
                    }
                }
                Some(ft)
            };
            for dp in dummy_params {
                if let DummyParam::Name(pname) = dp
                    && !self.external_names.contains_key(pname)
                    && let Some(ft) = resolve_quiet(pname, None, self, &host_var_types)
                {
                    host_var_types.insert(pname.clone(), ft);
                }
            }
            if self.proc_kind == SubprogramKind::Function {
                let rname = self
                    .result_name
                    .clone()
                    .unwrap_or_else(|| self.proc_name.clone());
                let is_ap = attr_alloc.contains(&rname) || attr_ptr.contains(&rname);
                let mut rty = if let Some(ft) = declared_types.get(&rname) {
                    Some(ft.clone())
                } else if let Some(ts) = header_ret_type {
                    let env = self
                        .ctx
                        .const_env(&self.constants, &host_var_types, &self.derived_map)
                        .with_implicit(&self.implicit)
                        .with_proc_scope(self.proc_scope());
                    self.ctx
                        .resolve_type_spec(ts, &env, Span::DUMMY)
                        .ok()
                        .map(FType::scalar)
                } else {
                    implicit_type_of(&self.implicit, &rname).map(FType::scalar)
                };
                if let Some(ref mut ft) = rty
                    && ft.array.is_none()
                    && let Some(ds) = self.dim_specs_map.get(&rname)
                    && !ds.is_empty()
                {
                    let env = self
                        .ctx
                        .const_env(&self.constants, &host_var_types, &self.derived_map)
                        .with_implicit(&self.implicit)
                        .with_proc_scope(self.proc_scope());
                    ft.array = self.ctx.resolve_dims(ds, is_ap, &env);
                }
                if let Some(ft) = rty {
                    host_var_types.insert(rname, ft);
                }
            }
            for d in decls {
                if let DeclStmt::Common { blocks, .. } = d {
                    for blk in blocks {
                        for (vname, extra_dims) in &blk.items {
                            if let Some(ft) = resolve_quiet(
                                vname,
                                (!extra_dims.is_empty()).then_some(extra_dims.as_slice()),
                                self,
                                &host_var_types,
                            ) {
                                host_var_types.insert(vname.clone(), ft);
                            }
                        }
                    }
                }
            }
            let mut extra_host_names: BTreeSet<String> = BTreeSet::new();
            for name in self.dim_specs_map.keys() {
                extra_host_names.insert(name.clone());
            }
            for name in attr_alloc
                .iter()
                .chain(attr_ptr.iter())
                .chain(attr_target.iter())
            {
                extra_host_names.insert(name.clone());
            }
            for name in &self.assigned_vars {
                extra_host_names.insert(name.clone());
            }
            for d in decls {
                match d {
                    DeclStmt::Save { items, .. } => {
                        for it in items {
                            if let SaveItem::Var(v) = it {
                                extra_host_names.insert(v.clone());
                            }
                        }
                    }
                    DeclStmt::Equivalence { groups, .. } => {
                        for grp in groups {
                            for expr in grp {
                                if let Some(n) = root_var_name(expr) {
                                    extra_host_names.insert(n);
                                }
                            }
                        }
                    }
                    DeclStmt::Data { groups, .. } => {
                        for grp in groups {
                            collect_data_target_names(&grp.targets, &mut extra_host_names);
                        }
                    }
                    _ => {}
                }
            }
            let mut body_data: Vec<&DataGroup> = Vec::new();
            collect_body_data(raw_body, &mut body_data);
            for grp in &body_data {
                collect_data_target_names(&grp.targets, &mut extra_host_names);
            }
            for name in extra_host_names {
                if !declared_param_names.contains(&name)
                    && !self.external_names.contains_key(&name)
                    && !self.intrinsic_names.contains_key(&name)
                    && !self.visible_procs.contains_key(&name)
                    && !self.generics.contains_key(&name)
                    && !self.derived_map.contains_key(&name)
                    && !host_var_types.contains_key(&name)
                    && let Some(ft) = resolve_quiet(&name, None, self, &host_var_types)
                {
                    host_var_types.insert(name, ft);
                }
            }
            // Pre-scan leading statement-function names so internal CONTAINS signatures do not
            // mis-fold host statement functions as intrinsics before Step 12.
            let mut stmt_fn_blocked: BTreeSet<String> = BTreeSet::new();
            for csub in contains {
                stmt_fn_blocked.insert(csub.name.clone());
            }
            for d in decls {
                match d {
                    DeclStmt::Common { blocks, .. } => {
                        for blk in blocks {
                            for (v, _) in &blk.items {
                                stmt_fn_blocked.insert(v.clone());
                            }
                        }
                    }
                    DeclStmt::Equivalence { groups, .. } => {
                        for grp in groups {
                            for expr in grp {
                                if let Some(n) = root_var_name(expr) {
                                    stmt_fn_blocked.insert(n);
                                }
                            }
                        }
                    }
                    DeclStmt::Data { groups, .. } => {
                        for grp in groups {
                            collect_data_target_names(&grp.targets, &mut stmt_fn_blocked);
                        }
                    }
                    DeclStmt::Interface(ib) => {
                        for b in &ib.bodies {
                            stmt_fn_blocked.insert(b.name.clone());
                        }
                        if !ib.is_abstract
                            && let Some(GenericSpec::Name(g)) = &ib.spec
                        {
                            stmt_fn_blocked.insert(g.clone());
                        }
                    }
                    _ => {}
                }
            }
            for grp in &body_data {
                collect_data_target_names(&grp.targets, &mut stmt_fn_blocked);
            }
            for st in raw_body {
                if matches!(st.kind, StmtKind::Data(_) | StmtKind::Format { .. }) {
                    continue;
                }
                if let Some((fname, _, _)) = self.stmt_func_candidate(
                    st,
                    &param_name_set,
                    &attr_alloc,
                    &attr_ptr,
                    &attr_target,
                    |n| local_explicit_proc.contains(n) || stmt_fn_blocked.contains(n),
                ) {
                    self.non_intr_entities.insert(fname.clone());
                    self.const_non_var_names.insert(fname.clone());
                    host_var_types.remove(fname);
                } else {
                    break;
                }
            }
        }
        let mut internal_jobs: Vec<(&Subprogram, ProcId)> = Vec::new();
        let mut seen_contains: BTreeSet<String> = BTreeSet::new();
        for sub in contains {
            if sub.is_module_proc || sub.is_separate_module_proc {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "internal procedure `{}` cannot be a MODULE procedure",
                        sub.name
                    ),
                ));
                continue;
            }
            if !seen_contains.insert(sub.name.clone()) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("duplicate internal procedure `{}` in CONTAINS", sub.name),
                ));
                continue;
            }
            if sub.name == self.proc_name
                || param_name_set.contains(&sub.name)
                || declared_types.contains_key(&sub.name)
                || evaluated_params.contains(&sub.name)
                || local_type_names.contains(&sub.name)
                || local_explicit_ext.contains(&sub.name)
                || local_explicit_intr.contains(&sub.name)
                || local_explicit_proc.contains(&sub.name)
                || attr_shadowed.contains(&sub.name)
                || self.is_func_result_name(&sub.name)
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "internal procedure `{}` conflicts with local entity of the same name",
                        sub.name
                    ),
                ));
                continue;
            }
            if sub.bind_c.is_some() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("internal procedure `{}` cannot have BIND(C)", sub.name),
                ));
                let _ = validate_bind_c_name(&sub.bind_c, sub.span, &mut self.ctx.errors);
            }
            let link = format!("__{}_int_{}", self.proc_link_name, sub.name);
            let mut host_sig_non_var = self.const_non_var_names.clone();
            host_sig_non_var.extend(self.generics.keys().cloned());
            let mut sig = compute_subprogram_sig_with_host(
                self.ctx,
                sub,
                self.enclosing_module.as_deref(),
                Some((
                    &self.constants,
                    &self.derived_map,
                    &host_var_types,
                    &self.const_ptr_alloc_vars,
                )),
                Some((
                    &self.external_names,
                    &self.intrinsic_names,
                    &self.visible_procs,
                    &self.mod_vars,
                    &self.non_intr_entities,
                )),
                None,
                Some((
                    &self.const_extra_non_intr,
                    &self.const_extra_intr,
                    &host_sig_non_var,
                )),
                Some(&self.implicit),
                true,
                false,
                &link,
            );
            let mut stub = HirProc::new_stub(
                sub.name.clone(),
                link,
                sub.kind,
                sig.ret_type.clone(),
                false,
                false,
                sub.span,
            );
            stub.host_proc = Some(self.proc_id);
            stub.end_label = sub.end_label;
            stub.source_file = self.ctx.procs[self.proc_id.0 as usize].source_file;
            let pid = self.ctx.alloc_proc_id(stub);
            sig.proc_id = Some(pid);
            self.shadow_host_entity_with(
                &sub.name,
                false,
                decls_have_generic_name(decls, &sub.name),
            );
            self.visible_procs.insert(sub.name.clone(), sig);
            internal_jobs.push((sub, pid));
        }

        // Pass A: register explicit/abstract `INTERFACE` bodies into `visible_procs`.
        let proc_iface_hints = collect_scope_proc_hints(
            &self.visible_procs,
            decls,
            &attr_ptr,
            &param_name_set,
            true,
            &self.use_imported_names,
        );
        let mut iface_body_sigs: Vec<Vec<ModuleProcSig>> = Vec::new();
        let mut seen_iface_bodies: BTreeSet<String> = BTreeSet::new();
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
                    if !seen_iface_bodies.insert(sub.name.clone())
                        || sub.name == self.proc_name
                        || self.is_func_result_name(&sub.name)
                        || ((ib.is_abstract || ib.spec.is_some())
                            && param_name_set.contains(&sub.name))
                        || seen_contains.contains(&sub.name)
                        || local_vars.contains(&sub.name)
                        || evaluated_params.contains(&sub.name)
                        || local_type_names.contains(&sub.name)
                        || local_explicit_ext_attr.contains(&sub.name)
                        || local_explicit_intr.contains(&sub.name)
                        || local_explicit_proc.contains(&sub.name)
                        || attr_shadowed.contains(&sub.name)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sub.span,
                            format!(
                                "INTERFACE body `{}` conflicts with local entity or internal CONTAINS procedure of the same name",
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
                        Some(&proc_iface_hints),
                        None,
                        None,
                        false,
                        true,
                        &link,
                    );
                    sig.is_abstract = ib.is_abstract;
                    if !ib.is_abstract && param_name_set.contains(&sub.name) && sub.is_elemental {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sub.span,
                            format!(
                                "dummy procedure `{}` cannot have an ELEMENTAL interface",
                                sub.name
                            ),
                        ));
                        sig.is_elemental = false;
                    }
                    self.shadow_host_entity_with(
                        &sub.name,
                        false,
                        !ib.is_abstract && decls_have_generic_name(decls, &sub.name),
                    );
                    self.visible_procs.insert(sub.name.clone(), sig.clone());
                    if !ib.is_abstract && param_name_set.contains(&sub.name) {
                        self.external_names
                            .insert(sub.name.clone(), ExternalNameInfo::local(sub.name.clone()));
                    }
                    body_sigs.push(sig);
                }
            }
            iface_body_sigs.push(body_sigs);
        }

        // Shadow host-associated ABSTRACT INTERFACEs before Pass B when a local non-abstract
        // generic INTERFACE declares the same name; keep local/USE abstract interfaces so Pass C diagnoses conflicts.
        for d in decls {
            if let DeclStmt::Interface(ib) = d
                && !ib.is_abstract
                && let Some(GenericSpec::Name(gname)) = &ib.spec
                && self.visible_procs.get(gname).is_some_and(|p| p.is_abstract)
                && !seen_iface_bodies.contains(gname)
                && !self.use_imported_names.contains(gname)
            {
                self.visible_procs.remove(gname);
            }
        }

        // Pass B: process `PROCEDURE(...)` declarations (now seeing CONTAINS and ABSTRACT INTERFACE)
        // before resolving generic/operator/assignment `INTERFACE` member lists.
        let mut seen_non_ptr_proc: BTreeSet<String> = BTreeSet::new();
        for d in decls {
            if let DeclStmt::Procedure {
                interface,
                ret_type,
                attrs,
                entities,
                span,
            } = d
            {
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                let has_attr_dim = attrs.iter().any(|a| matches!(a, AttrSpec::Dimension(_)));
                let bind_c = attrs.iter().find_map(|a| match a {
                    AttrSpec::BindC(n) => Some(n.clone()),
                    _ => None,
                });
                if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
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
                    *span,
                );
                for ent in entities {
                    let eff_ptr = is_ptr || attr_ptr.contains(&ent.name);
                    if !is_alloc
                        && !has_attr_dim
                        && ent.dims.is_empty()
                        && (attr_alloc.contains(&ent.name)
                            || self.dim_specs_map.contains_key(&ent.name))
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("PROCEDURE `{}` cannot be an array or ALLOCATABLE", ent.name),
                        ));
                    }
                    let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut self.ctx.errors);
                    if let Some(init) = &ent.init {
                        let is_dummy = param_name_set.contains(&ent.name);
                        if is_dummy || self.is_func_result_name(&ent.name) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "dummy argument or function result `{}` cannot have an explicit initializer",
                                    ent.name
                                ),
                            ));
                        } else if !eff_ptr || !matches!(init, EntityInit::Pointer(_)) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "PROCEDURE `{}` initializer requires POINTER attribute and `=>` syntax",
                                    ent.name
                                ),
                            ));
                        } else {
                            self.init_exprs_map.insert(ent.name.clone(), init.clone());
                            self.saved_vars.insert(ent.name.clone());
                        }
                    }
                    if eff_ptr {
                        if is_save {
                            self.saved_vars.insert(ent.name.clone());
                        }
                        if is_target {
                            attr_target.insert(ent.name.clone());
                        }
                        if local_explicit_ext_attr.contains(&ent.name)
                            || local_explicit_intr.contains(&ent.name)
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
                        if !is_ptr {
                            local_explicit_ext.remove(&ent.name);
                            self.external_names.remove(&ent.name);
                        }
                        if declared_types.contains_key(&ent.name)
                            || (header_ret_type.is_some() && self.is_func_result_name(&ent.name))
                            || evaluated_params.contains(&ent.name)
                            || local_type_names.contains(&ent.name)
                            || seen_non_ptr_proc.contains(&ent.name)
                            || seen_iface_bodies.contains(&ent.name)
                            || seen_contains.contains(&ent.name)
                            || (ent.name == self.proc_name && !self.is_func_result_name(&ent.name))
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("duplicate declaration for `{}`", ent.name),
                            ));
                            continue;
                        }
                        declared_types.insert(ent.name.clone(), FType::scalar(BaseType::Procedure));
                        self.non_intr_entities.insert(ent.name.clone());
                        self.constants.remove(&ent.name);
                    } else {
                        if is_save
                            || self.saved_vars.contains(&ent.name)
                            || is_target
                            || attr_target.contains(&ent.name)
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
                        if local_explicit_ext_attr.contains(&ent.name)
                            || local_explicit_intr.contains(&ent.name)
                            || local_vars.contains(&ent.name)
                            || declared_types.contains_key(&ent.name)
                            || evaluated_params.contains(&ent.name)
                            || local_type_names.contains(&ent.name)
                            || seen_iface_bodies.contains(&ent.name)
                            || seen_contains.contains(&ent.name)
                            || ent.name == self.proc_name
                            || self.is_func_result_name(&ent.name)
                            || !seen_non_ptr_proc.insert(ent.name.clone())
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
                        if let Some(ref rt) = explicit_ret {
                            declared_types.insert(ent.name.clone(), rt.clone());
                        }
                    }
                    let is_dummy = param_name_set.contains(&ent.name);
                    let forbid_elem = eff_ptr || is_dummy;
                    if forbid_elem && iface_sig.as_ref().is_some_and(|s| s.is_elemental) {
                        let role = if eff_ptr {
                            "procedure pointer"
                        } else {
                            "dummy procedure"
                        };
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("{role} `{}` cannot have an ELEMENTAL interface", ent.name),
                        ));
                    }
                    if let Some(sig) = bind_procedure_decl_sig(
                        &ent.name,
                        eff_ptr,
                        forbid_elem,
                        &norm_bind_c,
                        iface_sig.as_ref(),
                        explicit_ret.as_ref(),
                    ) {
                        self.visible_procs.insert(ent.name.clone(), sig);
                    }
                }
            }
        }

        // Pass C: resolve generic/operator/assignment `INTERFACE` blocks (seeing CONTAINS, bodies, and PROCEDUREs).
        for (d, body_sigs) in decls.iter().zip(iface_body_sigs) {
            if let DeclStmt::Interface(ib) = d {
                let mut m_errs = Vec::new();
                let members = collect_interface_members(
                    ib,
                    body_sigs,
                    &self.visible_procs,
                    |mp| {
                        attr_ptr.contains(mp)
                            || param_name_set.contains(mp)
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
                            let is_local_proc_ptr = declared_types
                                .get(gname)
                                .is_some_and(|t| t.base == BaseType::Procedure)
                                && attr_ptr.contains(gname);
                            let collides_local_abs =
                                self.visible_procs.get(gname).is_some_and(|p| p.is_abstract)
                                    && (seen_iface_bodies.contains(gname)
                                        || self.use_imported_names.contains(gname));
                            if local_vars.contains(gname)
                                || is_local_proc_ptr
                                || collides_local_abs
                                || evaluated_params.contains(gname)
                                || f77_param_names.contains(gname)
                                || attr_shadowed.contains(gname)
                                || param_name_set.contains(gname)
                                || func_result_name.as_deref() == Some(gname.as_str())
                                || (gname == &self.proc_name && self.proc_name != "__fortran_main")
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ib.span,
                                    format!(
                                        "generic INTERFACE `{gname}` conflicts with local entity or ABSTRACT INTERFACE of the same name"
                                    ),
                                ));
                                continue;
                            }
                            self.constants.remove(gname);
                            self.mod_vars.remove(gname);
                            self.shadowed_host_names.insert(gname.clone());
                            self.generics
                                .entry(gname.clone())
                                .or_default()
                                .extend(members);
                        }
                        GenericSpec::Operator(op) => {
                            let valid =
                                filter_operator_members(op, members, ib.span, &mut self.ctx.errors);
                            self.operators.entry(op.clone()).or_default().extend(valid);
                        }
                        GenericSpec::Assignment => {
                            let valid =
                                filter_assignment_members(members, ib.span, &mut self.ctx.errors);
                            self.assignments.extend(valid);
                        }
                    }
                }
            }
        }
        self.const_extra_non_intr.clear();
        self.const_extra_intr.clear();
        self.const_non_var_names.retain(|n| {
            !self.shadowed_host_names.contains(n)
                && self
                    .host
                    .as_deref()
                    .is_some_and(|h| h.host_stmt_funcs.contains_key(n))
        });

        // Validate standalone ALLOCATABLE/POINTER/DIMENSION attributes against EXTERNALs
        // and reject dummy-only attributes (INTENT/OPTIONAL/VALUE) on non-dummies.
        let proc_span = self.ctx.procs[self.proc_id.0 as usize].span;
        for pname in &attr_ptr {
            if attr_target.contains(pname) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(pname).copied().unwrap_or(proc_span),
                    format!("`{pname}` cannot have both POINTER and TARGET attributes"),
                ));
            }
        }
        for sname in &self.saved_vars {
            if param_name_set.contains(sname) || func_result_name.as_deref() == Some(sname.as_str())
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(sname).copied().unwrap_or(proc_span),
                    format!(
                        "dummy argument or function result `{sname}` cannot have SAVE attribute"
                    ),
                ));
            }
        }
        for ename in &local_explicit_ext_attr {
            if attr_alloc.contains(ename)
                || attr_ptr.contains(ename)
                || self.dim_specs_map.contains_key(ename)
                || self.saved_vars.contains(ename)
                || attr_target.contains(ename)
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(ename).copied().unwrap_or(proc_span),
                    format!(
                        "EXTERNAL procedure `{ename}` cannot have array, ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                    ),
                ));
            }
        }
        for ename in &local_explicit_ext {
            if !local_explicit_ext_attr.contains(ename)
                && !param_name_set.contains(ename)
                && (attr_alloc.contains(ename)
                    || attr_ptr.contains(ename)
                    || self.dim_specs_map.contains_key(ename))
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(ename).copied().unwrap_or(proc_span),
                    format!(
                        "EXTERNAL procedure `{ename}` cannot be an array, ALLOCATABLE, or POINTER"
                    ),
                ));
            }
        }
        for iname in &local_explicit_intr {
            if local_explicit_ext_attr.contains(iname) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(iname).copied().unwrap_or(proc_span),
                    format!("`{iname}` cannot have both EXTERNAL and INTRINSIC attributes"),
                ));
            }
            if param_name_set.contains(iname) || func_result_name.as_deref() == Some(iname.as_str())
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(iname).copied().unwrap_or(proc_span),
                    format!(
                        "dummy argument or function result `{iname}` cannot have INTRINSIC attribute"
                    ),
                ));
            }
            if attr_alloc.contains(iname)
                || attr_ptr.contains(iname)
                || self.dim_specs_map.contains_key(iname)
                || self.saved_vars.contains(iname)
                || attr_target.contains(iname)
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(iname).copied().unwrap_or(proc_span),
                    format!(
                        "INTRINSIC procedure `{iname}` cannot have array, ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                    ),
                ));
            }
        }
        let entry_param_names = collect_entry_param_names(raw_body);
        for aname in attr_optional
            .iter()
            .chain(attr_value.iter())
            .chain(attr_intent_in.iter())
            .chain(attr_intent_out_or_inout.iter())
        {
            if !param_name_set.contains(aname) && !entry_param_names.contains(aname) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(aname).copied().unwrap_or(proc_span),
                    format!(
                        "INTENT, OPTIONAL, and VALUE attributes on `{aname}` are only allowed on dummy arguments"
                    ),
                ));
            }
        }

        // Implicit F77 dummy procedures invoked via `CALL p(...)` or `p(...)` without EXTERNAL.
        if !raw_body.is_empty() && !param_name_set.is_empty() {
            let (called_sub, called_fn, assigned) =
                collect_implicit_dummy_procs(raw_body, &param_name_set);
            for pname in &param_name_set {
                if self.external_names.contains_key(pname)
                    || attr_alloc.contains(pname)
                    || attr_ptr.contains(pname)
                    || attr_value.contains(pname)
                    || attr_intent_in.contains(pname)
                    || attr_intent_out_or_inout.contains(pname)
                    || self.dim_specs_map.contains_key(pname)
                {
                    continue;
                }
                let decl_ty = declared_types.get(pname);
                if (called_sub.contains(pname) && decl_ty.is_none())
                    || (called_fn.contains(pname)
                        && !assigned.contains(pname)
                        && decl_ty.is_none_or(|t| t.is_scalar() && !t.base.is_character()))
                {
                    self.external_names
                        .insert(pname.clone(), ExternalNameInfo::local(pname.clone()));
                }
            }
        }

        // 5. Create HirParam and parameter locals.
        let mut hir_params = Vec::with_capacity(dummy_params.len());
        let mut seen_params: BTreeSet<&str> = BTreeSet::new();
        for (p_idx, dp) in dummy_params.iter().enumerate() {
            match dp {
                DummyParam::AltReturn => {
                    if self.proc_kind != SubprogramKind::Subroutine {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            proc_span,
                            String::from(
                                "alternate-return dummy '*' is only valid in a SUBROUTINE",
                            ),
                        ));
                    }
                    if self.is_elemental {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            proc_span,
                            format!(
                                "ELEMENTAL procedure `{}` cannot have an alternate-return dummy",
                                self.proc_name
                            ),
                        ));
                    }
                    let _ = self.alloc_local(
                        format!("__alt_ret_{p_idx}"),
                        FType::scalar(BaseType::INT4),
                        LocalStorage::Param { param_index: p_idx },
                        false,
                        false,
                    );
                    hir_params.push(HirParam {
                        ty: FType::scalar(BaseType::INT4),
                        is_optional: false,
                        is_value: false,
                        is_allocatable: false,
                        is_pointer: false,
                        is_intent_out: false,
                        is_alt_return: true,
                    });
                }
                DummyParam::Name(pname) => {
                    if !seen_params.insert(pname.as_str()) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            proc_span,
                            format!("duplicate dummy argument `{pname}`"),
                        ));
                    }
                    if self.is_non_result_proc_name(pname) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            proc_span,
                            format!("dummy argument `{pname}` conflicts with subprogram name"),
                        ));
                    }
                    let is_alloc = attr_alloc.contains(pname);
                    let is_ptr = attr_ptr.contains(pname);
                    let is_opt = attr_optional.contains(pname);
                    let is_val = attr_value.contains(pname);
                    let ty = if self.external_names.contains_key(pname) {
                        FType::scalar(BaseType::Procedure)
                    } else {
                        self.resolve_local_type(
                            pname,
                            &declared_types,
                            &attr_alloc,
                            &attr_ptr,
                            proc_span,
                        )
                    };
                    let raw_ds = self
                        .dim_specs_map
                        .get(pname)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    let pspan = decl_spans.get(pname).copied().unwrap_or(proc_span);
                    validate_decl_storage_type(
                        pname,
                        &ty,
                        raw_ds,
                        is_alloc,
                        is_ptr,
                        is_val,
                        DeclRole::DummyParam,
                        pspan,
                        &mut self.ctx.errors,
                    );
                    if is_val && attr_intent_out_or_inout.contains(pname) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            pspan,
                            format!(
                                "VALUE dummy `{pname}` cannot have INTENT(OUT) or INTENT(INOUT)"
                            ),
                        ));
                    }
                    if self.is_elemental
                        && (ty.is_array() || is_alloc || is_ptr || ty.base == BaseType::Procedure)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            proc_span,
                            format!(
                                "ELEMENTAL procedure `{}` dummy argument `{pname}` must be a scalar non-ALLOCATABLE non-POINTER data object",
                                self.proc_name
                            ),
                        ));
                    }
                    let pid_lid = self.alloc_local(
                        pname.clone(),
                        ty.clone(),
                        LocalStorage::Param { param_index: p_idx },
                        is_alloc,
                        is_ptr,
                    );
                    if is_opt {
                        self.optional_param_lids.insert(pid_lid);
                    }
                    if attr_intent_in.contains(pname) {
                        self.intent_in_lids.insert(pid_lid);
                    }
                    if self.external_names.contains_key(pname) {
                        if let Some(ft) = declared_types.get(pname) {
                            self.var_types.insert(pname.clone(), ft.clone());
                        }
                    } else {
                        self.var_types.insert(pname.clone(), ty.clone());
                    }
                    let is_intent_out = attr_intent_out.contains(pname);
                    if is_intent_out
                        && !is_alloc
                        && !is_ptr
                        && !is_val
                        && !ty.is_assumed_size()
                        && let Some(def_cv) = default_const_for_type(&ty, &self.ctx.types)
                    {
                        self.locals[pid_lid.0 as usize].init_expr = Some(HirExpr::new(
                            FType::scalar(ty.base),
                            HirExprKind::Const(def_cv),
                            Span::DUMMY,
                        ));
                    }
                    hir_params.push(HirParam {
                        ty,
                        is_optional: is_opt,
                        is_value: is_val,
                        is_allocatable: is_alloc,
                        is_pointer: is_ptr,
                        is_intent_out,
                        is_alt_return: false,
                    });
                }
            }
        }

        // 6. Create function result local (for FUNCTION).
        let mut result_local = None;
        let mut ret_type = FType::scalar(BaseType::Void);
        let mut ret_is_pointer = false;
        let mut ret_is_allocatable = false;
        if self.proc_kind == SubprogramKind::Function {
            let rname = self
                .result_name
                .clone()
                .unwrap_or_else(|| self.proc_name.clone());
            if param_name_set.contains(&rname) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    proc_span,
                    format!("function result `{rname}` cannot also be a dummy argument"),
                ));
            }
            self.constants.remove(&rname);
            if let Some(TypeSpec::Character { len: Some(cl), .. }) = header_ret_type
                && !self.char_len_specs_map.contains_key(&rname)
            {
                self.char_len_specs_map.insert(rname.clone(), cl.clone());
            }
            let is_alloc = attr_alloc.contains(&rname);
            let is_ptr = attr_ptr.contains(&rname);
            if local_explicit_ext.contains(&rname) && !is_ptr {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(&rname).copied().unwrap_or(proc_span),
                    format!("function result `{rname}` cannot be a non-POINTER PROCEDURE/EXTERNAL"),
                ));
            }
            ret_is_pointer = is_ptr;
            ret_is_allocatable = is_alloc;
            let mut rty = if let Some(ft) = declared_types.get(&rname) {
                ft.clone()
            } else if let Some(ts) = header_ret_type {
                check_self_spec_refs(&rname, Some(ts), None, &[], proc_span, &mut self.ctx.errors);
                let base = self.resolve_type_spec_or(
                    ts,
                    proc_span,
                    BaseType::Real(self.ctx.opts.default_real_kind),
                );
                FType::scalar(base)
            } else if let Some(base) = implicit_type_of(&self.implicit, &rname) {
                FType::scalar(base)
            } else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    proc_span,
                    format!("undeclared function result `{rname}` (IMPLICIT NONE is active)"),
                ));
                FType::scalar(BaseType::Real(self.ctx.opts.default_real_kind))
            };
            if rty.array.is_none()
                && let Some(ds) = self.dim_specs_map.get(&rname)
                && !ds.is_empty()
            {
                let env = self.const_env();
                rty.array = self.ctx.resolve_dims(ds, is_alloc || is_ptr, &env);
            }
            let raw_ds = self
                .dim_specs_map
                .get(&rname)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            validate_decl_storage_type(
                &rname,
                &rty,
                raw_ds,
                is_alloc,
                is_ptr,
                false,
                DeclRole::FuncResult,
                decl_spans.get(&rname).copied().unwrap_or(proc_span),
                &mut self.ctx.errors,
            );
            if self.is_elemental && (rty.is_array() || is_alloc || is_ptr) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    proc_span,
                    format!(
                        "ELEMENTAL function `{}` result must be scalar, non-ALLOCATABLE, and non-POINTER",
                        self.proc_name
                    ),
                ));
            }
            let lid = self.alloc_local(
                rname.clone(),
                rty.clone(),
                LocalStorage::Stack,
                is_alloc,
                is_ptr,
            );
            if !is_alloc
                && !is_ptr
                && !self.init_exprs_map.contains_key(&rname)
                && let Some(def_cv) = default_const_for_type(&rty, &self.ctx.types)
            {
                self.locals[lid.0 as usize].init_expr = Some(HirExpr::new(
                    FType::scalar(rty.base),
                    HirExprKind::Const(def_cv),
                    Span::DUMMY,
                ));
            }
            self.var_types.insert(rname, rty.clone());
            result_local = Some(lid);
            self.result_local = result_local;
            ret_type = rty;
        }

        // 7. Create locals for all COMMON block members first so their offsets accumulate across
        // repeated `COMMON /name/` statements in the same scoping unit.
        let mut common_vars: BTreeSet<String> = BTreeSet::new();
        let mut common_offsets: BTreeMap<CommonId, u64> = BTreeMap::new();
        for d in decls {
            if let DeclStmt::Common { blocks, span } = d {
                for blk in blocks {
                    let cid = self.ctx.get_or_create_common(blk.name.as_deref());
                    let mut off = *common_offsets.get(&cid).unwrap_or(&0);
                    for (vname, extra_dims) in &blk.items {
                        if declared_param_names.contains(vname) || f77_param_names.contains(vname) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("PARAMETER `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if param_name_set.contains(vname)
                            || func_result_name.as_deref() == Some(vname.as_str())
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!(
                                    "dummy argument or function result `{vname}` cannot appear in COMMON"
                                ),
                            ));
                            continue;
                        }
                        if local_explicit_ext.contains(vname) || local_explicit_intr.contains(vname)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("procedure `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if local_type_names.contains(vname) {
                            continue;
                        }
                        if common_vars.contains(vname) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!(
                                    "variable `{vname}` cannot appear more than once in COMMON"
                                ),
                            ));
                            continue;
                        }
                        self.constants.remove(vname);
                        if !extra_dims.is_empty() {
                            self.dim_specs_map.insert(vname.clone(), extra_dims.clone());
                        }
                        let ty = self.resolve_local_type(
                            vname,
                            &declared_types,
                            &attr_alloc,
                            &attr_ptr,
                            *span,
                        );
                        if !validate_storage_assoc_var(
                            "COMMON",
                            vname,
                            &ty,
                            attr_alloc.contains(vname),
                            attr_ptr.contains(vname),
                            false,
                            *span,
                            &mut self.ctx.errors,
                        ) {
                            continue;
                        }
                        let al = self.ctx.types.storage_align_of(&ty, false).max(1);
                        let sz = self.ctx.types.storage_size_of(&ty, false).max(1);
                        off = off.checked_next_multiple_of(al).unwrap_or(u64::MAX);
                        self.alloc_local(
                            vname.clone(),
                            ty.clone(),
                            LocalStorage::Common {
                                block: cid,
                                offset: off,
                            },
                            false,
                            false,
                        );
                        self.var_types.insert(vname.clone(), ty);
                        common_vars.insert(vname.clone());
                        off = off.saturating_add(sz);
                    }
                    common_offsets.insert(cid, off);
                    let cb = &mut self.ctx.commons[cid.0 as usize];
                    if off > cb.size {
                        cb.size = off;
                    }
                }
            }
        }

        // 8. Create locals for remaining explicitly declared variables.
        let mut decl_var_names: Vec<String> = declared_types.keys().cloned().collect();
        let mut seen_decl_names: BTreeSet<String> = declared_types.keys().cloned().collect();
        for n in self
            .dim_specs_map
            .keys()
            .chain(attr_alloc.iter())
            .chain(attr_ptr.iter())
            .chain(attr_target.iter())
            .chain(self.saved_vars.iter())
        {
            if seen_decl_names.insert(n.clone()) {
                decl_var_names.push(n.clone());
            }
        }
        for name in decl_var_names {
            if declared_param_names.contains(&name)
                || self.local_map.contains_key(&name)
                || self.external_names.contains_key(&name)
                || self.intrinsic_names.contains_key(&name)
                || local_type_names.contains(&name)
                || self.is_non_result_proc_name(&name)
            {
                continue;
            }
            let ty =
                self.resolve_local_type(&name, &declared_types, &attr_alloc, &attr_ptr, proc_span);
            let is_alloc = attr_alloc.contains(&name);
            let is_ptr = attr_ptr.contains(&name);
            let raw_ds = self
                .dim_specs_map
                .get(&name)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let role = if entry_param_names.contains(&name) {
                DeclRole::DummyParam
            } else {
                DeclRole::LocalVar
            };
            validate_decl_storage_type(
                &name,
                &ty,
                raw_ds,
                is_alloc,
                is_ptr,
                attr_value.contains(&name),
                role,
                decl_spans.get(&name).copied().unwrap_or(proc_span),
                &mut self.ctx.errors,
            );
            let is_static = (self.save_all || self.saved_vars.contains(&name))
                && !param_name_set.contains(&name)
                && !common_vars.contains(&name)
                && ty
                    .array
                    .as_ref()
                    .is_none_or(|a| a.const_len().is_some() || a.uses_descriptor())
                && !matches!(
                    ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                );

            let storage = if is_static {
                let gid = self.create_static_local_global(&name, &ty, is_alloc, is_ptr);
                if !is_alloc && !is_ptr && !self.init_exprs_map.contains_key(&name) {
                    self.ctx.globals[gid.0 as usize].init_bytes =
                        default_init_bytes_for_type(&ty, &self.ctx.types);
                }
                LocalStorage::Global(gid)
            } else {
                LocalStorage::Stack
            };
            let lid = self.alloc_local(name.clone(), ty.clone(), storage, is_alloc, is_ptr);
            if !is_static
                && !is_alloc
                && !is_ptr
                && !self.init_exprs_map.contains_key(&name)
                && let Some(def_cv) = default_const_for_type(&ty, &self.ctx.types)
            {
                self.locals[lid.0 as usize].init_expr = Some(HirExpr::new(
                    FType::scalar(ty.base),
                    HirExprKind::Const(def_cv),
                    Span::DUMMY,
                ));
            }
            self.var_types.insert(name, ty);
        }

        // 9. Process EQUIVALENCE statements.
        self.process_equivalences(
            decls,
            &declared_types,
            &attr_alloc,
            &attr_ptr,
            &local_type_names,
        );

        // 10. Process inline entity initializers (`= expr`, `/ data /`) and `DATA` statements
        // (both in specification part and interleaved in executable body).
        let (once_init_stmts, data_init_names) = self.process_initializations(
            decls,
            raw_body,
            &declared_types,
            &attr_alloc,
            &attr_ptr,
            &local_type_names,
        );

        // 11. Evaluate runtime dimension bounds (`dim_exprs`) and dynamic `char_len_expr`
        // for all locals (now that all dummy parameters and locals exist!).
        let n_locals = self.locals.len();
        for idx in 0..n_locals {
            let name = self.locals[idx].name.clone();
            if let Some(ds_list) = self.dim_specs_map.get(&name).cloned() {
                self.locals[idx].dim_exprs = self.lower_dim_specs(&ds_list);
            }
            if matches!(
                self.locals[idx].ty.base,
                BaseType::Character(CharLen::Dynamic)
            ) && let Some(CharLenSpec::Expr(le)) = self.char_len_specs_map.get(&name).cloned()
            {
                self.locals[idx].char_len_expr =
                    Some(self.lower_scalar_int_index(&le, "CHARACTER length"));
            }
        }

        // 12. Extract F77 statement functions at the start of executable statements
        // (DATA and FORMAT statements may be interleaved per ISO 1539 Table 2.1).
        let mut exec_start = 0usize;
        while exec_start < raw_body.len() {
            if matches!(
                raw_body[exec_start].kind,
                StmtKind::Data(_) | StmtKind::Format { .. }
            ) {
                exec_start += 1;
                continue;
            }
            if let Some((fname, args, rhs)) = self.stmt_func_candidate(
                &raw_body[exec_start],
                &param_name_set,
                &attr_alloc,
                &attr_ptr,
                &attr_target,
                |n| {
                    local_explicit_proc.contains(n)
                        || common_vars.contains(n)
                        || data_init_names.contains(n)
                        || self.local_map.get(n).is_some_and(|lid| {
                            self.equiv_groups
                                .iter()
                                .any(|g| g.members.iter().any(|(ml, _)| ml == lid))
                        })
                },
            ) {
                let sf_span = raw_body[exec_start].span;
                let sf_params: Vec<String> = args
                    .iter()
                    .filter_map(|a| match a {
                        CallArg::Value {
                            expr:
                                Expr {
                                    kind: ExprKind::Var(v),
                                    ..
                                },
                            ..
                        } => Some(v.clone()),
                        _ => None,
                    })
                    .collect();
                if self.stmt_funcs.contains_key(fname) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sf_span,
                        format!("duplicate statement function `{fname}`"),
                    ));
                    exec_start += 1;
                    continue;
                }
                let mut seen_sf_params = BTreeSet::new();
                let mut sf_param_types = Vec::with_capacity(sf_params.len());
                for p in &sf_params {
                    if !seen_sf_params.insert(p.as_str()) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sf_span,
                            format!(
                                "duplicate dummy argument `{p}` in statement function `{fname}`"
                            ),
                        ));
                    }
                    let p_base = declared_types
                        .get(p)
                        .filter(|t| t.base != BaseType::Procedure)
                        .map(|t| t.base)
                        .or_else(|| {
                            self.local_map
                                .get(p)
                                .map(|&lid| self.locals[lid.0 as usize].ty.base)
                                .filter(|&b| b != BaseType::Procedure)
                        })
                        .or_else(|| {
                            self.var_types
                                .get(p)
                                .filter(|t| t.base != BaseType::Procedure)
                                .map(|t| t.base)
                        })
                        .or_else(|| self.constants.get(p).map(|c| c.ftype().base))
                        .or_else(|| implicit_type_of(&self.implicit, p))
                        .unwrap_or_else(|| {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                sf_span,
                                format!(
                                    "undeclared dummy argument `{p}` in statement function `{fname}` (IMPLICIT NONE is active)"
                                ),
                            ));
                            BaseType::INT4
                        });
                    sf_param_types.push(p_base);
                }
                let target_base = declared_types
                    .get(fname)
                    .map(|t| t.base)
                    .or_else(|| implicit_type_of(&self.implicit, fname));
                if target_base.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sf_span,
                        format!(
                            "undeclared statement function `{fname}` (IMPLICIT NONE is active)"
                        ),
                    ));
                }
                if let Some(lid) = self.local_map.remove(fname)
                    && let LocalStorage::Global(gid) = self.locals[lid.0 as usize].storage
                {
                    self.ctx.globals[gid.0 as usize].is_external_only = true;
                }
                self.var_types.remove(fname);
                self.shadowed_host_names.insert(fname.clone());
                self.non_intr_entities.insert(fname.clone());

                let mut saved_sf_params = ConstructVarShadow::new();
                let base_locals_len = self.locals.len();
                let mut p_lids = Vec::with_capacity(sf_params.len());
                let mut remap: BTreeMap<LocalId, LocalId> = BTreeMap::new();
                for (idx, (p, &p_base)) in sf_params.iter().zip(sf_param_types.iter()).enumerate() {
                    let lid =
                        self.bind_construct_loop_var(p, p_base, "__sf_arg", &mut saved_sf_params);
                    p_lids.push(lid);
                    remap.insert(lid, LocalId(STMT_FN_PARAM_BASE | (idx as u32)));
                }
                for &lid in &p_lids {
                    self.intent_in_lids.insert(lid);
                }
                self.expanding_stmt_fns.insert(fname.clone());
                let mut hir_sf_body = self.lower_expr(rhs);
                self.expanding_stmt_fns.remove(fname);
                for &lid in &p_lids {
                    self.intent_in_lids.remove(&lid);
                }
                self.restore_construct_loop_vars(saved_sf_params);
                if is_null_intrinsic(&hir_sf_body) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sf_span,
                        format!("statement function `{fname}` body cannot be NULL()"),
                    ));
                } else if !hir_sf_body.ty.is_scalar() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sf_span,
                        format!("statement function `{fname}` body must be scalar"),
                    ));
                } else if let Some(tb) = target_base {
                    if !const_base_assignable(hir_sf_body.ty.base, tb, &self.ctx.types) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sf_span,
                            format!(
                                "incompatible expression type for statement function `{fname}`"
                            ),
                        ));
                    } else if (tb.is_numeric() && hir_sf_body.ty.base.is_numeric())
                        || (tb.is_logical() && hir_sf_body.ty.base.is_logical())
                    {
                        hir_sf_body = Self::coerce_expr_base(hir_sf_body, tb);
                    } else if let BaseType::Character(CharLen::Const(tlen)) = tb
                        && hir_sf_body.ty.base.is_character()
                    {
                        hir_sf_body = resize_char_expr(hir_sf_body, tlen, sf_span);
                    }
                }
                remap_hir_expr_locals(&mut hir_sf_body, &remap);
                if self.locals.len() == base_locals_len + p_lids.len() {
                    self.locals.truncate(base_locals_len);
                } else {
                    for lid in p_lids {
                        let loc = &mut self.locals[lid.0 as usize];
                        loc.ty = FType::scalar(BaseType::INT4);
                        loc.is_allocatable = false;
                        loc.is_pointer = false;
                        loc.dim_exprs.clear();
                        loc.char_len_expr = None;
                        loc.init_expr = None;
                    }
                }
                self.stmt_funcs.insert(
                    fname.clone(),
                    StmtFuncDef {
                        param_types: sf_param_types,
                        body: hir_sf_body,
                    },
                );
                exec_start += 1;
            } else {
                break;
            }
        }

        // 13. Lower executable body statements.
        let mut hir_body = once_init_stmts;
        hir_body.extend(self.lower_stmts(&raw_body[exec_start..]));

        // 14. Analyze internal `CONTAINS` subprograms with unified host capture table!
        if !internal_jobs.is_empty() {
            let child_pids: Vec<ProcId> = internal_jobs.iter().map(|&(_, pid)| pid).collect();
            let mut host_view = HostView {
                host_locals: &mut self.locals,
                host_local_map: &self.local_map,
                host_constants: &self.constants,
                host_derived: &self.derived_map,
                host_mod_vars: &self.mod_vars,
                host_procs: &self.visible_procs,
                host_generics: &self.generics,
                host_operators: &self.operators,
                host_assignments: &self.assignments,
                host_implicit: &self.implicit,
                host_external_names: &self.external_names,
                host_intrinsic_names: &self.intrinsic_names,
                host_non_intr_entities: &self.non_intr_entities,
                host_stmt_funcs: &self.stmt_funcs,
                host_var_types: &self.var_types,
                host_optional_lids: &self.optional_param_lids,
                host_intent_in_lids: &self.intent_in_lids,
                shared_captures: Vec::new(),
                shared_capture_map: BTreeMap::new(),
            };
            let host_mod_name = self.enclosing_module.clone();
            for (sub, sub_pid) in internal_jobs {
                ProcAnalyzer::analyze_subprogram(
                    self.ctx,
                    sub,
                    host_mod_name.as_deref(),
                    Some(&mut host_view),
                    sub_pid,
                );
            }
            let unified_captures = host_view.shared_captures;
            for pid in child_pids {
                self.ctx.procs[pid.0 as usize].host_captures = unified_captures.clone();
            }
        }

        // 15. Commit completed HIR procedure into `self.ctx.procs`.
        let hp = &mut self.ctx.procs[self.proc_id.0 as usize];
        hp.params = hir_params;
        hp.locals = core::mem::take(&mut self.locals);
        hp.result_local = result_local;
        hp.ret_type = ret_type;
        hp.ret_is_pointer = ret_is_pointer;
        hp.ret_is_allocatable = ret_is_allocatable;
        hp.formats = core::mem::take(&mut self.formats);
        hp.equiv_groups = core::mem::take(&mut self.equiv_groups);
        hp.body = hir_body;
    }

    fn proc_scope(&self) -> ConstProcScope<'_> {
        proc_scope!(self)
    }

    fn const_env(&self) -> ConstEnv<'_> {
        self.ctx
            .const_env(&self.constants, &self.var_types, &self.derived_map)
            .with_implicit(&self.implicit)
            .with_proc_scope(self.proc_scope())
    }

    fn lower_dim_specs(&mut self, ds_list: &[DimSpec]) -> Vec<HirDimExpr> {
        let mut hdims = Vec::with_capacity(ds_list.len());
        for ds in ds_list {
            let (lower_opt, upper_opt) = match ds {
                DimSpec::Explicit { lower, upper } => (lower.as_ref(), Some(upper)),
                DimSpec::AssumedSize { lower } | DimSpec::Deferred { lower } => {
                    (lower.as_ref(), None)
                }
                DimSpec::AssumedRank => continue,
            };
            let lo = match lower_opt {
                Some(le) => self.lower_scalar_int_index(le, "array lower bound"),
                None => HirExpr::new(
                    FType::scalar(BaseType::INT8),
                    HirExprKind::Const(ConstVal::Int(1, 8)),
                    Span::DUMMY,
                ),
            };
            let hi = upper_opt.map(|u| self.lower_scalar_int_index(u, "array upper bound"));
            hdims.push(HirDimExpr {
                lower: lo,
                upper: hi,
            });
        }
        hdims
    }

    fn alloc_local(
        &mut self,
        name: String,
        ty: FType,
        storage: LocalStorage,
        is_allocatable: bool,
        is_pointer: bool,
    ) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id,
            name: name.clone(),
            ty,
            storage,
            is_allocatable,
            is_pointer,
            is_block_scoped: false,
            dim_exprs: Vec::new(),
            char_len_expr: None,
            init_expr: None,
        });
        self.local_map.insert(name, id);
        id
    }

    fn resolve_local_type(
        &mut self,
        name: &str,
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        span: Span,
    ) -> FType {
        let mut ft = if let Some(ft) = declared_types.get(name) {
            ft.clone()
        } else if let Some(base) = implicit_type_of(&self.implicit, name) {
            FType::scalar(base)
        } else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("undeclared variable `{name}` (IMPLICIT NONE is active)"),
            ));
            FType::scalar(BaseType::Real(self.ctx.opts.default_real_kind))
        };
        if ft.array.is_none()
            && let Some(ds) = self.dim_specs_map.get(name)
            && !ds.is_empty()
        {
            let env = self.const_env();
            ft.array = self.ctx.resolve_dims(
                ds,
                attr_alloc.contains(name) || attr_ptr.contains(name),
                &env,
            );
        }
        ft
    }

    fn create_static_local_global(
        &mut self,
        name: &str,
        ty: &FType,
        is_allocatable: bool,
        is_pointer: bool,
    ) -> GlobalId {
        alloc_static_local_global(
            &mut self.ctx.globals,
            &mut self.ctx.next_anon_id,
            &self.proc_link_name,
            name,
            ty,
            is_allocatable,
            is_pointer,
        )
    }

    fn is_array_name(&self, name: &str) -> bool {
        if let Some(&lid) = self.local_map.get(name) {
            return self.locals[lid.0 as usize].ty.is_array();
        }
        if self
            .constants
            .get(name)
            .is_some_and(|c| matches!(c, ConstVal::Array { .. }))
        {
            return true;
        }
        if let Some(mv) = self.mod_vars.get(name) {
            return mv.ty.is_array();
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            return h.host_locals[hlid.0 as usize].ty.is_array();
        }
        false
    }

    fn process_equivalences(
        &mut self,
        decls: &[DeclStmt],
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        local_type_names: &BTreeSet<String>,
    ) {
        // Pre-materialize all referenced locals once so offset evaluation borrows maps immutably.
        let mut invalid_equiv: BTreeSet<String> = BTreeSet::new();
        for d in decls {
            if let DeclStmt::Equivalence {
                groups: eq_grps, ..
            } = d
            {
                for grp in eq_grps {
                    for item in grp {
                        if let Some(name) = root_var_name(item) {
                            let is_param_const = !self.local_map.contains_key(&name)
                                && self.constants.contains_key(&name);
                            let is_dummy = self.local_map.get(&name).is_some_and(|&lid| {
                                matches!(
                                    self.locals[lid.0 as usize].storage,
                                    LocalStorage::Param { .. }
                                )
                            });
                            let is_func_res = self.is_func_result_name(&name);
                            let is_proc_or_type = local_type_names.contains(&name)
                                || self.external_names.contains_key(&name)
                                || self.intrinsic_names.contains_key(&name)
                                || self.is_non_result_proc_name(&name);
                            if is_param_const || is_dummy || is_func_res || is_proc_or_type {
                                if !local_type_names.contains(&name)
                                    && !self.is_non_result_proc_name(&name)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        item.span,
                                        format!(
                                            "PARAMETER, dummy argument, function result, or procedure `{name}` cannot appear in EQUIVALENCE"
                                        ),
                                    ));
                                }
                                invalid_equiv.insert(name);
                                continue;
                            }
                            let lid = self.ensure_local_for_decl(
                                &name,
                                declared_types,
                                attr_alloc,
                                attr_ptr,
                                item.span,
                            );
                            let loc_ty = self.locals[lid.0 as usize].ty.clone();
                            let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
                            let loc_ptr = self.locals[lid.0 as usize].is_pointer;
                            if !validate_storage_assoc_var(
                                "EQUIVALENCE",
                                &name,
                                &loc_ty,
                                loc_alloc,
                                loc_ptr,
                                false,
                                item.span,
                                &mut self.ctx.errors,
                            ) {
                                invalid_equiv.insert(name);
                            }
                        }
                    }
                }
            }
        }
        // Collect all EQUIVALENCE pairs `(var_a, byte_off_a) <-> (var_b, byte_off_b)`.
        let mut groups: Vec<Vec<(LocalId, i64)>> = Vec::new();
        let mut eq_bad_spans: Vec<Span> = Vec::new();
        {
            let env = self.const_env();
            for d in decls {
                if let DeclStmt::Equivalence {
                    groups: eq_grps, ..
                } = d
                {
                    for grp in eq_grps {
                        let mut parsed = Vec::new();
                        for item in grp {
                            let mut var_rejected = false;
                            if let Some((lid, _, boff)) =
                                eval_equiv_offset(item, &env, &mut |name, _sp| {
                                    if invalid_equiv.contains(name) {
                                        var_rejected = true;
                                        return None;
                                    }
                                    let Some(&lid) = self.local_map.get(name) else {
                                        var_rejected = true;
                                        return None;
                                    };
                                    Some((lid, self.locals[lid.0 as usize].ty.clone()))
                                })
                            {
                                parsed.push((lid, boff));
                            } else if !var_rejected {
                                eq_bad_spans.push(item.span);
                            }
                        }
                        if parsed.len() >= 2 {
                            groups.push(parsed);
                        }
                    }
                }
            }
        }
        for sp in eq_bad_spans {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                sp,
                String::from("invalid EQUIVALENCE object or subscript"),
            ));
        }
        if groups.is_empty() {
            return;
        }

        // Merge overlapping groups using relative offset propagation.
        let proc_span = self.ctx.procs[self.proc_id.0 as usize].span;
        let (comps, has_conflict) = solve_equiv_components(&groups);
        if has_conflict {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                proc_span,
                String::from("conflicting offsets in EQUIVALENCE"),
            ));
        }
        for comp in comps {
            // Check if any member already lives in a COMMON block.
            let mut common_anchor: Option<(CommonId, i64)> = None;
            let mut equiv_bad = false;
            for &(lid, rel) in &comp {
                if let LocalStorage::Common { block, offset } = self.locals[lid.0 as usize].storage
                {
                    let cand_base = (offset as i64).saturating_sub(rel);
                    if let Some((prev_blk, prev_base)) = common_anchor {
                        if prev_blk != block || prev_base != cand_base {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                proc_span,
                                String::from("conflicting or cross-COMMON EQUIVALENCE"),
                            ));
                            equiv_bad = true;
                            break;
                        }
                    } else {
                        common_anchor = Some((block, cand_base));
                    }
                }
            }
            if equiv_bad {
                continue;
            }

            if let Some((cid, base_off)) = common_anchor {
                if comp
                    .iter()
                    .any(|&(_, rel)| base_off.saturating_add(rel) < 0)
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        proc_span,
                        String::from("EQUIVALENCE cannot extend COMMON block below its start"),
                    ));
                    continue;
                }
                for &(lid, rel) in &comp {
                    let off = base_off.saturating_add(rel).max(0) as u64;
                    let loc_ty = self.locals[lid.0 as usize].ty.clone();
                    let sz = self.ctx.types.storage_size_of(&loc_ty, false).max(1);
                    let prev_storage = self.locals[lid.0 as usize].storage.clone();
                    let prev_init = self.locals[lid.0 as usize].init_expr.take();
                    self.locals[lid.0 as usize].storage = LocalStorage::Common {
                        block: cid,
                        offset: off,
                    };
                    let mut init_slice: Option<Vec<u8>> = None;
                    if let LocalStorage::Global(gid) = prev_storage {
                        let g = &mut self.ctx.globals[gid.0 as usize];
                        init_slice = g.init_bytes.take();
                        g.is_external_only = true;
                    } else if let Some(HirExpr {
                        kind: HirExprKind::Const(cv),
                        ..
                    }) = prev_init
                        && sz <= MAX_STATIC_OBJECT_BYTES
                    {
                        let mut buf = alloc::vec![0u8; sz as usize];
                        write_const_to_bytes(&cv, &loc_ty, &self.ctx.types, &mut buf);
                        init_slice = Some(buf);
                    }
                    let cb = &mut self.ctx.commons[cid.0 as usize];
                    merge_common_init_bytes(cb, off, sz, init_slice, true);
                }
            } else {
                let min_rel = comp.iter().map(|&(_, r)| r).min().unwrap_or(0);
                let mut max_end = 0u64;
                let mut max_align = 1u64;
                let mut members = Vec::with_capacity(comp.len());
                let mut any_static = false;
                for &(lid, rel) in &comp {
                    let off = rel.saturating_sub(min_rel).max(0) as u64;
                    let loc = &self.locals[lid.0 as usize];
                    if matches!(loc.storage, LocalStorage::Global(_))
                        || self.save_all
                        || self.saved_vars.contains(&loc.name)
                    {
                        any_static = true;
                    }
                    let sz = self.ctx.types.storage_size_of(&loc.ty, false).max(1);
                    let al = self.ctx.types.storage_align_of(&loc.ty, false).max(1);
                    let end = off.saturating_add(sz);
                    if end > max_end {
                        max_end = end;
                    }
                    if al > max_align {
                        max_align = al;
                    }
                    members.push((lid, off));
                }
                if any_static {
                    self.promote_equiv_members_to_common(&members, max_end, max_align);
                } else {
                    self.equiv_groups.push(HirEquivGroup {
                        size: max_end.max(1),
                        align: max_align,
                        members,
                    });
                }
            }
        }
    }

    fn promote_equiv_members_to_common(
        &mut self,
        members: &[(LocalId, u64)],
        size: u64,
        align: u64,
    ) -> CommonId {
        let mut w = LocalInitWriter {
            proc_link_name: &self.proc_link_name,
            local_map: &self.local_map,
            locals: &mut self.locals,
            equiv_groups: &mut self.equiv_groups,
            globals: &mut self.ctx.globals,
            commons: &mut self.ctx.commons,
            next_anon_id: &mut self.ctx.next_anon_id,
            types: &self.ctx.types,
        };
        w.promote_equiv_members_to_common(members, size, align)
    }

    fn ensure_local_for_decl(
        &mut self,
        name: &str,
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        span: Span,
    ) -> LocalId {
        if let Some(&lid) = self.local_map.get(name) {
            return lid;
        }
        let ty = self.resolve_local_type(name, declared_types, attr_alloc, attr_ptr, span);
        let is_alloc = attr_alloc.contains(name);
        let is_ptr = attr_ptr.contains(name);
        let lid = self.alloc_local(
            String::from(name),
            ty.clone(),
            LocalStorage::Stack,
            is_alloc,
            is_ptr,
        );
        self.var_types.insert(String::from(name), ty);
        lid
    }

    /// Wrap a static `SAVE` variable's runtime initializer in a one-time static guard.
    fn emit_once_guarded_init(&mut self, tag: &str, init_stmt: HirStmt, span: Span) -> HirStmt {
        let flag_ty = FType::scalar(BaseType::Integer(1));
        let fg_name = format!("{tag}_done");
        let fgid = self.create_static_local_global(&fg_name, &flag_ty, false, false);
        let flid = self.alloc_local(
            fg_name,
            flag_ty.clone(),
            LocalStorage::Global(fgid),
            false,
            false,
        );
        let flag_e = HirExpr::new(flag_ty.clone(), HirExprKind::Local(flid), span);
        let cond = HirExpr::new(
            FType::scalar(BaseType::LOGICAL4),
            HirExprKind::Binary {
                op: BinaryOp::Eq,
                lhs: Box::new(flag_e.clone()),
                rhs: Box::new(HirExpr::new(
                    flag_ty.clone(),
                    HirExprKind::Const(ConstVal::Int(0, 1)),
                    span,
                )),
            },
            span,
        );
        let set_done = HirStmt {
            label: None,
            kind: HirStmtKind::Assign {
                lhs: flag_e,
                rhs: HirExpr::new(flag_ty, HirExprKind::Const(ConstVal::Int(1, 1)), span),
            },
            span,
        };
        HirStmt {
            label: None,
            kind: HirStmtKind::If {
                cond,
                then_body: alloc::vec![set_done, init_stmt],
                else_ifs: Vec::new(),
                else_body: Vec::new(),
                end_label: None,
            },
            span,
        }
    }

    fn process_initializations(
        &mut self,
        decls: &[DeclStmt],
        raw_body: &[Stmt],
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        local_type_names: &BTreeSet<String>,
    ) -> (Vec<HirStmt>, BTreeSet<String>) {
        let mut once_inits = Vec::new();
        // Inline `= expr` and `/ data /` initializers on TypeDecls.
        let inits: Vec<(String, EntityInit)> = self
            .init_exprs_map
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (name, init) in inits {
            let Some(&lid) = self.local_map.get(&name) else {
                continue;
            };
            let ty = self.locals[lid.0 as usize].ty.clone();
            let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
            let loc_ptr = self.locals[lid.0 as usize].is_pointer;
            if !loc_alloc
                && !loc_ptr
                && (matches!(ty.base, BaseType::Character(CharLen::Dynamic))
                    || ty.array.as_ref().is_some_and(|a| a.const_len().is_none()))
            {
                let ispan = match &init {
                    EntityInit::Value(e) | EntityInit::Pointer(e) => e.span,
                    EntityInit::DataVals(dv) => dv.first().map_or(Span::DUMMY, |d| d.value.span),
                };
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ispan,
                    format!("automatic object `{name}` cannot have an explicit initializer"),
                ));
                continue;
            }
            let is_static = matches!(self.locals[lid.0 as usize].storage, LocalStorage::Global(_));
            let cv = {
                let env = self.const_env();
                match &init {
                    EntityInit::Value(e) => eval_const_expr(e, &env),
                    EntityInit::Pointer(e) => is_null_ast_expr(e, &env).then_some(ConstVal::Null),
                    EntityInit::DataVals(dv) => coerce_data_vals_init(dv, &ty, &env),
                }
            };
            if let Some(val) = cv {
                let valid_val = if let EntityInit::Value(e) = &init {
                    let c = coerce_compact_entity_init(val, &ty, &self.ctx.types);
                    if c.is_none() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            format!("incompatible initializer for `{name}`"),
                        ));
                    }
                    c
                } else {
                    Some(val)
                };
                if let Some(v) = valid_val {
                    self.write_init_to_local(lid, 0, None, None, &v, true);
                }
            } else if let EntityInit::DataVals(_) = &init {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    self.ctx.procs[self.proc_id.0 as usize].span,
                    format!("invalid or non-constant DATA initializer for `{name}`"),
                ));
            } else if let EntityInit::Value(e) = &init {
                // Non-constant local initialization expression.
                let he = self.lower_expr(e);
                self.reject_assumed_size(&he, "variable initializer");
                if is_null_intrinsic(&he)
                    || !const_base_assignable(he.ty.base, ty.base, &self.ctx.types)
                    || (he.ty.is_array() && he.ty.rank() != ty.rank())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        format!("incompatible initializer for `{name}`"),
                    ));
                }
                let coerced = if (ty.base.is_numeric() && he.ty.base.is_numeric())
                    || (ty.base.is_logical() && he.ty.base.is_logical())
                {
                    Self::coerce_expr_base(he, ty.base)
                } else {
                    he
                };
                if is_static {
                    let stmt = HirStmt {
                        label: None,
                        kind: HirStmtKind::Assign {
                            lhs: HirExpr::new(ty, HirExprKind::Local(lid), e.span),
                            rhs: coerced,
                        },
                        span: e.span,
                    };
                    let tag = format!("__init_{name}");
                    once_inits.push(self.emit_once_guarded_init(&tag, stmt, e.span));
                } else {
                    self.locals[lid.0 as usize].init_expr = Some(coerced);
                }
            } else if let EntityInit::Pointer(e) = &init {
                let he = self.lower_pointer_rhs(ty.base, e);
                if is_null_intrinsic(&he) && !is_moldless_null_intrinsic(&he) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from("NULL() in pointer initializer cannot have MOLD argument"),
                    ));
                }
                let lhs_e = HirExpr::new(ty, HirExprKind::Local(lid), e.span);
                self.check_pointer_assign_compat(
                    &lhs_e,
                    &he,
                    expr_has_paren_in_designator(e),
                    e.span,
                );
                if is_static {
                    let stmt = HirStmt {
                        label: None,
                        kind: HirStmtKind::PointerAssign {
                            lhs: lhs_e,
                            rhs: he,
                        },
                        span: e.span,
                    };
                    let tag = format!("__init_{name}");
                    once_inits.push(self.emit_once_guarded_init(&tag, stmt, e.span));
                } else {
                    self.locals[lid.0 as usize].init_expr = Some(he);
                }
            }
        }

        // `DATA` statements in both specification part and executable body.
        let mut all_groups: Vec<(&DataGroup, bool)> = Vec::new();
        for d in decls {
            if let DeclStmt::Data { groups, .. } = d {
                for g in groups {
                    all_groups.push((g, false));
                }
            }
        }
        let mut body_groups: Vec<&DataGroup> = Vec::new();
        collect_body_data(raw_body, &mut body_groups);
        for g in body_groups {
            all_groups.push((g, true));
        }

        let mut data_init_names: BTreeSet<String> = BTreeSet::new();
        for (grp, from_body) in all_groups {
            collect_data_target_names(&grp.targets, &mut data_init_names);
            let mut dv_errs = Vec::new();
            let vals = {
                let env = self.const_env();
                expand_data_vals(&grp.values, &env, &mut dv_errs)
            };
            self.ctx.errors.extend(dv_errs);
            let mut val_idx = 0usize;
            for tgt in &grp.targets {
                self.apply_data_target(
                    tgt,
                    &vals,
                    &mut val_idx,
                    declared_types,
                    attr_alloc,
                    attr_ptr,
                    local_type_names,
                    from_body,
                    false,
                );
            }
        }
        (once_inits, data_init_names)
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_data_target(
        &mut self,
        target: &DataTarget,
        vals: &[ExpandedDataVal],
        val_idx: &mut usize,
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        local_type_names: &BTreeSet<String>,
        from_body: bool,
        in_block: bool,
    ) {
        let mut target_names = Vec::new();
        collect_data_target_name_spans(target, &mut target_names);
        let mut invalid_data: BTreeSet<String> = BTreeSet::new();
        let data_span = target_names.first().map_or(Span::DUMMY, |&(_, sp)| sp);
        for (name, sp) in target_names {
            let is_param_const =
                !self.local_map.contains_key(&name) && self.constants.contains_key(&name);
            let is_dummy = self.local_map.get(&name).is_some_and(|&lid| {
                matches!(
                    self.locals[lid.0 as usize].storage,
                    LocalStorage::Param { .. }
                )
            });
            let is_func_res = self
                .local_map
                .get(&name)
                .is_some_and(|&lid| self.result_local == Some(lid));
            let is_non_res_proc = !in_block
                && !self.local_map.contains_key(&name)
                && self.is_non_result_proc_name(&name);
            let is_proc_or_type = local_type_names.contains(&name)
                || is_non_res_proc
                || self.external_names.contains_key(&name)
                || self.intrinsic_names.contains_key(&name)
                || (!self.local_map.contains_key(&name)
                    && (self.visible_procs.contains_key(&name)
                        || self.generics.contains_key(&name)
                        || self.is_visible_stmt_func(&name)));
            if is_param_const || is_dummy || is_func_res || is_proc_or_type {
                if from_body || (!local_type_names.contains(&name) && !is_non_res_proc) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sp,
                        format!(
                            "PARAMETER, dummy argument, function result, derived type, or procedure `{name}` cannot be initialized by DATA"
                        ),
                    ));
                }
                invalid_data.insert(name);
                continue;
            }
            let had_local = self.local_map.contains_key(&name);
            let lid = self.ensure_local_for_decl(&name, declared_types, attr_alloc, attr_ptr, sp);
            if in_block && !had_local {
                self.locals[lid.0 as usize].is_block_scoped = true;
            }
            let loc_ty = self.locals[lid.0 as usize].ty.clone();
            let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
            let loc_ptr = self.locals[lid.0 as usize].is_pointer;
            if !validate_storage_assoc_var(
                "DATA",
                &name,
                &loc_ty,
                loc_alloc,
                loc_ptr,
                true,
                sp,
                &mut self.ctx.errors,
            ) {
                invalid_data.insert(name);
            }
        }
        let def_i = self.ctx.opts.default_int_kind;
        let def_r = self.ctx.opts.default_real_kind;
        let mut data_errs: Vec<FortranError> = Vec::new();
        let mut reported_val_err = false;
        let mut writer = LocalInitWriter {
            proc_link_name: &self.proc_link_name,
            local_map: &self.local_map,
            locals: &mut self.locals,
            equiv_groups: &mut self.equiv_groups,
            globals: &mut self.ctx.globals,
            commons: &mut self.ctx.commons,
            next_anon_id: &mut self.ctx.next_anon_id,
            types: &self.ctx.types,
        };
        let bad_spans = apply_data_target_with(
            &mut writer,
            target,
            vals,
            val_idx,
            &self.constants,
            &self.var_types,
            &self.derived_map,
            Some(&self.implicit),
            proc_scope!(self),
            &self.ctx.types,
            def_i,
            def_r,
            |w, name, _span| {
                if invalid_data.contains(name) {
                    return None;
                }
                let &lid = w.local_map.get(name)?;
                let loc = &w.locals[lid.0 as usize];
                Some((lid, loc.ty.clone(), loc.is_pointer))
            },
            |w, lid, byte_off, elem_base, width_override, edv| {
                if w.locals[lid.0 as usize].is_pointer {
                    if edv.is_null_call && byte_off == 0 && width_override.is_none() {
                        w.write_init_to_local(lid, 0, None, None, &edv.val, true);
                    } else {
                        data_errs.push(FortranError::new(
                            Phase::Sema,
                            data_span,
                            format!(
                                "DATA initializer for POINTER `{}` must be NULL()",
                                w.locals[lid.0 as usize].name
                            ),
                        ));
                    }
                    return;
                }
                if !validate_data_scalar_val(
                    edv,
                    elem_base,
                    w.types,
                    &w.locals[lid.0 as usize].name,
                    data_span,
                    &mut data_errs,
                    &mut reported_val_err,
                ) {
                    return;
                }
                w.write_init_to_local(
                    lid,
                    byte_off,
                    Some(elem_base),
                    width_override,
                    &edv.val,
                    false,
                );
            },
        );
        for bsp in bad_spans {
            data_errs.push(FortranError::new(
                Phase::Sema,
                bsp,
                String::from("invalid DATA target designator or subscript"),
            ));
        }
        self.ctx.errors.extend(data_errs);
    }

    fn write_init_to_local(
        &mut self,
        lid: LocalId,
        byte_off: usize,
        elem_base_override: Option<BaseType>,
        width_override: Option<usize>,
        val: &ConstVal,
        whole: bool,
    ) {
        let mut writer = LocalInitWriter {
            proc_link_name: &self.proc_link_name,
            local_map: &self.local_map,
            locals: &mut self.locals,
            equiv_groups: &mut self.equiv_groups,
            globals: &mut self.ctx.globals,
            commons: &mut self.ctx.commons,
            next_anon_id: &mut self.ctx.next_anon_id,
            types: &self.ctx.types,
        };
        writer.write_init_to_local(
            lid,
            byte_off,
            elem_base_override,
            width_override,
            val,
            whole,
        );
    }

    fn lower_stmts(&mut self, stmts: &[Stmt]) -> Vec<HirStmt> {
        let mut out = Vec::with_capacity(stmts.len());
        for s in stmts {
            if let Some(hs) = self.lower_stmt(s) {
                out.push(hs);
            }
        }
        out
    }

    fn lower_stmt(&mut self, stmt: &Stmt) -> Option<HirStmt> {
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

    fn validate_where_ast_body(&mut self, stmts: &[Stmt]) {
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

    fn validate_forall_ast_body(&mut self, stmts: &[Stmt]) {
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

    fn validate_where_body(&mut self, stmts: &[HirStmt], mask_rank: usize) {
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

    fn bind_raw_keyword_args<'e>(
        &mut self,
        raw_args: &'e [CallArg],
        keywords: &[&str],
        callee_label: &str,
        span: Span,
    ) -> Vec<Option<&'e Expr>> {
        let mut slots: Vec<Option<&'e Expr>> = alloc::vec![None; keywords.len()];
        let mut pos = 0usize;
        let mut seen_kw = false;
        for a in raw_args {
            let CallArg::Value { keyword, expr } = a else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("invalid argument in `{callee_label}`"),
                ));
                continue;
            };
            if let Some(kw) = keyword {
                seen_kw = true;
                if let Some(idx) = keywords.iter().position(|&k| k == kw) {
                    if slots[idx].is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!("duplicate keyword argument `{kw}` in `{callee_label}`"),
                        ));
                    } else {
                        slots[idx] = Some(expr);
                    }
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("unknown keyword argument `{kw}` in `{callee_label}`"),
                    ));
                }
            } else if seen_kw {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("positional argument after keyword argument in `{callee_label}`"),
                ));
            } else if pos >= slots.len() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("too many arguments in `{callee_label}`"),
                ));
            } else if slots[pos].is_some() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("duplicate argument in `{callee_label}`"),
                ));
                pos += 1;
            } else {
                slots[pos] = Some(expr);
                pos += 1;
            }
        }
        slots
    }

    fn lower_intrinsic_sub(
        &mut self,
        kind: IntrinsicSubKind,
        keywords: &[&str],
        raw_args: &[CallArg],
        span: Span,
    ) -> HirStmtKind {
        let label = match kind {
            IntrinsicSubKind::CpuTime => "CPU_TIME",
            IntrinsicSubKind::SystemClock => "SYSTEM_CLOCK",
            IntrinsicSubKind::DateAndTime => "DATE_AND_TIME",
            IntrinsicSubKind::RandomNumber => "RANDOM_NUMBER",
            IntrinsicSubKind::RandomSeed => "RANDOM_SEED",
            IntrinsicSubKind::GetCommandArgument => "GET_COMMAND_ARGUMENT",
            IntrinsicSubKind::GetEnvironmentVariable => "GET_ENVIRONMENT_VARIABLE",
            IntrinsicSubKind::MoveAlloc => "MOVE_ALLOC",
            IntrinsicSubKind::Mvbits => "MVBITS",
            IntrinsicSubKind::CFPointer => "C_F_POINTER",
            IntrinsicSubKind::Exit => "EXIT",
            IntrinsicSubKind::ExecuteCommandLine => "EXECUTE_COMMAND_LINE",
        };
        let raw_slots = self.bind_raw_keyword_args(raw_args, keywords, label, span);
        let is_slot_target = |idx: usize| -> bool {
            match kind {
                IntrinsicSubKind::MoveAlloc => idx <= 1,
                IntrinsicSubKind::CFPointer => idx == 1,
                _ => false,
            }
        };
        let is_out_slot = |idx: usize| -> bool {
            match kind {
                IntrinsicSubKind::CpuTime => idx == 0,
                IntrinsicSubKind::SystemClock => idx <= 2,
                IntrinsicSubKind::DateAndTime => idx <= 3,
                IntrinsicSubKind::RandomNumber => idx == 0,
                IntrinsicSubKind::RandomSeed => idx == 0 || idx == 2,
                IntrinsicSubKind::GetCommandArgument | IntrinsicSubKind::GetEnvironmentVariable => {
                    matches!(idx, 1..=3)
                }
                IntrinsicSubKind::ExecuteCommandLine => matches!(idx, 2..=4),
                IntrinsicSubKind::Mvbits => idx == 3,
                IntrinsicSubKind::MoveAlloc
                | IntrinsicSubKind::CFPointer
                | IntrinsicSubKind::Exit => false,
            }
        };
        let args: Vec<Option<HirExpr>> = raw_slots
            .iter()
            .enumerate()
            .map(|(i, opt)| {
                opt.map(|e| {
                    let he = if is_slot_target(i) {
                        self.lower_slot_designator(e)
                    } else if is_out_slot(i) {
                        self.lower_lvalue(e)
                    } else {
                        let he = self.lower_expr(e);
                        self.reject_null_expr(&he, label);
                        he
                    };
                    self.reject_assumed_size(&he, label);
                    he
                })
            })
            .collect();

        match kind {
            IntrinsicSubKind::CpuTime => match args.first().and_then(|o| o.as_ref()) {
                Some(t) if t.ty.is_scalar() && t.ty.base.is_real() => {}
                Some(t) => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    t.span,
                    String::from("CPU_TIME TIME argument must be a scalar REAL variable"),
                )),
                None => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("CPU_TIME requires a TIME argument"),
                )),
            },
            IntrinsicSubKind::SystemClock => {
                if let Some(Some(c)) = args.first()
                    && (!c.ty.is_scalar() || !c.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        c.span,
                        String::from("SYSTEM_CLOCK COUNT must be a scalar INTEGER variable"),
                    ));
                }
                if let Some(Some(r)) = args.get(1)
                    && (!r.ty.is_scalar() || !(r.ty.base.is_integer() || r.ty.base.is_real()))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        r.span,
                        String::from(
                            "SYSTEM_CLOCK COUNT_RATE must be a scalar INTEGER or REAL variable",
                        ),
                    ));
                }
                if let Some(Some(m)) = args.get(2)
                    && (!m.ty.is_scalar() || !m.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        m.span,
                        String::from("SYSTEM_CLOCK COUNT_MAX must be a scalar INTEGER variable"),
                    ));
                }
            }
            IntrinsicSubKind::DateAndTime => {
                for (i, aname) in [(0, "DATE"), (1, "TIME"), (2, "ZONE")] {
                    if let Some(Some(c)) = args.get(i)
                        && (!c.ty.is_scalar() || !c.ty.base.is_character())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            c.span,
                            format!("DATE_AND_TIME {aname} must be a scalar CHARACTER variable"),
                        ));
                    }
                }
                if let Some(Some(v)) = args.get(3)
                    && (v.ty.rank() != 1 || !v.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        v.span,
                        String::from("DATE_AND_TIME VALUES must be a rank-1 INTEGER array"),
                    ));
                }
            }
            IntrinsicSubKind::RandomNumber => match args.first().and_then(|o| o.as_ref()) {
                Some(h) if h.ty.base.is_real() => {}
                Some(h) => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    h.span,
                    String::from("RANDOM_NUMBER HARVEST must be a REAL variable"),
                )),
                None => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("RANDOM_NUMBER requires a HARVEST argument"),
                )),
            },
            IntrinsicSubKind::RandomSeed => {
                if let Some(Some(sz)) = args.first()
                    && (!sz.ty.is_scalar() || !sz.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sz.span,
                        String::from("RANDOM_SEED SIZE must be a scalar INTEGER variable"),
                    ));
                }
                if let Some(Some(put)) = args.get(1)
                    && (put.ty.rank() != 1 || !put.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        put.span,
                        String::from("RANDOM_SEED PUT must be a rank-1 INTEGER array"),
                    ));
                }
                if let Some(Some(get)) = args.get(2)
                    && (get.ty.rank() != 1 || !get.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        get.span,
                        String::from("RANDOM_SEED GET must be a rank-1 INTEGER array"),
                    ));
                }
            }
            IntrinsicSubKind::GetCommandArgument => {
                match args.first().and_then(|o| o.as_ref()) {
                    Some(n) if n.ty.is_scalar() && n.ty.base.is_integer() => {}
                    Some(n) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        n.span,
                        String::from("GET_COMMAND_ARGUMENT NUMBER must be a scalar INTEGER"),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("GET_COMMAND_ARGUMENT requires a NUMBER argument"),
                    )),
                }
                if let Some(Some(v)) = args.get(1)
                    && (!v.ty.is_scalar() || !v.ty.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        v.span,
                        String::from(
                            "GET_COMMAND_ARGUMENT VALUE must be a scalar CHARACTER variable",
                        ),
                    ));
                }
                for (i, aname) in [(2, "LENGTH"), (3, "STATUS")] {
                    if let Some(Some(x)) = args.get(i)
                        && (!x.ty.is_scalar() || !x.ty.base.is_integer())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            x.span,
                            format!(
                                "GET_COMMAND_ARGUMENT {aname} must be a scalar INTEGER variable"
                            ),
                        ));
                    }
                }
            }
            IntrinsicSubKind::GetEnvironmentVariable => {
                match args.first().and_then(|o| o.as_ref()) {
                    Some(n) if n.ty.is_scalar() && n.ty.base.is_character() => {}
                    Some(n) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        n.span,
                        String::from("GET_ENVIRONMENT_VARIABLE NAME must be a scalar CHARACTER"),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("GET_ENVIRONMENT_VARIABLE requires a NAME argument"),
                    )),
                }
                if let Some(Some(v)) = args.get(1)
                    && (!v.ty.is_scalar() || !v.ty.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        v.span,
                        String::from(
                            "GET_ENVIRONMENT_VARIABLE VALUE must be a scalar CHARACTER variable",
                        ),
                    ));
                }
                for (i, aname) in [(2, "LENGTH"), (3, "STATUS")] {
                    if let Some(Some(x)) = args.get(i)
                        && (!x.ty.is_scalar() || !x.ty.base.is_integer())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            x.span,
                            format!(
                                "GET_ENVIRONMENT_VARIABLE {aname} must be a scalar INTEGER variable"
                            ),
                        ));
                    }
                }
                if let Some(Some(t)) = args.get(4)
                    && (!t.ty.is_scalar() || !t.ty.base.is_logical())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        t.span,
                        String::from("GET_ENVIRONMENT_VARIABLE TRIM_NAME must be scalar LOGICAL"),
                    ));
                }
            }
            IntrinsicSubKind::MoveAlloc => {
                match (
                    args.first().and_then(|o| o.as_ref()),
                    args.get(1).and_then(|o| o.as_ref()),
                ) {
                    (Some(from_e), Some(to_e)) => {
                        let (from_alloc, _) = self.hir_expr_alloc_ptr(from_e);
                        let (to_alloc, _) = self.hir_expr_alloc_ptr(to_e);
                        if !from_alloc || !self.hir_expr_slot_is_modifiable(from_e) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                from_e.span,
                                String::from("MOVE_ALLOC FROM must be a modifiable ALLOCATABLE"),
                            ));
                        }
                        if !to_alloc || !self.hir_expr_slot_is_modifiable(to_e) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                to_e.span,
                                String::from("MOVE_ALLOC TO must be a modifiable ALLOCATABLE"),
                            ));
                        }
                        if from_e.ty.rank() != to_e.ty.rank() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "MOVE_ALLOC FROM rank ({}) does not match TO rank ({})",
                                    from_e.ty.rank(),
                                    to_e.ty.rank()
                                ),
                            ));
                        }
                        if !base_types_compatible(from_e.ty.base, to_e.ty.base, &self.ctx.types)
                            || !char_const_lens_match(from_e.ty.base, to_e.ty.base)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("MOVE_ALLOC FROM and TO have incompatible types"),
                            ));
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("MOVE_ALLOC requires FROM and TO arguments"),
                    )),
                }
            }
            IntrinsicSubKind::Mvbits => {
                if args.iter().any(Option::is_none) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("MVBITS requires 5 arguments"),
                    ));
                } else {
                    let mut elem_rank: Option<usize> = None;
                    for a in args.iter().flatten() {
                        if !a.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                a.span,
                                String::from("MVBITS arguments must have INTEGER type"),
                            ));
                        }
                        if a.ty.is_array() {
                            if let Some(er) = elem_rank {
                                if er != a.ty.rank() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        a.span,
                                        String::from("non-conformable array ranks in MVBITS"),
                                    ));
                                }
                            } else {
                                elem_rank = Some(a.ty.rank());
                            }
                        }
                    }
                    if let (Some(Some(from_e)), Some(Some(to_e))) = (args.first(), args.get(3))
                        && from_e.ty.base.is_integer()
                        && to_e.ty.base.is_integer()
                        && from_e.ty.base != to_e.ty.base
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            to_e.span,
                            String::from(
                                "MVBITS TO and FROM arguments must have the same INTEGER kind",
                            ),
                        ));
                    }
                    if let (Some(er), Some(Some(to_e))) = (elem_rank, args.get(3))
                        && to_e.ty.rank() != er
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            to_e.span,
                            format!("MVBITS TO argument must be an array of rank {er}"),
                        ));
                    }
                }
            }
            IntrinsicSubKind::CFPointer => {
                match (
                    args.first().and_then(|o| o.as_ref()),
                    args.get(1).and_then(|o| o.as_ref()),
                ) {
                    (Some(cp_e), Some(fp_e)) => {
                        if !cp_e.ty.is_scalar() || cp_e.ty.base != BaseType::CPtr {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                cp_e.span,
                                String::from("C_F_POINTER CPTR must be a scalar TYPE(C_PTR)"),
                            ));
                        }
                        let (_, fp_ptr) = self.hir_expr_alloc_ptr(fp_e);
                        if !fp_ptr || !self.hir_expr_slot_is_modifiable(fp_e) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                fp_e.span,
                                String::from("C_F_POINTER FPTR must be a modifiable POINTER"),
                            ));
                        } else if fp_e.ty.base == BaseType::Procedure {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                fp_e.span,
                                String::from("C_F_POINTER FPTR cannot be a procedure pointer"),
                            ));
                        }
                        match (fp_e.ty.is_array(), args.get(2).and_then(|o| o.as_ref())) {
                            (true, Some(sh_e)) => {
                                if sh_e.ty.rank() != 1 || !sh_e.ty.base.is_integer() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        sh_e.span,
                                        String::from(
                                            "C_F_POINTER SHAPE must be a rank-1 INTEGER array",
                                        ),
                                    ));
                                } else if let Some(n) =
                                    sh_e.ty.array.as_ref().and_then(ArrayType::const_len)
                                    && n != fp_e.ty.rank()
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        sh_e.span,
                                        format!(
                                            "C_F_POINTER SHAPE size ({n}) does not match FPTR rank ({})",
                                            fp_e.ty.rank()
                                        ),
                                    ));
                                }
                            }
                            (true, None) => self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("C_F_POINTER requires SHAPE for array FPTR"),
                            )),
                            (false, Some(sh_e)) => self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                sh_e.span,
                                String::from("C_F_POINTER SHAPE is not allowed for scalar FPTR"),
                            )),
                            (false, None) => {}
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("C_F_POINTER requires CPTR and FPTR arguments"),
                    )),
                }
            }
            IntrinsicSubKind::Exit => {
                if let Some(Some(st)) = args.first()
                    && (!st.ty.is_scalar() || !st.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        st.span,
                        String::from("EXIT STATUS argument must be a scalar INTEGER"),
                    ));
                }
            }
            IntrinsicSubKind::ExecuteCommandLine => {
                match args.first().and_then(|o| o.as_ref()) {
                    Some(cmd) if cmd.ty.is_scalar() && cmd.ty.base.is_character() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("EXECUTE_COMMAND_LINE COMMAND must be a scalar CHARACTER"),
                    )),
                }
                if let Some(Some(w)) = args.get(1)
                    && (!w.ty.is_scalar() || !w.ty.base.is_logical())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        w.span,
                        String::from("EXECUTE_COMMAND_LINE WAIT must be a scalar LOGICAL"),
                    ));
                }
                for (idx, nm) in [(2, "EXITSTAT"), (3, "CMDSTAT")] {
                    if let Some(Some(v)) = args.get(idx)
                        && (!v.ty.is_scalar() || !v.ty.base.is_integer())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            v.span,
                            format!("EXECUTE_COMMAND_LINE {nm} must be a scalar INTEGER"),
                        ));
                    }
                }
                if let Some(Some(m)) = args.get(4)
                    && (!m.ty.is_scalar() || !m.ty.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        m.span,
                        String::from("EXECUTE_COMMAND_LINE CMDMSG must be a scalar CHARACTER"),
                    ));
                }
            }
        }
        HirStmtKind::IntrinsicSub { kind, args }
    }

    fn find_active_loop(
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

    fn lower_call_stmt(&mut self, name: &str, raw_args: &[CallArg], span: Span) -> HirStmtKind {
        // Check intrinsic subroutines first (unless declared EXTERNAL or shadowed by a local/host/module entity).
        let is_proc_var = self
            .local_map
            .get(name)
            .is_some_and(|&lid| self.locals[lid.0 as usize].ty.base == BaseType::Procedure)
            || self
                .mod_vars
                .get(name)
                .is_some_and(|mv| mv.ty.base == BaseType::Procedure)
            || (!self.shadowed_host_names.contains(name)
                && self.host.as_deref().is_some_and(|h| {
                    h.host_local_map.get(name).is_some_and(|&hlid| {
                        h.host_locals[hlid.0 as usize].ty.base == BaseType::Procedure
                    })
                }));
        let is_non_proc_var = self
            .local_map
            .get(name)
            .is_some_and(|&lid| self.locals[lid.0 as usize].ty.base != BaseType::Procedure)
            || self
                .mod_vars
                .get(name)
                .is_some_and(|mv| mv.ty.base != BaseType::Procedure)
            || (!self.shadowed_host_names.contains(name)
                && self.host.as_deref().is_some_and(|h| {
                    h.host_local_map.get(name).is_some_and(|&hlid| {
                        h.host_locals[hlid.0 as usize].ty.base != BaseType::Procedure
                    })
                }));
        let is_main_prog = self.is_main_program_name(name);
        let intr_target = self
            .intrinsic_names
            .get(name)
            .cloned()
            .unwrap_or_else(|| String::from(name));
        if !self.external_names.contains_key(name)
            && !self.visible_procs.contains_key(name)
            && !self.generics.contains_key(name)
            && !is_proc_var
            && !is_non_proc_var
            && !is_main_prog
            && !self.constants.contains_key(name)
            && !self.derived_map.contains_key(name)
            && !self.is_visible_stmt_func(name)
            && let Some((kind, keywords)) = lookup_intrinsic_sub(&intr_target)
        {
            return self.lower_intrinsic_sub_checked(name, kind, keywords, raw_args, span);
        }

        // Separate alternate return labels `*100` from normal arguments.
        let mut alt_returns = Vec::new();
        let mut alt_idx = 0i32;
        let mut non_alt_args: Vec<&CallArg> = Vec::new();
        for a in raw_args {
            if let CallArg::AltReturn(lbl) = a {
                alt_idx += 1;
                alt_returns.push((alt_idx, *lbl));
            } else {
                non_alt_args.push(a);
            }
        }

        // Check generic interface overload.
        if let Some(cands) = self.generics.get(name).cloned() {
            let err_mark = self.ctx.errors.len();
            let lowered_vals: Vec<(Option<String>, HirExpr, bool)> = non_alt_args
                .iter()
                .map(|a| self.lower_call_arg_expr(a, false, span))
                .collect();
            if let Some(sig) = self.select_overload(
                &cands,
                &lowered_vals,
                SubprogramKind::Subroutine,
                Some(raw_args),
            ) {
                let callee = self.callee_from_sig(&sig);
                let bound = self.marshal_explicit_args(&sig, &lowered_vals, span);
                return HirStmtKind::Call {
                    callee,
                    args: bound,
                    alt_returns,
                    is_elemental: sig.is_elemental,
                };
            }
            if !self.external_names.contains_key(name)
                && !self.derived_map.contains_key(name)
                && !self.visible_procs.get(name).is_some_and(|s| !s.is_abstract)
                && let Some((kind, keywords)) = lookup_intrinsic_sub(&intr_target)
            {
                self.ctx.errors.truncate(err_mark);
                return self.lower_intrinsic_sub_checked(name, kind, keywords, raw_args, span);
            }
            if !self.visible_procs.get(name).is_some_and(|s| !s.is_abstract) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("no matching specific subroutine for generic `{name}`"),
                ));
                return HirStmtKind::Continue;
            }
            self.ctx.errors.truncate(err_mark);
        }

        // Check dummy procedure argument or procedure pointer (local, host, or module).
        if is_proc_var
            && let Some(hb) = self.try_lookup_existing_var(name, span)
            && hb.ty.base == BaseType::Procedure
        {
            let callee = match hb.kind {
                HirExprKind::Local(lid) if !self.locals[lid.0 as usize].is_pointer => {
                    HirCallee::DummyProc(lid)
                }
                _ => HirCallee::ProcPtr(Box::new(hb)),
            };
            let args = if let Some(sig) = self.visible_procs.get(name).cloned() {
                if sig.kind == SubprogramKind::Function {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("cannot CALL function `{name}` as a subroutine"),
                    ));
                    return HirStmtKind::Continue;
                }
                if sig.has_explicit_interface {
                    self.check_alt_returns(&sig, raw_args, span);
                    self.lower_and_marshal_call_args(&sig, &non_alt_args, span)
                } else {
                    self.marshal_implicit_args(&non_alt_args, span)
                }
            } else {
                self.marshal_implicit_args(&non_alt_args, span)
            };
            return HirStmtKind::Call {
                callee,
                args,
                alt_returns,
                is_elemental: false,
            };
        }

        // Check visible procedure (module / internal / explicit interface).
        if let Some(sig) = self.visible_procs.get(name).cloned() {
            if sig.is_abstract {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot CALL abstract interface `{name}`"),
                ));
                return HirStmtKind::Continue;
            }
            if sig.kind == SubprogramKind::Function {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot CALL function `{name}` as a subroutine"),
                ));
                return HirStmtKind::Continue;
            }
            if sig.has_explicit_interface {
                self.check_alt_returns(&sig, raw_args, span);
            }
            let callee = self.callee_from_sig(&sig);
            let bound = self.lower_and_marshal_call_args(&sig, &non_alt_args, span);
            return HirStmtKind::Call {
                callee,
                args: bound,
                alt_returns,
                is_elemental: sig.is_elemental,
            };
        }

        if self.intrinsic_names.contains_key(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("intrinsic `{name}` is not a subroutine"),
            ));
            return HirStmtKind::Continue;
        }
        if is_non_proc_var
            || is_main_prog
            || self.constants.contains_key(name)
            || self.derived_map.contains_key(name)
            || self.is_visible_stmt_func(name)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("`{name}` is not a subroutine or procedure"),
            ));
            return HirStmtKind::Continue;
        }

        // Check top-level defined external procedure in same compilation.
        let ext_target = self
            .external_names
            .get(name)
            .map(|i| i.target.clone())
            .unwrap_or_else(|| String::from(name));
        if let Some(sig) = self.ctx.defined_ext_procs.get(&ext_target).cloned() {
            if sig.kind == SubprogramKind::Function {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot CALL function `{name}` as a subroutine"),
                ));
                return HirStmtKind::Continue;
            }
            self.check_alt_returns(&sig, raw_args, span);
            let callee = self.callee_from_sig(&sig);
            let args = self.lower_and_marshal_call_args(&sig, &non_alt_args, span);
            return HirStmtKind::Call {
                callee,
                args,
                alt_returns,
                is_elemental: sig.is_elemental,
            };
        }

        // Implicit external F77 subroutine call.
        let link = format!("{ext_target}_");
        let eid = self.ctx.get_or_create_extern_proc(
            &link,
            FType::scalar(BaseType::Void),
            false,
            false,
            false,
        );
        let args = self.marshal_implicit_args(&non_alt_args, span);
        HirStmtKind::Call {
            callee: HirCallee::Extern(eid),
            args,
            alt_returns,
            is_elemental: false,
        }
    }

    fn lower_intrinsic_sub_checked(
        &mut self,
        name: &str,
        kind: IntrinsicSubKind,
        keywords: &[&str],
        raw_args: &[CallArg],
        span: Span,
    ) -> HirStmtKind {
        if raw_args.iter().any(|a| matches!(a, CallArg::AltReturn(_))) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "intrinsic subroutine `{name}` does not accept alternate-return specifiers"
                ),
            ));
            let filtered: Vec<CallArg> = raw_args
                .iter()
                .filter(|a| !matches!(a, CallArg::AltReturn(_)))
                .cloned()
                .collect();
            return self.lower_intrinsic_sub(kind, keywords, &filtered, span);
        }
        self.lower_intrinsic_sub(kind, keywords, raw_args, span)
    }

    fn lower_call_arg_expr(
        &mut self,
        arg: &CallArg,
        expect_proc: bool,
        span: Span,
    ) -> (Option<String>, HirExpr, bool) {
        match arg {
            CallArg::Value { keyword, expr } => {
                let is_paren = expr_has_paren_in_designator(expr);
                if let ExprKind::Var(vname) = &expr.kind
                    && (expect_proc
                        || self.external_names.contains_key(vname)
                        || self.is_proc_arg_name(vname))
                {
                    match self.resolve_proc_ref(vname, expr.span) {
                        ProcRefLookup::Found(callee) => {
                            return (
                                keyword.clone(),
                                HirExpr::new(
                                    FType::scalar(BaseType::Procedure),
                                    HirExprKind::ProcRef(callee),
                                    expr.span,
                                ),
                                false,
                            );
                        }
                        ProcRefLookup::InvalidIntrinsic => {
                            return (
                                keyword.clone(),
                                HirExpr::new(
                                    FType::scalar(BaseType::Procedure),
                                    HirExprKind::Const(ConstVal::Null),
                                    expr.span,
                                ),
                                false,
                            );
                        }
                        ProcRefLookup::NotProc => {}
                    }
                }
                (keyword.clone(), self.lower_expr(expr), is_paren)
            }
            CallArg::Triplet { .. } => {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("subscript triplet is not a valid call argument"),
                ));
                (
                    None,
                    HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    ),
                    false,
                )
            }
            CallArg::AltReturn(_) => {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("alternate-return specifier is not valid in this call"),
                ));
                (
                    None,
                    HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    ),
                    false,
                )
            }
        }
    }

    fn is_proc_arg_name(&self, name: &str) -> bool {
        if self.local_map.contains_key(name)
            || self.mod_vars.contains_key(name)
            || self.constants.contains_key(name)
        {
            return false;
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            let hloc = &h.host_locals[hlid.0 as usize];
            return hloc.ty.base == BaseType::Procedure && !hloc.is_pointer;
        }
        self.visible_procs.contains_key(name) || self.intrinsic_names.contains_key(name)
    }

    fn check_alt_returns(&mut self, sig: &ModuleProcSig, raw_args: &[CallArg], span: Span) {
        if let Err(msg) = alt_return_layout_valid(sig, raw_args) {
            self.ctx
                .errors
                .push(FortranError::new(Phase::Sema, span, msg));
        }
    }

    fn proc_entity_is_pointer(&self, name: &str) -> Option<bool> {
        if let Some(&lid) = self.local_map.get(name) {
            let l = &self.locals[lid.0 as usize];
            return (l.ty.base == BaseType::Procedure).then_some(l.is_pointer);
        }
        if let Some(mv) = self.mod_vars.get(name) {
            return (mv.ty.base == BaseType::Procedure).then_some(mv.is_pointer);
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            let hl = &h.host_locals[hlid.0 as usize];
            return (hl.ty.base == BaseType::Procedure).then_some(hl.is_pointer);
        }
        None
    }

    fn is_proc_pointer_name(&self, name: &str) -> bool {
        self.proc_entity_is_pointer(name) == Some(true)
    }

    fn is_dummy_proc_name(&self, name: &str) -> bool {
        self.proc_entity_is_pointer(name) == Some(false)
    }

    fn resolve_proc_ref(&mut self, name: &str, span: Span) -> ProcRefLookup {
        if let Some(&lid) = self.local_map.get(name) {
            if self.locals[lid.0 as usize].ty.base != BaseType::Procedure {
                return ProcRefLookup::NotProc;
            }
            if self.locals[lid.0 as usize].is_pointer {
                return ProcRefLookup::Found(HirCallee::ProcPtr(Box::new(HirExpr::new(
                    FType::scalar(BaseType::Procedure),
                    HirExprKind::Local(lid),
                    Span::DUMMY,
                ))));
            }
            return ProcRefLookup::Found(HirCallee::DummyProc(lid));
        }
        if let Some(mv) = self.mod_vars.get(name) {
            if mv.ty.base == BaseType::Procedure
                && mv.is_pointer
                && let Some(gid) = mv.global_id
            {
                return ProcRefLookup::Found(HirCallee::ProcPtr(Box::new(HirExpr::new(
                    FType::scalar(BaseType::Procedure),
                    HirExprKind::Global(gid),
                    Span::DUMMY,
                ))));
            }
            return ProcRefLookup::NotProc;
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            if h.host_locals[hlid.0 as usize].ty.base != BaseType::Procedure {
                return ProcRefLookup::NotProc;
            }
            let lid = self.resolve_or_implicit_var(name, Span::DUMMY);
            if self.locals[lid.0 as usize].is_pointer {
                return ProcRefLookup::Found(HirCallee::ProcPtr(Box::new(HirExpr::new(
                    FType::scalar(BaseType::Procedure),
                    HirExprKind::Local(lid),
                    Span::DUMMY,
                ))));
            }
            return ProcRefLookup::Found(HirCallee::DummyProc(lid));
        }
        if let Some(sig) = self.visible_procs.get(name).cloned() {
            if sig.is_abstract {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("abstract interface `{name}` cannot be used as a procedure"),
                ));
                return ProcRefLookup::InvalidIntrinsic;
            }
            if sig.is_elemental {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "ELEMENTAL procedure `{name}` cannot be passed as an actual argument or procedure pointer target"
                    ),
                ));
                return ProcRefLookup::InvalidIntrinsic;
            }
            return ProcRefLookup::Found(self.callee_from_sig(&sig));
        }
        if let Some(intr_target) = self.intrinsic_names.get(name).cloned() {
            if let Some(ispec) = lookup_intrinsic_fn(&intr_target)
                && let Some((param_bases, ret_base)) = Self::passable_intrinsic_sig(
                    &intr_target,
                    ispec.specific_ret,
                    self.ctx.opts.default_real_kind,
                )
            {
                let pid = self.synthesize_intrinsic_wrapper(
                    &intr_target,
                    ispec.kind,
                    param_bases,
                    ret_base,
                );
                return ProcRefLookup::Found(HirCallee::Proc(pid));
            }
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "intrinsic `{name}` cannot be passed as an actual argument or procedure pointer target"
                ),
            ));
            return ProcRefLookup::InvalidIntrinsic;
        }
        if let Some(ext_info) = self.external_names.get(name).cloned() {
            if let Some(sig) = self.ctx.defined_ext_procs.get(&ext_info.target).cloned() {
                if sig.is_elemental {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "ELEMENTAL procedure `{name}` cannot be passed as an actual argument or procedure pointer target"
                        ),
                    ));
                    return ProcRefLookup::InvalidIntrinsic;
                }
                return ProcRefLookup::Found(self.callee_from_sig(&sig));
            }
            let link = format!("{}_", ext_info.target);
            let ret = self
                .var_types
                .get(name)
                .filter(|t| t.base != BaseType::Procedure)
                .cloned()
                .or_else(|| ext_info.implicit_ret.map(FType::scalar))
                .unwrap_or_else(|| FType::scalar(BaseType::Void));
            let eid = self
                .ctx
                .get_or_create_extern_proc(&link, ret, false, false, false);
            return ProcRefLookup::Found(HirCallee::Extern(eid));
        }
        ProcRefLookup::NotProc
    }

    fn passable_intrinsic_sig(
        name: &str,
        specific_ret: Option<BaseType>,
        default_real_kind: u8,
    ) -> Option<(Vec<BaseType>, BaseType)> {
        let default_ret = specific_ret.unwrap_or(BaseType::Real(default_real_kind));
        let sig = match name {
            "cabs" | "aimag" => (alloc::vec![BaseType::CMPLX4], BaseType::REAL4),
            "zabs" | "cdabs" | "dimag" => (alloc::vec![BaseType::CMPLX8], BaseType::REAL8),
            "dprod" => (
                alloc::vec![BaseType::REAL4, BaseType::REAL4],
                BaseType::REAL8,
            ),
            "conjg" => (alloc::vec![BaseType::CMPLX4], BaseType::CMPLX4),
            "dconjg" => (alloc::vec![BaseType::CMPLX8], BaseType::CMPLX8),
            "mod" => (alloc::vec![BaseType::INT4, BaseType::INT4], BaseType::INT4),
            "amod" => (
                alloc::vec![BaseType::REAL4, BaseType::REAL4],
                BaseType::REAL4,
            ),
            "dmod" => (
                alloc::vec![BaseType::REAL8, BaseType::REAL8],
                BaseType::REAL8,
            ),
            "sign" | "isign" | "dsign" | "dim" | "idim" | "ddim" | "atan2" | "datan2" => {
                (alloc::vec![default_ret, default_ret], default_ret)
            }
            "len" => (
                alloc::vec![BaseType::Character(CharLen::Assumed)],
                BaseType::INT4,
            ),
            "index" => (
                alloc::vec![
                    BaseType::Character(CharLen::Assumed),
                    BaseType::Character(CharLen::Assumed),
                ],
                BaseType::INT4,
            ),
            "lge" | "lgt" | "lle" | "llt" => (
                alloc::vec![
                    BaseType::Character(CharLen::Assumed),
                    BaseType::Character(CharLen::Assumed),
                ],
                BaseType::LOGICAL4,
            ),
            "nint" | "ifix" => (alloc::vec![BaseType::REAL4], BaseType::INT4),
            "idnint" | "idint" => (alloc::vec![BaseType::REAL8], BaseType::INT4),
            "float" => (alloc::vec![BaseType::INT4], BaseType::REAL4),
            "sngl" => (alloc::vec![BaseType::REAL8], BaseType::REAL4),
            "dble" => (alloc::vec![BaseType::REAL4], BaseType::REAL8),
            "dfloat" => (alloc::vec![BaseType::INT4], BaseType::REAL8),
            "dreal" => (alloc::vec![BaseType::CMPLX8], BaseType::REAL8),
            "abs" | "iabs" | "dabs" | "aint" | "dint" | "anint" | "dnint" | "sqrt" | "dsqrt"
            | "csqrt" | "zsqrt" | "cdsqrt" | "exp" | "dexp" | "cexp" | "zexp" | "cdexp" | "log"
            | "alog" | "dlog" | "clog" | "zlog" | "cdlog" | "log10" | "alog10" | "dlog10"
            | "sin" | "dsin" | "csin" | "zsin" | "cdsin" | "cos" | "dcos" | "ccos" | "zcos"
            | "cdcos" | "tan" | "dtan" | "asin" | "dasin" | "acos" | "dacos" | "atan" | "datan"
            | "sinh" | "dsinh" | "cosh" | "dcosh" | "tanh" | "dtanh" => {
                (alloc::vec![default_ret], default_ret)
            }
            _ => return None,
        };
        Some(sig)
    }

    fn synthesize_intrinsic_wrapper(
        &mut self,
        name: &str,
        kind: IntrinsicFnKind,
        param_bases: Vec<BaseType>,
        ret_base: BaseType,
    ) -> ProcId {
        let link = format!("__f90_intr_wrap_{name}_{}", self.ctx.next_anon_id);
        self.ctx.next_anon_id += 1;
        let ret_ty = FType::scalar(ret_base);
        let mut locals = Vec::with_capacity(param_bases.len() + 1);
        let mut params = Vec::with_capacity(param_bases.len());
        let mut call_args = Vec::with_capacity(param_bases.len());
        for (i, pb) in param_bases.into_iter().enumerate() {
            let pid = LocalId(i as u32);
            let pname = format!("a{i}");
            let pty = FType::scalar(pb);
            locals.push(HirLocal {
                id: pid,
                name: pname.clone(),
                ty: pty.clone(),
                storage: LocalStorage::Param { param_index: i },
                is_allocatable: false,
                is_pointer: false,
                is_block_scoped: false,
                dim_exprs: Vec::new(),
                char_len_expr: None,
                init_expr: None,
            });
            params.push(HirParam {
                ty: pty.clone(),
                is_optional: false,
                is_value: false,
                is_allocatable: false,
                is_pointer: false,
                is_intent_out: false,
                is_alt_return: false,
            });
            call_args.push(Some(HirExpr::new(
                pty,
                HirExprKind::Local(pid),
                Span::DUMMY,
            )));
        }
        let r_lid = LocalId(locals.len() as u32);
        locals.push(HirLocal {
            id: r_lid,
            name: String::from("res"),
            ty: ret_ty.clone(),
            storage: LocalStorage::Stack,
            is_allocatable: false,
            is_pointer: false,
            is_block_scoped: false,
            dim_exprs: Vec::new(),
            char_len_expr: None,
            init_expr: None,
        });
        let call = HirExpr::new(
            ret_ty.clone(),
            HirExprKind::IntrinsicCall {
                kind,
                args: call_args,
            },
            Span::DUMMY,
        );
        let body = alloc::vec![HirStmt {
            label: None,
            kind: HirStmtKind::Assign {
                lhs: HirExpr::new(ret_ty.clone(), HirExprKind::Local(r_lid), Span::DUMMY),
                rhs: call,
            },
            span: Span::DUMMY,
        }];
        let mut stub = HirProc::new_stub(
            link.clone(),
            link,
            SubprogramKind::Function,
            ret_ty,
            false,
            false,
            Span::DUMMY,
        );
        stub.params = params;
        stub.locals = locals;
        stub.result_local = Some(r_lid);
        stub.body = body;
        self.ctx.alloc_proc_id(stub)
    }

    fn callee_from_sig(&mut self, sig: &ModuleProcSig) -> HirCallee {
        if let Some(pid) = sig.proc_id
            && !self.ctx.procs[pid.0 as usize].is_external_only
        {
            return HirCallee::Proc(pid);
        }
        if let Some(local_p) = self
            .ctx
            .procs
            .iter()
            .find(|p| !p.is_external_only && p.link_name == sig.link_name)
        {
            return HirCallee::Proc(local_p.id);
        }
        let eid = self.ctx.get_or_create_extern_proc(
            &sig.link_name,
            sig.ret_type.clone(),
            sig.has_explicit_interface,
            sig.ret_is_pointer,
            sig.ret_is_allocatable,
        );
        HirCallee::Extern(eid)
    }

    fn lower_and_marshal_call_args(
        &mut self,
        sig: &ModuleProcSig,
        raw_args: &[&CallArg],
        span: Span,
    ) -> Vec<HirCallArg> {
        if !sig.has_explicit_interface {
            return self.marshal_implicit_args(raw_args, span);
        }
        let non_alt_params: Vec<&ParamSig> =
            sig.params.iter().filter(|p| !p.is_alt_return).collect();
        let mut pos = 0usize;
        let lowered_vals: Vec<(Option<String>, HirExpr, bool)> = raw_args
            .iter()
            .map(|a| {
                let param = match a {
                    CallArg::Value {
                        keyword: Some(kw), ..
                    } => non_alt_params.iter().find(|p| &p.name == kw).copied(),
                    _ => {
                        let p = non_alt_params.get(pos).copied();
                        pos += 1;
                        p
                    }
                };
                let is_proc =
                    param.is_some_and(|p| p.ty.base == BaseType::Procedure && !p.is_pointer);
                self.lower_call_arg_expr(a, is_proc, span)
            })
            .collect();
        self.marshal_explicit_args(sig, &lowered_vals, span)
    }

    fn marshal_explicit_args(
        &mut self,
        sig: &ModuleProcSig,
        actuals: &[(Option<String>, HirExpr, bool)],
        span: Span,
    ) -> Vec<HirCallArg> {
        let non_alt_params: Vec<&ParamSig> =
            sig.params.iter().filter(|p| !p.is_alt_return).collect();
        let mut slots: Vec<Option<(HirExpr, bool)>> = alloc::vec![None; non_alt_params.len()];
        let mut pos = 0usize;
        let mut seen_kw = false;
        for (kw, expr, is_paren) in actuals {
            if let Some(k) = kw {
                seen_kw = true;
                if let Some(idx) = non_alt_params.iter().position(|p| &p.name == k) {
                    if slots[idx].is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "duplicate argument for dummy `{k}` in call to `{}`",
                                sig.name
                            ),
                        ));
                    } else {
                        slots[idx] = Some((expr.clone(), *is_paren));
                    }
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("unknown keyword argument `{k}` in call to `{}`", sig.name),
                    ));
                }
            } else if seen_kw {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!(
                        "positional argument after keyword argument in call to `{}`",
                        sig.name
                    ),
                ));
            } else if pos >= slots.len() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("too many arguments in call to `{}`", sig.name),
                ));
            } else if slots[pos].is_some() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!(
                        "duplicate argument for dummy `{}` in call to `{}`",
                        non_alt_params[pos].name, sig.name
                    ),
                ));
                pos += 1;
            } else {
                slots[pos] = Some((expr.clone(), *is_paren));
                pos += 1;
            }
        }
        if sig.is_elemental {
            let mut elem_rank: Option<usize> = None;
            let mut saw_non_null_array = false;
            for (expr, _) in slots.iter().flatten() {
                if !is_moldless_null_intrinsic(expr) && expr.ty.is_array() {
                    if !is_null_intrinsic(expr) {
                        saw_non_null_array = true;
                    }
                    if let Some(r) = elem_rank {
                        if r != expr.ty.rank() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("non-conformable array ranks in ELEMENTAL call"),
                            ));
                            break;
                        }
                    } else {
                        elem_rank = Some(expr.ty.rank());
                    }
                }
            }
            if elem_rank.is_some() && !saw_non_null_array {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from(
                        "ELEMENTAL array call requires at least one non-NULL array argument",
                    ),
                ));
            }
            if sig.kind == SubprogramKind::Subroutine
                && let Some(er) = elem_rank
            {
                for (opt, p) in slots.iter().zip(non_alt_params.iter()) {
                    if let Some((expr, _)) = opt
                        && !p.is_value
                        && !matches!(p.intent, Some(IntentKind::In))
                        && !is_null_intrinsic(expr)
                        && expr.ty.rank() != er
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "ELEMENTAL subroutine non-INTENT(IN) argument `{}` must be an array of rank {er}",
                                p.name
                            ),
                        ));
                    }
                }
            }
        }
        slots
            .into_iter()
            .zip(non_alt_params.iter())
            .map(|(opt, p)| match opt {
                Some((expr, is_paren)) => {
                    let is_proc_arg = p.ty.base == BaseType::Procedure && !p.is_pointer;
                    let pass_as_descriptor =
                        p.ty.uses_descriptor() || p.is_allocatable || p.is_pointer;
                    let is_null = is_null_intrinsic(&expr);
                    let is_moldless_null = is_moldless_null_intrinsic(&expr);
                    if is_null {
                        let null_allowed = !is_paren
                            && ((p.is_optional && !p.is_pointer && !p.is_allocatable)
                                || (p.is_pointer && matches!(p.intent, Some(IntentKind::In))));
                        if !null_allowed {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "NULL() is only allowed (unparenthesized) for non-ALLOCATABLE/non-POINTER OPTIONAL or POINTER, INTENT(IN) dummy `{}`",
                                    p.name
                                ),
                            ));
                        } else if !is_moldless_null {
                            if !sig.is_elemental && expr.ty.rank() != p.ty.rank() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "NULL(MOLD) rank ({}) does not match dummy `{}` rank ({})",
                                        expr.ty.rank(),
                                        p.name,
                                        p.ty.rank()
                                    ),
                                ));
                            }
                            if !base_types_compatible(p.ty.base, expr.ty.base, &self.ctx.types)
                                || ((p.is_pointer || p.is_allocatable)
                                    && !char_const_lens_match(p.ty.base, expr.ty.base))
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "NULL(MOLD) type does not match dummy `{}`",
                                        p.name
                                    ),
                                ));
                            }
                        }
                    } else {
                        if p.is_allocatable {
                            let (is_alloc, _) = self.hir_expr_alloc_ptr(&expr);
                            let mod_ok = matches!(p.intent, Some(IntentKind::In))
                                || self.hir_expr_slot_is_modifiable(&expr);
                            if is_paren || !is_alloc || !mod_ok {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "actual argument for ALLOCATABLE dummy `{}` must be an ALLOCATABLE variable",
                                        p.name
                                    ),
                                ));
                            }
                        }
                        if p.is_pointer {
                            let (_, is_slot_ptr) = self.hir_expr_alloc_ptr(&expr);
                            if !matches!(p.intent, Some(IntentKind::In)) {
                                if is_paren
                                    || !is_slot_ptr
                                    || !self.hir_expr_slot_is_modifiable(&expr)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        expr.span,
                                        format!(
                                            "actual argument for POINTER dummy `{}` must be a modifiable POINTER",
                                            p.name
                                        ),
                                    ));
                                }
                            } else if is_paren || !self.hir_expr_is_pointer(&expr) {
                                self.validate_pointer_target(
                                    p.ty.base,
                                    &expr,
                                    is_paren,
                                    expr.span,
                                    "POINTER, INTENT(IN) argument",
                                );
                            }
                        } else if !p.is_allocatable
                            && !p.is_value
                            && p.ty.base != BaseType::Procedure
                            && matches!(p.intent, Some(IntentKind::Out | IntentKind::InOut))
                        {
                            if is_paren || !self.hir_expr_value_is_modifiable(&expr) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "actual argument for INTENT(OUT)/INTENT(INOUT) dummy `{}` must be a modifiable variable",
                                        p.name
                                    ),
                                ));
                            } else if !sig.is_elemental && hir_expr_has_vector_subscript(&expr) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "array section with vector subscript cannot be passed to INTENT(OUT)/INTENT(INOUT) dummy `{}`",
                                        p.name
                                    ),
                                ));
                            }
                        }
                        if (pass_as_descriptor || sig.is_elemental || p.is_value)
                            && !p.ty.is_assumed_rank()
                            && expr.ty.is_assumed_size()
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "assumed-size array cannot be passed to assumed-shape, POINTER, ALLOCATABLE, VALUE, or ELEMENTAL dummy `{}`",
                                    p.name
                                ),
                            ));
                        }
                        if p.is_value {
                            if !sig.is_elemental && expr.ty.rank() != p.ty.rank() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "argument rank ({}) does not match VALUE dummy `{}` rank ({})",
                                        expr.ty.rank(),
                                        p.name,
                                        p.ty.rank()
                                    ),
                                ));
                            }
                            if !const_base_assignable(expr.ty.base, p.ty.base, &self.ctx.types) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("incompatible type for VALUE dummy `{}`", p.name),
                                ));
                            }
                        } else if pass_as_descriptor {
                            if !sig.is_elemental
                                && !p.ty.is_assumed_rank()
                                && expr.ty.rank() != p.ty.rank()
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "argument rank ({}) does not match dummy `{}` rank ({})",
                                        expr.ty.rank(),
                                        p.name,
                                        p.ty.rank()
                                    ),
                                ));
                            }
                            let require_same_deferred = p.is_allocatable
                                || (p.is_pointer && !matches!(p.intent, Some(IntentKind::In)));
                            if !base_types_compatible(p.ty.base, expr.ty.base, &self.ctx.types)
                                || ((p.is_pointer || p.is_allocatable)
                                    && !char_const_lens_match(p.ty.base, expr.ty.base))
                                || (require_same_deferred
                                    && !char_deferred_match(p.ty.base, expr.ty.base))
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("incompatible type for dummy `{}`", p.name),
                                ));
                            }
                        } else if p.ty.base == BaseType::Procedure {
                            if is_paren
                                || expr.ty.base != BaseType::Procedure
                                || !expr.ty.is_scalar()
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "actual argument for PROCEDURE dummy `{}` must be a procedure",
                                        p.name
                                    ),
                                ));
                            }
                        } else if !sig.is_same_file_implicit
                            || expr.ty.base == BaseType::Procedure
                        {
                            if expr.ty.base == BaseType::Procedure
                                || !base_types_compatible(p.ty.base, expr.ty.base, &self.ctx.types)
                            {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("incompatible type for dummy `{}`", p.name),
                                ));
                            }
                            if !sig.is_elemental && p.ty.is_scalar() && expr.ty.is_array() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!(
                                        "array actual argument passed to scalar dummy `{}`",
                                        p.name
                                    ),
                                ));
                            }
                        }
                    }
                    let may_write = !p.is_value
                        && !matches!(p.intent, Some(IntentKind::In))
                        && !is_paren
                        && self.hir_expr_value_is_modifiable(&expr);
                    // For VALUE dummies, coerce numeric or logical actuals to the dummy kind.
                    let expr = if p.is_value
                        && ((p.ty.base.is_numeric() && expr.ty.base.is_numeric())
                            || (p.ty.base.is_logical() && expr.ty.base.is_logical()))
                    {
                        Self::coerce_expr_base(expr, p.ty.base)
                    } else {
                        expr
                    };
                    HirCallArg::Expr {
                        expr,
                        pass_by_value: param_passed_by_value(&p.ty, p.is_value, p.is_optional),
                        is_value: p.is_value,
                        may_write,
                        force_copy: is_paren,
                        pass_as_descriptor,
                        is_proc_arg,
                        pass_char_len: param_has_hidden_char_len(
                            &p.ty,
                            p.is_allocatable,
                            p.is_pointer,
                        ),
                        formal_is_opt_non_ap: p.is_optional && !p.is_allocatable && !p.is_pointer,
                        formal_is_pointer: p.is_pointer,
                        formal_is_assumed_rank: p.ty.is_assumed_rank(),
                        formal_rank: p.ty.rank(),
                    }
                }
                None => {
                    if !p.is_optional {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "missing required argument `{}` in call to `{}`",
                                p.name, sig.name
                            ),
                        ));
                    }
                    HirCallArg::Absent {
                        is_char: param_has_hidden_char_len(&p.ty, p.is_allocatable, p.is_pointer),
                        pass_by_value: param_passed_by_value(&p.ty, p.is_value, p.is_optional),
                        base: p.ty.base,
                    }
                }
            })
            .collect()
    }

    fn marshal_implicit_args(&mut self, raw_args: &[&CallArg], span: Span) -> Vec<HirCallArg> {
        raw_args
            .iter()
            .map(|a| {
                let (kw, expr, is_paren) = self.lower_call_arg_expr(a, false, span);
                if let Some(kw) = kw {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("keyword argument `{kw}` requires an explicit interface"),
                    ));
                }
                self.reject_null_expr(&expr, "implicit-interface procedure call");
                let is_proc_arg = matches!(expr.kind, HirExprKind::ProcRef(_))
                    || expr.ty.base == BaseType::Procedure;
                let pass_char_len = expr.ty.base.is_character();
                let may_write = !is_paren && self.hir_expr_value_is_modifiable(&expr);
                HirCallArg::Expr {
                    expr,
                    pass_by_value: false,
                    is_value: false,
                    may_write,
                    force_copy: is_paren,
                    pass_as_descriptor: false,
                    is_proc_arg,
                    pass_char_len,
                    formal_is_opt_non_ap: false,
                    formal_is_pointer: false,
                    formal_is_assumed_rank: false,
                    formal_rank: 0,
                }
            })
            .collect()
    }

    fn select_overload(
        &self,
        cands: &[ModuleProcSig],
        actuals: &[(Option<String>, HirExpr, bool)],
        expected_kind: SubprogramKind,
        raw_args: Option<&[CallArg]>,
    ) -> Option<ModuleProcSig> {
        // Pass 1: exact type, kind, and rank (specific array overload beats elemental).
        for cand in cands {
            if self.matches_overload(cand, actuals, expected_kind, raw_args, true, false) {
                return Some(cand.clone());
            }
        }
        // Pass 2: exact type and kind via elemental scalarization.
        for cand in cands {
            if cand.is_elemental
                && self.matches_overload(cand, actuals, expected_kind, raw_args, false, false)
            {
                return Some(cand.clone());
            }
        }
        // Pass 3: exact type and kind via F77 sequence association.
        for cand in cands {
            if self.matches_overload(cand, actuals, expected_kind, raw_args, false, true) {
                return Some(cand.clone());
            }
        }
        None
    }

    fn matches_overload(
        &self,
        cand: &ModuleProcSig,
        actuals: &[(Option<String>, HirExpr, bool)],
        expected_kind: SubprogramKind,
        raw_args: Option<&[CallArg]>,
        exact_rank: bool,
        allow_seq_assoc: bool,
    ) -> bool {
        if cand.kind != expected_kind {
            return false;
        }
        if let Some(ra) = raw_args {
            if alt_return_layout_valid(cand, ra).is_err() {
                return false;
            }
        } else if cand.params.iter().any(|p| p.is_alt_return) {
            return false;
        }
        let formals: Vec<&ParamSig> = cand.params.iter().filter(|p| !p.is_alt_return).collect();
        if actuals.len() > formals.len() {
            return false;
        }
        let mut bound: Vec<Option<(&HirExpr, bool)>> = alloc::vec![None; formals.len()];
        let mut pos = 0usize;
        let mut seen_kw = false;
        for (kw, expr, is_paren) in actuals {
            if let Some(k) = kw {
                seen_kw = true;
                let Some(idx) = formals.iter().position(|p| &p.name == k) else {
                    return false;
                };
                if bound[idx].is_some() {
                    return false;
                }
                bound[idx] = Some((expr, *is_paren));
            } else {
                if seen_kw || pos >= formals.len() || bound[pos].is_some() {
                    return false;
                }
                bound[pos] = Some((expr, *is_paren));
                pos += 1;
            }
        }
        let mut elem_rank: Option<usize> = None;
        let mut saw_non_null_array = false;
        for (opt, formal) in bound.iter().zip(formals.iter()) {
            let Some(&(actual, is_paren)) = opt.as_ref() else {
                if !formal.is_optional {
                    return false;
                }
                continue;
            };
            if is_null_intrinsic(actual) {
                let null_ok = !is_paren
                    && ((formal.is_optional && !formal.is_pointer && !formal.is_allocatable)
                        || (formal.is_pointer && matches!(formal.intent, Some(IntentKind::In))));
                if !null_ok {
                    return false;
                }
                if is_moldless_null_intrinsic(actual) {
                    continue;
                }
            } else {
                let (act_alloc, act_ptr) = self.hir_expr_alloc_ptr(actual);
                if formal.is_allocatable && (is_paren || !act_alloc) {
                    return false;
                }
                if formal.is_pointer
                    && (is_paren || (!matches!(formal.intent, Some(IntentKind::In)) && !act_ptr))
                {
                    return false;
                }
            }
            if !exact_rank
                && cand.is_elemental
                && !is_moldless_null_intrinsic(actual)
                && actual.ty.is_array()
            {
                if !is_null_intrinsic(actual) {
                    saw_non_null_array = true;
                }
                if let Some(r) = elem_rank {
                    if r != actual.ty.rank() {
                        return false;
                    }
                } else {
                    elem_rank = Some(actual.ty.rank());
                }
            }
            let rank_mismatch = formal.ty.rank() != actual.ty.rank();
            if rank_mismatch && (exact_rank || !cand.is_elemental) {
                let f77_seq_ok = allow_seq_assoc
                    && !exact_rank
                    && !formal.is_value
                    && formal.ty.rank() > 0
                    && !formal.ty.uses_descriptor()
                    && (actual.ty.rank() > 0
                        || matches!(actual.kind, HirExprKind::ArrayIndex { .. }));
                if !f77_seq_ok {
                    return false;
                }
            }
            let require_same_deferred = formal.is_allocatable
                || (formal.is_pointer && !matches!(formal.intent, Some(IntentKind::In)));
            if !base_types_compatible(formal.ty.base, actual.ty.base, &self.ctx.types)
                || ((formal.is_pointer || formal.is_allocatable)
                    && !char_const_lens_match(formal.ty.base, actual.ty.base))
                || (require_same_deferred && !char_deferred_match(formal.ty.base, actual.ty.base))
            {
                return false;
            }
        }
        if elem_rank.is_some() && !saw_non_null_array {
            return false;
        }
        if !exact_rank
            && cand.is_elemental
            && cand.kind == SubprogramKind::Subroutine
            && let Some(er) = elem_rank
        {
            for (opt, formal) in bound.iter().zip(formals.iter()) {
                if let Some(&(actual, _)) = opt.as_ref()
                    && !formal.is_value
                    && !matches!(formal.intent, Some(IntentKind::In))
                    && !is_null_intrinsic(actual)
                    && actual.ty.rank() != er
                {
                    return false;
                }
            }
        }
        true
    }

    fn lower_pointer_rhs(&mut self, lhs_base: BaseType, rhs: &Expr) -> HirExpr {
        if lhs_base == BaseType::Procedure
            && let ExprKind::Var(rname) = &rhs.kind
            && !self.is_proc_pointer_name(rname)
        {
            match self.resolve_proc_ref(rname, rhs.span) {
                ProcRefLookup::Found(callee) => {
                    return HirExpr::new(
                        FType::scalar(BaseType::Procedure),
                        HirExprKind::ProcRef(callee),
                        rhs.span,
                    );
                }
                ProcRefLookup::InvalidIntrinsic => {
                    return HirExpr::new(
                        FType::scalar(BaseType::Procedure),
                        HirExprKind::Const(ConstVal::Null),
                        rhs.span,
                    );
                }
                ProcRefLookup::NotProc => {}
            }
        }
        self.lower_expr(rhs)
    }

    fn resolve_defined_assignment(&self, lhs: &FType, rhs: &FType) -> Option<ModuleProcSig> {
        for exact_rank in [true, false] {
            for cand in &self.assignments {
                if cand.params.len() != 2 {
                    continue;
                }
                let ranks_ok = (cand.params[0].ty.rank() == lhs.rank()
                    && cand.params[1].ty.rank() == rhs.rank())
                    || (!exact_rank
                        && cand.is_elemental
                        && (rhs.is_scalar() || lhs.rank() == rhs.rank()));
                if base_types_compatible(cand.params[0].ty.base, lhs.base, &self.ctx.types)
                    && base_types_compatible(cand.params[1].ty.base, rhs.base, &self.ctx.types)
                    && ranks_ok
                {
                    return Some(cand.clone());
                }
            }
        }
        None
    }

    fn resolve_defined_operator(&self, op_name: &str, arg_tys: &[&FType]) -> Option<ModuleProcSig> {
        let cands = self.operators.get(op_name)?;
        for exact_rank in [true, false] {
            for cand in cands {
                if cand.params.len() != arg_tys.len() {
                    continue;
                }
                let mut elem_rank: Option<usize> = None;
                let mut ranks_conform = true;
                if !exact_rank && cand.is_elemental {
                    for at in arg_tys {
                        if at.is_array() {
                            if let Some(r) = elem_rank {
                                if r != at.rank() {
                                    ranks_conform = false;
                                    break;
                                }
                            } else {
                                elem_rank = Some(at.rank());
                            }
                        }
                    }
                }
                let ok = ranks_conform
                    && cand.params.iter().zip(arg_tys.iter()).all(|(p, at)| {
                        base_types_compatible(p.ty.base, at.base, &self.ctx.types)
                            && (p.ty.rank() == at.rank() || (!exact_rank && cand.is_elemental))
                    });
                if ok {
                    return Some(cand.clone());
                }
            }
        }
        None
    }

    fn bind_intrinsic_args(
        &mut self,
        raw_args: &[CallArg],
        keywords: &[&str],
        kind: IntrinsicFnKind,
        name: &str,
        span: Span,
    ) -> Vec<Option<HirExpr>> {
        if matches!(kind, IntrinsicFnKind::Max | IntrinsicFnKind::Min) {
            let mut out = Vec::with_capacity(raw_args.len());
            let mut seen_kw = false;
            let mut pos = 1usize;
            let mut seen_indices: BTreeSet<usize> = BTreeSet::new();
            let mut had_arg_err = false;
            for a in raw_args {
                let CallArg::Value { keyword, expr } = a else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("invalid argument in `{name}`"),
                    ));
                    had_arg_err = true;
                    continue;
                };
                if let Some(kw) = keyword {
                    seen_kw = true;
                    match parse_max_min_kw(kw) {
                        Some(idx) => {
                            if !seen_indices.insert(idx) {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    expr.span,
                                    format!("duplicate keyword argument `{kw}` in `{name}`"),
                                ));
                                had_arg_err = true;
                            }
                        }
                        None => {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!("unknown keyword argument `{kw}` in `{name}`"),
                            ));
                            had_arg_err = true;
                        }
                    }
                } else if seen_kw {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("positional argument after keyword argument in `{name}`"),
                    ));
                    had_arg_err = true;
                } else {
                    if !seen_indices.insert(pos) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!("duplicate argument in `{name}`"),
                        ));
                        had_arg_err = true;
                    }
                    pos += 1;
                }
                out.push(Some(self.lower_expr(expr)));
            }
            if raw_args.len() < 2 {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{name}` requires at least 2 arguments"),
                ));
            } else if !had_arg_err && (!seen_indices.contains(&1) || !seen_indices.contains(&2)) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{name}` requires both A1 and A2 arguments"),
                ));
            }
            return out;
        }
        let rewritten: Vec<CallArg>;
        let eff_args = if kind == IntrinsicFnKind::Allocated
            && raw_args
                .iter()
                .any(|a| matches!(a, CallArg::Value { keyword: Some(kw), .. } if kw == "scalar"))
        {
            rewritten = raw_args
                .iter()
                .map(|a| match a {
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } if kw == "scalar" => CallArg::Value {
                        keyword: Some(String::from("array")),
                        expr: expr.clone(),
                    },
                    other => other.clone(),
                })
                .collect();
            &rewritten
        } else {
            raw_args
        };
        let raw_slots = self.bind_raw_keyword_args(eff_args, keywords, name, span);
        raw_slots
            .into_iter()
            .map(|opt| opt.map(|e| self.lower_expr(e)))
            .collect()
    }

    fn resolve_type_spec_or(&mut self, ts: &TypeSpec, span: Span, fallback: BaseType) -> BaseType {
        let res = {
            let env = self.const_env();
            self.ctx.resolve_type_spec(ts, &env, span)
        };
        match res {
            Ok(bt) => bt,
            Err(e) => {
                self.ctx.errors.push(e);
                fallback
            }
        }
    }

    fn is_func_result_name(&self, name: &str) -> bool {
        self.proc_kind == SubprogramKind::Function
            && self.result_name.as_deref().unwrap_or(&self.proc_name) == name
    }

    fn reject_null_expr(&mut self, e: &HirExpr, what: &str) -> bool {
        if is_null_intrinsic(e) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("NULL() is not valid in {what}"),
            ));
            true
        } else {
            false
        }
    }

    fn hir_expr_value_is_modifiable(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Local(lid) => {
                !self.active_do_lids.contains(lid)
                    && (self.locals[lid.0 as usize].is_pointer
                        || !self.intent_in_lids.contains(lid))
            }
            HirExprKind::Global(_)
            | HirExprKind::Call {
                ret_is_pointer: true,
                ..
            } => true,
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                (hir_expr_is_lvalue_designator(base)
                    && self
                        .ctx
                        .types
                        .get_derived(*derived_id)
                        .fields
                        .get(*field_idx)
                        .is_some_and(|f| f.is_pointer))
                    || self.hir_expr_value_is_modifiable(base)
            }
            HirExprKind::ArrayIndex { base, .. }
            | HirExprKind::ArraySection { base, .. }
            | HirExprKind::Substring { base, .. } => self.hir_expr_value_is_modifiable(base),
            _ => false,
        }
    }

    fn hir_expr_slot_is_modifiable(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Local(lid) => {
                !self.active_do_lids.contains(lid) && !self.intent_in_lids.contains(lid)
            }
            HirExprKind::Global(_) => true,
            HirExprKind::Field { base, .. } => self.hir_expr_value_is_modifiable(base),
            _ => false,
        }
    }

    fn hir_expr_alloc_ptr(&self, e: &HirExpr) -> (bool, bool) {
        match &e.kind {
            HirExprKind::Local(lid) => {
                let l = &self.locals[lid.0 as usize];
                (l.is_allocatable, l.is_pointer)
            }
            HirExprKind::Global(gid) => {
                let g = &self.ctx.globals[gid.0 as usize];
                (g.is_allocatable, g.is_pointer)
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                if base.ty.is_array() || !hir_expr_is_lvalue_designator(base) {
                    (false, false)
                } else {
                    self.ctx
                        .types
                        .get_derived(*derived_id)
                        .fields
                        .get(*field_idx)
                        .map_or((false, false), |f| (f.is_allocatable, f.is_pointer))
                }
            }
            _ => (false, false),
        }
    }

    fn hir_expr_is_pointer(&self, e: &HirExpr) -> bool {
        self.hir_expr_alloc_ptr(e).1
            || matches!(
                e.kind,
                HirExprKind::Call {
                    ret_is_pointer: true,
                    ..
                }
            )
    }

    fn validate_pointer_target(
        &mut self,
        lhs_base: BaseType,
        rhs: &HirExpr,
        rhs_is_paren: bool,
        span: Span,
        what: &str,
    ) {
        if rhs_is_paren {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("parenthesized expression is not a valid target in {what}"),
            ));
            return;
        }
        if self.reject_assumed_size(rhs, what) {
            return;
        }
        if lhs_base == BaseType::Procedure {
            let ok = matches!(rhs.kind, HirExprKind::ProcRef(_))
                || (rhs.ty.base == BaseType::Procedure
                    && (self.hir_expr_is_pointer(rhs)
                        || matches!(rhs.kind, HirExprKind::Local(_) | HirExprKind::Global(_))));
            if !ok {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("target in {what} must be a procedure or procedure pointer"),
                ));
            }
            return;
        }
        if hir_expr_has_vector_subscript(rhs) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("array section with vector subscript is not a valid target in {what}"),
            ));
            return;
        }
        if rhs.ty.base == BaseType::Procedure || !hir_expr_is_lvalue_designator(rhs) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("target in {what} must be a variable or pointer expression"),
            ));
        }
    }

    fn check_pointer_assign_compat(
        &mut self,
        lhs: &HirExpr,
        rhs: &HirExpr,
        rhs_is_paren: bool,
        span: Span,
    ) {
        let (_, lhs_is_ptr) = self.hir_expr_alloc_ptr(lhs);
        if !lhs_is_ptr || !self.hir_expr_slot_is_modifiable(lhs) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("left-hand side of pointer assignment must be a modifiable POINTER"),
            ));
            return;
        }
        if rhs_is_paren {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from(
                    "parenthesized expression is not a valid target in pointer assignment",
                ),
            ));
            return;
        }
        if is_moldless_null_intrinsic(rhs) {
            return;
        }
        if lhs.ty.rank() != rhs.ty.rank() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "incompatible ranks in pointer assignment: pointer rank {} vs target rank {}",
                    lhs.ty.rank(),
                    rhs.ty.rank()
                ),
            ));
        }
        if !base_types_compatible(lhs.ty.base, rhs.ty.base, &self.ctx.types)
            || !char_const_lens_match(lhs.ty.base, rhs.ty.base)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("incompatible types in pointer assignment"),
            ));
        }
        if !is_null_intrinsic(rhs) {
            self.validate_pointer_target(
                lhs.ty.base,
                rhs,
                rhs_is_paren,
                span,
                "pointer assignment",
            );
        }
    }

    fn stmt_func_candidate<'s>(
        &self,
        stmt: &'s Stmt,
        param_names: &BTreeSet<String>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        attr_target: &BTreeSet<String>,
        extra_blocked: impl Fn(&str) -> bool,
    ) -> Option<(&'s String, &'s [CallArg], &'s Expr)> {
        if let StmtKind::Assign { lhs, rhs } = &stmt.kind
            && let ExprKind::CallOrIndex { base, args } = &lhs.kind
            && let ExprKind::Var(fname) = &base.kind
            && fname != &self.proc_name
            && !self.is_func_result_name(fname)
            && !self.is_array_name(fname)
            && !self.constants.contains_key(fname)
            && !self.derived_map.contains_key(fname)
            && !self.intrinsic_names.contains_key(fname)
            && !self.mod_vars.contains_key(fname)
            && !self.visible_procs.contains_key(fname)
            && !self.generics.contains_key(fname)
            && !self.external_names.contains_key(fname)
            && !param_names.contains(fname)
            && !self.init_exprs_map.contains_key(fname)
            && !self.saved_vars.contains(fname)
            && !attr_alloc.contains(fname)
            && !attr_ptr.contains(fname)
            && !attr_target.contains(fname)
            && !extra_blocked(fname)
            && args.iter().all(|a| {
                matches!(
                    a,
                    CallArg::Value {
                        keyword: None,
                        expr: Expr {
                            kind: ExprKind::Var(_),
                            ..
                        }
                    }
                )
            })
        {
            Some((fname, args, rhs))
        } else {
            None
        }
    }

    fn lower_do_bound(&mut self, expr: &Expr, target_base: BaseType) -> HirExpr {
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

    fn lower_step_expr(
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

    fn lower_scalar_int_index(&mut self, expr: &Expr, what: &str) -> HirExpr {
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
    fn lower_slot_designator(&mut self, expr: &Expr) -> HirExpr {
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
    fn lower_lvalue(&mut self, expr: &Expr) -> HirExpr {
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

    fn bind_construct_loop_var(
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

    fn restore_construct_loop_vars(&mut self, shadowed: ConstructVarShadow) {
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

    fn restore_shadowed_names(&mut self, shadowed: ShadowedBindings) {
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

    /// Capture a host local variable (and recursively any host locals referenced in its
    /// runtime dimension bounds or dynamic character length expression) into this internal proc.
    fn capture_host_local(&mut self, hlid: LocalId, bind_in_scope: bool) -> LocalId {
        let hname = self.host.as_deref().expect("host").host_locals[hlid.0 as usize]
            .name
            .clone();
        if let Some(&existing) = self.captured_host_locals.get(&hlid) {
            if bind_in_scope {
                let ty = self.locals[existing.0 as usize].ty.clone();
                self.local_map.insert(hname.clone(), existing);
                if ty.base != BaseType::Procedure {
                    self.var_types.insert(hname, ty);
                }
            }
            return existing;
        }
        let (ty, is_alloc, is_ptr, is_host_opt, is_host_intent_in, host_dims, host_clen, cap_idx) = {
            let h = self.host.as_deref_mut().expect("host");
            let loc = &h.host_locals[hlid.0 as usize];
            let ty = loc.ty.clone();
            let is_alloc = loc.is_allocatable;
            let is_ptr = loc.is_pointer;
            let is_host_opt = h.host_optional_lids.contains(&hlid);
            let is_host_intent_in = h.host_intent_in_lids.contains(&hlid);
            let host_dims = loc.dim_exprs.clone();
            let host_clen = loc.char_len_expr.clone();
            let cap_idx = if let Some(&ci) = h.shared_capture_map.get(&hlid) {
                ci
            } else {
                let ci = h.shared_captures.len();
                h.shared_captures.push(hlid);
                h.shared_capture_map.insert(hlid, ci);
                ci
            };
            (
                ty,
                is_alloc,
                is_ptr,
                is_host_opt,
                is_host_intent_in,
                host_dims,
                host_clen,
                cap_idx,
            )
        };
        let lid = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id: lid,
            name: if bind_in_scope {
                hname.clone()
            } else {
                format!("__host_{}_{hname}", hlid.0)
            },
            ty: ty.clone(),
            storage: LocalStorage::HostVar {
                host_capture_idx: cap_idx,
            },
            is_allocatable: is_alloc,
            is_pointer: is_ptr,
            is_block_scoped: false,
            dim_exprs: Vec::new(),
            char_len_expr: None,
            init_expr: None,
        });
        if is_host_opt {
            self.optional_param_lids.insert(lid);
        }
        if is_host_intent_in {
            self.intent_in_lids.insert(lid);
        }
        self.captured_host_locals.insert(hlid, lid);
        if bind_in_scope {
            self.local_map.insert(hname.clone(), lid);
            if ty.base != BaseType::Procedure {
                self.var_types.insert(hname, ty);
            }
        }
        if !host_dims.is_empty() {
            let remapped: Vec<HirDimExpr> = host_dims
                .iter()
                .map(|d| HirDimExpr {
                    lower: self.remap_host_expr(&d.lower),
                    upper: d.upper.as_ref().map(|u| self.remap_host_expr(u)),
                })
                .collect();
            self.locals[lid.0 as usize].dim_exprs = remapped;
        }
        if let Some(ref cl) = host_clen {
            let remapped = self.remap_host_expr(cl);
            self.locals[lid.0 as usize].char_len_expr = Some(remapped);
        }
        lid
    }

    fn is_visible_stmt_func(&self, name: &str) -> bool {
        self.stmt_funcs.contains_key(name)
            || (!self.shadowed_host_names.contains(name)
                && !self.local_map.contains_key(name)
                && !self.constants.contains_key(name)
                && !self.mod_vars.contains_key(name)
                && !self.visible_procs.contains_key(name)
                && !self.generics.contains_key(name)
                && !self.derived_map.contains_key(name)
                && !self.external_names.contains_key(name)
                && !self.intrinsic_names.contains_key(name)
                && self
                    .host
                    .as_deref()
                    .is_some_and(|h| h.host_stmt_funcs.contains_key(name)))
    }

    fn remap_host_sf_callee(
        &mut self,
        callee: &HirCallee,
        local_remap: &BTreeMap<LocalId, LocalId>,
    ) -> HirCallee {
        match callee {
            HirCallee::DummyProc(hlid) => {
                HirCallee::DummyProc(self.capture_host_local(*hlid, false))
            }
            HirCallee::ProcPtr(e) => {
                HirCallee::ProcPtr(Box::new(self.remap_host_sf_expr(e, local_remap)))
            }
            other => other.clone(),
        }
    }

    fn remap_host_sf_ac_item(
        &mut self,
        item: &HirArrayCtorItem,
        local_remap: &BTreeMap<LocalId, LocalId>,
    ) -> HirArrayCtorItem {
        match item {
            HirArrayCtorItem::Expr(e) => {
                HirArrayCtorItem::Expr(self.remap_host_sf_expr(e, local_remap))
            }
            HirArrayCtorItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                let ns = self.remap_host_sf_expr(start, local_remap);
                let ne = self.remap_host_sf_expr(end, local_remap);
                let nst = step
                    .as_ref()
                    .map(|s| self.remap_host_sf_expr(s, local_remap));
                let old_ty = self.host.as_deref().expect("host").host_locals[var.0 as usize]
                    .ty
                    .clone();
                let uid = self.ctx.next_anon_id;
                self.ctx.next_anon_id += 1;
                let new_var = LocalId(self.locals.len() as u32);
                self.locals.push(HirLocal {
                    id: new_var,
                    name: format!("__hsf_do_{uid}"),
                    ty: old_ty,
                    storage: LocalStorage::Stack,
                    is_allocatable: false,
                    is_pointer: false,
                    is_block_scoped: true,
                    dim_exprs: Vec::new(),
                    char_len_expr: None,
                    init_expr: None,
                });
                let mut inner_remap = local_remap.clone();
                inner_remap.insert(*var, new_var);
                HirArrayCtorItem::ImpliedDo {
                    items: items
                        .iter()
                        .map(|it| self.remap_host_sf_ac_item(it, &inner_remap))
                        .collect(),
                    var: new_var,
                    start: ns,
                    end: ne,
                    step: nst,
                }
            }
        }
    }

    fn remap_host_sf_expr(
        &mut self,
        expr: &HirExpr,
        local_remap: &BTreeMap<LocalId, LocalId>,
    ) -> HirExpr {
        let kind = match &expr.kind {
            HirExprKind::Local(hlid) => {
                if hlid.0 >= STMT_FN_PARAM_BASE {
                    HirExprKind::Local(*hlid)
                } else if let Some(&nlid) = local_remap.get(hlid) {
                    HirExprKind::Local(nlid)
                } else {
                    HirExprKind::Local(self.capture_host_local(*hlid, false))
                }
            }
            HirExprKind::Cast {
                expr: inner,
                target_base,
            } => HirExprKind::Cast {
                expr: Box::new(self.remap_host_sf_expr(inner, local_remap)),
                target_base: *target_base,
            },
            HirExprKind::Unary { op, expr: inner } => HirExprKind::Unary {
                op: op.clone(),
                expr: Box::new(self.remap_host_sf_expr(inner, local_remap)),
            },
            HirExprKind::Binary { op, lhs, rhs } => HirExprKind::Binary {
                op: op.clone(),
                lhs: Box::new(self.remap_host_sf_expr(lhs, local_remap)),
                rhs: Box::new(self.remap_host_sf_expr(rhs, local_remap)),
            },
            HirExprKind::ComplexCtor { re, im } => HirExprKind::ComplexCtor {
                re: Box::new(self.remap_host_sf_expr(re, local_remap)),
                im: Box::new(self.remap_host_sf_expr(im, local_remap)),
            },
            HirExprKind::IntrinsicCall { kind, args } => HirExprKind::IntrinsicCall {
                kind: *kind,
                args: args
                    .iter()
                    .map(|a| a.as_ref().map(|e| self.remap_host_sf_expr(e, local_remap)))
                    .collect(),
            },
            HirExprKind::Call {
                callee,
                args,
                is_elemental,
                ret_is_pointer,
                ret_is_allocatable,
            } => HirExprKind::Call {
                callee: self.remap_host_sf_callee(callee, local_remap),
                args: args
                    .iter()
                    .map(|a| match a {
                        HirCallArg::Expr {
                            expr: ae,
                            pass_by_value,
                            is_value,
                            may_write,
                            force_copy,
                            pass_as_descriptor,
                            is_proc_arg,
                            pass_char_len,
                            formal_is_opt_non_ap,
                            formal_is_pointer,
                            formal_is_assumed_rank,
                            formal_rank,
                        } => HirCallArg::Expr {
                            expr: self.remap_host_sf_expr(ae, local_remap),
                            pass_by_value: *pass_by_value,
                            is_value: *is_value,
                            may_write: *may_write,
                            force_copy: *force_copy,
                            pass_as_descriptor: *pass_as_descriptor,
                            is_proc_arg: *is_proc_arg,
                            pass_char_len: *pass_char_len,
                            formal_is_opt_non_ap: *formal_is_opt_non_ap,
                            formal_is_pointer: *formal_is_pointer,
                            formal_is_assumed_rank: *formal_is_assumed_rank,
                            formal_rank: *formal_rank,
                        },
                        other => other.clone(),
                    })
                    .collect(),
                is_elemental: *is_elemental,
                ret_is_pointer: *ret_is_pointer,
                ret_is_allocatable: *ret_is_allocatable,
            },
            HirExprKind::ProcRef(callee) => {
                HirExprKind::ProcRef(self.remap_host_sf_callee(callee, local_remap))
            }
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => HirExprKind::Field {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                derived_id: *derived_id,
                field_idx: *field_idx,
            },
            HirExprKind::Substring { base, start, end } => HirExprKind::Substring {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                start: start
                    .as_ref()
                    .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                end: end
                    .as_ref()
                    .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
            },
            HirExprKind::ArrayIndex { base, indices } => HirExprKind::ArrayIndex {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                indices: indices
                    .iter()
                    .map(|i| self.remap_host_sf_expr(i, local_remap))
                    .collect(),
            },
            HirExprKind::ArraySection { base, subscripts } => HirExprKind::ArraySection {
                base: Box::new(self.remap_host_sf_expr(base, local_remap)),
                subscripts: subscripts
                    .iter()
                    .map(|s| match s {
                        HirSubscript::Scalar(e) => {
                            HirSubscript::Scalar(self.remap_host_sf_expr(e, local_remap))
                        }
                        HirSubscript::Triplet { start, end, stride } => HirSubscript::Triplet {
                            start: start
                                .as_ref()
                                .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                            end: end
                                .as_ref()
                                .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                            stride: stride
                                .as_ref()
                                .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
                        },
                        HirSubscript::Vector(e) => {
                            HirSubscript::Vector(self.remap_host_sf_expr(e, local_remap))
                        }
                    })
                    .collect(),
            },
            HirExprKind::StructCtor { derived_id, fields } => HirExprKind::StructCtor {
                derived_id: *derived_id,
                fields: fields
                    .iter()
                    .map(|f| self.remap_host_sf_expr(f, local_remap))
                    .collect(),
            },
            HirExprKind::ArrayCtor { items, char_len } => HirExprKind::ArrayCtor {
                items: items
                    .iter()
                    .map(|it| self.remap_host_sf_ac_item(it, local_remap))
                    .collect(),
                char_len: char_len
                    .as_ref()
                    .map(|e| Box::new(self.remap_host_sf_expr(e, local_remap))),
            },
            other => other.clone(),
        };
        HirExpr::new(expr.ty.clone(), kind, expr.span)
    }

    fn remap_host_expr(&mut self, expr: &HirExpr) -> HirExpr {
        self.remap_host_sf_expr(expr, &BTreeMap::new())
    }

    /// Resolve a variable name in local -> module (own USE) -> host -> implicit order.
    fn resolve_or_implicit_var(&mut self, name: &str, span: Span) -> LocalId {
        if let Some(&lid) = self.local_map.get(name) {
            return lid;
        }
        if self.constants.contains_key(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("cannot assign to or modify PARAMETER `{name}`"),
            ));
            let ty = self
                .var_types
                .get(name)
                .cloned()
                .or_else(|| self.constants.get(name).map(ConstVal::ftype))
                .unwrap_or_else(|| FType::scalar(BaseType::INT4));
            let id = LocalId(self.locals.len() as u32);
            self.locals.push(HirLocal {
                id,
                name: String::from(name),
                ty,
                storage: LocalStorage::Stack,
                is_allocatable: false,
                is_pointer: false,
                is_block_scoped: false,
                dim_exprs: Vec::new(),
                char_len_expr: None,
                init_expr: None,
            });
            return id;
        }
        // Module variable proxy (inherited host mod_vars are pre-filtered against host locals).
        if let Some(mv) = self.mod_vars.get(name).cloned()
            && let Some(gid) = mv.global_id
        {
            let lid = self.alloc_local(
                String::from(name),
                mv.ty.clone(),
                LocalStorage::Global(gid),
                mv.is_allocatable,
                mv.is_pointer,
            );
            self.var_types.insert(String::from(name), mv.ty);
            return lid;
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(hlid) = self
                .host
                .as_deref()
                .and_then(|h| h.host_local_map.get(name).copied())
        {
            return self.capture_host_local(hlid, true);
        }
        if self.external_names.contains_key(name)
            || self.intrinsic_names.contains_key(name)
            || self.visible_procs.contains_key(name)
            || self.derived_map.contains_key(name)
            || self.generics.contains_key(name)
            || self.is_visible_stmt_func(name)
            || self.is_non_result_proc_name(name)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("`{name}` is not a variable"),
            ));
            let id = LocalId(self.locals.len() as u32);
            self.locals.push(HirLocal {
                id,
                name: String::from(name),
                ty: FType::scalar(BaseType::INT4),
                storage: LocalStorage::Stack,
                is_allocatable: false,
                is_pointer: false,
                is_block_scoped: false,
                dim_exprs: Vec::new(),
                char_len_expr: None,
                init_expr: None,
            });
            return id;
        }
        // Implicit declaration when IMPLICIT NONE is not active.
        if let Some(bt) = implicit_type_of(&self.implicit, name) {
            let ty = FType::scalar(bt);
            let is_static = self.save_all || self.saved_vars.contains(name);
            let storage = if is_static {
                let gid = self.create_static_local_global(name, &ty, false, false);
                self.ctx.globals[gid.0 as usize].init_bytes =
                    default_init_bytes_for_type(&ty, &self.ctx.types);
                LocalStorage::Global(gid)
            } else {
                LocalStorage::Stack
            };
            let lid = self.alloc_local(String::from(name), ty.clone(), storage, false, false);
            if !is_static && let Some(def_cv) = default_const_for_type(&ty, &self.ctx.types) {
                self.locals[lid.0 as usize].init_expr = Some(HirExpr::new(
                    ty.clone(),
                    HirExprKind::Const(def_cv),
                    Span::DUMMY,
                ));
            }
            self.var_types.insert(String::from(name), ty);
            return lid;
        }
        self.ctx.errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("undeclared variable `{name}` (IMPLICIT NONE is active)"),
        ));
        let ty = FType::scalar(BaseType::INT4);
        self.alloc_local(String::from(name), ty, LocalStorage::Stack, false, false)
    }

    fn lower_expr(&mut self, expr: &Expr) -> HirExpr {
        let span = expr.span;
        match &expr.kind {
            ExprKind::IntLit { .. }
            | ExprKind::RealLit { .. }
            | ExprKind::BozLit { .. }
            | ExprKind::StringLit { .. }
            | ExprKind::LogicalLit { .. } => {
                let env = self.const_env();
                let cv = match eval_const_expr(expr, &env) {
                    Some(v) => v,
                    None => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("invalid literal value or KIND specifier"),
                        ));
                        ConstVal::Int(0, self.ctx.opts.default_int_kind)
                    }
                };
                HirExpr::new(cv.ftype(), HirExprKind::Const(cv), span)
            }
            ExprKind::ComplexLit { re, im } => {
                let mut hr = self.lower_expr(re);
                let mut hi = self.lower_expr(im);
                let r_null = self.reject_null_expr(&hr, "COMPLEX literal");
                let i_null = self.reject_null_expr(&hi, "COMPLEX literal");
                let r_ok = !r_null
                    && hr.ty.is_scalar()
                    && (hr.ty.base.is_integer() || hr.ty.base.is_real());
                let i_ok = !i_null
                    && hi.ty.is_scalar()
                    && (hi.ty.base.is_integer() || hi.ty.base.is_real());
                if !r_null && !r_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        hr.span,
                        String::from("COMPLEX literal components must be scalar INTEGER or REAL"),
                    ));
                }
                if !i_null && !i_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        hi.span,
                        String::from("COMPLEX literal components must be scalar INTEGER or REAL"),
                    ));
                }
                let rk = match (r_ok.then_some(hr.ty.base), i_ok.then_some(hi.ty.base)) {
                    (Some(BaseType::Real(a)), Some(BaseType::Real(b))) => a.max(b),
                    (Some(BaseType::Real(a)), _) | (_, Some(BaseType::Real(a))) => a,
                    _ => self.ctx.opts.default_real_kind,
                };
                if !r_ok {
                    hr = HirExpr::new(
                        FType::scalar(BaseType::Real(rk)),
                        HirExprKind::Const(ConstVal::Real(0.0, rk)),
                        hr.span,
                    );
                }
                if !i_ok {
                    hi = HirExpr::new(
                        FType::scalar(BaseType::Real(rk)),
                        HirExprKind::Const(ConstVal::Real(0.0, rk)),
                        hi.span,
                    );
                }
                let hr = Self::coerce_expr_base(hr, BaseType::Real(rk));
                let hi = Self::coerce_expr_base(hi, BaseType::Real(rk));
                HirExpr::new(
                    FType::scalar(BaseType::Complex(rk)),
                    HirExprKind::ComplexCtor {
                        re: Box::new(hr),
                        im: Box::new(hi),
                    },
                    span,
                )
            }
            ExprKind::Paren(inner) => {
                let hi = self.lower_expr(inner);
                if self.reject_assumed_size(&hi, "parenthesized expression") {
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                if hi.ty.base == BaseType::Procedure {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("procedure or procedure pointer cannot be parenthesized"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                hi
            }
            ExprKind::Var(name) => {
                if let Some(&lid) = self.local_map.get(name) {
                    let ty = self.locals[lid.0 as usize].ty.clone();
                    return HirExpr::new(ty, HirExprKind::Local(lid), span);
                }
                if let Some(cv) = self.constants.get(name).cloned() {
                    let ty = cv.ftype();
                    return HirExpr::new(ty, HirExprKind::Const(cv), span);
                }
                if let Some(he) = self.try_lookup_existing_var(name, span) {
                    return he;
                }
                let lid = self.resolve_or_implicit_var(name, span);
                let ty = self.locals[lid.0 as usize].ty.clone();
                HirExpr::new(ty, HirExprKind::Local(lid), span)
            }
            ExprKind::Member { base, field } => {
                let hb = self.lower_expr(base);
                if self.reject_null_expr(&hb, "component reference")
                    || self.reject_assumed_size(&hb, "component reference")
                {
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                if let BaseType::Derived(did) = hb.ty.base {
                    let dt = self.ctx.types.get_derived(did);
                    if let Some((fidx, f)) = dt.find_field(field) {
                        // Component of an array of structs preserves the outer array shape!
                        let res_ty = if let Some(outer_arr) = &hb.ty.array {
                            if f.is_pointer || f.is_allocatable || f.ty.is_array() {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    format!(
                                        "cannot access array, POINTER, or ALLOCATABLE component `{field}` of an array"
                                    ),
                                ));
                                return HirExpr::new(
                                    FType::scalar(BaseType::INT4),
                                    HirExprKind::Const(ConstVal::Int(0, 4)),
                                    span,
                                );
                            }
                            FType {
                                base: f.ty.base,
                                array: Some(ArrayType {
                                    kind: ArrayKind::AssumedShape,
                                    dims: outer_arr.dims.clone(),
                                }),
                            }
                        } else {
                            f.ty.clone()
                        };
                        return HirExpr::new(
                            res_ty,
                            HirExprKind::Field {
                                base: Box::new(hb),
                                derived_id: did,
                                field_idx: fidx,
                            },
                            span,
                        );
                    }
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("derived type `{}` has no component `{field}`", dt.name),
                    ));
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("cannot access component `{field}` of non-derived type"),
                    ));
                }
                HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                )
            }
            ExprKind::Substring { base, start, end } => {
                let hb = self.lower_expr(base);
                if self.reject_null_expr(&hb, "substring reference") {
                    return HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(0))),
                        HirExprKind::Const(ConstVal::Char(Vec::new())),
                        span,
                    );
                }
                if matches!(hb.kind, HirExprKind::Substring { .. }) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("cannot subscript or slice a CHARACTER substring"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(0))),
                        HirExprKind::Const(ConstVal::Char(Vec::new())),
                        span,
                    );
                }
                if !hb.ty.base.is_character() {
                    if hb.ty.is_array() {
                        let arg = CallArg::Triplet {
                            start: start.clone(),
                            end: end.clone(),
                            stride: None,
                        };
                        return self.lower_indexing_or_substring(hb, &[arg], span);
                    }
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("substring operation requires CHARACTER operand"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(0))),
                        HirExprKind::Const(ConstVal::Char(Vec::new())),
                        span,
                    );
                }
                let hs = start
                    .as_ref()
                    .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
                let he = end
                    .as_ref()
                    .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
                let cl = infer_substring_len(&hb.ty.base, hs.as_deref(), he.as_deref());
                HirExpr::new(
                    FType {
                        base: BaseType::Character(cl),
                        array: hb.ty.array.clone(),
                    },
                    HirExprKind::Substring {
                        base: Box::new(hb),
                        start: hs,
                        end: he,
                    },
                    span,
                )
            }
            ExprKind::Unary { op, expr: inner } => {
                let hi = self.lower_expr(inner);
                if self.reject_null_expr(&hi, "unary expression") {
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                self.reject_assumed_size(&hi, "unary expression");
                let op_str = match op {
                    UnaryOp::Plus => "+",
                    UnaryOp::Minus => "-",
                    UnaryOp::Not => ".not.",
                    UnaryOp::Defined(s) => s.as_str(),
                };
                let is_intrinsic_unary = match op {
                    UnaryOp::Plus | UnaryOp::Minus => hi.ty.base.is_numeric(),
                    UnaryOp::Not => hi.ty.base.is_logical(),
                    UnaryOp::Defined(_) => false,
                };
                if !is_intrinsic_unary {
                    let lookup = if matches!(op, UnaryOp::Defined(_)) {
                        format!(".{op_str}.")
                    } else {
                        String::from(op_str)
                    };
                    if let Some(sig) = self.resolve_defined_operator(&lookup, &[&hi.ty]) {
                        let callee = self.callee_from_sig(&sig);
                        let inner_paren = expr_has_paren_in_designator(inner);
                        let args =
                            self.marshal_explicit_args(&sig, &[(None, hi, inner_paren)], span);
                        let ret_ty = elemental_ret_type(&sig, &args);
                        return HirExpr::new(
                            ret_ty,
                            HirExprKind::Call {
                                callee,
                                args,
                                is_elemental: sig.is_elemental,
                                ret_is_pointer: sig.ret_is_pointer,
                                ret_is_allocatable: sig.ret_is_allocatable,
                            },
                            span,
                        );
                    }
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("no matching operator `{lookup}` for operand type"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(0, 4)),
                        span,
                    );
                }
                let ty = hi.ty.clone();
                HirExpr::new(
                    ty,
                    HirExprKind::Unary {
                        op: op.clone(),
                        expr: Box::new(hi),
                    },
                    span,
                )
            }
            ExprKind::Binary { op, lhs, rhs } => self.lower_binary(op, lhs, rhs, span),
            ExprKind::ArrayCtor { type_spec, items } => {
                let mut ac_char_len: Option<Box<HirExpr>> = None;
                let explicit_base = type_spec.as_ref().and_then(|ts| {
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
                                "array constructor type-spec cannot have assumed (*) or deferred (:) CHARACTER length",
                            ),
                        ));
                    }
                    let res = {
                        let env = self.const_env();
                        self.ctx.resolve_type_spec(ts, &env, span)
                    };
                    match res {
                        Ok(b) => {
                            if matches!(b, BaseType::Character(CharLen::Dynamic))
                                && let TypeSpec::Character {
                                    len: Some(CharLenSpec::Expr(le)),
                                    ..
                                } = ts
                            {
                                ac_char_len = Some(Box::new(
                                    self.lower_scalar_int_index(le, "array constructor CHARACTER length"),
                                ));
                            }
                            Some(b)
                        }
                        Err(e) => {
                            self.ctx.errors.push(e);
                            None
                        }
                    }
                });
                let mut hitems = Vec::with_capacity(items.len());
                let mut elem_base = explicit_base;
                let mut const_count: Option<i64> = Some(0);
                for it in items {
                    let (hit, b, cnt) = self.lower_ac_item(it);
                    if let Some(eb) = explicit_base {
                        if !const_base_assignable(b, eb, &self.ctx.types) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("incompatible element type in array constructor"),
                            ));
                        }
                        elem_base = Some(eb);
                    } else if let Some(prev) = elem_base {
                        if !ac_bases_compatible(prev, b, &self.ctx.types) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("incompatible element types in array constructor"),
                            ));
                        }
                        elem_base = Some(promote_ac_base(prev, b));
                    } else {
                        elem_base = Some(b);
                    }
                    const_count = match (const_count, cnt) {
                        (Some(a), Some(c)) => a.checked_add(c),
                        _ => None,
                    };
                    hitems.push(hit);
                }
                if type_spec.is_none() && items.is_empty() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("empty array constructor requires a type-spec"),
                    ));
                }
                let eb = elem_base.unwrap_or(BaseType::Integer(self.ctx.opts.default_int_kind));
                let sdim = match const_count {
                    Some(n) => StaticDim::Const { lower: 1, upper: n },
                    None => StaticDim::Dynamic {
                        lower_const: Some(1),
                    },
                };
                HirExpr::new(
                    FType {
                        base: eb,
                        array: Some(ArrayType {
                            kind: ArrayKind::Explicit,
                            dims: alloc::vec![sdim],
                        }),
                    },
                    HirExprKind::ArrayCtor {
                        items: hitems,
                        char_len: ac_char_len,
                    },
                    span,
                )
            }
            ExprKind::CallOrIndex { base, args } => self.lower_call_or_index(base, args, span),
        }
    }

    fn lower_ac_item(&mut self, item: &ArrayCtorItem) -> (HirArrayCtorItem, BaseType, Option<i64>) {
        match item {
            ArrayCtorItem::Expr(e) => {
                let he = self.lower_expr(e);
                self.reject_null_expr(&he, "array constructor");
                self.reject_assumed_size(&he, "array constructor");
                let bt = he.ty.base;
                if bt == BaseType::Procedure {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from("procedure entity cannot appear in an array constructor"),
                    ));
                }
                let cnt = if let Some(arr) = &he.ty.array {
                    arr.const_len().map(|n| n as i64)
                } else {
                    Some(1)
                };
                (HirArrayCtorItem::Expr(he), bt, cnt)
            }
            ArrayCtorItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                // Evaluate loop bounds in outer scope, then bind construct-local implied-DO index.
                let vb = match self.var_types.get(var) {
                    Some(ft) if ft.is_scalar() && ft.base.is_integer() => ft.base,
                    Some(_) => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            start.span,
                            format!(
                                "array constructor implied-DO index `{var}` must be a scalar INTEGER"
                            ),
                        ));
                        BaseType::Integer(self.ctx.opts.default_int_kind)
                    }
                    None => match implicit_type_of(&self.implicit, var) {
                        Some(bt) if bt.is_integer() => bt,
                        Some(_) => {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                start.span,
                                format!(
                                    "array constructor implied-DO index `{var}` must be a scalar INTEGER"
                                ),
                            ));
                            BaseType::Integer(self.ctx.opts.default_int_kind)
                        }
                        None => BaseType::Integer(self.ctx.opts.default_int_kind),
                    },
                };
                let hs = Self::coerce_expr_base(
                    self.lower_scalar_int_index(start, "array constructor implied-DO bound"),
                    vb,
                );
                let he = Self::coerce_expr_base(
                    self.lower_scalar_int_index(end, "array constructor implied-DO bound"),
                    vb,
                );
                let hst = step.as_ref().map(|e| {
                    self.lower_step_expr(e, vb, false, "array constructor implied-DO stride")
                });
                let mut shadowed = ConstructVarShadow::new();
                let lid = self.bind_construct_loop_var(var, vb, "__ac_do", &mut shadowed);
                let mut sub_items = Vec::new();
                let mut bt: Option<BaseType> = None;
                let mut inner_cnt = Some(0i64);
                for it in items {
                    let (hi, b, c) = self.lower_ac_item(it);
                    if let Some(prev) = bt {
                        if !ac_bases_compatible(prev, b, &self.ctx.types) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                start.span,
                                String::from("incompatible element types in array constructor"),
                            ));
                        }
                        bt = Some(promote_ac_base(prev, b));
                    } else {
                        bt = Some(b);
                    }
                    inner_cnt = match (inner_cnt, c) {
                        (Some(a), Some(c)) => a.checked_add(c),
                        _ => None,
                    };
                    sub_items.push(hi);
                }
                self.restore_construct_loop_vars(shadowed);
                let bt = bt.unwrap_or(BaseType::INT4);
                let trips = match (&hs.kind, &he.kind, &hst) {
                    (
                        HirExprKind::Const(ConstVal::Int(lo, _)),
                        HirExprKind::Const(ConstVal::Int(hi, _)),
                        None,
                    ) => triplet_count(*lo, *hi, 1),
                    (
                        HirExprKind::Const(ConstVal::Int(lo, _)),
                        HirExprKind::Const(ConstVal::Int(hi, _)),
                        Some(HirExpr {
                            kind: HirExprKind::Const(ConstVal::Int(st, _)),
                            ..
                        }),
                    ) => triplet_count(*lo, *hi, *st),
                    _ => None,
                };
                let total = match (trips, inner_cnt) {
                    (Some(t), Some(c)) => t.checked_mul(c),
                    _ => None,
                };
                (
                    HirArrayCtorItem::ImpliedDo {
                        items: sub_items,
                        var: lid,
                        start: hs,
                        end: he,
                        step: hst,
                    },
                    bt,
                    total,
                )
            }
        }
    }

    fn lower_binary(&mut self, op: &BinaryOp, lhs: &Expr, rhs: &Expr, span: Span) -> HirExpr {
        let mut hl = self.lower_expr(lhs);
        let mut hr = self.lower_expr(rhs);
        let lhs_null = self.reject_null_expr(&hl, "binary expression");
        let rhs_null = self.reject_null_expr(&hr, "binary expression");
        if lhs_null || rhs_null {
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        self.reject_assumed_size(&hl, "binary expression");
        self.reject_assumed_size(&hr, "binary expression");

        // Check defined operator overload for user-defined ops or derived-type operands.
        let op_sym = match op {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Power => "**",
            BinaryOp::Concat => "//",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "/=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::And => ".and.",
            BinaryOp::Or => ".or.",
            BinaryOp::Eqv => ".eqv.",
            BinaryOp::Neqv => ".neqv.",
            BinaryOp::Defined(s) => s.as_str(),
        };
        let is_intr_op = is_intrinsic_binary_op(op, hl.ty.base, hr.ty.base);
        let ranks_conform = !hl.ty.is_array() || !hr.ty.is_array() || hl.ty.rank() == hr.ty.rank();
        if !is_intr_op || !ranks_conform {
            let lookup = if matches!(op, BinaryOp::Defined(_)) {
                format!(".{op_sym}.")
            } else {
                String::from(op_sym)
            };
            if let Some(sig) = self.resolve_defined_operator(&lookup, &[&hl.ty, &hr.ty]) {
                let callee = self.callee_from_sig(&sig);
                let l_paren = expr_has_paren_in_designator(lhs);
                let r_paren = expr_has_paren_in_designator(rhs);
                let args = self.marshal_explicit_args(
                    &sig,
                    &[(None, hl, l_paren), (None, hr, r_paren)],
                    span,
                );
                let ret_ty = elemental_ret_type(&sig, &args);
                return HirExpr::new(
                    ret_ty,
                    HirExprKind::Call {
                        callee,
                        args,
                        is_elemental: sig.is_elemental,
                        ret_is_pointer: sig.ret_is_pointer,
                        ret_is_allocatable: sig.ret_is_allocatable,
                    },
                    span,
                );
            }
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                if is_intr_op && !ranks_conform {
                    String::from("incompatible array ranks in binary operation")
                } else {
                    format!("no matching operator `{lookup}` for operand types")
                },
            ));
            let is_logical_res = matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::And
                    | BinaryOp::Or
                    | BinaryOp::Eqv
                    | BinaryOp::Neqv
            );
            return if is_logical_res {
                HirExpr::new(
                    FType::scalar(BaseType::LOGICAL4),
                    HirExprKind::Const(ConstVal::Logical(false, 4)),
                    span,
                )
            } else {
                HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                )
            };
        }

        let res_array = combine_array_shapes(hl.ty.array.as_ref(), hr.ty.array.as_ref());

        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                let common = BaseType::promote_numeric(hl.ty.base, hr.ty.base);
                hl = Self::coerce_expr_base(hl, common);
                hr = Self::coerce_expr_base(hr, common);
                HirExpr::new(
                    FType {
                        base: common,
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: op.clone(),
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Power => {
                // Keep integer exponent un-promoted when raising real/complex to an integer!
                let res_base = if (hl.ty.base.is_real() || hl.ty.base.is_complex())
                    && hr.ty.base.is_integer()
                {
                    hl.ty.base
                } else {
                    let common = BaseType::promote_numeric(hl.ty.base, hr.ty.base);
                    hl = Self::coerce_expr_base(hl, common);
                    hr = Self::coerce_expr_base(hr, common);
                    common
                };
                HirExpr::new(
                    FType {
                        base: res_base,
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: BinaryOp::Power,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Concat => {
                let cl = match (hl.ty.base, hr.ty.base) {
                    (
                        BaseType::Character(CharLen::Const(a)),
                        BaseType::Character(CharLen::Const(b)),
                    ) => a
                        .checked_add(b)
                        .filter(|&n| n <= 1_048_576)
                        .map_or(CharLen::Dynamic, CharLen::Const),
                    _ => CharLen::Dynamic,
                };
                HirExpr::new(
                    FType {
                        base: BaseType::Character(cl),
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: BinaryOp::Concat,
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::Lt
            | BinaryOp::Le
            | BinaryOp::Gt
            | BinaryOp::Ge => {
                if hl.ty.base.is_numeric() && hr.ty.base.is_numeric() {
                    let common = BaseType::promote_numeric(hl.ty.base, hr.ty.base);
                    hl = Self::coerce_expr_base(hl, common);
                    hr = Self::coerce_expr_base(hr, common);
                }
                HirExpr::new(
                    FType {
                        base: BaseType::LOGICAL4,
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: op.clone(),
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::And | BinaryOp::Or | BinaryOp::Eqv | BinaryOp::Neqv => {
                let k = match (hl.ty.base, hr.ty.base) {
                    (BaseType::Logical(a), BaseType::Logical(b)) => a.max(b),
                    _ => 4,
                };
                HirExpr::new(
                    FType {
                        base: BaseType::Logical(k),
                        array: res_array,
                    },
                    HirExprKind::Binary {
                        op: op.clone(),
                        lhs: Box::new(hl),
                        rhs: Box::new(hr),
                    },
                    span,
                )
            }
            BinaryOp::Defined(_) => unreachable!(),
        }
    }

    fn lower_call_or_index(&mut self, base: &Expr, args: &[CallArg], span: Span) -> HirExpr {
        // Non-variable base (e.g. `obj%arr(i)` or `a(i)(j:k)`): always indexing or substring.
        let ExprKind::Var(name) = &base.kind else {
            let hb = self.lower_expr(base);
            return self.lower_indexing_or_substring(hb, args, span);
        };

        // 1. Statement function inline expansion (pre-lowered in defining scope; guarded against cycles).
        const MAX_STMT_FN_EXPANSIONS: usize = 4096;
        if self.expanding_stmt_fns.contains(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("recursive statement function `{name}` is not allowed"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        let sf_opt = if let Some(sf) = self.stmt_funcs.get(name).cloned() {
            Some(sf)
        } else if self.is_visible_stmt_func(name)
            && let Some(hsf) = self
                .host
                .as_deref()
                .and_then(|h| h.host_stmt_funcs.get(name).cloned())
        {
            let remapped_body = self.remap_host_sf_expr(&hsf.body, &BTreeMap::new());
            Some(StmtFuncDef {
                param_types: hsf.param_types,
                body: remapped_body,
            })
        } else {
            None
        };
        if let Some(sf) = sf_opt {
            if args.len() != sf.param_types.len() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "statement function `{name}` expects {} argument(s), got {}",
                        sf.param_types.len(),
                        args.len()
                    ),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            self.stmt_fn_expansions += 1;
            if self.stmt_fn_expansions > MAX_STMT_FN_EXPANSIONS {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("statement function `{name}` expansion limit exceeded"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let mut subst_args: Vec<HirExpr> = Vec::with_capacity(sf.param_types.len());
            let mut stmt_fn_arg_err = false;
            for (&p_base, a) in sf.param_types.iter().zip(args.iter()) {
                match a {
                    CallArg::Value {
                        keyword: None,
                        expr,
                    } => {
                        let ha = self.lower_expr(expr);
                        if self.reject_null_expr(&ha, "statement function argument") {
                            stmt_fn_arg_err = true;
                        } else if !ha.ty.is_scalar() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "statement function `{name}` actual argument must be scalar"
                                ),
                            ));
                            stmt_fn_arg_err = true;
                        } else if base_types_compatible(p_base, ha.ty.base, &self.ctx.types) {
                            let coerced = if let BaseType::Character(CharLen::Const(plen)) = p_base
                            {
                                resize_char_expr(ha, plen, expr.span)
                            } else {
                                ha
                            };
                            subst_args.push(coerced);
                        } else if (p_base.is_numeric() && ha.ty.base.is_numeric())
                            || (p_base.is_logical() && ha.ty.base.is_logical())
                        {
                            subst_args.push(Self::coerce_expr_base(ha, p_base));
                        } else {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "incompatible actual argument type for statement function `{name}`"
                                ),
                            ));
                            stmt_fn_arg_err = true;
                        }
                    }
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "keyword argument `{kw}` is not valid in statement function `{name}`"
                            ),
                        ));
                        stmt_fn_arg_err = true;
                    }
                    CallArg::Triplet { .. } => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "subscript triplet is not a valid argument to statement function `{name}`"
                            ),
                        ));
                        stmt_fn_arg_err = true;
                    }
                    CallArg::AltReturn(_) => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "alternate-return specifier is not valid in statement function `{name}`"
                            ),
                        ));
                        stmt_fn_arg_err = true;
                    }
                }
            }
            if stmt_fn_arg_err {
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let Some(expanded) = substitute_hir_expr(
                &sf.body,
                &subst_args,
                &mut self.locals,
                &mut self.ctx.next_anon_id,
                &mut self.stmt_fn_node_budget,
            ) else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("statement function `{name}` expansion exceeds size limit"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            };
            return expanded;
        }

        // 2. Constant array indexing (`PARAM_ARR(i)`), unless shadowed by a local variable.
        if !self.local_map.contains_key(name)
            && let Some(cv) = self.constants.get(name).cloned()
        {
            let ty = cv.ftype();
            let hb = HirExpr::new(ty, HirExprKind::Const(cv), base.span);
            return self.lower_indexing_or_substring(hb, args, span);
        }

        // 3. Declared variable (local, host, or module):
        //    - If array -> array indexing or section.
        //    - If scalar CHARACTER with single triplet -> substring `s(i:j)`.
        //    - If scalar Procedure dummy -> indirect function call.
        let arg_refs: Vec<&CallArg> = args.iter().collect();
        let skip_host_var_for_proc = !self.local_map.contains_key(name)
            && !self.mod_vars.contains_key(name)
            && self.visible_procs.contains_key(name)
            && self.host.as_deref().is_some_and(|h| {
                h.host_local_map.get(name).is_some_and(|&hlid| {
                    let hloc = &h.host_locals[hlid.0 as usize];
                    !hloc.ty.is_array()
                        && hloc.ty.base != BaseType::Procedure
                        && !(hloc.ty.base.is_character()
                            && args.len() == 1
                            && matches!(args[0], CallArg::Triplet { .. }))
                })
            });
        let mut fallback_ret: Option<FType> = None;
        if !skip_host_var_for_proc && let Some(hb) = self.try_lookup_existing_var(name, base.span) {
            if hb.ty.is_array() {
                return self.lower_indexing_or_substring(hb, args, span);
            }
            if hb.ty.base.is_character()
                && args.len() == 1
                && matches!(args[0], CallArg::Triplet { .. })
            {
                return self.lower_indexing_or_substring(hb, args, span);
            }
            if hb.ty.base == BaseType::Procedure {
                let callee = match hb.kind {
                    HirExprKind::Local(lid) if !self.locals[lid.0 as usize].is_pointer => {
                        Some(HirCallee::DummyProc(lid))
                    }
                    HirExprKind::Local(_) | HirExprKind::Global(_) => {
                        Some(HirCallee::ProcPtr(Box::new(hb.clone())))
                    }
                    _ => None,
                };
                if let Some(callee) = callee {
                    let sig_opt = self.visible_procs.get(name).cloned();
                    if sig_opt
                        .as_ref()
                        .is_some_and(|s| s.kind == SubprogramKind::Subroutine)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("cannot call subroutine `{name}` as a function"),
                        ));
                        return HirExpr::new(
                            FType::scalar(BaseType::INT4),
                            HirExprKind::Const(ConstVal::Int(0, 4)),
                            span,
                        );
                    }
                    let hargs = if let Some(ref sig) = sig_opt
                        && sig.has_explicit_interface
                    {
                        self.lower_and_marshal_call_args(sig, &arg_refs, span)
                    } else {
                        self.marshal_implicit_args(&arg_refs, span)
                    };
                    let ret_is_pointer = sig_opt.as_ref().is_some_and(|s| s.ret_is_pointer);
                    let ret_is_allocatable = sig_opt.as_ref().is_some_and(|s| s.ret_is_allocatable);
                    let ret_ty = sig_opt
                        .map(|s| s.ret_type)
                        .or_else(|| {
                            self.var_types
                                .get(name)
                                .filter(|t| t.base != BaseType::Procedure)
                                .cloned()
                        })
                        .unwrap_or_else(|| {
                            let bt = match implicit_type_of(&self.implicit, name) {
                                Some(bt) => bt,
                                None => {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        span,
                                        format!(
                                            "undeclared function `{name}` (IMPLICIT NONE is active)"
                                        ),
                                    ));
                                    BaseType::Real(self.ctx.opts.default_real_kind)
                                }
                            };
                            FType::scalar(bt)
                        });
                    return HirExpr::new(
                        ret_ty,
                        HirExprKind::Call {
                            callee,
                            args: hargs,
                            is_elemental: false,
                            ret_is_pointer,
                            ret_is_allocatable,
                        },
                        span,
                    );
                }
            }
            // Note: recursive or generic call to enclosing function `f(...)` when `f` has no RESULT clause!
            let self_generic_fallthrough = name == &self.proc_name
                && self.proc_kind == SubprogramKind::Function
                && self.generics.contains_key(name);
            if name == &self.proc_name
                && self.proc_kind == SubprogramKind::Function
                && !self_generic_fallthrough
                && let Some(sig) = self.visible_procs.get(name).cloned()
            {
                let bound = self.lower_and_marshal_call_args(&sig, &arg_refs, span);
                let ret_ty = elemental_ret_type(&sig, &bound);
                return HirExpr::new(
                    ret_ty,
                    HirExprKind::Call {
                        callee: HirCallee::Proc(self.proc_id),
                        args: bound,
                        is_elemental: sig.is_elemental,
                        ret_is_pointer: sig.ret_is_pointer,
                        ret_is_allocatable: sig.ret_is_allocatable,
                    },
                    span,
                );
            }
            // Unassigned uninitialized local scalar typed like an F77 intrinsic/external
            // (`DOUBLE PRECISION DSQRT`, `INTEGER KIND`, `DOUBLE PRECISION DDOT`): record declared
            // return type and fall through; all other scalar variables cannot be subscripted.
            let allow_f77_fn_fallthrough = !self.assigned_vars.contains(name)
                && !self.init_exprs_map.contains_key(name)
                && !self.saved_vars.contains(name)
                && !self.is_func_result_name(name)
                && matches!(
                    hb.kind,
                    HirExprKind::Local(lid) if {
                        let loc = &self.locals[lid.0 as usize];
                        !loc.is_allocatable
                            && !loc.is_pointer
                            && !loc.is_block_scoped
                            && (matches!(loc.storage, LocalStorage::Stack)
                                || (self.save_all
                                    && matches!(loc.storage, LocalStorage::Global(_))))
                    }
                );
            if allow_f77_fn_fallthrough {
                fallback_ret = Some(hb.ty);
            } else if !self_generic_fallthrough {
                return self.lower_indexing_or_substring(hb, args, span);
            }
        }

        // 4. Generic INTERFACE overload (checked before derived-type constructor for F2003
        //    generic constructors overloading a derived type name).
        if let Some(cands) = self.generics.get(name).cloned() {
            let err_mark = self.ctx.errors.len();
            let lowered_vals: Vec<(Option<String>, HirExpr, bool)> = args
                .iter()
                .map(|a| self.lower_call_arg_expr(a, false, span))
                .collect();
            if let Some(sig) =
                self.select_overload(&cands, &lowered_vals, SubprogramKind::Function, None)
            {
                let callee = self.callee_from_sig(&sig);
                let bound = self.marshal_explicit_args(&sig, &lowered_vals, span);
                let ret_ty = elemental_ret_type(&sig, &bound);
                return HirExpr::new(
                    ret_ty,
                    HirExprKind::Call {
                        callee,
                        args: bound,
                        is_elemental: sig.is_elemental,
                        ret_is_pointer: sig.ret_is_pointer,
                        ret_is_allocatable: sig.ret_is_allocatable,
                    },
                    span,
                );
            }
            let intr_target = self
                .intrinsic_names
                .get(name)
                .map(String::as_str)
                .unwrap_or(name);
            if !self.derived_map.contains_key(name)
                && !self.visible_procs.get(name).is_some_and(|s| !s.is_abstract)
                && (self.external_names.contains_key(name)
                    || (!is_compile_time_inquiry(intr_target)
                        && lookup_intrinsic_fn(intr_target).is_none()))
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("no matching specific function in generic INTERFACE `{name}`"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            self.ctx.errors.truncate(err_mark);
        }

        // 5. Derived-type structure constructor `Vec3(x, y, z)`.
        if let Some(&did) = self.derived_map.get(name) {
            let dt = self.ctx.types.get_derived(did).clone();
            if dt.size > MAX_STATIC_OBJECT_BYTES {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("derived type `{}` size exceeds limit", dt.name),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let mut field_exprs: Vec<Option<(HirExpr, bool)>> = alloc::vec![None; dt.fields.len()];
            let mut pos = 0usize;
            let mut seen_kw = false;
            for a in args {
                let CallArg::Value { keyword, expr } = a else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("invalid argument in `{}` structure constructor", dt.name),
                    ));
                    continue;
                };
                let is_paren = expr_has_paren_in_designator(expr);
                if let Some(kw) = keyword {
                    seen_kw = true;
                    if let Some((fi, f)) = dt.find_field(kw) {
                        let he = if f.is_pointer && f.ty.base == BaseType::Procedure {
                            self.lower_pointer_rhs(f.ty.base, expr)
                        } else {
                            self.lower_expr(expr)
                        };
                        if field_exprs[fi].is_some() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                format!(
                                    "duplicate component `{kw}` in `{}` structure constructor",
                                    dt.name
                                ),
                            ));
                        } else {
                            field_exprs[fi] = Some((he, is_paren));
                        }
                    } else {
                        let _ = self.lower_expr(expr);
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!("derived type `{}` has no component `{kw}`", dt.name),
                        ));
                    }
                } else if seen_kw {
                    let _ = self.lower_expr(expr);
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!(
                            "positional argument after keyword argument in `{}` structure constructor",
                            dt.name
                        ),
                    ));
                } else if pos < field_exprs.len() {
                    let f = &dt.fields[pos];
                    let he = if f.is_pointer && f.ty.base == BaseType::Procedure {
                        self.lower_pointer_rhs(f.ty.base, expr)
                    } else {
                        self.lower_expr(expr)
                    };
                    if field_exprs[pos].is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            format!(
                                "duplicate component `{}` in `{}` structure constructor",
                                f.name, dt.name
                            ),
                        ));
                    } else {
                        field_exprs[pos] = Some((he, is_paren));
                    }
                    pos += 1;
                } else {
                    let _ = self.lower_expr(expr);
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        expr.span,
                        format!("too many arguments in `{}` structure constructor", dt.name),
                    ));
                }
            }
            let resolved: Vec<HirExpr> = field_exprs
                .into_iter()
                .zip(dt.fields.iter())
                .map(|(opt, f)| match opt {
                    Some((e, is_paren)) => {
                        if is_null_intrinsic(&e) {
                            if is_paren {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    String::from(
                                        "parenthesized NULL() is not valid in structure constructor",
                                    ),
                                ));
                            }
                            if !f.is_pointer && !f.is_allocatable {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    format!(
                                        "NULL() cannot initialize non-POINTER/non-ALLOCATABLE component `{}`",
                                        f.name
                                    ),
                                ));
                            } else if !is_moldless_null_intrinsic(&e) {
                                if !base_types_compatible(f.ty.base, e.ty.base, &self.ctx.types)
                                    || !char_const_lens_match(f.ty.base, e.ty.base)
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        format!(
                                            "incompatible NULL(MOLD) type for component `{}` in `{}` structure constructor",
                                            f.name, dt.name
                                        ),
                                    ));
                                }
                                if e.ty.rank() != f.ty.rank() {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        format!(
                                            "incompatible NULL(MOLD) rank ({}) for component `{}` (rank {}) in `{}` structure constructor",
                                            e.ty.rank(),
                                            f.name,
                                            f.ty.rank(),
                                            dt.name
                                        ),
                                    ));
                                }
                            }
                            e
                        } else {
                            self.reject_assumed_size(&e, "structure constructor");
                            let base_ok = if f.is_pointer {
                                base_types_compatible(f.ty.base, e.ty.base, &self.ctx.types)
                                    && char_const_lens_match(f.ty.base, e.ty.base)
                            } else {
                                const_base_assignable(e.ty.base, f.ty.base, &self.ctx.types)
                            };
                            if !base_ok {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    format!(
                                        "incompatible type for component `{}` in `{}` structure constructor",
                                        f.name, dt.name
                                    ),
                                ));
                            }
                            let rank_ok = if f.is_pointer || (f.is_allocatable && f.ty.is_array()) {
                                e.ty.rank() == f.ty.rank()
                            } else {
                                !e.ty.is_array() || e.ty.rank() == f.ty.rank()
                            };
                            if !rank_ok {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    e.span,
                                    format!(
                                        "incompatible rank ({}) for component `{}` (rank {}) in `{}` structure constructor",
                                        e.ty.rank(),
                                        f.name,
                                        f.ty.rank(),
                                        dt.name
                                    ),
                                ));
                            }
                            if f.is_pointer {
                                self.validate_pointer_target(
                                    f.ty.base,
                                    &e,
                                    is_paren,
                                    e.span,
                                    "structure constructor pointer component",
                                );
                            }
                            if !f.is_pointer
                                && !f.is_allocatable
                                && ((f.ty.base.is_numeric() && e.ty.base.is_numeric())
                                    || (f.ty.base.is_logical() && e.ty.base.is_logical()))
                            {
                                Self::coerce_expr_base(e, f.ty.base)
                            } else {
                                e
                            }
                        }
                    }
                    None => {
                        let (ft, cv) = if f.is_allocatable {
                            (f.ty.clone(), ConstVal::Null)
                        } else if let Some(def) = &f.default_init {
                            if f.is_pointer {
                                (f.ty.clone(), ConstVal::Null)
                            } else {
                                (def.ftype(), def.clone())
                            }
                        } else if !f.is_pointer
                            && let Some(def) = default_const_for_type(&f.ty, &self.ctx.types)
                        {
                            (def.ftype(), def)
                        } else {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "missing value for component `{}` in `{}` structure constructor",
                                    f.name, dt.name
                                ),
                            ));
                            if f.is_pointer {
                                (f.ty.clone(), ConstVal::Null)
                            } else {
                                let cv = zero_const_for_type(&f.ty, &self.ctx.types);
                                (cv.ftype(), cv)
                            }
                        };
                        HirExpr::new(ft, HirExprKind::Const(cv), span)
                    }
                })
                .collect();
            return HirExpr::new(
                FType::scalar(BaseType::Derived(did)),
                HirExprKind::StructCtor {
                    derived_id: did,
                    fields: resolved,
                },
                span,
            );
        }

        // 6. Visible module/internal/interface procedure.
        if let Some(sig) = self.visible_procs.get(name).cloned() {
            if sig.is_abstract {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot call abstract interface `{name}`"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            if sig.kind == SubprogramKind::Subroutine {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot call subroutine `{name}` as a function"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            let callee = self.callee_from_sig(&sig);
            let bound = self.lower_and_marshal_call_args(&sig, &arg_refs, span);
            let ret_ty = elemental_ret_type(&sig, &bound);
            return HirExpr::new(
                ret_ty,
                HirExprKind::Call {
                    callee,
                    args: bound,
                    is_elemental: sig.is_elemental,
                    ret_is_pointer: sig.ret_is_pointer,
                    ret_is_allocatable: sig.ret_is_allocatable,
                },
                span,
            );
        }

        if self.is_main_program_name(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("program name `{name}` cannot be called or indexed"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }

        // 7. Compile-time inquiry intrinsics (`KIND`, `HUGE`, `EPSILON`, `SELECTED_REAL_KIND`, ...).
        let intr_target = self
            .intrinsic_names
            .get(name)
            .cloned()
            .unwrap_or_else(|| String::from(name));
        let ext_target = self
            .external_names
            .get(name)
            .map(|i| i.target.as_str())
            .unwrap_or(name);
        let prefer_defined_ext =
            fallback_ret.is_some() && self.ctx.defined_ext_procs.contains_key(ext_target);
        if !self.external_names.contains_key(name)
            && !prefer_defined_ext
            && is_compile_time_inquiry(&intr_target)
        {
            let cv = self.eval_inquiry_intrinsic(&intr_target, args, span);
            return HirExpr::new(cv.ftype(), HirExprKind::Const(cv), span);
        }

        // 8. Standard intrinsic functions (unless explicitly declared EXTERNAL).
        if !self.external_names.contains_key(name)
            && !prefer_defined_ext
            && let Some(ispec) = lookup_intrinsic_fn(&intr_target)
        {
            return self.lower_intrinsic_fn(&intr_target, ispec, args, span);
        }

        if self.intrinsic_names.contains_key(name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("intrinsic `{name}` is not a function"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }

        // 9. Known external function or implicit F77 external function call.
        let declared_ret = self.var_types.get(name).cloned().or(fallback_ret);
        self.lower_external_fn_call(name, declared_ret, args, span)
    }

    fn try_lookup_existing_var(&mut self, name: &str, span: Span) -> Option<HirExpr> {
        if let Some(&lid) = self.local_map.get(name) {
            let ty = self.locals[lid.0 as usize].ty.clone();
            return Some(HirExpr::new(ty, HirExprKind::Local(lid), span));
        }
        if let Some(mv) = self.mod_vars.get(name).cloned()
            && let Some(gid) = mv.global_id
        {
            return Some(HirExpr::new(mv.ty, HirExprKind::Global(gid), span));
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(hlid) = self
                .host
                .as_deref()
                .and_then(|h| h.host_local_map.get(name).copied())
        {
            let lid = self.capture_host_local(hlid, true);
            let ty = self.locals[lid.0 as usize].ty.clone();
            return Some(HirExpr::new(ty, HirExprKind::Local(lid), span));
        }
        None
    }

    fn lower_indexing_or_substring(
        &mut self,
        base: HirExpr,
        args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        if self.reject_null_expr(&base, "subscript expression") {
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        if matches!(base.kind, HirExprKind::Substring { .. }) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("cannot subscript or slice a CHARACTER substring"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        // Scalar CHARACTER substring `s(i:j)` or scalar-char component of array `pts(:)%s(i:j)`.
        let is_scalar_comp_of_array = matches!(
            &base.kind,
            HirExprKind::Field {
                base: fb,
                derived_id,
                field_idx,
            } if fb.ty.is_array()
                && self.ctx.types.get_derived(*derived_id).fields[*field_idx]
                    .ty
                    .is_scalar()
        );
        if base.ty.base.is_character()
            && args.len() == 1
            && let CallArg::Triplet { start, end, stride } = &args[0]
            && (base.ty.is_scalar() || is_scalar_comp_of_array)
        {
            if stride.is_some() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("CHARACTER substring cannot have a stride"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::Character(CharLen::Const(0))),
                    HirExprKind::Const(ConstVal::Char(Vec::new())),
                    span,
                );
            }
            let hs = start
                .as_ref()
                .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
            let he = end
                .as_ref()
                .map(|e| Box::new(self.lower_scalar_int_index(e, "substring bound")));
            let cl = infer_substring_len(&base.ty.base, hs.as_deref(), he.as_deref());
            return HirExpr::new(
                FType {
                    base: BaseType::Character(cl),
                    array: base.ty.array.clone(),
                },
                HirExprKind::Substring {
                    base: Box::new(base),
                    start: hs,
                    end: he,
                },
                span,
            );
        }

        if !base.ty.is_array() || is_scalar_comp_of_array {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("cannot subscript non-array expression"),
            ));
            return HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }
        if args.len() != base.ty.rank() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "wrong number of subscripts: expected {}, got {}",
                    base.ty.rank(),
                    args.len()
                ),
            ));
            return HirExpr::new(
                FType::scalar(base.ty.base),
                HirExprKind::Const(ConstVal::Int(0, 4)),
                span,
            );
        }

        let mut is_section = false;
        let mut subscripts = Vec::with_capacity(args.len());
        let mut result_dims = Vec::new();
        for (dim_idx, a) in args.iter().enumerate() {
            let base_const_dim = base
                .ty
                .array
                .as_ref()
                .and_then(|arr| arr.dims.get(dim_idx))
                .and_then(|d| match d {
                    StaticDim::Const { lower, upper } => Some((*lower, *upper)),
                    _ => None,
                });
            let base_is_empty = base_const_dim.is_some_and(|(blo, bhi)| blo > bhi);
            match a {
                CallArg::Value { keyword, expr } => {
                    if keyword.is_some() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            String::from("keyword argument is not valid in an array subscript"),
                        ));
                    }
                    let he = self.lower_expr(expr);
                    if self.reject_null_expr(&he, "array subscript") {
                        subscripts.push(HirSubscript::Scalar(HirExpr::new(
                            FType::scalar(BaseType::INT8),
                            HirExprKind::Const(ConstVal::Int(1, 8)),
                            expr.span,
                        )));
                    } else if he.ty.is_array() {
                        self.reject_assumed_size(&he, "vector subscript");
                        if he.ty.rank() != 1 {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                String::from("vector subscript must be a rank-1 array"),
                            ));
                        }
                        if !he.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                expr.span,
                                String::from("vector subscript must have INTEGER type"),
                            ));
                        }
                        is_section = true;
                        let ext = if base_is_empty {
                            StaticDim::Const { lower: 1, upper: 0 }
                        } else {
                            he.ty
                                .array
                                .as_ref()
                                .and_then(|arr| arr.dims.first())
                                .and_then(|d| d.const_extent())
                                .map_or(
                                    StaticDim::Dynamic {
                                        lower_const: Some(1),
                                    },
                                    |n| StaticDim::Const { lower: 1, upper: n },
                                )
                        };
                        result_dims.push(ext);
                        subscripts.push(HirSubscript::Vector(he));
                    } else if !he.ty.base.is_integer() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            expr.span,
                            String::from("array subscript must have INTEGER type"),
                        ));
                        subscripts.push(HirSubscript::Scalar(HirExpr::new(
                            FType::scalar(BaseType::INT8),
                            HirExprKind::Const(ConstVal::Int(1, 8)),
                            expr.span,
                        )));
                    } else {
                        subscripts.push(HirSubscript::Scalar(Self::coerce_expr_base(
                            he,
                            BaseType::INT8,
                        )));
                    }
                }
                CallArg::Triplet { start, end, stride } => {
                    is_section = true;
                    if base.ty.is_assumed_size() && dim_idx + 1 == base.ty.rank() && end.is_none() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from(
                                "subscript triplet on last dimension of assumed-size array must specify an upper bound",
                            ),
                        ));
                    }
                    let hs = start.as_ref().map(|e| {
                        Box::new(self.lower_scalar_int_index(e, "subscript triplet bound"))
                    });
                    let he = end.as_ref().map(|e| {
                        Box::new(self.lower_scalar_int_index(e, "subscript triplet bound"))
                    });
                    let hst = stride.as_ref().map(|e| {
                        Box::new(self.lower_step_expr(
                            e,
                            BaseType::INT8,
                            false,
                            "subscript triplet stride",
                        ))
                    });
                    let const_i64 = |e: &HirExpr| -> Option<i64> {
                        if let HirExprKind::Const(cv) = &e.kind {
                            cv.as_i64()
                        } else {
                            None
                        }
                    };
                    let st_c = match (&hst, stride.as_deref()) {
                        (None, _) => Some(1i64),
                        (Some(e), raw) => const_i64(e).or_else(|| {
                            raw.and_then(|re| {
                                let env = self.const_env();
                                eval_const_expr(re, &env).and_then(|v| v.as_i64())
                            })
                        }),
                    };
                    let lo_c = match (&hs, base_const_dim) {
                        (Some(e), _) => const_i64(e),
                        (None, Some((blo, _))) => Some(blo),
                        _ => None,
                    };
                    let hi_c = match (&he, base_const_dim) {
                        (Some(e), _) => const_i64(e),
                        (None, Some((_, bhi))) => Some(bhi),
                        _ => None,
                    };
                    let sec_dim = triplet_static_dim(base_is_empty, lo_c, hi_c, st_c);
                    result_dims.push(sec_dim);
                    subscripts.push(HirSubscript::Triplet {
                        start: hs,
                        end: he,
                        stride: hst,
                    });
                }
                CallArg::AltReturn(_) => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("invalid alternate-return specifier in array subscript"),
                    ));
                    subscripts.push(HirSubscript::Scalar(HirExpr::new(
                        FType::scalar(BaseType::INT8),
                        HirExprKind::Const(ConstVal::Int(1, 8)),
                        span,
                    )));
                }
            }
        }

        if is_section {
            HirExpr::new(
                FType {
                    base: base.ty.base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: result_dims,
                    }),
                },
                HirExprKind::ArraySection {
                    base: Box::new(base),
                    subscripts,
                },
                span,
            )
        } else {
            let indices: Vec<HirExpr> = subscripts
                .into_iter()
                .filter_map(|s| match s {
                    HirSubscript::Scalar(e) => Some(e),
                    _ => None,
                })
                .collect();
            HirExpr::new(
                FType::scalar(base.ty.base),
                HirExprKind::ArrayIndex {
                    base: Box::new(base),
                    indices,
                },
                span,
            )
        }
    }

    fn lower_external_fn_call(
        &mut self,
        name: &str,
        declared_ret: Option<FType>,
        args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        let arg_refs: Vec<&CallArg> = args.iter().collect();
        let ext_info = self.external_names.get(name).cloned();
        let ext_target = ext_info
            .as_ref()
            .map(|i| i.target.clone())
            .unwrap_or_else(|| String::from(name));
        let eff_ret = declared_ret.or_else(|| {
            ext_info
                .as_ref()
                .and_then(|i| i.implicit_ret.map(FType::scalar))
        });
        let ext_fixed_untyped = ext_info.as_ref().is_some_and(|i| i.fixed_implicit);
        if let Some(sig) = self.ctx.defined_ext_procs.get(&ext_target).cloned() {
            if sig.kind == SubprogramKind::Subroutine {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("cannot call subroutine `{name}` as a function"),
                ));
                return HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                );
            }
            if eff_ret.is_none()
                && (ext_fixed_untyped || implicit_type_of(&self.implicit, name).is_none())
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("undeclared function `{name}` (IMPLICIT NONE is active)"),
                ));
            }
            let callee = self.callee_from_sig(&sig);
            let hargs = self.lower_and_marshal_call_args(&sig, &arg_refs, span);
            let ret_ty = elemental_ret_type(&sig, &hargs);
            return HirExpr::new(
                ret_ty,
                HirExprKind::Call {
                    callee,
                    args: hargs,
                    is_elemental: sig.is_elemental,
                    ret_is_pointer: sig.ret_is_pointer,
                    ret_is_allocatable: sig.ret_is_allocatable,
                },
                span,
            );
        }

        let ret_ty = eff_ret.unwrap_or_else(|| {
            let bt = if ext_fixed_untyped {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("EXTERNAL procedure `{name}` has no IMPLICIT type"),
                ));
                BaseType::Real(self.ctx.opts.default_real_kind)
            } else {
                match implicit_type_of(&self.implicit, name) {
                    Some(bt) => bt,
                    None => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("undeclared function `{name}` (IMPLICIT NONE is active)"),
                        ));
                        BaseType::Real(self.ctx.opts.default_real_kind)
                    }
                }
            };
            FType::scalar(bt)
        });
        let link = format!("{ext_target}_");
        let eid = self
            .ctx
            .get_or_create_extern_proc(&link, ret_ty.clone(), false, false, false);
        let hargs = self.marshal_implicit_args(&arg_refs, span);
        HirExpr::new(
            ret_ty,
            HirExprKind::Call {
                callee: HirCallee::Extern(eid),
                args: hargs,
                is_elemental: false,
                ret_is_pointer: false,
                ret_is_allocatable: false,
            },
            span,
        )
    }

    fn eval_inquiry_intrinsic(&mut self, name: &str, args: &[CallArg], span: Span) -> ConstVal {
        if matches!(name, "selected_int_kind" | "selected_real_kind") {
            let env = self.const_env();
            if let Some(cv) = eval_const_intrinsic(name, args, &env) {
                return cv;
            }
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("invalid arguments for inquiry intrinsic `{name}`"),
            ));
            return ConstVal::Int(4, self.ctx.opts.default_int_kind);
        }
        if name.starts_with("ieee_support_") {
            if args.is_empty() {
                return ConstVal::Logical(true, 4);
            }
            let arg_expr = if args.len() == 1 {
                match &args[0] {
                    CallArg::Value {
                        keyword: None,
                        expr,
                    } => Some(expr),
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } if kw == "x" => Some(expr),
                    _ => None,
                }
            } else {
                None
            };
            let Some(expr) = arg_expr else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("invalid arguments for inquiry intrinsic `{name}`"),
                ));
                return ConstVal::Logical(false, 4);
            };
            let he = self.lower_expr(expr);
            if is_moldless_null_intrinsic(&he) || !he.ty.base.is_real() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    format!("invalid argument type for inquiry intrinsic `{name}`"),
                ));
                return ConstVal::Logical(false, 4);
            }
            return ConstVal::Logical(true, 4);
        }
        if name == "new_line" {
            let Some(expr) = (if args.len() == 1 {
                match &args[0] {
                    CallArg::Value {
                        keyword: None,
                        expr,
                    } => Some(expr),
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } if kw == "a" => Some(expr),
                    _ => None,
                }
            } else {
                None
            }) else {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("inquiry intrinsic `new_line` requires 1 argument (`a`)"),
                ));
                return ConstVal::Char(alloc::vec![b'\n']);
            };
            let he = self.lower_expr(expr);
            if is_moldless_null_intrinsic(&he) || !he.ty.base.is_character() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    expr.span,
                    String::from("NEW_LINE argument `a` must be of type CHARACTER"),
                ));
            }
            return ConstVal::Char(alloc::vec![b'\n']);
        }
        if name == "compiler_version" || name == "compiler_options" {
            if !args.is_empty() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("intrinsic `{name}` takes no arguments"),
                ));
            }
            return if name == "compiler_version" {
                ConstVal::Char(b"badc Fortran 90".to_vec())
            } else {
                ConstVal::Char(Vec::new())
            };
        }
        let expected_kw = if name == "bit_size" { "i" } else { "x" };
        let Some(expr) = (if args.len() == 1 {
            match &args[0] {
                CallArg::Value {
                    keyword: None,
                    expr,
                } => Some(expr),
                CallArg::Value {
                    keyword: Some(kw),
                    expr,
                } if kw == expected_kw => Some(expr),
                _ => None,
            }
        } else {
            None
        }) else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("inquiry intrinsic `{name}` requires 1 argument (`{expected_kw}`)"),
            ));
            return ConstVal::Int(4, self.ctx.opts.default_int_kind);
        };
        let he = self.lower_expr(expr);
        if is_moldless_null_intrinsic(&he) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                format!("NULL() without MOLD is not valid in inquiry intrinsic `{name}`"),
            ));
            return ConstVal::Int(4, self.ctx.opts.default_int_kind);
        }
        if let Some(cv) = eval_type_inquiry(name, he.ty.base, self.ctx.opts.default_int_kind) {
            return cv;
        }
        self.ctx.errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("invalid argument type for inquiry intrinsic `{name}`"),
        ));
        ConstVal::Int(4, self.ctx.opts.default_int_kind)
    }

    fn lower_intrinsic_fn(
        &mut self,
        name: &str,
        ispec: super::intrinsics::IntrinsicFnSpec,
        raw_args: &[CallArg],
        span: Span,
    ) -> HirExpr {
        use IntrinsicFnKind::*;
        if ispec.kind == Associated {
            let raw_slots =
                self.bind_raw_keyword_args(raw_args, ispec.keywords, "ASSOCIATED", span);
            let ptr_raw = raw_slots.first().and_then(|o| *o);
            let ptr_is_paren = ptr_raw.is_some_and(expr_has_paren_in_designator);
            let ptr_h = ptr_raw.map(|e| self.lower_expr(e));
            let tgt_raw = raw_slots.get(1).and_then(|o| *o);
            let tgt_is_paren = tgt_raw.is_some_and(expr_has_paren_in_designator);
            let tgt_h = tgt_raw.map(|e| {
                if ptr_h
                    .as_ref()
                    .is_some_and(|p| p.ty.base == BaseType::Procedure)
                {
                    self.lower_pointer_rhs(BaseType::Procedure, e)
                } else {
                    self.lower_expr(e)
                }
            });
            match ptr_h.as_ref() {
                Some(p) if !ptr_is_paren && self.hir_expr_is_pointer(p) => {
                    if let Some(t) = tgt_h.as_ref() {
                        if t.ty.rank() != p.ty.rank() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                t.span,
                                format!(
                                    "ASSOCIATED TARGET rank ({}) does not match POINTER rank ({})",
                                    t.ty.rank(),
                                    p.ty.rank()
                                ),
                            ));
                        }
                        if !base_types_compatible(p.ty.base, t.ty.base, &self.ctx.types)
                            || !char_const_lens_match(p.ty.base, t.ty.base)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                t.span,
                                String::from("incompatible types in ASSOCIATED"),
                            ));
                        }
                        if tgt_is_paren || !self.hir_expr_is_pointer(t) {
                            self.validate_pointer_target(
                                p.ty.base,
                                t,
                                tgt_is_paren,
                                t.span,
                                "ASSOCIATED TARGET",
                            );
                        }
                    }
                }
                Some(p) => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    p.span,
                    String::from("ASSOCIATED POINTER argument must have POINTER attribute"),
                )),
                None => self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    String::from("ASSOCIATED requires a POINTER argument"),
                )),
            }
            return HirExpr::new(
                FType::scalar(BaseType::LOGICAL4),
                HirExprKind::IntrinsicCall {
                    kind: Associated,
                    args: alloc::vec![ptr_h, tgt_h],
                },
                span,
            );
        }
        let mut hargs = self.bind_intrinsic_args(raw_args, ispec.keywords, ispec.kind, name, span);
        for e in hargs.iter().flatten() {
            self.reject_null_expr(e, &format!("intrinsic `{name}`"));
            if e.ty.base == BaseType::Procedure
                && !matches!(ispec.kind, Associated | Present | Null)
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    e.span,
                    format!("procedure entity is not a valid argument to intrinsic `{name}`"),
                ));
            }
        }
        if !matches!(
            ispec.kind,
            Size | Lbound
                | Ubound
                | Rank
                | StorageSize
                | Len
                | Allocated
                | Associated
                | Present
                | CLoc
                | Null
        ) {
            for e in hargs.iter().flatten() {
                self.reject_assumed_size(e, &format!("intrinsic `{name}`"));
            }
        }

        // Extract optional KIND argument if present (supporting compound constant expressions).
        let kind_idx = ispec.keywords.iter().position(|&k| k == "kind");
        let raw_result_kind = kind_idx.and_then(|ki| {
            if let Some(Some(HirExpr {
                kind: HirExprKind::Const(ConstVal::Int(k, _)),
                ..
            })) = hargs.get(ki)
            {
                return Some(*k);
            }
            let raw_e = raw_args
                .iter()
                .find_map(|a| match a {
                    CallArg::Value {
                        keyword: Some(kw),
                        expr,
                    } if kw == "kind" => Some(expr),
                    _ => None,
                })
                .or_else(|| {
                    let mut pos = 0usize;
                    for a in raw_args {
                        if let CallArg::Value {
                            keyword: None,
                            expr,
                        } = a
                        {
                            if pos == ki {
                                return Some(expr);
                            }
                            pos += 1;
                        }
                    }
                    None
                })?;
            let env = self.const_env();
            eval_const_expr(raw_e, &env)?.as_i64()
        });
        let result_kind = raw_result_kind.map(|k| k.clamp(1, 16) as u8);
        let def_ik = self.ctx.opts.default_int_kind;
        if let Some(ki) = kind_idx
            && let Some(Some(ke)) = hargs.get(ki)
            && (!ke.ty.is_scalar() || !ke.ty.base.is_integer() || result_kind.is_none())
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ke.span,
                format!("`{name}` KIND argument must be a scalar constant INTEGER"),
            ));
        }

        let arg0_ty = hargs.first().and_then(|o| o.as_ref()).map(|e| e.ty.clone());
        let arg1_ty = hargs.get(1).and_then(|o| o.as_ref()).map(|e| e.ty.clone());

        // Determine elemental array shape if any non-KIND argument is an array.
        let elem_array = if ispec.elemental {
            let mut acc: Option<ArrayType> = None;
            for (idx, opt) in hargs.iter().enumerate() {
                if kind_idx == Some(idx) {
                    continue;
                }
                let Some(e) = opt else {
                    continue;
                };
                if let (Some(a), Some(b)) = (acc.as_ref(), e.ty.array.as_ref())
                    && a.rank() != b.rank()
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("incompatible array ranks in elemental intrinsic"),
                    ));
                }
                acc = combine_array_shapes(acc.as_ref(), e.ty.array.as_ref());
            }
            acc
        } else {
            None
        };

        let arg2_ty = hargs.get(2).and_then(|o| o.as_ref()).map(|e| e.ty.clone());

        let ret_ty = match ispec.kind {
            Int | Nint | Floor | Ceiling => {
                let ok = arg0_ty.as_ref().is_some_and(|t| {
                    if ispec.kind == Int && !matches!(name, "ifix" | "idint") {
                        t.base.is_numeric()
                    } else {
                        t.base.is_real()
                    }
                });
                if !ok {
                    let expected = if ispec.kind == Int && !matches!(name, "ifix" | "idint") {
                        "numeric"
                    } else {
                        "REAL"
                    };
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a {expected} argument"),
                    ));
                }
                let k = result_kind
                    .map(normalize_int_kind)
                    .or_else(|| {
                        ispec.specific_ret.and_then(|b| match b {
                            BaseType::Integer(k) => Some(k),
                            _ => None,
                        })
                    })
                    .unwrap_or(self.ctx.opts.default_int_kind);
                FType {
                    base: BaseType::Integer(k),
                    array: elem_array,
                }
            }
            Real => {
                let ok = arg0_ty.as_ref().is_some_and(|t| match name {
                    "float" => t.base.is_integer(),
                    "sngl" => t.base.is_real(),
                    _ => t.base.is_numeric(),
                });
                if !ok {
                    let expected = match name {
                        "float" => "an INTEGER",
                        "sngl" => "a REAL",
                        _ => "a numeric",
                    };
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires {expected} argument"),
                    ));
                }
                let k = result_kind
                    .map(normalize_real_kind)
                    .or_else(|| {
                        ispec.specific_ret.and_then(|b| match b {
                            BaseType::Real(k) => Some(k),
                            _ => None,
                        })
                    })
                    .unwrap_or_else(|| match arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Complex(ck)) if raw_args.len() == 1 => ck,
                        _ => self.ctx.opts.default_real_kind,
                    });
                FType {
                    base: BaseType::Real(k),
                    array: elem_array,
                }
            }
            Dble => {
                let ok = arg0_ty.as_ref().is_some_and(|t| {
                    if name == "dfloat" {
                        t.base.is_integer()
                    } else {
                        t.base.is_numeric()
                    }
                });
                if !ok {
                    let expected = if name == "dfloat" {
                        "an INTEGER"
                    } else {
                        "a numeric"
                    };
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires {expected} argument"),
                    ));
                }
                FType {
                    base: BaseType::REAL8,
                    array: elem_array,
                }
            }
            Dprod => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_real())
                    || !arg1_ty.as_ref().is_some_and(|t| t.base.is_real())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("DPROD requires two REAL arguments"),
                    ));
                }
                FType {
                    base: BaseType::REAL8,
                    array: elem_array,
                }
            }
            Cmplx => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_numeric()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` X argument must be numeric"),
                    ));
                }
                if let Some(y_ty) = arg1_ty.as_ref() {
                    if arg0_ty.as_ref().is_some_and(|t| t.base.is_complex()) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` Y argument is not allowed when X is COMPLEX"),
                        ));
                    } else if !(y_ty.base.is_integer() || y_ty.base.is_real()) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` Y argument must be INTEGER or REAL"),
                        ));
                    }
                }
                let k = result_kind
                    .map(normalize_real_kind)
                    .or_else(|| {
                        ispec.specific_ret.and_then(|b| match b {
                            BaseType::Complex(k) => Some(k),
                            _ => None,
                        })
                    })
                    .unwrap_or(self.ctx.opts.default_real_kind);
                FType {
                    base: BaseType::Complex(k),
                    array: elem_array,
                }
            }
            Aimag => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_complex()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a COMPLEX argument"),
                    ));
                }
                let k = match ispec.specific_ret {
                    Some(BaseType::Real(k)) => k,
                    _ => match arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Complex(k)) => k,
                        _ => self.ctx.opts.default_real_kind,
                    },
                };
                FType {
                    base: BaseType::Real(k),
                    array: elem_array,
                }
            }
            Conjg => {
                let ok = arg0_ty.as_ref().is_some_and(|t| t.base.is_complex());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a COMPLEX argument"),
                    ));
                }
                let base = ispec
                    .specific_ret
                    .or_else(|| ok.then(|| arg0_ty.as_ref().unwrap().base))
                    .unwrap_or(BaseType::CMPLX4);
                FType {
                    base,
                    array: elem_array,
                }
            }
            Abs => {
                let ok = arg0_ty.as_ref().is_some_and(|t| match name {
                    "iabs" => t.base.is_integer(),
                    "dabs" => t.base.is_real(),
                    "cabs" | "zabs" | "cdabs" => t.base.is_complex(),
                    _ => t.base.is_numeric(),
                });
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` argument has invalid type"),
                    ));
                }
                let base = if let Some(sr) = ispec.specific_ret {
                    sr
                } else {
                    match arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Complex(k)) => BaseType::Real(k),
                        Some(b) if b.is_numeric() => b,
                        _ => BaseType::REAL4,
                    }
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Char => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires an INTEGER argument"),
                    ));
                }
                if raw_result_kind.is_some_and(|k| k != 1) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` KIND argument must be 1"),
                    ));
                }
                FType {
                    base: BaseType::Character(CharLen::Const(1)),
                    array: elem_array,
                }
            }
            Ichar => {
                if !arg0_ty.as_ref().is_some_and(|t| {
                    t.base.is_character()
                        && !matches!(t.base, BaseType::Character(CharLen::Const(n)) if n != 1)
                }) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a length-1 CHARACTER argument"),
                    ));
                }
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                FType {
                    base: BaseType::Integer(k),
                    array: elem_array,
                }
            }
            Logical => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_logical()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("LOGICAL requires a LOGICAL argument"),
                    ));
                }
                let k = result_kind.map(normalize_int_kind).unwrap_or(4);
                FType {
                    base: BaseType::Logical(k),
                    array: elem_array,
                }
            }
            Transfer => {
                if arg0_ty.is_none() || arg1_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("TRANSFER requires SOURCE and MOLD arguments"),
                    ));
                }
                let size_opt = hargs.get(2).and_then(|o| o.as_ref());
                if let Some(sz) = size_opt
                    && (!sz.ty.is_scalar() || !sz.ty.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sz.span,
                        String::from("TRANSFER SIZE argument must be a scalar INTEGER"),
                    ));
                }
                let mold_base = arg1_ty.as_ref().map_or(BaseType::INT4, |t| t.base);
                let arr = if size_opt.is_some() || arg1_ty.as_ref().is_some_and(FType::is_array) {
                    Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic {
                            lower_const: Some(1)
                        }],
                    })
                } else {
                    None
                };
                FType {
                    base: mold_base,
                    array: arr,
                }
            }
            Max | Min => {
                let mut has_int = false;
                let mut has_real = false;
                let mut has_char = false;
                let mut has_bad = false;
                for e in hargs.iter().flatten() {
                    if e.ty.base.is_character() {
                        has_char = true;
                    } else if e.ty.base.is_integer() {
                        has_int = true;
                    } else if e.ty.base.is_real() {
                        has_real = true;
                    } else {
                        has_bad = true;
                    }
                }
                let cat_count = u8::from(has_int) + u8::from(has_real) + u8::from(has_char);
                let specific_ok = match name {
                    "max0" | "min0" | "amax0" | "amin0" => has_int && !has_real && !has_char,
                    "max1" | "min1" | "amax1" | "amin1" | "dmax1" | "dmin1" => {
                        has_real && !has_int && !has_char
                    }
                    _ => true,
                };
                if has_bad || cat_count > 1 || !specific_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` arguments have invalid or mixed types"),
                    ));
                }
                let args_valid_num = !has_bad && cat_count == 1 && !has_char && specific_ok;
                let arg_base = if args_valid_num {
                    hargs
                        .iter()
                        .flatten()
                        .map(|e| e.ty.base)
                        .reduce(BaseType::promote_numeric)
                        .unwrap_or(BaseType::INT4)
                } else {
                    BaseType::INT4
                };
                let base = ispec.specific_ret.unwrap_or_else(|| {
                    if has_char && cat_count == 1 && !has_bad {
                        let mut max_const: Option<usize> = Some(0);
                        for e in hargs.iter().flatten() {
                            match e.ty.base {
                                BaseType::Character(CharLen::Const(n)) => {
                                    if let Some(m) = max_const.as_mut() {
                                        *m = (*m).max(n);
                                    }
                                }
                                _ => max_const = None,
                            }
                        }
                        BaseType::Character(max_const.map_or(CharLen::Dynamic, CharLen::Const))
                    } else {
                        arg_base
                    }
                });
                if !base.is_character() && args_valid_num {
                    let cmp_base = if base.is_real() && arg_base.is_real() {
                        BaseType::promote_numeric(arg_base, base)
                    } else {
                        arg_base
                    };
                    for e in hargs.iter_mut().flatten() {
                        *e = Self::coerce_expr_base(e.clone(), cmp_base);
                    }
                }
                FType {
                    base,
                    array: elem_array,
                }
            }
            Mod | Modulo | Sign | Dim | Atan2 | Hypot => {
                let args_ok = match (arg0_ty.as_ref(), arg1_ty.as_ref()) {
                    (Some(a), Some(b)) => match name {
                        "atan2" | "datan2" | "hypot" | "ieee_copy_sign" | "amod" | "dmod"
                        | "dsign" | "ddim" => a.base.is_real() && b.base.is_real(),
                        "isign" | "idim" => a.base.is_integer() && b.base.is_integer(),
                        _ => {
                            (a.base.is_integer() && b.base.is_integer())
                                || (a.base.is_real() && b.base.is_real())
                        }
                    },
                    _ => false,
                };
                if !args_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires two compatible INTEGER or REAL arguments"),
                    ));
                }
                let base = if name == "ieee_copy_sign" {
                    if args_ok {
                        arg0_ty.as_ref().map_or(BaseType::REAL4, |a| a.base)
                    } else {
                        BaseType::REAL4
                    }
                } else {
                    ispec.specific_ret.unwrap_or_else(|| {
                        if args_ok {
                            match (arg0_ty.as_ref(), arg1_ty.as_ref()) {
                                (Some(a), Some(b)) => BaseType::promote_numeric(a.base, b.base),
                                _ => BaseType::REAL4,
                            }
                        } else {
                            BaseType::REAL4
                        }
                    })
                };
                if args_ok {
                    if let Some(Some(e0)) = hargs.get_mut(0) {
                        *e0 = Self::coerce_expr_base(e0.clone(), base);
                    }
                    if let Some(Some(e1)) = hargs.get_mut(1) {
                        *e1 = Self::coerce_expr_base(e1.clone(), base);
                    }
                }
                FType {
                    base,
                    array: elem_array,
                }
            }
            Merge => {
                match (
                    hargs.first().and_then(|o| o.as_ref()),
                    hargs.get(1).and_then(|o| o.as_ref()),
                    hargs.get(2).and_then(|o| o.as_ref()),
                ) {
                    (Some(ts), Some(fs), Some(ms)) => {
                        if !base_types_compatible(ts.ty.base, fs.ty.base, &self.ctx.types)
                            || !char_const_lens_match(ts.ty.base, fs.ty.base)
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("MERGE TSOURCE and FSOURCE must have matching types"),
                            ));
                        }
                        if !ms.ty.base.is_logical() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ms.span,
                                String::from("MERGE MASK argument must be LOGICAL"),
                            ));
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("MERGE requires TSOURCE, FSOURCE, and MASK arguments"),
                    )),
                }
                let base = arg0_ty.as_ref().map_or(BaseType::REAL4, |t| t.base);
                FType {
                    base,
                    array: elem_array,
                }
            }
            Trim => {
                match hargs.first().and_then(|o| o.as_ref()) {
                    Some(s) if s.ty.is_scalar() && s.ty.base.is_character() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("TRIM argument must be a scalar CHARACTER"),
                    )),
                }
                FType::scalar(BaseType::Character(CharLen::Dynamic))
            }
            Repeat => {
                match hargs.first().and_then(|o| o.as_ref()) {
                    Some(s) if s.ty.is_scalar() && s.ty.base.is_character() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("REPEAT STRING argument must be a scalar CHARACTER"),
                    )),
                }
                match hargs.get(1).and_then(|o| o.as_ref()) {
                    Some(n) if n.ty.is_scalar() && n.ty.base.is_integer() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("REPEAT NCOPIES argument must be a scalar INTEGER"),
                    )),
                }
                FType::scalar(BaseType::Character(CharLen::Dynamic))
            }
            Adjustl | Adjustr => {
                let ok = arg0_ty.as_ref().is_some_and(|t| t.base.is_character());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a CHARACTER argument"),
                    ));
                }
                FType {
                    base: if ok {
                        arg0_ty
                            .as_ref()
                            .map_or(BaseType::Character(CharLen::Dynamic), |t| t.base)
                    } else {
                        BaseType::Character(CharLen::Dynamic)
                    },
                    array: elem_array,
                }
            }
            Shape => {
                if arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SHAPE requires a SOURCE argument"),
                    ));
                }
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                let dim0 = if arg0_ty.as_ref().is_some_and(FType::is_assumed_rank) {
                    StaticDim::Dynamic {
                        lower_const: Some(1),
                    }
                } else {
                    let r = arg0_ty.as_ref().map_or(1, FType::rank) as i64;
                    StaticDim::Const { lower: 1, upper: r }
                };
                FType {
                    base: BaseType::Integer(k),
                    array: Some(ArrayType {
                        kind: ArrayKind::Explicit,
                        dims: alloc::vec![dim0],
                    }),
                }
            }
            Rank => {
                if arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("RANK requires an argument"),
                    ));
                }
                FType::scalar(BaseType::Integer(def_ik))
            }
            StorageSize => {
                if arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("STORAGE_SIZE requires an A argument"),
                    ));
                }
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                FType::scalar(BaseType::Integer(k))
            }
            Size => {
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                let is_ar = arg0_ty.as_ref().is_some_and(FType::is_assumed_rank);
                let rank = match arg0_ty.as_ref() {
                    Some(a) if a.is_array() => a.rank(),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("SIZE ARRAY argument must be an array"),
                        ));
                        0
                    }
                };
                let is_as = hargs
                    .first()
                    .and_then(|o| o.as_ref())
                    .is_some_and(|e| e.ty.is_assumed_size());
                if let Some(Some(d)) = hargs.get(1) {
                    if is_ar {
                        if !d.ty.is_scalar() || !d.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                d.span,
                                String::from("SIZE DIM argument must be a scalar INTEGER"),
                            ));
                        }
                    } else {
                        self.validate_dim_arg(d, rank, "SIZE");
                    }
                    if is_as
                        && matches!(d.kind, HirExprKind::Const(ConstVal::Int(dv, _)) if dv == rank as i64)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            d.span,
                            String::from(
                                "SIZE DIM cannot be the last dimension of an assumed-size array",
                            ),
                        ));
                    }
                } else if is_as {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SIZE without DIM cannot be applied to an assumed-size array"),
                    ));
                }
                FType::scalar(BaseType::Integer(k))
            }
            Lbound | Ubound => {
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                let is_ar = arg0_ty.as_ref().is_some_and(FType::is_assumed_rank);
                let raw_arr_is_paren = !is_ar
                    && raw_args.iter().enumerate().any(|(i, a)| match a {
                        CallArg::Value {
                            keyword: Some(kw),
                            expr,
                        } if kw == "array" => matches!(expr.kind, ExprKind::Paren(_)),
                        CallArg::Value {
                            keyword: None,
                            expr,
                        } if i == 0 => matches!(expr.kind, ExprKind::Paren(_)),
                        _ => false,
                    });
                if raw_arr_is_paren
                    && let Some(Some(a_expr)) = hargs.first_mut()
                    && let Some(arr) = &a_expr.ty.array
                {
                    let sec_dims: Vec<StaticDim> = arr
                        .dims
                        .iter()
                        .map(|d| match d.const_extent() {
                            Some(ext) => StaticDim::Const {
                                lower: 1,
                                upper: ext,
                            },
                            None => StaticDim::Dynamic {
                                lower_const: Some(1),
                            },
                        })
                        .collect();
                    let sec_ty = FType {
                        base: a_expr.ty.base,
                        array: Some(ArrayType {
                            kind: ArrayKind::AssumedShape,
                            dims: sec_dims,
                        }),
                    };
                    let subs = alloc::vec![
                        HirSubscript::Triplet {
                            start: None,
                            end: None,
                            stride: None,
                        };
                        arr.dims.len()
                    ];
                    let sp = a_expr.span;
                    *a_expr = HirExpr::new(
                        sec_ty,
                        HirExprKind::ArraySection {
                            base: Box::new(a_expr.clone()),
                            subscripts: subs,
                        },
                        sp,
                    );
                }
                let rank = match arg0_ty.as_ref() {
                    Some(a) if a.is_array() => a.rank(),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("LBOUND/UBOUND ARRAY argument must be an array"),
                        ));
                        0
                    }
                };
                let is_as = ispec.kind == Ubound
                    && hargs
                        .first()
                        .and_then(|o| o.as_ref())
                        .is_some_and(|e| e.ty.is_assumed_size());
                if let Some(Some(d)) = hargs.get(1) {
                    if is_ar {
                        if !d.ty.is_scalar() || !d.ty.base.is_integer() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                d.span,
                                String::from("LBOUND/UBOUND DIM argument must be a scalar INTEGER"),
                            ));
                        }
                    } else {
                        self.validate_dim_arg(d, rank, "LBOUND/UBOUND");
                    }
                    if is_as
                        && matches!(d.kind, HirExprKind::Const(ConstVal::Int(dv, _)) if dv == rank as i64)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            d.span,
                            String::from(
                                "UBOUND DIM cannot be the last dimension of an assumed-size array",
                            ),
                        ));
                    }
                } else if is_as {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from(
                            "UBOUND without DIM cannot be applied to an assumed-size array",
                        ),
                    ));
                }
                let has_dim = hargs.get(1).and_then(|o| o.as_ref()).is_some();
                if has_dim {
                    FType::scalar(BaseType::Integer(k))
                } else {
                    let dim0 = if is_ar {
                        StaticDim::Dynamic {
                            lower_const: Some(1),
                        }
                    } else {
                        let r = arg0_ty.as_ref().map_or(1, FType::rank) as i64;
                        StaticDim::Const { lower: 1, upper: r }
                    };
                    FType {
                        base: BaseType::Integer(k),
                        array: Some(ArrayType {
                            kind: ArrayKind::Explicit,
                            dims: alloc::vec![dim0],
                        }),
                    }
                }
            }
            Sum | Product | Maxval | Minval => {
                let base = arg0_ty.as_ref().map_or(BaseType::REAL4, |t| t.base);
                self.validate_reduction_args(raw_args, &mut hargs, ispec.kind, span);
                let has_dim = hargs.get(1).and_then(|o| o.as_ref()).is_some();
                let rank = arg0_ty.as_ref().map_or(1, FType::rank);
                if has_dim && rank > 1 {
                    FType {
                        base,
                        array: Some(ArrayType {
                            kind: ArrayKind::AssumedShape,
                            dims: alloc::vec![
                                StaticDim::Dynamic { lower_const: Some(1) };
                                rank - 1
                            ],
                        }),
                    }
                } else {
                    FType::scalar(base)
                }
            }
            Maxloc | Minloc => {
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                self.validate_reduction_args(raw_args, &mut hargs, ispec.kind, span);
                let has_dim = hargs.get(1).and_then(|o| o.as_ref()).is_some();
                let rank = arg0_ty.as_ref().map_or(1, FType::rank).max(1);
                if has_dim {
                    if rank <= 1 {
                        FType::scalar(BaseType::Integer(k))
                    } else {
                        FType {
                            base: BaseType::Integer(k),
                            array: Some(ArrayType {
                                kind: ArrayKind::AssumedShape,
                                dims: alloc::vec![
                                    StaticDim::Dynamic { lower_const: Some(1) };
                                    rank - 1
                                ],
                            }),
                        }
                    }
                } else {
                    FType {
                        base: BaseType::Integer(k),
                        array: Some(ArrayType {
                            kind: ArrayKind::Explicit,
                            dims: alloc::vec![StaticDim::Const {
                                lower: 1,
                                upper: rank as i64
                            }],
                        }),
                    }
                }
            }
            All | Any | Count => {
                let base = if ispec.kind == Count {
                    BaseType::Integer(result_kind.map(normalize_int_kind).unwrap_or(def_ik))
                } else {
                    match arg0_ty.as_ref().map(|t| t.base) {
                        Some(BaseType::Logical(k)) => BaseType::Logical(k),
                        _ => BaseType::LOGICAL4,
                    }
                };
                self.validate_reduction_args(raw_args, &mut hargs, ispec.kind, span);
                let has_dim = hargs.get(1).and_then(|o| o.as_ref()).is_some();
                let rank = arg0_ty.as_ref().map_or(1, FType::rank);
                if has_dim && rank > 1 {
                    FType {
                        base,
                        array: Some(ArrayType {
                            kind: ArrayKind::AssumedShape,
                            dims: alloc::vec![
                                StaticDim::Dynamic { lower_const: Some(1) };
                                rank - 1
                            ],
                        }),
                    }
                } else {
                    FType::scalar(base)
                }
            }
            DotProduct => {
                let (Some(a), Some(b)) = (arg0_ty.as_ref(), arg1_ty.as_ref()) else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("DOT_PRODUCT requires two rank-1 array arguments"),
                    ));
                    return HirExpr::new(
                        FType::scalar(BaseType::REAL8),
                        HirExprKind::IntrinsicCall {
                            kind: DotProduct,
                            args: hargs,
                        },
                        span,
                    );
                };
                if a.rank() != 1 || b.rank() != 1 {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "DOT_PRODUCT arguments must have rank 1, got ({}, {})",
                            a.rank(),
                            b.rank()
                        ),
                    ));
                }
                let base = if let (BaseType::Logical(ka), BaseType::Logical(kb)) = (a.base, b.base)
                {
                    BaseType::Logical(ka.max(kb))
                } else if a.base.is_numeric() && b.base.is_numeric() {
                    BaseType::promote_numeric(a.base, b.base)
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("DOT_PRODUCT arguments must both be numeric or both LOGICAL"),
                    ));
                    BaseType::REAL8
                };
                FType::scalar(base)
            }
            Matmul => {
                let base = match (arg0_ty.as_ref(), arg1_ty.as_ref()) {
                    (Some(a), Some(b))
                        if let (BaseType::Logical(ka), BaseType::Logical(kb)) =
                            (a.base, b.base) =>
                    {
                        BaseType::Logical(ka.max(kb))
                    }
                    (Some(a), Some(b)) if a.base.is_numeric() && b.base.is_numeric() => {
                        BaseType::promote_numeric(a.base, b.base)
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("MATMUL arguments must both be numeric or both LOGICAL"),
                        ));
                        BaseType::REAL8
                    }
                };
                let ra = arg0_ty.as_ref().map_or(2, FType::rank);
                let rb = arg1_ty.as_ref().map_or(2, FType::rank);
                if arg0_ty.is_some()
                    && arg1_ty.is_some()
                    && !matches!((ra, rb), (2, 2) | (2, 1) | (1, 2))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("MATMUL arguments have invalid ranks ({ra}, {rb})"),
                    ));
                }
                let out_rank = if ra == 2 && rb == 2 { 2 } else { 1 };
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![
                            StaticDim::Dynamic { lower_const: Some(1) };
                            out_rank
                        ],
                    }),
                }
            }
            Transpose => {
                let base = arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                match arg0_ty.as_ref() {
                    Some(a) if a.rank() == 2 => {}
                    Some(a) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("TRANSPOSE argument must have rank 2, got rank {}", a.rank()),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("TRANSPOSE requires a rank-2 MATRIX argument"),
                    )),
                }
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![
                            StaticDim::Dynamic {
                                lower_const: Some(1)
                            },
                            StaticDim::Dynamic {
                                lower_const: Some(1)
                            },
                        ],
                    }),
                }
            }
            Pack => {
                let base = arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                let arg2_ty = hargs.get(2).and_then(|o| o.as_ref()).map(|e| &e.ty);
                if arg0_ty.is_none() || arg1_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("PACK requires ARRAY and MASK arguments"),
                    ));
                }
                if let Some(a) = arg0_ty.as_ref() {
                    if !a.is_array() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("PACK ARRAY argument must be an array"),
                        ));
                    }
                    if let Some(m) = arg1_ty.as_ref() {
                        if !m.base.is_logical() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                String::from("PACK MASK argument must be LOGICAL"),
                            ));
                        } else if m.is_array() && a.is_array() && m.rank() != a.rank() {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "PACK MASK rank ({}) does not match ARRAY rank ({})",
                                    m.rank(),
                                    a.rank()
                                ),
                            ));
                        }
                    }
                    if let Some(v) = arg2_ty
                        && !base_types_compatible(a.base, v.base, &self.ctx.types)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("PACK VECTOR type does not match ARRAY type"),
                        ));
                    }
                }
                if let Some(v) = arg2_ty
                    && v.rank() != 1
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "PACK VECTOR argument must have rank 1, got rank {}",
                            v.rank()
                        ),
                    ));
                }
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic {
                            lower_const: Some(1)
                        }],
                    }),
                }
            }
            Unpack => {
                let base = arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                let arg2_ty = hargs.get(2).and_then(|o| o.as_ref()).map(|e| &e.ty);
                if arg0_ty.is_none() || arg1_ty.is_none() || arg2_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("UNPACK requires VECTOR, MASK, and FIELD arguments"),
                    ));
                }
                if let Some(v) = arg0_ty.as_ref() {
                    if v.rank() != 1 {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "UNPACK VECTOR argument must have rank 1, got rank {}",
                                v.rank()
                            ),
                        ));
                    }
                    if let Some(f) = arg2_ty
                        && !base_types_compatible(v.base, f.base, &self.ctx.types)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("UNPACK FIELD type does not match VECTOR type"),
                        ));
                    }
                }
                if let Some(m) = arg1_ty.as_ref() {
                    if !m.is_array() || !m.base.is_logical() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("UNPACK MASK argument must be a LOGICAL array"),
                        ));
                    } else if let Some(f) = arg2_ty
                        && f.is_array()
                        && f.rank() != m.rank()
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "UNPACK FIELD rank ({}) does not match MASK rank ({})",
                                f.rank(),
                                m.rank()
                            ),
                        ));
                    }
                }
                let rank = arg1_ty.as_ref().map_or(1, FType::rank).max(1);
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic { lower_const: Some(1) }; rank],
                    }),
                }
            }
            Spread => {
                if arg0_ty.is_none() {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD requires SOURCE, DIM, and NCOPIES arguments"),
                    ));
                }
                let base = arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                let src_rank = arg0_ty.as_ref().map_or(0, FType::rank);
                if src_rank >= 15 {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD result rank exceeds maximum rank 15"),
                    ));
                }
                match hargs.get(1).and_then(|o| o.as_ref()) {
                    Some(d) => self.validate_dim_arg(d, src_rank + 1, "SPREAD"),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD DIM argument must be a scalar INTEGER"),
                    )),
                }
                match hargs.get(2).and_then(|o| o.as_ref()) {
                    Some(x) if x.ty.is_scalar() && x.ty.base.is_integer() => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("SPREAD NCOPIES argument must be a scalar INTEGER"),
                    )),
                }
                let rank = (src_rank + 1).min(15);
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![StaticDim::Dynamic { lower_const: Some(1) }; rank],
                    }),
                }
            }
            Reshape => {
                let base = arg0_ty.as_ref().map_or(BaseType::REAL8, |t| t.base);
                if arg0_ty.as_ref().is_none_or(|a| !a.is_array()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("RESHAPE SOURCE argument must be an array"),
                    ));
                }
                let raw_rank = match arg1_ty.as_ref() {
                    Some(sh) if sh.rank() == 1 && sh.base.is_integer() => {
                        let cl = sh.array.as_ref().and_then(ArrayType::const_len);
                        match cl {
                            None => {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    String::from("RESHAPE SHAPE argument must have constant size"),
                                ));
                                None
                            }
                            Some(n) if n == 0 || n > 15 => {
                                self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    format!("RESHAPE SHAPE rank {n} outside valid range 1..=15"),
                                ));
                                Some(n)
                            }
                            Some(n) => Some(n),
                        }
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("RESHAPE SHAPE argument must be a rank-1 INTEGER array"),
                        ));
                        None
                    }
                };
                if let Some(Some(pad)) = hargs.get(2)
                    && (!pad.ty.is_array()
                        || !base_types_compatible(base, pad.ty.base, &self.ctx.types))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        pad.span,
                        String::from("RESHAPE PAD must be an array matching SOURCE type"),
                    ));
                }
                if let Some(Some(ord)) = hargs.get(3) {
                    if ord.ty.rank() != 1 || !ord.ty.base.is_integer() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ord.span,
                            String::from("RESHAPE ORDER must be a rank-1 INTEGER array"),
                        ));
                    } else if let (Some(sn), Some(on)) = (
                        raw_rank,
                        ord.ty.array.as_ref().and_then(ArrayType::const_len),
                    ) && on != sn
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ord.span,
                            format!("RESHAPE ORDER size ({on}) does not match SHAPE size ({sn})"),
                        ));
                    }
                }
                let out_rank = raw_rank.unwrap_or(1).clamp(1, 15);
                FType {
                    base,
                    array: Some(ArrayType {
                        kind: ArrayKind::AssumedShape,
                        dims: alloc::vec![
                            StaticDim::Dynamic { lower_const: Some(1) };
                            out_rank
                        ],
                    }),
                }
            }
            Cshift | Eoshift => {
                let arr_rank = arg0_ty.as_ref().map_or(0, FType::rank);
                if arr_rank == 0 {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("CSHIFT/EOSHIFT ARRAY argument must be an array"),
                    ));
                }
                match hargs.get(1).and_then(|o| o.as_ref()) {
                    Some(sh) if sh.ty.base.is_integer() => {
                        if sh.ty.is_array() && (arr_rank < 2 || sh.ty.rank() != arr_rank - 1) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                sh.span,
                                format!(
                                    "CSHIFT/EOSHIFT SHIFT rank ({}) must be scalar or rank {}",
                                    sh.ty.rank(),
                                    arr_rank.saturating_sub(1)
                                ),
                            ));
                        }
                    }
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("CSHIFT/EOSHIFT SHIFT argument must have INTEGER type"),
                    )),
                }
                if ispec.kind == Eoshift {
                    if let Some(Some(bnd)) = hargs.get(2) {
                        if let Some(a) = arg0_ty.as_ref()
                            && (!base_types_compatible(a.base, bnd.ty.base, &self.ctx.types)
                                || !char_const_lens_match(a.base, bnd.ty.base))
                        {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                bnd.span,
                                String::from("EOSHIFT BOUNDARY type does not match ARRAY type"),
                            ));
                        }
                        if bnd.ty.is_array() && (arr_rank < 2 || bnd.ty.rank() != arr_rank - 1) {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                bnd.span,
                                format!(
                                    "EOSHIFT BOUNDARY rank ({}) must be scalar or rank {}",
                                    bnd.ty.rank(),
                                    arr_rank.saturating_sub(1)
                                ),
                            ));
                        }
                    } else if arg0_ty
                        .as_ref()
                        .is_some_and(|a| matches!(a.base, BaseType::Derived(_) | BaseType::CPtr))
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from(
                                "EOSHIFT requires BOUNDARY argument for derived-type or C_PTR arrays",
                            ),
                        ));
                    }
                    if let Some(Some(d)) = hargs.get(3) {
                        self.validate_dim_arg(d, arr_rank, "EOSHIFT");
                    }
                } else if let Some(Some(d)) = hargs.get(2) {
                    self.validate_dim_arg(d, arr_rank, "CSHIFT");
                }
                arg0_ty.unwrap_or_else(|| FType::scalar(BaseType::INT4))
            }
            Allocated => {
                let (is_paren, kw) = match raw_args.first() {
                    Some(CallArg::Value { keyword, expr }) => {
                        (expr_has_paren_in_designator(expr), keyword.as_deref())
                    }
                    _ => (false, None),
                };
                let arg0 = hargs.first().and_then(|o| o.as_ref());
                let ok = !is_paren && arg0.is_some_and(|e| self.hir_expr_alloc_ptr(e).0);
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from(
                            "ALLOCATED argument must be a non-parenthesized ALLOCATABLE variable",
                        ),
                    ));
                } else if let Some(e) = arg0 {
                    if kw == Some("scalar") && !e.ty.is_scalar() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("ALLOCATED(SCALAR=...) argument must be a scalar"),
                        ));
                    } else if kw == Some("array") && !e.ty.is_array() {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("ALLOCATED(ARRAY=...) argument must be an array"),
                        ));
                    }
                }
                FType::scalar(BaseType::LOGICAL4)
            }
            Present => {
                let is_paren = raw_args.first().is_some_and(|a| {
                    matches!(
                        a,
                        CallArg::Value { expr, .. } if expr_has_paren_in_designator(expr)
                    )
                });
                let ok = !is_paren
                    && hargs.first().and_then(|o| o.as_ref()).is_some_and(|e| {
                        matches!(e.kind, HirExprKind::Local(lid) if self.optional_param_lids.contains(&lid))
                    });
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from(
                            "PRESENT argument must be a non-parenthesized OPTIONAL dummy argument",
                        ),
                    ));
                }
                FType::scalar(BaseType::LOGICAL4)
            }
            CLoc => {
                let is_paren = raw_args.first().is_some_and(|a| {
                    matches!(
                        a,
                        CallArg::Value { expr, .. } if expr_has_paren_in_designator(expr)
                    )
                });
                match hargs.first().and_then(|o| o.as_ref()) {
                    Some(x)
                        if !is_paren
                            && x.ty.base != BaseType::Procedure
                            && hir_expr_is_lvalue_designator(x)
                            && !hir_expr_has_vector_subscript(x) => {}
                    Some(x) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        x.span,
                        String::from(
                            "C_LOC argument must be a non-parenthesized variable without vector subscripts",
                        ),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("C_LOC requires an X argument"),
                    )),
                }
                FType::scalar(BaseType::CPtr)
            }
            CAssociated => {
                match hargs.first().and_then(|o| o.as_ref()) {
                    Some(p) if p.ty.is_scalar() && p.ty.base == BaseType::CPtr => {}
                    Some(p) => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        p.span,
                        String::from("C_ASSOCIATED C_PTR_1 must be a scalar TYPE(C_PTR)"),
                    )),
                    None => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("C_ASSOCIATED requires a C_PTR_1 argument"),
                    )),
                }
                if let Some(Some(q)) = hargs.get(1)
                    && (!q.ty.is_scalar() || q.ty.base != BaseType::CPtr)
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        q.span,
                        String::from("C_ASSOCIATED C_PTR_2 must be a scalar TYPE(C_PTR)"),
                    ));
                }
                FType::scalar(BaseType::LOGICAL4)
            }
            Null => {
                let is_paren = raw_args.first().is_some_and(|a| {
                    matches!(
                        a,
                        CallArg::Value { expr, .. } if expr_has_paren_in_designator(expr)
                    )
                });
                if let Some(Some(m)) = hargs.first()
                    && (is_paren || !(self.hir_expr_alloc_ptr(m).0 || self.hir_expr_is_pointer(m)))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        m.span,
                        String::from(
                            "NULL MOLD argument must be a non-parenthesized POINTER or ALLOCATABLE",
                        ),
                    ));
                }
                arg0_ty.unwrap_or_else(|| FType::scalar(BaseType::CPtr))
            }
            Sqrt | Exp | Log | Sin | Cos => {
                let ok = arg0_ty.as_ref().is_some_and(|t| match ispec.specific_ret {
                    Some(BaseType::Complex(_)) => t.base.is_complex(),
                    Some(BaseType::Real(_)) => t.base.is_real(),
                    _ => t.base.is_real() || t.base.is_complex(),
                });
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a REAL or COMPLEX argument"),
                    ));
                }
                let base = ispec
                    .specific_ret
                    .or_else(|| ok.then(|| arg0_ty.as_ref().unwrap().base))
                    .unwrap_or(BaseType::REAL4);
                FType {
                    base,
                    array: elem_array,
                }
            }
            Log10 | Tan | Asin | Acos | Atan | Sinh | Cosh | Tanh | Aint | Anint | Erf | Erfc
            | Gamma | LogGamma | Fraction | Rrspacing | Spacing => {
                let ok = arg0_ty.as_ref().is_some_and(|t| t.base.is_real());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a REAL argument"),
                    ));
                }
                let base = if let Some(rk) = result_kind {
                    BaseType::Real(normalize_real_kind(rk))
                } else {
                    ispec
                        .specific_ret
                        .or_else(|| ok.then(|| arg0_ty.as_ref().unwrap().base))
                        .unwrap_or(BaseType::REAL4)
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Nearest => {
                let ok = arg0_ty.as_ref().is_some_and(|t| t.base.is_real())
                    && arg1_ty.as_ref().is_some_and(|t| t.base.is_real());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("NEAREST requires two REAL arguments"),
                    ));
                }
                let base = if ok {
                    arg0_ty.as_ref().unwrap().base
                } else {
                    BaseType::REAL4
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Scale | SetExponent => {
                let ok = arg0_ty.as_ref().is_some_and(|t| t.base.is_real())
                    && arg1_ty.as_ref().is_some_and(|t| t.base.is_integer());
                if !ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires REAL X and INTEGER I arguments"),
                    ));
                }
                let base = if ok {
                    arg0_ty.as_ref().unwrap().base
                } else {
                    BaseType::REAL4
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Exponent => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_real()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("EXPONENT requires a REAL argument"),
                    ));
                }
                FType {
                    base: BaseType::Integer(def_ik),
                    array: elem_array,
                }
            }
            IeeeIsNan | IeeeIsFinite => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_real()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a REAL argument"),
                    ));
                }
                FType {
                    base: BaseType::LOGICAL4,
                    array: elem_array,
                }
            }
            IsIostatEnd | IsIostatEor => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires an INTEGER argument"),
                    ));
                }
                FType {
                    base: BaseType::LOGICAL4,
                    array: elem_array,
                }
            }
            IeeeValue => {
                let base = match arg0_ty.as_ref().map(|t| t.base) {
                    Some(BaseType::Real(k)) => BaseType::Real(k),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("IEEE_VALUE requires a REAL first argument"),
                        ));
                        BaseType::Real(self.ctx.opts.default_real_kind)
                    }
                };
                if !arg1_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("IEEE_VALUE requires an IEEE_CLASS_TYPE second argument"),
                    ));
                }
                FType {
                    base,
                    array: elem_array,
                }
            }
            Iand | Ior | Ieor => {
                let base = match (
                    arg0_ty.as_ref().map(|t| t.base),
                    arg1_ty.as_ref().map(|t| t.base),
                ) {
                    (Some(BaseType::Integer(k0)), Some(BaseType::Integer(k1))) => {
                        BaseType::Integer(k0.max(k1))
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` requires two INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Not => {
                let base = match arg0_ty.as_ref().map(|t| t.base) {
                    Some(BaseType::Integer(k)) => BaseType::Integer(k),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("NOT requires an INTEGER argument"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Ishft | Shiftl | Shiftr | Shifta | Ibset | Ibclr => {
                let base = match (
                    arg0_ty.as_ref().map(|t| t.base),
                    arg1_ty.as_ref().map(|t| t.base),
                ) {
                    (Some(BaseType::Integer(k)), Some(BaseType::Integer(_))) => {
                        BaseType::Integer(k)
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            format!("`{name}` requires two INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Ishftc => {
                let ok2 = arg2_ty.as_ref().is_none_or(|t| t.base.is_integer());
                let base = match (
                    arg0_ty.as_ref().map(|t| t.base),
                    arg1_ty.as_ref().map(|t| t.base),
                ) {
                    (Some(BaseType::Integer(k)), Some(BaseType::Integer(_))) if ok2 => {
                        BaseType::Integer(k)
                    }
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("ISHFTC requires INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Ibits => {
                let base = match (
                    arg0_ty.as_ref().map(|t| t.base),
                    arg1_ty.as_ref().map(|t| t.base),
                    arg2_ty.as_ref().map(|t| t.base),
                ) {
                    (
                        Some(BaseType::Integer(k)),
                        Some(BaseType::Integer(_)),
                        Some(BaseType::Integer(_)),
                    ) => BaseType::Integer(k),
                    _ => {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("IBITS requires three INTEGER arguments"),
                        ));
                        BaseType::INT4
                    }
                };
                FType {
                    base,
                    array: elem_array,
                }
            }
            Btest => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_integer())
                    || !arg1_ty.as_ref().is_some_and(|t| t.base.is_integer())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("BTEST requires two INTEGER arguments"),
                    ));
                }
                FType {
                    base: BaseType::LOGICAL4,
                    array: elem_array,
                }
            }
            Leadz | Trailz | Popcnt => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_integer()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires an INTEGER argument"),
                    ));
                }
                FType {
                    base: BaseType::Integer(def_ik),
                    array: elem_array,
                }
            }
            Len | LenTrim => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_character()) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires a CHARACTER argument"),
                    ));
                }
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                FType {
                    base: BaseType::Integer(k),
                    array: if ispec.kind == Len { None } else { elem_array },
                }
            }
            Index | Scan | Verify => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_character())
                    || !arg1_ty.as_ref().is_some_and(|t| t.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires two CHARACTER arguments"),
                    ));
                }
                if let Some(bt) = arg2_ty.as_ref()
                    && !bt.base.is_logical()
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` BACK argument must be LOGICAL"),
                    ));
                }
                let k = result_kind.map(normalize_int_kind).unwrap_or(def_ik);
                FType {
                    base: BaseType::Integer(k),
                    array: elem_array,
                }
            }
            Lge | Lgt | Lle | Llt => {
                if !arg0_ty.as_ref().is_some_and(|t| t.base.is_character())
                    || !arg1_ty.as_ref().is_some_and(|t| t.base.is_character())
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("`{name}` requires two CHARACTER arguments"),
                    ));
                }
                FType {
                    base: BaseType::LOGICAL4,
                    array: elem_array,
                }
            }
            CommandArgumentCount => FType::scalar(BaseType::Integer(def_ik)),
            Etime => {
                match arg0_ty.as_ref() {
                    Some(t) if t.rank() == 1 && t.base == BaseType::REAL4 => {}
                    _ => self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("ETIME requires a rank-1 REAL(4) array argument"),
                    )),
                }
                FType::scalar(BaseType::REAL4)
            }
            Associated => unreachable!(),
        };

        HirExpr::new(
            ret_ty,
            HirExprKind::IntrinsicCall {
                kind: ispec.kind,
                args: hargs,
            },
            span,
        )
    }

    fn validate_dim_arg(&mut self, dim: &HirExpr, arr_rank: usize, label: &str) {
        if !dim.ty.is_scalar() || !dim.ty.base.is_integer() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                dim.span,
                format!("{label} DIM must be a scalar INTEGER"),
            ));
        } else if arr_rank > 0
            && let HirExprKind::Const(ConstVal::Int(d, _)) = dim.kind
            && (d < 1 || d > arr_rank as i64)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                dim.span,
                format!("{label} DIM ({d}) out of range 1..={arr_rank}"),
            ));
        }
    }

    fn validate_reduction_args(
        &mut self,
        raw_args: &[CallArg],
        hargs: &mut [Option<HirExpr>],
        kind: IntrinsicFnKind,
        span: Span,
    ) {
        use IntrinsicFnKind::*;
        let is_logical_only = matches!(kind, All | Any | Count);
        if !is_logical_only
            && raw_args
                .get(1)
                .is_some_and(|a| matches!(a, CallArg::Value { keyword: None, .. }))
            && hargs.get(2).is_none_or(Option::is_none)
            && hargs
                .get(1)
                .and_then(|o| o.as_ref())
                .is_some_and(|e| e.ty.base.is_logical())
        {
            let m = hargs[1].take();
            hargs[2] = m;
        }
        let label = match kind {
            Maxloc | Minloc => "MAXLOC/MINLOC",
            All | Any | Count => "ALL/ANY/COUNT",
            _ => "reduction intrinsic",
        };
        let arr_ty = hargs.first().and_then(|o| o.as_ref()).map(|e| e.ty.clone());
        let arr_rank = match arr_ty.as_ref() {
            Some(a) if a.is_array() => {
                let base_ok = match kind {
                    Sum | Product => a.base.is_numeric(),
                    Maxval | Minval | Maxloc | Minloc => {
                        (a.base.is_numeric() && !a.base.is_complex()) || a.base.is_character()
                    }
                    All | Any | Count => a.base.is_logical(),
                    _ => true,
                };
                if !base_ok {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("invalid ARRAY/MASK element type for {label}"),
                    ));
                }
                a.rank()
            }
            _ => {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("{label} ARRAY/MASK argument must be an array"),
                ));
                0
            }
        };
        if let Some(Some(d)) = hargs.get(1) {
            self.validate_dim_arg(d, arr_rank, label);
        }
        if !is_logical_only && let Some(Some(m)) = hargs.get(2) {
            if !m.ty.base.is_logical() {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    m.span,
                    format!("{label} MASK must be LOGICAL"),
                ));
            } else if arr_rank > 0 && m.ty.is_array() && m.ty.rank() != arr_rank {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    m.span,
                    format!(
                        "{label} MASK rank ({}) does not match ARRAY rank ({arr_rank})",
                        m.ty.rank()
                    ),
                ));
            }
        }
        if matches!(kind, Maxloc | Minloc)
            && let Some(Some(bk)) = hargs.get(4)
            && (!bk.ty.is_scalar() || !bk.ty.base.is_logical())
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                bk.span,
                String::from("MAXLOC/MINLOC BACK must be a scalar LOGICAL"),
            ));
        }
    }

    fn lower_io_out_var(&mut self, e: &Expr, want_logical: bool, label: &str) -> HirExpr {
        let he = self.lower_lvalue(e);
        let ty_ok = he.ty.is_scalar()
            && if want_logical {
                he.ty.base.is_logical()
            } else {
                he.ty.base.is_integer()
            };
        if !ty_ok {
            let expected = if want_logical { "LOGICAL" } else { "INTEGER" };
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("{label} must be a scalar {expected} variable"),
            ));
        }
        he
    }

    fn coerce_expr_base(expr: HirExpr, target_base: BaseType) -> HirExpr {
        if expr.ty.base == target_base {
            return expr;
        }
        // Fold scalar constants when coercion succeeds.
        if expr.ty.is_scalar()
            && let HirExprKind::Const(cv) = &expr.kind
            && let Ok(coerced) = try_coerce_scalar_const(cv.clone(), target_base, None)
        {
            return HirExpr::new(
                FType::scalar(target_base),
                HirExprKind::Const(coerced),
                expr.span,
            );
        }
        let sp = expr.span;
        let arr = expr.ty.array.clone();
        HirExpr::new(
            FType {
                base: target_base,
                array: arr,
            },
            HirExprKind::Cast {
                expr: Box::new(expr),
                target_base,
            },
            sp,
        )
    }

    // ---- I/O control & item lowering ----

    fn reject_assumed_size(&mut self, e: &HirExpr, ctx: &str) -> bool {
        if e.ty.is_assumed_size() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("assumed-size array cannot be used in {ctx}"),
            ));
            true
        } else {
            false
        }
    }

    fn lower_io_fmt(&mut self, expr: &Expr) -> HirIoFmt {
        if let ExprKind::IntLit { value, kind: None } = &expr.kind
            && *value >= 0
            && *value <= u32::MAX as i128
        {
            return HirIoFmt::Label(*value as u32);
        }
        let he = self.lower_expr(expr);
        self.reject_null_expr(&he, "I/O format");
        if !is_null_intrinsic(&he) && (!he.ty.base.is_character() || he.ty.rank() > 1) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                expr.span,
                String::from(
                    "I/O format specifier must be a statement label, '*', or CHARACTER expression",
                ),
            ));
        }
        self.reject_assumed_size(&he, "I/O format");
        HirIoFmt::Expr(he)
    }

    fn lower_io_item(&mut self, item: &IoItem, is_read: bool) -> HirIoItem {
        match item {
            IoItem::Expr(e) => {
                let he = if is_read {
                    self.lower_lvalue(e)
                } else {
                    let he = self.lower_expr(e);
                    self.reject_null_expr(&he, "I/O output list");
                    he
                };
                self.reject_assumed_size(&he, "I/O list");
                if type_contains_non_io_base(he.ty.base, &self.ctx.types) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        String::from(
                            "procedure or TYPE(C_PTR) entity cannot appear in an I/O list",
                        ),
                    ));
                }
                HirIoItem::Expr(he)
            }
            IoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                let lid = self.resolve_or_implicit_var(var, start.span);
                if self.active_do_lids.contains(&lid) {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        start.span,
                        format!(
                            "active DO control variable `{var}` cannot be an implied-DO control variable"
                        ),
                    ));
                } else if self.intent_in_lids.contains(&lid)
                    && !self.locals[lid.0 as usize].is_pointer
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        start.span,
                        format!(
                            "INTENT(IN) dummy `{var}` cannot be an implied-DO control variable"
                        ),
                    ));
                }
                let v_ty = self.locals[lid.0 as usize].ty.clone();
                let vb = if v_ty.is_scalar() && (v_ty.base.is_integer() || v_ty.base.is_real()) {
                    v_ty.base
                } else {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        start.span,
                        format!(
                            "implied-DO control variable `{var}` must be a scalar INTEGER or REAL"
                        ),
                    ));
                    BaseType::Integer(self.ctx.opts.default_int_kind)
                };
                let hs = self.lower_do_bound(start, vb);
                let he = self.lower_do_bound(end, vb);
                let hst = step
                    .as_ref()
                    .map(|e| self.lower_step_expr(e, vb, true, "implied-DO step"));
                let locked = self.active_do_lids.insert(lid);
                let sub = items
                    .iter()
                    .map(|it| self.lower_io_item(it, is_read))
                    .collect();
                if locked {
                    self.active_do_lids.remove(&lid);
                }
                HirIoItem::ImpliedDo {
                    items: sub,
                    var: lid,
                    start: hs,
                    end: he,
                    step: hst,
                }
            }
        }
    }

    fn lower_write_or_read(
        &mut self,
        controls: &[IoControl],
        items: &[IoItem],
        is_read: bool,
        span: Span,
    ) -> HirStmtKind {
        let mut unit = if is_read {
            HirIoUnit::Stdin
        } else {
            HirIoUnit::Stdout
        };
        let mut fmt = HirIoFmt::Unformatted;
        let mut iostat = None;
        let mut end_label = None;
        let mut err_label = None;
        let mut advance_no = false;
        let mut rec = None;

        let mut pos = 0usize;
        for ctrl in controls {
            let key = ctrl.keyword.as_deref();
            match key {
                Some("unit") | None if key == Some("unit") || pos == 0 => {
                    match &ctrl.value {
                        IoControlVal::Star => {
                            unit = if is_read {
                                HirIoUnit::Stdin
                            } else {
                                HirIoUnit::Stdout
                            };
                        }
                        IoControlVal::Expr(e) => {
                            let he = self.lower_expr(e);
                            self.reject_null_expr(&he, "I/O UNIT");
                            if he.ty.base.is_character() {
                                if hir_expr_has_vector_subscript(&he) {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        String::from(
                                            "internal file cannot be an array section with a vector subscript",
                                        ),
                                    ));
                                }
                                self.reject_assumed_size(&he, "internal file");
                                if !is_read
                                    && (expr_has_paren_in_designator(e)
                                        || !self.hir_expr_value_is_modifiable(&he))
                                {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        String::from(
                                            "internal file in WRITE must be a modifiable CHARACTER variable",
                                        ),
                                    ));
                                }
                                unit = HirIoUnit::InternalString(he);
                            } else if he.ty.is_scalar() && he.ty.base.is_integer() {
                                unit =
                                    HirIoUnit::UnitNum(Self::coerce_expr_base(he, BaseType::INT4));
                            } else {
                                if !is_null_intrinsic(&he) {
                                    self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        e.span,
                                        String::from(
                                            "I/O UNIT must be '*', a scalar INTEGER, or a CHARACTER internal file",
                                        ),
                                    ));
                                }
                                unit = HirIoUnit::UnitNum(HirExpr::new(
                                    FType::scalar(BaseType::INT4),
                                    HirExprKind::Const(ConstVal::Int(6, 4)),
                                    e.span,
                                ));
                            }
                        }
                    }
                    if key.is_none() {
                        pos += 1;
                    }
                }
                Some("nml") => {
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::Var(gname),
                        span: gspan,
                    }) = &ctrl.value
                    {
                        fmt = self.lower_namelist_fmt(gname, is_read, *gspan);
                    } else {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("NML specifier must be a NAMELIST group name"),
                        ));
                    }
                }
                Some("fmt") | None if key == Some("fmt") || pos == 1 => {
                    fmt = match &ctrl.value {
                        IoControlVal::Star => HirIoFmt::ListDirected,
                        IoControlVal::Expr(Expr {
                            kind: ExprKind::Var(gname),
                            span: gspan,
                        }) if key.is_none() && self.namelists.contains_key(gname) => {
                            self.lower_namelist_fmt(gname, is_read, *gspan)
                        }
                        IoControlVal::Expr(e) => self.lower_io_fmt(e),
                    };
                    if key.is_none() {
                        pos += 1;
                    }
                }
                Some("iostat") => {
                    if let IoControlVal::Expr(e) = &ctrl.value {
                        iostat = Some(self.lower_io_out_var(e, false, "IOSTAT"));
                    }
                }
                Some("end") => {
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::IntLit { value, .. },
                        ..
                    }) = &ctrl.value
                    {
                        end_label = Some(*value as u32);
                    }
                }
                Some("err") => {
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::IntLit { value, .. },
                        ..
                    }) = &ctrl.value
                    {
                        err_label = Some(*value as u32);
                    }
                }
                Some("advance") => {
                    if let IoControlVal::Expr(Expr {
                        kind: ExprKind::StringLit { value, .. },
                        ..
                    }) = &ctrl.value
                        && value.trim().eq_ignore_ascii_case("no")
                    {
                        advance_no = true;
                    }
                }
                Some("rec") => {
                    if let IoControlVal::Expr(e) = &ctrl.value {
                        rec = Some(self.lower_io_int_ctrl(e, BaseType::INT8, "REC"));
                    }
                }
                _ => {
                    if key.is_none() {
                        pos += 1;
                    }
                }
            }
        }

        let hitems = items
            .iter()
            .map(|it| self.lower_io_item(it, is_read))
            .collect();
        let _ = span;
        if is_read {
            HirStmtKind::Read {
                unit,
                fmt,
                iostat,
                end_label,
                err_label,
                rec,
                items: hitems,
            }
        } else {
            HirStmtKind::Write {
                unit,
                fmt,
                iostat,
                advance_no,
                rec,
                items: hitems,
            }
        }
    }

    fn lower_namelist_fmt(&mut self, gname: &str, is_read: bool, span: Span) -> HirIoFmt {
        let Some(vars) = self.namelists.get(gname).cloned() else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("undeclared NAMELIST group `{gname}`"),
            ));
            return HirIoFmt::ListDirected;
        };
        let mut entries = Vec::with_capacity(vars.len());
        for vname in vars {
            let ve = Expr::new(ExprKind::Var(vname.clone()), span);
            let target = self.lower_expr(&ve);
            if is_read && !self.hir_expr_value_is_modifiable(&target) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("NAMELIST READ target `{vname}` must be a modifiable variable"),
                ));
            }
            entries.push(HirNamelistEntry {
                name: vname,
                target,
            });
        }
        HirIoFmt::Namelist {
            group: String::from(gname),
            entries,
        }
    }

    fn lower_io_int_ctrl(&mut self, e: &Expr, target: BaseType, label: &str) -> HirExpr {
        let he = self.lower_expr(e);
        if is_null_intrinsic(&he) || !he.ty.is_scalar() || !he.ty.base.is_integer() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("{label} must be a scalar INTEGER expression"),
            ));
            return HirExpr::new(
                FType::scalar(target),
                HirExprKind::Const(ConstVal::Int(
                    0,
                    if target == BaseType::INT8 { 8 } else { 4 },
                )),
                e.span,
            );
        }
        Self::coerce_expr_base(he, target)
    }

    fn lower_io_char_ctrl(&mut self, e: &Expr, label: &str) -> HirExpr {
        let he = self.lower_expr(e);
        if is_null_intrinsic(&he) || !he.ty.is_scalar() || !he.ty.base.is_character() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                e.span,
                format!("{label} must be a scalar CHARACTER expression"),
            ));
        }
        he
    }

    fn lower_open(&mut self, controls: &[IoControl], span: Span) -> HirStmtKind {
        let mut unit = HirExpr::new(
            FType::scalar(BaseType::INT4),
            HirExprKind::Const(ConstVal::Int(10, 4)),
            span,
        );
        let mut file = None;
        let mut status = None;
        let mut form = None;
        let mut access = None;
        let mut action = None;
        let mut position = None;
        let mut recl = None;
        let mut iostat = None;
        let mut newunit = None;

        for (i, c) in controls.iter().enumerate() {
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "OPEN UNIT"),
                None if i == 0 => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "OPEN UNIT"),
                Some("file") => file = Some(self.lower_io_char_ctrl(e, "OPEN FILE")),
                Some("status") => status = Some(self.lower_io_char_ctrl(e, "OPEN STATUS")),
                Some("form") => form = Some(self.lower_io_char_ctrl(e, "OPEN FORM")),
                Some("access") => access = Some(self.lower_io_char_ctrl(e, "OPEN ACCESS")),
                Some("action") => action = Some(self.lower_io_char_ctrl(e, "OPEN ACTION")),
                Some("position") => position = Some(self.lower_io_char_ctrl(e, "OPEN POSITION")),
                Some("recl") => recl = Some(self.lower_io_int_ctrl(e, BaseType::INT8, "OPEN RECL")),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "OPEN IOSTAT")),
                Some("newunit") => newunit = Some(self.lower_io_out_var(e, false, "OPEN NEWUNIT")),
                _ => {}
            }
        }
        HirStmtKind::Open {
            unit,
            file,
            status,
            form,
            access,
            action,
            position,
            recl,
            iostat,
            newunit,
        }
    }

    fn lower_close(&mut self, controls: &[IoControl], span: Span) -> HirStmtKind {
        let mut unit = HirExpr::new(
            FType::scalar(BaseType::INT4),
            HirExprKind::Const(ConstVal::Int(10, 4)),
            span,
        );
        let mut status = None;
        let mut iostat = None;
        for (i, c) in controls.iter().enumerate() {
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "CLOSE UNIT"),
                None if i == 0 => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "CLOSE UNIT"),
                Some("status") => status = Some(self.lower_io_char_ctrl(e, "CLOSE STATUS")),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "CLOSE IOSTAT")),
                _ => {}
            }
        }
        HirStmtKind::Close {
            unit,
            status,
            iostat,
        }
    }

    fn lower_file_pos(&mut self, op: FilePosOp, controls: &[IoControl], span: Span) -> HirStmtKind {
        let mut unit = HirExpr::new(
            FType::scalar(BaseType::INT4),
            HirExprKind::Const(ConstVal::Int(10, 4)),
            span,
        );
        let mut iostat = None;
        for (i, c) in controls.iter().enumerate() {
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "file UNIT"),
                None if i == 0 => unit = self.lower_io_int_ctrl(e, BaseType::INT4, "file UNIT"),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "IOSTAT")),
                _ => {}
            }
        }
        HirStmtKind::FilePos { op, unit, iostat }
    }

    fn lower_inquire(&mut self, controls: &[IoControl], _span: Span) -> HirStmtKind {
        let mut unit = None;
        let mut file = None;
        let mut exist = None;
        let mut opened = None;
        let mut iostat = None;
        let mut size = None;
        for (i, c) in controls.iter().enumerate() {
            let IoControlVal::Expr(e) = &c.value else {
                continue;
            };
            match c.keyword.as_deref() {
                Some("unit") => {
                    unit = Some(self.lower_io_int_ctrl(e, BaseType::INT4, "INQUIRE UNIT"))
                }
                None if i == 0 => {
                    unit = Some(self.lower_io_int_ctrl(e, BaseType::INT4, "INQUIRE UNIT"))
                }
                Some("file") => file = Some(self.lower_io_char_ctrl(e, "INQUIRE FILE")),
                Some("exist") => exist = Some(self.lower_io_out_var(e, true, "INQUIRE EXIST")),
                Some("opened") => opened = Some(self.lower_io_out_var(e, true, "INQUIRE OPENED")),
                Some("iostat") => iostat = Some(self.lower_io_out_var(e, false, "INQUIRE IOSTAT")),
                Some("size") => size = Some(self.lower_io_out_var(e, false, "INQUIRE SIZE")),
                _ => {}
            }
        }
        HirStmtKind::Inquire {
            unit,
            file,
            exist,
            opened,
            iostat,
            size,
        }
    }
}

pub(crate) fn base_types_compatible(formal: BaseType, actual: BaseType, types: &TypeTable) -> bool {
    match (formal, actual) {
        (BaseType::Integer(a), BaseType::Integer(b)) => a == b,
        (BaseType::Real(a), BaseType::Real(b)) => a == b,
        (BaseType::Complex(a), BaseType::Complex(b)) => a == b,
        (BaseType::Logical(a), BaseType::Logical(b)) => a == b,
        (BaseType::Character(_), BaseType::Character(_)) => true,
        (BaseType::Derived(a), BaseType::Derived(b)) => types.derived_types_compatible(a, b),
        (BaseType::CPtr, BaseType::CPtr) => true,
        (BaseType::Procedure, BaseType::Procedure) => true,
        _ => false,
    }
}

pub(super) fn char_const_lens_match(a: BaseType, b: BaseType) -> bool {
    !matches!(
        (a, b),
        (BaseType::Character(CharLen::Const(x)), BaseType::Character(CharLen::Const(y))) if x != y
    )
}

fn char_deferred_match(a: BaseType, b: BaseType) -> bool {
    matches!(a, BaseType::Character(CharLen::Deferred))
        == matches!(b, BaseType::Character(CharLen::Deferred))
}

fn combine_array_shapes(a: Option<&ArrayType>, b: Option<&ArrayType>) -> Option<ArrayType> {
    match (a, b) {
        (None, None) => None,
        (Some(x), None) | (None, Some(x)) => Some(x.clone()),
        (Some(x), Some(y)) => {
            if x.const_len().is_some() {
                Some(x.clone())
            } else {
                Some(y.clone())
            }
        }
    }
}

fn infer_substring_len(base: &BaseType, start: Option<&HirExpr>, end: Option<&HirExpr>) -> CharLen {
    let lo = match start {
        None => Some(1i64),
        Some(HirExpr {
            kind: HirExprKind::Const(ConstVal::Int(n, _)),
            ..
        }) => Some(*n),
        _ => None,
    };
    let hi = match end {
        None => match base {
            BaseType::Character(CharLen::Const(n)) => Some(*n as i64),
            _ => None,
        },
        Some(HirExpr {
            kind: HirExprKind::Const(ConstVal::Int(n, _)),
            ..
        }) => Some(*n),
        _ => None,
    };
    substring_char_len(lo, hi)
}

fn is_null_intrinsic(e: &HirExpr) -> bool {
    matches!(
        e.kind,
        HirExprKind::IntrinsicCall {
            kind: IntrinsicFnKind::Null,
            ..
        }
    )
}

fn is_moldless_null_intrinsic(e: &HirExpr) -> bool {
    matches!(
        &e.kind,
        HirExprKind::IntrinsicCall {
            kind: IntrinsicFnKind::Null,
            args,
        } if args.first().and_then(|o| o.as_ref()).is_none()
    )
}

fn hir_expr_has_vector_subscript(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::ArraySection { base, subscripts } => {
            subscripts
                .iter()
                .any(|s| matches!(s, HirSubscript::Vector(_)))
                || hir_expr_has_vector_subscript(base)
        }
        HirExprKind::Field { base, .. }
        | HirExprKind::ArrayIndex { base, .. }
        | HirExprKind::Substring { base, .. } => hir_expr_has_vector_subscript(base),
        _ => false,
    }
}

fn alloc_static_local_global(
    globals: &mut Vec<HirGlobal>,
    next_anon_id: &mut u32,
    proc_link_name: &str,
    name: &str,
    ty: &FType,
    is_allocatable: bool,
    is_pointer: bool,
) -> GlobalId {
    let idx = *next_anon_id;
    *next_anon_id += 1;
    let link_name = format!("__{proc_link_name}_save_{name}_{idx}");
    let gid = GlobalId(globals.len() as u32);
    globals.push(HirGlobal {
        id: gid,
        name: String::from(name),
        link_name,
        is_exported: false,
        is_external_only: false,
        ty: ty.clone(),
        is_allocatable,
        is_pointer,
        init_bytes: None,
        common_alias: None,
    });
    gid
}

fn type_contains_non_io_base(base: BaseType, types: &TypeTable) -> bool {
    match base {
        BaseType::Procedure | BaseType::CPtr => return true,
        BaseType::Derived(start) => {
            let mut seen = BTreeSet::new();
            let mut stack = alloc::vec![start];
            while let Some(did) = stack.pop() {
                if !seen.insert(did) {
                    continue;
                }
                if let Some(dt) = types.try_get_derived(did) {
                    for f in &dt.fields {
                        match f.ty.base {
                            BaseType::Procedure | BaseType::CPtr => return true,
                            BaseType::Derived(sub) => stack.push(sub),
                            _ => {}
                        }
                    }
                }
            }
        }
        _ => {}
    }
    false
}

fn expr_has_paren_in_designator(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Paren(_) => true,
        ExprKind::Member { base, .. }
        | ExprKind::CallOrIndex { base, .. }
        | ExprKind::Substring { base, .. } => expr_has_paren_in_designator(base),
        _ => false,
    }
}

fn hir_expr_is_lvalue_designator(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Local(_) | HirExprKind::Global(_) => true,
        HirExprKind::Call {
            ret_is_pointer: true,
            ..
        } => true,
        HirExprKind::Field { base, .. }
        | HirExprKind::ArrayIndex { base, .. }
        | HirExprKind::ArraySection { base, .. }
        | HirExprKind::Substring { base, .. } => hir_expr_is_lvalue_designator(base),
        _ => false,
    }
}

struct LocalInitWriter<'a> {
    proc_link_name: &'a str,
    local_map: &'a BTreeMap<String, LocalId>,
    locals: &'a mut [HirLocal],
    equiv_groups: &'a mut Vec<HirEquivGroup>,
    globals: &'a mut Vec<HirGlobal>,
    commons: &'a mut Vec<HirCommonBlock>,
    next_anon_id: &'a mut u32,
    types: &'a TypeTable,
}

impl LocalInitWriter<'_> {
    fn create_static_local_global(
        &mut self,
        name: &str,
        ty: &FType,
        is_allocatable: bool,
        is_pointer: bool,
    ) -> GlobalId {
        alloc_static_local_global(
            self.globals,
            self.next_anon_id,
            self.proc_link_name,
            name,
            ty,
            is_allocatable,
            is_pointer,
        )
    }

    fn promote_equiv_members_to_common(
        &mut self,
        members: &[(LocalId, u64)],
        size: u64,
        align: u64,
    ) -> CommonId {
        let anon = *self.next_anon_id;
        *self.next_anon_id += 1;
        let link_name = format!("__eqv_{}_{anon}", self.proc_link_name);
        let cid = CommonId(self.commons.len() as u32);
        let alloc_init = size <= MAX_STATIC_OBJECT_BYTES;
        let mut init_buf = if alloc_init {
            alloc::vec![0u8; size.max(1) as usize]
        } else {
            Vec::new()
        };
        let mut any_init = false;
        for &(m_lid, m_off) in members {
            let prev_init = self.locals[m_lid.0 as usize].init_expr.take();
            if let LocalStorage::Global(gid) = self.locals[m_lid.0 as usize].storage {
                let g = &mut self.globals[gid.0 as usize];
                if alloc_init && let Some(ref gb) = g.init_bytes {
                    let start = m_off as usize;
                    let copy = gb.len().min(init_buf.len().saturating_sub(start));
                    init_buf[start..start + copy].copy_from_slice(&gb[..copy]);
                    any_init = true;
                }
                g.is_external_only = true;
            } else if alloc_init
                && let Some(HirExpr {
                    kind: HirExprKind::Const(cv),
                    ..
                }) = prev_init
            {
                let loc_ty = self.locals[m_lid.0 as usize].ty.clone();
                let sz = self.types.storage_size_of(&loc_ty, false).max(1) as usize;
                let start = m_off as usize;
                let end = start.saturating_add(sz).min(init_buf.len());
                if start < end {
                    write_const_to_bytes(&cv, &loc_ty, self.types, &mut init_buf[start..end]);
                    any_init = true;
                }
            }
            self.locals[m_lid.0 as usize].storage = LocalStorage::Common {
                block: cid,
                offset: m_off,
            };
        }
        self.commons.push(HirCommonBlock {
            id: cid,
            name: Some(link_name.clone()),
            link_name,
            size: size.max(1),
            align: align.max(1),
            init_bytes: (alloc_init && any_init).then_some(init_buf),
        });
        cid
    }

    fn write_init_to_local(
        &mut self,
        lid: LocalId,
        byte_off: usize,
        elem_base_override: Option<BaseType>,
        width_override: Option<usize>,
        val: &ConstVal,
        whole: bool,
    ) {
        let storage = self.locals[lid.0 as usize].storage.clone();
        let ty = self.locals[lid.0 as usize].ty.clone();
        let is_alloc = self.locals[lid.0 as usize].is_allocatable;
        let is_ptr = self.locals[lid.0 as usize].is_pointer;
        let name = self.locals[lid.0 as usize].name.clone();

        let mode = if whole {
            StaticWriteMode::Whole(&ty)
        } else {
            StaticWriteMode::Scalar {
                base: elem_base_override.unwrap_or(ty.base),
                width: width_override,
            }
        };

        match storage {
            LocalStorage::Common { block, offset } => {
                write_const_to_common_in(
                    self.commons,
                    self.types,
                    block,
                    (offset as usize).saturating_add(byte_off),
                    val,
                    mode,
                );
            }
            LocalStorage::Global(gid) => {
                write_const_to_global_in(
                    self.globals,
                    self.commons,
                    self.types,
                    gid,
                    byte_off,
                    val,
                    mode,
                );
            }
            LocalStorage::Stack => {
                if let Some(grp_idx) = self
                    .equiv_groups
                    .iter()
                    .position(|g| g.members.iter().any(|&(m, _)| m == lid))
                {
                    let grp = self.equiv_groups.remove(grp_idx);
                    self.promote_equiv_members_to_common(&grp.members, grp.size, grp.align);
                    self.write_init_to_local(
                        lid,
                        byte_off,
                        elem_base_override,
                        width_override,
                        val,
                        whole,
                    );
                } else if ty
                    .array
                    .as_ref()
                    .is_none_or(|a| a.const_len().is_some() || a.uses_descriptor())
                    && !matches!(
                        ty.base,
                        BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                    )
                {
                    let gid = self.create_static_local_global(&name, &ty, is_alloc, is_ptr);
                    self.locals[lid.0 as usize].storage = LocalStorage::Global(gid);
                    self.locals[lid.0 as usize].init_expr = None;
                    self.write_init_to_local(
                        lid,
                        byte_off,
                        elem_base_override,
                        width_override,
                        val,
                        whole,
                    );
                }
            }
            _ => {}
        }
    }
}

fn is_intrinsic_binary_op(op: &BinaryOp, lhs: BaseType, rhs: BaseType) -> bool {
    match op {
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Power => {
            lhs.is_numeric() && rhs.is_numeric()
        }
        BinaryOp::Concat => lhs.is_character() && rhs.is_character(),
        BinaryOp::Eq | BinaryOp::Ne => {
            (lhs.is_numeric() && rhs.is_numeric()) || (lhs.is_character() && rhs.is_character())
        }
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            (lhs.is_numeric() && !lhs.is_complex() && rhs.is_numeric() && !rhs.is_complex())
                || (lhs.is_character() && rhs.is_character())
        }
        BinaryOp::And | BinaryOp::Or | BinaryOp::Eqv | BinaryOp::Neqv => {
            lhs.is_logical() && rhs.is_logical()
        }
        BinaryOp::Defined(_) => false,
    }
}

fn walk_stmts<'a>(stmts: &'a [Stmt], enter_blocks: bool, f: &mut impl FnMut(&'a Stmt)) {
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

fn collect_block_local_names(decls: &[DeclStmt], body: &[Stmt], shadowed: &mut BTreeSet<String>) {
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

fn collect_assigned_names(stmts: &[Stmt], out: &mut BTreeSet<String>) {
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

fn collect_io_item_vars(item: &IoItem, out: &mut BTreeSet<String>) {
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

fn root_var_name(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Var(n) => Some(n.clone()),
        ExprKind::CallOrIndex { base, .. }
        | ExprKind::Member { base, .. }
        | ExprKind::Substring { base, .. } => root_var_name(base),
        _ => None,
    }
}

fn collect_body_formats(stmts: &[Stmt], out: &mut BTreeMap<u32, String>) {
    walk_stmts(stmts, true, &mut |s| {
        if let StmtKind::Format { spec } = &s.kind
            && let Some(lbl) = s.label
        {
            out.insert(lbl, spec.clone());
        }
    });
}

pub(super) fn root_var_name_pub(e: &Expr) -> Option<String> {
    root_var_name(e)
}

pub(super) fn collect_data_target_names_pub(targets: &[DataTarget], out: &mut BTreeSet<String>) {
    collect_data_target_names(targets, out);
}

fn collect_data_target_names(targets: &[DataTarget], out: &mut BTreeSet<String>) {
    for t in targets {
        match t {
            DataTarget::Expr(e) => {
                if let Some(n) = root_var_name(e) {
                    out.insert(n);
                }
            }
            DataTarget::ImpliedDo { items, .. } => collect_data_target_names(items, out),
        }
    }
}

fn collect_data_target_name_spans(target: &DataTarget, out: &mut Vec<(String, Span)>) {
    match target {
        DataTarget::Expr(e) => {
            if let Some(n) = root_var_name(e) {
                out.push((n, e.span));
            }
        }
        DataTarget::ImpliedDo { items, .. } => {
            for it in items {
                collect_data_target_name_spans(it, out);
            }
        }
    }
}

fn collect_body_data<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a DataGroup>) {
    walk_stmts(stmts, false, &mut |s| {
        if let StmtKind::Data(grps) = &s.kind {
            out.extend(grps.iter());
        }
    });
}

fn elemental_ret_type(sig: &ModuleProcSig, args: &[HirCallArg]) -> FType {
    if sig.is_elemental {
        let mut arr: Option<ArrayType> = None;
        for a in args {
            if let HirCallArg::Expr { expr, .. } = a
                && !is_null_intrinsic(expr)
                && let Some(ref ea) = expr.ty.array
            {
                arr = combine_array_shapes(arr.as_ref(), Some(ea));
            }
        }
        FType {
            base: sig.ret_type.base,
            array: arr,
        }
    } else {
        sig.ret_type.clone()
    }
}

fn consume_hir_budget(expr: &HirExpr, budget: &mut usize) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    match &expr.kind {
        HirExprKind::Const(_) | HirExprKind::Local(_) | HirExprKind::Global(_) => true,
        HirExprKind::ProcRef(callee) => match callee {
            HirCallee::ProcPtr(e) => consume_hir_budget(e, budget),
            _ => true,
        },
        HirExprKind::ArrayIndex { base, indices } => {
            consume_hir_budget(base, budget)
                && indices.iter().all(|i| consume_hir_budget(i, budget))
        }
        HirExprKind::ArraySection { base, subscripts } => {
            consume_hir_budget(base, budget)
                && subscripts.iter().all(|s| match s {
                    HirSubscript::Scalar(e) | HirSubscript::Vector(e) => {
                        consume_hir_budget(e, budget)
                    }
                    HirSubscript::Triplet { start, end, stride } => {
                        start
                            .as_deref()
                            .is_none_or(|e| consume_hir_budget(e, budget))
                            && end.as_deref().is_none_or(|e| consume_hir_budget(e, budget))
                            && stride
                                .as_deref()
                                .is_none_or(|e| consume_hir_budget(e, budget))
                    }
                })
        }
        HirExprKind::Substring { base, start, end } => {
            consume_hir_budget(base, budget)
                && start
                    .as_deref()
                    .is_none_or(|e| consume_hir_budget(e, budget))
                && end.as_deref().is_none_or(|e| consume_hir_budget(e, budget))
        }
        HirExprKind::Field { base, .. }
        | HirExprKind::Cast { expr: base, .. }
        | HirExprKind::Unary { expr: base, .. } => consume_hir_budget(base, budget),
        HirExprKind::Binary { lhs, rhs, .. } | HirExprKind::ComplexCtor { re: lhs, im: rhs } => {
            consume_hir_budget(lhs, budget) && consume_hir_budget(rhs, budget)
        }
        HirExprKind::StructCtor { fields, .. } => {
            fields.iter().all(|f| consume_hir_budget(f, budget))
        }
        HirExprKind::ArrayCtor { items, char_len } => {
            char_len
                .as_deref()
                .is_none_or(|e| consume_hir_budget(e, budget))
                && consume_hir_ac_items_budget(items, budget)
        }
        HirExprKind::Call { callee, args, .. } => {
            let c_ok = match callee {
                HirCallee::ProcPtr(e) => consume_hir_budget(e, budget),
                _ => true,
            };
            c_ok && args.iter().all(|a| match a {
                HirCallArg::Expr { expr: e, .. } => consume_hir_budget(e, budget),
                HirCallArg::Absent { .. } => true,
            })
        }
        HirExprKind::IntrinsicCall { args, .. } => args
            .iter()
            .all(|a| a.as_ref().is_none_or(|e| consume_hir_budget(e, budget))),
    }
}

fn consume_hir_ac_items_budget(items: &[HirArrayCtorItem], budget: &mut usize) -> bool {
    for it in items {
        match it {
            HirArrayCtorItem::Expr(e) => {
                if !consume_hir_budget(e, budget) {
                    return false;
                }
            }
            HirArrayCtorItem::ImpliedDo {
                items: inner,
                start,
                end,
                step,
                ..
            } => {
                if !consume_hir_budget(start, budget)
                    || !consume_hir_budget(end, budget)
                    || step
                        .as_ref()
                        .is_some_and(|e| !consume_hir_budget(e, budget))
                    || !consume_hir_ac_items_budget(inner, budget)
                {
                    return false;
                }
            }
        }
    }
    true
}

fn remap_hir_expr_locals(expr: &mut HirExpr, remap: &BTreeMap<LocalId, LocalId>) {
    match &mut expr.kind {
        HirExprKind::Const(_) | HirExprKind::Global(_) => {}
        HirExprKind::Local(lid) => {
            if let Some(&nlid) = remap.get(lid) {
                *lid = nlid;
            }
        }
        HirExprKind::ProcRef(callee) => {
            if let HirCallee::ProcPtr(e) = callee {
                remap_hir_expr_locals(e, remap);
            }
        }
        HirExprKind::ArrayIndex { base, indices } => {
            remap_hir_expr_locals(base, remap);
            for i in indices {
                remap_hir_expr_locals(i, remap);
            }
        }
        HirExprKind::ArraySection { base, subscripts } => {
            remap_hir_expr_locals(base, remap);
            for s in subscripts {
                match s {
                    HirSubscript::Scalar(e) | HirSubscript::Vector(e) => {
                        remap_hir_expr_locals(e, remap);
                    }
                    HirSubscript::Triplet { start, end, stride } => {
                        if let Some(e) = start {
                            remap_hir_expr_locals(e, remap);
                        }
                        if let Some(e) = end {
                            remap_hir_expr_locals(e, remap);
                        }
                        if let Some(e) = stride {
                            remap_hir_expr_locals(e, remap);
                        }
                    }
                }
            }
        }
        HirExprKind::Substring { base, start, end } => {
            remap_hir_expr_locals(base, remap);
            if let Some(e) = start {
                remap_hir_expr_locals(e, remap);
            }
            if let Some(e) = end {
                remap_hir_expr_locals(e, remap);
            }
        }
        HirExprKind::Field { base, .. }
        | HirExprKind::Cast { expr: base, .. }
        | HirExprKind::Unary { expr: base, .. } => remap_hir_expr_locals(base, remap),
        HirExprKind::Binary { lhs, rhs, .. } | HirExprKind::ComplexCtor { re: lhs, im: rhs } => {
            remap_hir_expr_locals(lhs, remap);
            remap_hir_expr_locals(rhs, remap);
        }
        HirExprKind::StructCtor { fields, .. } => {
            for f in fields {
                remap_hir_expr_locals(f, remap);
            }
        }
        HirExprKind::ArrayCtor { items, char_len } => {
            if let Some(e) = char_len {
                remap_hir_expr_locals(e, remap);
            }
            remap_hir_ac_items_locals(items, remap);
        }
        HirExprKind::Call { callee, args, .. } => {
            if let HirCallee::ProcPtr(e) = callee {
                remap_hir_expr_locals(e, remap);
            }
            for a in args {
                if let HirCallArg::Expr { expr: e, .. } = a {
                    remap_hir_expr_locals(e, remap);
                }
            }
        }
        HirExprKind::IntrinsicCall { args, .. } => {
            for a in args.iter_mut().flatten() {
                remap_hir_expr_locals(a, remap);
            }
        }
    }
}

fn remap_hir_ac_items_locals(items: &mut [HirArrayCtorItem], remap: &BTreeMap<LocalId, LocalId>) {
    for it in items {
        match it {
            HirArrayCtorItem::Expr(e) => remap_hir_expr_locals(e, remap),
            HirArrayCtorItem::ImpliedDo {
                items: inner,
                start,
                end,
                step,
                ..
            } => {
                remap_hir_expr_locals(start, remap);
                remap_hir_expr_locals(end, remap);
                if let Some(e) = step {
                    remap_hir_expr_locals(e, remap);
                }
                remap_hir_ac_items_locals(inner, remap);
            }
        }
    }
}

fn make_char_spaces(n: usize, span: Span) -> HirExpr {
    let ty = FType::scalar(BaseType::Character(CharLen::Const(n)));
    if n <= 256 {
        HirExpr::new(
            ty,
            HirExprKind::Const(ConstVal::Char(alloc::vec![b' '; n])),
            span,
        )
    } else {
        HirExpr::new(
            ty,
            HirExprKind::IntrinsicCall {
                kind: IntrinsicFnKind::Repeat,
                args: alloc::vec![
                    Some(HirExpr::new(
                        FType::scalar(BaseType::Character(CharLen::Const(1))),
                        HirExprKind::Const(ConstVal::Char(alloc::vec![b' '])),
                        span,
                    )),
                    Some(HirExpr::new(
                        FType::scalar(BaseType::INT4),
                        HirExprKind::Const(ConstVal::Int(n as i64, 4)),
                        span,
                    )),
                ],
            },
            span,
        )
    }
}

fn resize_char_expr(expr: HirExpr, target_len: usize, span: Span) -> HirExpr {
    let target_base = BaseType::Character(CharLen::Const(target_len));
    if expr.ty.base == target_base {
        return expr;
    }
    if let HirExprKind::Const(ConstVal::Char(ref bytes)) = expr.kind
        && (bytes.len() >= target_len || target_len <= 256)
    {
        let HirExprKind::Const(ConstVal::Char(mut bytes)) = expr.kind else {
            unreachable!()
        };
        if bytes.len() > target_len {
            bytes.truncate(target_len);
        } else if bytes.len() < target_len {
            bytes.resize(target_len, b' ');
        }
        return HirExpr::new(
            FType::scalar(target_base),
            HirExprKind::Const(ConstVal::Char(bytes)),
            span,
        );
    }
    if target_len == 0 {
        return HirExpr::new(
            FType::scalar(target_base),
            HirExprKind::Substring {
                base: Box::new(expr),
                start: Some(Box::new(HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(1, 4)),
                    span,
                ))),
                end: Some(Box::new(HirExpr::new(
                    FType::scalar(BaseType::INT4),
                    HirExprKind::Const(ConstVal::Int(0, 4)),
                    span,
                ))),
            },
            span,
        );
    }
    let padded = match expr.ty.base {
        BaseType::Character(CharLen::Const(cur)) if cur >= target_len => expr,
        BaseType::Character(CharLen::Const(cur)) => {
            let pad = make_char_spaces(target_len - cur, span);
            return HirExpr::new(
                FType::scalar(target_base),
                HirExprKind::Binary {
                    op: BinaryOp::Concat,
                    lhs: Box::new(expr),
                    rhs: Box::new(pad),
                },
                span,
            );
        }
        _ => {
            let pad = make_char_spaces(target_len, span);
            HirExpr::new(
                FType::scalar(BaseType::Character(CharLen::Dynamic)),
                HirExprKind::Binary {
                    op: BinaryOp::Concat,
                    lhs: Box::new(expr),
                    rhs: Box::new(pad),
                },
                span,
            )
        }
    };
    HirExpr::new(
        FType::scalar(target_base),
        HirExprKind::Substring {
            base: Box::new(padded),
            start: Some(Box::new(HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(1, 4)),
                span,
            ))),
            end: Some(Box::new(HirExpr::new(
                FType::scalar(BaseType::INT4),
                HirExprKind::Const(ConstVal::Int(target_len as i64, 4)),
                span,
            ))),
        },
        span,
    )
}

fn infer_hir_ac_char_len(items: &[HirArrayCtorItem]) -> Option<CharLen> {
    let mut acc: Option<CharLen> = None;
    for it in items {
        let cur = match it {
            HirArrayCtorItem::Expr(e) => match e.ty.base {
                BaseType::Character(cl) => Some(cl),
                _ => None,
            },
            HirArrayCtorItem::ImpliedDo { items: inner, .. } => infer_hir_ac_char_len(inner),
        };
        if let Some(cl) = cur {
            acc = Some(match (acc, cl) {
                (None, c) => c,
                (Some(CharLen::Const(a)), CharLen::Const(b)) => CharLen::Const(a.max(b)),
                _ => CharLen::Dynamic,
            });
        }
    }
    acc
}

fn substitute_hir_expr(
    expr: &HirExpr,
    subst: &[HirExpr],
    locals: &mut Vec<HirLocal>,
    next_anon_id: &mut u32,
    budget: &mut usize,
) -> Option<HirExpr> {
    let mut used = false;
    substitute_hir_expr_inner(
        expr,
        subst,
        &BTreeMap::new(),
        locals,
        next_anon_id,
        budget,
        &mut used,
    )
}

fn substitute_hir_expr_inner(
    expr: &HirExpr,
    subst: &[HirExpr],
    local_remap: &BTreeMap<LocalId, LocalId>,
    locals: &mut Vec<HirLocal>,
    next_anon_id: &mut u32,
    budget: &mut usize,
    used_param: &mut bool,
) -> Option<HirExpr> {
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    let sp = expr.span;
    let mut ty = expr.ty.clone();
    let kind = match &expr.kind {
        HirExprKind::Const(_) | HirExprKind::Global(_) => expr.kind.clone(),
        HirExprKind::Local(lid) => {
            if lid.0 >= STMT_FN_PARAM_BASE {
                let rep = subst.get((lid.0 - STMT_FN_PARAM_BASE) as usize)?;
                if !consume_hir_budget(rep, budget) {
                    return None;
                }
                *used_param = true;
                return Some(rep.clone());
            }
            if let Some(&nlid) = local_remap.get(lid) {
                HirExprKind::Local(nlid)
            } else {
                HirExprKind::Local(*lid)
            }
        }
        HirExprKind::ProcRef(callee) => {
            let nc = match callee {
                HirCallee::ProcPtr(e) => HirCallee::ProcPtr(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                other => other.clone(),
            };
            HirExprKind::ProcRef(nc)
        }
        HirExprKind::ArrayIndex { base, indices } => {
            let nb = Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let mut ni = Vec::with_capacity(indices.len());
            for i in indices {
                ni.push(substitute_hir_expr_inner(
                    i,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?);
            }
            HirExprKind::ArrayIndex {
                base: nb,
                indices: ni,
            }
        }
        HirExprKind::ArraySection { base, subscripts } => {
            let nb = Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let mut ns = Vec::with_capacity(subscripts.len());
            for s in subscripts {
                let nsub = match s {
                    HirSubscript::Scalar(e) => HirSubscript::Scalar(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    HirSubscript::Vector(e) => HirSubscript::Vector(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    HirSubscript::Triplet { start, end, stride } => HirSubscript::Triplet {
                        start: match start {
                            Some(e) => Some(Box::new(substitute_hir_expr_inner(
                                e,
                                subst,
                                local_remap,
                                locals,
                                next_anon_id,
                                budget,
                                used_param,
                            )?)),
                            None => None,
                        },
                        end: match end {
                            Some(e) => Some(Box::new(substitute_hir_expr_inner(
                                e,
                                subst,
                                local_remap,
                                locals,
                                next_anon_id,
                                budget,
                                used_param,
                            )?)),
                            None => None,
                        },
                        stride: match stride {
                            Some(e) => Some(Box::new(substitute_hir_expr_inner(
                                e,
                                subst,
                                local_remap,
                                locals,
                                next_anon_id,
                                budget,
                                used_param,
                            )?)),
                            None => None,
                        },
                    },
                };
                ns.push(nsub);
            }
            HirExprKind::ArraySection {
                base: nb,
                subscripts: ns,
            }
        }
        HirExprKind::Substring { base, start, end } => {
            let nb = Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let ns = match start {
                Some(e) => Some(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                None => None,
            };
            let ne = match end {
                Some(e) => Some(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                None => None,
            };
            if nb.ty.base.is_character() {
                ty.base = BaseType::Character(infer_substring_len(
                    &nb.ty.base,
                    ns.as_deref(),
                    ne.as_deref(),
                ));
            }
            HirExprKind::Substring {
                base: nb,
                start: ns,
                end: ne,
            }
        }
        HirExprKind::Field {
            base,
            derived_id,
            field_idx,
        } => HirExprKind::Field {
            base: Box::new(substitute_hir_expr_inner(
                base,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            derived_id: *derived_id,
            field_idx: *field_idx,
        },
        HirExprKind::Cast {
            expr: inner,
            target_base,
        } => HirExprKind::Cast {
            expr: Box::new(substitute_hir_expr_inner(
                inner,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            target_base: *target_base,
        },
        HirExprKind::Unary { op, expr: inner } => HirExprKind::Unary {
            op: op.clone(),
            expr: Box::new(substitute_hir_expr_inner(
                inner,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
        },
        HirExprKind::Binary { op, lhs, rhs } => {
            let nl = Box::new(substitute_hir_expr_inner(
                lhs,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            let nr = Box::new(substitute_hir_expr_inner(
                rhs,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?);
            if *op == BinaryOp::Concat && nl.ty.base.is_character() && nr.ty.base.is_character() {
                let cl = match (nl.ty.base, nr.ty.base) {
                    (
                        BaseType::Character(CharLen::Const(a)),
                        BaseType::Character(CharLen::Const(b)),
                    ) => a
                        .checked_add(b)
                        .filter(|&n| n <= super::MAX_CONST_CHAR_LEN)
                        .map_or(CharLen::Dynamic, CharLen::Const),
                    _ => CharLen::Dynamic,
                };
                ty.base = BaseType::Character(cl);
            }
            HirExprKind::Binary {
                op: op.clone(),
                lhs: nl,
                rhs: nr,
            }
        }
        HirExprKind::ComplexCtor { re, im } => HirExprKind::ComplexCtor {
            re: Box::new(substitute_hir_expr_inner(
                re,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            im: Box::new(substitute_hir_expr_inner(
                im,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
        },
        HirExprKind::StructCtor { derived_id, fields } => {
            let mut nf = Vec::with_capacity(fields.len());
            for f in fields {
                nf.push(substitute_hir_expr_inner(
                    f,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?);
            }
            HirExprKind::StructCtor {
                derived_id: *derived_id,
                fields: nf,
            }
        }
        HirExprKind::ArrayCtor { items, char_len } => {
            let nitems = substitute_hir_ac_items(
                items,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?;
            let ncl = match char_len {
                Some(e) => Some(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                None => None,
            };
            if matches!(
                ty.base,
                BaseType::Character(CharLen::Assumed | CharLen::Dynamic)
            ) && ncl.is_none()
                && let Some(cl) = infer_hir_ac_char_len(&nitems)
            {
                ty.base = BaseType::Character(cl);
            }
            HirExprKind::ArrayCtor {
                items: nitems,
                char_len: ncl,
            }
        }
        HirExprKind::Call {
            callee,
            args,
            is_elemental,
            ret_is_pointer,
            ret_is_allocatable,
        } => {
            let nc = match callee {
                HirCallee::ProcPtr(e) => HirCallee::ProcPtr(Box::new(substitute_hir_expr_inner(
                    e,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?)),
                other => other.clone(),
            };
            let mut na = Vec::with_capacity(args.len());
            for a in args {
                let narg = match a {
                    HirCallArg::Expr {
                        expr: e,
                        pass_by_value,
                        is_value,
                        may_write,
                        force_copy,
                        pass_as_descriptor,
                        is_proc_arg,
                        pass_char_len,
                        formal_is_opt_non_ap,
                        formal_is_pointer,
                        formal_is_assumed_rank,
                        formal_rank,
                    } => {
                        let mut arg_used = false;
                        let ne = substitute_hir_expr_inner(
                            e,
                            subst,
                            local_remap,
                            locals,
                            next_anon_id,
                            budget,
                            &mut arg_used,
                        )?;
                        *used_param |= arg_used;
                        HirCallArg::Expr {
                            expr: ne,
                            pass_by_value: *pass_by_value,
                            is_value: *is_value,
                            may_write: if arg_used { false } else { *may_write },
                            force_copy: if arg_used { true } else { *force_copy },
                            pass_as_descriptor: *pass_as_descriptor,
                            is_proc_arg: *is_proc_arg,
                            pass_char_len: *pass_char_len,
                            formal_is_opt_non_ap: *formal_is_opt_non_ap,
                            formal_is_pointer: *formal_is_pointer,
                            formal_is_assumed_rank: *formal_is_assumed_rank,
                            formal_rank: *formal_rank,
                        }
                    }
                    HirCallArg::Absent { .. } => a.clone(),
                };
                na.push(narg);
            }
            HirExprKind::Call {
                callee: nc,
                args: na,
                is_elemental: *is_elemental,
                ret_is_pointer: *ret_is_pointer,
                ret_is_allocatable: *ret_is_allocatable,
            }
        }
        HirExprKind::IntrinsicCall { kind, args } => {
            let mut na = Vec::with_capacity(args.len());
            for a in args {
                na.push(match a {
                    Some(e) => Some(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    None => None,
                });
            }
            if ty.base.is_character() {
                match kind {
                    IntrinsicFnKind::Adjustl
                    | IntrinsicFnKind::Adjustr
                    | IntrinsicFnKind::Cshift
                    | IntrinsicFnKind::Eoshift
                    | IntrinsicFnKind::Pack
                    | IntrinsicFnKind::Unpack
                    | IntrinsicFnKind::Reshape
                    | IntrinsicFnKind::Spread
                    | IntrinsicFnKind::Transpose => {
                        if let Some(Some(a0)) = na.first()
                            && a0.ty.base.is_character()
                        {
                            ty.base = a0.ty.base;
                        }
                    }
                    IntrinsicFnKind::Merge => {
                        if let (Some(Some(a0)), Some(Some(a1))) = (na.first(), na.get(1))
                            && a0.ty.base.is_character()
                            && a1.ty.base.is_character()
                        {
                            let cl = match (a0.ty.base, a1.ty.base) {
                                (
                                    BaseType::Character(CharLen::Const(x)),
                                    BaseType::Character(CharLen::Const(y)),
                                ) if x == y => CharLen::Const(x),
                                _ => CharLen::Dynamic,
                            };
                            ty.base = BaseType::Character(cl);
                        }
                    }
                    IntrinsicFnKind::Repeat => {
                        if let (Some(Some(a0)), Some(Some(a1))) = (na.first(), na.get(1))
                            && a0.ty.base.is_character()
                        {
                            let cl = match (a0.ty.base, &a1.kind) {
                                (
                                    BaseType::Character(CharLen::Const(x)),
                                    HirExprKind::Const(ConstVal::Int(n, _)),
                                ) => (x as i128)
                                    .checked_mul((*n).max(0) as i128)
                                    .filter(|&r| r <= super::MAX_CONST_CHAR_LEN as i128)
                                    .map_or(CharLen::Dynamic, |r| CharLen::Const(r as usize)),
                                _ => CharLen::Dynamic,
                            };
                            ty.base = BaseType::Character(cl);
                        }
                    }
                    IntrinsicFnKind::Transfer => {
                        if let Some(Some(mold)) = na.get(1)
                            && mold.ty.base.is_character()
                        {
                            ty.base = mold.ty.base;
                        }
                    }
                    _ => {}
                }
            }
            HirExprKind::IntrinsicCall {
                kind: *kind,
                args: na,
            }
        }
    };
    Some(HirExpr::new(ty, kind, sp))
}

fn substitute_hir_ac_items(
    items: &[HirArrayCtorItem],
    subst: &[HirExpr],
    local_remap: &BTreeMap<LocalId, LocalId>,
    locals: &mut Vec<HirLocal>,
    next_anon_id: &mut u32,
    budget: &mut usize,
    used_param: &mut bool,
) -> Option<Vec<HirArrayCtorItem>> {
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let nit = match it {
            HirArrayCtorItem::Expr(e) => HirArrayCtorItem::Expr(substitute_hir_expr_inner(
                e,
                subst,
                local_remap,
                locals,
                next_anon_id,
                budget,
                used_param,
            )?),
            HirArrayCtorItem::ImpliedDo {
                items: inner,
                var,
                start,
                end,
                step,
            } => {
                let ns = substitute_hir_expr_inner(
                    start,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?;
                let ne = substitute_hir_expr_inner(
                    end,
                    subst,
                    local_remap,
                    locals,
                    next_anon_id,
                    budget,
                    used_param,
                )?;
                let nst = match step {
                    Some(e) => Some(substitute_hir_expr_inner(
                        e,
                        subst,
                        local_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?),
                    None => None,
                };
                let old_ty = locals[var.0 as usize].ty.clone();
                let uid = *next_anon_id;
                *next_anon_id += 1;
                let new_var = LocalId(locals.len() as u32);
                locals.push(HirLocal {
                    id: new_var,
                    name: format!("__sf_do_{uid}"),
                    ty: old_ty,
                    storage: LocalStorage::Stack,
                    is_allocatable: false,
                    is_pointer: false,
                    is_block_scoped: true,
                    dim_exprs: Vec::new(),
                    char_len_expr: None,
                    init_expr: None,
                });
                let mut inner_remap = local_remap.clone();
                inner_remap.insert(*var, new_var);
                HirArrayCtorItem::ImpliedDo {
                    items: substitute_hir_ac_items(
                        inner,
                        subst,
                        &inner_remap,
                        locals,
                        next_anon_id,
                        budget,
                        used_param,
                    )?,
                    var: new_var,
                    start: ns,
                    end: ne,
                    step: nst,
                }
            }
        };
        out.push(nit);
    }
    Some(out)
}

fn alt_return_layout_valid(sig: &ModuleProcSig, raw_args: &[CallArg]) -> Result<(), String> {
    let mut pos = 0usize;
    let mut seen_kw = false;
    let mut actual_alts = 0usize;
    for a in raw_args {
        match a {
            CallArg::AltReturn(_) => {
                if seen_kw {
                    return Err(String::from(
                        "alternate-return specifier cannot follow a keyword argument",
                    ));
                }
                if !sig.params.get(pos).is_some_and(|p| p.is_alt_return) {
                    return Err(format!(
                        "unexpected alternate-return specifier at argument position {} in call to `{}`",
                        pos + 1,
                        sig.name
                    ));
                }
                actual_alts += 1;
                pos += 1;
            }
            CallArg::Value { keyword: None, .. } => {
                if !seen_kw {
                    if sig.params.get(pos).is_some_and(|p| p.is_alt_return) {
                        return Err(format!(
                            "expected alternate-return specifier at argument position {} in call to `{}`",
                            pos + 1,
                            sig.name
                        ));
                    }
                    pos += 1;
                }
            }
            CallArg::Value {
                keyword: Some(_), ..
            } => {
                seen_kw = true;
            }
            CallArg::Triplet { .. } => {
                if !seen_kw {
                    pos += 1;
                }
            }
        }
    }
    let expected_alts = sig.params.iter().filter(|p| p.is_alt_return).count();
    if actual_alts != expected_alts {
        return Err(format!(
            "subroutine `{}` expects {expected_alts} alternate-return specifier(s), got {actual_alts}",
            sig.name
        ));
    }
    Ok(())
}
