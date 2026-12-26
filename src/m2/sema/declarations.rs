//! Declaration order, type dependencies and procedure signatures.

use super::{
    BTreeMap, BTreeSet, Callee, CaseLabel, CompilationUnit, ConstVal, ConstructorElement, DeclId,
    DeclKind, DefBindingMode, ErrorKind, ExprId, ExprKind, FieldList, FormalType, GlobalVar,
    LocalId, LocalModule, LocalVar, M2TypeId, M2TypeKind, ParamId, ParamSig, ParamVar, ProcBody,
    ProcCtx, ProcDecl, ProcHeading, ProcId, ProcSig, Selector, Sema, Span, StaticLinkSource,
    String, Sym, TypeId, TypeKind, TypedProc, TypedStmt, TypedStmtKind, Vec, format, import_names,
};

/// Visit ready declarations in source order, leaving a nonzero count on
/// declarations that depend on a cycle or an unavailable name.
fn dependency_order<'a>(
    waiting: &'a mut [usize],
    dependents: &'a [Vec<usize>],
) -> impl Iterator<Item = usize> + 'a {
    use alloc::collections::BinaryHeap;
    use core::cmp::Reverse;
    let mut ready: BinaryHeap<_> = (0..waiting.len())
        .filter(|&i| waiting[i] == 0)
        .map(Reverse)
        .collect();
    core::iter::from_fn(move || {
        let Reverse(i) = ready.pop()?;
        for &k in &dependents[i] {
            waiting[k] -= 1;
            if waiting[k] == 0 {
                ready.push(Reverse(k));
            }
        }
        Some(i)
    })
}

impl Sema {
    pub(super) fn register_decl_headers(
        &mut self,
        unit: &CompilationUnit,
        decls: &[DeclId],
        is_def: bool,
        declared: &mut Vec<String>,
    ) {
        for &did in decls {
            match &unit.decl(did).kind {
                DeclKind::Type(td) => {
                    let already_opaque = self
                        .scopes
                        .last()
                        .and_then(|s| s.get(&td.name.name))
                        .and_then(|s| match s {
                            Sym::Type(tid) => match &self.types.get(*tid).kind {
                                M2TypeKind::Opaque { concrete: None, .. } => Some(*tid),
                                _ => None,
                            },
                            _ => None,
                        });
                    if already_opaque.is_some() {
                        continue;
                    }
                    let tid = if td.ty.is_none() && is_def {
                        let mod_name = self.prefix_stack.last().cloned().unwrap_or_default();
                        let pw = self.types.ptr_width;
                        let (size, align) = if self.types.extended_opaque {
                            *self
                                .opaque_layouts
                                .entry((mod_name.clone(), td.name.name.clone()))
                                .or_insert((pw, pw))
                        } else {
                            (pw, pw)
                        };
                        let tid = self.types.add(
                            M2TypeKind::Opaque {
                                module: mod_name,
                                name: td.name.name.clone(),
                                concrete: None,
                            },
                            size,
                            align,
                        );
                        if self.types.extended_opaque {
                            self.opaque_decls.push((tid, td.name.span));
                        }
                        tid
                    } else {
                        self.types.add(M2TypeKind::ForwardPlaceholder, 0, 1)
                    };
                    declared.push(td.name.name.clone());
                    self.define(td.name.name.clone(), Sym::Type(tid), td.name.span);
                }
                DeclKind::Const(cd) if is_def => declared.push(cd.name.name.clone()),
                DeclKind::Var(vd) if is_def => {
                    for spec in &vd.vars {
                        declared.push(spec.name.name.clone());
                    }
                }
                DeclKind::Proc(pd) if is_def => declared.push(pd.heading.name.name.clone()),
                _ => {}
            }
        }
    }

    fn type_uses_pending(
        unit: &CompilationUnit,
        id: TypeId,
        pending_types: &BTreeSet<String>,
        pending_values: &BTreeSet<String>,
    ) -> bool {
        Self::visit_type_names(unit, id, &mut |n, type_only| {
            pending_types.contains(n) || (!type_only && pending_values.contains(n))
        })
    }

