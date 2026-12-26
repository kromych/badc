//! Lookup of callees, aliases, and globals across modules.

use alloc::string::String;

use super::{Analyzer, Expr, ExprKind, FnId, MacroDecl, Span};

impl Analyzer {
    pub(super) fn resolve_fn_callee(&mut self, callee: &Expr, span: Span) -> Option<FnId> {
        self.resolve_fn_callee_rec(callee, span, 0)
    }

    fn resolve_fn_callee_rec(&mut self, callee: &Expr, span: Span, depth: u32) -> Option<FnId> {
        if depth as usize > self.path_aliases {
            return None;
        }
        match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                if let Some(m) = self.modules.get(&self.cur_mod) {
                    let eff_unit = self.eff_unit_idx();
                    if let Some(&fid) = m.local_fns.get(&(eff_unit, name.clone())) {
                        return Some(fid);
                    }
                    if let Some(&fid) = m.fns.get(name)
                        && self.is_item_accessible(&self.cur_mod, name)
                    {
                        return Some(fid);
                    }
                }
                if let Some((alias_mod, alias_path, alias_gargs)) =
                    self.lookup_fn_alias_in_scope(name)
                {
                    let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                        Expr {
                            kind: ExprKind::Ident(alias_path[0].clone()),
                            span,
                        }
                    } else {
                        Expr {
                            kind: ExprKind::Path {
                                segments: alias_path,
                                generic_args: alias_gargs,
                            },
                            span,
                        }
                    };
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_fn_callee_rec(&fake, span, depth + 1);
                    self.cur_mod = saved_mod;
                    if let Some(fid) = res {
                        return Some(fid);
                    }
                }
                if let Some((owner, fid)) = self.lookup_fn_in_scope_with_mod(name) {
                    self.check_visibility(&owner, name, span);
                    return Some(fid);
                }
                if let Some((alias_mod, alias_expr)) = self.lookup_expr_alias_in_scope(name) {
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_expr_alias_fn_callee(&alias_expr, span, depth + 1);
                    self.cur_mod = saved_mod;
                    return res;
                }
                None
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if segments.len() == 1 && !generic_args.is_empty() {
                    let name = &segments[0];
                    if let Some((owner_mod, item_name)) = self.find_generic_item_in_scope(name) {
                        if let Some(inst) = self.instantiate_generic_item(
                            &owner_mod,
                            &item_name,
                            generic_args,
                            span,
                        ) {
                            return self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.fns.get(&item_name))
                                .copied();
                        }
                        if self.generic_templates.contains_key(&owner_mod)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &owner_mod,
                                Some(&item_name),
                                generic_args,
                                span,
                            )
                            && let Some(&fid) =
                                self.modules.get(&inst).and_then(|m| m.fns.get(&item_name))
                        {
                            return Some(fid);
                        }
                    }
                    let cur_base = self
                        .generic_inst_origin
                        .get(&self.cur_mod)
                        .map(|(o, _)| o.clone())
                        .unwrap_or_else(|| self.cur_mod.clone());
                    if self.generic_templates.get(&cur_base).is_some_and(|t| {
                        t.sections
                            .iter()
                            .any(|(_, s)| s.generic_params.len() == generic_args.len())
                    }) && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &cur_base,
                        Some(name),
                        generic_args,
                        span,
                    ) && let Some(&fid) = self.modules.get(&inst).and_then(|m| m.fns.get(name))
                    {
                        return Some(fid);
                    }
                    return None;
                }
                if segments.len() >= 2 {
                    let prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if !generic_args.is_empty() {
                        if let Some((owner_mod, item_name)) =
                            self.find_generic_item_qualified(&prefix, leaf)
                            && let Some(inst) = self.instantiate_generic_item(
                                &owner_mod,
                                &item_name,
                                generic_args,
                                span,
                            )
                            && let Some(fid) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.fns.get(&item_name))
                                .copied()
                        {
                            return Some(fid);
                        }
                        if let Some(tmpl) = self.find_generic_template(&prefix)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &tmpl,
                                Some(leaf),
                                generic_args,
                                span,
                            )
                        {
                            return self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.fns.get(leaf))
                                .copied();
                        }
                    }
                    if let Some((alias_mod, alias_path, alias_gargs)) =
                        self.lookup_fn_alias_qualified(&prefix, leaf)
                    {
                        let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                            Expr {
                                kind: ExprKind::Ident(alias_path[0].clone()),
                                span,
                            }
                        } else {
                            Expr {
                                kind: ExprKind::Path {
                                    segments: alias_path,
                                    generic_args: alias_gargs,
                                },
                                span,
                            }
                        };
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res = self.resolve_fn_callee_rec(&fake, span, depth + 1);
                        self.cur_mod = saved_mod;
                        if let Some(fid) = res {
                            return Some(fid);
                        }
                    }
                    if let Some((owner, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                        self.check_visibility(&owner, leaf, span);
                        return Some(fid);
                    }
                    if let Some((alias_mod, alias_expr)) =
                        self.lookup_expr_alias_qualified(&prefix, leaf)
                    {
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res = self.resolve_expr_alias_fn_callee(&alias_expr, span, depth + 1);
                        self.cur_mod = saved_mod;
                        return res;
                    }
                    None
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub(crate) fn resolve_macro_callee(
        &mut self,
        callee: &Expr,
        span: Span,
    ) -> Option<(String, MacroDecl)> {
        self.resolve_macro_callee_rec(callee, span, 0)
    }

    fn resolve_macro_callee_rec(
        &mut self,
        callee: &Expr,
        span: Span,
        depth: u32,
    ) -> Option<(String, MacroDecl)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                let fallback = self.lookup_macro_in_scope(name);
                if let Some((owner, _)) = &fallback
                    && (owner == "__prelude__" || self.is_item_accessible(owner, name))
                {
                    return fallback;
                }
                if let Some((alias_mod, alias_path, alias_gargs)) =
                    self.lookup_fn_alias_in_scope(name)
                {
                    let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                        Expr {
                            kind: ExprKind::Ident(alias_path[0].clone()),
                            span,
                        }
                    } else {
                        Expr {
                            kind: ExprKind::Path {
                                segments: alias_path,
                                generic_args: alias_gargs,
                            },
                            span,
                        }
                    };
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_macro_callee_rec(&fake, span, depth + 1);
                    self.cur_mod = saved_mod;
                    if let Some(res) = res {
                        return Some(res);
                    }
                }
                if fallback.is_none()
                    && let Some((alias_mod, alias_expr)) = self.lookup_expr_alias_in_scope(name)
                {
                    let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                    let res = self.resolve_expr_alias_macro_callee(&alias_expr, span, depth + 1);
                    self.cur_mod = saved_mod;
                    if let Some(res) = res {
                        return Some(res);
                    }
                }
                fallback
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if segments.len() == 1 && !generic_args.is_empty() {
                    let name = &segments[0];
                    if let Some((owner_mod, item_name)) = self.find_generic_item_in_scope(name) {
                        if let Some(inst) = self.instantiate_generic_item(
                            &owner_mod,
                            &item_name,
                            generic_args,
                            span,
                        ) {
                            return self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(&item_name))
                                .cloned()
                                .map(|mac| (inst, mac));
                        }
                        if self.generic_templates.contains_key(&owner_mod)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &owner_mod,
                                Some(&item_name),
                                generic_args,
                                span,
                            )
                            && let Some(mac) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(&item_name))
                                .cloned()
                        {
                            return Some((inst, mac));
                        }
                        return None;
                    }
                    let cur_base = self
                        .generic_inst_origin
                        .get(&self.cur_mod)
                        .map(|(o, _)| o.clone())
                        .unwrap_or_else(|| self.cur_mod.clone());
                    if self.generic_templates.get(&cur_base).is_some_and(|t| {
                        t.sections
                            .iter()
                            .any(|(_, s)| s.generic_params.len() == generic_args.len())
                    }) && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &cur_base,
                        Some(name),
                        generic_args,
                        span,
                    ) && let Some(mac) = self
                        .modules
                        .get(&inst)
                        .and_then(|m| m.macros.get(name))
                        .cloned()
                    {
                        return Some((inst, mac));
                    }
                    return None;
                }
                if segments.len() >= 2 {
                    let raw_prefix = segments[..segments.len() - 1].join("::");
                    let aliased = if depth == 0 {
                        self.resolve_module_alias_prefix(&raw_prefix)
                    } else {
                        None
                    };
                    let prefix = aliased.as_deref().unwrap_or(&raw_prefix);
                    let leaf = segments.last().unwrap();
                    if !generic_args.is_empty() {
                        if let Some((owner_mod, item_name)) =
                            self.find_generic_item_qualified(prefix, leaf)
                            && let Some(inst) = self.instantiate_generic_item(
                                &owner_mod,
                                &item_name,
                                generic_args,
                                span,
                            )
                            && let Some(mac) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(&item_name))
                                .cloned()
                        {
                            return Some((inst, mac));
                        }
                        if let Some(tmpl) = self.find_generic_template(prefix)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &tmpl,
                                Some(leaf),
                                generic_args,
                                span,
                            )
                            && let Some(mac) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.macros.get(leaf))
                                .cloned()
                        {
                            return Some((inst, mac));
                        }
                    }
                    let fallback = self.lookup_macro_qualified(&raw_prefix, leaf, depth);
                    if fallback.is_none()
                        && let Some((alias_mod, alias_path, alias_gargs)) =
                            self.lookup_fn_alias_qualified(prefix, leaf)
                    {
                        let fake = if alias_path.len() == 1 && alias_gargs.is_empty() {
                            Expr {
                                kind: ExprKind::Ident(alias_path[0].clone()),
                                span,
                            }
                        } else {
                            Expr {
                                kind: ExprKind::Path {
                                    segments: alias_path,
                                    generic_args: alias_gargs,
                                },
                                span,
                            }
                        };
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res = self.resolve_macro_callee_rec(&fake, span, depth + 1);
                        self.cur_mod = saved_mod;
                        return res;
                    }
                    if fallback.is_none()
                        && let Some((alias_mod, alias_expr)) =
                            self.lookup_expr_alias_qualified(prefix, leaf)
                    {
                        let saved_mod = core::mem::replace(&mut self.cur_mod, alias_mod);
                        let res =
                            self.resolve_expr_alias_macro_callee(&alias_expr, span, depth + 1);
                        self.cur_mod = saved_mod;
                        return res;
                    }
                    return fallback;
                }
                None
            }
            _ => None,
        }
    }

    fn resolve_expr_alias_fn_callee(
        &mut self,
        alias_expr: &Expr,
        span: Span,
        depth: u32,
    ) -> Option<FnId> {
        match &alias_expr.kind {
            ExprKind::Ident(_) | ExprKind::Path { .. } => {
                self.resolve_fn_callee_rec(alias_expr, span, depth)
            }
            ExprKind::Field { base, name } => {
                let tid = self.try_resolve_expr_as_type_id(base)?;
                self.ensure_pending_method_registered(tid, name);
                self.find_method_for_type(tid, name).map(|(fid, _)| fid)
            }
            ExprKind::TypeAccess { ty, name } => {
                let tid = self.resolve_type(ty);
                self.ensure_pending_method_registered(tid, name);
                self.find_method_for_type(tid, name).map(|(fid, _)| fid)
            }
            _ => None,
        }
    }

    fn resolve_expr_alias_macro_callee(
        &mut self,
        alias_expr: &Expr,
        span: Span,
        depth: u32,
    ) -> Option<(String, MacroDecl)> {
        match &alias_expr.kind {
            ExprKind::Ident(_) | ExprKind::Path { .. } => {
                self.resolve_macro_callee_rec(alias_expr, span, depth)
            }
            ExprKind::Field { base, name } => {
                let tid = self.try_resolve_expr_as_type_id(base)?;
                let (mmod, _, mdecl) = self
                    .macro_methods
                    .get(&(tid, name.clone()))
                    .or_else(|| {
                        let unw = self.types.unwrap_distinct(tid);
                        self.macro_methods.get(&(unw, name.clone()))
                    })
                    .cloned()?;
                Some((mmod, mdecl))
            }
            ExprKind::TypeAccess { ty, name } => {
                let tid = self.resolve_type(ty);
                let (mmod, _, mdecl) = self
                    .macro_methods
                    .get(&(tid, name.clone()))
                    .or_else(|| {
                        let unw = self.types.unwrap_distinct(tid);
                        self.macro_methods.get(&(unw, name.clone()))
                    })
                    .cloned()?;
                Some((mmod, mdecl))
            }
            _ => None,
        }
    }
}
