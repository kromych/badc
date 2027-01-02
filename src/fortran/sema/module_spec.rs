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

/// [`ModuleSpec::iface_scope`] plus the POINTER/ALLOCATABLE names seen so far; a macro so
/// that it borrows the fields of the `ModuleSpec` individually.
macro_rules! mod_pscope {
    ($s:expr) => {
        ConstProcScope {
            external_names: Some(&$s.iface.external_names),
            intrinsic_names: Some(&$s.iface.intrinsic_names),
            procs: Some(&$s.iface.procs),
            vars: Some(&$s.iface.vars),
            non_intr_names: Some(&$s.module_attr_vars),
            extra_non_intr: Some(&$s.module_const_non_intr),
            extra_intr: Some(&$s.module_intr_names),
            generics: Some(&$s.iface.generics),
            stmt_funcs: None,
            non_var_names: Some(&$s.module_non_var_names),
            ptr_vars: Some(&$s.mod_ptr_alloc_seen),
        }
    };
}

/// Specification-part state shared by the steps of [`analyze_module_spec`].
struct ModuleSpec<'m> {
    m: &'m ModuleUnit,
    ext_only: bool,
    scope_key: String,
    link_mod: &'m str,
    is_submodule: bool,
    sub_link_mod: String,
    /// Link-name owner of module variables and procedure pointers.
    var_mod: String,
    iface: ModuleInterface,
    derived_map: BTreeMap<String, DerivedId>,
    var_types: BTreeMap<String, FType>,
    local_vars: BTreeSet<String>,
    local_consts: BTreeSet<String>,
    local_procs: BTreeSet<String>,
    use_imported_names: BTreeSet<String>,
    default_private: bool,
    explicit_public: BTreeSet<String>,
    explicit_private: BTreeSet<String>,
    f77_param_names: BTreeSet<String>,
    module_ext_names: BTreeSet<String>,
    module_intr_names: BTreeSet<String>,
    module_const_non_intr: BTreeSet<String>,
    module_non_var_names: BTreeSet<String>,
    local_type_names: BTreeSet<String>,
    extra_dims: BTreeMap<String, Vec<DimSpec>>,
    alloc_set: BTreeSet<String>,
    ptr_set: BTreeSet<String>,
    target_set: BTreeSet<String>,
    saved_var_names: BTreeSet<String>,
    typed_decl_names: BTreeSet<String>,
    pending_f77_params: BTreeMap<String, (ConstVal, Span)>,
    local_decl_types: BTreeMap<String, FType>,
    local_decl_inits: BTreeMap<String, Option<ConstVal>>,
    evaluated_params: BTreeSet<String>,
    attr_shadowed: BTreeSet<String>,
    module_attr_vars: BTreeSet<String>,
    mod_ptr_alloc_seen: BTreeSet<String>,
    mod_local_ptr_alloc: BTreeSet<String>,
    local_type_defs: Vec<(String, DerivedId, Span)>,
    local_var_meta: BTreeMap<String, (Vec<DimSpec>, Span)>,
    local_proc_decls: BTreeSet<String>,
    seen_contains: BTreeSet<String>,
    seen_iface_bodies: BTreeSet<String>,
}

/// Attributes of one module type declaration statement, shared by its entities.
struct ModuleTypeDeclAttrs<'d> {
    ty: &'d TypeSpec,
    is_param: bool,
    is_alloc: bool,
    is_ptr: bool,
    is_save: bool,
    is_target: bool,
    is_ext_attr: bool,
    is_intr_attr: bool,
    attr_dims: Option<&'d [DimSpec]>,
    bind_c: Option<Option<String>>,
    is_pub: bool,
    is_priv: bool,
    base_ty: BaseType,
}

/// Analyze a `MODULE`'s specification part and populate its [`ModuleInterface`].
pub(super) fn analyze_module_spec<'a>(
    ctx: &mut SemaCtx,
    u_idx: usize,
    ext_only: bool,
    m: &'a ModuleUnit,
    jobs: &mut Vec<(usize, bool, String, &'a Subprogram, ProcId)>,
) {
    let mut st = ModuleSpec::new(ctx, ext_only, m);

    // Import symbols from `USE` statements into module scope (also re-exported unless PRIVATE).
    // F2008 SUBMODULE inherits all entities (including private ones) from its ancestor module.
    st.inherit_parent_module(ctx);
    for u in &m.uses {
        import_use_into_module(
            ctx,
            u,
            &mut st.iface,
            &mut st.derived_map,
            &mut st.var_types,
            &mut st.use_imported_names,
        );
    }

    // Track explicit PUBLIC / PRIVATE visibility rules and F77 PARAMETER names.
    st.prescan_decls();

    // First register all derived TYPE names so self/mutual pointer references work.
    st.register_type_names(ctx);
    st.seed_ptr_alloc_names();

    // Process TypeDecl and F77 PARAMETER and derived type components in order so constants
    // defined earlier are visible to later KIND/dimension/default-init expressions.
    st.declare_spec_entities(ctx);
    let type_spans: Vec<(DerivedId, Span)> = st
        .local_type_defs
        .iter()
        .map(|(_, id, sp)| (*id, *sp))
        .collect();
    // Refresh implicit return types on untyped local EXTERNAL names after all IMPLICIT statements.
    for n in &st.module_ext_names {
        if !st.iface.procs.contains_key(n)
            && let Some(info) = st.iface.external_names.get_mut(n)
        {
            info.implicit_ret = body::implicit_type_of(&st.iface.implicit_rules, n);
            info.fixed_implicit = true;
        }
    }
    check_derived_group_layout(ctx, &type_spans);

    // Materialize attribute-only module variables (`DIMENSION`, `ALLOCATABLE`, `POINTER`,
    // `TARGET`, `SAVE`) declared without a `TypeDecl`.
    st.materialize_attr_only_vars(ctx);
    st.validate_module_vars(ctx);
    st.layout_common_blocks(ctx);

    // Collect and resolve module-level EQUIVALENCE groups after all module variables are declared.
    st.resolve_equivalences(ctx);
    st.mark_shared(ctx, &shared_names(&m.decls));

    // Materialize implicitly-typed module variables referenced by module-level DATA statements.
    st.materialize_data_vars(ctx);

    // Apply module-level DATA statements after EQUIVALENCE so aliased members write into shared storage.
    if !ext_only {
        st.apply_module_data(ctx);
    }

    // Store partial module interface so `CONTAINS` subprogram headers can look up module
    // constants and derived types while computing their signatures.
    ctx.modules.insert(st.scope_key.clone(), st.iface.clone());

    // Register all `CONTAINS` module procedures.
    st.register_module_procs(ctx, u_idx, jobs);

    // Refresh module snapshot so `MODULE SUBROUTINE/FUNCTION` interface bodies see `CONTAINS`
    // procedures (and in submodules, shadowed parent entities).
    ctx.modules.insert(st.scope_key.clone(), st.iface.clone());

    // Process `INTERFACE` blocks in two passes so forward-referenced `MODULE SUBROUTINE/FUNCTION`
    // interface bodies are visible to `MODULE PROCEDURE` lists in earlier generic interfaces.
    let iface_bodies_per_decl = st.register_interface_bodies(ctx);
    // Shadow parent-module ABSTRACT INTERFACEs in a SUBMODULE before resolving `PROCEDURE(name)`
    // when a submodule non-abstract generic INTERFACE declares the same name.
    st.shadow_parent_abstract_interfaces();
    // Bind explicit interface signatures onto module `PROCEDURE(...)` declarations (pointer and non-pointer)
    // before resolving generic/operator/assignment `INTERFACE` member lists so `PROCEDURE :: p` resolves.
    st.bind_procedure_decls(ctx);
    st.resolve_generic_interfaces(ctx, iface_bodies_per_decl);

    // Record private names (while keeping all names in `iface` so internal module procs see them,
    // external `USE` filters against `private_names`).
    st.record_private_names();

    // Ensure every derived type referenced by this module interface (e.g. via `USE m, ONLY: f`
    // where `f` uses a type not listed in `ONLY`) is stored as a private dependency type so
    // `.mod` serialization always remains self-contained.
    attach_referenced_derived_deps(&mut st.iface, &ctx.types);

    ctx.modules.insert(st.scope_key, st.iface);
    if !ext_only && m.parent_module.is_none() {
        ctx.emitted_modules.push(m.name.clone());
    }
}

