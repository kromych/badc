//! Module, import, alias, attribute, method, `@weak`, and `compiler-rt` semantic validation.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, Attribute, FnParamSig, Visibility, attr_string, has_attr, module_inclusion_match,
    visibility_of,
};
use crate::c3::ast::{
    AliasDecl, AliasTarget, Expr, ExprKind, FnDecl, MacroDecl, MacroParamKind, ModuleSection,
    TopDecl, TypeExpr, TypeExprKind,
};
use crate::c3::hir::FnId;
use crate::c3::parser::decl::is_valid_const_name;
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind};

/// The declaration chosen so far. Spans are local to the declaring unit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Definition<T> {
    value: T,
    unit: usize,
    span: Span,
    weak_count: u32,
    strong: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct UnitImportEntry {
    pub path: String,
    pub is_public: bool,
    pub is_recursive: bool,
}

pub(crate) fn is_type_ident_name(s: &str) -> bool {
    let trimmed = s.trim_start_matches('_');
    trimmed
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_uppercase())
        && !is_valid_const_name(s)
}

impl Analyzer {
    pub(crate) fn is_compiler_rt_mod(&self, mname: &str) -> bool {
        let rt = self.compiler_rt_module.as_str();
        !rt.is_empty()
            && (mname == rt
                || (mname.starts_with(rt)
                    && mname.len() > rt.len() + 2
                    && &mname[rt.len()..rt.len() + 2] == "::"))
    }

    pub(crate) fn validate_attr_defs(&mut self) {
        let names: Vec<String> = self.attr_defs.keys().cloned().collect();
        for name in names {
            let mut visited = BTreeSet::new();
            if let Some(sp) = self.find_attr_def_cycle(&name, &mut visited) {
                self.err(sp, format!("Recursive declaration of attribute '@{name}'."));
            }
        }
    }

    fn find_attr_def_cycle(&self, cur: &str, visited: &mut BTreeSet<String>) -> Option<Span> {
        let (_, ad) = self.attr_defs.get(cur)?;
        if !visited.insert(String::from(cur)) {
            return Some(ad.span);
        }
        for ba in &ad.body {
            if self.attr_defs.contains_key(&ba.name)
                && let Some(sp) = self.find_attr_def_cycle(&ba.name, visited)
            {
                visited.remove(cur);
                return Some(sp);
            }
        }
        visited.remove(cur);
        None
    }

    pub(crate) fn record_unit_section_imports(
        &mut self,
        mname: &str,
        uidx: usize,
        sec: &ModuleSection,
    ) {
        let list = self
            .unit_imports
            .entry(String::from(mname))
            .or_default()
            .entry(uidx)
            .or_default();
        for imp in &sec.imports {
            let p = imp.path.join("::");
            if !list.iter().any(|e| {
                e.path == p && e.is_public == imp.is_public && e.is_recursive == imp.is_recursive
            }) {
                list.push(UnitImportEntry {
                    path: p,
                    is_public: imp.is_public,
                    is_recursive: imp.is_recursive,
                });
            }
        }
    }

    pub(crate) fn resolve_module_alias_prefix(&self, prefix: &str) -> Option<String> {
        if self.unit_module_aliases.is_empty() {
            return None;
        }
        let (raw_mod, raw_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_mod, raw_unit);
        self.unit_module_aliases
            .get(eff_mod)
            .and_then(|by_unit| by_unit.get(&eff_unit))
            .and_then(|map| map.get(prefix))
            .cloned()
    }

