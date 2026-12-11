//! Module and submodule specification-part analysis and `USE` import mechanics.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::ast::*;
use super::super::diag::{FortranError, Phase};
use super::super::hir::*;
use super::super::span::Span;
use super::super::types::*;
use super::body;
use super::const_eval::{ConstProcScope, eval_const_expr};
use super::data_init::*;
use super::decl_rules::*;
use super::{
    ASSIGN_ACCESS_KEY, ExternalNameInfo, MAX_STATIC_OBJECT_BYTES, ModuleInterface, ModuleProcSig,
    ModuleVarSig, SemaCtx, module_scope_key, op_access_key,
};

fn iface_proc_scope<'a>(
    iface: &'a ModuleInterface,
    non_intr_names: Option<&'a BTreeSet<String>>,
    extra_non_intr: Option<&'a BTreeSet<String>>,
    extra_intr: Option<&'a BTreeSet<String>>,
    non_var_names: Option<&'a BTreeSet<String>>,
) -> ConstProcScope<'a> {
    ConstProcScope {
        external_names: Some(&iface.external_names),
        intrinsic_names: Some(&iface.intrinsic_names),
        procs: Some(&iface.procs),
        vars: Some(&iface.vars),
        non_intr_names,
        extra_non_intr,
        extra_intr,
        generics: Some(&iface.generics),
        stmt_funcs: None,
        non_var_names,
        ptr_vars: None,
    }
}

