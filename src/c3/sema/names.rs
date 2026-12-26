//! Resolution of declarations shared by type checking and constant evaluation.
//! The result includes the owning module so visibility and alias checks apply
//! to the declaration that lookup selected.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, ConstId, FaultId, FnId, GlobalId, MacroDecl, ModuleScope, TypeId};
use crate::c3::ast::{Expr, GenericArg};

type PathAlias = (Vec<String>, Vec<GenericArg>);
type UnitTable<T> = fn(&ModuleScope) -> &BTreeMap<(usize, String), T>;

/// A namespace supplies its declaration tables and the two C3 lookup rules
/// that vary by declaration kind.
struct Namespace<T> {
    items: fn(&ModuleScope) -> &BTreeMap<String, T>,
    local: Option<UnitTable<T>>,
    rule: Search,
}

#[derive(PartialEq)]
enum Search {
    /// Types can be used unqualified through imports.
    Type,
    /// Functions, globals and constants can also be reached by path aliases.
    Value,
    /// Direct declarations. The call checker instantiates generic aliases.
    Direct,
}

const FUNCTIONS: Namespace<FnId> = Namespace {
    items: |m| &m.fns,
    local: Some(|m| &m.local_fns),
    rule: Search::Value,
};
const SIGNATURES: Namespace<usize> = Namespace {
    items: |m| &m.pending_signatures,
    local: None,
    rule: Search::Value,
};
const GLOBALS: Namespace<GlobalId> = Namespace {
    items: |m| &m.globals,
    local: Some(|m| &m.local_globals),
    rule: Search::Value,
};
const CONSTANTS: Namespace<ConstId> = Namespace {
    items: |m| &m.consts,
    local: Some(|m| &m.local_consts),
    rule: Search::Value,
};
const TYPES: Namespace<TypeId> = Namespace {
    items: |m| &m.types,
    local: Some(|m| &m.local_types),
    rule: Search::Type,
};
const TYPE_ALIASES: Namespace<usize> = Namespace {
    items: |m| &m.type_aliases,
    local: None,
    rule: Search::Type,
};
const MACROS: Namespace<MacroDecl> = Namespace {
    items: |m| &m.macros,
    local: Some(|m| &m.local_macros),
    rule: Search::Direct,
};
const FAULTS: Namespace<FaultId> = Namespace {
    items: |m| &m.faults,
    local: None,
    rule: Search::Direct,
};
const PATH_ALIASES: Namespace<PathAlias> = Namespace {
    items: |m| &m.fn_aliases,
    local: None,
    rule: Search::Direct,
};
const EXPR_ALIASES: Namespace<Expr> = Namespace {
    items: |m| &m.expr_aliases,
    local: None,
    rule: Search::Direct,
};

impl<T: Clone> Namespace<T> {
    /// A non-generic alias is resolved in the defining module. Its target
    /// may be private there. Only the visible alias needs to be accessible.
    fn alias(
        &self,
        a: &Analyzer,
        owner: &str,
        module: &ModuleScope,
        name: &str,
        depth: usize,
    ) -> Option<(String, T)> {
        if self.rule != Search::Value || depth >= a.path_aliases {
            return None;
        }
        let (path, args) = module.fn_aliases.get(name)?;
        if !args.is_empty() {
            return None;
        }
        let (leaf, prefix) = path.split_last()?;
        if !prefix.is_empty() {
            let bound = prefix.join("::");
            let target = a.modules.get(&bound)?;
            if let Some(item) = (self.items)(target).get(leaf) {
                return Some((bound, item.clone()));
            }
            return self.alias(a, &bound, target, leaf, depth + 1);
        }
        if leaf == name {
            return None;
        }
        if let Some(item) = (self.items)(module).get(leaf) {
            return Some((String::from(owner), item.clone()));
        }
        if owner == a.cur_mod {
            self.unqualified(a, leaf, depth + 1)
        } else {
            self.alias(a, owner, module, leaf, depth + 1)
        }
    }