impl<'m> ModuleSpec<'m> {
    fn new(ctx: &SemaCtx, ext_only: bool, m: &'m ModuleUnit) -> Self {
        let scope_key = module_scope_key(m);
        let link_mod = m.parent_module.as_deref().unwrap_or(&m.name);
        let is_submodule = m.parent_module.is_some();
        let sub_link_mod = if let Some(ref p) = m.parent_module {
            format!("{p}__{}", m.name)
        } else {
            m.name.clone()
        };
        let iface = ModuleInterface {
            name: m.name.clone(),
            implicit_rules: if ctx.opts.implicit_none {
                BTreeMap::new()
            } else {
                body::default_implicit_table(ctx.opts.kinds.int, ctx.opts.kinds.real)
            },
            ..ModuleInterface::default()
        };
        let var_mod = if is_submodule {
            sub_link_mod.clone()
        } else {
            String::from(link_mod)
        };
        // Collect attribute declarations (`DIMENSION`, `ALLOCATABLE`, `POINTER`, `TARGET`, `SAVE`) in module.
        let attr_decls = collect_attr_decls(&m.decls);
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
        Self {
            m,
            ext_only,
            scope_key,
            link_mod,
            is_submodule,
            sub_link_mod,
            var_mod,
            iface,
            derived_map: BTreeMap::new(),
            var_types: BTreeMap::new(),
            local_vars: BTreeSet::new(),
            local_consts: BTreeSet::new(),
            local_procs: BTreeSet::new(),
            use_imported_names: BTreeSet::new(),
            default_private: false,
            explicit_public: BTreeSet::new(),
            explicit_private: BTreeSet::new(),
            f77_param_names: BTreeSet::new(),
            module_ext_names: BTreeSet::new(),
            module_intr_names: BTreeSet::new(),
            module_const_non_intr: BTreeSet::new(),
            module_non_var_names: BTreeSet::new(),
            local_type_names: BTreeSet::new(),
            extra_dims: attr_decls.dims,
            alloc_set: attr_decls.alloc,
            ptr_set: attr_decls.ptr,
            target_set: attr_decls.target,
            saved_var_names,
            typed_decl_names: collect_typed_decl_names(&m.decls),
            pending_f77_params: BTreeMap::new(),
            local_decl_types: BTreeMap::new(),
            local_decl_inits: BTreeMap::new(),
            evaluated_params: BTreeSet::new(),
            attr_shadowed: BTreeSet::new(),
            module_attr_vars: BTreeSet::new(),
            mod_ptr_alloc_seen: BTreeSet::new(),
            mod_local_ptr_alloc: BTreeSet::new(),
            local_type_defs: Vec::new(),
            local_var_meta: BTreeMap::new(),
            local_proc_decls: BTreeSet::new(),
            seen_contains: BTreeSet::new(),
            seen_iface_bodies: BTreeSet::new(),
        }
    }