/// Analyze a `MODULE`'s specification part and populate its [`ModuleInterface`].
pub(super) fn analyze_module_spec<'a>(
    ctx: &mut SemaCtx,
    u_idx: usize,
    ext_only: bool,
    m: &'a ModuleUnit,
    jobs: &mut Vec<(usize, bool, String, &'a Subprogram, ProcId)>,
) {
    let scope_key = module_scope_key(m);
    let link_mod = m.parent_module.as_deref().unwrap_or(&m.name);
    let is_submodule = m.parent_module.is_some();
    let sub_link_mod = if let Some(ref p) = m.parent_module {
        format!("{p}__{}", m.name)
    } else {
        m.name.clone()
    };
    let mut iface = ModuleInterface {
        name: m.name.clone(),
        implicit_rules: if ctx.opts.implicit_none {
            BTreeMap::new()
        } else {
            body::default_implicit_table(ctx.opts.default_int_kind, ctx.opts.default_real_kind)
        },
        ..ModuleInterface::default()
    };

    // Import symbols from `USE` statements into module scope (also re-exported unless PRIVATE).
    let mut derived_map: BTreeMap<String, DerivedId> = BTreeMap::new();
    let mut var_types: BTreeMap<String, FType> = BTreeMap::new();
    // F2008 SUBMODULE inherits all entities (including private ones) from its ancestor module.
    if let Some(ref parent_name) = m.parent_module {
        if let Some(parent_iface) = ctx.modules.get(parent_name).cloned() {
            iface.implicit_rules = parent_iface.implicit_rules;
            for (k, v) in parent_iface.constants {
                iface.constants.insert(k, v);
            }
            for (k, dt) in parent_iface.derived_types {
                derived_map.insert(k.clone(), dt.id);
                iface.derived_types.insert(k, dt);
            }
            for (k, v) in parent_iface.vars {
                var_types.insert(k.clone(), v.ty.clone());
                iface.vars.insert(k, v);
            }
            for (k, p) in parent_iface.procs {
                iface.procs.insert(k, p);
            }
            for (k, g) in parent_iface.generics {
                iface.generics.entry(k).or_default().extend(g);
            }
            for (k, o) in parent_iface.operators {
                iface.operators.entry(k).or_default().extend(o);
            }
            iface.assignments.extend(parent_iface.assignments);
            iface.external_names.extend(parent_iface.external_names);
            iface.intrinsic_names.extend(parent_iface.intrinsic_names);
        } else {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                m.span,
                format!(
                    "cannot find parent module `{parent_name}` for SUBMODULE `{}`",
                    m.name
                ),
            ));
        }
    }
    let mut local_vars: BTreeSet<String> = BTreeSet::new();
    let mut local_consts: BTreeSet<String> = BTreeSet::new();
    let mut local_procs: BTreeSet<String> = BTreeSet::new();
    let mut use_imported_names: BTreeSet<String> = BTreeSet::new();
    for u in &m.uses {
        import_use_into_module(
            ctx,
            u,
            &mut iface,
            &mut derived_map,
            &mut var_types,
            &mut use_imported_names,
        );
    }

    // Track explicit PUBLIC / PRIVATE visibility rules and F77 PARAMETER names.
    let mut default_private = false;
    let mut explicit_public: BTreeSet<String> = BTreeSet::new();
    let mut explicit_private: BTreeSet<String> = BTreeSet::new();
    let mut f77_param_names: BTreeSet<String> = BTreeSet::new();
    let mut module_ext_names: BTreeSet<String> = BTreeSet::new();
    let mut module_intr_names: BTreeSet<String> = BTreeSet::new();
    let mut module_const_non_intr: BTreeSet<String> = BTreeSet::new();
    let mut module_non_var_names: BTreeSet<String> = BTreeSet::new();
    for sub in &m.contains {
        module_const_non_intr.insert(sub.name.clone());
    }
    for d in &m.decls {
        match d {
            DeclStmt::ImplicitNone { .. } => {
                iface.implicit_rules.clear();
            }
            DeclStmt::Parameter { items, .. } => {
                for (n, _) in items {
                    f77_param_names.insert(n.clone());
                }
            }
            DeclStmt::External { names, .. } => {
                for n in names {
                    module_ext_names.insert(n.clone());
                    module_const_non_intr.insert(n.clone());
                }
            }
            DeclStmt::Intrinsic { names, .. } => {
                for n in names {
                    module_intr_names.insert(n.clone());
                }
            }
            DeclStmt::Procedure { entities, .. } => {
                for ent in entities {
                    module_const_non_intr.insert(ent.name.clone());
                }
            }
            DeclStmt::Interface(ib) => {
                if !ib.is_abstract
                    && let Some(GenericSpec::Name(gname)) = &ib.spec
                {
                    module_non_var_names.insert(gname.clone());
                }
                for b in &ib.bodies {
                    module_const_non_intr.insert(b.name.clone());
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
                            module_ext_names.insert(ent.name.clone());
                            module_const_non_intr.insert(ent.name.clone());
                        }
                        if has_intr {
                            module_intr_names.insert(ent.name.clone());
                        }
                    }
                }
            }
            DeclStmt::Access {
                is_public, items, ..
            } => {
                if items.is_empty() {
                    default_private = !*is_public;
                } else {
                    for item in items {
                        let key = match item {
                            GenericSpec::Name(n) => n.clone(),
                            GenericSpec::Operator(op) => op_access_key(op),
                            GenericSpec::Assignment => String::from(ASSIGN_ACCESS_KEY),
                        };
                        if *is_public {
                            explicit_public.insert(key);
                        } else {
                            explicit_private.insert(key);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // First register all derived TYPE names so self/mutual pointer references work.
    let mut local_type_names: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        if let DeclStmt::TypeDef(td) = d {
            local_type_names.insert(td.name.clone());
            match td.is_public {
                Some(true) => {
                    explicit_public.insert(td.name.clone());
                }
                Some(false) => {
                    explicit_private.insert(td.name.clone());
                }
                None => {}
            }
            let id = if !is_submodule {
                ctx.types
                    .derived
                    .iter()
                    .find(|ex| {
                        ex.module.as_deref() == Some(scope_key.as_str()) && ex.name == td.name
                    })
                    .map(|ex| ex.id)
            } else {
                None
            }
            .unwrap_or_else(|| {
                ctx.types.alloc_derived(
                    td.name.clone(),
                    Some(scope_key.clone()),
                    td.is_sequence,
                    td.bind_c,
                )
            });
            shadow_iface_entity_with(
                &mut iface,
                &mut derived_map,
                &mut var_types,
                &td.name,
                decls_have_generic_name(&m.decls, &td.name),
            );
            derived_map.insert(td.name.clone(), id);
        }
    }

    // Collect attribute declarations (`DIMENSION`, `ALLOCATABLE`, `POINTER`, `TARGET`, `SAVE`) in module.
    let attr_decls = collect_attr_decls(&m.decls);
    let extra_dims = attr_decls.dims;
    let alloc_set = attr_decls.alloc;
    let ptr_set = attr_decls.ptr;
    let target_set = attr_decls.target;
    let mut saved_var_names: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        if let DeclStmt::Save { items, .. } = d {
            for it in items {
                if let SaveItem::Var(n) = it {
                    saved_var_names.insert(n.clone());
                }
            }
        }
    }
    let typed_decl_names = collect_typed_decl_names(&m.decls);
    let mut pending_f77_params: BTreeMap<String, (ConstVal, Span)> = BTreeMap::new();
    let mut local_decl_types: BTreeMap<String, FType> = BTreeMap::new();
    let mut local_decl_inits: BTreeMap<String, Option<ConstVal>> = BTreeMap::new();
    let mut evaluated_params: BTreeSet<String> = BTreeSet::new();
    let mut attr_shadowed: BTreeSet<String> = BTreeSet::new();
    let mut module_attr_vars: BTreeSet<String> = BTreeSet::new();
    let mut mod_ptr_alloc_seen: BTreeSet<String> = iface
        .vars
        .iter()
        .filter(|(_, mv)| mv.is_pointer || mv.is_allocatable)
        .map(|(k, _)| k.clone())
        .collect();
    for gname in &module_non_var_names {
        iface.constants.remove(gname);
        iface.vars.remove(gname);
        var_types.remove(gname);
        mod_ptr_alloc_seen.remove(gname);
    }
    let mut mod_local_ptr_alloc: BTreeSet<String> = BTreeSet::new();
    macro_rules! mod_pscope {
        () => {
            ConstProcScope {
                external_names: Some(&iface.external_names),
                intrinsic_names: Some(&iface.intrinsic_names),
                procs: Some(&iface.procs),
                vars: Some(&iface.vars),
                non_intr_names: Some(&module_attr_vars),
                extra_non_intr: Some(&module_const_non_intr),
                extra_intr: Some(&module_intr_names),
                generics: Some(&iface.generics),
                stmt_funcs: None,
                non_var_names: Some(&module_non_var_names),
                ptr_vars: Some(&mod_ptr_alloc_seen),
            }
        };
    }

    macro_rules! shadow_mod_attr {
        ($name:expr, $dims:expr, $is_common:expr, $sp:expr) => {{
            let n: &str = $name;
            let ds: &[DimSpec] = $dims;
            let is_common: bool = $is_common;
            if local_type_names.contains(n) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    $sp,
                    format!(
                        "derived type `{n}` cannot have variable attributes or storage association"
                    ),
                ));
            } else {
                let ap = !is_common && (alloc_set.contains(n) || ptr_set.contains(n));
                if !local_vars.contains(n) && !local_consts.contains(n) {
                    if attr_shadowed.insert(String::from(n)) {
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            n,
                            false,
                        );
                        if !mod_local_ptr_alloc.contains(n) {
                            mod_ptr_alloc_seen.remove(n);
                        }
                        if !f77_param_names.contains(n) {
                            module_attr_vars.insert(String::from(n));
                        }
                    } else if !f77_param_names.contains(n) {
                        iface.constants.remove(n);
                    }
                    if !ds.is_empty()
                        && let Some(bt) = body::implicit_type_of(&iface.implicit_rules, n)
                    {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(mod_pscope!());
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
                } else if local_decl_types.contains_key(n)
                    && !evaluated_params.contains(n)
                    && !local_procs.contains(n)
                    && !ds.is_empty()
                    && let Some(cur_ty) = local_decl_types.get(n).cloned()
                {
                    let env = ctx
                        .const_env(&iface.constants, &var_types, &derived_map)
                        .with_implicit(&iface.implicit_rules)
                        .with_proc_scope(mod_pscope!());
                    if let Some(new_ty) = ctx.try_refine_attr_type(&cur_ty, ds, ap, &env) {
                        var_types.insert(String::from(n), new_ty.clone());
                        local_decl_types.insert(String::from(n), new_ty.clone());
                        if local_vars.contains(n)
                            && let Some(vsig) = iface.vars.get_mut(n)
                        {
                            vsig.ty = new_ty.clone();
                            if let Some(gid) = vsig.global_id {
                                let eff_ap = vsig.is_allocatable || vsig.is_pointer;
                                ctx.globals[gid.0 as usize].ty = new_ty.clone();
                                let explicit_init =
                                    local_decl_inits.get(n).and_then(|o| o.as_ref());
                                ctx.globals[gid.0 as usize].init_bytes = init_bytes_or_default(
                                    explicit_init,
                                    &new_ty,
                                    eff_ap,
                                    &ctx.types,
                                );
                            }
                        }
                    }
                }
            }
        }};
    }

    // Process TypeDecl and F77 PARAMETER and derived type components in order so constants
    // defined earlier are visible to later KIND/dimension/default-init expressions.
    let mut local_type_defs: Vec<(String, DerivedId, Span)> = Vec::new();
    let mut local_var_meta: BTreeMap<String, (Vec<DimSpec>, Span)> = BTreeMap::new();
    let mut local_proc_decls: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        match d {
            DeclStmt::TypeDef(td) => {
                if local_vars.contains(&td.name)
                    || local_consts.contains(&td.name)
                    || local_procs.contains(&td.name)
                    || module_ext_names.contains(&td.name)
                    || module_intr_names.contains(&td.name)
                    || attr_shadowed.contains(&td.name)
                {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        td.span,
                        format!("duplicate declaration for derived type `{}`", td.name),
                    ));
                    continue;
                }
                let Some(&did) = derived_map
                    .get(&td.name)
                    .filter(|_| !local_type_defs.iter().any(|(n, _, _)| n == &td.name))
                else {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        td.span,
                        format!("duplicate declaration for derived type `{}`", td.name),
                    ));
                    continue;
                };
                populate_derived_type(
                    ctx,
                    did,
                    td,
                    &iface.constants,
                    &var_types,
                    &derived_map,
                    Some(&iface.implicit_rules),
                    mod_pscope!(),
                    true,
                );
                local_type_defs.push((td.name.clone(), did, td.span));
                let ids: Vec<DerivedId> = local_type_defs.iter().map(|(_, id, _)| *id).collect();
                ctx.types.relayout_derived_group(&ids);
                for (tname, tid, _) in &local_type_defs {
                    let dt = ctx.types.get_derived(*tid).clone();
                    iface.derived_types.insert(tname.clone(), dt);
                }
            }
            DeclStmt::Parameter { items, span } => {
                for (name, expr) in items {
                    if evaluated_params.contains(name)
                        || local_vars.contains(name)
                        || local_procs.contains(name)
                        || module_ext_names.contains(name)
                        || module_intr_names.contains(name)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == name)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!("duplicate declaration for `{name}`"),
                        ));
                        continue;
                    }
                    if alloc_set.contains(name)
                        || ptr_set.contains(name)
                        || saved_var_names.contains(name)
                        || target_set.contains(name)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!(
                                "PARAMETER `{name}` cannot have ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                            ),
                        ));
                    }
                    shadow_iface_entity(&mut iface, &mut derived_map, &mut var_types, name);
                    mod_ptr_alloc_seen.remove(name);
                    module_attr_vars.insert(name.clone());
                    if let Some(dt) = local_decl_types.get(name) {
                        var_types.insert(name.clone(), dt.clone());
                    }
                    let pscope = mod_pscope!();
                    let raw = {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(pscope);
                        eval_const_expr(expr, &env)
                    };
                    let mut eff_ty = local_decl_types.get(name).cloned();
                    let imp_bt = body::implicit_type_of(&iface.implicit_rules, name);
                    if eff_ty.is_none()
                        && !typed_decl_names.contains(name)
                        && let Some(ds) = extra_dims.get(name)
                        && !ds.is_empty()
                        && let Some(bt) = imp_bt
                    {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(pscope);
                        let array = ctx.resolve_dims(ds, false, &env);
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
                        &ctx.types,
                        &mut ctx.errors,
                    ) {
                        iface.constants.insert(name.clone(), val);
                        if let Some(ty) = eff_ty {
                            var_types.insert(name.clone(), ty);
                        }
                    } else {
                        iface.constants.remove(name);
                    }
                    local_consts.insert(name.clone());
                    evaluated_params.insert(name.clone());
                }
            }
            DeclStmt::Dimension { items, span }
            | DeclStmt::Allocatable { items, span }
            | DeclStmt::Pointer { items, span }
            | DeclStmt::Target { items, span } => {
                let is_ap = matches!(d, DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. });
                for (n, ds) in items {
                    body::check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                    shadow_mod_attr!(n, ds, false, *span);
                    if is_ap && !local_type_names.contains(n) {
                        mod_local_ptr_alloc.insert(n.clone());
                        mod_ptr_alloc_seen.insert(n.clone());
                    }
                }
            }
            DeclStmt::Save { items, span } => {
                for it in items {
                    if let SaveItem::Var(n) = it {
                        shadow_mod_attr!(n, &[], false, *span);
                    }
                }
            }
            DeclStmt::Common { blocks, span } => {
                for blk in blocks {
                    for (n, ds) in &blk.items {
                        if !ds.is_empty() {
                            body::check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                        }
                        shadow_mod_attr!(n, ds, true, *span);
                    }
                }
            }
            DeclStmt::Equivalence { groups, span } => {
                for grp in groups {
                    for item in grp {
                        if let Some(n) = body::root_var_name_pub(item) {
                            shadow_mod_attr!(&n, &[], false, *span);
                        }
                    }
                }
            }
            DeclStmt::Data { groups, span } => {
                let mut dnames = BTreeSet::new();
                for grp in groups {
                    body::collect_data_target_names_pub(&grp.targets, &mut dnames);
                }
                for n in dnames {
                    shadow_mod_attr!(&n, &[], false, *span);
                }
            }
            DeclStmt::Implicit { rules, span } => {
                apply_implicit_rules(
                    ctx,
                    rules,
                    *span,
                    true,
                    &iface.constants,
                    &var_types,
                    &derived_map,
                    mod_pscope!(),
                    &mut iface.implicit_rules,
                );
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
                let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                let is_ext_attr = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                let is_intr_attr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                if attrs.iter().any(|a| {
                    matches!(
                        a,
                        AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
                    )
                }) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "INTENT, OPTIONAL, and VALUE attributes are only allowed on dummy arguments",
                    ));
                }
                let attr_dims: Option<&[DimSpec]> = attrs.iter().find_map(|a| match a {
                    AttrSpec::Dimension(ds) => Some(ds.as_slice()),
                    _ => None,
                });
                let bind_c = attrs.iter().find_map(|a| match a {
                    AttrSpec::BindC(n) => Some(n.clone()),
                    _ => None,
                });
                if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                    ));
                }
                let is_pub = attrs.iter().any(|a| matches!(a, AttrSpec::Public));
                let is_priv = attrs.iter().any(|a| matches!(a, AttrSpec::Private));

                let base_ty = {
                    let env = ctx
                        .const_env(&iface.constants, &var_types, &derived_map)
                        .with_implicit(&iface.implicit_rules)
                        .with_proc_scope(mod_pscope!());
                    match ctx.resolve_type_spec(ty, &env, *span) {
                        Ok(bt) => bt,
                        Err(e) => {
                            ctx.errors.push(e);
                            BaseType::INT4
                        }
                    }
                };

                for ent in entities {
                    if is_pub {
                        explicit_public.insert(ent.name.clone());
                    }
                    if is_priv {
                        explicit_private.insert(ent.name.clone());
                    }
                    let eff_alloc = is_alloc || alloc_set.contains(&ent.name);
                    let eff_ptr = is_ptr || ptr_set.contains(&ent.name);
                    let eff_ext = is_ext_attr || module_ext_names.contains(&ent.name);
                    let eff_intr = is_intr_attr || module_intr_names.contains(&ent.name);
                    let dims_slice = if !ent.dims.is_empty() {
                        ent.dims.as_slice()
                    } else if let Some(ad) = attr_dims {
                        ad
                    } else if let Some(ed) = extra_dims.get(&ent.name) {
                        ed.as_slice()
                    } else {
                        &[]
                    };

                    if eff_ext || eff_intr {
                        if local_vars.contains(&ent.name)
                            || local_decl_types.contains_key(&ent.name)
                            || local_proc_decls.contains(&ent.name)
                            || evaluated_params.contains(&ent.name)
                            || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("duplicate declaration for `{}`", ent.name),
                            ));
                            continue;
                        }
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            &ent.name,
                            decls_have_generic_name(&m.decls, &ent.name),
                        );
                        mod_ptr_alloc_seen.remove(&ent.name);
                        let mut cl_errs = Vec::new();
                        let ent_base = {
                            let env = ctx
                                .const_env(&iface.constants, &var_types, &derived_map)
                                .with_implicit(&iface.implicit_rules)
                                .with_proc_scope(mod_pscope!());
                            if let Some(cl) = &ent.char_len {
                                resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs)
                            } else {
                                base_ty
                            }
                        };
                        ctx.errors.extend(cl_errs);
                        if eff_ext && eff_intr {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "`{}` cannot have both EXTERNAL and INTRINSIC attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if eff_alloc
                            || eff_ptr
                            || !dims_slice.is_empty()
                            || is_param
                            || f77_param_names.contains(&ent.name)
                            || is_save
                            || saved_var_names.contains(&ent.name)
                            || is_target
                            || target_set.contains(&ent.name)
                            || ent.init.is_some()
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "EXTERNAL/INTRINSIC procedure `{}` cannot have array, ALLOCATABLE, POINTER, PARAMETER, SAVE, TARGET, or initializer attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if matches!(
                            ent_base,
                            BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                        ) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "EXTERNAL/INTRINSIC function `{}` cannot have deferred or non-constant CHARACTER length",
                                    ent.name
                                ),
                            ));
                        }
                        let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        local_procs.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), FType::scalar(ent_base));
                        if eff_ext {
                            let link = external_link_name(&ent.name, &norm_bind_c);
                            iface.external_names.insert(
                                ent.name.clone(),
                                ExternalNameInfo::fixed(ent.name.clone(), None),
                            );
                            iface.procs.insert(
                                ent.name.clone(),
                                ModuleProcSig {
                                    name: ent.name.clone(),
                                    link_name: link,
                                    kind: SubprogramKind::Function,
                                    is_elemental: false,
                                    proc_id: None,
                                    ret_type: FType::scalar(ent_base),
                                    ret_is_pointer: false,
                                    ret_is_allocatable: false,
                                    result_name: None,
                                    params: Vec::new(),
                                    has_explicit_interface: false,
                                    is_same_file_implicit: false,
                                    is_abstract: false,
                                    is_separate_iface: false,
                                    param_dim_specs: BTreeMap::new(),
                                    param_char_lens: BTreeMap::new(),
                                    bind_c: norm_bind_c.is_some(),
                                },
                            );
                        } else if eff_intr {
                            iface
                                .intrinsic_names
                                .insert(ent.name.clone(), ent.name.clone());
                        }
                        continue;
                    }

                    let is_f77_param = !is_param && f77_param_names.contains(&ent.name);
                    let is_dup = local_vars.contains(&ent.name)
                        || local_decl_types.contains_key(&ent.name)
                        || local_proc_decls.contains(&ent.name)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                        || if is_param {
                            evaluated_params.contains(&ent.name)
                        } else if is_f77_param {
                            false
                        } else {
                            local_consts.contains(&ent.name)
                        };
                    if is_dup {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("duplicate declaration for `{}`", ent.name),
                        ));
                        continue;
                    }
                    shadow_iface_entity(&mut iface, &mut derived_map, &mut var_types, &ent.name);
                    mod_ptr_alloc_seen.remove(&ent.name);
                    let own_dims = if !ent.dims.is_empty() {
                        ent.dims.as_slice()
                    } else {
                        attr_dims.unwrap_or(&[])
                    };
                    body::check_self_spec_refs(
                        &ent.name,
                        Some(ty),
                        ent.char_len.as_ref(),
                        own_dims,
                        ent.span,
                        &mut ctx.errors,
                    );

                    let mut cl_errs = Vec::new();
                    let mut ftype = {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(mod_pscope!());
                        let mut ent_base = base_ty;
                        if let Some(cl) = &ent.char_len {
                            ent_base =
                                resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs);
                        }
                        let array = ctx.resolve_dims(dims_slice, eff_alloc || eff_ptr, &env);
                        FType {
                            base: ent_base,
                            array,
                        }
                    };
                    var_types.insert(ent.name.clone(), ftype.clone());
                    module_attr_vars.insert(ent.name.clone());
                    if !is_param
                        && !is_f77_param
                        && (is_alloc || is_ptr || mod_local_ptr_alloc.contains(&ent.name))
                    {
                        mod_local_ptr_alloc.insert(ent.name.clone());
                        mod_ptr_alloc_seen.insert(ent.name.clone());
                    }
                    let raw_init = {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(mod_pscope!());
                        match &ent.init {
                            Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                            Some(EntityInit::Pointer(pe)) => {
                                is_null_ast_expr(pe, &env).then_some(ConstVal::Null)
                            }
                            Some(EntityInit::DataVals(dv)) => {
                                if is_param {
                                    eval_data_vals_const(dv, &env)
                                } else {
                                    coerce_data_vals_init(dv, &ftype, &env)
                                }
                            }
                            None => None,
                        }
                    };
                    ctx.errors.extend(cl_errs);
                    if is_param || f77_param_names.contains(&ent.name) {
                        if is_save
                            || saved_var_names.contains(&ent.name)
                            || is_target
                            || target_set.contains(&ent.name)
                        {
                            ctx.errors.push(FortranError::new(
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
                            false,
                            DeclRole::Parameter,
                            ent.span,
                            &mut ctx.errors,
                        );
                    } else {
                        if eff_ptr && (is_target || target_set.contains(&ent.name)) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "`{}` cannot have both POINTER and TARGET attributes",
                                    ent.name
                                ),
                            ));
                        }
                        local_var_meta.insert(ent.name.clone(), (dims_slice.to_vec(), ent.span));
                    }

                    if is_param {
                        if bind_c.is_some() {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("PARAMETER `{}` cannot have BIND(C) attribute", ent.name),
                            ));
                            let _ = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        }
                        if let Some(init) = &ent.init
                            && !check_entity_init_valid(
                                &ent.name,
                                ent.span,
                                init,
                                eff_alloc,
                                eff_ptr,
                                &mut ctx.errors,
                            )
                        {
                            continue;
                        }
                        if let Some(coerced) = finalize_parameter_const(
                            &ent.name,
                            ent.span,
                            raw_init,
                            Some(&mut ftype),
                            None,
                            &ctx.types,
                            &mut ctx.errors,
                        ) {
                            iface.constants.insert(ent.name.clone(), coerced);
                        }
                        local_consts.insert(ent.name.clone());
                        evaluated_params.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), ftype.clone());
                        var_types.insert(ent.name.clone(), ftype);
                    } else if is_f77_param {
                        if bind_c.is_some() {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("PARAMETER `{}` cannot have BIND(C) attribute", ent.name),
                            ));
                            let _ = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        }
                        if ent.init.is_some() {
                            ctx.errors.push(FortranError::new(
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
                            &ctx.types,
                            &mut ctx.errors,
                        ) {
                            iface.constants.insert(ent.name.clone(), coerced);
                        } else {
                            iface.constants.remove(&ent.name);
                        }
                        local_consts.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), ftype.clone());
                        var_types.insert(ent.name.clone(), ftype);
                    } else {
                        let init_val = match &ent.init {
                            Some(init)
                                if !check_entity_init_valid(
                                    &ent.name,
                                    ent.span,
                                    init,
                                    eff_alloc,
                                    eff_ptr,
                                    &mut ctx.errors,
                                ) =>
                            {
                                None
                            }
                            Some(EntityInit::Pointer(_)) => {
                                if raw_init.is_none() {
                                    ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "only NULL() pointer initialization is supported in MODULE declarations for `{}`",
                                            ent.name
                                        ),
                                    ));
                                    None
                                } else {
                                    Some(ConstVal::Null)
                                }
                            }
                            Some(EntityInit::Value(_)) => {
                                let coerced = raw_init.and_then(|cv| {
                                    coerce_compact_entity_init(cv, &ftype, &ctx.types)
                                });
                                if coerced.is_none() {
                                    ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "invalid or non-constant initializer for module variable `{}`",
                                            ent.name
                                        ),
                                    ));
                                }
                                coerced
                            }
                            Some(EntityInit::DataVals(_)) => {
                                if raw_init.is_none() {
                                    ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "invalid or non-constant DATA initializer for module variable `{}`",
                                            ent.name
                                        ),
                                    ));
                                }
                                raw_init
                            }
                            None => None,
                        };
                        local_vars.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), ftype.clone());
                        local_decl_inits.insert(ent.name.clone(), init_val.clone());
                        var_types.insert(ent.name.clone(), ftype.clone());
                        let var_mod = if is_submodule {
                            &sub_link_mod
                        } else {
                            link_mod
                        };
                        let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        let link = module_link_name(var_mod, &ent.name, &norm_bind_c);
                        let gid = GlobalId(ctx.globals.len() as u32);
                        let init_bytes = init_bytes_or_default(
                            init_val.as_ref(),
                            &ftype,
                            eff_alloc || eff_ptr,
                            &ctx.types,
                        );
                        ctx.globals.push(HirGlobal {
                            id: gid,
                            name: ent.name.clone(),
                            link_name: link.clone(),
                            is_exported: !ext_only && !is_submodule,
                            is_external_only: ext_only,
                            ty: ftype.clone(),
                            is_allocatable: eff_alloc,
                            is_pointer: eff_ptr,
                            init_bytes,
                            common_alias: None,
                        });
                        iface.vars.insert(
                            ent.name.clone(),
                            ModuleVarSig {
                                name: ent.name.clone(),
                                link_name: link,
                                ty: ftype,
                                is_allocatable: eff_alloc,
                                is_pointer: eff_ptr,
                                global_id: Some(gid),
                                common_alias: None,
                            },
                        );
                    }
                }
            }
            DeclStmt::Procedure {
                interface: _,
                ret_type: _,
                attrs,
                entities,
                span,
            } => {
                let is_pub = attrs.iter().any(|a| matches!(a, AttrSpec::Public));
                let is_priv = attrs.iter().any(|a| matches!(a, AttrSpec::Private));
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                let has_attr_dims = attrs.iter().any(|a| matches!(a, AttrSpec::Dimension(_)));
                if attrs.iter().any(|a| {
                    matches!(
                        a,
                        AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
                    )
                }) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "INTENT, OPTIONAL, and VALUE attributes are only allowed on dummy arguments",
                    ));
                }
                let bind_c = attrs.iter().find_map(|a| match a {
                    AttrSpec::BindC(n) => Some(n.clone()),
                    _ => None,
                });
                if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                    ));
                }
                let owner_mod = if is_submodule {
                    &sub_link_mod
                } else {
                    link_mod
                };
                for ent in entities {
                    if is_pub {
                        explicit_public.insert(ent.name.clone());
                    }
                    if is_priv {
                        explicit_private.insert(ent.name.clone());
                    }
                    let eff_ptr = is_ptr || ptr_set.contains(&ent.name);
                    let eff_alloc = is_alloc || alloc_set.contains(&ent.name);
                    let has_dims =
                        has_attr_dims || !ent.dims.is_empty() || extra_dims.contains_key(&ent.name);
                    if eff_alloc || has_dims {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("PROCEDURE `{}` cannot be an array or ALLOCATABLE", ent.name),
                        ));
                    }
                    let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                    if eff_ptr {
                        if is_target || target_set.contains(&ent.name) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "`{}` cannot have both POINTER and TARGET attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if module_ext_names.contains(&ent.name)
                            || module_intr_names.contains(&ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "EXTERNAL/INTRINSIC procedure `{}` cannot have POINTER attribute",
                                    ent.name
                                ),
                            ));
                            continue;
                        }
                        if local_vars.contains(&ent.name)
                            || local_decl_types.contains_key(&ent.name)
                            || local_proc_decls.contains(&ent.name)
                            || local_consts.contains(&ent.name)
                            || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("duplicate declaration for `{}`", ent.name),
                            ));
                            continue;
                        }
                        if let Some(init) = &ent.init
                            && check_entity_init_valid(
                                &ent.name,
                                ent.span,
                                init,
                                false,
                                true,
                                &mut ctx.errors,
                            )
                            && let EntityInit::Pointer(pe) = init
                        {
                            let env = ctx
                                .const_env(&iface.constants, &var_types, &derived_map)
                                .with_implicit(&iface.implicit_rules)
                                .with_proc_scope(mod_pscope!());
                            if !is_null_ast_expr(pe, &env) {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "only NULL() pointer initialization is supported in MODULE declarations for `{}`",
                                        ent.name
                                    ),
                                ));
                            }
                        }
                        shadow_iface_entity(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            &ent.name,
                        );
                        local_vars.insert(ent.name.clone());
                        if is_ptr || mod_local_ptr_alloc.contains(&ent.name) {
                            mod_local_ptr_alloc.insert(ent.name.clone());
                            mod_ptr_alloc_seen.insert(ent.name.clone());
                        } else {
                            mod_ptr_alloc_seen.remove(&ent.name);
                        }
                        let ftype = FType::scalar(BaseType::Procedure);
                        var_types.insert(ent.name.clone(), ftype.clone());
                        let link = module_link_name(owner_mod, &ent.name, &norm_bind_c);
                        let gid = GlobalId(ctx.globals.len() as u32);
                        ctx.globals.push(HirGlobal {
                            id: gid,
                            name: ent.name.clone(),
                            link_name: link.clone(),
                            is_exported: !ext_only && !is_submodule,
                            is_external_only: ext_only,
                            ty: ftype.clone(),
                            is_allocatable: false,
                            is_pointer: true,
                            init_bytes: Some(alloc::vec![0u8; 8]),
                            common_alias: None,
                        });
                        iface.vars.insert(
                            ent.name.clone(),
                            ModuleVarSig {
                                name: ent.name.clone(),
                                link_name: link,
                                ty: ftype,
                                is_allocatable: false,
                                is_pointer: true,
                                global_id: Some(gid),
                                common_alias: None,
                            },
                        );
                    } else {
                        if ent.init.is_some() {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "non-POINTER PROCEDURE `{}` cannot have an initializer",
                                    ent.name
                                ),
                            ));
                        }
                        if is_save
                            || saved_var_names.contains(&ent.name)
                            || is_target
                            || target_set.contains(&ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "non-POINTER PROCEDURE `{}` cannot have SAVE or TARGET attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if module_ext_names.contains(&ent.name)
                            || module_intr_names.contains(&ent.name)
                            || local_vars.contains(&ent.name)
                            || local_decl_types.contains_key(&ent.name)
                            || local_consts.contains(&ent.name)
                            || f77_param_names.contains(&ent.name)
                            || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                            || !local_proc_decls.insert(ent.name.clone())
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "duplicate or conflicting PROCEDURE declaration for `{}`",
                                    ent.name
                                ),
                            ));
                            continue;
                        }
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            &ent.name,
                            decls_have_generic_name(&m.decls, &ent.name),
                        );
                        mod_ptr_alloc_seen.remove(&ent.name);
                        local_procs.insert(ent.name.clone());
                    }
                }
            }
            DeclStmt::External { names, span } => {
                for n in names {
                    if module_intr_names.contains(n) {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!("`{n}` cannot have both EXTERNAL and INTRINSIC attributes"),
                        ));
                    } else if alloc_set.contains(n)
                        || extra_dims.contains_key(n)
                        || ptr_set.contains(n)
                        || saved_var_names.contains(n)
                        || target_set.contains(n)
                        || local_vars.contains(n)
                        || f77_param_names.contains(n)
                        || local_consts.contains(n)
                        || local_proc_decls.contains(n)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == n)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!(
                                "EXTERNAL procedure `{n}` conflicts with attribute, PROCEDURE, PARAMETER, or local entity"
                            ),
                        ));
                    } else if !local_procs.contains(n) {
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            n,
                            decls_have_generic_name(&m.decls, n),
                        );
                        mod_ptr_alloc_seen.remove(n);
                        iface.external_names.insert(
                            n.clone(),
                            ExternalNameInfo::fixed(
                                n.clone(),
                                body::implicit_type_of(&iface.implicit_rules, n),
                            ),
                        );
                    } else if !iface.procs.contains_key(n) {
                        iface.external_names.insert(
                            n.clone(),
                            ExternalNameInfo::fixed(
                                n.clone(),
                                body::implicit_type_of(&iface.implicit_rules, n),
                            ),
                        );
                    } else {
                        iface
                            .external_names
                            .insert(n.clone(), ExternalNameInfo::fixed(n.clone(), None));
                    }
                    local_procs.insert(n.clone());
                }
            }
            DeclStmt::Intrinsic { names, span } => {
                for n in names {
                    if module_ext_names.contains(n) {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!("`{n}` cannot have both EXTERNAL and INTRINSIC attributes"),
                        ));
                    } else if alloc_set.contains(n)
                        || extra_dims.contains_key(n)
                        || ptr_set.contains(n)
                        || saved_var_names.contains(n)
                        || target_set.contains(n)
                        || local_vars.contains(n)
                        || f77_param_names.contains(n)
                        || local_consts.contains(n)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == n)
                        || local_proc_decls.contains(n)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!(
                                "INTRINSIC procedure `{n}` conflicts with attribute, PROCEDURE, PARAMETER, or local entity"
                            ),
                        ));
                    } else if !local_procs.contains(n) {
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            n,
                            decls_have_generic_name(&m.decls, n),
                        );
                        mod_ptr_alloc_seen.remove(n);
                        iface.intrinsic_names.insert(n.clone(), n.clone());
                    } else {
                        iface.intrinsic_names.insert(n.clone(), n.clone());
                    }
                    local_procs.insert(n.clone());
                }
            }
            DeclStmt::Intent { span, .. }
            | DeclStmt::Optional { span, .. }
            | DeclStmt::Value { span, .. } => {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    *span,
                    "INTENT, OPTIONAL, and VALUE statements are only allowed on dummy arguments",
                ));
            }
            _ => {}
        }
    }
    let type_spans: Vec<(DerivedId, Span)> = local_type_defs
        .iter()
        .map(|(_, id, sp)| (*id, *sp))
        .collect();
    // Refresh implicit return types on untyped local EXTERNAL names after all IMPLICIT statements.
    for n in &module_ext_names {
        if !iface.procs.contains_key(n)
            && let Some(info) = iface.external_names.get_mut(n)
        {
            info.implicit_ret = body::implicit_type_of(&iface.implicit_rules, n);
            info.fixed_implicit = true;
        }
    }
    check_derived_group_layout(ctx, &type_spans);

    // Materialize attribute-only module variables (`DIMENSION`, `ALLOCATABLE`, `POINTER`,
    // `TARGET`, `SAVE`) declared without a `TypeDecl`.
    let var_mod = if is_submodule {
        &sub_link_mod
    } else {
        link_mod
    };
    {
        let mut attr_only_names: BTreeSet<String> = BTreeSet::new();
        for n in extra_dims
            .keys()
            .chain(alloc_set.iter())
            .chain(ptr_set.iter())
            .chain(target_set.iter())
            .chain(saved_var_names.iter())
        {
            if !local_type_names.contains(n) {
                attr_only_names.insert(n.clone());
            }
        }
        for vname in attr_only_names {
            materialize_implicit_module_var(
                ctx,
                &mut iface,
                &mut var_types,
                &mut derived_map,
                &mut local_vars,
                &local_consts,
                &local_procs,
                &f77_param_names,
                &m.contains,
                &module_attr_vars,
                &module_const_non_intr,
                &module_intr_names,
                &module_non_var_names,
                var_mod,
                ext_only,
                is_submodule,
                &vname,
                extra_dims.get(&vname).map(Vec::as_slice),
                alloc_set.contains(&vname),
                ptr_set.contains(&vname),
                false,
                m.span,
            );
        }
    }
    for vname in &local_vars {
        if let Some(vsig) = iface.vars.get(vname) {
            if vsig.ty.base != BaseType::Procedure
                && !local_var_meta.contains_key(vname)
                && vsig.is_pointer
                && target_set.contains(vname)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    m.span,
                    format!("`{vname}` cannot have both POINTER and TARGET attributes"),
                ));
            }
            let (raw_ds, vspan) = local_var_meta
                .get(vname)
                .map(|(ds, sp)| (ds.as_slice(), *sp))
                .unwrap_or_else(|| {
                    (
                        extra_dims.get(vname).map(Vec::as_slice).unwrap_or(&[]),
                        m.span,
                    )
                });
            validate_decl_storage_type(
                vname,
                &vsig.ty,
                raw_ds,
                vsig.is_allocatable,
                vsig.is_pointer,
                false,
                DeclRole::ModuleVar,
                vspan,
                &mut ctx.errors,
            );
        }
    }

    {
        let mut common_offsets: BTreeMap<CommonId, u64> = BTreeMap::new();
        let mut common_seen: BTreeSet<String> = BTreeSet::new();
        for decl in &m.decls {
            if let DeclStmt::Common { blocks, span } = decl {
                for blk in blocks {
                    let cid = ctx.get_or_create_common(blk.name.as_deref());
                    let mut off = *common_offsets.get(&cid).unwrap_or(&0);
                    for (vname, extra_dims_item) in &blk.items {
                        if iface.constants.contains_key(vname)
                            || local_consts.contains(vname)
                            || f77_param_names.contains(vname)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("PARAMETER `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if local_procs.contains(vname)
                            || module_ext_names.contains(vname)
                            || module_intr_names.contains(vname)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("procedure `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if local_type_names.contains(vname) {
                            continue;
                        }
                        if !common_seen.insert(vname.clone()) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("variable `{vname}` appears more than once in COMMON"),
                            ));
                            continue;
                        }
                        let ds = if !extra_dims_item.is_empty() {
                            Some(extra_dims_item.as_slice())
                        } else {
                            extra_dims.get(vname).map(Vec::as_slice)
                        };
                        materialize_implicit_module_var(
                            ctx,
                            &mut iface,
                            &mut var_types,
                            &mut derived_map,
                            &mut local_vars,
                            &local_consts,
                            &local_procs,
                            &f77_param_names,
                            &m.contains,
                            &module_attr_vars,
                            &module_const_non_intr,
                            &module_intr_names,
                            &module_non_var_names,
                            var_mod,
                            ext_only,
                            is_submodule,
                            vname,
                            ds,
                            false,
                            false,
                            true,
                            *span,
                        );
                        if local_vars.contains(vname)
                            && let Some((gid, needs_dims)) =
                                iface.vars.get(vname).and_then(|vsig| {
                                    vsig.global_id.map(|g| (g, vsig.ty.array.is_none()))
                                })
                        {
                            let resolved_extra = if needs_dims && !extra_dims_item.is_empty() {
                                let pscope = iface_proc_scope(
                                    &iface,
                                    Some(&module_attr_vars),
                                    Some(&module_const_non_intr),
                                    Some(&module_intr_names),
                                    Some(&module_non_var_names),
                                );
                                let env = ctx
                                    .const_env(&iface.constants, &var_types, &derived_map)
                                    .with_implicit(&iface.implicit_rules)
                                    .with_proc_scope(pscope);
                                ctx.resolve_dims(extra_dims_item, false, &env)
                            } else {
                                None
                            };
                            let vsig = iface.vars.get_mut(vname).unwrap();
                            if let Some(arr) = resolved_extra {
                                vsig.ty.array = Some(arr);
                                ctx.globals[gid.0 as usize].ty = vsig.ty.clone();
                                var_types.insert(vname.clone(), vsig.ty.clone());
                            }
                            if !validate_storage_assoc_var(
                                "COMMON",
                                vname,
                                &vsig.ty,
                                vsig.is_allocatable,
                                vsig.is_pointer,
                                false,
                                *span,
                                &mut ctx.errors,
                            ) {
                                continue;
                            }
                            let al = ctx.types.storage_align_of(&vsig.ty, false).max(1);
                            let sz = ctx.types.storage_size_of(&vsig.ty, false).max(1);
                            off = off.checked_next_multiple_of(al).unwrap_or(u64::MAX);
                            vsig.common_alias = Some((blk.name.clone(), off));
                            let g = &mut ctx.globals[gid.0 as usize];
                            g.common_alias = Some((cid, off));
                            g.is_exported = false;
                            let init_bytes = g.init_bytes.take();
                            let cb = &mut ctx.commons[cid.0 as usize];
                            merge_common_init_bytes(cb, off, sz, init_bytes, !ext_only);
                            off = off.saturating_add(sz);
                        }
                    }
                    common_offsets.insert(cid, off);
                }
            }
        }
    }

    // Collect and resolve module-level EQUIVALENCE groups after all module variables are declared.
    {
        let mut implicit_eq_names: BTreeSet<String> = BTreeSet::new();
        for decl in &m.decls {
            if let DeclStmt::Equivalence { groups, span } = decl {
                for grp in groups {
                    for item in grp {
                        if let Some(n) = body::root_var_name_pub(item) {
                            if iface.constants.contains_key(&n)
                                || local_consts.contains(&n)
                                || f77_param_names.contains(&n)
                            {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!("PARAMETER `{n}` cannot appear in EQUIVALENCE"),
                                ));
                            } else if local_procs.contains(&n)
                                || module_ext_names.contains(&n)
                                || module_intr_names.contains(&n)
                            {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!("procedure `{n}` cannot appear in EQUIVALENCE"),
                                ));
                            } else if !local_type_names.contains(&n) {
                                implicit_eq_names.insert(n);
                            }
                        }
                    }
                }
            }
        }
        for vname in implicit_eq_names {
            materialize_implicit_module_var(
                ctx,
                &mut iface,
                &mut var_types,
                &mut derived_map,
                &mut local_vars,
                &local_consts,
                &local_procs,
                &f77_param_names,
                &m.contains,
                &module_attr_vars,
                &module_const_non_intr,
                &module_intr_names,
                &module_non_var_names,
                var_mod,
                ext_only,
                is_submodule,
                &vname,
                None,
                false,
                false,
                false,
                m.span,
            );
        }
        let mut parsed_groups: Vec<Vec<(String, i64)>> = Vec::new();
        let mut eq_errs: Vec<FortranError> = Vec::new();
        {
            let pscope = iface_proc_scope(
                &iface,
                Some(&module_attr_vars),
                Some(&module_const_non_intr),
                Some(&module_intr_names),
                Some(&module_non_var_names),
            );
            let env = ctx
                .const_env(&iface.constants, &var_types, &derived_map)
                .with_implicit(&iface.implicit_rules)
                .with_proc_scope(pscope);
            for decl in &m.decls {
                if let DeclStmt::Equivalence { groups, span } = decl {
                    for grp in groups {
                        let mut items = Vec::new();
                        let mut grp_ok = true;
                        for item in grp {
                            let mut var_rejected = false;
                            let entry = eval_equiv_offset(item, &env, &mut |n, _| {
                                if !local_vars.contains(n) {
                                    var_rejected = true;
                                    return None;
                                }
                                let Some(v) = iface.vars.get(n) else {
                                    var_rejected = true;
                                    return None;
                                };
                                if !validate_storage_assoc_var(
                                    "EQUIVALENCE",
                                    n,
                                    &v.ty,
                                    v.is_allocatable,
                                    v.is_pointer,
                                    false,
                                    *span,
                                    &mut eq_errs,
                                ) {
                                    grp_ok = false;
                                    var_rejected = true;
                                    return None;
                                }
                                Some((String::from(n), v.ty.clone()))
                            });
                            if let Some((vname, _, boff)) = entry {
                                items.push((vname, boff));
                            } else if !var_rejected {
                                grp_ok = false;
                                eq_errs.push(FortranError::new(
                                    Phase::Sema,
                                    item.span,
                                    String::from("invalid EQUIVALENCE object or subscript"),
                                ));
                            }
                        }
                        if grp_ok && items.len() >= 2 {
                            parsed_groups.push(items);
                        }
                    }
                }
            }
        }
        ctx.errors.extend(eq_errs);
        let safe_scope = scope_key.replace(':', "__");
        let (comps, has_conflict) = solve_equiv_components(&parsed_groups);
        if has_conflict {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                m.span,
                String::from("conflicting offsets in EQUIVALENCE"),
            ));
        }
        for (eq_idx, comp) in comps.into_iter().enumerate() {
            let common_members: Vec<(CommonId, Option<String>, u64, i64)> = comp
                .iter()
                .filter_map(|(name, rel_off)| {
                    let vsig = iface.vars.get(name)?;
                    let gid = vsig.global_id?;
                    let (cid, c_off) = ctx.globals[gid.0 as usize].common_alias?;
                    let cname = ctx.commons[cid.0 as usize].name.clone();
                    Some((cid, cname, c_off, *rel_off))
                })
                .collect();
            if let Some(&(cid, ref cname, anchor_coff, anchor_rel)) = common_members.first() {
                let mut common_ok = true;
                for &(other_cid, _, other_coff, other_rel) in &common_members[1..] {
                    if other_cid != cid {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            m.span,
                            String::from("EQUIVALENCE cannot associate different COMMON blocks"),
                        ));
                        common_ok = false;
                    } else if (other_coff as i64)
                        != (anchor_coff as i64).saturating_add(other_rel.saturating_sub(anchor_rel))
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            m.span,
                            String::from("conflicting COMMON offsets in EQUIVALENCE"),
                        ));
                        common_ok = false;
                    }
                }
                if !common_ok {
                    continue;
                }
                let mut neg_ext = false;
                for (_, off) in &comp {
                    let raw_off =
                        (anchor_coff as i64).saturating_add(off.saturating_sub(anchor_rel));
                    if raw_off < 0 {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            m.span,
                            String::from(
                                "EQUIVALENCE cannot extend a COMMON block before its beginning",
                            ),
                        ));
                        neg_ext = true;
                        break;
                    }
                }
                if neg_ext {
                    continue;
                }
                for (name, off) in comp {
                    let target_off =
                        (anchor_coff as i64).saturating_add(off.saturating_sub(anchor_rel)) as u64;
                    if let Some(vsig) = iface.vars.get_mut(&name)
                        && let Some(gid) = vsig.global_id
                    {
                        vsig.common_alias = Some((cname.clone(), target_off));
                        let g = &mut ctx.globals[gid.0 as usize];
                        let sz = ctx
                            .types
                            .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer)
                            .max(1);
                        g.common_alias = Some((cid, target_off));
                        g.is_exported = false;
                        let init_bytes = g.init_bytes.take();
                        let cb = &mut ctx.commons[cid.0 as usize];
                        merge_common_init_bytes(cb, target_off, sz, init_bytes, !ext_only);
                    }
                }
            } else if !ext_only {
                let min_off = comp.iter().map(|(_, o)| *o).min().unwrap_or(0);
                let mut max_end = 0u64;
                let mut members: Vec<(GlobalId, u64)> = Vec::new();
                for (name, off) in comp {
                    let rel = off.saturating_sub(min_off).max(0) as u64;
                    if let Some(vsig) = iface.vars.get(&name)
                        && let Some(gid) = vsig.global_id
                    {
                        let g = &ctx.globals[gid.0 as usize];
                        let sz = ctx
                            .types
                            .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer)
                            .max(1);
                        max_end = max_end.max(rel.saturating_add(sz));
                        members.push((gid, rel));
                    }
                }
                if members.len() >= 2 && max_end > 0 {
                    let cid = CommonId(ctx.commons.len() as u32);
                    let init_bytes = if max_end <= MAX_STATIC_OBJECT_BYTES {
                        let mut init_buf = alloc::vec![0u8; max_end as usize];
                        let mut any_init = false;
                        for &(gid, rel) in &members {
                            if let Some(gb) = ctx.globals[gid.0 as usize].init_bytes.take() {
                                let start = rel as usize;
                                let copy = gb.len().min(init_buf.len().saturating_sub(start));
                                init_buf[start..start + copy].copy_from_slice(&gb[..copy]);
                                any_init = true;
                            }
                        }
                        any_init.then_some(init_buf)
                    } else {
                        None
                    };
                    ctx.commons.push(HirCommonBlock {
                        id: cid,
                        name: None,
                        link_name: format!("__eqv_{safe_scope}_{eq_idx}"),
                        size: max_end,
                        align: 8,
                        init_bytes,
                    });
                    for (gid, rel) in members {
                        ctx.globals[gid.0 as usize].common_alias = Some((cid, rel));
                    }
                }
            }
        }
    }

    // Materialize implicitly-typed module variables referenced by module-level DATA statements.
    {
        let mut implicit_data_names: BTreeSet<String> = BTreeSet::new();
        for d in &m.decls {
            if let DeclStmt::Data { groups, span } = d {
                for grp in groups {
                    let mut names = BTreeSet::new();
                    body::collect_data_target_names_pub(&grp.targets, &mut names);
                    for n in names {
                        if iface.constants.contains_key(&n)
                            || local_consts.contains(&n)
                            || f77_param_names.contains(&n)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("PARAMETER `{n}` cannot appear in DATA"),
                            ));
                        } else if local_procs.contains(&n)
                            || module_ext_names.contains(&n)
                            || module_intr_names.contains(&n)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("procedure `{n}` cannot appear in DATA"),
                            ));
                        } else if !local_type_names.contains(&n) {
                            implicit_data_names.insert(n);
                        }
                    }
                }
            }
        }
        for vname in implicit_data_names {
            materialize_implicit_module_var(
                ctx,
                &mut iface,
                &mut var_types,
                &mut derived_map,
                &mut local_vars,
                &local_consts,
                &local_procs,
                &f77_param_names,
                &m.contains,
                &module_attr_vars,
                &module_const_non_intr,
                &module_intr_names,
                &module_non_var_names,
                var_mod,
                ext_only,
                is_submodule,
                &vname,
                None,
                false,
                false,
                false,
                m.span,
            );
        }
    }

    // Apply module-level DATA statements after EQUIVALENCE so aliased members write into shared storage.
    if !ext_only {
        for d in &m.decls {
            if let DeclStmt::Data { groups, span } = d {
                for grp in groups {
                    let mut dv_errs = Vec::new();
                    let expanded = {
                        let pscope = iface_proc_scope(
                            &iface,
                            Some(&module_attr_vars),
                            Some(&module_const_non_intr),
                            Some(&module_intr_names),
                            Some(&module_non_var_names),
                        );
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(pscope);
                        expand_data_vals(&grp.values, &env, &mut dv_errs)
                    };
                    ctx.errors.extend(dv_errs);
                    let mut vi = 0usize;
                    for tgt in &grp.targets {
                        apply_module_data_target(
                            ctx,
                            tgt,
                            &expanded,
                            &mut vi,
                            &iface,
                            &local_vars,
                            &var_types,
                            &derived_map,
                            iface_proc_scope(
                                &iface,
                                Some(&module_attr_vars),
                                Some(&module_const_non_intr),
                                Some(&module_intr_names),
                                Some(&module_non_var_names),
                            ),
                            *span,
                        );
                    }
                }
            }
        }
    }

    // Store partial module interface so `CONTAINS` subprogram headers can look up module
    // constants and derived types while computing their signatures.
    ctx.modules.insert(scope_key.clone(), iface.clone());

    // Register all `CONTAINS` module procedures.
    let mut seen_contains: BTreeSet<String> = BTreeSet::new();
    for sub in &m.contains {
        if !seen_contains.insert(sub.name.clone()) {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!("duplicate procedure `{}` in CONTAINS", sub.name),
            ));
            continue;
        }
        if local_vars.contains(&sub.name)
            || local_consts.contains(&sub.name)
            || local_procs.contains(&sub.name)
            || module_intr_names.contains(&sub.name)
            || attr_shadowed.contains(&sub.name)
            || local_type_defs.iter().any(|(tn, _, _)| tn == &sub.name)
        {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!(
                    "CONTAINS procedure `{}` conflicts with local entity of the same name",
                    sub.name
                ),
            ));
            continue;
        }
        let is_submod_private = is_submodule && !sub.is_module_proc;
        let proc_mod = if is_submod_private {
            &sub_link_mod
        } else {
            link_mod
        };
        let sig = if sub.is_separate_module_proc || (is_submodule && sub.is_module_proc) {
            let parent_sig = m
                .parent_module
                .as_ref()
                .and_then(|pn| ctx.modules.get(pn))
                .and_then(|pm| pm.procs.get(&sub.name))
                .filter(|p| p.is_separate_iface && !p.is_abstract)
                .cloned();
            let Some(inherited) = parent_sig else {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "separate MODULE procedure `{}` requires an unimplemented matching interface in an ancestor module",
                        sub.name
                    ),
                ));
                continue;
            };
            if sub.is_separate_module_proc {
                inherited
            } else {
                let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
                let link = module_link_name(proc_mod, &sub.name, &norm_bind_c);
                let def_sig = body::compute_subprogram_sig_with_host(
                    ctx,
                    sub,
                    Some(&scope_key),
                    None,
                    None,
                    None,
                    Some((
                        &module_const_non_intr,
                        &module_intr_names,
                        &module_non_var_names,
                    )),
                    None,
                    true,
                    false,
                    &link,
                );
                if !separate_module_proc_matches(&inherited, &def_sig, &ctx.types) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!(
                            "separate MODULE procedure `{}` does not match its interface in ancestor module",
                            sub.name
                        ),
                    ));
                    continue;
                }
                def_sig
            }
        } else {
            let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
            let link = module_link_name(proc_mod, &sub.name, &norm_bind_c);
            body::compute_subprogram_sig_with_host(
                ctx,
                sub,
                Some(&scope_key),
                None,
                None,
                None,
                Some((
                    &module_const_non_intr,
                    &module_intr_names,
                    &module_non_var_names,
                )),
                None,
                true,
                false,
                &link,
            )
        };
        let mut stub = HirProc::new_stub(
            sub.name.clone(),
            sig.link_name.clone(),
            sig.kind,
            sig.ret_type.clone(),
            !ext_only && !is_submod_private,
            ext_only,
            sub.span,
        );
        stub.end_label = sub.end_label;
        stub.source_file = u_idx as u32;
        let pid = ctx.alloc_proc_id(stub);
        let mut full_sig = sig;
        full_sig.proc_id = Some(pid);
        full_sig.is_separate_iface = false;
        let keep_gen = decls_have_generic_name(&m.decls, &sub.name)
            || (sub.is_module_proc && is_submodule && iface.generics.contains_key(&sub.name));
        shadow_iface_entity_with(
            &mut iface,
            &mut derived_map,
            &mut var_types,
            &sub.name,
            keep_gen,
        );
        iface.procs.insert(sub.name.clone(), full_sig.clone());
        if sub.is_module_proc && is_submodule {
            patch_separate_proc_id(&mut iface, &sub.name, &full_sig.link_name, pid);
        }
        if let Some(ref parent) = m.parent_module
            && sub.is_module_proc
            && let Some(pm) = ctx.modules.get_mut(parent)
        {
            patch_separate_proc_id(pm, &sub.name, &full_sig.link_name, pid);
        }
        jobs.push((u_idx, ext_only, scope_key.clone(), sub, pid));
    }

    // Refresh module snapshot so `MODULE SUBROUTINE/FUNCTION` interface bodies see `CONTAINS`
    // procedures (and in submodules, shadowed parent entities).
    ctx.modules.insert(scope_key.clone(), iface.clone());

    // Process `INTERFACE` blocks in two passes so forward-referenced `MODULE SUBROUTINE/FUNCTION`
    // interface bodies are visible to `MODULE PROCEDURE` lists in earlier generic interfaces.
    let mod_iface_hints = body::collect_scope_proc_hints(
        &iface.procs,
        &m.decls,
        &ptr_set,
        &BTreeSet::new(),
        is_submodule,
        &use_imported_names,
    );
    let mut iface_bodies_per_decl: Vec<Vec<ModuleProcSig>> = Vec::new();
    let mut seen_iface_bodies: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        let mut body_sigs = Vec::new();
        if let DeclStmt::Interface(ib) = d {
            for sub in &ib.bodies {
                if ib.is_abstract && sub.is_module_proc {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!(
                            "ABSTRACT INTERFACE body `{}` cannot have the MODULE prefix",
                            sub.name
                        ),
                    ));
                    continue;
                }
                if !seen_iface_bodies.insert(sub.name.clone())
                    || seen_contains.contains(&sub.name)
                    || local_vars.contains(&sub.name)
                    || local_consts.contains(&sub.name)
                    || local_proc_decls.contains(&sub.name)
                    || module_ext_names.contains(&sub.name)
                    || module_intr_names.contains(&sub.name)
                    || attr_shadowed.contains(&sub.name)
                    || local_type_defs.iter().any(|(tn, _, _)| tn == &sub.name)
                {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!(
                            "INTERFACE body `{}` conflicts with local entity or CONTAINS procedure of the same name",
                            sub.name
                        ),
                    ));
                    continue;
                }
                let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
                let link = if sub.is_module_proc {
                    module_link_name(link_mod, &sub.name, &norm_bind_c)
                } else {
                    external_link_name(&sub.name, &norm_bind_c)
                };
                let mut sig = body::compute_subprogram_sig_with_host(
                    ctx,
                    sub,
                    Some(&scope_key),
                    None,
                    None,
                    Some(&mod_iface_hints),
                    sub.is_module_proc.then_some((
                        &module_const_non_intr,
                        &module_intr_names,
                        &module_non_var_names,
                    )),
                    None,
                    sub.is_module_proc,
                    true,
                    &link,
                );
                sig.is_abstract = ib.is_abstract;
                sig.is_separate_iface = sub.is_module_proc && !ib.is_abstract;
                shadow_iface_entity_with(
                    &mut iface,
                    &mut derived_map,
                    &mut var_types,
                    &sub.name,
                    !ib.is_abstract && decls_have_generic_name(&m.decls, &sub.name),
                );
                iface.procs.insert(sub.name.clone(), sig.clone());
                body_sigs.push(sig);
            }
        }
        iface_bodies_per_decl.push(body_sigs);
    }
    // Shadow parent-module ABSTRACT INTERFACEs in a SUBMODULE before resolving `PROCEDURE(name)`
    // when a submodule non-abstract generic INTERFACE declares the same name.
    if is_submodule {
        for d in &m.decls {
            if let DeclStmt::Interface(ib) = d
                && !ib.is_abstract
                && let Some(GenericSpec::Name(gname)) = &ib.spec
                && iface.procs.get(gname).is_some_and(|p| p.is_abstract)
                && !seen_iface_bodies.contains(gname)
                && !use_imported_names.contains(gname)
            {
                iface.procs.remove(gname);
            }
        }
    }
    // Bind explicit interface signatures onto module `PROCEDURE(...)` declarations (pointer and non-pointer)
    // before resolving generic/operator/assignment `INTERFACE` member lists so `PROCEDURE :: p` resolves.
    for d in &m.decls {
        if let DeclStmt::Procedure {
            interface,
            ret_type,
            attrs,
            entities,
            span,
        } = d
        {
            let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
            let bind_c = attrs.iter().find_map(|a| match a {
                AttrSpec::BindC(n) => Some(n.clone()),
                _ => None,
            });
            let pscope = iface_proc_scope(
                &iface,
                Some(&module_attr_vars),
                Some(&module_const_non_intr),
                Some(&module_intr_names),
                Some(&module_non_var_names),
            );
            let (iface_sig, explicit_ret) = resolve_procedure_decl_sig(
                ctx,
                interface.as_deref(),
                ret_type.as_ref(),
                &iface.procs,
                &iface.constants,
                &var_types,
                &derived_map,
                &iface.implicit_rules,
                pscope,
                true,
                *span,
            );
            for ent in entities {
                let eff_ptr = is_ptr || ptr_set.contains(&ent.name);
                if eff_ptr && iface_sig.as_ref().is_some_and(|s| s.is_elemental) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        ent.span,
                        format!(
                            "procedure pointer `{}` cannot have an ELEMENTAL interface",
                            ent.name
                        ),
                    ));
                }
                let bound_sig = bind_procedure_decl_sig(
                    &ent.name,
                    eff_ptr,
                    eff_ptr,
                    &bind_c,
                    iface_sig.as_ref(),
                    explicit_ret.as_ref(),
                );
                if !eff_ptr {
                    let implicit_ret = bound_sig
                        .is_none()
                        .then(|| body::implicit_type_of(&iface.implicit_rules, &ent.name))
                        .flatten();
                    iface.external_names.insert(
                        ent.name.clone(),
                        ExternalNameInfo::fixed(ent.name.clone(), implicit_ret),
                    );
                }
                if let Some(sig) = bound_sig {
                    iface.procs.insert(ent.name.clone(), sig);
                }
            }
        }
    }

    for (d, body_sigs) in m.decls.iter().zip(iface_bodies_per_decl) {
        if let DeclStmt::Interface(ib) = d {
            let members = collect_interface_members(
                ib,
                body_sigs,
                &iface.procs,
                |mp| iface.vars.get(mp).is_some_and(|v| v.is_pointer) || ptr_set.contains(mp),
                &mut ctx.errors,
            );
            if !ib.is_abstract
                && let Some(spec) = &ib.spec
            {
                match spec {
                    GenericSpec::Name(gname) => {
                        if local_vars.contains(gname)
                            || local_consts.contains(gname)
                            || f77_param_names.contains(gname)
                            || attr_shadowed.contains(gname)
                            || iface.procs.get(gname).is_some_and(|p| p.is_abstract)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ib.span,
                                format!(
                                    "generic INTERFACE `{gname}` conflicts with local entity or ABSTRACT INTERFACE of the same name"
                                ),
                            ));
                            continue;
                        }
                        iface.constants.remove(gname);
                        iface.vars.remove(gname);
                        iface
                            .generics
                            .entry(gname.clone())
                            .or_default()
                            .extend(members);
                    }
                    GenericSpec::Operator(op) => {
                        let valid = filter_operator_members(op, members, ib.span, &mut ctx.errors);
                        iface.operators.entry(op.clone()).or_default().extend(valid);
                    }
                    GenericSpec::Assignment => {
                        let valid = filter_assignment_members(members, ib.span, &mut ctx.errors);
                        iface.assignments.extend(valid);
                    }
                }
            }
        }
    }

    // Record private names (while keeping all names in `iface` so internal module procs see them,
    // external `USE` filters against `private_names`).
    if default_private {
        for k in iface
            .constants
            .keys()
            .chain(iface.vars.keys())
            .chain(iface.procs.keys())
            .chain(iface.generics.keys())
            .chain(iface.derived_types.keys())
            .chain(iface.external_names.keys())
            .chain(iface.intrinsic_names.keys())
        {
            if !explicit_public.contains(k) {
                iface.private_names.insert(k.clone());
            }
        }
        for op in iface.operators.keys() {
            let key = op_access_key(op);
            if !explicit_public.contains(&key) {
                iface.private_names.insert(key);
            }
        }
        if !iface.assignments.is_empty() && !explicit_public.contains(ASSIGN_ACCESS_KEY) {
            iface.private_names.insert(String::from(ASSIGN_ACCESS_KEY));
        }
    }
    for priv_name in explicit_private {
        iface.private_names.insert(priv_name);
    }

    // Ensure every derived type referenced by this module interface (e.g. via `USE m, ONLY: f`
    // where `f` uses a type not listed in `ONLY`) is stored as a private dependency type so
    // `.mod` serialization always remains self-contained.
    attach_referenced_derived_deps(&mut iface, &ctx.types);

    ctx.modules.insert(scope_key, iface);
    if !ext_only && m.parent_module.is_none() {
        ctx.emitted_modules.push(m.name.clone());
    }
}

