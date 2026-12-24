//! Lookup of callees, aliases, and globals across modules.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, Expr, ExprKind, FnId, GenericArg, GlobalId, MacroDecl, Span};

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

    pub(super) fn lookup_fn_alias_in_scope(
        &self,
        name: &str,
    ) -> Option<(String, Vec<String>, Vec<GenericArg>)> {
        let mut fallback: Option<(String, Vec<String>, Vec<GenericArg>)> = None;
        for amod in self.allowed_unqualified_symbol_modules() {
            if let Some((p, g)) = self
                .modules
                .get(&amod)
                .and_then(|im| im.fn_aliases.get(name))
            {
                let entry = (amod.clone(), p.clone(), g.clone());
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
    }

    pub(super) fn lookup_fn_alias_qualified(
        &self,
        raw_prefix: &str,
        name: &str,
    ) -> Option<(String, Vec<String>, Vec<GenericArg>)> {
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some((p, g)) = self
                .modules
                .get(&self.cur_mod)
                .and_then(|m| m.fn_aliases.get(name))
        {
            return Some((self.cur_mod.clone(), p.clone(), g.clone()));
        }
        let mut fallback: Option<(String, Vec<String>, Vec<GenericArg>)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some((p, g)) = self.modules.get(imp).and_then(|m| m.fn_aliases.get(name))
                    && self.is_module_visible_from_current_unit(imp, false)
                {
                    let entry = (imp.clone(), p.clone(), g.clone());
                    if self.is_item_accessible(imp, name) {
                        return Some(entry);
                    }
                    if fallback.is_none() {
                        fallback = Some(entry);
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some((p, g)) = self.modules.get(gmod).and_then(|m| m.fn_aliases.get(name))
        {
            return Some((String::from(gmod), p.clone(), g.clone()));
        }
        if let Some((p, g)) = self
            .modules
            .get(prefix)
            .and_then(|m| m.fn_aliases.get(name))
            && self.is_module_visible_from_current_unit(prefix, false)
        {
            let entry = (String::from(prefix), p.clone(), g.clone());
            if self.is_item_accessible(prefix, name) {
                return Some(entry);
            }
            if fallback.is_none() {
                fallback = Some(entry);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some((p, g)) = m.fn_aliases.get(name)
                && self.is_module_visible_from_current_unit(mname, false)
            {
                let entry = (mname.clone(), p.clone(), g.clone());
                if self.is_item_accessible(mname, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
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
                let mut fallback: Option<(String, MacroDecl)> = None;
                let eff_unit = self.eff_unit_idx();
                if let Some(m) = self.modules.get(&self.cur_mod)
                    && !m.local_macros.is_empty()
                    && let Some(mac) = m.local_macros.get(&(eff_unit, name.clone()))
                {
                    return Some((self.cur_mod.clone(), mac.clone()));
                }
                for amod in self.allowed_unqualified_symbol_modules() {
                    if let Some(mac) = self.modules.get(&amod).and_then(|im| im.macros.get(name)) {
                        if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                            return Some((amod.clone(), mac.clone()));
                        }
                        if fallback.is_none() {
                            fallback = Some((amod.clone(), mac.clone()));
                        }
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
                    let prefix = aliased.unwrap_or(raw_prefix);
                    let leaf = segments.last().unwrap();
                    let check_vis = depth == 0;
                    if !generic_args.is_empty() {
                        if let Some((owner_mod, item_name)) =
                            self.find_generic_item_qualified(&prefix, leaf)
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
                        if let Some(tmpl) = self.find_generic_template(&prefix)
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
                    let suffix = format!("::{prefix}");
                    if self.cur_mod_matches_qualified(&prefix, &suffix)
                        && let Some(mac) = self
                            .modules
                            .get(&self.cur_mod)
                            .and_then(|m| m.macros.get(leaf))
                    {
                        return Some((self.cur_mod.clone(), mac.clone()));
                    }
                    if check_vis
                        && let Some(owner) = self.imported_owner_of_shared_path(&prefix, leaf)
                    {
                        let mac = self
                            .modules
                            .get(&owner)
                            .and_then(|m| m.macros.get(leaf))
                            .cloned();
                        return mac.map(|mac| (owner, mac));
                    }
                    let mut fallback: Option<(String, MacroDecl)> = None;
                    if let Some(cur) = self.modules.get(&self.cur_mod) {
                        for imp in &cur.imports {
                            if (imp == &prefix || imp.ends_with(&suffix))
                                && let Some(mac) =
                                    self.modules.get(imp).and_then(|m| m.macros.get(leaf))
                                && (!check_vis
                                    || self.is_module_visible_from_current_unit(imp, false))
                            {
                                if self.is_item_accessible(imp, leaf) {
                                    return Some((imp.clone(), mac.clone()));
                                }
                                if fallback.is_none() {
                                    fallback = Some((imp.clone(), mac.clone()));
                                }
                            }
                        }
                    }
                    if let Some(gmod) = self.generic_infer_mod_matching(&prefix, &suffix)
                        && let Some(mac) = self.modules.get(gmod).and_then(|m| m.macros.get(leaf))
                    {
                        return Some((String::from(gmod), mac.clone()));
                    }
                    if let Some(mac) = self.modules.get(&prefix).and_then(|m| m.macros.get(leaf))
                        && (!check_vis || self.is_module_visible_from_current_unit(&prefix, false))
                    {
                        if self.is_item_accessible(&prefix, leaf) {
                            return Some((prefix, mac.clone()));
                        }
                        if fallback.is_none() {
                            fallback = Some((prefix.clone(), mac.clone()));
                        }
                    }
                    for (mname, m) in &self.modules {
                        if mname.ends_with(&suffix)
                            && let Some(mac) = m.macros.get(leaf)
                            && (!check_vis
                                || self.is_module_visible_from_current_unit(mname, false))
                        {
                            if self.is_item_accessible(mname, leaf) {
                                return Some((mname.clone(), mac.clone()));
                            }
                            if fallback.is_none() {
                                fallback = Some((mname.clone(), mac.clone()));
                            }
                        }
                    }
                    if fallback.is_none()
                        && let Some((alias_mod, alias_path, alias_gargs)) =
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
                        let res = self.resolve_macro_callee_rec(&fake, span, depth + 1);
                        self.cur_mod = saved_mod;
                        return res;
                    }
                    if fallback.is_none()
                        && let Some((alias_mod, alias_expr)) =
                            self.lookup_expr_alias_qualified(&prefix, leaf)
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

    pub(super) fn lookup_expr_alias_in_scope(&self, name: &str) -> Option<(String, Expr)> {
        let mut fallback: Option<(String, Expr)> = None;
        for amod in self.allowed_unqualified_symbol_modules() {
            if let Some(e) = self
                .modules
                .get(&amod)
                .and_then(|im| im.expr_aliases.get(name))
            {
                let entry = (amod.clone(), e.clone());
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
    }

    pub(super) fn lookup_expr_alias_qualified(
        &self,
        raw_prefix: &str,
        name: &str,
    ) -> Option<(String, Expr)> {
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(e) = self
                .modules
                .get(&self.cur_mod)
                .and_then(|m| m.expr_aliases.get(name))
        {
            return Some((self.cur_mod.clone(), e.clone()));
        }
        let mut fallback: Option<(String, Expr)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(e) = self.modules.get(imp).and_then(|m| m.expr_aliases.get(name))
                    && self.is_module_visible_from_current_unit(imp, false)
                {
                    let entry = (imp.clone(), e.clone());
                    if self.is_item_accessible(imp, name) {
                        return Some(entry);
                    }
                    if fallback.is_none() {
                        fallback = Some(entry);
                    }
                }
            }
        }
        if let Some(e) = self
            .modules
            .get(prefix)
            .and_then(|m| m.expr_aliases.get(name))
            && self.is_module_visible_from_current_unit(prefix, false)
        {
            let entry = (String::from(prefix), e.clone());
            if self.is_item_accessible(prefix, name) {
                return Some(entry);
            }
            if fallback.is_none() {
                fallback = Some(entry);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(e) = m.expr_aliases.get(name)
                && self.is_module_visible_from_current_unit(mname, false)
            {
                let entry = (mname.clone(), e.clone());
                if self.is_item_accessible(mname, name) {
                    return Some(entry);
                }
                if fallback.is_none() {
                    fallback = Some(entry);
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_fn_in_scope(&self, name: &str) -> Option<FnId> {
        self.lookup_fn_in_scope_with_mod(name).map(|(_, f)| f)
    }

    pub(crate) fn lookup_fn_in_scope_with_mod(&self, name: &str) -> Option<(String, FnId)> {
        self.lookup_fn_in_scope_with_mod_rec(name, 0)
    }

    fn lookup_fn_in_scope_with_mod_rec(&self, name: &str, depth: u32) -> Option<(String, FnId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let mut fallback: Option<(String, FnId)> = None;
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod)
            && !m.local_fns.is_empty()
            && let Some(&fid) = m.local_fns.get(&(eff_unit, String::from(name)))
        {
            return Some((self.cur_mod.clone(), fid));
        }
        for amod in self.allowed_unqualified_symbol_modules() {
            let Some(im) = self.modules.get(&amod) else {
                continue;
            };
            if let Some(&fid) = im.fns.get(name) {
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some((amod.clone(), fid));
                }
                if fallback.is_none() {
                    fallback = Some((amod.clone(), fid));
                }
            } else if let Some((alias_path, alias_gargs)) = im.fn_aliases.get(name)
                && alias_gargs.is_empty()
                && (amod == "__prelude__" || self.is_item_accessible(&amod, name))
            {
                if alias_path.len() == 1 {
                    if alias_path[0] != name {
                        if let Some(&fid) = im.fns.get(&alias_path[0]) {
                            return Some((amod.clone(), fid));
                        }
                        if amod == self.cur_mod
                            && let Some(res) =
                                self.lookup_fn_in_scope_with_mod_rec(&alias_path[0], depth + 1)
                        {
                            return Some(res);
                        }
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    if let Some(res) = self.lookup_fn_qualified_with_mod_rec(
                        &p,
                        alias_path.last().unwrap(),
                        depth + 1,
                    ) {
                        return Some(res);
                    }
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_fn_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, FnId)> {
        self.lookup_fn_qualified_with_mod_rec(prefix, name, 0)
    }

    fn lookup_fn_qualified_with_mod_rec(
        &self,
        raw_prefix: &str,
        name: &str,
        depth: u32,
    ) -> Option<(String, FnId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let check_vis = depth == 0;
        let aliased = if check_vis {
            self.resolve_module_alias_prefix(raw_prefix)
        } else {
            None
        };
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let resolve_in_mod =
            |mname: &str, m: &crate::c3::sema::ModuleScope| -> Option<(String, FnId)> {
                if let Some(&fid) = m.fns.get(name) {
                    return Some((String::from(mname), fid));
                }
                if let Some((alias_path, alias_gargs)) = m.fn_aliases.get(name)
                    && alias_gargs.is_empty()
                {
                    if alias_path.len() == 1 {
                        if let Some(&fid) = m.fns.get(&alias_path[0]) {
                            return Some((String::from(mname), fid));
                        }
                    } else {
                        let p = alias_path[..alias_path.len() - 1].join("::");
                        return self.lookup_fn_qualified_with_mod_rec(
                            &p,
                            alias_path.last().unwrap(),
                            depth + 1,
                        );
                    }
                }
                None
            };
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(m) = self.modules.get(&self.cur_mod)
            && let Some(res) = resolve_in_mod(&self.cur_mod, m)
        {
            return Some(res);
        }
        if check_vis && let Some(owner) = self.imported_owner_of_shared_path(prefix, name) {
            return self
                .modules
                .get(&owner)
                .and_then(|m| resolve_in_mod(&owner, m));
        }
        let mut fallback: Option<(String, FnId)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(m) = self.modules.get(imp)
                    && let Some(res) = resolve_in_mod(imp, m)
                    && (!check_vis || self.is_module_visible_from_current_unit(imp, false))
                {
                    if self.is_item_accessible(imp, name) {
                        return Some(res);
                    }
                    if fallback.is_none() {
                        fallback = Some(res);
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some(m) = self.modules.get(gmod)
            && let Some(res) = resolve_in_mod(gmod, m)
        {
            return Some(res);
        }
        if let Some(m) = self.modules.get(prefix)
            && let Some(res) = resolve_in_mod(prefix, m)
            && (!check_vis || self.is_module_visible_from_current_unit(prefix, false))
        {
            if self.is_item_accessible(prefix, name) {
                return Some(res);
            }
            if fallback.is_none() {
                fallback = Some(res);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(res) = resolve_in_mod(mname, m)
                && (!check_vis || self.is_module_visible_from_current_unit(mname, false))
            {
                if self.is_item_accessible(mname, name) {
                    return Some(res);
                }
                if fallback.is_none() {
                    fallback = Some(res);
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_global_in_scope(&self, name: &str) -> Option<GlobalId> {
        self.lookup_global_in_scope_with_mod(name).map(|(_, g)| g)
    }

    pub(crate) fn lookup_global_in_scope_with_mod(&self, name: &str) -> Option<(String, GlobalId)> {
        self.lookup_global_in_scope_with_mod_rec(name, 0)
    }

    fn lookup_global_in_scope_with_mod_rec(
        &self,
        name: &str,
        depth: u32,
    ) -> Option<(String, GlobalId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let mut fallback: Option<(String, GlobalId)> = None;
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod)
            && !m.local_globals.is_empty()
            && let Some(&gid) = m.local_globals.get(&(eff_unit, String::from(name)))
        {
            return Some((self.cur_mod.clone(), gid));
        }
        for amod in self.allowed_unqualified_symbol_modules() {
            let Some(im) = self.modules.get(&amod) else {
                continue;
            };
            if let Some(&gid) = im.globals.get(name) {
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some((amod.clone(), gid));
                }
                if fallback.is_none() {
                    fallback = Some((amod.clone(), gid));
                }
            } else if let Some((alias_path, alias_gargs)) = im.fn_aliases.get(name)
                && alias_gargs.is_empty()
                && (amod == "__prelude__" || self.is_item_accessible(&amod, name))
            {
                if alias_path.len() == 1 {
                    if alias_path[0] != name {
                        if let Some(&gid) = im.globals.get(&alias_path[0]) {
                            return Some((amod.clone(), gid));
                        }
                        if amod == self.cur_mod
                            && let Some(res) =
                                self.lookup_global_in_scope_with_mod_rec(&alias_path[0], depth + 1)
                        {
                            return Some(res);
                        }
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    if let Some(res) = self.lookup_global_qualified_with_mod_rec(
                        &p,
                        alias_path.last().unwrap(),
                        depth + 1,
                    ) {
                        return Some(res);
                    }
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_global_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, GlobalId)> {
        self.lookup_global_qualified_with_mod_rec(prefix, name, 0)
    }

    fn lookup_global_qualified_with_mod_rec(
        &self,
        raw_prefix: &str,
        name: &str,
        depth: u32,
    ) -> Option<(String, GlobalId)> {
        if depth as usize > self.path_aliases {
            return None;
        }
        let check_vis = depth == 0;
        let aliased = if check_vis {
            self.resolve_module_alias_prefix(raw_prefix)
        } else {
            None
        };
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        let resolve_in_mod =
            |mname: &str, m: &crate::c3::sema::ModuleScope| -> Option<(String, GlobalId)> {
                if let Some(&gid) = m.globals.get(name) {
                    return Some((String::from(mname), gid));
                }
                if let Some((alias_path, alias_gargs)) = m.fn_aliases.get(name)
                    && alias_gargs.is_empty()
                {
                    if alias_path.len() == 1 {
                        if let Some(&gid) = m.globals.get(&alias_path[0]) {
                            return Some((String::from(mname), gid));
                        }
                    } else {
                        let p = alias_path[..alias_path.len() - 1].join("::");
                        if let Some(res) = self.lookup_global_qualified_with_mod_rec(
                            &p,
                            alias_path.last().unwrap(),
                            depth + 1,
                        ) {
                            return Some(res);
                        }
                    }
                }
                None
            };
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(m) = self.modules.get(&self.cur_mod)
            && let Some(res) = resolve_in_mod(&self.cur_mod, m)
        {
            return Some(res);
        }
        let mut fallback: Option<(String, GlobalId)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(m) = self.modules.get(imp)
                    && let Some(res) = resolve_in_mod(imp, m)
                    && (!check_vis || self.is_module_visible_from_current_unit(imp, false))
                {
                    if self.is_item_accessible(imp, name) {
                        return Some(res);
                    }
                    if fallback.is_none() {
                        fallback = Some(res);
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some(m) = self.modules.get(gmod)
            && let Some(res) = resolve_in_mod(gmod, m)
        {
            return Some(res);
        }
        if let Some(m) = self.modules.get(prefix)
            && let Some(res) = resolve_in_mod(prefix, m)
            && (!check_vis || self.is_module_visible_from_current_unit(prefix, false))
        {
            if self.is_item_accessible(prefix, name) {
                return Some(res);
            }
            if fallback.is_none() {
                fallback = Some(res);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(&gid) = m.globals.get(name)
                && (!check_vis || self.is_module_visible_from_current_unit(mname, false))
            {
                if self.is_item_accessible(mname, name) {
                    return Some((mname.clone(), gid));
                }
                if fallback.is_none() {
                    fallback = Some((mname.clone(), gid));
                }
            }
        }
        fallback
    }
}