    /// Constant-expression scope over the module interface and the local name sets.
    fn iface_scope(&self) -> ConstProcScope<'_> {
        iface_proc_scope(
            &self.iface,
            Some(&self.module_attr_vars),
            Some(&self.module_const_non_intr),
            Some(&self.module_intr_names),
            Some(&self.module_non_var_names),
        )
    }

    fn inherit_parent_module(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
        if let Some(ref parent_name) = m.parent_module {
            if let Some(parent_iface) = ctx.modules.get(parent_name).cloned() {
                self.iface.implicit_rules = parent_iface.implicit_rules;
                for (k, v) in parent_iface.constants {
                    self.iface.constants.insert(k, v);
                }
                for (k, dt) in parent_iface.derived_types {
                    self.derived_map.insert(k.clone(), dt.id);
                    self.iface.derived_types.insert(k, dt);
                }
                for (k, v) in parent_iface.vars {
                    self.var_types.insert(k.clone(), v.ty.clone());
                    self.iface.vars.insert(k, v);
                }
                for (k, p) in parent_iface.procs {
                    self.iface.procs.insert(k, p);
                }
                for (k, g) in parent_iface.generics {
                    self.iface.generics.entry(k).or_default().extend(g);
                }
                for (k, o) in parent_iface.operators {
                    self.iface.operators.entry(k).or_default().extend(o);
                }
                self.iface.assignments.extend(parent_iface.assignments);
                self.iface
                    .external_names
                    .extend(parent_iface.external_names);
                self.iface
                    .intrinsic_names
                    .extend(parent_iface.intrinsic_names);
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
    }

    fn prescan_decls(&mut self) {
        let m = self.m;
        for sub in &m.contains {
            self.module_const_non_intr.insert(sub.name.clone());
        }
        for d in &m.decls {
            match d {
                DeclStmt::ImplicitNone { .. } => {
                    self.iface.implicit_rules.clear();
                }
                DeclStmt::Parameter { items, .. } => {
                    for (n, _) in items {
                        self.f77_param_names.insert(n.clone());
                    }
                }
                DeclStmt::External { names, .. } => {
                    for n in names {
                        self.module_ext_names.insert(n.clone());
                        self.module_const_non_intr.insert(n.clone());
                    }
                }
                DeclStmt::Intrinsic { names, .. } => {
                    for n in names {
                        self.module_intr_names.insert(n.clone());
                    }
                }
                DeclStmt::Procedure { entities, .. } => {
                    for ent in entities {
                        self.module_const_non_intr.insert(ent.name.clone());
                    }
                }
                DeclStmt::Interface(ib) => {
                    if !ib.is_abstract
                        && let Some(GenericSpec::Name(gname)) = &ib.spec
                    {
                        self.module_non_var_names.insert(gname.clone());
                    }
                    for b in &ib.bodies {
                        self.module_const_non_intr.insert(b.name.clone());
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
                                self.module_ext_names.insert(ent.name.clone());
                                self.module_const_non_intr.insert(ent.name.clone());
                            }
                            if has_intr {
                                self.module_intr_names.insert(ent.name.clone());
                            }
                        }
                    }
                }
                DeclStmt::Access {
                    is_public, items, ..
                } => {
                    if items.is_empty() {
                        self.default_private = !*is_public;
                    } else {
                        for item in items {
                            let key = match item {
                                GenericSpec::Name(n) => n.clone(),
                                GenericSpec::Operator(op) => op_access_key(op),
                                GenericSpec::Assignment => String::from(ASSIGN_ACCESS_KEY),
                            };
                            if *is_public {
                                self.explicit_public.insert(key);
                            } else {
                                self.explicit_private.insert(key);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn register_type_names(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
        for d in &m.decls {
            if let DeclStmt::TypeDef(td) = d {
                self.local_type_names.insert(td.name.clone());
                match td.is_public {
                    Some(true) => {
                        self.explicit_public.insert(td.name.clone());
                    }
                    Some(false) => {
                        self.explicit_private.insert(td.name.clone());
                    }
                    None => {}
                }
                let id = if !self.is_submodule {
                    ctx.types
                        .derived
                        .iter()
                        .find(|ex| {
                            ex.module.as_deref() == Some(self.scope_key.as_str())
                                && ex.name == td.name
                        })
                        .map(|ex| ex.id)
                } else {
                    None
                }
                .unwrap_or_else(|| {
                    ctx.types.alloc_derived(
                        td.name.clone(),
                        Some(self.scope_key.clone()),
                        td.is_sequence,
                        td.bind_c,
                    )
                });
                shadow_iface_entity_with(
                    &mut self.iface,
                    &mut self.derived_map,
                    &mut self.var_types,
                    &td.name,
                    decls_have_generic_name(&m.decls, &td.name),
                );
                self.derived_map.insert(td.name.clone(), id);
            }
        }
    }

    fn seed_ptr_alloc_names(&mut self) {
        self.mod_ptr_alloc_seen = self
            .iface
            .vars
            .iter()
            .filter(|(_, mv)| mv.is_pointer || mv.is_allocatable)
            .map(|(k, _)| k.clone())
            .collect();
        for gname in &self.module_non_var_names {
            self.iface.constants.remove(gname);
            self.iface.vars.remove(gname);
            self.var_types.remove(gname);
            self.mod_ptr_alloc_seen.remove(gname);
        }
    }

    fn shadow_mod_attr(
        &mut self,
        ctx: &mut SemaCtx,
        n: &str,
        ds: &[DimSpec],
        is_common: bool,
        sp: Span,
    ) {
        if self.local_type_names.contains(n) {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sp,
                format!(
                    "derived type `{n}` cannot have variable attributes or storage association"
                ),
            ));
        } else {
            let ap = !is_common && (self.alloc_set.contains(n) || self.ptr_set.contains(n));
            if !self.local_vars.contains(n) && !self.local_consts.contains(n) {
                if self.attr_shadowed.insert(String::from(n)) {
                    shadow_iface_entity_with(
                        &mut self.iface,
                        &mut self.derived_map,
                        &mut self.var_types,
                        n,
                        false,
                    );
                    if !self.mod_local_ptr_alloc.contains(n) {
                        self.mod_ptr_alloc_seen.remove(n);
                    }
                    if !self.f77_param_names.contains(n) {
                        self.module_attr_vars.insert(String::from(n));
                    }
                } else if !self.f77_param_names.contains(n) {
                    self.iface.constants.remove(n);
                }
                if !ds.is_empty()
                    && let Some(bt) = body::implicit_type_of(&self.iface.implicit_rules, n)
                {
                    let env = ctx
                        .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                        .with_implicit(&self.iface.implicit_rules)
                        .with_proc_scope(mod_pscope!(self));
                    if let Some(array) = ctx.resolve_dims(ds, ap, &env) {
                        self.var_types.insert(
                            String::from(n),
                            FType {
                                base: bt,
                                array: Some(array),
                            },
                        );
                    }
                }
            } else if self.local_decl_types.contains_key(n)
                && !self.evaluated_params.contains(n)
                && !self.local_procs.contains(n)
                && !ds.is_empty()
                && let Some(cur_ty) = self.local_decl_types.get(n).cloned()
            {
                let env = ctx
                    .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                    .with_implicit(&self.iface.implicit_rules)
                    .with_proc_scope(mod_pscope!(self));
                if let Some(new_ty) = ctx.try_refine_attr_type(&cur_ty, ds, ap, &env) {
                    self.var_types.insert(String::from(n), new_ty.clone());
                    self.local_decl_types
                        .insert(String::from(n), new_ty.clone());
                    if self.local_vars.contains(n)
                        && let Some(vsig) = self.iface.vars.get_mut(n)
                    {
                        vsig.ty = new_ty.clone();
                        if let Some(gid) = vsig.global_id {
                            let eff_ap = vsig.is_allocatable || vsig.is_pointer;
                            ctx.globals[gid.0 as usize].ty = new_ty.clone();
                            let explicit_init =
                                self.local_decl_inits.get(n).and_then(|o| o.as_ref());
                            ctx.globals[gid.0 as usize].init_bytes =
                                init_bytes_or_default(explicit_init, &new_ty, eff_ap, &ctx.types);
                        }
                    }
                }
            }
        }
    }

    fn declare_spec_entities(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
        for d in &m.decls {
            match d {
                DeclStmt::TypeDef(td) => self.declare_type_def(ctx, td),
                DeclStmt::Parameter { items, span } => self.declare_f77_params(ctx, items, *span),
                DeclStmt::Dimension { items, span }
                | DeclStmt::Allocatable { items, span }
                | DeclStmt::Pointer { items, span }
                | DeclStmt::Target { items, span } => {
                    let is_ap =
                        matches!(d, DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. });
                    for (n, ds) in items {
                        body::check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                        self.shadow_mod_attr(ctx, n, ds, false, *span);
                        if is_ap && !self.local_type_names.contains(n) {
                            self.mod_local_ptr_alloc.insert(n.clone());
                            self.mod_ptr_alloc_seen.insert(n.clone());
                        }
                    }
                }
                DeclStmt::Save { items, span } => {
                    for it in items {
                        if let SaveItem::Var(n) = it {
                            self.shadow_mod_attr(ctx, n, &[], false, *span);
                        }
                    }
                }
                DeclStmt::Common { blocks, span } => {
                    for blk in blocks {
                        for (n, ds) in &blk.items {
                            if !ds.is_empty() {
                                body::check_self_spec_refs(
                                    n,
                                    None,
                                    None,
                                    ds,
                                    *span,
                                    &mut ctx.errors,
                                );
                            }
                            self.shadow_mod_attr(ctx, n, ds, true, *span);
                        }
                    }
                }
                DeclStmt::Equivalence { groups, span } => {
                    for grp in groups {
                        for item in grp {
                            if let Some(n) = body::root_var_name_pub(item) {
                                self.shadow_mod_attr(ctx, &n, &[], false, *span);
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
                        self.shadow_mod_attr(ctx, &n, &[], false, *span);
                    }
                }
                DeclStmt::Implicit { rules, span } => {
                    apply_implicit_rules(
                        ctx,
                        rules,
                        *span,
                        true,
                        &self.iface.constants,
                        &self.var_types,
                        &self.derived_map,
                        mod_pscope!(self),
                        &mut self.iface.implicit_rules,
                    );
                }
                DeclStmt::TypeDecl {
                    ty,
                    attrs,
                    entities,
                    span,
                } => self.declare_typed_entities(ctx, ty, attrs, entities, *span),
                DeclStmt::Procedure {
                    attrs,
                    entities,
                    span,
                    ..
                } => self.declare_procedure_entities(ctx, attrs, entities, *span),
                DeclStmt::External { names, span } => {
                    self.declare_external_names(ctx, names, *span)
                }
                DeclStmt::Intrinsic { names, span } => {
                    self.declare_intrinsic_names(ctx, names, *span)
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
    }

    fn declare_type_def(&mut self, ctx: &mut SemaCtx, td: &DerivedTypeDef) {
        if self.local_vars.contains(&td.name)
            || self.local_consts.contains(&td.name)
            || self.local_procs.contains(&td.name)
            || self.module_ext_names.contains(&td.name)
            || self.module_intr_names.contains(&td.name)
            || self.attr_shadowed.contains(&td.name)
        {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                td.span,
                format!("duplicate declaration for derived type `{}`", td.name),
            ));
            return;
        }
        let Some(&did) = self
            .derived_map
            .get(&td.name)
            .filter(|_| !self.local_type_defs.iter().any(|(n, _, _)| n == &td.name))
        else {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                td.span,
                format!("duplicate declaration for derived type `{}`", td.name),
            ));
            return;
        };
        populate_derived_type(
            ctx,
            did,
            td,
            &self.iface.constants,
            &self.var_types,
            &self.derived_map,
            Some(&self.iface.implicit_rules),
            mod_pscope!(self),
            true,
        );
        self.local_type_defs.push((td.name.clone(), did, td.span));
        let ids: Vec<DerivedId> = self.local_type_defs.iter().map(|(_, id, _)| *id).collect();
        ctx.types.relayout_derived_group(&ids);
        for (tname, tid, _) in &self.local_type_defs {
            let dt = ctx.types.get_derived(*tid).clone();
            self.iface.derived_types.insert(tname.clone(), dt);
        }
    }

    fn declare_f77_params(&mut self, ctx: &mut SemaCtx, items: &[(String, Expr)], span: Span) {
        for (name, expr) in items {
            if self.evaluated_params.contains(name)
                || self.local_vars.contains(name)
                || self.local_procs.contains(name)
                || self.module_ext_names.contains(name)
                || self.module_intr_names.contains(name)
                || self.local_type_defs.iter().any(|(tn, _, _)| tn == name)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("duplicate declaration for `{name}`"),
                ));
                continue;
            }
            if self.alloc_set.contains(name)
                || self.ptr_set.contains(name)
                || self.saved_var_names.contains(name)
                || self.target_set.contains(name)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "PARAMETER `{name}` cannot have ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                    ),
                ));
            }
            shadow_iface_entity(
                &mut self.iface,
                &mut self.derived_map,
                &mut self.var_types,
                name,
            );
            self.mod_ptr_alloc_seen.remove(name);
            self.module_attr_vars.insert(name.clone());
            if let Some(dt) = self.local_decl_types.get(name) {
                self.var_types.insert(name.clone(), dt.clone());
            }
            let pscope = mod_pscope!(self);
            let raw = {
                let env = ctx
                    .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                    .with_implicit(&self.iface.implicit_rules)
                    .with_proc_scope(pscope);
                eval_const_expr(expr, &env)
            };
            let mut eff_ty = self.local_decl_types.get(name).cloned();
            let imp_bt = body::implicit_type_of(&self.iface.implicit_rules, name);
            if eff_ty.is_none()
                && !self.typed_decl_names.contains(name)
                && let Some(ds) = self.extra_dims.get(name)
                && !ds.is_empty()
                && let Some(bt) = imp_bt
            {
                let env = ctx
                    .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                    .with_implicit(&self.iface.implicit_rules)
                    .with_proc_scope(pscope);
                let array = ctx.resolve_dims(ds, false, &env);
                eff_ty = Some(FType { base: bt, array });
            }
            if let Some(val) = record_f77_param(
                name,
                span,
                raw,
                eff_ty.as_mut(),
                self.typed_decl_names.contains(name),
                imp_bt,
                &mut self.pending_f77_params,
                &ctx.types,
                &mut ctx.errors,
            ) {
                self.iface.constants.insert(name.clone(), val);
                if let Some(ty) = eff_ty {
                    self.var_types.insert(name.clone(), ty);
                }
            } else {
                self.iface.constants.remove(name);
            }
            self.local_consts.insert(name.clone());
            self.evaluated_params.insert(name.clone());
        }
    }

    fn declare_typed_entities(
        &mut self,
        ctx: &mut SemaCtx,
        ty: &TypeSpec,
        attrs: &[AttrSpec],
        entities: &[EntityDecl],
        span: Span,
    ) {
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
                span,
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
                span,
                "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
            ));
        }
        let is_pub = attrs.iter().any(|a| matches!(a, AttrSpec::Public));
        let is_priv = attrs.iter().any(|a| matches!(a, AttrSpec::Private));

        let base_ty = {
            let env = ctx
                .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                .with_implicit(&self.iface.implicit_rules)
                .with_proc_scope(mod_pscope!(self));
            match ctx.resolve_type_spec(ty, &env, span) {
                Ok(bt) => bt,
                Err(e) => {
                    ctx.errors.push(e);
                    BaseType::INT4
                }
            }
        };
        let a = ModuleTypeDeclAttrs {
            ty,
            is_param,
            is_alloc,
            is_ptr,
            is_save,
            is_target,
            is_ext_attr,
            is_intr_attr,
            attr_dims,
            bind_c,
            is_pub,
            is_priv,
            base_ty,
        };
        for ent in entities {
            self.declare_typed_entity(ctx, &a, ent);
        }
    }

    fn declare_typed_entity(
        &mut self,
        ctx: &mut SemaCtx,
        a: &ModuleTypeDeclAttrs<'_>,
        ent: &EntityDecl,
    ) {
        if a.is_pub {
            self.explicit_public.insert(ent.name.clone());
        }
        if a.is_priv {
            self.explicit_private.insert(ent.name.clone());
        }
        let eff_alloc = a.is_alloc || self.alloc_set.contains(&ent.name);
        let eff_ptr = a.is_ptr || self.ptr_set.contains(&ent.name);
        let eff_ext = a.is_ext_attr || self.module_ext_names.contains(&ent.name);
        let eff_intr = a.is_intr_attr || self.module_intr_names.contains(&ent.name);
        let dims_slice = if !ent.dims.is_empty() {
            ent.dims.as_slice()
        } else if let Some(ad) = a.attr_dims {
            ad
        } else if let Some(ed) = self.extra_dims.get(&ent.name) {
            ed.as_slice()
        } else {
            &[]
        };

        if eff_ext || eff_intr {
            let array_alloc_ptr = eff_alloc || eff_ptr || !dims_slice.is_empty();
            self.declare_typed_proc_entity(ctx, a, ent, eff_ext, eff_intr, array_alloc_ptr);
            return;
        }

        let is_f77_param = !a.is_param && self.f77_param_names.contains(&ent.name);
        let is_dup = self.local_vars.contains(&ent.name)
            || self.local_decl_types.contains_key(&ent.name)
            || self.local_proc_decls.contains(&ent.name)
            || self
                .local_type_defs
                .iter()
                .any(|(tn, _, _)| tn == &ent.name)
            || if a.is_param {
                self.evaluated_params.contains(&ent.name)
            } else if is_f77_param {
                false
            } else {
                self.local_consts.contains(&ent.name)
            };
        if is_dup {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!("duplicate declaration for `{}`", ent.name),
            ));
            return;
        }
        shadow_iface_entity(
            &mut self.iface,
            &mut self.derived_map,
            &mut self.var_types,
            &ent.name,
        );
        self.mod_ptr_alloc_seen.remove(&ent.name);
        let own_dims = if !ent.dims.is_empty() {
            ent.dims.as_slice()
        } else {
            a.attr_dims.unwrap_or(&[])
        };
        body::check_self_spec_refs(
            &ent.name,
            Some(a.ty),
            ent.char_len.as_ref(),
            own_dims,
            ent.span,
            &mut ctx.errors,
        );

        let mut cl_errs = Vec::new();
        let mut ftype = {
            let env = ctx
                .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                .with_implicit(&self.iface.implicit_rules)
                .with_proc_scope(mod_pscope!(self));
            let mut ent_base = a.base_ty;
            if let Some(cl) = &ent.char_len {
                ent_base = resolve_entity_char_len(a.base_ty, cl, &env, ent.span, &mut cl_errs);
            }
            let array = ctx.resolve_dims(dims_slice, eff_alloc || eff_ptr, &env);
            FType {
                base: ent_base,
                array,
            }
        };
        self.var_types.insert(ent.name.clone(), ftype.clone());
        self.module_attr_vars.insert(ent.name.clone());
        if !a.is_param
            && !is_f77_param
            && (a.is_alloc || a.is_ptr || self.mod_local_ptr_alloc.contains(&ent.name))
        {
            self.mod_local_ptr_alloc.insert(ent.name.clone());
            self.mod_ptr_alloc_seen.insert(ent.name.clone());
        }
        let raw_init = {
            let env = ctx
                .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                .with_implicit(&self.iface.implicit_rules)
                .with_proc_scope(mod_pscope!(self));
            match &ent.init {
                Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                Some(EntityInit::Pointer(pe)) => {
                    is_null_ast_expr(pe, &env).then_some(ConstVal::Null)
                }
                Some(EntityInit::DataVals(dv)) => {
                    if a.is_param {
                        eval_data_vals_const(dv, &env)
                    } else {
                        coerce_data_vals_init(dv, &ftype, &env)
                    }
                }
                None => None,
            }
        };
        ctx.errors.extend(cl_errs);
        if a.is_param || self.f77_param_names.contains(&ent.name) {
            if a.is_save
                || self.saved_var_names.contains(&ent.name)
                || a.is_target
                || self.target_set.contains(&ent.name)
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
            if eff_ptr && (a.is_target || self.target_set.contains(&ent.name)) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!(
                        "`{}` cannot have both POINTER and TARGET attributes",
                        ent.name
                    ),
                ));
            }
            self.local_var_meta
                .insert(ent.name.clone(), (dims_slice.to_vec(), ent.span));
        }

        if a.is_param {
            if a.bind_c.is_some() {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!("PARAMETER `{}` cannot have BIND(C) attribute", ent.name),
                ));
                let _ = validate_bind_c_name(&a.bind_c, ent.span, &mut ctx.errors);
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
                return;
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
                self.iface.constants.insert(ent.name.clone(), coerced);
            }
            self.local_consts.insert(ent.name.clone());
            self.evaluated_params.insert(ent.name.clone());
            self.local_decl_types
                .insert(ent.name.clone(), ftype.clone());
            self.var_types.insert(ent.name.clone(), ftype);
        } else if is_f77_param {
            if a.bind_c.is_some() {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!("PARAMETER `{}` cannot have BIND(C) attribute", ent.name),
                ));
                let _ = validate_bind_c_name(&a.bind_c, ent.span, &mut ctx.errors);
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
                &mut self.pending_f77_params,
                &ctx.types,
                &mut ctx.errors,
            ) {
                self.iface.constants.insert(ent.name.clone(), coerced);
            } else {
                self.iface.constants.remove(&ent.name);
            }
            self.local_consts.insert(ent.name.clone());
            self.local_decl_types
                .insert(ent.name.clone(), ftype.clone());
            self.var_types.insert(ent.name.clone(), ftype);
        } else {
            let init_val = module_var_init(ctx, ent, &ftype, raw_init, eff_alloc, eff_ptr);
            self.local_vars.insert(ent.name.clone());
            self.local_decl_types
                .insert(ent.name.clone(), ftype.clone());
            self.local_decl_inits
                .insert(ent.name.clone(), init_val.clone());
            self.var_types.insert(ent.name.clone(), ftype.clone());
            let norm_bind_c = validate_bind_c_name(&a.bind_c, ent.span, &mut ctx.errors);
            let link = module_link_name(&self.var_mod, &ent.name, &norm_bind_c);
            let gid = GlobalId(ctx.globals.len() as u32);
            let init_bytes =
                init_bytes_or_default(init_val.as_ref(), &ftype, eff_alloc || eff_ptr, &ctx.types);
            ctx.globals.push(HirGlobal {
                id: gid,
                name: ent.name.clone(),
                link_name: link.clone(),
                is_exported: !self.ext_only && !self.is_submodule,
                is_external_only: self.ext_only,
                ty: ftype.clone(),
                is_allocatable: eff_alloc,
                is_pointer: eff_ptr,
                is_shared: false,
                init_bytes,
                common_alias: None,
            });
            self.iface.vars.insert(
                ent.name.clone(),
                ModuleVarSig {
                    name: ent.name.clone(),
                    link_name: link,
                    ty: ftype,
                    is_allocatable: eff_alloc,
                    is_pointer: eff_ptr,
                    is_shared: false,
                    global_id: Some(gid),
                    common_alias: None,
                },
            );
        }
    }

    /// Declares a typed entity that also carries EXTERNAL or INTRINSIC.
    fn declare_typed_proc_entity(
        &mut self,
        ctx: &mut SemaCtx,
        a: &ModuleTypeDeclAttrs<'_>,
        ent: &EntityDecl,
        eff_ext: bool,
        eff_intr: bool,
        array_alloc_ptr: bool,
    ) {
        let m = self.m;
        if self.local_vars.contains(&ent.name)
            || self.local_decl_types.contains_key(&ent.name)
            || self.local_proc_decls.contains(&ent.name)
            || self.evaluated_params.contains(&ent.name)
            || self
                .local_type_defs
                .iter()
                .any(|(tn, _, _)| tn == &ent.name)
        {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!("duplicate declaration for `{}`", ent.name),
            ));
            return;
        }
        shadow_iface_entity_with(
            &mut self.iface,
            &mut self.derived_map,
            &mut self.var_types,
            &ent.name,
            decls_have_generic_name(&m.decls, &ent.name),
        );
        self.mod_ptr_alloc_seen.remove(&ent.name);
        let mut cl_errs = Vec::new();
        let ent_base = {
            let env = ctx
                .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                .with_implicit(&self.iface.implicit_rules)
                .with_proc_scope(mod_pscope!(self));
            if let Some(cl) = &ent.char_len {
                resolve_entity_char_len(a.base_ty, cl, &env, ent.span, &mut cl_errs)
            } else {
                a.base_ty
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
        if array_alloc_ptr
            || a.is_param
            || self.f77_param_names.contains(&ent.name)
            || a.is_save
            || self.saved_var_names.contains(&ent.name)
            || a.is_target
            || self.target_set.contains(&ent.name)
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
        let norm_bind_c = validate_bind_c_name(&a.bind_c, ent.span, &mut ctx.errors);
        self.local_procs.insert(ent.name.clone());
        self.local_decl_types
            .insert(ent.name.clone(), FType::scalar(ent_base));
        if eff_ext {
            let link = external_link_name(&ent.name, &norm_bind_c);
            self.iface.external_names.insert(
                ent.name.clone(),
                ExternalNameInfo::fixed(ent.name.clone(), None),
            );
            self.iface.procs.insert(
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
            self.iface
                .intrinsic_names
                .insert(ent.name.clone(), ent.name.clone());
        }
    }

    fn declare_procedure_entities(
        &mut self,
        ctx: &mut SemaCtx,
        attrs: &[AttrSpec],
        entities: &[EntityDecl],
        span: Span,
    ) {
        let m = self.m;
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
                span,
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
                span,
                "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
            ));
        }
        for ent in entities {
            if is_pub {
                self.explicit_public.insert(ent.name.clone());
            }
            if is_priv {
                self.explicit_private.insert(ent.name.clone());
            }
            let eff_ptr = is_ptr || self.ptr_set.contains(&ent.name);
            let eff_alloc = is_alloc || self.alloc_set.contains(&ent.name);
            let has_dims =
                has_attr_dims || !ent.dims.is_empty() || self.extra_dims.contains_key(&ent.name);
            if eff_alloc || has_dims {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!("PROCEDURE `{}` cannot be an array or ALLOCATABLE", ent.name),
                ));
            }
            let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
            if eff_ptr {
                if is_target || self.target_set.contains(&ent.name) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        ent.span,
                        format!(
                            "`{}` cannot have both POINTER and TARGET attributes",
                            ent.name
                        ),
                    ));
                }
                if self.module_ext_names.contains(&ent.name)
                    || self.module_intr_names.contains(&ent.name)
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
                if self.local_vars.contains(&ent.name)
                    || self.local_decl_types.contains_key(&ent.name)
                    || self.local_proc_decls.contains(&ent.name)
                    || self.local_consts.contains(&ent.name)
                    || self
                        .local_type_defs
                        .iter()
                        .any(|(tn, _, _)| tn == &ent.name)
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
                        .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                        .with_implicit(&self.iface.implicit_rules)
                        .with_proc_scope(mod_pscope!(self));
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
                    &mut self.iface,
                    &mut self.derived_map,
                    &mut self.var_types,
                    &ent.name,
                );
                self.local_vars.insert(ent.name.clone());
                if is_ptr || self.mod_local_ptr_alloc.contains(&ent.name) {
                    self.mod_local_ptr_alloc.insert(ent.name.clone());
                    self.mod_ptr_alloc_seen.insert(ent.name.clone());
                } else {
                    self.mod_ptr_alloc_seen.remove(&ent.name);
                }
                let ftype = FType::scalar(BaseType::Procedure);
                self.var_types.insert(ent.name.clone(), ftype.clone());
                let link = module_link_name(&self.var_mod, &ent.name, &norm_bind_c);
                let gid = GlobalId(ctx.globals.len() as u32);
                ctx.globals.push(HirGlobal {
                    id: gid,
                    name: ent.name.clone(),
                    link_name: link.clone(),
                    is_exported: !self.ext_only && !self.is_submodule,
                    is_external_only: self.ext_only,
                    ty: ftype.clone(),
                    is_allocatable: false,
                    is_pointer: true,
                    is_shared: false,
                    init_bytes: Some(alloc::vec![0u8; 8]),
                    common_alias: None,
                });
                self.iface.vars.insert(
                    ent.name.clone(),
                    ModuleVarSig {
                        name: ent.name.clone(),
                        link_name: link,
                        ty: ftype,
                        is_allocatable: false,
                        is_pointer: true,
                        is_shared: false,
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
                    || self.saved_var_names.contains(&ent.name)
                    || is_target
                    || self.target_set.contains(&ent.name)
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
                if self.module_ext_names.contains(&ent.name)
                    || self.module_intr_names.contains(&ent.name)
                    || self.local_vars.contains(&ent.name)
                    || self.local_decl_types.contains_key(&ent.name)
                    || self.local_consts.contains(&ent.name)
                    || self.f77_param_names.contains(&ent.name)
                    || self
                        .local_type_defs
                        .iter()
                        .any(|(tn, _, _)| tn == &ent.name)
                    || !self.local_proc_decls.insert(ent.name.clone())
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
                    &mut self.iface,
                    &mut self.derived_map,
                    &mut self.var_types,
                    &ent.name,
                    decls_have_generic_name(&m.decls, &ent.name),
                );
                self.mod_ptr_alloc_seen.remove(&ent.name);
                self.local_procs.insert(ent.name.clone());
            }
        }
    }

    fn declare_external_names(&mut self, ctx: &mut SemaCtx, names: &[String], span: Span) {
        let m = self.m;
        for n in names {
            if self.module_intr_names.contains(n) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{n}` cannot have both EXTERNAL and INTRINSIC attributes"),
                ));
            } else if self.alloc_set.contains(n)
                || self.extra_dims.contains_key(n)
                || self.ptr_set.contains(n)
                || self.saved_var_names.contains(n)
                || self.target_set.contains(n)
                || self.local_vars.contains(n)
                || self.f77_param_names.contains(n)
                || self.local_consts.contains(n)
                || self.local_proc_decls.contains(n)
                || self.local_type_defs.iter().any(|(tn, _, _)| tn == n)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "EXTERNAL procedure `{n}` conflicts with attribute, PROCEDURE, PARAMETER, or local entity"
                    ),
                ));
            } else if !self.local_procs.contains(n) {
                shadow_iface_entity_with(
                    &mut self.iface,
                    &mut self.derived_map,
                    &mut self.var_types,
                    n,
                    decls_have_generic_name(&m.decls, n),
                );
                self.mod_ptr_alloc_seen.remove(n);
                self.iface.external_names.insert(
                    n.clone(),
                    ExternalNameInfo::fixed(
                        n.clone(),
                        body::implicit_type_of(&self.iface.implicit_rules, n),
                    ),
                );
            } else if !self.iface.procs.contains_key(n) {
                self.iface.external_names.insert(
                    n.clone(),
                    ExternalNameInfo::fixed(
                        n.clone(),
                        body::implicit_type_of(&self.iface.implicit_rules, n),
                    ),
                );
            } else {
                self.iface
                    .external_names
                    .insert(n.clone(), ExternalNameInfo::fixed(n.clone(), None));
            }
            self.local_procs.insert(n.clone());
        }
    }

    fn declare_intrinsic_names(&mut self, ctx: &mut SemaCtx, names: &[String], span: Span) {
        let m = self.m;
        for n in names {
            if self.module_ext_names.contains(n) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{n}` cannot have both EXTERNAL and INTRINSIC attributes"),
                ));
            } else if self.alloc_set.contains(n)
                || self.extra_dims.contains_key(n)
                || self.ptr_set.contains(n)
                || self.saved_var_names.contains(n)
                || self.target_set.contains(n)
                || self.local_vars.contains(n)
                || self.f77_param_names.contains(n)
                || self.local_consts.contains(n)
                || self.local_type_defs.iter().any(|(tn, _, _)| tn == n)
                || self.local_proc_decls.contains(n)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "INTRINSIC procedure `{n}` conflicts with attribute, PROCEDURE, PARAMETER, or local entity"
                    ),
                ));
            } else if !self.local_procs.contains(n) {
                shadow_iface_entity_with(
                    &mut self.iface,
                    &mut self.derived_map,
                    &mut self.var_types,
                    n,
                    decls_have_generic_name(&m.decls, n),
                );
                self.mod_ptr_alloc_seen.remove(n);
                self.iface.intrinsic_names.insert(n.clone(), n.clone());
            } else {
                self.iface.intrinsic_names.insert(n.clone(), n.clone());
            }
            self.local_procs.insert(n.clone());
        }
    }

    fn materialize_attr_only_vars(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
        let mut attr_only_names: BTreeSet<String> = BTreeSet::new();
        for n in self
            .extra_dims
            .keys()
            .chain(self.alloc_set.iter())
            .chain(self.ptr_set.iter())
            .chain(self.target_set.iter())
            .chain(self.saved_var_names.iter())
        {
            if !self.local_type_names.contains(n) {
                attr_only_names.insert(n.clone());
            }
        }
        for vname in attr_only_names {
            materialize_implicit_module_var(
                ctx,
                &mut self.iface,
                &mut self.var_types,
                &mut self.derived_map,
                &mut self.local_vars,
                &self.local_consts,
                &self.local_procs,
                &self.f77_param_names,
                &m.contains,
                &self.module_attr_vars,
                &self.module_const_non_intr,
                &self.module_intr_names,
                &self.module_non_var_names,
                &self.var_mod,
                self.ext_only,
                self.is_submodule,
                &vname,
                self.extra_dims.get(&vname).map(Vec::as_slice),
                self.alloc_set.contains(&vname),
                self.ptr_set.contains(&vname),
                false,
                m.span,
            );
        }
    }

    fn validate_module_vars(&self, ctx: &mut SemaCtx) {
        let m = self.m;
        for vname in &self.local_vars {
            if let Some(vsig) = self.iface.vars.get(vname) {
                if vsig.ty.base != BaseType::Procedure
                    && !self.local_var_meta.contains_key(vname)
                    && vsig.is_pointer
                    && self.target_set.contains(vname)
                {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        m.span,
                        format!("`{vname}` cannot have both POINTER and TARGET attributes"),
                    ));
                }
                let (raw_ds, vspan) = self
                    .local_var_meta
                    .get(vname)
                    .map(|(ds, sp)| (ds.as_slice(), *sp))
                    .unwrap_or_else(|| {
                        (
                            self.extra_dims.get(vname).map(Vec::as_slice).unwrap_or(&[]),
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
    }

    fn layout_common_blocks(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
        let mut common_offsets: BTreeMap<CommonId, u64> = BTreeMap::new();
        let mut common_seen: BTreeSet<String> = BTreeSet::new();
        for decl in &m.decls {
            if let DeclStmt::Common { blocks, span } = decl {
                for blk in blocks {
                    let cid = ctx.get_or_create_common(blk.name.as_deref());
                    let mut off = *common_offsets.get(&cid).unwrap_or(&0);
                    for (vname, extra_dims_item) in &blk.items {
                        if self.iface.constants.contains_key(vname)
                            || self.local_consts.contains(vname)
                            || self.f77_param_names.contains(vname)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("PARAMETER `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if self.local_procs.contains(vname)
                            || self.module_ext_names.contains(vname)
                            || self.module_intr_names.contains(vname)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("procedure `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if self.local_type_names.contains(vname) {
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
                            self.extra_dims.get(vname).map(Vec::as_slice)
                        };
                        materialize_implicit_module_var(
                            ctx,
                            &mut self.iface,
                            &mut self.var_types,
                            &mut self.derived_map,
                            &mut self.local_vars,
                            &self.local_consts,
                            &self.local_procs,
                            &self.f77_param_names,
                            &m.contains,
                            &self.module_attr_vars,
                            &self.module_const_non_intr,
                            &self.module_intr_names,
                            &self.module_non_var_names,
                            &self.var_mod,
                            self.ext_only,
                            self.is_submodule,
                            vname,
                            ds,
                            false,
                            false,
                            true,
                            *span,
                        );
                        if self.local_vars.contains(vname)
                            && let Some((gid, needs_dims)) =
                                self.iface.vars.get(vname).and_then(|vsig| {
                                    vsig.global_id.map(|g| (g, vsig.ty.array.is_none()))
                                })
                        {
                            let resolved_extra = if needs_dims && !extra_dims_item.is_empty() {
                                let pscope = self.iface_scope();
                                let env = ctx
                                    .const_env(
                                        &self.iface.constants,
                                        &self.var_types,
                                        &self.derived_map,
                                    )
                                    .with_implicit(&self.iface.implicit_rules)
                                    .with_proc_scope(pscope);
                                ctx.resolve_dims(extra_dims_item, false, &env)
                            } else {
                                None
                            };
                            let vsig = self.iface.vars.get_mut(vname).unwrap();
                            if let Some(arr) = resolved_extra {
                                vsig.ty.array = Some(arr);
                                ctx.globals[gid.0 as usize].ty = vsig.ty.clone();
                                self.var_types.insert(vname.clone(), vsig.ty.clone());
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
                            merge_common_init_bytes(cb, off, sz, init_bytes, !self.ext_only);
                            off = off.saturating_add(sz);
                        }
                    }
                    common_offsets.insert(cid, off);
                }
            }
        }
    }

    fn resolve_equivalences(&mut self, ctx: &mut SemaCtx) {
        self.materialize_equiv_vars(ctx);
        let parsed_groups = self.parse_equiv_groups(ctx);
        let members = parsed_groups.iter().flatten().map(|(name, _)| name.clone());
        let members: BTreeSet<String> = members.collect();
        self.mark_shared(ctx, &members);
        self.apply_equiv_components(ctx, parsed_groups);
    }

    /// Records that other names can reach the storage of the variables `names`.
    fn mark_shared(&mut self, ctx: &mut SemaCtx, names: &BTreeSet<String>) {
        for name in names {
            if let Some(var) = self.iface.vars.get_mut(name)
                && let Some(gid) = var.global_id
            {
                var.is_shared = true;
                ctx.globals[gid.0 as usize].is_shared = true;
            }
        }
    }

    fn materialize_equiv_vars(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
        let mut implicit_eq_names: BTreeSet<String> = BTreeSet::new();
        for decl in &m.decls {
            if let DeclStmt::Equivalence { groups, span } = decl {
                for grp in groups {
                    for item in grp {
                        if let Some(n) = body::root_var_name_pub(item) {
                            if self.iface.constants.contains_key(&n)
                                || self.local_consts.contains(&n)
                                || self.f77_param_names.contains(&n)
                            {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!("PARAMETER `{n}` cannot appear in EQUIVALENCE"),
                                ));
                            } else if self.local_procs.contains(&n)
                                || self.module_ext_names.contains(&n)
                                || self.module_intr_names.contains(&n)
                            {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!("procedure `{n}` cannot appear in EQUIVALENCE"),
                                ));
                            } else if !self.local_type_names.contains(&n) {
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
                &mut self.iface,
                &mut self.var_types,
                &mut self.derived_map,
                &mut self.local_vars,
                &self.local_consts,
                &self.local_procs,
                &self.f77_param_names,
                &m.contains,
                &self.module_attr_vars,
                &self.module_const_non_intr,
                &self.module_intr_names,
                &self.module_non_var_names,
                &self.var_mod,
                self.ext_only,
                self.is_submodule,
                &vname,
                None,
                false,
                false,
                false,
                m.span,
            );
        }
    }

    fn parse_equiv_groups(&self, ctx: &mut SemaCtx) -> Vec<Vec<(String, i64)>> {
        let m = self.m;
        let mut parsed_groups: Vec<Vec<(String, i64)>> = Vec::new();
        let mut eq_errs: Vec<FortranError> = Vec::new();
        {
            let pscope = self.iface_scope();
            let env = ctx
                .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                .with_implicit(&self.iface.implicit_rules)
                .with_proc_scope(pscope);
            for decl in &m.decls {
                if let DeclStmt::Equivalence { groups, span } = decl {
                    for grp in groups {
                        let mut items = Vec::new();
                        let mut grp_ok = true;
                        for item in grp {
                            let mut var_rejected = false;
                            let entry = eval_equiv_offset(item, &env, &mut |n, _| {
                                if !self.local_vars.contains(n) {
                                    var_rejected = true;
                                    return None;
                                }
                                let Some(v) = self.iface.vars.get(n) else {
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
        parsed_groups
    }

    fn apply_equiv_components(
        &mut self,
        ctx: &mut SemaCtx,
        parsed_groups: Vec<Vec<(String, i64)>>,
    ) {
        let m = self.m;
        let safe_scope = self.scope_key.replace(':', "__");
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
                    let vsig = self.iface.vars.get(name)?;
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
                    if let Some(vsig) = self.iface.vars.get_mut(&name)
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
                        merge_common_init_bytes(cb, target_off, sz, init_bytes, !self.ext_only);
                    }
                }
            } else if !self.ext_only {
                let min_off = comp.iter().map(|(_, o)| *o).min().unwrap_or(0);
                let mut max_end = 0u64;
                let mut members: Vec<(GlobalId, u64)> = Vec::new();
                for (name, off) in comp {
                    let rel = off.saturating_sub(min_off).max(0) as u64;
                    if let Some(vsig) = self.iface.vars.get(&name)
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

    fn materialize_data_vars(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
        let mut implicit_data_names: BTreeSet<String> = BTreeSet::new();
        for d in &m.decls {
            if let DeclStmt::Data { groups, span } = d {
                for grp in groups {
                    let mut names = BTreeSet::new();
                    body::collect_data_target_names_pub(&grp.targets, &mut names);
                    for n in names {
                        if self.iface.constants.contains_key(&n)
                            || self.local_consts.contains(&n)
                            || self.f77_param_names.contains(&n)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("PARAMETER `{n}` cannot appear in DATA"),
                            ));
                        } else if self.local_procs.contains(&n)
                            || self.module_ext_names.contains(&n)
                            || self.module_intr_names.contains(&n)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("procedure `{n}` cannot appear in DATA"),
                            ));
                        } else if !self.local_type_names.contains(&n) {
                            implicit_data_names.insert(n);
                        }
                    }
                }
            }
        }
        for vname in implicit_data_names {
            materialize_implicit_module_var(
                ctx,
                &mut self.iface,
                &mut self.var_types,
                &mut self.derived_map,
                &mut self.local_vars,
                &self.local_consts,
                &self.local_procs,
                &self.f77_param_names,
                &m.contains,
                &self.module_attr_vars,
                &self.module_const_non_intr,
                &self.module_intr_names,
                &self.module_non_var_names,
                &self.var_mod,
                self.ext_only,
                self.is_submodule,
                &vname,
                None,
                false,
                false,
                false,
                m.span,
            );
        }
    }

    fn apply_module_data(&self, ctx: &mut SemaCtx) {
        let m = self.m;
        for d in &m.decls {
            if let DeclStmt::Data { groups, span } = d {
                for grp in groups {
                    let mut dv_errs = Vec::new();
                    let expanded = {
                        let pscope = self.iface_scope();
                        let env = ctx
                            .const_env(&self.iface.constants, &self.var_types, &self.derived_map)
                            .with_implicit(&self.iface.implicit_rules)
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
                            &self.iface,
                            &self.local_vars,
                            &self.var_types,
                            &self.derived_map,
                            self.iface_scope(),
                            *span,
                        );
                    }
                }
            }
        }
    }

    fn register_module_procs(
        &mut self,
        ctx: &mut SemaCtx,
        u_idx: usize,
        jobs: &mut Vec<(usize, bool, String, &'m Subprogram, ProcId)>,
    ) {
        let m = self.m;
        for sub in &m.contains {
            if !self.seen_contains.insert(sub.name.clone()) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!("duplicate procedure `{}` in CONTAINS", sub.name),
                ));
                continue;
            }
            if self.local_vars.contains(&sub.name)
                || self.local_consts.contains(&sub.name)
                || self.local_procs.contains(&sub.name)
                || self.module_intr_names.contains(&sub.name)
                || self.attr_shadowed.contains(&sub.name)
                || self
                    .local_type_defs
                    .iter()
                    .any(|(tn, _, _)| tn == &sub.name)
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
            let is_submod_private = self.is_submodule && !sub.is_module_proc;
            let proc_mod = if is_submod_private {
                &self.sub_link_mod
            } else {
                self.link_mod
            };
            let Some(sig) = self.module_proc_sig(ctx, sub, proc_mod) else {
                continue;
            };
            let mut stub = HirProc::new_stub(
                sub.name.clone(),
                sig.link_name.clone(),
                sig.kind,
                sig.ret_type.clone(),
                !self.ext_only
                    && !is_submod_private
                    && !matches!(sub.entry, Some(EntryRole::Master { .. })),
                self.ext_only,
                sub.span,
            );
            stub.end_label = sub.end_label;
            stub.source_file = u_idx as u32;
            let pid = ctx.alloc_proc_id(stub);
            let mut full_sig = sig;
            full_sig.proc_id = Some(pid);
            full_sig.is_separate_iface = false;
            let keep_gen = decls_have_generic_name(&m.decls, &sub.name)
                || (sub.is_module_proc
                    && self.is_submodule
                    && self.iface.generics.contains_key(&sub.name));
            shadow_iface_entity_with(
                &mut self.iface,
                &mut self.derived_map,
                &mut self.var_types,
                &sub.name,
                keep_gen,
            );
            self.iface.procs.insert(sub.name.clone(), full_sig.clone());
            if sub.is_module_proc && self.is_submodule {
                patch_separate_proc_id(&mut self.iface, &sub.name, &full_sig.link_name, pid);
            }
            if let Some(ref parent) = m.parent_module
                && sub.is_module_proc
                && let Some(pm) = ctx.modules.get_mut(parent)
            {
                patch_separate_proc_id(pm, &sub.name, &full_sig.link_name, pid);
            }
            jobs.push((u_idx, self.ext_only, self.scope_key.clone(), sub, pid));
        }
    }

    /// Signature of one `CONTAINS` procedure; `None` once a separate MODULE procedure is
    /// diagnosed against its ancestor interface.
    fn module_proc_sig(
        &self,
        ctx: &mut SemaCtx,
        sub: &Subprogram,
        proc_mod: &str,
    ) -> Option<ModuleProcSig> {
        let m = self.m;
        let sig = if sub.is_separate_module_proc || (self.is_submodule && sub.is_module_proc) {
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
                return None;
            };
            if sub.is_separate_module_proc {
                inherited
            } else {
                let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
                let link = module_link_name(proc_mod, &sub.name, &norm_bind_c);
                let def_sig = body::compute_subprogram_sig_with_host(
                    ctx,
                    sub,
                    Some(&self.scope_key),
                    None,
                    None,
                    None,
                    Some((
                        &self.module_const_non_intr,
                        &self.module_intr_names,
                        &self.module_non_var_names,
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
                    return None;
                }
                def_sig
            }
        } else {
            let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
            let link = module_link_name(proc_mod, &sub.name, &norm_bind_c);
            body::compute_subprogram_sig_with_host(
                ctx,
                sub,
                Some(&self.scope_key),
                None,
                None,
                None,
                Some((
                    &self.module_const_non_intr,
                    &self.module_intr_names,
                    &self.module_non_var_names,
                )),
                None,
                true,
                false,
                &link,
            )
        };
        Some(sig)
    }

    fn register_interface_bodies(&mut self, ctx: &mut SemaCtx) -> Vec<Vec<ModuleProcSig>> {
        let m = self.m;
        let mod_iface_hints = body::collect_scope_proc_hints(
            &self.iface.procs,
            &m.decls,
            &self.ptr_set,
            &BTreeSet::new(),
            self.is_submodule,
            &self.use_imported_names,
        );
        let mut iface_bodies_per_decl: Vec<Vec<ModuleProcSig>> = Vec::new();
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
                    if !self.seen_iface_bodies.insert(sub.name.clone())
                        || self.seen_contains.contains(&sub.name)
                        || self.local_vars.contains(&sub.name)
                        || self.local_consts.contains(&sub.name)
                        || self.local_proc_decls.contains(&sub.name)
                        || self.module_ext_names.contains(&sub.name)
                        || self.module_intr_names.contains(&sub.name)
                        || self.attr_shadowed.contains(&sub.name)
                        || self
                            .local_type_defs
                            .iter()
                            .any(|(tn, _, _)| tn == &sub.name)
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
                        module_link_name(self.link_mod, &sub.name, &norm_bind_c)
                    } else {
                        external_link_name(&sub.name, &norm_bind_c)
                    };
                    let mut sig = body::compute_subprogram_sig_with_host(
                        ctx,
                        sub,
                        Some(&self.scope_key),
                        None,
                        None,
                        Some(&mod_iface_hints),
                        sub.is_module_proc.then_some((
                            &self.module_const_non_intr,
                            &self.module_intr_names,
                            &self.module_non_var_names,
                        )),
                        None,
                        sub.is_module_proc,
                        true,
                        &link,
                    );
                    sig.is_abstract = ib.is_abstract;
                    sig.is_separate_iface = sub.is_module_proc && !ib.is_abstract;
                    shadow_iface_entity_with(
                        &mut self.iface,
                        &mut self.derived_map,
                        &mut self.var_types,
                        &sub.name,
                        !ib.is_abstract && decls_have_generic_name(&m.decls, &sub.name),
                    );
                    self.iface.procs.insert(sub.name.clone(), sig.clone());
                    body_sigs.push(sig);
                }
            }
            iface_bodies_per_decl.push(body_sigs);
        }
        iface_bodies_per_decl
    }

    fn shadow_parent_abstract_interfaces(&mut self) {
        let m = self.m;
        if self.is_submodule {
            for d in &m.decls {
                if let DeclStmt::Interface(ib) = d
                    && !ib.is_abstract
                    && let Some(GenericSpec::Name(gname)) = &ib.spec
                    && self.iface.procs.get(gname).is_some_and(|p| p.is_abstract)
                    && !self.seen_iface_bodies.contains(gname)
                    && !self.use_imported_names.contains(gname)
                {
                    self.iface.procs.remove(gname);
                }
            }
        }
    }

    fn bind_procedure_decls(&mut self, ctx: &mut SemaCtx) {
        let m = self.m;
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
                let pscope = self.iface_scope();
                let (iface_sig, explicit_ret) = resolve_procedure_decl_sig(
                    ctx,
                    interface.as_deref(),
                    ret_type.as_ref(),
                    &self.iface.procs,
                    &self.iface.constants,
                    &self.var_types,
                    &self.derived_map,
                    &self.iface.implicit_rules,
                    pscope,
                    true,
                    *span,
                );
                for ent in entities {
                    let eff_ptr = is_ptr || self.ptr_set.contains(&ent.name);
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
                            .then(|| body::implicit_type_of(&self.iface.implicit_rules, &ent.name))
                            .flatten();
                        self.iface.external_names.insert(
                            ent.name.clone(),
                            ExternalNameInfo::fixed(ent.name.clone(), implicit_ret),
                        );
                    }
                    if let Some(sig) = bound_sig {
                        self.iface.procs.insert(ent.name.clone(), sig);
                    }
                }
            }
        }
    }

    fn resolve_generic_interfaces(
        &mut self,
        ctx: &mut SemaCtx,
        iface_bodies_per_decl: Vec<Vec<ModuleProcSig>>,
    ) {
        let m = self.m;
        for (d, body_sigs) in m.decls.iter().zip(iface_bodies_per_decl) {
            if let DeclStmt::Interface(ib) = d {
                let members = collect_interface_members(
                    ib,
                    body_sigs,
                    &self.iface.procs,
                    |mp| {
                        self.iface.vars.get(mp).is_some_and(|v| v.is_pointer)
                            || self.ptr_set.contains(mp)
                    },
                    &mut ctx.errors,
                );
                if !ib.is_abstract
                    && let Some(spec) = &ib.spec
                {
                    match spec {
                        GenericSpec::Name(gname) => {
                            if self.local_vars.contains(gname)
                                || self.local_consts.contains(gname)
                                || self.f77_param_names.contains(gname)
                                || self.attr_shadowed.contains(gname)
                                || self.iface.procs.get(gname).is_some_and(|p| p.is_abstract)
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
                            self.iface.constants.remove(gname);
                            self.iface.vars.remove(gname);
                            self.iface
                                .generics
                                .entry(gname.clone())
                                .or_default()
                                .extend(members);
                        }
                        GenericSpec::Operator(op) => {
                            let valid =
                                filter_operator_members(op, members, ib.span, &mut ctx.errors);
                            self.iface
                                .operators
                                .entry(op.clone())
                                .or_default()
                                .extend(valid);
                        }
                        GenericSpec::Assignment => {
                            let valid =
                                filter_assignment_members(members, ib.span, &mut ctx.errors);
                            self.iface.assignments.extend(valid);
                        }
                    }
                }
            }
        }
    }

    fn record_private_names(&mut self) {
        if self.default_private {
            for k in self
                .iface
                .constants
                .keys()
                .chain(self.iface.vars.keys())
                .chain(self.iface.procs.keys())
                .chain(self.iface.generics.keys())
                .chain(self.iface.derived_types.keys())
                .chain(self.iface.external_names.keys())
                .chain(self.iface.intrinsic_names.keys())
            {
                if !self.explicit_public.contains(k) {
                    self.iface.private_names.insert(k.clone());
                }
            }
            for op in self.iface.operators.keys() {
                let key = op_access_key(op);
                if !self.explicit_public.contains(&key) {
                    self.iface.private_names.insert(key);
                }
            }
            if !self.iface.assignments.is_empty()
                && !self.explicit_public.contains(ASSIGN_ACCESS_KEY)
            {
                self.iface
                    .private_names
                    .insert(String::from(ASSIGN_ACCESS_KEY));
            }
        }
        for priv_name in &self.explicit_private {
            self.iface.private_names.insert(priv_name.clone());
        }
    }
}

/// Constant initial value of a module variable, diagnosing initializers that are not constant.
fn module_var_init(
    ctx: &mut SemaCtx,
    ent: &EntityDecl,
    ftype: &FType,
    raw_init: Option<ConstVal>,
    eff_alloc: bool,
    eff_ptr: bool,
) -> Option<ConstVal> {
    match &ent.init {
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
            let coerced = raw_init.and_then(|cv| coerce_compact_entity_init(cv, ftype, &ctx.types));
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
    let kinds = ctx.opts.kinds;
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
        kinds,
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
        is_shared: false,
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
            is_shared: false,
            global_id: Some(gid),
            common_alias: None,
        },
    );
    local_vars.insert(String::from(vname));
}