pub(super) fn attach_referenced_derived_deps(iface: &mut ModuleInterface, types: &TypeTable) {
    let existing: BTreeSet<DerivedId> = iface.derived_types.values().map(|dt| dt.id).collect();
    let ids = super::super::modfile::collect_interface_derived_ids(iface, false, Some(types));
    for did in ids {
        if !existing.contains(&did)
            && let Some(dt) = types.try_get_derived(did)
        {
            let key = format!("__dep_{}", did.0);
            iface.derived_types.insert(key.clone(), dt.clone());
            iface.private_names.insert(key);
        }
    }
}

/// Shared `USE` import visitor dispatching `(local, remote)` names, operators, and assignments.
pub(crate) fn visit_use_imports<FName, FOp, FAssign>(
    src: &ModuleInterface,
    u: Option<&UseStmt>,
    include_private: bool,
    mut on_name: FName,
    mut on_op: FOp,
    mut on_assign: FAssign,
) where
    FName: FnMut(&str, &str),
    FOp: FnMut(&str, &[ModuleProcSig]),
    FAssign: FnMut(&[ModuleProcSig]),
{
    let mut emit_name = |local: &str, remote: &str| {
        if include_private || !src.private_names.contains(remote) {
            on_name(local, remote);
        }
    };
    match u {
        Some(us) if us.only => {
            for item in &us.items {
                match item {
                    UseItem::Rename { local, remote } => emit_name(local, remote),
                    UseItem::Generic(GenericSpec::Operator(op)) => {
                        if (include_private || !src.private_names.contains(&op_access_key(op)))
                            && let Some(list) = src.operators.get(op)
                        {
                            on_op(op, list);
                        }
                    }
                    UseItem::Generic(GenericSpec::Assignment) => {
                        if include_private || !src.private_names.contains(ASSIGN_ACCESS_KEY) {
                            on_assign(&src.assignments);
                        }
                    }
                    UseItem::Generic(GenericSpec::Name(n)) => emit_name(n, n),
                }
            }
        }
        _ => {
            let mut renames: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            if let Some(us) = u {
                for item in &us.items {
                    if let UseItem::Rename { local, remote } = item {
                        renames
                            .entry(remote.as_str())
                            .or_default()
                            .push(local.as_str());
                    }
                }
            }
            let mut visited: BTreeSet<&str> = BTreeSet::new();
            for k in src
                .constants
                .keys()
                .chain(src.derived_types.keys())
                .chain(src.vars.keys())
                .chain(src.procs.keys())
                .chain(src.generics.keys())
                .chain(src.external_names.keys())
                .chain(src.intrinsic_names.keys())
            {
                if visited.insert(k.as_str()) {
                    if let Some(locals) = renames.get(k.as_str()) {
                        for &local in locals {
                            emit_name(local, k);
                        }
                    } else {
                        emit_name(k, k);
                    }
                }
            }
            for (op, list) in &src.operators {
                if include_private || !src.private_names.contains(&op_access_key(op)) {
                    on_op(op, list);
                }
            }
            if !src.assignments.is_empty()
                && (include_private || !src.private_names.contains(ASSIGN_ACCESS_KEY))
            {
                on_assign(&src.assignments);
            }
        }
    }
}