    pub(crate) fn is_module_visible_from_current_unit(
        &self,
        target_mod: &str,
        require_public_import: bool,
    ) -> bool {
        if target_mod == "__prelude__" {
            return !require_public_import;
        }
        let (eff_target_mod, _) = self.effective_vis_origin(target_mod, 0);
        let (raw_eff_mod, raw_eff_unit) = match self.macro_owner_stack.last() {
            Some((m, u)) if m == &self.cur_mod => (m.as_str(), *u),
            _ => (self.cur_mod.as_str(), self.cur_unit_idx),
        };
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_eff_mod, raw_eff_unit);
        if eff_target_mod == eff_mod || raw_eff_mod == target_mod {
            return true;
        }
        if !require_public_import {
            if module_inclusion_match(eff_target_mod, eff_mod) {
                return true;
            }
            if eff_target_mod == "std::core" || eff_target_mod.starts_with("std::core::") {
                return true;
            }
            if let Some(by_unit) = self.unit_module_aliases.get(eff_mod) {
                for u in [eff_unit, raw_eff_unit] {
                    if let Some(als) = by_unit.get(&u)
                        && als.values().any(|v| v == eff_target_mod)
                    {
                        return true;
                    }
                }
            }
        }
        self.imported_from_current_unit(target_mod, require_public_import)
    }

    /// Whether the current unit imports `target_mod`, by its path or by a
    /// recursive import of a module including it.
    pub(crate) fn imported_from_current_unit(
        &self,
        target_mod: &str,
        require_public_import: bool,
    ) -> bool {
        let (eff_target_mod, _) = self.effective_vis_origin(target_mod, 0);
        let (raw_eff_mod, raw_eff_unit) = match self.macro_owner_stack.last() {
            Some((m, u)) if m == &self.cur_mod => (m.as_str(), *u),
            _ => (self.cur_mod.as_str(), self.cur_unit_idx),
        };
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_eff_mod, raw_eff_unit);
        let check_imp_list = |imps: &[UnitImportEntry]| -> bool {
            for imp in imps {
                if require_public_import && !imp.is_public {
                    continue;
                }
                if imp.path == eff_target_mod {
                    return true;
                }
                if imp.is_recursive && module_inclusion_match(&imp.path, eff_target_mod) {
                    return true;
                }
            }
            false
        };
        if let Some(by_unit) = self.unit_imports.get(eff_mod)
            && let Some(imps) = by_unit.get(&eff_unit)
        {
            if check_imp_list(imps) {
                return true;
            }
            if raw_eff_unit != eff_unit
                && let Some(imps2) = by_unit.get(&raw_eff_unit)
                && check_imp_list(imps2)
            {
                return true;
            }
            if raw_eff_mod != eff_mod
                && let Some(m) = self.modules.get(raw_eff_mod)
            {
                if require_public_import {
                    if m.public_imports.iter().any(|p| p == eff_target_mod) {
                        return true;
                    }
                } else if m.imports.iter().any(|p| p == eff_target_mod) {
                    return true;
                }
            }
            return false;
        }
        // Fallback for synthetic or temporarily switched contexts with no `(eff_mod, eff_unit)` entry.
        if let Some(m) = self.modules.get(eff_mod) {
            if require_public_import {
                return m.public_imports.iter().any(|p| p == eff_target_mod);
            }
            return m.imports.iter().any(|p| p == eff_target_mod);
        }
        false
    }

    /// The module a qualified name `prefix::leaf` resolves to when more than
    /// one module of that path declares `leaf`: the one the current unit
    /// imports, as c3c searches the imports before the modules every unit
    /// sees. None when the path names one module or the imports do not
    /// single one out.
    pub(crate) fn imported_owner_of_shared_path(&self, prefix: &str, leaf: &str) -> Option<String> {
        let suffix = format!("::{prefix}");
        let owners: Vec<&String> = (self.modules.iter())
            .filter(|(n, m)| (n.as_str() == prefix || n.ends_with(&suffix)) && m.declares(leaf))
            .map(|(n, _)| n)
            .collect();
        if owners.len() < 2 {
            return None;
        }
        let mut imported = owners
            .into_iter()
            .filter(|n| self.imported_from_current_unit(n, false));
        match (imported.next(), imported.next()) {
            (Some(one), None) => Some(one.clone()),
            _ => None,
        }
    }

    pub(crate) fn allowed_unqualified_symbol_modules(&self) -> Vec<String> {
        let mut out = alloc::vec![self.cur_mod.clone()];
        if let Some((orig, _)) = self.generic_inst_origin.get(&self.cur_mod)
            && !out.contains(orig)
        {
            out.push(orig.clone());
        }
        if let Some(ref gmod) = self.generic_infer_mod {
            if !out.contains(gmod) {
                out.push(gmod.clone());
            }
            if let Some((orig, _)) = self.generic_inst_origin.get(gmod)
                && !out.contains(orig)
            {
                out.push(orig.clone());
            }
        }
        let prelude = String::from("__prelude__");
        if !out.contains(&prelude) {
            out.push(prelude);
        }
        out
    }

    pub(crate) fn check_unqualified_cross_module_hint(&mut self, name: &str, span: Span) -> bool {
        if self.in_defined_probe {
            return false;
        }
        let Some(cur) = self.modules.get(&self.cur_mod) else {
            return false;
        };
        let mut found_mods: Vec<(String, &'static str)> = Vec::new();
        for imp in &cur.imports {
            if imp == "__prelude__" || imp == &self.cur_mod {
                continue;
            }
            let Some(im) = self.modules.get(imp) else {
                continue;
            };
            let kind_label = if im.fns.contains_key(name) {
                Some("Functions")
            } else if im.macros.contains_key(name) {
                Some("Macros")
            } else if im.globals.contains_key(name) || im.consts.contains_key(name) {
                Some("Globals")
            } else if im.fn_aliases.contains_key(name) || im.expr_aliases.contains_key(name) {
                Some("Aliases")
            } else if im.faults.contains_key(name) {
                Some("Faults")
            } else {
                None
            };
            if let Some(lbl) = kind_label
                && self.is_module_visible_from_current_unit(imp, false)
                && self.is_item_accessible(imp, name)
            {
                found_mods.push((imp.clone(), lbl));
            }
        }
        if let Some((first_mod, lbl)) = found_mods.first() {
            let short = first_mod.rsplit("::").next().unwrap_or(first_mod.as_str());
            if found_mods.len() > 1 {
                self.err(
                    span,
                    format!("The symbol `{name}` needs a path prefix (e.g. '{short}::{name}')."),
                );
            } else {
                self.err(
                    span,
                    format!(
                        "{lbl} from other modules must be prefixed with the module name, please use {short}::{name} instead."
                    ),
                );
            }
            return true;
        }
        false
    }

    pub(crate) fn record_declared_module_hierarchy(&mut self, mname: &str) {
        let mut cur = mname;
        loop {
            if !cur.is_empty() {
                self.all_declared_modules.insert(String::from(cur));
            }
            if let Some((parent, _)) = cur.rsplit_once("::") {
                cur = parent;
            } else {
                break;
            }
        }
    }

    pub(crate) fn validate_concrete_sections_pass1(
        &mut self,
        concrete_sections: &[(usize, String, ModuleSection)],
    ) {
        let mut all_mods = self.all_declared_modules.clone();
        for m in self.all_known_module_names() {
            all_mods.insert(m);
        }
        let mod_exists = |target: &str| -> bool { all_mods.contains(target) };
        for (uidx, mname, sec) in concrete_sections {
            let ext_only = self.unit_external_only.get(*uidx).copied().unwrap_or(false);
            if ext_only {
                for d in &sec.decls {
                    if let TopDecl::Alias(al) = d
                        && let AliasTarget::Module(ref path) = al.target
                    {
                        self.unit_module_aliases
                            .entry(mname.clone())
                            .or_default()
                            .entry(*uidx)
                            .or_default()
                            .insert(al.name.clone(), path.join("::"));
                    }
                }
                continue;
            }
            self.cur_unit_idx = *uidx;
            self.cur_mod = mname.clone();
            if !self.attrs_enabled(&sec.attrs) {
                continue;
            }
            // Validate module-level `@cname(...)` string constant (`string_module_attributes.c3`).
            for a in &sec.attrs {
                if a.name == "cname" {
                    if a.args.len() != 1 {
                        self.err(a.span, "Expected a single constant string in '@cname'.");
                    } else if !matches!(self.eval_const_expr(&a.args[0]), Some(ConstVal::String(_)))
                    {
                        self.err(a.span, "Expected a constant string in '@cname'.");
                    }
                }
            }
            // Validate imports in this section.
            for imp in &sec.imports {
                let imp_mod = imp.path.join("::");
                if imp_mod == *mname {
                    self.err(imp.span, "Importing the current module is not allowed.");
                } else if !mod_exists(&imp_mod) {
                    self.err(
                        imp.span,
                        format!("No module named '{imp_mod}' could be found."),
                    );
                }
            }
            // Validate module aliases, panic-module reserved names, `@const` macros, and `compiler-rt` restrictions.
            let is_rt = self.is_compiler_rt_mod(mname);
            let is_panic_mod = mname == "std::core::runtime::panics";
            let sec_is_local = has_attr(&sec.attrs, "local");
            let decls = self.flatten_ct_top_decls_inner(&sec.decls, true);
            for decl in &decls {
                if is_panic_mod {
                    let (dname, dattrs, dspan) = match decl {
                        TopDecl::Fn(f) if f.receiver_type.is_none() => {
                            (Some(f.name.as_str()), &f.attrs[..], f.span)
                        }
                        TopDecl::GlobalVar(gv) => (Some(gv.name.as_str()), &gv.attrs[..], gv.span),
                        TopDecl::Const(c) => (Some(c.name.as_str()), &c.attrs[..], c.span),
                        TopDecl::Macro(m) if m.receiver_type.is_none() => {
                            (Some(m.name.as_str()), &m.attrs[..], m.span)
                        }
                        _ => (None, &[][..], sec.span),
                    };
                    if let Some(nm) = dname {
                        let exp = self.expand_attrs(dattrs);
                        self.check_panic_module_reserved_name(
                            nm,
                            sec_is_local || has_attr(&exp, "local"),
                            dspan,
                        );
                    }
                }
                if let TopDecl::Macro(m) = decl {
                    if let Some(ref dc) = m.doc_contracts {
                        self.check_contracts_no_rethrow(&dc.clauses);
                    }
                    let m_attrs = self.expand_attrs(&m.attrs);
                    if has_attr(&m_attrs, "const") {
                        if let Some(ref rt) = m.ret {
                            if matches!(rt.kind, TypeExprKind::Prim(crate::c3::ast::PrimType::Void))
                            {
                                self.err(m.span, "'@const' macros must return a constant value.");
                            } else if let TypeExprKind::Optional(ref inner) = rt.kind
                                && matches!(
                                    inner.kind,
                                    TypeExprKind::Prim(crate::c3::ast::PrimType::Void)
                                )
                            {
                                self.err(m.span, "'@const' macros may not return 'void?'.");
                            }
                        }
                        if let crate::c3::ast::FnBody::Block(ref stmts, _) = m.body
                            && stmts_contain_bare_return(stmts)
                        {
                            self.err(m.span, "'@const' macros must provide a return value.");
                        }
                    }
                }
                match decl {
                    TopDecl::Alias(al) => {
                        if let AliasTarget::Module(ref path) = al.target {
                            let target_mod = path.join("::");
                            if !mod_exists(&target_mod) {
                                self.err(
                                    al.span,
                                    format!("No module named '{target_mod}' could be found."),
                                );
                            }
                            let map = self
                                .unit_module_aliases
                                .entry(mname.clone())
                                .or_default()
                                .entry(*uidx)
                                .or_default();
                            if map.insert(al.name.clone(), target_mod).is_some() {
                                self.err(al.span, "The module alias must be unique.");
                            }
                        }
                    }
                    TopDecl::Interface(iface) if is_rt => {
                        self.err(iface.span, "Interfaces may not be used in compiler-rt.");
                    }
                    TopDecl::GlobalVar(gv) if is_rt => {
                        if gv.is_tlocal {
                            self.err(gv.span, "Thread locals may not be used in compiler-rt.");
                        }
                        if gv.is_extern {
                            self.err(gv.span, "Extern globals are not allowed in compiler-rt.");
                        }
                    }
                    TopDecl::Fn(f) if is_rt => {
                        if f.is_extern {
                            self.err(f.span, "Extern functions are not allowed in compiler-rt.");
                        }
                        let f_attrs = self.expand_attrs(&f.attrs);
                        if has_attr(&f_attrs, "dynamic") {
                            self.err(f.span, "'@dynamic' methods may not be used in compiler-rt.");
                        }
                        if has_attr(&f_attrs, "init") || has_attr(&f_attrs, "finalizer") {
                            self.err(
                                f.span,
                                "Functions with '@init' and '@finalizer' may not be used in compiler-rt.",
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Check section attributes once even when no declaration uses them.
    pub(super) fn check_link_attr(&mut self, a: &Attribute) {
        if a.args.is_empty() {
            self.err(a.span, "Expected at least one constant string in '@link'.");
        } else {
            let first_is_bool = matches!(self.eval_const_expr(&a.args[0]), Some(ConstVal::Bool(_)));
            let str_start = usize::from(first_is_bool);
            if str_start >= a.args.len() {
                self.err(a.span, "Expected a constant string here in '@link'.");
            }
            for arg in &a.args[str_start..] {
                if !matches!(self.eval_const_expr(arg), Some(ConstVal::String(_))) {
                    self.err(arg.span, "Expected a constant string here in '@link'.");
                }
            }
        }
    }

    /// Check tags on members, parameters and locals as well as top-level
    /// declarations. Local expressions need the current lexical scope.
    pub(super) fn check_nested_tags(&mut self, attrs: &[Attribute]) -> super::Tags {
        let tags = self.collect_tag_attrs(attrs);
        for a in &tags.attrs {
            self.check_tag_attr(a);
        }
        tags
    }

    pub(super) fn check_constant_attrs(&mut self, attrs: &[Attribute]) {
        for a in attrs.iter().filter(|a| a.name == "tag") {
            self.err(a.span, "'@tag' is not a valid constant attribute.");
        }
    }

    fn check_tag_attr(&mut self, a: &Attribute) {
        let [key, value] = a.args.as_slice() else {
            self.err(a.span, "'@tag' requires two arguments.");
            return;
        };
        if !matches!(self.eval_const_expr(key), Some(ConstVal::String(_))) {
            self.err(
                key.span,
                "Expected a constant string here, usage is: '@tag(name, value)'.",
            );
        }
        if self.pass4_complete {
            self.check_tag_value(value);
        } else {
            self.pending_tag_value_checks.push((
                self.cur_mod.clone(),
                self.cur_unit_idx,
                value.clone(),
            ));
        }
    }

    fn check_tag_value(&mut self, value: &crate::c3::ast::Expr) {
        if self.eval_const_expr(value).is_none() {
            self.err(
                value.span,
                "Expected a constant value here, usage is: '@tag(name, value)'.",
            );
        }
    }

    /// The libraries the `@link` attributes in `attrs` and `sec_attrs` name:
    /// each one's strings, unless its first argument is a constant `false`.
    pub(crate) fn link_names(
        &mut self,
        attrs: &[Attribute],
        sec_attrs: &[Attribute],
    ) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for a in attrs.iter().chain(sec_attrs).filter(|a| a.name == "link") {
            let cond = a.args.first().and_then(|e| match self.eval_const_expr(e) {
                Some(ConstVal::Bool(b)) => Some(b),
                _ => None,
            });
            if cond == Some(false) {
                continue;
            }
            for arg in &a.args[usize::from(cond.is_some())..] {
                if let Some(ConstVal::String(s)) = self.eval_const_expr(arg) {
                    let name = String::from_utf8_lossy(&s).into_owned();
                    if !out.contains(&name) {
                        out.push(name);
                    }
                }
            }
        }
        out
    }

    pub(crate) fn check_common_decl_attrs(
        &mut self,
        attrs: &[Attribute],
        is_extern_fn: Option<bool>,
        span: Span,
    ) {
        if has_attr(attrs, "inline") && has_attr(attrs, "noinline") {
            self.err(span, "'@inline' and '@noinline' cannot be combined.");
        }
        if has_attr(attrs, "used") && has_attr(attrs, "unused") {
            self.err(span, "'@used' and '@unused' cannot be combined.");
        }
        if has_attr(attrs, "nodiscard") && has_attr(attrs, "noreturn") {
            self.err(span, "'@nodiscard' and '@noreturn' cannot be combined.");
        }
        let mut ext_name_count = 0usize;
        for a in attrs {
            match a.name.as_str() {
                "cname" | "asmname" => {
                    ext_name_count += 1;
                    let s = self.eval_attr_string(core::slice::from_ref(a), &a.name);
                    if s.as_deref().is_none_or(str::is_empty) {
                        self.err(
                            a.span,
                            format!("'@{}' requires a non-empty constant string.", a.name),
                        );
                    }
                }
                "export" if !a.args.is_empty() => {
                    ext_name_count += 1;
                    let s = self.eval_attr_string(core::slice::from_ref(a), "export");
                    if s.as_deref().is_none_or(str::is_empty) {
                        self.err(a.span, "'@export' requires a non-empty constant string.");
                    }
                }
                "wasm" => {
                    ext_name_count += 1;
                    if a.args.len() > 2 {
                        self.err(a.span, "Too many arguments to '@wasm'.");
                    } else if a.args.len() == 2 && is_extern_fn == Some(false) {
                        self.err(
                            a.span,
                            "Specifying a wasm import module is only valid on extern functions.",
                        );
                    }
                }
                "link" => self.check_link_attr(a),
                "section" => {
                    if let Some(sec_str) =
                        self.eval_attr_string(core::slice::from_ref(a), "section")
                    {
                        if self.target.binary_format() == crate::BinaryFormat::MachO {
                            let parts: Vec<&str> = sec_str.split(',').collect();
                            if parts.len() < 2 {
                                self.err(
                                    a.span,
                                    "Mach-o requires 'segment,section' as the format.",
                                );
                            } else if parts.len() > 4 {
                                self.err(
                                    a.span,
                                    "Too many parts to the Mach-o section description.",
                                );
                            } else {
                                let seg = parts[0].trim();
                                let sname = parts[1].trim();
                                if seg.is_empty() || sname.is_empty() {
                                    self.err(
                                        a.span,
                                        "Mach-o requires 'segment,section' as the format.",
                                    );
                                } else if seg.len() > 16 || sname.len() > 16 {
                                    self.err(
                                        a.span,
                                        "Mach-o requires the section and segment to be at most 16 characters.",
                                    );
                                }
                            }
                        }
                    } else {
                        self.err(a.span, "Expected a constant string in '@section'.");
                    }
                }
                "tag" => self.check_tag_attr(a),
                _ => {}
            }
        }
        if ext_name_count > 1 {
            self.err(
                span,
                "Conflicting external name attributes ('@cname', '@asmname', '@export', '@wasm').",
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_fn_decl_validation(
        &mut self,
        mname: &str,
        f: &FnDecl,
        f_attrs: &[Attribute],
        sec_attrs: &[Attribute],
        receiver: Option<TypeId>,
        ret: TypeId,
        params: &[FnParamSig],
        fid: FnId,
    ) {
        if !self.in_defined_probe {
            let links = self.link_names(f_attrs, sec_attrs);
            if !links.is_empty() {
                self.fn_links.insert(fid, links);
            }
        }
        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        if ext_only || self.in_defined_probe {
            return;
        }
        self.check_common_decl_attrs(f_attrs, Some(f.is_extern || f.body.is_none()), f.span);
        self.eval_align_attr(f_attrs, f.span);
        self.check_contracts_no_rethrow(&f.contracts);
        let unw_ret = self.types.unwrap_optional(ret);
        if unw_ret == TypeId::CT_UNTYPED_LIST {
            self.err(
                f.ret.span,
                "A function may not return an untyped list, only macros may do so.",
            );
        } else if unw_ret == TypeId::CT_MEMBER_REF {
            self.err(f.ret.span, "A function may not return a member reference.");
        } else if unw_ret.is_ct_only() {
            self.err(
                f.ret.span,
                "A function may not return a compile-time-only type.",
            );
        }
        if let Some(ref dc) = f.doc_contracts {
            if dc.is_pure {
                self.pure_fns.insert(fid);
            }
            let has_va = f.is_variadic
                || f.params
                    .iter()
                    .any(|p| p.is_vararg_typed || p.is_vararg_untyped);
            let mut seen_p = BTreeSet::new();
            for cp in &dc.params {
                if cp.name == "..." && !has_va {
                    self.err(
                        cp.span,
                        "Variadic '@param ...' contracts are only allowed on macros and functions with variadic parameters.",
                    );
                } else if !seen_p.insert(cp.name.clone()) {
                    self.err(
                        cp.span,
                        format!("'@param' for `{}` may not be repeated.", cp.name),
                    );
                }
            }
        }
        for a in f_attrs {
            match a.name.as_str() {
                "init" | "finalizer" => {
                    if ret != TypeId::VOID || !params.is_empty() || f.is_variadic {
                        self.err(
                            a.span,
                            "'@init' and '@finalizer' functions may only have signature `fn void()`.",
                        );
                    }
                    if let Some(extra) = a.args.get(1) {
                        self.err(extra.span, "Too many arguments for the attribute.");
                    } else if let Some(arg0) = a.args.first() {
                        match self.eval_const_expr(arg0) {
                            Some(ConstVal::Int(1..=65535) | ConstVal::Uint(1..=65535)) => {}
                            Some(ConstVal::Int(_) | ConstVal::Uint(_)) => {
                                self.err(a.span, "The priority must be a value between 1 and 65535")
                            }
                            _ => self.err(
                                arg0.span,
                                "Expected an integer compile time constant value.",
                            ),
                        }
                    }
                }
                "test" | "benchmark" => {
                    if !params.is_empty() || f.is_variadic || receiver.is_some() {
                        self.err(
                            a.span,
                            "'@test' and '@benchmark' functions may not take any parameters.",
                        );
                    }
                }
                "dynamic" => {
                    if let Some(recv) = receiver {
                        if recv == TypeId::ANY {
                            self.err(a.span, "'any' may not implement '@dynamic' methods.");
                        } else if self.types.is_interface(recv) {
                            self.err(a.span, "Interfaces may not implement '@dynamic' methods.");
                        } else if params.first().is_none_or(|p0| !self.types.is_ptr(p0.ty)) {
                            self.err(
                                a.span,
                                "The first parameter of a '@dynamic' method must always be a pointer.",
                            );
                        }
                    }
                }
                "operator" | "operator_s" | "operator_r" => {
                    if f.is_variadic
                        || f.params
                            .iter()
                            .any(|p| p.is_vararg_typed || p.is_vararg_untyped)
                    {
                        self.err(a.span, "Methods with '@operator' may not be variadic.");
                    }
                    if let Some(recv) = receiver
                        && !self.is_user_defined_type(recv)
                    {
                        self.err(a.span, "Only user-defined types may have overloads.");
                    }
                }
                _ => {}
            }
        }
        if let Some(recv) = receiver {
            if recv == TypeId::ANY && matches!(f.name.as_str(), "type" | "ptr") {
                self.err(
                    f.span,
                    format!("`{}` is not a valid method name on `any`.", f.name),
                );
            }
            if !f.name.starts_with("__macop_") {
                let is_weak = has_attr(f_attrs, "weak") || has_attr(sec_attrs, "weak");
                if !is_weak && self.methods.contains_key(&(recv, f.name.clone())) {
                    self.err(
                        f.span,
                        format!(
                            "Method `{}` is already defined for `{}`.",
                            f.name,
                            self.types.type_name(recv)
                        ),
                    );
                }
            }
        } else {
            // Free function `@weak` / duplicate checks.
            let vis = visibility_of(f_attrs, sec_attrs);
            if vis != Visibility::Local {
                let is_weak = has_attr(f_attrs, "weak") || has_attr(sec_attrs, "weak");
                let key = (String::from(mname), f.name.clone());
                if is_weak {
                    if let Some(&(prev_fid, prev_sp, prev_cnt, replaced)) = self.weak_fns.get(&key)
                    {
                        if !self.fn_sigs_match(prev_fid, ret, params, f.is_variadic) {
                            self.err(
                                f.span,
                                format!(
                                    "The definition for `{}` doesn't match the replaced definition.",
                                    f.name
                                ),
                            );
                        } else if !replaced {
                            self.weak_fns.insert(
                                key,
                                (prev_fid, prev_sp, prev_cnt.saturating_add(1), false),
                            );
                        }
                    } else if let Some(&prev_fid) =
                        self.modules.get(mname).and_then(|m| m.fns.get(&f.name))
                    {
                        if !self.fn_sigs_match(prev_fid, ret, params, f.is_variadic) {
                            self.err(
                                f.span,
                                format!(
                                    "The definition for `{}` doesn't match the replaced definition.",
                                    f.name
                                ),
                            );
                        }
                    } else {
                        self.weak_fns.insert(key, (fid, f.span, 1, false));
                    }
                } else if let Some(&(wfid, wsp, wcnt, replaced)) = self.weak_fns.get(&key) {
                    if replaced {
                        self.err(f.span, format!("Duplicate definition of `{}`.", f.name));
                    } else {
                        if !self.fn_sigs_match(wfid, ret, params, f.is_variadic) {
                            self.err(
                                f.span,
                                format!(
                                    "The definition for `{}` doesn't match the replaced @weak definition.",
                                    f.name
                                ),
                            );
                        }
                        self.weak_fns.insert(key, (fid, wsp, wcnt, true));
                    }
                } else if self
                    .modules
                    .get(mname)
                    .is_some_and(|m| m.fns.contains_key(&f.name))
                {
                    self.err(f.span, format!("Duplicate definition of `{}`.", f.name));
                } else {
                    self.weak_fns.insert(key, (fid, f.span, 0, true));
                }
            }
        }
    }

    fn fn_sigs_match(
        &self,
        existing_fid: FnId,
        ret: TypeId,
        params: &[FnParamSig],
        is_variadic: bool,
    ) -> bool {
        let ex = &self.fn_sigs[existing_fid.0 as usize];
        ex.ret == ret
            && ex.is_variadic == is_variadic
            && ex.params.len() == params.len()
            && ex
                .params
                .iter()
                .zip(params.iter())
                .all(|(a, b)| a.ty == b.ty && a.vararg_elem == b.vararg_elem)
    }

    pub(crate) fn is_user_defined_type(&self, tid: TypeId) -> bool {
        matches!(
            self.types.get(tid).kind,
            TypeKind::Struct(_)
                | TypeKind::Enum(_)
                | TypeKind::Bitstruct(_)
                | TypeKind::Distinct { .. }
                | TypeKind::Interface(_)
        )
    }

    pub(crate) fn check_macro_decl_validation(
        &mut self,
        mname: &str,
        m: &MacroDecl,
        sec_attrs: &[Attribute],
    ) {
        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        if ext_only || self.in_defined_probe {
            return;
        }
        let m_attrs = self.expand_attrs(&m.attrs);
        self.check_common_decl_attrs(&m_attrs, None, m.span);
        self.format_index(&m_attrs);
        let is_at_or_safe = m.name.starts_with('@') || has_attr(&m_attrs, "safemacro");
        if !m.name.starts_with('@') && m.body_param.is_some() {
            self.err(
                m.span,
                "Names of macros with a trailing '@body' must start with '@'.",
            );
        }
        if !is_at_or_safe && m.params.iter().any(|p| p.kind == MacroParamKind::Expr) {
            self.err(
                m.span,
                "Expression parameters are not allowed in function-like macros. Prefix the macro name with '@'.",
            );
        }
        for a in &m_attrs {
            if matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r") {
                if m.is_variadic || m.params.iter().any(|p| p.is_vararg_typed) {
                    self.err(a.span, "Methods with '@operator' may not be variadic.");
                }
                if let Some(ref recv_te) = m.receiver_type {
                    let rtid = self.resolve_type(recv_te);
                    if !self.is_user_defined_type(rtid) {
                        self.err(a.span, "Only user-defined types may have overloads.");
                    }
                }
            }
        }
        if let Some(ref recv_te) = m.receiver_type {
            let rtid = self.resolve_type(recv_te);
            let is_weak = has_attr(&m_attrs, "weak") || has_attr(sec_attrs, "weak");
            if !is_weak && self.macro_methods.contains_key(&(rtid, m.name.clone())) {
                self.err(
                    m.span,
                    format!(
                        "Macro method `{}` is already defined for `{}`.",
                        m.name,
                        self.types.type_name(rtid)
                    ),
                );
            }
        } else {
            let _ = mname;
        }
    }

    pub(crate) fn check_alias_validation(
        &mut self,
        mname: &str,
        uidx: usize,
        al: &AliasDecl,
        sec_attrs: &[Attribute],
    ) {
        let ext_only = self.unit_external_only.get(uidx).copied().unwrap_or(false);
        if ext_only || !self.attrs_enabled(&al.attrs) {
            return;
        }
        let is_fn_type_alias = matches!(
            al.target,
            AliasTarget::Type(ref te)
                | AliasTarget::CondType {
                    then_ty: ref te,
                    ..
                }
                if matches!(te.kind, TypeExprKind::FnPtr { .. })
        );
        for a in &al.attrs {
            let valid = matches!(
                a.name.as_str(),
                "builtin"
                    | "deprecated"
                    | "if"
                    | "feat"
                    | "local"
                    | "private"
                    | "public"
                    | "weak"
                    | "tag"
            ) || (is_fn_type_alias
                && matches!(
                    a.name.as_str(),
                    "callconv" | "noreturn" | "maydiscard" | "nodiscard"
                ));
            if !valid {
                self.err(
                    a.span,
                    format!("'@{}' is not a valid alias attribute.", a.name),
                );
            }
        }
        if al.name == "main" {
            self.err(
                al.span,
                "'main' is reserved and cannot be used as an alias.",
            );
            return;
        }
        if matches!(al.target, AliasTarget::Module(_)) {
            return;
        }
        let is_weak = has_attr(&al.attrs, "weak") || has_attr(sec_attrs, "weak");
        let vis = visibility_of(&al.attrs, sec_attrs);
        if !is_weak
            && vis != Visibility::Local
            && !self.generic_inst_mods.contains(mname)
            && !self
                .declared_mod_types
                .insert((String::from(mname), al.name.clone()))
        {
            self.err(
                al.span,
                format!("'{}' would shadow a previous declaration.", al.name),
            );
        }
        let is_type_name = is_type_ident_name(&al.name);
        let is_const_name = !al.name.starts_with('@') && is_valid_const_name(&al.name);
        match &al.target {
            AliasTarget::Type(te) | AliasTarget::CondType { then_ty: te, .. } => {
                if !is_type_name {
                    self.err(
                        al.span,
                        "To alias a type, the alias name must start with an uppercase letter and contain at least one lowercase letter.",
                    );
                }
                if matches!(
                    te.kind,
                    TypeExprKind::InferredArray(_) | TypeExprKind::InferredVector(_)
                ) {
                    self.err(te.span, "Inferred array/vector types cannot be aliased.");
                }
                if is_weak
                    && let TypeExprKind::Named { path, generic_args } = &te.kind
                    && generic_args.is_empty()
                {
                    let target_pair = if path.len() == 1 {
                        self.lookup_type_in_scope_with_mod(&path[0])
                            .map(|(tm, _)| (tm, path[0].clone()))
                    } else {
                        let p = path[..path.len() - 1].join("::");
                        let leaf = path.last().unwrap().clone();
                        self.lookup_type_qualified_with_mod(&p, &leaf)
                            .map(|(tm, _)| (tm, leaf))
                    };
                    if let Some(tp) = target_pair {
                        self.weak_type_aliases
                            .insert((String::from(mname), al.name.clone()), tp);
                    }
                }
            }
            AliasTarget::ConstType(expr) => {
                if !matches!(self.eval_const_expr(expr), Some(ConstVal::Typeid(_))) {
                    self.err(
                        al.span,
                        "A type alias requires a type or a constant typeid.",
                    );
                }
            }
            AliasTarget::Path { path, generic_args } => {
                let leaf = path.last().map(String::as_str).unwrap_or("");
                if leaf.starts_with('@') && !al.name.starts_with('@') {
                    self.err(al.span, "An at-macro alias must also start with '@'.");
                }
                let leaf_is_const = is_valid_const_name(leaf);
                let leaf_is_type = is_type_ident_name(leaf) && generic_args.is_empty();
                if leaf_is_type && !is_type_name {
                    self.err(
                        al.span,
                        "To alias a type, the alias name must be a TypeIdent.",
                    );
                } else if is_const_name && !leaf_is_const {
                    self.err(al.span, "An all-uppercase alias must alias a constant.");
                } else if !is_const_name && !is_type_name && leaf_is_const {
                    self.err(
                        al.span,
                        "An alias starting with a lowercase letter cannot alias a constant.",
                    );
                }
                // `@local` target cannot be exposed via non-`@local` alias (`alias_visibility_forbidden.c3`).
                if vis != Visibility::Local && path.len() == 1 {
                    let is_target_local = self
                        .modules
                        .get(mname)
                        .and_then(|m| m.item_vis.get(leaf))
                        .is_some_and(|(tv, _)| *tv == Visibility::Local);
                    if is_target_local {
                        self.err(
                            al.span,
                            format!(
                                "A @local symbol like `{leaf}` cannot be aliased by a non-@local alias."
                            ),
                        );
                    }
                }
            }
            AliasTarget::Expr(expr) => {
                if let ExprKind::Field {
                    name: mname_leaf, ..
                } = &expr.kind
                    && mname_leaf.starts_with('@')
                    && !al.name.starts_with('@')
                {
                    self.err(al.span, "An at-macro alias must also start with '@'.");
                }
                self.check_alias_expr_target(mname, uidx, al, expr, is_const_name);
            }
            AliasTarget::Module(_) => {}
        }
    }

    fn check_alias_expr_target(
        &mut self,
        mname: &str,
        uidx: usize,
        al: &AliasDecl,
        expr: &Expr,
        is_const_name: bool,
    ) {
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        self.cur_mod = String::from(mname);
        self.cur_unit_idx = uidx;
        match &expr.kind {
            ExprKind::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                for branch in [then_expr.as_ref(), else_expr.as_ref()] {
                    if let ExprKind::Ident(id) = &branch.kind
                        && is_valid_const_name(id)
                        && !is_const_name
                    {
                        self.err(
                            al.span,
                            "An alias starting with a lowercase letter cannot alias a constant.",
                        );
                    }
                }
            }
            ExprKind::CtTernary {
                cond,
                then_expr,
                else_expr,
            } => {
                let chosen = if self
                    .eval_const_expr(cond)
                    .is_some_and(|cv| super::const_is_truthy(&cv))
                {
                    then_expr.as_ref()
                } else {
                    else_expr.as_ref()
                };
                if let ExprKind::Ident(id) = &chosen.kind
                    && is_valid_const_name(id)
                    && !is_const_name
                {
                    self.err(
                        al.span,
                        "An alias starting with a lowercase letter cannot alias a constant.",
                    );
                }
            }
            ExprKind::Elvis { lhs, rhs } => {
                for branch in [lhs.as_ref(), rhs.as_ref()] {
                    if let ExprKind::Ident(id) = &branch.kind
                        && self.lookup_fn_in_scope(id).is_some()
                    {
                        self.err(
                            branch.span,
                            "A function name cannot be used as a value, did you want to pass it by pointer?",
                        );
                    }
                }
            }
            _ => {}
        }
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
    }

    pub(crate) fn fold_weak_type_alias<'a>(
        &'a self,
        mut mod_name: &'a str,
        mut type_name: &'a str,
    ) -> (&'a str, &'a str) {
        for _ in 0..self.weak_type_aliases.len() {
            let key = (String::from(mod_name), String::from(type_name));
            if let Some((tm, tn)) = self.weak_type_aliases.get(&key) {
                mod_name = tm.as_str();
                type_name = tn.as_str();
            } else {
                break;
            }
        }
        (mod_name, type_name)
    }

    pub(crate) fn record_weak_type_alias_early(&mut self, mname: &str, al: &AliasDecl) {
        if !has_attr(&al.attrs, "weak") {
            return;
        }
        let (AliasTarget::Type(te) | AliasTarget::CondType { then_ty: te, .. }) = &al.target else {
            return;
        };
        if let TypeExprKind::Named { path, generic_args } = &te.kind
            && generic_args.is_empty()
        {
            let target_pair = if path.len() == 1 {
                self.lookup_type_in_scope_with_mod(&path[0])
                    .map(|(tm, _)| (tm, path[0].clone()))
            } else {
                let p = path[..path.len() - 1].join("::");
                let leaf = path.last().unwrap().clone();
                self.lookup_type_qualified_with_mod(&p, &leaf)
                    .map(|(tm, _)| (tm, leaf))
            };
            if let Some(tp) = target_pair {
                self.weak_type_aliases
                    .insert((String::from(mname), al.name.clone()), tp);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_declared_mod_type(
        &mut self,
        mname: &str,
        tname: &str,
        item_attrs: &[Attribute],
        sec_attrs: &[Attribute],
        tid: Option<TypeId>,
        allow_mustinit: bool,
        span: Span,
    ) {
        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        if ext_only && item_attrs.is_empty() {
            return;
        }
        let exp = self.expand_attrs(item_attrs);
        if !ext_only && !self.in_defined_probe {
            self.check_common_decl_attrs(&exp, None, span);
        }
        if allow_mustinit
            && has_attr(&exp, "mustinit")
            && let Some(t) = tid
        {
            self.mustinit_types.insert(t);
        }
        if ext_only || self.in_defined_probe {
            return;
        }
        let vis = visibility_of(&exp, sec_attrs);
        let is_weak = has_attr(&exp, "weak") || has_attr(sec_attrs, "weak");
        if vis != Visibility::Local
            && !is_weak
            && !self
                .declared_mod_types
                .insert((String::from(mname), String::from(tname)))
        {
            self.err(span, format!("Duplicate definition of `{tname}`."));
        }
    }

    pub(crate) fn check_ambiguous_unqualified_type(
        &mut self,
        name: &str,
        span: Span,
    ) -> Option<(String, TypeId)> {
        let eff_unit = self.eff_unit_idx();
        if let Some(m) = self.modules.get(&self.cur_mod) {
            if !m.local_types.is_empty()
                && let Some(&tid) = m.local_types.get(&(eff_unit, String::from(name)))
            {
                return Some((self.cur_mod.clone(), tid));
            }
            if let Some(&tid) = m.types.get(name)
                && self.is_item_accessible(&self.cur_mod, name)
            {
                return Some((self.cur_mod.clone(), tid));
            }
            // Builtin prelude (`@builtin` types without a path) takes priority before imports.
            if let Some(&tid) = self
                .modules
                .get("__prelude__")
                .and_then(|p| p.types.get(name))
            {
                return Some((String::from("__prelude__"), tid));
            }
            let mut cands: Vec<(String, TypeId)> = Vec::new();
            for imp in &m.imports {
                if imp == "__prelude__" || imp == &self.cur_mod {
                    continue;
                }
                if let Some(&tid) = self.modules.get(imp).and_then(|im| im.types.get(name))
                    && self.is_module_visible_from_current_unit(imp, false)
                    && self.is_item_accessible(imp, name)
                {
                    cands.push((imp.clone(), tid));
                }
            }
            if cands.len() == 1 {
                return cands.into_iter().next();
            }
            if cands.len() > 1 {
                // Prefer non-`std::core*` user modules over `std::core*` (`prefer_non_core.c3`).
                let is_core = |mn: &str| mn == "std::core" || mn.starts_with("std::core::");
                if cands.iter().any(|(mn, _)| !is_core(mn)) {
                    cands.retain(|(mn, _)| !is_core(mn));
                }
                // Prefer non-generic-instantiation modules over instantiated generic modules.
                if cands
                    .iter()
                    .any(|(mn, _)| !self.generic_inst_mods.contains(mn))
                {
                    cands.retain(|(mn, _)| !self.generic_inst_mods.contains(mn));
                }
                let (first_mod, first_tid) = cands[0].clone();
                let first_folded = self.fold_weak_type_alias(&first_mod, name);
                let first_folded_owned =
                    (String::from(first_folded.0), String::from(first_folded.1));
                let mut conflict_mod: Option<String> = None;
                for (other_mod, _) in &cands[1..] {
                    let other_folded = self.fold_weak_type_alias(other_mod, name);
                    if (other_folded.0, other_folded.1)
                        != (first_folded_owned.0.as_str(), first_folded_owned.1.as_str())
                    {
                        conflict_mod = Some(other_mod.clone());
                        break;
                    }
                }
                if let Some(other_mod) = conflict_mod {
                    self.err(
                        span,
                        format!(
                            "The type '{name}' is defined in both '{first_mod}' and '{other_mod}', please use either {first_mod}::{name} or {other_mod}::{name} to resolve the ambiguity."
                        ),
                    );
                }
                return Some((first_mod, first_tid));
            }
        }
        self.lookup_type_in_scope_with_mod(name)
    }

    pub(crate) fn check_ambiguous_operator_candidates(
        &mut self,
        ty: TypeId,
        kind: super::OperatorKind,
        rty: TypeId,
        symmetric: bool,
        span: Span,
    ) {
        let map = if symmetric {
            &self.symmetric_ops
        } else {
            &self.operators
        };
        let mut cands = alloc::vec![ty];
        if let Some(d) = self.types.ptr_elem(ty) {
            cands.push(d);
        }
        let u = self.types.unwrap_distinct(ty);
        if u != ty {
            cands.push(u);
        }
        for &c in &cands {
            if let Some(fids) = map.get(&(c, kind)) {
                let has_exact = fids.iter().any(|&fid| {
                    self.fn_sigs[fid.0 as usize]
                        .params
                        .get(1)
                        .is_some_and(|p1| {
                            p1.ty == rty || self.types.unwrap_inline_distinct(rty) == p1.ty
                        })
                });
                if has_exact {
                    return;
                }
                let mut conv_param_tys: Vec<TypeId> = Vec::new();
                for &fid in fids {
                    if let Some(p1) = self.fn_sigs[fid.0 as usize].params.get(1)
                        && self.can_implicitly_convert(rty, p1.ty)
                        && !conv_param_tys.contains(&p1.ty)
                    {
                        conv_param_tys.push(p1.ty);
                    }
                }
                if conv_param_tys.len() > 1 {
                    self.err(
                        span,
                        "This operator expression is ambiguous and has more than one candidate method.",
                    );
                    return;
                }
            }
        }
    }

    pub(crate) fn check_pure_call(&mut self, fid: Option<FnId>, is_pure_call: bool, span: Span) {
        if self.in_unevaluated_context {
            return;
        }
        if self.cur_fn_is_pure
            && !is_pure_call
            && self.macro_depth == 0
            && !fid.is_some_and(|f| self.pure_fns.contains(&f))
        {
            self.err(
                span,
                "Only '@pure' functions may be called, you can override this with an attribute.",
            );
        }
    }

    pub(crate) fn check_pure_global(&mut self, gid: crate::c3::hir::GlobalId, span: Span) {
        if self.in_unevaluated_context {
            return;
        }
        if self.cur_fn_is_pure && !self.globals[gid.0 as usize].is_const {
            self.err(span, "'@pure' functions may not access globals.");
        }
    }

    fn record_weak_or_strong_item<T: Copy + PartialEq>(
        table: &mut alloc::collections::BTreeMap<(String, String), Definition<T>>,
        key: (String, String),
        value: T,
        is_weak: bool,
        unit: usize,
        span: Span,
        mismatch_msg: impl FnOnce(T) -> String,
    ) -> Result<bool, (usize, Span, String)> {
        if let Some(prev) = table.get_mut(&key) {
            if !is_weak && prev.strong {
                return Err((
                    prev.unit,
                    prev.span,
                    format!("'{}' would shadow a previous declaration.", key.1),
                ));
            }
            if prev.value != value {
                return Err((prev.unit, prev.span, mismatch_msg(prev.value)));
            }
            if is_weak {
                prev.weak_count = prev.weak_count.saturating_add(1);
                return Ok(false);
            }
        }
        table.insert(
            key,
            Definition {
                value,
                unit,
                span,
                weak_count: u32::from(is_weak),
                strong: !is_weak,
            },
        );
        Ok(true)
    }

    fn check_definition(
        &mut self,
        span: Span,
        result: Result<bool, (usize, Span, String)>,
    ) -> bool {
        match result {
            Ok(keep) => keep,
            Err((unit, prev, message)) => {
                self.err(span, message);
                if let Some(map) = self.unit_line_maps.get(unit) {
                    let file = self.unit_files.get(unit).map_or("", String::as_str);
                    let src = self.unit_sources.get(unit).map_or("", String::as_str);
                    let (loc, source_line) = crate::c3::diag::locate(prev, file, src, map);
                    self.errors.last_mut().unwrap().note =
                        Some(alloc::boxed::Box::new(crate::diag::Note {
                            loc: Some(loc),
                            text: String::from("Previous declaration here."),
                            source_line,
                        }));
                }
                false
            }
        }
    }

    pub(crate) fn check_const_weak_validation(
        &mut self,
        mname: &str,
        c: &crate::c3::ast::ConstDecl,
        sec_attrs: &[Attribute],
    ) -> bool {
        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        if ext_only || self.in_defined_probe {
            return true;
        }
        let c_attrs = self.expand_attrs(&c.attrs);
        self.check_constant_attrs(&c_attrs);
        self.check_common_decl_attrs(&c_attrs, None, c.span);
        if visibility_of(&c_attrs, sec_attrs) == Visibility::Local {
            return true;
        }
        let is_weak = has_attr(&c_attrs, "weak") || has_attr(sec_attrs, "weak");
        let is_typed = c.ty.is_some();
        let key = (String::from(mname), c.name.clone());
        let cname = c.name.as_str();
        let result = Self::record_weak_or_strong_item(
            &mut self.weak_consts,
            key,
            is_typed,
            is_weak,
            self.cur_unit_idx,
            c.span,
            |_| {
                format!(
                    "The definition for '{cname}' doesn't match the replaced definition, mixing untyped and typed definitions."
                )
            },
        );
        self.check_definition(c.span, result)
    }

    pub(crate) fn check_global_var_validation(
        &mut self,
        mname: &str,
        gv: &crate::c3::ast::VarDecl,
        gv_attrs: &[Attribute],
        sec_attrs: &[Attribute],
        ty: TypeId,
    ) -> bool {
        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        if !ext_only && !self.in_defined_probe {
            self.check_common_decl_attrs(gv_attrs, None, gv.span);
            self.eval_align_attr(gv_attrs, gv.span);
            if gv.no_init && self.type_requires_mustinit(ty) {
                self.err(
                    gv.span,
                    "Variables of '@mustinit' types cannot be '@noinit'.",
                );
            }
        }
        if (ext_only && !self.object_units.contains(&self.cur_unit_idx))
            || self.in_defined_probe
            || visibility_of(gv_attrs, sec_attrs) == Visibility::Local
        {
            return true;
        }
        let is_weak = has_attr(gv_attrs, "weak") || has_attr(sec_attrs, "weak");
        let key = (String::from(mname), gv.name.clone());
        let gname = gv.name.as_str();
        let types = &self.types;
        let result = Self::record_weak_or_strong_item(
            &mut self.weak_globals,
            key,
            ty,
            is_weak,
            self.cur_unit_idx,
            gv.name_span,
            |prev_ty| {
                format!(
                    "The definition for '{gname}' doesn't match the replaced definition, type mismatch between '{}' and '{}'.",
                    types.type_name(ty),
                    types.type_name(prev_ty)
                )
            },
        );
        self.check_definition(gv.name_span, result)
    }

    pub(crate) fn validate_post_pass4(&mut self) {
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let tag_checks = core::mem::take(&mut self.pending_tag_value_checks);
        for (mname, uidx, val_expr) in tag_checks {
            self.cur_mod = mname;
            self.cur_unit_idx = uidx;
            self.check_tag_value(&val_expr);
        }
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;

        let mut multi_weaks: Vec<(usize, Span, String)> = Vec::new();
        for ((_, name), &(_, sp, cnt, replaced)) in &self.weak_fns {
            if cnt >= 2 && !replaced {
                multi_weaks.push((saved_unit, sp, name.clone()));
            }
        }
        for ((_, name), def) in &self.weak_globals {
            if def.weak_count >= 2 && !def.strong {
                multi_weaks.push((def.unit, def.span, name.clone()));
            }
        }
        for ((_, name), def) in &self.weak_consts {
            if def.weak_count >= 2 && !def.strong {
                multi_weaks.push((def.unit, def.span, name.clone()));
            }
        }
        for (unit, sp, name) in multi_weaks {
            self.cur_unit_idx = unit;
            self.err(
                sp,
                format!("The symbol '{name}' matches multiple @weak declarations."),
            );
        }
        self.cur_unit_idx = saved_unit;
    }

    pub(crate) fn type_requires_mustinit(&self, tid: TypeId) -> bool {
        self.type_requires_mustinit_rec(tid, 0)
    }

    fn type_requires_mustinit_rec(&self, tid: TypeId, depth: usize) -> bool {
        if depth >= self.types.len() {
            return false;
        }
        if self.mustinit_types.contains(&tid) {
            return true;
        }
        match &self.types.get(tid).kind {
            TypeKind::Struct(sl) => sl
                .fields
                .iter()
                .any(|f| self.type_requires_mustinit_rec(f.ty, depth + 1)),
            TypeKind::Array { elem, len } if *len > 0 => {
                self.type_requires_mustinit_rec(*elem, depth + 1)
            }
            _ => false,
        }
    }
}

#[allow(dead_code)]
fn _keep_type_expr(_: &TypeExpr, _: &dyn Fn(&[Attribute], &str) -> Option<String>) {
    let _ = attr_string;
}

fn stmts_contain_bare_return(stmts: &[crate::c3::ast::Stmt]) -> bool {
    use crate::c3::ast::StmtKind;
    for s in stmts {
        match &s.kind {
            StmtKind::Return(None) => return true,
            StmtKind::Block(ss) => {
                if stmts_contain_bare_return(ss) {
                    return true;
                }
            }
            StmtKind::If {
                then_br, else_br, ..
            } => {
                if stmts_contain_bare_return(core::slice::from_ref(then_br))
                    || else_br
                        .as_deref()
                        .is_some_and(|eb| stmts_contain_bare_return(core::slice::from_ref(eb)))
                {
                    return true;
                }
            }
            StmtKind::CtIf {
                then_stmts,
                else_stmts,
                ..
            } if stmts_contain_bare_return(then_stmts) || stmts_contain_bare_return(else_stmts) => {
                return true;
            }
            _ => {}
        }
    }
    false
}