    /// Prefer file-local declarations and then the first accessible item.
    /// Keep an inaccessible match for a visibility diagnostic if there is
    /// no visible declaration.
    fn unqualified(&self, a: &Analyzer, name: &str, depth: usize) -> Option<(String, T)> {
        let current = a.modules.get(&a.cur_mod);
        if let (Some(module), Some(locals)) = (current, self.local)
            && !locals(module).is_empty()
            && let Some(item) = locals(module).get(&(a.eff_unit_idx(), String::from(name)))
        {
            return Some((a.cur_mod.clone(), item.clone()));
        }
        let mut fallback = None;
        let mut candidate = |owner: &str| {
            let module = a.modules.get(owner)?;
            let visible = || owner == "__prelude__" || a.is_item_accessible(owner, name);
            if let Some(item) = (self.items)(module).get(name) {
                if visible() {
                    return Some((String::from(owner), item.clone()));
                }
                fallback.get_or_insert_with(|| (String::from(owner), item.clone()));
            } else if self.rule == Search::Value
                && module.fn_aliases.contains_key(name)
                && visible()
            {
                return self.alias(a, owner, module, name, depth);
            }
            None
        };
        if self.rule == Search::Type {
            if let Some(found) = candidate(&a.cur_mod) {
                return Some(found);
            }
            if let Some(module) = current {
                for import in &module.imports {
                    if (import == "__prelude__"
                        || a.is_module_visible_from_current_unit(import, false))
                        && let Some(found) = candidate(import)
                    {
                        return Some(found);
                    }
                }
            }
            if let Some(owner) = &a.generic_infer_mod
                && let Some(item) = a.modules.get(owner).and_then(|m| (self.items)(m).get(name))
            {
                return Some((owner.clone(), item.clone()));
            }
            if let Some(found) = candidate("__prelude__") {
                return Some(found);
            }
        } else {
            for owner in a.allowed_unqualified_symbol_modules() {
                if let Some(found) = candidate(&owner) {
                    return Some(found);
                }
            }
        }
        fallback
    }

    fn qualified(
        &self,
        a: &Analyzer,
        raw_prefix: &str,
        name: &str,
        depth: usize,
    ) -> Option<(String, T)> {
        a.select_qualified(raw_prefix, name, depth, |owner| {
            let module = a.modules.get(owner)?;
            if let Some(item) = (self.items)(module).get(name) {
                Some((String::from(owner), item.clone()))
            } else {
                self.alias(a, owner, module, name, depth)
            }
        })
    }
}

impl Analyzer {
    pub(super) fn path_alias_owner(&self, prefix: &str, leaf: &str) -> Option<String> {
        if prefix.is_empty() {
            return self
                .allowed_unqualified_symbol_modules()
                .into_iter()
                .find(|owner| self.modules.get(owner).is_some_and(|m| m.declares(leaf)))
                .or_else(|| {
                    self.find_generic_item_in_scope(leaf)
                        .map(|(owner, _)| owner)
                });
        }
        self.select_qualified(prefix, leaf, 0, |owner| {
            self.modules
                .get(owner)?
                .declares(leaf)
                .then(|| String::from(owner))
        })
    }

    fn select_qualified<T>(
        &self,
        raw_prefix: &str,
        name: &str,
        depth: usize,
        resolve: impl Fn(&str) -> Option<T>,
    ) -> Option<T> {
        let aliased = if depth == 0 {
            self.resolve_module_alias_prefix(raw_prefix)
        } else {
            None
        };
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(found) = resolve(&self.cur_mod)
        {
            return Some(found);
        }
        // Resolve a shared path before filtering on declaration kind. A
        // macro in the prelude must not take precedence over an imported
        // function with the same path, or vice versa.
        if depth == 0
            && let Some(owner) = self.imported_owner_of_shared_path(prefix, name)
        {
            return resolve(&owner);
        }
        let mut fallback = None;
        let mut candidate = |owner: &str| {
            let found = resolve(owner)?;
            if depth == 0 && !self.is_module_visible_from_current_unit(owner, false) {
                return None;
            }
            if self.is_item_accessible(owner, name) {
                return Some(found);
            }
            fallback.get_or_insert(found);
            None
        };
        if let Some(current) = self.modules.get(&self.cur_mod) {
            for import in &current.imports {
                if (import == prefix || import.ends_with(&suffix))
                    && let Some(found) = candidate(import)
                {
                    return Some(found);
                }
            }
        }
        if let Some(owner) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some(found) = resolve(owner)
        {
            return Some(found);
        }
        if let Some(found) = candidate(prefix) {
            return Some(found);
        }
        for owner in self.modules.keys() {
            if owner.ends_with(&suffix)
                && let Some(found) = candidate(owner)
            {
                return Some(found);
            }
        }
        fallback
    }