fn shadow_iface_entity(
    iface: &mut ModuleInterface,
    derived_map: &mut BTreeMap<String, DerivedId>,
    var_types: &mut BTreeMap<String, FType>,
    name: &str,
) {
    shadow_iface_entity_with(iface, derived_map, var_types, name, false);
}

fn shadow_iface_entity_with(
    iface: &mut ModuleInterface,
    derived_map: &mut BTreeMap<String, DerivedId>,
    var_types: &mut BTreeMap<String, FType>,
    name: &str,
    keep_generic: bool,
) {
    iface.constants.remove(name);
    iface.derived_types.remove(name);
    iface.vars.remove(name);
    iface.procs.remove(name);
    iface.external_names.remove(name);
    iface.intrinsic_names.remove(name);
    if !keep_generic {
        iface.generics.remove(name);
    }
    derived_map.remove(name);
    var_types.remove(name);
}

pub(super) fn patch_separate_proc_id(
    target: &mut ModuleInterface,
    name: &str,
    link_name: &str,
    pid: ProcId,
) {
    if let Some(ps) = target.procs.get_mut(name)
        && ps.link_name == link_name
        && ps.is_separate_iface
    {
        ps.proc_id = Some(pid);
        ps.is_separate_iface = false;
    }
    for list in target
        .generics
        .values_mut()
        .chain(target.operators.values_mut())
    {
        for ps in list.iter_mut() {
            if ps.link_name == link_name && ps.proc_id.is_none() {
                ps.proc_id = Some(pid);
                ps.is_separate_iface = false;
            }
        }
    }
    for ps in &mut target.assignments {
        if ps.link_name == link_name && ps.proc_id.is_none() {
            ps.proc_id = Some(pid);
            ps.is_separate_iface = false;
        }
    }
}

