//! ENTRY statements (F2018 15.6.2.6). A subprogram with entries becomes a master that
//! holds its specification part, body, and internal procedures, and one thunk per
//! procedure the subprogram defines. A thunk keeps the declarations its interface needs
//! and forwards its arguments to the master with the selector of its ENTRY statement.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::span::Span;

/// The master's dummy that carries the selector.
pub(crate) const SELECTOR: &str = "__entry_sel";

/// The master of the subprogram `name`; no Fortran name starts with an underscore.
pub(crate) fn master_name(name: &str) -> String {
    format!("__entry_{name}")
}

/// Split each subprogram with ENTRY statements, refusing ENTRY where C1571 forbids it.
pub(crate) fn split_entries(
    units: Vec<ProgramUnit>,
    errors: &mut Vec<FortranError>,
) -> Vec<ProgramUnit> {
    let mut out = Vec::with_capacity(units.len());
    for unit in units {
        match unit {
            ProgramUnit::MainProgram(p) => {
                refuse(&p.body, "a main program", errors);
                refuse_internal(&p.contains, errors);
                out.push(ProgramUnit::MainProgram(p));
            }
            ProgramUnit::Subprogram(s) => {
                out.extend(
                    split_all(alloc::vec![s], errors)
                        .into_iter()
                        .map(ProgramUnit::Subprogram),
                );
            }
            ProgramUnit::Module(mut m) => {
                m.contains = split_all(core::mem::take(&mut m.contains), errors);
                let masters = (m.contains.iter())
                    .filter(|s| matches!(s.entry, Some(EntryRole::Master { .. })))
                    .map(|s| GenericSpec::Name(s.name.clone()));
                let items: Vec<GenericSpec> = masters.collect();
                if !items.is_empty() {
                    let span = m.span;
                    m.decls.push(DeclStmt::Access {
                        is_public: false,
                        items,
                        span,
                    });
                }
                out.push(ProgramUnit::Module(m));
            }
            ProgramUnit::BlockData(b) => out.push(ProgramUnit::BlockData(b)),
        }
    }
    out
}

fn split_all(subs: Vec<Subprogram>, errors: &mut Vec<FortranError>) -> Vec<Subprogram> {
    let mut out = Vec::with_capacity(subs.len());
    for s in subs {
        refuse_internal(&s.contains, errors);
        if s.is_module_proc || s.is_separate_module_proc {
            refuse(&s.body, "a separate module procedure", errors);
            out.push(s);
            continue;
        }
        for st in &s.body {
            for body in st.kind.bodies() {
                refuse(body, "an executable construct", errors);
            }
        }
        if s.body
            .iter()
            .any(|st| matches!(st.kind, StmtKind::Entry { .. }))
        {
            out.extend(split(s, errors));
        } else {
            out.push(s);
        }
    }
    out
}

/// Report each ENTRY statement in `stmts` and the bodies they nest, which `place` holds.
fn refuse(stmts: &[Stmt], place: &str, errors: &mut Vec<FortranError>) {
    for st in stmts {
        if matches!(st.kind, StmtKind::Entry { .. }) {
            let msg = format!("an ENTRY statement cannot appear in {place}");
            errors.push(FortranError::new(Phase::Parse, st.span, msg));
        }
        for body in st.kind.bodies() {
            refuse(body, place, errors);
        }
    }
}

fn refuse_internal(subs: &[Subprogram], errors: &mut Vec<FortranError>) {
    for s in subs {
        refuse(&s.body, "an internal subprogram", errors);
        refuse_internal(&s.contains, errors);
    }
}

/// One procedure the subprogram defines.
struct Proc {
    name: String,
    params: Vec<DummyParam>,
    result: Option<String>,
    bind_c: Option<Option<String>>,
    span: Span,
}