    /// Visit the names an expression reads, `f(name, type_only)` with
    /// `type_only` set where only a type may stand; true once `f` is.
    fn visit_expr_names(
        unit: &CompilationUnit,
        id: ExprId,
        f: &mut dyn FnMut(&str, bool) -> bool,
    ) -> bool {
        match &unit.expr(id).kind {
            ExprKind::Int { .. }
            | ExprKind::Real(_)
            | ExprKind::Char(_)
            | ExprKind::String { .. } => false,
            ExprKind::RealProperty { ty, .. } => ty.parts.len() == 1 && f(&ty.parts[0].name, true),
            ExprKind::Paren(e) | ExprKind::Unary { operand: e, .. } => {
                Self::visit_expr_names(unit, *e, f)
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                Self::visit_expr_names(unit, *lhs, f) || Self::visit_expr_names(unit, *rhs, f)
            }
            ExprKind::Designator(d) => {
                f(&d.base.name, false)
                    || d.selectors.iter().any(|s| match s {
                        Selector::Index { indices, .. } => {
                            indices.iter().any(|&e| Self::visit_expr_names(unit, e, f))
                        }
                        _ => false,
                    })
            }
            ExprKind::Call { callee, args } => {
                f(&callee.base.name, false)
                    || args.iter().any(|&a| Self::visit_expr_names(unit, a, f))
            }
            ExprKind::Constructor { ty, elements } => {
                ty.as_ref()
                    .is_some_and(|q| q.parts.len() == 1 && f(&q.parts[0].name, true))
                    || elements.iter().any(|el| match el {
                        ConstructorElement::Single(e) => Self::visit_expr_names(unit, *e, f),
                        ConstructorElement::Range { low, high, .. } => {
                            Self::visit_expr_names(unit, *low, f)
                                || Self::visit_expr_names(unit, *high, f)
                        }
                        ConstructorElement::Repeated { value, count, .. } => {
                            Self::visit_expr_names(unit, *value, f)
                                || Self::visit_expr_names(unit, *count, f)
                        }
                    })
            }
            ExprKind::OpenArrayCtor { elem_ty, elements } => {
                (elem_ty.parts.len() == 1 && f(&elem_ty.parts[0].name, true))
                    || elements.iter().any(|el| match el {
                        ConstructorElement::Single(e) => Self::visit_expr_names(unit, *e, f),
                        ConstructorElement::Range { low, high, .. } => {
                            Self::visit_expr_names(unit, *low, f)
                                || Self::visit_expr_names(unit, *high, f)
                        }
                        ConstructorElement::Repeated { value, count, .. } => {
                            Self::visit_expr_names(unit, *value, f)
                                || Self::visit_expr_names(unit, *count, f)
                        }
                    })
            }
        }
    }

    fn visit_fields_names(
        unit: &CompilationUnit,
        fields: &[FieldList],
        f: &mut dyn FnMut(&str, bool) -> bool,
    ) -> bool {
        fields.iter().any(|fl| match fl {
            FieldList::Fixed { ty, .. } => Self::visit_type_names(unit, *ty, f),
            FieldList::Variant {
                tag_type,
                variants,
                else_fields,
                ..
            } => {
                (tag_type.parts.len() == 1 && f(&tag_type.parts[0].name, true))
                    || variants.iter().any(|v| {
                        v.labels.iter().any(|l| match l {
                            CaseLabel::Single(e) => Self::visit_expr_names(unit, *e, f),
                            CaseLabel::Range { low, high, .. } => {
                                Self::visit_expr_names(unit, *low, f)
                                    || Self::visit_expr_names(unit, *high, f)
                            }
                        }) || Self::visit_fields_names(unit, &v.fields, f)
                    })
                    || else_fields
                        .as_ref()
                        .is_some_and(|ef| Self::visit_fields_names(unit, ef, f))
            }
        })
    }

    /// [`Self::visit_expr_names`] for a type; a name behind POINTER TO is
    /// not read, as a pointer may name a type declared after it.
    fn visit_type_names(
        unit: &CompilationUnit,
        id: TypeId,
        f: &mut dyn FnMut(&str, bool) -> bool,
    ) -> bool {
        match &unit.ty(id).kind {
            TypeKind::Pointer { .. } | TypeKind::Enum(_) => false,
            TypeKind::Named(q) => q.parts.len() == 1 && f(&q.parts[0].name, true),
            TypeKind::Subrange { base, low, high } => {
                base.as_ref()
                    .is_some_and(|q| q.parts.len() == 1 && f(&q.parts[0].name, true))
                    || Self::visit_expr_names(unit, *low, f)
                    || Self::visit_expr_names(unit, *high, f)
            }
            TypeKind::Array { indices, elem } => {
                indices.iter().any(|&i| Self::visit_type_names(unit, i, f))
                    || Self::visit_type_names(unit, *elem, f)
            }
            TypeKind::Set { base, .. } => Self::visit_type_names(unit, *base, f),
            TypeKind::Record {
                fields,
                default_align,
            } => {
                Self::visit_fields_names(unit, fields, f)
                    || default_align.is_some_and(|a| Self::visit_expr_names(unit, a, f))
            }
            TypeKind::Aligned { inner, align } => {
                Self::visit_type_names(unit, *inner, f) || Self::visit_expr_names(unit, *align, f)
            }
            TypeKind::Procedure {
                params,
                return_type,
                ..
            } => {
                params
                    .iter()
                    .any(|p| p.ty.base.parts.len() == 1 && f(&p.ty.base.parts[0].name, true))
                    || return_type
                        .as_ref()
                        .is_some_and(|q| q.parts.len() == 1 && f(&q.parts[0].name, true))
            }
        }
    }