fn ftype_matches_separate_iface(iface: &FType, def: &FType, types: &TypeTable) -> bool {
    let base_ok = match (iface.base, def.base) {
        (BaseType::Derived(a), BaseType::Derived(b)) => types.derived_types_compatible(a, b),
        (BaseType::Character(ca), BaseType::Character(cb)) => match (ca, cb) {
            (CharLen::Const(la), CharLen::Const(lb)) => la == lb,
            (CharLen::Assumed, CharLen::Assumed) | (CharLen::Deferred, CharLen::Deferred) => true,
            (CharLen::Dynamic, CharLen::Dynamic | CharLen::Const(_))
            | (CharLen::Const(_), CharLen::Dynamic) => true,
            _ => false,
        },
        (a, b) => a == b,
    };
    if !base_ok {
        return false;
    }
    match (&iface.array, &def.array) {
        (None, None) => true,
        (Some(ia), Some(da)) => {
            ia.dims.len() == da.dims.len()
                && ia.kind == da.kind
                && ia.dims.iter().zip(da.dims.iter()).all(|(id, dd)| {
                    match (id.const_extent(), dd.const_extent()) {
                        (Some(ie), Some(de)) => ie == de,
                        _ => true,
                    }
                })
        }
        _ => false,
    }
}

pub(super) fn separate_module_proc_matches(
    iface: &ModuleProcSig,
    def: &ModuleProcSig,
    types: &TypeTable,
) -> bool {
    if iface.kind != def.kind
        || iface.is_elemental != def.is_elemental
        || iface.bind_c != def.bind_c
        || iface.link_name != def.link_name
        || iface.ret_is_pointer != def.ret_is_pointer
        || iface.ret_is_allocatable != def.ret_is_allocatable
        || !ftype_matches_separate_iface(&iface.ret_type, &def.ret_type, types)
        || iface.params.len() != def.params.len()
    {
        return false;
    }
    iface.params.iter().zip(def.params.iter()).all(|(ip, dp)| {
        ip.is_alt_return == dp.is_alt_return
            && (ip.is_alt_return
                || (ip.name == dp.name
                    && ip.intent == dp.intent
                    && ip.is_optional == dp.is_optional
                    && ip.is_value == dp.is_value
                    && ip.is_allocatable == dp.is_allocatable
                    && ip.is_pointer == dp.is_pointer
                    && ftype_matches_separate_iface(&ip.ty, &dp.ty, types)))
    })
}

