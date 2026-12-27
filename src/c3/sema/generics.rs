//! Generic declarations, argument binding, and instantiation of items and modules.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    AliasDecl, Analyzer, ConstId, ConstVal, EnumDecl, GenericItemTemplate, InterfaceDecl,
    ModuleScope, ModuleSection, PendingGenericDocContract, Span, TopDecl, TypeId, const_is_truthy,
    generic_item_info, method_generic_receiver_name, section_defines_symbol, validate_flow,
};

struct BoundGenericArgs {
    types: BTreeMap<String, TypeId>,
    consts: BTreeMap<String, ConstVal>,
    const_types: BTreeMap<String, TypeId>,
    key_parts: Vec<String>,
    ordered_vals: Vec<(TypeId, ConstVal)>,
}

struct PendingQueues {
    aliases: Vec<(String, usize, AliasDecl)>,
    typedefs: Vec<TypeId>,
    consts: Vec<ConstId>,
    bitstructs: Vec<TypeId>,
    enums: Vec<(String, usize, TypeId, EnumDecl)>,
    structs: Vec<TypeId>,
    interfaces: Vec<(String, usize, TypeId, InterfaceDecl)>,
}

impl Analyzer {
    fn collect_generic_item_methods(
        &mut self,
        mname: &str,
        decls: &[TopDecl],
        out: &mut Vec<(String, TopDecl)>,
    ) {
        for d in decls {
            match d {
                TopDecl::CtIf(ct) => {
                    let take_then = self
                        .eval_const_expr(&ct.cond)
                        .map(|v| const_is_truthy(&v))
                        .unwrap_or(false);
                    let branch = if take_then {
                        &ct.then_decls
                    } else {
                        &ct.else_decls
                    };
                    self.collect_generic_item_methods(mname, branch, out);
                }
                TopDecl::CtSwitch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
                    let mut chosen: Option<&[TopDecl]> = None;
                    if let Some(scrut) = expr {
                        if let Some((sty, sv)) = self.eval_const_typed(scrut) {
                            for (pats, body) in cases {
                                if pats.iter().any(|p| self.ct_case_matches(p, &sv, Some(sty))) {
                                    chosen = Some(body);
                                    break;
                                }
                            }
                        }
                    } else {
                        for (pats, body) in cases {
                            if pats.iter().any(|p| self.ct_case_is_truthy(p)) {
                                chosen = Some(body);
                                break;
                            }
                        }
                    }
                    let branch = chosen.unwrap_or(default.as_slice());
                    self.collect_generic_item_methods(mname, branch, out);
                }
                _ => {
                    if generic_item_info(d).is_some() {
                        continue;
                    }
                    let attrs = match d {
                        TopDecl::Fn(x) => &x.attrs[..],
                        TopDecl::Macro(x) => &x.attrs[..],
                        _ => continue,
                    };
                    if !self.feat_attrs_enabled(attrs) {
                        continue;
                    }
                    if let Some(base_tname) = method_generic_receiver_name(d)
                        && self
                            .generic_items
                            .contains_key(&(String::from(mname), base_tname.clone()))
                    {
                        out.push((base_tname, d.clone()));
                    }
                }
            }
        }
    }

    pub(super) fn attach_generic_item_methods(
        &mut self,
        concrete_sections: &[(usize, String, ModuleSection)],
    ) {
        for (unit_idx, mname, sec) in concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.cur_mod = mname.clone();
            let mut found = Vec::new();
            self.collect_generic_item_methods(mname, &sec.decls, &mut found);
            for (base_tname, decl) in found {
                if let Some(tmpl) = self.generic_items.get_mut(&(mname.clone(), base_tname)) {
                    tmpl.methods.push((*unit_idx, sec.attrs.clone(), decl));
                }
            }
        }
    }

    fn bind_generic_args(
        &mut self,
        label: &str,
        gparams: &[crate::c3::ast::GenericParam],
        args: &[crate::c3::ast::GenericArg],
        span: Span,
    ) -> Option<BoundGenericArgs> {
        if args.len() != gparams.len() {
            self.err(
                span,
                format!(
                    "generic `{label}` expects {} argument(s), got {}",
                    gparams.len(),
                    args.len()
                ),
            );
            return None;
        }
        let mut key_parts = Vec::with_capacity(args.len());
        let mut ordered_vals = Vec::with_capacity(args.len());
        let mut new_type_env = BTreeMap::new();
        let mut new_const_env = BTreeMap::new();
        let mut new_const_types = BTreeMap::new();
        for (gp, arg) in gparams.iter().zip(args.iter()) {
            if gp.is_type {
                let tid = match arg {
                    crate::c3::ast::GenericArg::Type(te) => self.resolve_type(te),
                    crate::c3::ast::GenericArg::Expr(e) => self.resolve_type_or_expr_type(e),
                };
                // Binding a function type as a generic argument completes its
                // by-value parameters even for a pointer to the instance.
                let ty = self.types.unwrap_distinct(self.types.unwrap_optional(tid));
                if let crate::c3::types::TypeKind::FnPtr { params, .. } = &self.types.get(ty).kind {
                    for param in params.clone() {
                        if !self.require_layout(param) {
                            return None;
                        }
                    }
                }
                let stid = self.types.stable_typeid(tid);
                key_parts.push(format!("T{stid:016x}"));
                ordered_vals.push((tid, ConstVal::Typeid(stid)));
                new_type_env.insert(gp.name.clone(), tid);
            } else {
                let mark = self.errors.len();
                let (folded, arg_span) = match arg {
                    crate::c3::ast::GenericArg::Expr(e) => (self.checked_const(e, None), e.span),
                    crate::c3::ast::GenericArg::Type(te) => {
                        if let crate::c3::ast::TypeExprKind::Named { path, .. } = &te.kind {
                            let fake = if path.len() == 1 {
                                crate::c3::ast::Expr {
                                    kind: crate::c3::ast::ExprKind::Ident(path[0].clone()),
                                    span: te.span,
                                }
                            } else {
                                crate::c3::ast::Expr {
                                    kind: crate::c3::ast::ExprKind::Path {
                                        segments: path.clone(),
                                        generic_args: Vec::new(),
                                    },
                                    span: te.span,
                                }
                            };
                            (self.checked_const(&fake, None), te.span)
                        } else {
                            (None, te.span)
                        }
                    }
                };
                let (cty, val) = self.generic_value_arg(folded, arg_span, mark)?;
                key_parts.push(self.generic_value_key(cty, &val));
                ordered_vals.push((cty, val.clone()));
                new_const_env.insert(gp.name.clone(), val);
                new_const_types.insert(gp.name.clone(), cty);
            }
        }
        Some(BoundGenericArgs {
            types: new_type_env,
            consts: new_const_env,
            const_types: new_const_types,
            key_parts,
            ordered_vals,
        })
    }

    /// A generic value argument as c3c takes it: a compile-time integer,
    /// bool, enum, or fault constant, a constdef value as its backing type.
    fn generic_value_arg(
        &mut self,
        folded: Option<(TypeId, ConstVal)>,
        span: Span,
        mark: usize,
    ) -> Option<(TypeId, ConstVal)> {
        let Some((ty, v)) = folded else {
            if self.errors.len() == mark {
                self.err(span, "Expected a compile time expression.");
            }
            return None;
        };
        if self.has_unresolved_typedef(ty) && !self.require_layout(ty) {
            return None;
        }
        let flat = self.types.unwrap_distinct(ty);
        let scalar = matches!(
            v,
            ConstVal::Int(_) | ConstVal::Uint(_) | ConstVal::Bool(_) | ConstVal::Fault(_)
        );
        let allowed = match &self.types.get(flat).kind {
            crate::c3::types::TypeKind::Enum(e) if e.is_constset => self.types.is_int(e.backing),
            crate::c3::types::TypeKind::Enum(e) => {
                let max = e.variants.len().saturating_sub(1);
                let ord = validate_flow::const_to_i128(&v);
                if !ord.is_some_and(|o| (0..=max as i128).contains(&o)) {
                    let shown = ord.map_or_else(|| format!("{v:?}"), |o| format!("{o}"));
                    self.err(
                        span,
                        format!("The value '{shown}' exceeds the max ordinal '{max}'."),
                    );
                    return None;
                }
                true
            }
            crate::c3::types::TypeKind::Bool | crate::c3::types::TypeKind::Fault => true,
            _ => self.types.is_int(flat),
        };
        if !allowed || !scalar {
            self.err(
                span,
                "Only integer, bool, fault and enum values may be generic arguments.",
            );
            return None;
        }
        Some((ty, v))
    }

    fn save_pending_queues(&mut self) -> PendingQueues {
        PendingQueues {
            aliases: core::mem::take(&mut self.pending_aliases),
            typedefs: core::mem::take(&mut self.pending_typedefs),
            consts: core::mem::take(&mut self.pending_consts),
            bitstructs: core::mem::take(&mut self.pending_bitstructs),
            enums: core::mem::take(&mut self.pending_enums),
            structs: core::mem::take(&mut self.pending_structs),
            interfaces: core::mem::take(&mut self.pending_interfaces),
        }
    }

    fn restore_pending_queues(&mut self, mut saved: PendingQueues) {
        self.pending_aliases = saved.aliases;
        self.pending_typedefs = saved.typedefs;
        self.pending_consts = saved.consts;
        self.pending_bitstructs = saved.bitstructs;
        self.pending_enums = saved.enums;
        saved.structs.append(&mut self.pending_structs);
        self.pending_structs = saved.structs;
        self.pending_interfaces = saved.interfaces;
    }

    /// Instantiate a generic module template `base_mod{args}`, scoping to the
    /// parameter-name group defining `sym` when a module has distinct generic sections
    /// (e.g. `std::collections::set <Value>` vs `std::collections::set <TreeValue>`).
    pub(crate) fn instantiate_generic_module_for_symbol(
        &mut self,
        base_mod: &str,
        sym: Option<&str>,
        args: &[crate::c3::ast::GenericArg],
        span: Span,
    ) -> Option<String> {
        let tmpl = self.generic_templates.get(base_mod)?.clone();
        let mut matching: Vec<(usize, ModuleSection)> = tmpl
            .sections
            .into_iter()
            .filter(|(_, s)| s.generic_params.len() == args.len())
            .collect();
        if matching.is_empty() {
            let expected = self
                .generic_templates
                .get(base_mod)
                .and_then(|t| t.sections.first())
                .map(|(_, s)| s.generic_params.len())
                .unwrap_or(0);
            self.err(
                span,
                format!(
                    "generic module `{base_mod}` expects {expected} argument(s), got {}",
                    args.len()
                ),
            );
            return None;
        }
        let param_sig = |s: &ModuleSection| -> Vec<(String, bool)> {
            s.generic_params
                .iter()
                .map(|p| (p.name.clone(), p.is_type))
                .collect()
        };
        let first_sig = param_sig(&matching[0].1);
        let has_multi_groups = matching.iter().any(|(_, s)| param_sig(s) != first_sig);
        let group_tag = if has_multi_groups
            && let Some(target_sym) = sym
            && let Some((_, chosen)) = matching
                .iter()
                .find(|(_, s)| section_defines_symbol(s, target_sym))
        {
            let chosen_sig = param_sig(chosen);
            let tag = chosen
                .generic_params
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("_");
            matching.retain(|(_, s)| param_sig(s) == chosen_sig);
            Some(tag)
        } else {
            None
        };
        let bound_first =
            self.bind_generic_args(base_mod, &matching[0].1.generic_params, args, span)?;
        let inst_key = match &group_tag {
            Some(g) => format!("{base_mod}::{g}<{}>", bound_first.key_parts.join(",")),
            None => format!("{base_mod}<{}>", bound_first.key_parts.join(",")),
        };
        if let Some(existing) = self.generic_instances.get(&inst_key) {
            return Some(existing.clone());
        }
        if self.generic_limit_exceeded || self.generic_depth >= 32 {
            if !self.generic_limit_exceeded {
                self.generic_limit_exceeded = true;
                self.err(
                    span,
                    format!("generic instantiation depth limit exceeded for `{base_mod}`"),
                );
            }
            return None;
        }
        self.generic_depth += 1;
        let inst_mod = match &group_tag {
            Some(g) => format!("{base_mod}__{g}__{}", bound_first.key_parts.join("_")),
            None => format!("{base_mod}__{}", bound_first.key_parts.join("_")),
        };
        self.generic_instances.insert(inst_key, inst_mod.clone());
        self.generic_inst_mods.insert(inst_mod.clone());
        self.generic_inst_origin
            .insert(inst_mod.clone(), (String::from(base_mod), matching[0].0));
        self.generic_inst_args
            .insert(inst_mod.clone(), bound_first.ordered_vals);

        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_pending = self.save_pending_queues();
        let saved_tenv = self.generic_type_env.clone();
        let saved_cenv = self.generic_const_env.clone();
        let saved_ctenv = self.generic_const_types.clone();

        // Bind each section's own parameter names (they match in arity; may differ in spelling).
        let mut bound_sections = Vec::new();
        for (uidx, sec) in matching {
            if let Some(bound) = self.bind_generic_args(base_mod, &sec.generic_params, args, span) {
                bound_sections.push((uidx, sec, bound.types, bound.consts, bound.const_types));
            }
        }
        let saved_ct_types = core::mem::take(&mut self.ct_type_env);
        let saved_ct_vars = core::mem::take(&mut self.ct_var_env);
        let saved_ct_var_tys = core::mem::take(&mut self.ct_var_types);
        let saved_ct_untyped = core::mem::take(&mut self.ct_untyped_vars);
        let inst_scope = self
            .modules
            .entry(inst_mod.clone())
            .or_insert_with(ModuleScope::new);
        let base_s = String::from(base_mod);
        if !inst_scope.imports.contains(&base_s) {
            inst_scope.imports.push(base_s);
        }
        for (_, _, sec_t, sec_c, sec_ct) in &bound_sections {
            for (name, &tid) in sec_t {
                self.modules
                    .get_mut(&inst_mod)
                    .unwrap()
                    .types
                    .insert(name.clone(), tid);
            }
            for (name, val) in sec_c {
                let cty = sec_ct
                    .get(name)
                    .copied()
                    .unwrap_or_else(|| self.const_default_type(val));
                self.register_const_value(&inst_mod, name, cty, val.clone());
            }
        }

        let mut enabled_sections = Vec::new();
        for (uidx, sec, tenv, cenv, ctenv) in bound_sections {
            self.cur_unit_idx = uidx;
            self.cur_mod = inst_mod.clone();
            self.generic_type_env = tenv;
            self.generic_const_env = cenv;
            self.generic_const_types = ctenv;
            self.record_raw_imports(&inst_mod, &sec.imports);
            self.expand_imports_for_module(&inst_mod);
            if !self.attrs_enabled(&sec.attrs) {
                continue;
            }
            self.incomplete_modules.insert(inst_mod.clone());
            self.register_section_pass1(&inst_mod, &sec);
            enabled_sections.push((
                uidx,
                sec,
                self.generic_type_env.clone(),
                self.generic_const_env.clone(),
                self.generic_const_types.clone(),
            ));
        }
        self.expand_imports_for_module(&inst_mod);
        let mut merged_tenv = BTreeMap::new();
        let mut merged_cenv = BTreeMap::new();
        let mut merged_ctenv = BTreeMap::new();
        for (_, _, tenv, cenv, ctenv) in &enabled_sections {
            for (k, &v) in tenv {
                merged_tenv.insert(k.clone(), v);
            }
            for (k, v) in cenv {
                merged_cenv.insert(k.clone(), v.clone());
            }
            for (k, &v) in ctenv {
                merged_ctenv.insert(k.clone(), v);
            }
        }
        self.generic_type_env = merged_tenv;
        self.generic_const_env = merged_cenv;
        self.generic_const_types = merged_ctenv;
        self.resolve_pending_types_and_consts();
        for (uidx, sec, tenv, cenv, ctenv) in enabled_sections {
            self.cur_unit_idx = uidx;
            self.generic_type_env = tenv.clone();
            self.generic_const_env = cenv.clone();
            self.generic_const_types = ctenv.clone();
            if let Some(ref docs) = sec.doc_contracts {
                self.pending_generic_doc_contracts
                    .push(PendingGenericDocContract {
                        inst_mod: inst_mod.clone(),
                        tenv,
                        cenv,
                        ctenv,
                        docs: (**docs).clone(),
                        module_unit_idx: Some(uidx),
                        call_span: span,
                        call_unit_idx: saved_unit,
                    });
            }
            self.register_section_pass2(&inst_mod, &sec);
        }
        self.incomplete_modules.remove(&inst_mod);
        self.finish_provisional_enums();
        self.resolve_pending_consts();

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
        self.ct_type_env = saved_ct_types;
        self.ct_var_env = saved_ct_vars;
        self.ct_var_types = saved_ct_var_tys;
        self.ct_untyped_vars = saved_ct_untyped;
        self.restore_pending_queues(saved_pending);
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        self.generic_depth = self.generic_depth.saturating_sub(1);
        Some(inst_mod)
    }

    /// Instantiate an item-level generic declaration (`struct Foo <T>`, `typedef Foo <T>`,
    /// `alias Foo <T>`, `fn ... foo(...) <T>`, `macro ... <T>`) and its attached methods.
    pub(crate) fn instantiate_generic_item(
        &mut self,
        owner_mod: &str,
        item_name: &str,
        args: &[crate::c3::ast::GenericArg],
        span: Span,
    ) -> Option<String> {
        let tmpl = self
            .generic_items
            .get(&(String::from(owner_mod), String::from(item_name)))?
            .clone();
        let bound = self.bind_generic_args(item_name, &tmpl.generic_params, args, span)?;
        self.instantiate_generic_item_with_bound(owner_mod, item_name, tmpl, bound, span)
    }

    pub(crate) fn instantiate_generic_item_with_types(
        &mut self,
        owner_mod: &str,
        item_name: &str,
        inferred: &BTreeMap<String, TypeId>,
        span: Span,
    ) -> Option<String> {
        let tmpl = self
            .generic_items
            .get(&(String::from(owner_mod), String::from(item_name)))?
            .clone();
        let mut key_parts = Vec::with_capacity(tmpl.generic_params.len());
        let mut ordered_vals = Vec::with_capacity(tmpl.generic_params.len());
        let mut types = BTreeMap::new();
        for gp in &tmpl.generic_params {
            if !gp.is_type {
                return None;
            }
            let &tid = inferred.get(&gp.name)?;
            let stid = self.types.stable_typeid(tid);
            key_parts.push(format!("T{stid:016x}"));
            ordered_vals.push((tid, ConstVal::Typeid(stid)));
            types.insert(gp.name.clone(), tid);
        }
        let bound = BoundGenericArgs {
            types,
            consts: BTreeMap::new(),
            const_types: BTreeMap::new(),
            key_parts,
            ordered_vals,
        };
        self.instantiate_generic_item_with_bound(owner_mod, item_name, tmpl, bound, span)
    }

    fn instantiate_generic_item_with_bound(
        &mut self,
        owner_mod: &str,
        item_name: &str,
        tmpl: GenericItemTemplate,
        bound: BoundGenericArgs,
        span: Span,
    ) -> Option<String> {
        let (new_type_env, new_const_env, new_const_types, key_parts, ordered_vals) = (
            bound.types,
            bound.consts,
            bound.const_types,
            bound.key_parts,
            bound.ordered_vals,
        );
        let inst_key = format!("{owner_mod}::{item_name}<{}>", key_parts.join(","));
        if let Some(existing) = self.generic_item_instances.get(&inst_key) {
            return Some(existing.clone());
        }
        if self.generic_limit_exceeded || self.generic_depth >= 32 {
            if !self.generic_limit_exceeded {
                self.generic_limit_exceeded = true;
                self.err(
                    span,
                    format!("generic instantiation depth limit exceeded for `{item_name}`"),
                );
            }
            return None;
        }
        self.generic_depth += 1;
        let inst_mod = format!("{owner_mod}::{item_name}__{}", key_parts.join("_"));
        self.generic_item_instances
            .insert(inst_key, inst_mod.clone());
        self.generic_inst_mods.insert(inst_mod.clone());
        self.generic_inst_origin
            .insert(inst_mod.clone(), (String::from(owner_mod), tmpl.unit_idx));
        self.generic_inst_args
            .insert(inst_mod.clone(), ordered_vals);

        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_pending = self.save_pending_queues();
        let saved_tenv = core::mem::replace(&mut self.generic_type_env, new_type_env.clone());
        let saved_cenv = core::mem::replace(&mut self.generic_const_env, new_const_env.clone());
        let saved_ctenv =
            core::mem::replace(&mut self.generic_const_types, new_const_types.clone());
        let saved_ct_types = core::mem::take(&mut self.ct_type_env);
        let saved_ct_vars = core::mem::take(&mut self.ct_var_env);
        let saved_ct_var_tys = core::mem::take(&mut self.ct_var_types);
        let saved_ct_untyped = core::mem::take(&mut self.ct_untyped_vars);

        // Inherit sibling items and imports from the owning module.
        let (owner_imports, owner_pub_imports) = self
            .modules
            .get(owner_mod)
            .map(|m| (m.imports.clone(), m.public_imports.clone()))
            .unwrap_or_default();
        let inst_scope = self
            .modules
            .entry(inst_mod.clone())
            .or_insert_with(ModuleScope::new);
        let owner_s = String::from(owner_mod);
        if !inst_scope.imports.contains(&owner_s) {
            inst_scope.imports.push(owner_s);
        }
        for imp in owner_imports {
            if !inst_scope.imports.contains(&imp) {
                inst_scope.imports.push(imp);
            }
        }
        for pimp in owner_pub_imports {
            if !inst_scope.public_imports.contains(&pimp) {
                inst_scope.public_imports.push(pimp);
            }
        }
        for (name, &tid) in &new_type_env {
            inst_scope.types.insert(name.clone(), tid);
        }
        for (name, val) in &new_const_env {
            let cty = new_const_types
                .get(name)
                .copied()
                .unwrap_or_else(|| self.const_default_type(val));
            self.register_const_value(&inst_mod, name, cty, val.clone());
        }

        let item_docs = match &tmpl.decl {
            TopDecl::Struct(s) => s.doc_contracts.clone(),
            TopDecl::Fn(f) => f.doc_contracts.clone(),
            TopDecl::Macro(m) => m.doc_contracts.clone(),
            _ => None,
        };
        let stripped_decl = strip_decl_generic_params(tmpl.decl);
        let synth_sec = ModuleSection {
            name: Vec::new(),
            generic_params: Vec::new(),
            attrs: tmpl.sec_attrs,
            doc_contracts: None,
            imports: tmpl.imports,
            decls: alloc::vec![stripped_decl],
            span,
        };
        self.cur_unit_idx = tmpl.unit_idx;
        self.incomplete_modules.insert(inst_mod.clone());
        self.register_section_pass1(&inst_mod, &synth_sec);
        self.expand_imports_for_module(&inst_mod);
        self.resolve_pending_types_and_consts();
        if let Some(docs) = item_docs {
            self.pending_generic_doc_contracts
                .push(PendingGenericDocContract {
                    inst_mod: inst_mod.clone(),
                    tenv: new_type_env.clone(),
                    cenv: new_const_env.clone(),
                    ctenv: new_const_types.clone(),
                    docs: *docs,
                    module_unit_idx: None,
                    call_span: span,
                    call_unit_idx: saved_unit,
                });
        }
        self.register_section_pass2(&inst_mod, &synth_sec);

        for (m_uidx, m_attrs, m_decl) in tmpl.methods {
            let method_sec = ModuleSection {
                name: Vec::new(),
                generic_params: Vec::new(),
                attrs: m_attrs,
                doc_contracts: None,
                imports: Vec::new(),
                decls: alloc::vec![m_decl],
                span,
            };
            self.cur_unit_idx = m_uidx;
            self.register_section_pass2(&inst_mod, &method_sec);
        }
        self.incomplete_modules.remove(&inst_mod);
        self.finish_provisional_enums();
        self.resolve_pending_consts();

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
        self.ct_type_env = saved_ct_types;
        self.ct_var_env = saved_ct_vars;
        self.ct_var_types = saved_ct_var_tys;
        self.ct_untyped_vars = saved_ct_untyped;
        self.restore_pending_queues(saved_pending);
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        self.generic_depth = self.generic_depth.saturating_sub(1);
        Some(inst_mod)
    }
}

fn strip_decl_generic_params(decl: TopDecl) -> TopDecl {
    match decl {
        TopDecl::Struct(mut s) => {
            s.generic_params.clear();
            TopDecl::Struct(s)
        }
        TopDecl::Typedef(mut t) => {
            t.generic_params.clear();
            TopDecl::Typedef(t)
        }
        TopDecl::Alias(mut a) => {
            a.generic_params.clear();
            TopDecl::Alias(a)
        }
        TopDecl::Interface(mut i) => {
            i.generic_params.clear();
            TopDecl::Interface(i)
        }
        TopDecl::Fn(mut f) => {
            f.generic_params.clear();
            TopDecl::Fn(f)
        }
        TopDecl::Macro(mut m) => {
            m.generic_params.clear();
            TopDecl::Macro(m)
        }
        TopDecl::Const(mut c) => {
            c.generic_params.clear();
            TopDecl::Const(c)
        }
        other => other,
    }
}