fn split(s: Subprogram, errors: &mut Vec<FortranError>) -> Vec<Subprogram> {
    let is_function = s.kind == SubprogramKind::Function;
    let mut procs = alloc::vec![Proc {
        name: s.name.clone(),
        params: s.params.clone(),
        result: s.result_name.clone(),
        bind_c: s.bind_c.clone(),
        span: s.span,
    }];
    for st in &s.body {
        let StmtKind::Entry {
            name,
            params,
            result_name,
            bind_c,
        } = &st.kind
        else {
            continue;
        };
        let err = |msg: String| FortranError::new(Phase::Parse, st.span, msg);
        if procs
            .iter()
            .any(|p| &p.name == name || p.result.as_ref() == Some(name))
        {
            errors.push(err(format!(
                "`{name}` already names a procedure of this subprogram"
            )));
        }
        if let Some(r) = result_name {
            if !is_function {
                errors.push(err(format!(
                    "ENTRY `{name}` in a subroutine cannot have RESULT"
                )));
            } else if r == name || procs.iter().any(|p| &p.name == r) {
                errors.push(err(format!(
                    "RESULT `{r}` of ENTRY `{name}` names a procedure"
                )));
            }
        }
        if is_function && params.iter().any(|p| matches!(p, DummyParam::AltReturn)) {
            errors.push(err(format!(
                "ENTRY `{name}` in a function cannot have an alternate return"
            )));
        }
        procs.push(Proc {
            name: name.clone(),
            params: params.clone(),
            result: result_name.clone(),
            bind_c: bind_c.clone(),
            span: st.span,
        });
    }
    let master = master_name(&s.name);
    let mut thunks: Vec<Subprogram> = procs
        .iter()
        .enumerate()
        .map(|(k, p)| Subprogram {
            kind: s.kind,
            name: p.name.clone(),
            params: p.params.clone(),
            return_type: if k == 0 { s.return_type.clone() } else { None },
            result_name: p.result.clone(),
            is_recursive: s.is_recursive,
            is_pure: s.is_pure,
            is_elemental: s.is_elemental,
            is_module_proc: false,
            is_separate_module_proc: false,
            bind_c: p.bind_c.clone(),
            uses: s.uses.clone(),
            decls: thunk_decls(&s.decls, p),
            body: Vec::new(),
            contains: Vec::new(),
            end_label: None,
            span: p.span,
            entry: Some(EntryRole::Thunk {
                master: master.clone(),
                selector: k as u32,
            }),
        })
        .collect();
    let max_alt = (procs.iter())
        .map(|p| {
            p.params
                .iter()
                .filter(|d| matches!(d, DummyParam::AltReturn))
                .count()
        })
        .max()
        .unwrap_or(0);
    let mut params = alloc::vec![DummyParam::AltReturn; max_alt];
    params.push(DummyParam::Name(String::from(SELECTOR)));
    for p in procs.iter().flat_map(|p| &p.params) {
        if let DummyParam::Name(n) = p
            && !params
                .iter()
                .any(|q| matches!(q, DummyParam::Name(m) if m == n))
        {
            params.push(DummyParam::Name(n.clone()));
        }
    }
    let results = if is_function {
        (procs.iter())
            .map(|p| p.result.clone().unwrap_or_else(|| p.name.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let mut decls = s.decls;
    decls.push(DeclStmt::TypeDecl {
        ty: TypeSpec::Integer { kind: None },
        attrs: alloc::vec![AttrSpec::Value],
        entities: alloc::vec![EntityDecl {
            name: String::from(SELECTOR),
            dims: Vec::new(),
            char_len: None,
            init: None,
            span: s.span,
        }],
        span: s.span,
    });
    let mut out = alloc::vec![Subprogram {
        kind: s.kind,
        name: master,
        params,
        return_type: s.return_type,
        result_name: results.first().cloned(),
        bind_c: None,
        decls,
        entry: Some(EntryRole::Master {
            names: procs.into_iter().map(|p| p.name).collect(),
            results,
        }),
        ..s
    }];
    out.append(&mut thunks);
    out
}

/// The declarations a thunk keeps: the scoping rules, constants, types, and interfaces,
/// with the entities its dummies and result need, closed over the names their bounds,
/// lengths, and kinds read and the COMMON blocks holding any of them.
fn thunk_decls(decls: &[DeclStmt], p: &Proc) -> Vec<DeclStmt> {
    let mut needed: BTreeSet<String> = (p.params.iter())
        .filter_map(|d| match d {
            DummyParam::Name(n) => Some(n.clone()),
            DummyParam::AltReturn => None,
        })
        .chain(Some(p.result.clone().unwrap_or_else(|| p.name.clone())))
        .collect();
    for d in decls {
        if let DeclStmt::Parameter { items, .. } = d {
            needed.extend(items.iter().map(|(n, _)| n.clone()));
        }
    }
    loop {
        let before = needed.len();
        for d in decls {
            spec_names(d, &mut needed);
        }
        if needed.len() == before {
            break;
        }
    }
    decls.iter().filter_map(|d| keep_decl(d, &needed)).collect()
}

/// Add to `needed` what the entities of `d` that `needed` holds read, and the members of
/// a COMMON block that holds one of them.
fn spec_names(d: &DeclStmt, needed: &mut BTreeSet<String>) {
    let mut found = BTreeSet::new();
    match d {
        DeclStmt::TypeDecl {
            ty,
            attrs,
            entities,
            ..
        }
        | DeclStmt::Procedure {
            ret_type: Some(ty),
            attrs,
            entities,
            ..
        } => {
            if entities.iter().any(|e| needed.contains(&e.name)) {
                type_spec_names(ty, &mut found);
                attrs_names(attrs, &mut found);
            }
            for e in entities.iter().filter(|e| needed.contains(&e.name)) {
                dims_names(&e.dims, &mut found);
                if let Some(CharLenSpec::Expr(x)) = &e.char_len {
                    expr_names(x, &mut found);
                }
            }
        }
        DeclStmt::Dimension { items, .. }
        | DeclStmt::Allocatable { items, .. }
        | DeclStmt::Pointer { items, .. }
        | DeclStmt::Target { items, .. } => {
            for (_, dims) in items.iter().filter(|(n, _)| needed.contains(n)) {
                dims_names(dims, &mut found);
            }
        }
        DeclStmt::Common { blocks, .. } => {
            for b in blocks
                .iter()
                .filter(|b| b.items.iter().any(|(n, _)| needed.contains(n)))
            {
                for (n, dims) in &b.items {
                    found.insert(n.clone());
                    dims_names(dims, &mut found);
                }
            }
        }
        _ => {}
    }
    needed.extend(found);
}

fn keep_decl(d: &DeclStmt, needed: &BTreeSet<String>) -> Option<DeclStmt> {
    let mut d = d.clone();
    let keep = |n: &String| needed.contains(n);
    match &mut d {
        DeclStmt::TypeDecl {
            attrs, entities, ..
        } => {
            if !attrs.iter().any(|a| matches!(a, AttrSpec::Parameter)) {
                entities.retain(|e| keep(&e.name));
            }
            if entities.is_empty() {
                return None;
            }
        }
        DeclStmt::Procedure { entities, .. } => {
            entities.retain(|e| keep(&e.name));
            if entities.is_empty() {
                return None;
            }
        }
        DeclStmt::Dimension { items, .. }
        | DeclStmt::Allocatable { items, .. }
        | DeclStmt::Pointer { items, .. }
        | DeclStmt::Target { items, .. } => {
            items.retain(|(n, _)| keep(n));
            if items.is_empty() {
                return None;
            }
        }
        DeclStmt::External { names, .. }
        | DeclStmt::Intent { names, .. }
        | DeclStmt::Optional { names, .. }
        | DeclStmt::Value { names, .. } => {
            names.retain(|n| keep(n));
            if names.is_empty() {
                return None;
            }
        }
        DeclStmt::Common { blocks, .. } => {
            blocks.retain(|b| b.items.iter().any(|(n, _)| keep(n)));
            if blocks.is_empty() {
                return None;
            }
        }
        DeclStmt::ImplicitNone { .. }
        | DeclStmt::Implicit { .. }
        | DeclStmt::Parameter { .. }
        | DeclStmt::TypeDef(_)
        | DeclStmt::Interface(_)
        | DeclStmt::Import { .. } => {}
        DeclStmt::Equivalence { .. }
        | DeclStmt::Data { .. }
        | DeclStmt::Save { .. }
        | DeclStmt::Intrinsic { .. }
        | DeclStmt::Access { .. }
        | DeclStmt::Namelist { .. }
        | DeclStmt::Format { .. } => return None,
    }
    Some(d)
}

fn type_spec_names(ty: &TypeSpec, out: &mut BTreeSet<String>) {
    match ty {
        TypeSpec::Integer { kind }
        | TypeSpec::Real { kind }
        | TypeSpec::Complex { kind, .. }
        | TypeSpec::Logical { kind } => kind.iter().for_each(|k| expr_names(k, out)),
        TypeSpec::Character { len, kind } => {
            kind.iter().for_each(|k| expr_names(k, out));
            if let Some(CharLenSpec::Expr(x)) = len {
                expr_names(x, out);
            }
        }
        TypeSpec::Derived(n) => {
            out.insert(n.clone());
        }
        TypeSpec::DoublePrecision | TypeSpec::DoubleComplex => {}
    }
}

fn attrs_names(attrs: &[AttrSpec], out: &mut BTreeSet<String>) {
    for a in attrs {
        if let AttrSpec::Dimension(dims) = a {
            dims_names(dims, out);
        }
    }
}

fn dims_names(dims: &[DimSpec], out: &mut BTreeSet<String>) {
    for d in dims {
        match d {
            DimSpec::Explicit { lower, upper } => {
                lower
                    .iter()
                    .chain(Some(upper))
                    .for_each(|x| expr_names(x, out));
            }
            DimSpec::AssumedSize { lower } | DimSpec::Deferred { lower } => {
                lower.iter().for_each(|x| expr_names(x, out));
            }
            DimSpec::AssumedRank => {}
        }
    }
}

fn expr_names(e: &Expr, out: &mut BTreeSet<String>) {
    match &e.kind {
        ExprKind::Var(n) => {
            out.insert(n.clone());
        }
        ExprKind::CallOrIndex { base, args } => {
            expr_names(base, out);
            for a in args {
                match a {
                    CallArg::Value { expr, .. } => expr_names(expr, out),
                    CallArg::Triplet { start, end, stride } => {
                        for x in [start, end, stride].into_iter().flatten() {
                            expr_names(x, out);
                        }
                    }
                    CallArg::AltReturn(_) => {}
                }
            }
        }
        ExprKind::Member { base, .. }
        | ExprKind::Unary { expr: base, .. }
        | ExprKind::Paren(base) => expr_names(base, out),
        ExprKind::Substring { base, start, end } => {
            expr_names(base, out);
            start
                .iter()
                .chain(end.iter())
                .for_each(|x| expr_names(x, out));
        }
        ExprKind::Binary { lhs, rhs, .. } | ExprKind::ComplexLit { re: lhs, im: rhs } => {
            expr_names(lhs, out);
            expr_names(rhs, out);
        }
        ExprKind::ArrayCtor { items, .. } => ctor_names(items, out),
        ExprKind::IntLit { .. }
        | ExprKind::RealLit { .. }
        | ExprKind::BozLit { .. }
        | ExprKind::StringLit { .. }
        | ExprKind::LogicalLit { .. } => {}
    }
}

fn ctor_names(items: &[ArrayCtorItem], out: &mut BTreeSet<String>) {
    for it in items {
        match it {
            ArrayCtorItem::Expr(x) => expr_names(x, out),
            ArrayCtorItem::ImpliedDo {
                items,
                start,
                end,
                step,
                ..
            } => {
                ctor_names(items, out);
                [start, end]
                    .into_iter()
                    .chain(step.iter())
                    .for_each(|x| expr_names(x, out));
            }
        }
    }
}