/// Entity maps to clear when a `USE` statement imports a local name.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct UseClearMask {
    pub consts: bool,
    pub vars: bool,
    pub var_types: bool,
    pub procs: bool,
    pub derived: bool,
    pub generics: bool,
}

/// Compute which local entity maps must be cleared on a `USE` import while preserving
/// F2003 derived-type + generic-constructor and specific + generic coexistence.
pub(crate) fn compute_use_clear_mask(
    first_import: bool,
    has_c: bool,
    has_dt: bool,
    has_v: bool,
    has_p: bool,
    has_g: bool,
) -> UseClearMask {
    if !(has_c || has_dt || has_v || has_p || has_g) {
        return UseClearMask::default();
    }
    if first_import {
        UseClearMask {
            consts: !has_c,
            vars: !has_v,
            var_types: !has_v,
            procs: !has_p,
            derived: !has_dt,
            generics: !has_g,
        }
    } else {
        UseClearMask {
            consts: !has_c && (has_v || has_p || has_dt || has_g),
            vars: !has_v && (has_c || has_p || has_dt || has_g),
            var_types: !has_v && (has_c || has_p || has_dt || has_g),
            procs: !has_p && (has_c || has_v || has_dt),
            derived: !has_dt && (has_c || has_v || has_p),
            generics: !has_g && (has_c || has_v),
        }
    }
}

