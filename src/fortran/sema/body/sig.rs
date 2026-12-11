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