    fn resolve_one_type_decl(
        &mut self,
        unit: &CompilationUnit,
        td: &super::super::ast::TypeDecl,
        is_def: bool,
    ) -> Option<(M2TypeId, Span)> {
        let ast_ty = td.ty?;
        let tid = match self.scopes.last().and_then(|s| s.get(&td.name.name)) {
            Some(Sym::Type(tid)) => *tid,
            _ => return None,
        };
        let resolved = self.resolve_type(unit, ast_ty);
        let is_opaque = matches!(self.types.get(tid).kind, M2TypeKind::Opaque { .. });
        if is_opaque {
            let implemented = self
                .types
                .get(self.types.resolve_opaque(resolved))
                .kind
                .clone();
            if !self.types.extended_opaque
                && !matches!(
                    implemented,
                    M2TypeKind::Pointer { .. }
                        | M2TypeKind::Address
                        | M2TypeKind::Opaque { .. }
                        | M2TypeKind::Error
                )
            {
                self.error(
                    ErrorKind::Type,
                    td.name.span,
                    format!(
                        "opaque type '{}' must be implemented by a pointer type or ADDRESS",
                        td.name.name
                    ),
                );
            }
            if let M2TypeKind::Opaque { concrete, .. } = &mut self.types.get_mut(tid).kind {
                *concrete = Some(resolved);
            }
            self.types.set_name(resolved, td.name.name.clone());
            let sz = self.types.get(resolved).size;
            let al = self.types.get(resolved).align;
            self.types.get_mut(tid).size = sz;
            self.types.get_mut(tid).align = al;
            self.layout_done.clear();
        } else if matches!(unit.ty(ast_ty).kind, TypeKind::Named(_)) && resolved != tid
            || resolved == self.types.ty_error
        {
            let sz = self.types.get(resolved).size;
            let al = self.types.get(resolved).align;
            self.types.get_mut(tid).kind = M2TypeKind::Alias(resolved);
            self.types.get_mut(tid).size = sz;
            self.types.get_mut(tid).align = al;
            self.layout_done.clear();
            if let Some(top) = self.scopes.last_mut() {
                top.insert(td.name.name.clone(), Sym::Type(resolved));
            }
            let target_enum = self.types.resolve_opaque(resolved);
            if is_def
                && let M2TypeKind::Enum { variants, .. } = self.types.get(target_enum).kind.clone()
                && let Some(top) = self.scopes.last_mut()
            {
                for (idx, vname) in variants.iter().enumerate() {
                    top.entry(vname.clone())
                        .or_insert(Sym::constant(ConstVal::Int(idx as i128), target_enum));
                }
            }
        } else {
            let target = self.types.get(resolved).clone();
            *self.types.get_mut(tid) = target;
            self.types.copy_align_request(resolved, tid);
            if self.unhosted.contains(&resolved) {
                self.unhosted.insert(tid);
            }
            self.types.set_name(tid, td.name.name.clone());
            if let M2TypeKind::Enum { variants, .. } = self.types.get(tid).kind.clone() {
                for vname in &variants {
                    if let Some(Sym::Const { ty, .. }) =
                        self.scopes.last_mut().and_then(|s| s.get_mut(vname))
                        && *ty == resolved
                    {
                        *ty = tid;
                    }
                }
            }
        }
        Some((tid, td.name.span))
    }

