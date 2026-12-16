//! Subprogram signature extraction, `IMPLICIT` defaults, and scope procedure-hint pre-pass.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::const_eval::{ConstEnv, ConstProcScope, eval_const_expr};
use super::super::{
    DeclRole, ExternalNameInfo, ModuleProcSig, ModuleVarSig, SemaCtx, apply_implicit_rules,
    bind_procedure_decl_sig, check_derived_group_layout, collect_attr_decls,
    collect_typed_decl_names, compute_use_clear_mask, eval_data_vals_const,
    filter_assignment_members, filter_operator_members, finalize_parameter_const,
    finalize_pending_f77_param, populate_derived_type, record_f77_param, resolve_entity_char_len,
    validate_decl_storage_type, visit_use_imports,
};
use super::init::{collect_data_target_names, root_var_name};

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
pub(super) fn compute_header_ret_type(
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

pub(super) fn ac_item_mentions_var(it: &ArrayCtorItem, name: &str) -> bool {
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

pub(super) fn collect_implicit_dummy_procs(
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
                StmtKind::Stop { code, quiet, .. } => {
                    for e in code.iter().chain(quiet) {
                        walk_expr(e, params, called_fn);
                    }
                }
                StmtKind::Return { alt: Some(e) } => walk_expr(e, params, called_fn),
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

pub(super) fn collect_entry_param_names(body: &[Stmt]) -> BTreeSet<String> {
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

pub(super) fn record_case_range<T>(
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

pub(super) fn propagate_proc_hints(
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
    let mut scope = SigScope::new(ctx, enclosing_module, host_implicit, inherit_implicit);
    scope.import_hints(ctx, enclosing_module, enclosing_hints, host_procs.is_none());
    // Import enclosing module constants, derived types, and variable types (skipped when host_scope already includes them).
    if host_scope.is_none() {
        scope.import_module(ctx, enclosing_module, inherit_implicit);
    }
    // Import enclosing host procedure constants, derived types, and variable types.
    if let Some((hconsts, hderived, hvar_types, hptr_alloc)) = host_scope {
        scope.import_host_scope(hconsts, hderived, hvar_types, hptr_alloc);
    }
    if inherit_implicit && let Some((hext, hintr, hprocs, hvars, hnon_intr)) = host_procs {
        scope.import_host_procs(hext, hintr, hprocs, hvars, hnon_intr);
    }
    if inherit_implicit
        && let Some((hextra_non_intr, hextra_intr, hextra_non_var)) = host_const_extras
    {
        scope.apply_host_const_extras(hextra_non_intr, hextra_intr, hextra_non_var);
    }
    // Import `USE` constants, derived types, and variable types (shadowing stale host entities).
    let use_imported = scope.import_uses(ctx, sub, emit_errors);
    let mut b = SigBuilder::new(sub, enclosing_module, emit_errors, scope, use_imported);
    b.shadow_dummies();
    b.prescan_local_types(ctx);
    b.prescan_attrs(ctx);
    b.collect_const_scope_names();
    b.resolve_decls(ctx);
    if emit_errors {
        b.check_interfaces(ctx);
    }
    b.mark_implicit_dummy_procs();
    let (params, seen_params) = b.build_params(ctx);
    let ret_type = b.build_ret_type(ctx, &seen_params);
    if emit_errors {
        b.check_attr_conflicts(ctx);
    }
    b.finish(ctx, params, ret_type, link_name)
}

/// Name tables a subprogram's specification part resolves against: the host, enclosing-module,
/// and `USE` entities, and the local declarations that shadow them.
#[derive(Default)]
struct SigScope {
    constants: BTreeMap<String, ConstVal>,
    derived_map: BTreeMap<String, DerivedId>,
    var_types: BTreeMap<String, FType>,
    implicit: BTreeMap<u8, BaseType>,
    ext_names: BTreeMap<String, ExternalNameInfo>,
    intr_names: BTreeMap<String, String>,
    procs: BTreeMap<String, ModuleProcSig>,
    vars: BTreeMap<String, ModuleVarSig>,
    non_intr: BTreeSet<String>,
    non_var_names: BTreeSet<String>,
    elem_procs: BTreeSet<String>,
    valid_ifaces: BTreeSet<String>,
    abstract_ifaces: BTreeSet<String>,
    ptr_alloc: BTreeSet<String>,
    /// EXTERNAL, PROCEDURE, and INTRINSIC names of the specification part, for constant expressions.
    const_non_intr: BTreeSet<String>,
    const_intr: BTreeSet<String>,
    /// Derived types defined in the specification part.
    local_type_names: BTreeSet<String>,
}

impl SigScope {
    /// Empty tables with the implicit typing table inherited from the host (for CONTAINS) or the
    /// enclosing module, else the default one.
    fn new(
        ctx: &SemaCtx,
        enclosing_module: Option<&str>,
        host_implicit: Option<&BTreeMap<u8, BaseType>>,
        inherit_implicit: bool,
    ) -> Self {
        let implicit = if let Some(hi) = host_implicit {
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
        SigScope {
            implicit,
            ..SigScope::default()
        }
    }

    /// Procedure hints of the enclosing scope, else of the enclosing module's procedures when
    /// the host gives no procedure table.
    fn import_hints(
        &mut self,
        ctx: &SemaCtx,
        enclosing_module: Option<&str>,
        enclosing_hints: Option<&ScopeProcHints>,
        no_host_procs: bool,
    ) {
        if let Some(hints) = enclosing_hints {
            self.elem_procs.extend(hints.elem_procs.iter().cloned());
            self.valid_ifaces
                .extend(hints.explicit_ifaces.iter().cloned());
            self.abstract_ifaces
                .extend(hints.abstract_ifaces.iter().cloned());
        } else if no_host_procs
            && let Some(mname) = enclosing_module
            && let Some(m) = ctx.modules.get(mname)
        {
            for (k, s) in &m.procs {
                if s.is_elemental {
                    self.elem_procs.insert(k.clone());
                }
                if s.has_explicit_interface {
                    self.valid_ifaces.insert(k.clone());
                }
                if s.is_abstract {
                    self.abstract_ifaces.insert(k.clone());
                }
            }
        }
    }

    fn import_module(
        &mut self,
        ctx: &SemaCtx,
        enclosing_module: Option<&str>,
        inherit_implicit: bool,
    ) {
        if let Some(mname) = enclosing_module
            && let Some(m) = ctx.modules.get(mname)
        {
            for (k, v) in &m.constants {
                self.constants.insert(k.clone(), v.clone());
            }
            for (k, dt) in &m.derived_types {
                self.derived_map.insert(k.clone(), dt.id);
            }
            for (k, mv) in &m.vars {
                self.var_types.insert(k.clone(), mv.ty.clone());
                if mv.is_pointer || mv.is_allocatable {
                    self.ptr_alloc.insert(k.clone());
                }
            }
            if inherit_implicit {
                self.ext_names.extend(m.external_names.clone());
                self.intr_names.extend(m.intrinsic_names.clone());
                self.procs.extend(m.procs.clone());
                self.vars.extend(m.vars.clone());
                self.non_var_names.extend(m.generics.keys().cloned());
            }
        }
    }

    fn import_host_scope(
        &mut self,
        hconsts: &BTreeMap<String, ConstVal>,
        hderived: &BTreeMap<String, DerivedId>,
        hvar_types: &BTreeMap<String, FType>,
        hptr_alloc: &BTreeSet<String>,
    ) {
        for (k, v) in hconsts {
            self.constants.insert(k.clone(), v.clone());
        }
        for (k, &did) in hderived {
            self.derived_map.insert(k.clone(), did);
        }
        for (k, vt) in hvar_types {
            self.var_types.insert(k.clone(), vt.clone());
        }
        self.ptr_alloc.extend(hptr_alloc.iter().cloned());
    }

    fn import_host_procs(
        &mut self,
        hext: &BTreeMap<String, ExternalNameInfo>,
        hintr: &BTreeMap<String, String>,
        hprocs: &BTreeMap<String, ModuleProcSig>,
        hvars: &BTreeMap<String, ModuleVarSig>,
        hnon_intr: &BTreeSet<String>,
    ) {
        for k in hext
            .keys()
            .chain(hintr.keys())
            .chain(hvars.keys())
            .chain(hnon_intr.iter())
        {
            self.elem_procs.remove(k);
            self.valid_ifaces.remove(k);
            self.abstract_ifaces.remove(k);
        }
        for (k, s) in hprocs {
            if s.is_elemental {
                self.elem_procs.insert(k.clone());
            } else {
                self.elem_procs.remove(k);
            }
            if s.has_explicit_interface {
                self.valid_ifaces.insert(k.clone());
            } else {
                self.valid_ifaces.remove(k);
            }
            if s.is_abstract {
                self.abstract_ifaces.insert(k.clone());
            } else {
                self.abstract_ifaces.remove(k);
            }
        }
        self.ext_names.extend(hext.clone());
        self.intr_names.extend(hintr.clone());
        self.procs.extend(hprocs.clone());
        self.vars.extend(hvars.clone());
        self.non_intr.extend(hnon_intr.iter().cloned());
    }

    /// Host names declared EXTERNAL, INTRINSIC, or generic in the host's specification part.
    fn apply_host_const_extras(
        &mut self,
        hextra_non_intr: &BTreeSet<String>,
        hextra_intr: &BTreeSet<String>,
        hextra_non_var: &BTreeSet<String>,
    ) {
        for n in hextra_non_intr {
            self.intr_names.remove(n);
            self.constants.remove(n);
            self.var_types.remove(n);
            self.ext_names
                .entry(n.clone())
                .or_insert_with(|| ExternalNameInfo::local(n.clone()));
        }
        for n in hextra_intr {
            if !hextra_non_intr.contains(n) {
                self.non_intr.remove(n);
                self.ext_names.remove(n);
                self.procs.remove(n);
                self.elem_procs.remove(n);
                self.valid_ifaces.remove(n);
                self.abstract_ifaces.remove(n);
                self.intr_names.insert(n.clone(), n.clone());
            }
        }
        self.non_var_names.extend(hextra_non_var.iter().cloned());
    }

    /// `USE` imports, shadowing stale host entities; returns the local names imported.
    fn import_uses(
        &mut self,
        ctx: &mut SemaCtx,
        sub: &Subprogram,
        emit_errors: bool,
    ) -> BTreeSet<String> {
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
                        let has_p =
                            proc_sig.is_some() || ext_info.is_some() || intr_target.is_some();
                        let has_g = m.generics.contains_key(remote);
                        let any = has_c || has_dt || has_v || has_p || has_g;
                        let first = any && use_imported.insert(String::from(local));
                        let clr = compute_use_clear_mask(first, has_c, has_dt, has_v, has_p, has_g);
                        if any {
                            self.non_intr.remove(local);
                        }
                        if clr.consts {
                            self.constants.remove(local);
                        }
                        if clr.vars {
                            self.vars.remove(local);
                            self.ptr_alloc.remove(local);
                        }
                        if clr.derived {
                            self.derived_map.remove(local);
                        }
                        if clr.var_types {
                            self.var_types.remove(local);
                        }
                        if clr.procs || has_p {
                            self.procs.remove(local);
                            self.elem_procs.remove(local);
                            self.valid_ifaces.remove(local);
                            self.abstract_ifaces.remove(local);
                            self.ext_names.remove(local);
                            self.intr_names.remove(local);
                        }
                        if clr.generics {
                            self.non_var_names.remove(local);
                        }
                        if has_g {
                            self.non_var_names.insert(String::from(local));
                        }
                        if let Some(c) = m.constants.get(remote) {
                            self.constants.insert(String::from(local), c.clone());
                        }
                        if let Some(dt) = m.derived_types.get(remote) {
                            self.derived_map.insert(String::from(local), dt.id);
                        }
                        if let Some(mv) = m.vars.get(remote) {
                            self.vars.insert(String::from(local), mv.clone());
                            self.var_types.insert(String::from(local), mv.ty.clone());
                            if mv.is_pointer || mv.is_allocatable {
                                self.ptr_alloc.insert(String::from(local));
                            }
                        }
                        if let Some(p) = proc_sig {
                            self.procs.insert(String::from(local), p.clone());
                            if p.is_elemental {
                                self.elem_procs.insert(String::from(local));
                            }
                            if p.has_explicit_interface {
                                self.valid_ifaces.insert(String::from(local));
                            }
                            if p.is_abstract {
                                self.abstract_ifaces.insert(String::from(local));
                            }
                        }
                        if let Some(info) = ext_info {
                            self.ext_names.insert(String::from(local), info);
                            self.intr_names.remove(local);
                        }
                        if let Some(target) = intr_target {
                            self.intr_names.insert(String::from(local), target);
                            self.ext_names.remove(local);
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
        use_imported
    }

    /// Make `n` a local data entity only, as a dummy argument or function result is.
    fn shadow_dummy(&mut self, n: &str) {
        self.constants.remove(n);
        self.var_types.remove(n);
        self.derived_map.remove(n);
        self.vars.remove(n);
        self.ptr_alloc.remove(n);
        self.non_intr.insert(String::from(n));
        self.procs.remove(n);
        self.elem_procs.remove(n);
        self.valid_ifaces.remove(n);
        self.abstract_ifaces.remove(n);
        self.ext_names.remove(n);
        self.intr_names.remove(n);
        self.non_var_names.remove(n);
    }

    /// Drop every inherited meaning of `nm` except, with `keep_const`, its PARAMETER value.
    fn shadow_entity(&mut self, nm: &str, keep_const: bool) {
        if !keep_const {
            self.constants.remove(nm);
        }
        self.var_types.remove(nm);
        if !self.local_type_names.contains(nm) {
            self.derived_map.remove(nm);
        }
        self.vars.remove(nm);
        self.ptr_alloc.remove(nm);
        self.non_intr.remove(nm);
        self.procs.remove(nm);
        self.elem_procs.remove(nm);
        self.valid_ifaces.remove(nm);
        self.abstract_ifaces.remove(nm);
        self.ext_names.remove(nm);
        self.intr_names.remove(nm);
        self.non_var_names.remove(nm);
    }

    fn pscope(&self) -> ConstProcScope<'_> {
        ConstProcScope {
            external_names: Some(&self.ext_names),
            intrinsic_names: Some(&self.intr_names),
            procs: Some(&self.procs),
            vars: Some(&self.vars),
            non_intr_names: Some(&self.non_intr),
            extra_non_intr: Some(&self.const_non_intr),
            extra_intr: Some(&self.const_intr),
            generics: None,
            stmt_funcs: None,
            non_var_names: Some(&self.non_var_names),
            ptr_vars: Some(&self.ptr_alloc),
        }
    }

    fn env<'c>(&'c self, ctx: &'c SemaCtx) -> ConstEnv<'c> {
        ctx.const_env(&self.constants, &self.var_types, &self.derived_map)
            .with_implicit(&self.implicit)
            .with_proc_scope(self.pscope())
    }

    fn apply_implicit(
        &mut self,
        ctx: &mut SemaCtx,
        rules: &[ImplicitRule],
        span: Span,
        emit_errors: bool,
    ) {
        let mut implicit = core::mem::take(&mut self.implicit);
        apply_implicit_rules(
            ctx,
            rules,
            span,
            emit_errors,
            &self.constants,
            &self.var_types,
            &self.derived_map,
            self.pscope(),
            &mut implicit,
        );
        self.implicit = implicit;
    }
}

/// State of one signature computation: the scope tables and what the specification part
/// declares about each name.
struct SigBuilder<'s> {
    sub: &'s Subprogram,
    enclosing_module: Option<&'s str>,
    emit_errors: bool,
    result_name: Option<&'s str>,
    scope: SigScope,
    param_names: BTreeSet<String>,
    use_imported: BTreeSet<String>,
    param_char_lens: BTreeMap<String, CharLenSpec>,
    param_dims: BTreeMap<String, Vec<DimSpec>>,
    param_alloc: BTreeSet<String>,
    param_ptr: BTreeSet<String>,
    param_target: BTreeSet<String>,
    param_save: BTreeSet<String>,
    param_intents: BTreeMap<String, IntentKind>,
    param_optional: BTreeSet<String>,
    param_value: BTreeSet<String>,
    param_external: BTreeSet<String>,
    param_external_attr: BTreeSet<String>,
    param_intrinsic: BTreeSet<String>,
    param_proc_decl: BTreeSet<String>,
    seen_iface_bodies: BTreeSet<String>,
    f77_param_names: BTreeSet<String>,
    typed_decl_names: BTreeSet<String>,
    pending_f77_params: BTreeMap<String, (ConstVal, Span)>,
    decl_types: BTreeMap<String, FType>,
    declared_param_names: BTreeSet<String>,
    attr_shadowed: BTreeSet<String>,
    seen_ptr_alloc: BTreeSet<String>,
    local_type_defs: Vec<DerivedId>,
    local_type_spans: Vec<(DerivedId, Span)>,
}

/// Attributes a type declaration statement gives each of its entities.
struct TypeDeclAttrs<'d> {
    ty: &'d TypeSpec,
    base_ty: BaseType,
    type_char_len: Option<&'d CharLenSpec>,
    attr_dims: Option<&'d [DimSpec]>,
    attr_intent: Option<IntentKind>,
    is_param: bool,
    is_alloc: bool,
    is_ptr: bool,
    is_opt: bool,
    is_val: bool,
    is_save: bool,
    is_target: bool,
    is_ext: bool,
    is_intr: bool,
}

impl<'s> SigBuilder<'s> {
    fn new(
        sub: &'s Subprogram,
        enclosing_module: Option<&'s str>,
        emit_errors: bool,
        scope: SigScope,
        use_imported: BTreeSet<String>,
    ) -> Self {
        let attr_decls = collect_attr_decls(&sub.decls);
        SigBuilder {
            sub,
            enclosing_module,
            emit_errors,
            result_name: (sub.kind == SubprogramKind::Function)
                .then(|| sub.result_name.as_deref().unwrap_or(&sub.name)),
            scope,
            param_names: BTreeSet::new(),
            use_imported,
            param_char_lens: BTreeMap::new(),
            param_dims: attr_decls.dims,
            param_alloc: attr_decls.alloc,
            param_ptr: attr_decls.ptr,
            param_target: attr_decls.target,
            param_save: BTreeSet::new(),
            param_intents: BTreeMap::new(),
            param_optional: BTreeSet::new(),
            param_value: BTreeSet::new(),
            param_external: BTreeSet::new(),
            param_external_attr: BTreeSet::new(),
            param_intrinsic: BTreeSet::new(),
            param_proc_decl: BTreeSet::new(),
            seen_iface_bodies: BTreeSet::new(),
            f77_param_names: BTreeSet::new(),
            typed_decl_names: collect_typed_decl_names(&sub.decls),
            pending_f77_params: BTreeMap::new(),
            decl_types: BTreeMap::new(),
            declared_param_names: BTreeSet::new(),
            attr_shadowed: BTreeSet::new(),
            seen_ptr_alloc: BTreeSet::new(),
            local_type_defs: Vec::new(),
            local_type_spans: Vec::new(),
        }
    }

    fn is_non_result_sub(&self, n: &str) -> bool {
        n == self.sub.name && self.result_name != Some(n)
    }

    /// Dummy parameters and function result shadow any outer PARAMETER or host/module variable.
    fn shadow_dummies(&mut self) {
        let sub = self.sub;
        for dp in &sub.params {
            if let DummyParam::Name(pname) = dp {
                self.param_names.insert(pname.clone());
                self.scope.shadow_dummy(pname);
            }
        }
        if let Some(rname) = self.result_name {
            self.scope.shadow_dummy(rname);
        }
    }

    /// Apply IMPLICIT NONE and allocate the derived types defined in the specification part.
    fn prescan_local_types(&mut self, ctx: &mut SemaCtx) {
        let sub = self.sub;
        for d in &sub.decls {
            match d {
                DeclStmt::ImplicitNone { .. } => self.scope.implicit.clear(),
                DeclStmt::TypeDef(td) => {
                    if self.param_names.contains(&td.name)
                        || self.result_name == Some(td.name.as_str())
                        || self.is_non_result_sub(&td.name)
                    {
                        continue;
                    }
                    let did =
                        ctx.types
                            .alloc_derived(td.name.clone(), None, td.is_sequence, td.bind_c);
                    self.scope.constants.remove(&td.name);
                    self.scope.var_types.remove(&td.name);
                    self.scope.vars.remove(&td.name);
                    self.scope.ptr_alloc.remove(&td.name);
                    self.scope.non_intr.remove(&td.name);
                    self.scope.procs.remove(&td.name);
                    self.scope.elem_procs.remove(&td.name);
                    self.scope.valid_ifaces.remove(&td.name);
                    self.scope.abstract_ifaces.remove(&td.name);
                    self.scope.ext_names.remove(&td.name);
                    self.scope.intr_names.remove(&td.name);
                    self.scope.derived_map.insert(td.name.clone(), did);
                    self.scope.local_type_names.insert(td.name.clone());
                }
                _ => {}
            }
        }
    }

    /// Record INTENT, OPTIONAL, VALUE, EXTERNAL, INTRINSIC, PROCEDURE, SAVE, and interface-body
    /// declarations before any type is resolved.
    fn prescan_attrs(&mut self, ctx: &mut SemaCtx) {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        for d in &sub.decls {
            match d {
                DeclStmt::Intent { intent, names, .. } => {
                    for n in names {
                        self.param_intents.insert(n.clone(), *intent);
                    }
                }
                DeclStmt::Optional { names, .. } => {
                    for n in names {
                        self.param_optional.insert(n.clone());
                    }
                }
                DeclStmt::Value { names, .. } => {
                    for n in names {
                        self.param_value.insert(n.clone());
                    }
                }
                DeclStmt::External { names, span } => {
                    for n in names {
                        if self.is_non_result_sub(n) {
                            if emit_errors {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!(
                                        "EXTERNAL `{n}` conflicts with enclosing subprogram name"
                                    ),
                                ));
                            }
                            continue;
                        }
                        self.scope.shadow_entity(n, false);
                        self.param_external.insert(n.clone());
                        self.param_external_attr.insert(n.clone());
                    }
                }
                DeclStmt::Intrinsic { names, span } => {
                    for n in names {
                        if self.is_non_result_sub(n) {
                            if emit_errors {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!(
                                        "INTRINSIC `{n}` conflicts with enclosing subprogram name"
                                    ),
                                ));
                            }
                            continue;
                        }
                        self.scope.shadow_entity(n, false);
                        self.param_intrinsic.insert(n.clone());
                    }
                }
                DeclStmt::Procedure {
                    attrs, entities, ..
                } => self.prescan_procedure_decl(ctx, attrs, entities),
                DeclStmt::Save { items, .. } => {
                    for it in items {
                        if let SaveItem::Var(n) = it {
                            self.param_save.insert(n.clone());
                        }
                    }
                }
                DeclStmt::Interface(ib) => self.prescan_interface(ctx, ib),
                _ => {}
            }
        }
        for d in &sub.decls {
            if let DeclStmt::Interface(ib) = d
                && !ib.is_abstract
                && let Some(GenericSpec::Name(gname)) = &ib.spec
                && !self.seen_iface_bodies.contains(gname)
                && !self.use_imported.contains(gname)
                && self.scope.abstract_ifaces.contains(gname)
            {
                self.scope.procs.remove(gname);
                self.scope.valid_ifaces.remove(gname);
                self.scope.elem_procs.remove(gname);
                self.scope.abstract_ifaces.remove(gname);
            }
        }
    }

    fn prescan_procedure_decl(
        &mut self,
        ctx: &mut SemaCtx,
        attrs: &[AttrSpec],
        entities: &[EntityDecl],
    ) {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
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
            if self.is_non_result_sub(&ent.name)
                || (((!is_ptr && !self.param_ptr.contains(&ent.name)) || sub.return_type.is_some())
                    && self.result_name == Some(ent.name.as_str()))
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
            self.scope.shadow_entity(&ent.name, false);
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
                self.param_ptr.insert(ent.name.clone());
            }
            if is_save {
                self.param_save.insert(ent.name.clone());
            }
            if is_target {
                self.param_target.insert(ent.name.clone());
            }
            if is_opt {
                self.param_optional.insert(ent.name.clone());
            }
            if let Some(ik) = intent {
                self.param_intents.insert(ent.name.clone(), ik);
            }
            self.param_external.insert(ent.name.clone());
            if (!self.param_proc_decl.insert(ent.name.clone())
                || self.seen_iface_bodies.contains(&ent.name))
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

    fn prescan_interface(&mut self, ctx: &mut SemaCtx, ib: &InterfaceBlock) {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        if emit_errors && ib.is_abstract && ib.spec.is_some() {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                ib.span,
                String::from("ABSTRACT INTERFACE cannot have a generic specification"),
            ));
        }
        if emit_errors && (ib.spec.is_none() || ib.is_abstract) && !ib.module_procedures.is_empty()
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
            if !self.seen_iface_bodies.insert(b.name.clone())
                || self.param_proc_decl.contains(&b.name)
                || b.name == sub.name
                || self.result_name == Some(b.name.as_str())
                || ((ib.is_abstract || ib.spec.is_some()) && self.param_names.contains(&b.name))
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
            self.scope.shadow_entity(&b.name, false);
            self.scope.valid_ifaces.insert(b.name.clone());
            if ib.is_abstract {
                self.scope.abstract_ifaces.insert(b.name.clone());
            }
            if b.is_elemental {
                self.scope.elem_procs.insert(b.name.clone());
            }
            if !ib.is_abstract {
                if emit_errors && self.param_names.contains(&b.name) && b.is_elemental {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        b.span,
                        format!(
                            "dummy procedure `{}` cannot have an ELEMENTAL interface",
                            b.name
                        ),
                    ));
                }
                self.param_external.insert(b.name.clone());
                self.param_proc_decl.insert(b.name.clone());
            }
        }
        if !ib.is_abstract
            && let Some(GenericSpec::Name(gname)) = &ib.spec
        {
            self.scope.non_var_names.insert(gname.clone());
            if self.result_name != Some(gname.as_str()) {
                self.scope.constants.remove(gname);
                self.scope.var_types.remove(gname);
                self.scope.vars.remove(gname);
                self.scope.ptr_alloc.remove(gname);
            }
        }
    }

    /// Names constant expressions must not resolve as intrinsic functions, or must.
    fn collect_const_scope_names(&mut self) {
        let sub = self.sub;
        if self.is_non_result_sub(&sub.name) {
            self.scope.const_non_intr.insert(sub.name.clone());
        }
        if let Some(rname) = self.result_name {
            self.scope.non_intr.insert(String::from(rname));
        }
        for pname in &self.param_names {
            self.scope.non_intr.insert(pname.clone());
        }
        for csub in &sub.contains {
            self.scope.const_non_intr.insert(csub.name.clone());
        }
        for n in self
            .param_external
            .iter()
            .chain(self.param_proc_decl.iter())
            .chain(self.seen_iface_bodies.iter())
        {
            self.scope.const_non_intr.insert(n.clone());
        }
        for n in &self.param_intrinsic {
            self.scope.const_intr.insert(n.clone());
        }
        for d in &sub.decls {
            match d {
                DeclStmt::Parameter { items, .. } => {
                    for (n, _) in items {
                        self.f77_param_names.insert(n.clone());
                    }
                }
                DeclStmt::Procedure { entities, .. } => {
                    for ent in entities {
                        self.scope.const_non_intr.insert(ent.name.clone());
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
                                self.scope.const_non_intr.insert(ent.name.clone());
                            }
                            if has_intr {
                                self.scope.const_intr.insert(ent.name.clone());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Type a function result declared in the header from the scope as resolved so far.
    fn seed_header_ret(&mut self, ctx: &SemaCtx) {
        let sub = self.sub;
        if let Some(rname) = self.result_name
            && let Some(ts) = &sub.return_type
            && !self.decl_types.contains_key(rname)
        {
            let resolved = {
                let env = self.scope.env(ctx);
                compute_header_ret_type(
                    ctx,
                    rname,
                    ts,
                    sub.span,
                    &self.attr_shadowed,
                    self.param_dims.get(rname).map(Vec::as_slice),
                    self.param_alloc.contains(rname) || self.param_ptr.contains(rname),
                    &env,
                )
            };
            if let Some(ft) = resolved {
                self.scope.var_types.insert(String::from(rname), ft);
            } else {
                self.scope.var_types.remove(rname);
            }
        }
    }

    /// Apply an attribute or storage-association statement naming `n`, which shadows the
    /// inherited entity and may refine its declared shape.
    fn shadow_attr(
        &mut self,
        ctx: &mut SemaCtx,
        n: &str,
        ds: &[DimSpec],
        is_common: bool,
        span: Span,
    ) {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        if self.scope.local_type_names.contains(n) || self.is_non_result_sub(n) {
            if emit_errors {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "subprogram or derived type `{n}` cannot have variable attributes or storage association"
                    ),
                ));
            }
        } else {
            let ap = !is_common && (self.param_alloc.contains(n) || self.param_ptr.contains(n));
            if !self.f77_param_names.contains(n) && !self.declared_param_names.contains(n) {
                self.scope.constants.remove(n);
            }
            if !self.decl_types.contains_key(n) {
                let keep_header_ret = (self.result_name == Some(n) && sub.return_type.is_some())
                    .then(|| self.scope.var_types.get(n).cloned())
                    .flatten();
                if self.attr_shadowed.insert(String::from(n)) {
                    self.scope.shadow_entity(
                        n,
                        self.f77_param_names.contains(n) || self.declared_param_names.contains(n),
                    );
                    if !is_common && self.seen_ptr_alloc.contains(n) {
                        self.scope.ptr_alloc.insert(String::from(n));
                    }
                    if let Some(rt) = keep_header_ret {
                        self.scope.var_types.insert(String::from(n), rt);
                    }
                }
                if !ds.is_empty()
                    && let Some(bt) = (self.result_name == Some(n) && sub.return_type.is_some())
                        .then(|| self.scope.var_types.get(n).map(|t| t.base))
                        .flatten()
                        .or_else(|| implicit_type_of(&self.scope.implicit, n))
                {
                    let env = self.scope.env(ctx);
                    if let Some(array) = ctx.resolve_dims(ds, ap, &env) {
                        self.scope.var_types.insert(
                            String::from(n),
                            FType {
                                base: bt,
                                array: Some(array),
                            },
                        );
                    }
                }
            } else if !self.declared_param_names.contains(n)
                && !ds.is_empty()
                && let Some(cur_ty) = self.decl_types.get(n).cloned()
            {
                let env = self.scope.env(ctx);
                if let Some(new_ty) = ctx.try_refine_attr_type(&cur_ty, ds, ap, &env) {
                    self.decl_types.insert(String::from(n), new_ty.clone());
                    self.scope.var_types.insert(String::from(n), new_ty);
                }
            }
            if !self.f77_param_names.contains(n)
                && !self.declared_param_names.contains(n)
                && !self.param_intrinsic.contains(n)
            {
                self.scope.non_intr.insert(String::from(n));
            }
        }
    }

    /// Resolve the specification part in order: derived types, IMPLICIT, attribute and
    /// storage statements, PARAMETERs, type declarations, and PROCEDURE declarations.
    fn resolve_decls(&mut self, ctx: &mut SemaCtx) {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        for n in self
            .typed_decl_names
            .iter()
            .chain(self.f77_param_names.iter())
        {
            if !self.seen_iface_bodies.contains(n) {
                self.scope.elem_procs.remove(n);
                self.scope.valid_ifaces.remove(n);
                self.scope.abstract_ifaces.remove(n);
            }
        }
        self.seed_header_ret(ctx);
        for d in &sub.decls {
            match d {
                DeclStmt::TypeDef(td) => self.define_local_type(ctx, td),
                DeclStmt::Implicit { rules, span } => {
                    self.scope.apply_implicit(ctx, rules, *span, emit_errors);
                    self.seed_header_ret(ctx);
                }
                DeclStmt::Dimension { items, span }
                | DeclStmt::Allocatable { items, span }
                | DeclStmt::Pointer { items, span }
                | DeclStmt::Target { items, span } => {
                    let is_ap =
                        matches!(d, DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. });
                    for (n, ds) in items {
                        if emit_errors {
                            check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                        }
                        self.shadow_attr(ctx, n, ds, false, *span);
                        if is_ap
                            && !self.scope.local_type_names.contains(n)
                            && !self.is_non_result_sub(n)
                        {
                            self.seen_ptr_alloc.insert(n.clone());
                            self.scope.ptr_alloc.insert(n.clone());
                        }
                    }
                }
                DeclStmt::Save { items, span } => {
                    for it in items {
                        if let SaveItem::Var(n) = it {
                            self.shadow_attr(ctx, n, &[], false, *span);
                        }
                    }
                }
                DeclStmt::Common { blocks, span } => {
                    for blk in blocks {
                        for (n, ds) in &blk.items {
                            if emit_errors && !ds.is_empty() {
                                check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                            }
                            self.shadow_attr(ctx, n, ds, true, *span);
                        }
                    }
                }
                DeclStmt::Equivalence { groups, span } => {
                    for grp in groups {
                        for item in grp {
                            if let Some(n) = root_var_name(item) {
                                self.shadow_attr(ctx, &n, &[], false, *span);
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
                        self.shadow_attr(ctx, &n, &[], false, *span);
                    }
                }
                DeclStmt::Parameter { items, span } => {
                    self.declare_f77_parameters(ctx, items, *span)
                }
                DeclStmt::TypeDecl {
                    ty,
                    attrs,
                    entities,
                    span,
                } => self.declare_typed_entities(ctx, ty, attrs, entities, *span),
                DeclStmt::Procedure {
                    ret_type,
                    attrs,
                    entities,
                    span,
                    ..
                } => self.resolve_procedure_decl(ctx, ret_type, attrs, entities, *span),
                _ => {}
            }
        }
    }

    fn define_local_type(&mut self, ctx: &mut SemaCtx, td: &DerivedTypeDef) {
        let emit_errors = self.emit_errors;
        if self.param_names.contains(&td.name)
            || self.result_name == Some(td.name.as_str())
            || self.is_non_result_sub(&td.name)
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
            return;
        }
        let Some(&did) = self
            .scope
            .derived_map
            .get(&td.name)
            .filter(|id| !self.local_type_defs.contains(id))
        else {
            if emit_errors {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    td.span,
                    format!("duplicate declaration for derived type `{}`", td.name),
                ));
            }
            return;
        };
        populate_derived_type(
            ctx,
            did,
            td,
            &self.scope.constants,
            &self.scope.var_types,
            &self.scope.derived_map,
            Some(&self.scope.implicit),
            self.scope.pscope(),
            emit_errors,
        );
        self.local_type_defs.push(did);
        self.local_type_spans.push((did, td.span));
        ctx.types.relayout_derived_group(&self.local_type_defs);
        self.seed_header_ret(ctx);
    }

    fn declare_f77_parameters(&mut self, ctx: &mut SemaCtx, items: &[(String, Expr)], span: Span) {
        let emit_errors = self.emit_errors;
        for (n, e) in items {
            if self.param_names.contains(n)
                || self.result_name == Some(n.as_str())
                || self.is_non_result_sub(n)
                || self.scope.local_type_names.contains(n)
                || self.declared_param_names.contains(n)
            {
                if emit_errors {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("duplicate or invalid PARAMETER declaration for `{n}`"),
                    ));
                }
                continue;
            }
            self.scope.constants.remove(n);
            self.scope.var_types.remove(n);
            if let Some(dt) = self.decl_types.get(n) {
                self.scope.var_types.insert(n.clone(), dt.clone());
            }
            if !self.scope.local_type_names.contains(n) {
                self.scope.derived_map.remove(n);
            }
            self.scope.vars.remove(n);
            self.scope.ptr_alloc.remove(n);
            self.scope.non_intr.insert(n.clone());
            self.scope.procs.remove(n);
            self.scope.elem_procs.remove(n);
            self.scope.valid_ifaces.remove(n);
            self.scope.abstract_ifaces.remove(n);
            self.scope.ext_names.remove(n);
            self.scope.intr_names.remove(n);
            self.scope.non_var_names.remove(n);
            let (raw, mut eff_ty, imp_bt) = {
                let env = self.scope.env(ctx);
                let raw = eval_const_expr(e, &env);
                let mut eff_ty = self.decl_types.get(n).cloned();
                let imp_bt = implicit_type_of(&self.scope.implicit, n);
                if eff_ty.is_none()
                    && !self.typed_decl_names.contains(n)
                    && let Some(ds) = self.param_dims.get(n)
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
                span,
                raw,
                eff_ty.as_mut(),
                self.typed_decl_names.contains(n),
                imp_bt,
                &mut self.pending_f77_params,
                &ctx.types,
                err_dst,
            ) {
                self.scope.constants.insert(n.clone(), val);
                if let Some(ty) = eff_ty {
                    self.scope.var_types.insert(n.clone(), ty);
                }
            } else {
                self.scope.constants.remove(n);
            }
            self.declared_param_names.insert(n.clone());
            self.seed_header_ret(ctx);
        }
    }

    fn declare_typed_entities(
        &mut self,
        ctx: &mut SemaCtx,
        ty: &TypeSpec,
        attrs: &[AttrSpec],
        entities: &[EntityDecl],
        span: Span,
    ) {
        let emit_errors = self.emit_errors;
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
            TypeSpec::Character { len: Some(cl), .. } => Some(cl),
            _ => None,
        };
        let base_ty = {
            let env = self.scope.env(ctx);
            match ctx.resolve_type_spec(ty, &env, span) {
                Ok(bt) => bt,
                Err(e) => {
                    if emit_errors {
                        ctx.errors.push(e);
                    }
                    BaseType::INT4
                }
            }
        };
        let decl = TypeDeclAttrs {
            ty,
            base_ty,
            type_char_len,
            attr_dims,
            attr_intent,
            is_param,
            is_alloc,
            is_ptr,
            is_opt,
            is_val,
            is_save,
            is_target,
            is_ext,
            is_intr,
        };
        for ent in entities {
            self.declare_typed_entity(ctx, ent, &decl);
        }
    }

    fn declare_typed_entity(
        &mut self,
        ctx: &mut SemaCtx,
        ent: &EntityDecl,
        decl: &TypeDeclAttrs<'_>,
    ) {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        let TypeDeclAttrs {
            ty,
            base_ty,
            type_char_len,
            attr_dims,
            attr_intent,
            is_param,
            is_alloc,
            is_ptr,
            is_opt,
            is_val,
            is_save,
            is_target,
            is_ext,
            is_intr,
        } = *decl;
        if self.is_non_result_sub(&ent.name) || self.scope.local_type_names.contains(&ent.name) {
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
            return;
        }
        if self.decl_types.contains_key(&ent.name)
            || (sub.return_type.is_some() && self.result_name == Some(ent.name.as_str()))
            || ((is_param || !self.f77_param_names.contains(&ent.name))
                && self.declared_param_names.contains(&ent.name))
        {
            if emit_errors {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!("duplicate declaration for `{}`", ent.name),
                ));
            }
            return;
        }
        if is_param
            && (self.param_names.contains(&ent.name) || self.result_name == Some(ent.name.as_str()))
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
            return;
        }
        if is_alloc {
            self.param_alloc.insert(ent.name.clone());
        }
        if is_ptr {
            self.param_ptr.insert(ent.name.clone());
        }
        self.scope.constants.remove(&ent.name);
        self.scope.var_types.remove(&ent.name);
        self.scope.derived_map.remove(&ent.name);
        self.scope.vars.remove(&ent.name);
        self.scope.non_intr.remove(&ent.name);
        self.scope.procs.remove(&ent.name);
        self.scope.ext_names.remove(&ent.name);
        self.scope.intr_names.remove(&ent.name);
        self.scope.non_var_names.remove(&ent.name);
        if !self.seen_iface_bodies.contains(&ent.name) {
            self.scope.elem_procs.remove(&ent.name);
            self.scope.valid_ifaces.remove(&ent.name);
            self.scope.abstract_ifaces.remove(&ent.name);
        }
        self.scope.ptr_alloc.remove(&ent.name);
        if is_opt {
            self.param_optional.insert(ent.name.clone());
        }
        if is_val {
            self.param_value.insert(ent.name.clone());
        }
        if is_save {
            self.param_save.insert(ent.name.clone());
        }
        if is_target {
            self.param_target.insert(ent.name.clone());
        }
        if is_ext {
            self.param_external.insert(ent.name.clone());
            self.param_external_attr.insert(ent.name.clone());
        }
        if is_intr {
            self.param_intrinsic.insert(ent.name.clone());
        }
        if let Some(i) = attr_intent {
            self.param_intents.insert(ent.name.clone(), i);
        }
        let ds_slice = if !ent.dims.is_empty() {
            self.param_dims.insert(ent.name.clone(), ent.dims.clone());
            ent.dims.as_slice()
        } else if let Some(ad) = attr_dims {
            self.param_dims.insert(ent.name.clone(), ad.to_vec());
            ad
        } else if let Some(ed) = self.param_dims.get(&ent.name) {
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
            let env = self.scope.env(ctx);
            let mut cl_errs = Vec::new();
            let mut eb = base_ty;
            if let Some(cl) = &ent.char_len {
                eb = resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs);
                self.param_char_lens.insert(ent.name.clone(), cl.clone());
            } else if let Some(cl) = type_char_len {
                self.param_char_lens.insert(ent.name.clone(), cl.clone());
            }
            let eff_ap = self.param_alloc.contains(&ent.name) || self.param_ptr.contains(&ent.name);
            let array = ctx.resolve_dims(ds_slice, eff_ap, &env);
            (eb, array, cl_errs)
        };
        if emit_errors {
            ctx.errors.extend(cl_errs);
            let eff_ext = is_ext || self.param_external_attr.contains(&ent.name);
            let eff_intr = is_intr || self.param_intrinsic.contains(&ent.name);
            if (eff_ext || eff_intr) && matches!(eb, BaseType::Character(CharLen::Deferred)) {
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
        self.scope.var_types.insert(ent.name.clone(), ftype.clone());
        if is_param || self.f77_param_names.contains(&ent.name) {
            self.scope.non_intr.insert(ent.name.clone());
        } else if is_alloc || is_ptr || self.seen_ptr_alloc.contains(&ent.name) {
            self.seen_ptr_alloc.insert(ent.name.clone());
            self.scope.ptr_alloc.insert(ent.name.clone());
        }
        if is_param {
            self.declared_param_names.insert(ent.name.clone());
            let raw = {
                let env = self.scope.env(ctx);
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
                self.scope.constants.insert(ent.name.clone(), coerced);
            } else {
                self.scope.constants.remove(&ent.name);
            }
        } else if self.f77_param_names.contains(&ent.name) {
            let mut sink_errs = Vec::new();
            let err_dst = if emit_errors {
                &mut ctx.errors
            } else {
                &mut sink_errs
            };
            if let Some(coerced) = finalize_pending_f77_param(
                &ent.name,
                &mut ftype,
                &mut self.pending_f77_params,
                &ctx.types,
                err_dst,
            ) {
                self.scope.constants.insert(ent.name.clone(), coerced);
            } else {
                self.scope.constants.remove(&ent.name);
            }
        } else {
            self.scope.constants.remove(&ent.name);
        }
        if !is_ext
            && !is_intr
            && !is_param
            && !self.f77_param_names.contains(&ent.name)
            && !self.param_external_attr.contains(&ent.name)
            && !self.param_intrinsic.contains(&ent.name)
            && (self.param_names.contains(&ent.name)
                || self.result_name == Some(ent.name.as_str())
                || is_alloc
                || is_ptr
                || is_save
                || is_target
                || self.param_alloc.contains(&ent.name)
                || self.param_ptr.contains(&ent.name)
                || self.param_save.contains(&ent.name)
                || self.param_target.contains(&ent.name)
                || ent.init.is_some())
        {
            self.scope.non_intr.insert(ent.name.clone());
        }
        self.scope.var_types.insert(ent.name.clone(), ftype.clone());
        self.decl_types.insert(ent.name.clone(), ftype);
        self.seed_header_ret(ctx);
    }

    fn resolve_procedure_decl(
        &mut self,
        ctx: &mut SemaCtx,
        ret_type: &Option<TypeSpec>,
        attrs: &[AttrSpec],
        entities: &[EntityDecl],
        span: Span,
    ) {
        let emit_errors = self.emit_errors;
        let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
        for ent in entities {
            if self.param_proc_decl.contains(&ent.name)
                && (is_ptr || self.seen_ptr_alloc.contains(&ent.name))
            {
                self.seen_ptr_alloc.insert(ent.name.clone());
                self.scope.ptr_alloc.insert(ent.name.clone());
            }
        }
        if emit_errors && let Some(ts) = ret_type {
            let env = self.scope.env(ctx);
            match ctx.resolve_type_spec(ts, &env, span) {
                Ok(BaseType::Character(CharLen::Deferred)) => {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from("PROCEDURE declaration cannot have deferred CHARACTER length"),
                    ));
                }
                Ok(_) => {}
                Err(e) => ctx.errors.push(e),
            }
        }
    }

    /// Check derived-type layout, PROCEDURE interfaces, and generic interface members.
    fn check_interfaces(&mut self, ctx: &mut SemaCtx) {
        let sub = self.sub;
        check_derived_group_layout(ctx, &self.local_type_spans);
        propagate_proc_hints(
            &sub.decls,
            &mut self.scope.elem_procs,
            &mut self.scope.valid_ifaces,
            &self.param_ptr,
            &self.param_names,
            Some(&self.param_proc_decl),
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
                if !self.scope.valid_ifaces.contains(iname) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        format!("unknown or implicit PROCEDURE interface `{iname}`"),
                    ));
                } else if self.scope.elem_procs.contains(iname) {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    for ent in entities {
                        let eff_ptr = is_ptr || self.param_ptr.contains(&ent.name);
                        let is_dummy = self.param_names.contains(&ent.name);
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
        let (local_iface_sigs, sig_explicit_map) = self.local_interface_sigs(ctx);
        self.check_generic_interfaces(ctx, &local_iface_sigs, &sig_explicit_map);
    }

    /// Signatures of the interface bodies and of the PROCEDURE declarations bound to them, and
    /// the subset generic interfaces may name as explicit-interface members.
    fn local_interface_sigs(
        &self,
        ctx: &mut SemaCtx,
    ) -> (
        BTreeMap<String, ModuleProcSig>,
        BTreeMap<String, ModuleProcSig>,
    ) {
        let (sub, enclosing_module) = (self.sub, self.enclosing_module);
        let mut local_iface_sigs: BTreeMap<String, ModuleProcSig> = self.scope.procs.clone();
        let mut sig_explicit_map: BTreeMap<String, ModuleProcSig> = self
            .scope
            .procs
            .iter()
            .filter(|(_, s)| s.has_explicit_interface && !s.is_abstract)
            .map(|(k, s)| (k.clone(), s.clone()))
            .collect();
        for d in &sub.decls {
            if let DeclStmt::Interface(ib) = d {
                for b in &ib.bodies {
                    if self.seen_iface_bodies.contains(&b.name) {
                        let mut bsig = compute_subprogram_sig_with_host(
                            ctx,
                            b,
                            enclosing_module,
                            Some((
                                &self.scope.constants,
                                &self.scope.derived_map,
                                &self.scope.var_types,
                                &self.scope.ptr_alloc,
                            )),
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
                        if !ib.is_abstract && !self.param_names.contains(&b.name) {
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
                    && self.scope.valid_ifaces.contains(iname)
                    && let Some(base_sig) = local_iface_sigs.get(iname).cloned()
                {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    for ent in entities {
                        if self.param_proc_decl.contains(&ent.name)
                            && !local_iface_sigs.contains_key(&ent.name)
                        {
                            let eff_ptr = is_ptr || self.param_ptr.contains(&ent.name);
                            let is_dummy = self.param_names.contains(&ent.name);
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
        (local_iface_sigs, sig_explicit_map)
    }

    fn check_generic_interfaces(
        &self,
        ctx: &mut SemaCtx,
        local_iface_sigs: &BTreeMap<String, ModuleProcSig>,
        sig_explicit_map: &BTreeMap<String, ModuleProcSig>,
    ) {
        let sub = self.sub;
        let mut sig_explicit_names: BTreeSet<String> = sig_explicit_map.keys().cloned().collect();
        for d in &sub.decls {
            if let DeclStmt::Procedure {
                interface: Some(iname),
                attrs,
                entities,
                ..
            } = d
                && self.scope.valid_ifaces.contains(iname)
            {
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                for ent in entities {
                    if !is_ptr
                        && !self.param_ptr.contains(&ent.name)
                        && !self.param_names.contains(&ent.name)
                        && self.param_proc_decl.contains(&ent.name)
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
                    let is_ptr =
                        self.param_ptr.contains(mp)
                            || self.scope.vars.get(mp).is_some_and(|mv| {
                                mv.ty.base == BaseType::Procedure && mv.is_pointer
                            });
                    if self.param_names.contains(mp) || is_ptr {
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
                        if self.param_names.contains(gname)
                            || gname == &sub.name
                            || self.result_name == Some(gname.as_str())
                            || self.declared_param_names.contains(gname)
                            || self.f77_param_names.contains(gname)
                            || (self.param_proc_decl.contains(gname)
                                && self.param_ptr.contains(gname))
                            || (self.decl_types.contains_key(gname)
                                && !self.param_external_attr.contains(gname)
                                && !self.param_intrinsic.contains(gname))
                            || ((self.seen_iface_bodies.contains(gname)
                                || self.use_imported.contains(gname))
                                && self.scope.abstract_ifaces.contains(gname))
                            || self.attr_shadowed.contains(gname)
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

    /// Implicit F77 dummy procedures: a plain scalar dummy invoked via `CALL p(...)` or `p(...)`.
    fn mark_implicit_dummy_procs(&mut self) {
        let sub = self.sub;
        if !sub.body.is_empty() && !self.param_names.is_empty() {
            let (called_sub, called_fn, assigned) =
                collect_implicit_dummy_procs(&sub.body, &self.param_names);
            for pname in &self.param_names {
                if self.param_external.contains(pname)
                    || self.param_alloc.contains(pname)
                    || self.param_ptr.contains(pname)
                    || self.param_value.contains(pname)
                    || self.param_intents.contains_key(pname)
                    || self.param_dims.contains_key(pname)
                {
                    continue;
                }
                let decl_ty = self.decl_types.get(pname);
                if (called_sub.contains(pname) && decl_ty.is_none())
                    || (called_fn.contains(pname)
                        && !assigned.contains(pname)
                        && decl_ty.is_none_or(|t| t.is_scalar() && !t.base.is_character()))
                {
                    self.param_external.insert(pname.clone());
                }
            }
        }
    }

    fn build_params(&self, ctx: &mut SemaCtx) -> (Vec<ParamSig>, BTreeSet<&'s str>) {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        let mut params = Vec::with_capacity(sub.params.len());
        let mut seen_params: BTreeSet<&str> = BTreeSet::new();
        for dp in &sub.params {
            match dp {
                DummyParam::AltReturn => {
                    if emit_errors && sub.kind != SubprogramKind::Subroutine {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sub.span,
                            String::from(
                                "alternate-return dummy '*' is only valid in a SUBROUTINE",
                            ),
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
                    let is_alloc = self.param_alloc.contains(pname);
                    let is_ptr = self.param_ptr.contains(pname);
                    let is_val = self.param_value.contains(pname);
                    let intent = self.param_intents.get(pname).copied();
                    let ty = if self.param_external.contains(pname) {
                        FType::scalar(BaseType::Procedure)
                    } else {
                        let mut ft = if let Some(ft) = self.decl_types.get(pname) {
                            ft.clone()
                        } else {
                            let base = match implicit_type_of(&self.scope.implicit, pname) {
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
                            && let Some(ds) = self.param_dims.get(pname)
                            && !ds.is_empty()
                        {
                            let env = self.scope.env(ctx);
                            ft.array = ctx.resolve_dims(ds, is_alloc || is_ptr, &env);
                        }
                        ft
                    };
                    if emit_errors {
                        let raw_ds = self.param_dims.get(pname).map(Vec::as_slice).unwrap_or(&[]);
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
                        is_optional: self.param_optional.contains(pname),
                        is_value: is_val,
                        is_allocatable: is_alloc,
                        is_pointer: is_ptr,
                        is_alt_return: false,
                    });
                }
            }
        }
        (params, seen_params)
    }

    fn build_ret_type(&mut self, ctx: &mut SemaCtx, seen_params: &BTreeSet<&str>) -> FType {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        if sub.kind == SubprogramKind::Subroutine {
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
            if emit_errors && self.param_external.contains(rname) && !self.param_ptr.contains(rname)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("function result `{rname}` cannot be a non-POINTER PROCEDURE/EXTERNAL"),
                ));
            }
            let mut rty = if self.param_ptr.contains(rname) && self.param_proc_decl.contains(rname)
            {
                FType::scalar(BaseType::Procedure)
            } else if let Some(ft) = self.decl_types.get(rname) {
                ft.clone()
            } else if let Some(ts) = &sub.return_type {
                if emit_errors {
                    check_self_spec_refs(rname, Some(ts), None, &[], sub.span, &mut ctx.errors);
                }
                if let TypeSpec::Character { len: Some(cl), .. } = ts {
                    self.param_char_lens.insert(String::from(rname), cl.clone());
                }
                let res = {
                    let env = self.scope.env(ctx);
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
                let base = match implicit_type_of(&self.scope.implicit, rname) {
                    Some(b) => b,
                    None => {
                        if emit_errors
                            && !self.param_external.contains(rname)
                            && !self.param_intrinsic.contains(rname)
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
                && let Some(ds) = self.param_dims.get(rname)
                && !ds.is_empty()
            {
                let env = self.scope.env(ctx);
                let eff_ap = self.param_alloc.contains(rname) || self.param_ptr.contains(rname);
                rty.array = ctx.resolve_dims(ds, eff_ap, &env);
            }
            rty
        }
    }

    /// Check attribute combinations the specification part gives one name.
    fn check_attr_conflicts(&self, ctx: &mut SemaCtx) {
        let sub = self.sub;
        let sig_rname = (sub.kind == SubprogramKind::Function)
            .then(|| sub.result_name.as_deref().unwrap_or(&sub.name));
        for ename in &self.param_external_attr {
            if self.param_alloc.contains(ename)
                || self.param_ptr.contains(ename)
                || self.param_dims.contains_key(ename)
                || self.param_save.contains(ename)
                || self.param_target.contains(ename)
                || self.param_proc_decl.contains(ename)
                || self.scope.local_type_names.contains(ename)
                || self.f77_param_names.contains(ename)
                || self.declared_param_names.contains(ename)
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
        for pname in &self.param_proc_decl {
            if self.decl_types.contains_key(pname)
                || self.scope.local_type_names.contains(pname)
                || self.f77_param_names.contains(pname)
                || self.declared_param_names.contains(pname)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "PROCEDURE/INTERFACE entity `{pname}` conflicts with type, derived type, or PARAMETER declaration of the same name"
                    ),
                ));
            }
            if self.param_alloc.contains(pname) || self.param_dims.contains_key(pname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "PROCEDURE/INTERFACE entity `{pname}` cannot be an array or ALLOCATABLE"
                    ),
                ));
            }
            if !self.param_ptr.contains(pname)
                && (self.param_save.contains(pname) || self.param_target.contains(pname))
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
        for bname in &self.seen_iface_bodies {
            if self.param_ptr.contains(bname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("INTERFACE body `{bname}` cannot have POINTER attribute"),
                ));
            }
            if !self.param_proc_decl.contains(bname)
                && (self.decl_types.contains_key(bname)
                    || self.scope.local_type_names.contains(bname)
                    || self.f77_param_names.contains(bname)
                    || self.declared_param_names.contains(bname)
                    || self.param_external_attr.contains(bname)
                    || self.param_intrinsic.contains(bname)
                    || self.param_alloc.contains(bname)
                    || self.param_dims.contains_key(bname)
                    || self.param_save.contains(bname)
                    || self.param_target.contains(bname))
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
        for pname in &self.param_ptr {
            if self.param_target.contains(pname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("`{pname}` cannot have both POINTER and TARGET attributes"),
                ));
            }
        }
        for sname in &self.param_save {
            if self.param_names.contains(sname) || sig_rname == Some(sname.as_str()) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "dummy argument or function result `{sname}` cannot have SAVE attribute"
                    ),
                ));
            }
        }
        for iname in &self.param_intrinsic {
            if self.param_external_attr.contains(iname) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("`{iname}` cannot have both EXTERNAL and INTRINSIC attributes"),
                ));
            }
            if self.param_names.contains(iname) || sig_rname == Some(iname.as_str()) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "dummy argument or function result `{iname}` cannot have INTRINSIC attribute"
                    ),
                ));
            }
            if self.param_alloc.contains(iname)
                || self.param_ptr.contains(iname)
                || self.param_dims.contains_key(iname)
                || self.param_save.contains(iname)
                || self.param_target.contains(iname)
                || self.param_proc_decl.contains(iname)
                || self.scope.local_type_names.contains(iname)
                || self.f77_param_names.contains(iname)
                || self.declared_param_names.contains(iname)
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
        for aname in self
            .param_optional
            .iter()
            .chain(self.param_value.iter())
            .chain(self.param_intents.keys())
        {
            if !self.param_names.contains(aname) {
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

    /// Check the result and ELEMENTAL constraints and assemble the signature.
    fn finish(
        mut self,
        ctx: &mut SemaCtx,
        params: Vec<ParamSig>,
        ret_type: FType,
        link_name: &str,
    ) -> ModuleProcSig {
        let (sub, emit_errors) = (self.sub, self.emit_errors);
        let (ret_is_pointer, ret_is_allocatable) = if sub.kind == SubprogramKind::Function {
            let rname = sub.result_name.as_deref().unwrap_or(&sub.name);
            (
                self.param_ptr.contains(rname),
                self.param_alloc.contains(rname),
            )
        } else {
            (false, false)
        };
        if emit_errors && sub.kind == SubprogramKind::Function {
            let rname = sub.result_name.as_deref().unwrap_or(&sub.name);
            let raw_ds = self.param_dims.get(rname).map(Vec::as_slice).unwrap_or(&[]);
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
        self.param_dims.retain(|k, _| {
            iface_names.contains(k.as_str()) && !proc_iface_names.contains(k.as_str())
        });
        self.param_char_lens.retain(|k, _| {
            iface_names.contains(k.as_str()) && !proc_iface_names.contains(k.as_str())
        });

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
            param_dim_specs: self.param_dims,
            param_char_lens: self.param_char_lens,
        }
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