    pub(super) fn pending_signature(&self, expr: &Expr) -> Option<(String, usize)> {
        use crate::c3::ast::ExprKind;
        match &expr.kind {
            ExprKind::Ident(name) => SIGNATURES.unqualified(self, name, 0),
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() => {
                let (name, prefix) = segments.split_last()?;
                SIGNATURES.qualified(self, &prefix.join("::"), name, 0)
            }
            ExprKind::Call { callee, .. } => self.pending_signature(callee),
            _ => None,
        }
    }

    pub(crate) fn lookup_fn_in_scope(&self, name: &str) -> Option<FnId> {
        self.lookup_fn_in_scope_with_mod(name).map(|(_, f)| f)
    }

    pub(crate) fn lookup_fn_in_scope_with_mod(&self, name: &str) -> Option<(String, FnId)> {
        FUNCTIONS.unqualified(self, name, 0)
    }

    pub(crate) fn lookup_fn_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, FnId)> {
        FUNCTIONS.qualified(self, prefix, name, 0)
    }

    pub(crate) fn lookup_global_in_scope(&self, name: &str) -> Option<GlobalId> {
        self.lookup_global_in_scope_with_mod(name).map(|(_, g)| g)
    }

    pub(crate) fn lookup_global_in_scope_with_mod(&self, name: &str) -> Option<(String, GlobalId)> {
        GLOBALS.unqualified(self, name, 0)
    }

    pub(crate) fn lookup_global_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, GlobalId)> {
        GLOBALS.qualified(self, prefix, name, 0)
    }

    pub(crate) fn find_const_in_scope(&self, name: &str) -> Option<(String, ConstId)> {
        CONSTANTS.unqualified(self, name, 0)
    }

    pub(crate) fn find_const_qualified(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, ConstId)> {
        CONSTANTS.qualified(self, prefix, name, 0)
    }

    pub(super) fn pending_type_alias(&self, prefix: Option<&str>, name: &str) -> Option<usize> {
        if !self.pending_alias_names.contains_key(name) {
            return None;
        }
        match prefix {
            Some(prefix) => TYPE_ALIASES.qualified(self, prefix, name, 0),
            None => TYPE_ALIASES.unqualified(self, name, 0),
        }
        .map(|(_, id)| id)
    }

    pub(crate) fn lookup_type_in_scope_with_mod(&self, name: &str) -> Option<(String, TypeId)> {
        TYPES.unqualified(self, name, 0)
    }

    pub(crate) fn lookup_type_qualified_with_mod(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, TypeId)> {
        TYPES.qualified(self, prefix, name, 0)
    }

    pub(crate) fn lookup_fault_in_scope(&self, name: &str) -> Option<FaultId> {
        FAULTS.unqualified(self, name, 0).map(|(_, f)| f)
    }

    pub(crate) fn lookup_fault_qualified(&self, prefix: &str, name: &str) -> Option<FaultId> {
        FAULTS.qualified(self, prefix, name, 0).map(|(_, f)| f)
    }

    pub(super) fn lookup_macro_in_scope(&self, name: &str) -> Option<(String, MacroDecl)> {
        MACROS.unqualified(self, name, 0)
    }

    pub(super) fn lookup_macro_qualified(
        &self,
        prefix: &str,
        name: &str,
        depth: u32,
    ) -> Option<(String, MacroDecl)> {
        MACROS.qualified(self, prefix, name, depth as usize)
    }

    pub(super) fn lookup_fn_alias_in_scope(
        &self,
        name: &str,
    ) -> Option<(String, Vec<String>, Vec<GenericArg>)> {
        PATH_ALIASES
            .unqualified(self, name, 0)
            .map(|(owner, (path, args))| (owner, path, args))
    }

    pub(super) fn lookup_fn_alias_qualified(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, Vec<String>, Vec<GenericArg>)> {
        PATH_ALIASES
            .qualified(self, prefix, name, 0)
            .map(|(owner, (path, args))| (owner, path, args))
    }

    pub(super) fn lookup_expr_alias_in_scope(&self, name: &str) -> Option<(String, Expr)> {
        EXPR_ALIASES.unqualified(self, name, 0)
    }

    pub(super) fn lookup_expr_alias_qualified(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, Expr)> {
        EXPR_ALIASES.qualified(self, prefix, name, 0)
    }
}