    pub(super) fn resolve_decl_types_and_sigs(
        &mut self,
        unit: &CompilationUnit,
        decls: &[DeclId],
        is_def: bool,
        exported: bool,
        def_items: Option<&BTreeMap<String, Sym>>,
    ) {
        let mut defined_tids = Vec::new();
        let mut type_decls: Vec<(DeclId, bool)> = Vec::new();
        let mut const_decls: Vec<(DeclId, bool)> = Vec::new();
        let mut proc_consts: Vec<DeclId> = Vec::new();
        let mut pending_types: BTreeSet<String> = BTreeSet::new();
        let mut pending_values: BTreeSet<String> = BTreeSet::new();
        let mut local_proc_names: BTreeSet<String> = BTreeSet::new();
        let mut local_mods = Vec::new();
        let mut local_mod_names = BTreeMap::new();

        for &did in decls {
            match &unit.decl(did).kind {
                DeclKind::Proc(pd) => {
                    local_proc_names.insert(pd.heading.name.name.clone());
                    pending_values.insert(pd.heading.name.name.clone());
                }
                DeclKind::Var(vd) => {
                    pending_values.extend(vd.vars.iter().map(|v| v.name.name.clone()));
                }
                DeclKind::LocalModule(lm) => {
                    let i = local_mods.len();
                    local_mods.push(lm);
                    if let Some(exp) = &lm.export {
                        local_mod_names.entry(lm.name.name.as_str()).or_insert(i);
                        if !exp.qualified {
                            let exported: BTreeSet<_> =
                                exp.names.iter().map(|n| n.name.as_str()).collect();
                            for &name in &exported {
                                local_mod_names.entry(name).or_insert(i);
                            }
                            // An unqualified enum export brings its members
                            // into the enclosing scope too (check_local_module).
                            for &id in &lm.block.decls {
                                if let DeclKind::Type(td) = &unit.decl(id).kind
                                    && let Some(ty) = td.ty
                                    && let TypeKind::Enum(members) = &unit.ty(ty).kind
                                    && exported.contains(td.name.name.as_str())
                                {
                                    for member in members {
                                        local_mod_names.entry(member.name.as_str()).or_insert(i);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        pending_types.extend(local_mod_names.keys().copied().map(String::from));

        for &did in decls {
            match &unit.decl(did).kind {
                DeclKind::Type(td) if td.ty.is_some() => {
                    pending_types.insert(td.name.name.clone());
                    type_decls.push((did, false));
                }
                DeclKind::Const(cd) => {
                    let is_proc_alias = match &unit.expr(cd.value).kind {
                        ExprKind::Designator(d) => {
                            (d.selectors.is_empty() && local_proc_names.contains(&d.base.name))
                                || matches!(
                                    d.clone()
                                        .into_qual_ident()
                                        .ok()
                                        .and_then(|q| self.lookup_qual_silent(&q)),
                                    Some(Sym::Proc(_) | Sym::Foreign { .. } | Sym::Extern(_))
                                )
                        }
                        _ => false,
                    };
                    pending_values.insert(cd.name.name.clone());
                    if is_proc_alias {
                        proc_consts.push(did);
                    } else {
                        const_decls.push((did, false));
                    }
                }
                _ => {}
            }
        }

        let prev_defer_ptrs = self.defer_inline_pointers;
        let saved_ptr_targets = core::mem::take(&mut self.deferred_ptr_targets);
        self.defer_inline_pointers = true;

        // Pass 0: resolve enumeration TYPE declarations first so their variant
        // constants are visible to all other CONST and TYPE declarations.
        for (did, done) in &mut type_decls {
            if let DeclKind::Type(td) = &unit.decl(*did).kind
                && let Some(ast_ty) = td.ty
                && matches!(unit.ty(ast_ty).kind, TypeKind::Enum(_))
            {
                if let Some(pair) = self.resolve_one_type_decl(unit, td, is_def) {
                    defined_tids.push(pair);
                }
                pending_types.remove(&td.name.name);
                *done = true;
            }
        }

        // Resolve TYPE and CONST declarations in dependency order (supporting
        // out-of-order TYPE/CONST/VAR within a block).
        self.resolve_types_and_consts_in_order(
            unit,
            &mut type_decls,
            &mut const_decls,
            &mut pending_types,
            &mut pending_values,
            &mut defined_tids,
            is_def,
        );

        let in_proc = self.proc_stack.last().map(|p| p.id);
        let mut done_vars: BTreeSet<u32> = BTreeSet::new();
        let mut done_procs: BTreeSet<u32> = BTreeSet::new();

        if !local_mods.is_empty() || const_decls.iter().any(|(_, done)| !done) {
            // A constant may inspect a variable's type or name a procedure
            // inside a constructor. Bind those names before checking it, as
            // for imports of the enclosing scope by local modules.
            for &did in decls {
                if let DeclKind::Var(vd) = &unit.decl(did).kind
                    && !Self::type_uses_pending(unit, vd.ty, &pending_types, &pending_values)
                {
                    self.register_var_decl(unit, vd, in_proc, exported);
                    for v in &vd.vars {
                        pending_values.remove(&v.name.name);
                    }
                    done_vars.insert(did.0);
                }
            }
            for &did in decls {
                if let DeclKind::Proc(pd) = &unit.decl(did).kind {
                    let uses_pend = pd
                        .heading
                        .params
                        .iter()
                        .any(|sec| pending_types.contains(&sec.ty.base.parts[0].name))
                        || pd
                            .heading
                            .return_type
                            .as_ref()
                            .is_some_and(|r| pending_types.contains(&r.parts[0].name));
                    if !uses_pend {
                        self.register_proc_heading(unit, pd, is_def, exported, def_items);
                        pending_values.remove(&pd.heading.name.name);
                        done_procs.insert(did.0);
                    }
                }
            }
            self.check_local_modules(unit, &local_mods, &local_mod_names);
            for &name in local_mod_names.keys() {
                pending_types.remove(name);
            }
            self.resolve_types_and_consts_in_order(
                unit,
                &mut type_decls,
                &mut const_decls,
                &mut pending_types,
                &mut pending_values,
                &mut defined_tids,
                is_def,
            );
        }

        // Resolve any remaining cyclic or unresolved TYPE declarations, so
        // their layout and diagnostics have a type to name.
        for (did, done) in &mut type_decls {
            if !*done && let DeclKind::Type(td) = &unit.decl(*did).kind {
                if let Some(pair) = self.resolve_one_type_decl(unit, td, is_def) {
                    defined_tids.push(pair);
                }
                pending_types.remove(&td.name.name);
                *done = true;
            }
        }

        // Now resolve deferred inline POINTER TO <anonymous type> pointees
        // (allowing e.g. `List = POINTER TO RECORD ... sub ... END; sub = [3..9];`).
        self.defer_inline_pointers = false;
        while !self.deferred_ptr_targets.is_empty() {
            let batch = core::mem::take(&mut self.deferred_ptr_targets);
            for (placeholder, ast_ty, pspan) in batch {
                let resolved = self.resolve_type(unit, ast_ty);
                let target = self.types.get(resolved).clone();
                *self.types.get_mut(placeholder) = target;
                self.layout_done.clear();
                defined_tids.push((placeholder, pspan));
            }
        }
        self.defer_inline_pointers = prev_defer_ptrs;
        self.deferred_ptr_targets = saved_ptr_targets;

        for (tid, span) in defined_tids {
            let mut visiting = BTreeSet::new();
            self.compute_layout(tid, &mut visiting, span);
        }

        for &did in decls {
            if !done_vars.contains(&did.0)
                && let DeclKind::Var(vd) = &unit.decl(did).kind
            {
                self.register_var_decl(unit, vd, in_proc, exported);
            }
        }

        for &did in decls {
            if !done_procs.contains(&did.0)
                && let DeclKind::Proc(pd) = &unit.decl(did).kind
            {
                self.register_proc_heading(unit, pd, is_def, exported, def_items);
            }
        }
        for did in proc_consts {
            if let DeclKind::Const(cd) = &unit.decl(did).kind
                && let ExprKind::Designator(d) = &unit.expr(cd.value).kind
                && let Ok(q) = d.clone().into_qual_ident()
                && let Some(sym @ (Sym::Proc(_) | Sym::Foreign { .. } | Sym::Extern(_))) =
                    self.lookup_qual(&q)
            {
                self.define(cd.name.name.clone(), sym, cd.name.span);
            }
        }
        for (did, done) in const_decls {
            if !done && let DeclKind::Const(cd) = &unit.decl(did).kind {
                let (val, ty) = self.const_value(unit, cd.value);
                self.define(cd.name.name.clone(), Sym::constant(val, ty), cd.name.span);
            }
        }
    }

    /// A local module may import a later sibling or one of its unqualified
    /// exports. Resolve these names before checking the importing module,
    /// but keep each module's nested initializers and finalizers in place.
    fn check_local_modules(
        &mut self,
        unit: &CompilationUnit,
        modules: &[&LocalModule],
        providers: &BTreeMap<&str, usize>,
    ) {
        if modules.len() < 2 {
            for m in modules {
                self.check_local_module(unit, m);
            }
            return;
        }
        let mut waiting = alloc::vec![0usize; modules.len()];
        let mut dependents = alloc::vec![Vec::new(); modules.len()];
        for (i, m) in modules.iter().enumerate() {
            for name in import_names(&m.imports) {
                if let Some(&j) = providers.get(name)
                    && j != i
                {
                    waiting[i] += 1;
                    dependents[j].push(i);
                }
            }
        }
        let mut order: Vec<_> = dependency_order(&mut waiting, &dependents).collect();
        // Still check cyclic imports, so missing names get normal diagnostics.
        order.extend((0..modules.len()).filter(|&i| waiting[i] != 0));
        let mut bodies = alloc::vec![(Vec::new(), Vec::new()); modules.len()];
        for i in order {
            let init = self.init_procs.len();
            let fini = self.finally_procs.len();
            self.check_local_module(unit, modules[i]);
            bodies[i] = (
                self.init_procs.split_off(init),
                self.finally_procs.split_off(fini),
            );
        }
        for (init, fini) in bodies {
            self.init_procs.extend(init);
            self.finally_procs.extend(fini);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_types_and_consts_in_order(
        &mut self,
        unit: &CompilationUnit,
        type_decls: &mut [(DeclId, bool)],
        const_decls: &mut [(DeclId, bool)],
        pending_types: &mut BTreeSet<String>,
        pending_values: &mut BTreeSet<String>,
        defined_tids: &mut Vec<(M2TypeId, Span)>,
        is_def: bool,
    ) {
        // Each declaration waits for the pending declarations whose names it
        // reads (Kahn's algorithm); one naming a pending name no declaration
        // here supplies, or caught in a cycle, stays unresolved as before.
        let declared_type = |did: DeclId| match &unit.decl(did).kind {
            DeclKind::Type(td) => td.ty.is_some(),
            _ => false,
        };
        let mut order: Vec<(DeclId, bool, usize)> = Vec::new();
        for (slot, d) in type_decls.iter().enumerate() {
            if !d.1 && declared_type(d.0) {
                order.push((d.0, true, slot));
            }
        }
        for (slot, d) in const_decls.iter().enumerate() {
            if !d.1 {
                order.push((d.0, false, slot));
            }
        }
        order.sort_by_key(|d| d.0.0);
        let name_of = |did: DeclId| match &unit.decl(did).kind {
            DeclKind::Type(td) => td.name.name.as_str(),
            DeclKind::Const(cd) => cd.name.name.as_str(),
            _ => "",
        };
        let mut index: BTreeMap<&str, usize> = BTreeMap::new();
        for (i, &(did, _, _)) in order.iter().enumerate() {
            index.entry(name_of(did)).or_insert(i);
        }
        let mut waiting = alloc::vec![0usize; order.len()];
        let mut dependents: Vec<Vec<usize>> = alloc::vec![Vec::new(); order.len()];
        for (i, &(did, is_type, _)) in order.iter().enumerate() {
            let mut used: BTreeSet<String> = BTreeSet::new();
            let mut note = |n: &str, type_only: bool| {
                if pending_types.contains(n) || (!type_only && pending_values.contains(n)) {
                    used.insert(String::from(n));
                }
                false
            };
            match &unit.decl(did).kind {
                DeclKind::Type(td) if is_type => {
                    if let Some(t) = td.ty {
                        Self::visit_type_names(unit, t, &mut note);
                    }
                }
                DeclKind::Const(cd) => {
                    Self::visit_expr_names(unit, cd.value, &mut note);
                }
                _ => {}
            }
            for n in &used {
                match index.get(n.as_str()) {
                    Some(&j) => {
                        waiting[i] += 1;
                        dependents[j].push(i);
                    }
                    None => waiting[i] += 1,
                }
            }
        }
        for i in dependency_order(&mut waiting, &dependents) {
            let (did, _, slot) = order[i];
            match &unit.decl(did).kind {
                DeclKind::Type(td) => {
                    if let Some(pair) = self.resolve_one_type_decl(unit, td, is_def) {
                        let mut visiting = BTreeSet::new();
                        self.compute_layout(pair.0, &mut visiting, pair.1);
                        defined_tids.push(pair);
                    }
                    pending_types.remove(&td.name.name);
                    type_decls[slot].1 = true;
                }
                DeclKind::Const(cd) => {
                    let (val, ty) = self.const_value(unit, cd.value);
                    self.define(cd.name.name.clone(), Sym::constant(val, ty), cd.name.span);
                    pending_values.remove(&cd.name.name);
                    const_decls[slot].1 = true;
                }
                _ => {}
            }
        }
    }

    fn register_var_decl(
        &mut self,
        unit: &CompilationUnit,
        vd: &super::super::ast::VarDecl,
        in_proc: Option<ProcId>,
        exported: bool,
    ) {
        let ty = self.resolve_storage_type(unit, vd.ty);
        let mut visiting = BTreeSet::new();
        self.compute_layout(ty, &mut visiting, vd.vars[0].span);
        for spec in &vd.vars {
            let address = spec.address.map(|a| {
                let (val, _) = self.const_value(unit, a);
                match val {
                    ConstVal::Int(n) if n >= 0 => n as u64,
                    _ => {
                        self.error(
                            ErrorKind::Semantic,
                            spec.span,
                            "variable address must be a non-negative integer constant",
                        );
                        0
                    }
                }
            });
            if let Some(pid) = in_proc {
                let lid = LocalId(self.procs[pid.index()].locals.len() as u32);
                self.procs[pid.index()].locals.push(LocalVar {
                    name: spec.name.name.clone(),
                    ty,
                    captured: false,
                    span: spec.span,
                    decl_line: Self::line_of(&unit.line_map, spec.name.span),
                });
                self.define(
                    spec.name.name.clone(),
                    Sym::Local {
                        proc: pid,
                        id: lid,
                        ty,
                    },
                    spec.span,
                );
            } else {
                let external = !matches!(self.def_binding_mode, DefBindingMode::Local { .. });
                let name = self.link_name(&spec.name.name, false);
                if self.def_binding_mode == DefBindingMode::ExternM2 {
                    self.defined_elsewhere.insert(name.clone());
                }
                let gid = self.alloc_global(GlobalVar {
                    name,
                    qualified_name: self.qualify(&spec.name.name),
                    ty,
                    exported,
                    external,
                    address,
                    span: spec.span,
                    decl_line: Self::line_of(&unit.line_map, spec.name.span),
                });
                self.define(
                    spec.name.name.clone(),
                    Sym::Global { id: gid, ty },
                    spec.span,
                );
            }
        }
    }

    fn register_proc_heading(
        &mut self,
        unit: &CompilationUnit,
        pd: &ProcDecl,
        is_def: bool,
        exported: bool,
        def_items: Option<&BTreeMap<String, Sym>>,
    ) {
        let sig = self.resolve_proc_sig(unit, &pd.heading);
        let written_default = self.param_default(unit, &pd.heading, &sig);
        let optional = pd.heading.params.last().is_some_and(|s| s.optional);
        let mut default_arg = written_default.clone().ok().flatten();
        let mut params = Vec::new();
        for sec in &pd.heading.params {
            let fty = self.resolve_formal_type(unit, &sec.ty);
            for n in &sec.names {
                params.push(ParamVar {
                    name: n.name.clone(),
                    ty: fty,
                    is_var: sec.is_var,
                    allow_nil: sec.allow_nil,
                    captured: false,
                    span: n.span,
                    decl_line: Self::line_of(&unit.line_map, n.span),
                });
            }
        }

        let declared_foreign = self.impl_of_foreign
            && self.proc_stack.is_empty()
            && def_items.is_some_and(|d| d.contains_key(&pd.heading.name.name));
        if declared_foreign {
            self.refuse_open_arrays_for_c(pd);
        }
        let symbol = self.link_name(&pd.heading.name.name, pd.heading.c_name || declared_foreign);
        if pd.heading.c_name && !self.proc_stack.is_empty() {
            self.error(
                ErrorKind::Semantic,
                pd.heading.span,
                format!(
                    "procedure '{}' carries the \"C\" language tag but is not declared at module level",
                    pd.heading.name.name
                ),
            );
        }
        let existing = self
            .scopes
            .last()
            .and_then(|s| s.get(&pd.heading.name.name))
            .cloned()
            .or_else(|| {
                def_items
                    .and_then(|d| d.get(&pd.heading.name.name))
                    .cloned()
            });

        if let Some(Sym::Proc(pid)) = existing {
            let (prev_defined, prev_sig) = {
                let prev = &self.procs[pid.index()];
                (
                    prev.defined,
                    ProcSig {
                        params: prev
                            .params
                            .iter()
                            .map(|p| ParamSig {
                                is_var: p.is_var,
                                allow_nil: p.allow_nil,
                                ty: p.ty,
                            })
                            .collect(),
                        return_type: prev.return_type,
                        optional_result: prev.optional_result,
                    },
                )
            };
            // An implementation may repeat the mark, `[x: T]`, without the
            // default its definition gives.
            let prev_default = self.procs[pid.index()].default_arg.clone();
            if optional && matches!(written_default, Ok(None)) {
                default_arg = prev_default.clone();
            }
            if !self.sigs_match(&prev_sig, &sig) {
                self.error(
                    ErrorKind::Type,
                    pd.heading.span,
                    format!(
                        "procedure '{}' signature does not match prior declaration",
                        pd.heading.name.name
                    ),
                );
            } else if prev_default != default_arg && written_default.is_ok() {
                self.error(
                    ErrorKind::Type,
                    pd.heading.span,
                    format!(
                        "procedure '{}' parameter default does not match prior declaration",
                        pd.heading.name.name
                    ),
                );
            }
            if self.procs[pid.index()].name != symbol {
                self.error(
                    ErrorKind::Semantic,
                    pd.heading.span,
                    format!(
                        "procedure '{}' carries the \"C\" language tag in only one of its declarations",
                        pd.heading.name.name
                    ),
                );
            }
            if matches!(pd.body, ProcBody::Defined(_)) {
                if prev_defined {
                    self.error(
                        ErrorKind::Semantic,
                        pd.heading.name.span,
                        format!(
                            "duplicate definition of procedure '{}'",
                            pd.heading.name.name
                        ),
                    );
                } else {
                    self.procs[pid.index()].params = params;
                    self.procs[pid.index()].return_type = sig.return_type;
                    self.procs[pid.index()].optional_result |= sig.optional_result;
                    self.procs[pid.index()].defined = true;
                    self.procs[pid.index()].module_priority = self.current_module_priority;
                }
            }
            return;
        }

        if optional && matches!(written_default, Ok(None)) {
            self.error(
                ErrorKind::Semantic,
                pd.heading.span,
                format!(
                    "the optional parameter of procedure '{}' has no default",
                    pd.heading.name.name
                ),
            );
        }
        if is_def && !matches!(self.def_binding_mode, DefBindingMode::Local { .. }) {
            let c_abi = pd.heading.c_name
                || matches!(self.def_binding_mode, DefBindingMode::ForeignC { .. });
            if !c_abi {
                self.defined_elsewhere.insert(symbol.clone());
            }
            self.define(
                pd.heading.name.name.clone(),
                Sym::Foreign {
                    symbol,
                    sig,
                    is_variadic: c_abi && pd.heading.is_variadic,
                    c_abi,
                    c_escapes: self.def_binding_mode
                        == DefBindingMode::ForeignC { c_escapes: true },
                    default_arg,
                },
                pd.heading.name.span,
            );
            return;
        }

        let parent = self.proc_stack.last().map(|p| p.id);
        let depth = self.proc_stack.last().map_or(0, |p| p.depth + 1);
        let defined = matches!(pd.body, ProcBody::Defined(_)) && !is_def;
        let pid = self.alloc_proc(TypedProc {
            id: ProcId(0),
            name: symbol,
            source_name: Some(pd.heading.name.name.clone()),
            params,
            return_type: sig.return_type,
            locals: Vec::new(),
            body: Vec::new(),
            except_body: None,
            defined,
            exported: exported || pd.heading.c_name,
            parent,
            depth,
            needs_static_link: false,
            has_capture_frame: false,
            is_main: false,
            module_priority: self.current_module_priority,
            span: pd.heading.span,
            optional_result: sig.optional_result,
            default_arg,
        });
        self.define(
            pd.heading.name.name.clone(),
            Sym::Proc(pid),
            pd.heading.name.span,
        );
    }

    /// The default written for a heading's optional last parameter, a
    /// constant of the parameter's type folded in the declaring scope;
    /// `Err` when it was refused.
    fn param_default(
        &mut self,
        unit: &CompilationUnit,
        h: &ProcHeading,
        sig: &ProcSig,
    ) -> Result<Option<ConstVal>, ()> {
        let (Some(sec), Some(ps)) = (h.params.last(), sig.params.last()) else {
            return Ok(None);
        };
        if sec.optional && sec.ty.open_array_dims > 0 {
            self.error(
                ErrorKind::Type,
                sec.span,
                "an optional parameter cannot be an open array",
            );
            return Err(());
        }
        let Some(id) = sec.default else {
            return Ok(None);
        };
        self.forming_constant += 1;
        let e = self.check_expr(unit, id, Some(ps.ty));
        let e = self.coerce(e, ps.ty);
        self.forming_constant -= 1;
        self.fold_required(&e).map(Some)
    }

    fn sigs_match(&self, a: &ProcSig, b: &ProcSig) -> bool {
        a.params.len() == b.params.len()
            && a.params
                .iter()
                .zip(&b.params)
                .all(|(x, y)| x.is_var == y.is_var && self.types.same_formal_type(x.ty, y.ty))
            && match (a.return_type, b.return_type) {
                (Some(ra), Some(rb)) => self.types.same_type(ra, rb),
                (None, None) => true,
                _ => false,
            }
    }

    fn resolve_proc_sig(&mut self, unit: &CompilationUnit, h: &ProcHeading) -> ProcSig {
        let mut params = Vec::new();
        for sec in &h.params {
            let ty = self.resolve_formal_type(unit, &sec.ty);
            for _ in &sec.names {
                params.push(ParamSig {
                    is_var: sec.is_var,
                    allow_nil: sec.allow_nil,
                    ty,
                });
            }
        }
        let return_type = h.return_type.as_ref().map(|q| self.resolve_named_type(q));
        ProcSig {
            params,
            return_type,
            optional_result: h.optional_return,
        }
    }

    pub(super) fn resolve_formal_type(
        &mut self,
        _unit: &CompilationUnit,
        ft: &FormalType,
    ) -> M2TypeId {
        let base = self.resolve_named_type(&ft.base);
        if ft.open_array_dims == 0 {
            base
        } else {
            let pw = self.types.ptr_width;
            self.types.add(
                M2TypeKind::OpenArray {
                    dims: ft.open_array_dims,
                    elem: base,
                },
                pw,
                pw,
            )
        }
    }

    pub(super) fn check_proc_body(&mut self, unit: &CompilationUnit, pd: &ProcDecl) {
        let ProcBody::Defined(block) = &pd.body else {
            return;
        };
        let Some(Sym::Proc(pid)) = self.lookup(&pd.heading.name.name) else {
            return;
        };
        let depth = self.procs[pid.index()].depth;
        let return_type = self.procs[pid.index()].return_type;
        let params = self.procs[pid.index()].params.clone();

        self.prefix_stack.push(pd.heading.name.name.clone());
        self.push_scope();
        self.proc_stack.push(ProcCtx {
            id: pid,
            depth,
            return_type,
            is_main: false,
            in_except: false,
            loop_depth: 0,
        });

        for (i, p) in params.iter().enumerate() {
            self.define(
                p.name.clone(),
                Sym::Param {
                    proc: pid,
                    id: ParamId(i as u32),
                    is_var: p.is_var,
                    ty: p.ty,
                },
                p.span,
            );
        }

        let mut declared = Vec::new();
        let prev_inits = self.init_procs.len();
        self.register_decl_headers(unit, &block.decls, false, &mut declared);
        self.resolve_decl_types_and_sigs(unit, &block.decls, false, false, None);
        let local_inits: Vec<ProcId> = self.init_procs.drain(prev_inits..).collect();
        for &did in &block.decls {
            if let DeclKind::Proc(nested) = &unit.decl(did).kind {
                self.check_proc_body(unit, nested);
            }
        }
        for &did in &block.decls {
            if let DeclKind::Proc(nested) = &unit.decl(did).kind
                && matches!(nested.body, ProcBody::Forward)
                && let Some(Sym::Proc(npid)) = self
                    .scopes
                    .last()
                    .and_then(|s| s.get(&nested.heading.name.name))
                    .cloned()
                && !self.procs[npid.index()].defined
            {
                self.error(
                    ErrorKind::Semantic,
                    nested.heading.name.span,
                    format!(
                        "FORWARD procedure '{}' is never defined",
                        nested.heading.name.name
                    ),
                );
            }
        }

        let cur_depth = self.procs[pid.index()].depth;
        let mut stmts: Vec<TypedStmt> = local_inits
            .into_iter()
            .map(|init_pid| {
                let static_link = if self.procs[init_pid.index()].depth == cur_depth + 1 {
                    StaticLinkSource::CurrentFrame
                } else {
                    StaticLinkSource::None
                };
                TypedStmt {
                    kind: TypedStmtKind::Call {
                        callee: Callee::Direct {
                            proc: init_pid,
                            static_link,
                        },
                        args: Vec::new(),
                        return_ty: self.types.ty_void,
                    },
                    line: Self::line_of(&unit.line_map, block.span),
                    span: block.span,
                }
            })
            .collect();
        let mut except_body = None;
        if let Some(b) = &block.body {
            stmts.extend(self.check_stmts(unit, &b.normal));
            if let Some(ex_stmts) = &b.except {
                self.uses_exceptions = true;
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.in_except = true;
                }
                except_body = Some(self.check_stmts(unit, ex_stmts));
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.in_except = false;
                }
            }
        }

        self.proc_stack.pop();
        self.pop_scope();
        self.prefix_stack.pop();
        self.procs[pid.index()].body = stmts;
        self.procs[pid.index()].except_body = except_body;
    }
}