fn import_use_into_module(
    ctx: &mut SemaCtx,
    u: &UseStmt,
    dst: &mut ModuleInterface,
    derived_map: &mut BTreeMap<String, DerivedId>,
    var_types: &mut BTreeMap<String, FType>,
    use_imported_names: &mut BTreeSet<String>,
) {
    let Some(src) = ctx.modules.get(&u.module_name).cloned() else {
        ctx.errors.push(FortranError::new(
            Phase::Sema,
            u.span,
            format!("cannot find module `{}`", u.module_name),
        ));
        return;
    };
    let ModuleInterface {
        constants: dst_constants,
        derived_types: dst_derived_types,
        vars: dst_vars,
        procs: dst_procs,
        generics: dst_generics,
        operators: dst_operators,
        assignments: dst_assignments,
        external_names: dst_external_names,
        intrinsic_names: dst_intrinsic_names,
        ..
    } = dst;
    visit_use_imports(
        &src,
        Some(u),
        false,
        |local, remote| {
            let has_c = src.constants.contains_key(remote);
            let has_dt = src.derived_types.contains_key(remote);
            let has_v = src.vars.contains_key(remote);
            let ext_info = src.external_names.get(remote).cloned();
            let intr_target = src.intrinsic_names.get(remote).cloned();
            let proc_sig = src.procs.get(remote);
            let has_p = proc_sig.is_some() || ext_info.is_some() || intr_target.is_some();
            let has_g = src.generics.contains_key(remote);
            let first = (has_c || has_dt || has_v || has_p || has_g)
                && use_imported_names.insert(String::from(local));
            let clr = compute_use_clear_mask(first, has_c, has_dt, has_v, has_p, has_g);
            let prev_is_abstract = dst_procs.get(local).is_some_and(|p| p.is_abstract);
            if clr.consts {
                dst_constants.remove(local);
            }
            if clr.vars {
                dst_vars.remove(local);
            }
            if clr.var_types {
                var_types.remove(local);
            }
            if clr.procs || has_p {
                dst_procs.remove(local);
                dst_external_names.remove(local);
                dst_intrinsic_names.remove(local);
            }
            if clr.derived {
                dst_derived_types.remove(local);
                derived_map.remove(local);
            }
            if clr.generics {
                dst_generics.remove(local);
            }
            if has_g && prev_is_abstract {
                if !first {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        u.span,
                        format!(
                            "USE-associated generic INTERFACE `{local}` conflicts with ABSTRACT INTERFACE of the same name"
                        ),
                    ));
                }
                if !has_p {
                    dst_procs.remove(local);
                }
            }
            if proc_sig.is_some_and(|p| p.is_abstract) && dst_generics.contains_key(local) {
                if !first {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        u.span,
                        format!(
                            "USE-associated ABSTRACT INTERFACE `{local}` conflicts with generic INTERFACE of the same name"
                        ),
                    ));
                }
                dst_generics.remove(local);
            }
            if let Some(c) = src.constants.get(remote) {
                dst_constants.insert(String::from(local), c.clone());
            }
            if let Some(dt) = src.derived_types.get(remote) {
                dst_derived_types.insert(String::from(local), dt.clone());
                derived_map.insert(String::from(local), dt.id);
            }
            if let Some(v) = src.vars.get(remote) {
                dst_vars.insert(String::from(local), v.clone());
                var_types.insert(String::from(local), v.ty.clone());
            }
            if let Some(p) = proc_sig {
                let mut pc = p.clone();
                pc.is_separate_iface = false;
                dst_procs.insert(String::from(local), pc);
            }
            if let Some(info) = ext_info {
                dst_external_names.insert(String::from(local), info);
                dst_intrinsic_names.remove(local);
            }
            if let Some(target) = intr_target {
                dst_intrinsic_names.insert(String::from(local), target);
                dst_external_names.remove(local);
            }
            if let Some(g) = src.generics.get(remote) {
                dst_generics
                    .entry(String::from(local))
                    .or_default()
                    .extend(g.clone());
            }
        },
        |op, list| {
            dst_operators
                .entry(String::from(op))
                .or_default()
                .extend(list.iter().cloned());
        },
        |assigns| dst_assignments.extend(assigns.iter().cloned()),
    );
}

