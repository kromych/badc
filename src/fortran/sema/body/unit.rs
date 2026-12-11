//! Specification-part lowering, local declarations, and contained subprogram driver.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::super::const_eval::eval_const_expr;
use super::super::{
    DeclRole, ExternalNameInfo, ModuleProcSig, apply_implicit_rules, bind_procedure_decl_sig,
    check_derived_group_layout, check_entity_init_valid, collect_attr_decls,
    collect_interface_members, collect_typed_decl_names, const_base_assignable,
    decls_have_generic_name, default_const_for_type, default_init_bytes_for_type,
    eval_data_vals_const, external_link_name, filter_assignment_members, filter_operator_members,
    finalize_parameter_const, finalize_pending_f77_param, populate_derived_type, record_f77_param,
    resolve_entity_char_len, resolve_procedure_decl_sig, validate_bind_c_name,
    validate_decl_storage_type, validate_storage_assoc_var,
};
use super::expr::{is_null_intrinsic, remap_hir_expr_locals, resize_char_expr};
use super::init::{collect_body_data, collect_data_target_names, root_var_name};
use super::sig::{
    check_self_spec_refs, collect_entry_param_names, collect_implicit_dummy_procs,
    collect_scope_proc_hints, compute_header_ret_type, compute_subprogram_sig_with_host,
    implicit_type_of,
};
use super::stmt::{collect_assigned_names, collect_body_formats};
use super::{ConstructVarShadow, HostView, ProcAnalyzer, STMT_FN_PARAM_BASE, StmtFuncDef};

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn process_unit(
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
}