#[allow(clippy::too_many_arguments)]
fn apply_module_data_target(
    ctx: &mut SemaCtx,
    target: &DataTarget,
    vals: &[ExpandedDataVal],
    val_idx: &mut usize,
    iface: &ModuleInterface,
    local_vars: &BTreeSet<String>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    proc_scope: ConstProcScope<'_>,
    span: Span,
) {
    let def_i = ctx.opts.default_int_kind;
    let def_r = ctx.opts.default_real_kind;
    let SemaCtx {
        globals,
        commons,
        types,
        errors,
        ..
    } = ctx;
    let mut state = (globals.as_mut_slice(), commons.as_mut_slice(), errors);
    let mut reported_val_err = false;
    let bad_spans = apply_data_target_with(
        &mut state,
        target,
        vals,
        val_idx,
        &iface.constants,
        var_types,
        derived_map,
        Some(&iface.implicit_rules),
        proc_scope,
        types,
        def_i,
        def_r,
        |(_, _, errs), vname, _| {
            if !local_vars.contains(vname) {
                return None;
            }
            let vsig = iface.vars.get(vname)?;
            if !validate_storage_assoc_var(
                "DATA",
                vname,
                &vsig.ty,
                vsig.is_allocatable,
                vsig.is_pointer,
                true,
                span,
                errs,
            ) {
                return None;
            }
            Some((vsig.global_id?, vsig.ty.clone(), vsig.is_pointer))
        },
        |(globs, comms, errs), gid, byte_off, elem_base, width_override, edv| {
            let g_ptr = globs[gid.0 as usize].is_pointer;
            if g_ptr {
                if !edv.is_null_call || byte_off != 0 || width_override.is_some() {
                    errs.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "DATA initializer for POINTER `{}` must be NULL()",
                            globs[gid.0 as usize].name
                        ),
                    ));
                    return;
                }
                let gty = globs[gid.0 as usize].ty.clone();
                write_const_to_global_in(
                    globs,
                    comms,
                    types,
                    gid,
                    0,
                    &edv.val,
                    StaticWriteMode::Whole(&gty),
                );
                return;
            }
            if !validate_data_scalar_val(
                edv,
                elem_base,
                types,
                &globs[gid.0 as usize].name,
                span,
                errs,
                &mut reported_val_err,
            ) {
                return;
            }
            write_const_to_global_in(
                globs,
                comms,
                types,
                gid,
                byte_off,
                &edv.val,
                StaticWriteMode::Scalar {
                    base: elem_base,
                    width: width_override,
                },
            );
        },
    );
    for bsp in bad_spans {
        state.2.push(FortranError::new(
            Phase::Sema,
            bsp,
            String::from("invalid DATA target designator or subscript"),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn materialize_implicit_module_var(
    ctx: &mut SemaCtx,
    iface: &mut ModuleInterface,
    var_types: &mut BTreeMap<String, FType>,
    derived_map: &mut BTreeMap<String, DerivedId>,
    local_vars: &mut BTreeSet<String>,
    local_consts: &BTreeSet<String>,
    local_procs: &BTreeSet<String>,
    f77_param_names: &BTreeSet<String>,
    contains: &[Subprogram],
    module_attr_vars: &BTreeSet<String>,
    module_const_non_intr: &BTreeSet<String>,
    module_intr_names: &BTreeSet<String>,
    module_non_var_names: &BTreeSet<String>,
    var_mod: &str,
    ext_only: bool,
    is_submodule: bool,
    vname: &str,
    dims: Option<&[DimSpec]>,
    eff_alloc: bool,
    eff_ptr: bool,
    is_common: bool,
    span: Span,
) {
    if local_vars.contains(vname)
        || local_consts.contains(vname)
        || local_procs.contains(vname)
        || f77_param_names.contains(vname)
        || contains.iter().any(|s| s.name == vname)
    {
        return;
    }
    let bt = match body::implicit_type_of(&iface.implicit_rules, vname) {
        Some(b) => b,
        None => {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("undeclared variable `{vname}` (IMPLICIT NONE)"),
            ));
            shadow_iface_entity(iface, derived_map, var_types, vname);
            return;
        }
    };
    let array = dims.and_then(|ds| {
        if ds.is_empty() {
            None
        } else {
            let env = ctx
                .const_env(&iface.constants, var_types, derived_map)
                .with_implicit(&iface.implicit_rules)
                .with_proc_scope(iface_proc_scope(
                    iface,
                    Some(module_attr_vars),
                    Some(module_const_non_intr),
                    Some(module_intr_names),
                    Some(module_non_var_names),
                ));
            ctx.resolve_dims(ds, eff_alloc || eff_ptr, &env)
        }
    });
    let ftype = FType { base: bt, array };
    shadow_iface_entity(iface, derived_map, var_types, vname);
    var_types.insert(String::from(vname), ftype.clone());
    let link = module_link_name(var_mod, vname, &None);
    let gid = GlobalId(ctx.globals.len() as u32);
    let init_bytes = (!is_common && !eff_alloc && !eff_ptr)
        .then(|| default_init_bytes_for_type(&ftype, &ctx.types))
        .flatten();
    ctx.globals.push(HirGlobal {
        id: gid,
        name: String::from(vname),
        link_name: link.clone(),
        is_exported: !is_common && !ext_only && !is_submodule,
        is_external_only: ext_only,
        ty: ftype.clone(),
        is_allocatable: eff_alloc,
        is_pointer: eff_ptr,
        init_bytes,
        common_alias: None,
    });
    iface.vars.insert(
        String::from(vname),
        ModuleVarSig {
            name: String::from(vname),
            link_name: link,
            ty: ftype,
            is_allocatable: eff_alloc,
            is_pointer: eff_ptr,
            global_id: Some(gid),
            common_alias: None,
        },
    );
    local_vars.insert(String::from(vname));
}
