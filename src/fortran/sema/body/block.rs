//! BLOCK construct lowering. The specification part is processed in passes over its
//! declarations; the body is then lowered and the outer bindings restored.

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
    DeclRole, ExternalNameInfo, ModuleProcSig, ModuleVarSig, bind_procedure_decl_sig,
    check_derived_group_layout, check_entity_init_valid, coerce_compact_entity_init,
    coerce_data_vals_init, coerce_datavals_const, collect_attr_decls, collect_interface_members,
    collect_typed_decl_names, const_base_assignable, decls_have_generic_name,
    default_const_for_type, default_init_bytes_for_type, eval_data_vals_const, expand_data_vals,
    external_link_name, filter_assignment_members, filter_operator_members,
    finalize_parameter_const, finalize_pending_f77_param, init_bytes_or_default, is_null_ast_expr,
    populate_derived_type, record_f77_param, resolve_entity_char_len, resolve_procedure_decl_sig,
    shared_names, validate_bind_c_name, validate_decl_storage_type,
};
use super::expr::{expr_has_paren_in_designator, is_moldless_null_intrinsic, is_null_intrinsic};
use super::init::{collect_body_data, collect_data_target_names};
use super::sig::{
    check_self_spec_refs, collect_scope_proc_hints, compute_subprogram_sig_with_host,
    implicit_type_of,
};
use super::{ActiveLoop, ProcAnalyzer, ShadowedBindings, StmtFuncDef};

/// Outer bindings of a name a BLOCK redeclares, beyond those kept in `ShadowedBindings`.
struct BlockShadowedExtra {
    derived_id: Option<DerivedId>,
    generics: Option<Vec<ModuleProcSig>>,
    mod_var: Option<ModuleVarSig>,
    visible_proc: Option<ModuleProcSig>,
    stmt_func: Option<StmtFuncDef>,
    dim_specs: Option<Vec<DimSpec>>,
    prev_external: Option<ExternalNameInfo>,
    prev_intrinsic: Option<String>,
    was_non_intr_entity: bool,
    was_shadowed_host: bool,
}

/// Declarations of one BLOCK construct, the locals they create, and the outer state they
/// shadow.
#[derive(Default)]
struct BlockScope {
    id: u32,
    shadowed: ShadowedBindings,
    shadowed_extra: BTreeMap<String, BlockShadowedExtra>,
    saved_operators: Option<BTreeMap<String, Vec<ModuleProcSig>>>,
    saved_assignments: Option<Vec<ModuleProcSig>>,
    saved_const_extra_non_intr: BTreeSet<String>,
    saved_const_extra_intr: BTreeSet<String>,
    saved_const_non_var_names: BTreeSet<String>,
    saved_const_ptr_alloc_vars: BTreeSet<String>,
    generic_names: BTreeSet<String>,
    init_stmts: Vec<(Option<LocalId>, HirStmt)>,
    pending_inits: Vec<(LocalId, String, FType, EntityInit, bool, Span)>,
    scoped_allocs: Vec<LocalId>,
    scoped_allocatables: Vec<LocalId>,
    decl_types: BTreeMap<String, FType>,
    f77_params: BTreeSet<String>,
    typed_names: BTreeSet<String>,
    pending_f77: BTreeMap<String, (ConstVal, Span)>,
    saved_names: BTreeSet<String>,
    ext_names: BTreeSet<String>,
    intr_names: BTreeSet<String>,
    proc_names: BTreeSet<String>,
    alloc_names: BTreeSet<String>,
    ptr_names: BTreeSet<String>,
    target_names: BTreeSet<String>,
    extra_dims: BTreeMap<String, Vec<DimSpec>>,
    type_defs: Vec<DerivedId>,
    pending_specs: Vec<(LocalId, Vec<DimSpec>, Option<CharLenSpec>, BaseType)>,
    save_all: bool,
    declared_type_names: BTreeSet<String>,
    attr_shadowed: BTreeSet<String>,
    seen_ptr_alloc: BTreeSet<String>,
    declared_params: BTreeSet<String>,
    local_inits: BTreeMap<String, Option<ConstVal>>,
    save_attr_vars: BTreeSet<String>,
    type_spans: Vec<(DerivedId, Span)>,
    type_names: BTreeSet<String>,
    vars: BTreeSet<String>,
    var_meta: Vec<(String, Vec<DimSpec>, bool, Span)>,
    evaluated_params: BTreeSet<String>,
    non_ptr_procs: BTreeSet<String>,
    seen_iface_bodies: BTreeSet<String>,
}

impl BlockScope {
    /// Name of the procedure-level local or static global that holds BLOCK entity `name`.
    fn mangled(&self, name: &str) -> String {
        format!("__blk{}_{name}", self.id)
    }

    /// `n` has an attribute or a declaration that makes it a non-procedure entity.
    fn declares_non_proc(&self, n: &str) -> bool {
        self.alloc_names.contains(n)
            || self.ptr_names.contains(n)
            || self.extra_dims.contains_key(n)
            || self.saved_names.contains(n)
            || self.target_names.contains(n)
            || self.vars.contains(n)
            || self.evaluated_params.contains(n)
            || self.f77_params.contains(n)
            || self.type_names.contains(n)
    }
}

/// A BLOCK variable stored in the frame of the enclosing procedure.
struct BlockStackLocal<'n> {
    name: &'n str,
    ty: &'n FType,
    alloc: bool,
    ptr: bool,
    dims: Vec<DimSpec>,
    char_len: Option<CharLenSpec>,
    /// Default-initialize on entry when the type has a default initialization.
    default_init: bool,
    span: Span,
}

/// Attributes of a BLOCK type declaration statement shared by its entities.
struct TypeDeclAttrs<'d> {
    ty: &'d TypeSpec,
    is_param: bool,
    is_alloc: bool,
    is_ptr: bool,
    is_save_attr: bool,
    is_target_attr: bool,
    is_ext_attr: bool,
    is_intr_attr: bool,
    bind_c: Option<Option<String>>,
    base_dims: Vec<DimSpec>,
    type_char_len: Option<CharLenSpec>,
    base_ty: BaseType,
}

/// Attributes of one entity from its statement and the BLOCK's attribute statements.
#[derive(Clone, Copy)]
struct EntityAttrs {
    alloc: bool,
    ptr: bool,
    ext: bool,
    intr: bool,
}

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) fn lower_block_construct(
        &mut self,
        construct_name: &Option<String>,
        decls: &[DeclStmt],
        body: &[Stmt],
        end_label: Option<u32>,
        span: Span,
    ) -> HirStmtKind {
        self.ctx.check_frame_decls(decls);
        let mut bs = self.open_block_scope(decls);
        self.block_shadow_declared_names(&mut bs, decls);

        // Register block-local constants, derived types, and variable declarations.
        self.block_register_decls(&mut bs, decls);

        // Pass A: register explicit/abstract/generic `INTERFACE` bodies into `visible_procs`.
        let iface_body_sigs = self.block_interface_bodies(&mut bs, decls);

        // Shadow host-associated ABSTRACT INTERFACEs before Pass B when a BLOCK non-abstract
        // generic INTERFACE declares the same name; keep BLOCK-local ones so Pass C diagnoses conflicts.
        for d in decls {
            if let DeclStmt::Interface(ib) = d
                && !ib.is_abstract
                && let Some(GenericSpec::Name(gname)) = &ib.spec
                && self.visible_procs.get(gname).is_some_and(|p| p.is_abstract)
                && !bs.seen_iface_bodies.contains(gname)
            {
                self.save_block_shadow(&mut bs, gname);
                self.visible_procs.remove(gname);
            }
        }

        // Pass B: process `PROCEDURE(...)` declarations (now seeing all BLOCK `INTERFACE` bodies).
        for d in decls {
            self.block_procedure_stmt(&mut bs, decls, d);
        }

        // Pass C: resolve generic/operator/assignment `INTERFACE` blocks in BLOCK.
        self.block_generic_interfaces(&mut bs, decls, iface_body_sigs);
        self.block_check_var_storage(&mut bs);

        // Materialize attribute-only BLOCK declarations (`DIMENSION`, `ALLOCATABLE`,
        // `POINTER`, `TARGET`, `SAVE`) with no `TypeDecl`.
        self.block_attr_only_vars(&mut bs, span);

        self.block_lower_pending_inits(&mut bs);
        for (lid, dims_vec, eff_cl, eb) in core::mem::take(&mut bs.pending_specs) {
            if !dims_vec.is_empty() {
                let hdims = self.lower_dim_specs(&dims_vec);
                self.locals[lid.0 as usize].dim_exprs = hdims;
            }
            if matches!(eb, BaseType::Character(CharLen::Dynamic))
                && let Some(CharLenSpec::Expr(le)) = eff_cl
            {
                self.locals[lid.0 as usize].char_len_expr =
                    Some(self.lower_scalar_int_index(&le, "CHARACTER length"));
            }
        }
        self.const_extra_non_intr.clear();
        self.const_extra_intr.clear();
        self.const_non_var_names
            .retain(|n| bs.saved_const_non_var_names.contains(n));

        self.block_data_stmts(&mut bs, decls, body);
        self.mark_shared(&shared_names(decls));
        bs.scoped_allocatables
            .retain(|lid| matches!(self.locals[lid.0 as usize].storage, LocalStorage::Stack));

        self.loop_stack.push(ActiveLoop {
            id: bs.id,
            construct_name: construct_name.clone(),
            is_block: true,
        });
        let mut hbody: Vec<HirStmt> = core::mem::take(&mut bs.init_stmts)
            .into_iter()
            .filter_map(|(def_lid, stmt)| {
                def_lid
                    .is_none_or(|lid| {
                        matches!(self.locals[lid.0 as usize].storage, LocalStorage::Stack)
                    })
                    .then_some(stmt)
            })
            .collect();
        hbody.extend(self.lower_stmts(body));
        self.loop_stack.pop();

        let loop_id = bs.id;
        let scoped_allocs = core::mem::take(&mut bs.scoped_allocs);
        let scoped_allocatables = core::mem::take(&mut bs.scoped_allocatables);
        self.close_block_scope(bs);
        HirStmtKind::Block {
            loop_id,
            end_label,
            scoped_allocs,
            scoped_allocatables,
            body: hbody,
        }
    }

    /// Allocates the BLOCK id, classifies the declarations, and enters the BLOCK's
    /// constant-expression name sets.
    fn open_block_scope(&mut self, decls: &[DeclStmt]) -> BlockScope {
        let id = self.next_loop_id;
        self.next_loop_id += 1;
        let mut bs = BlockScope {
            id,
            typed_names: collect_typed_decl_names(decls),
            ..BlockScope::default()
        };
        let mut block_non_common_decls: Vec<DeclStmt> = Vec::with_capacity(decls.len());
        let mut block_const_non_intr: BTreeSet<String> = BTreeSet::new();
        let mut block_non_var_names: BTreeSet<String> = BTreeSet::new();
        for d in decls {
            match d {
                DeclStmt::Common { span: dsp, .. }
                | DeclStmt::Equivalence { span: dsp, .. }
                | DeclStmt::Implicit { span: dsp, .. }
                | DeclStmt::ImplicitNone { span: dsp }
                | DeclStmt::Intent { span: dsp, .. }
                | DeclStmt::Optional { span: dsp, .. }
                | DeclStmt::Value { span: dsp, .. } => {
                    self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *dsp,
                                String::from(
                                    "COMMON, EQUIVALENCE, IMPLICIT, INTENT, OPTIONAL, and VALUE declarations are not allowed inside BLOCK",
                                ),
                            ));
                }
                DeclStmt::External { names, .. } => {
                    for n in names {
                        bs.ext_names.insert(n.clone());
                        block_const_non_intr.insert(n.clone());
                    }
                    block_non_common_decls.push(d.clone());
                }
                DeclStmt::Intrinsic { names, .. } => {
                    for n in names {
                        bs.intr_names.insert(n.clone());
                    }
                    block_non_common_decls.push(d.clone());
                }
                DeclStmt::Procedure { entities, .. } => {
                    for ent in entities {
                        block_const_non_intr.insert(ent.name.clone());
                    }
                    block_non_common_decls.push(d.clone());
                }
                DeclStmt::Interface(ib) => {
                    if !ib.is_abstract
                        && let Some(GenericSpec::Name(gname)) = &ib.spec
                    {
                        block_non_var_names.insert(gname.clone());
                    }
                    for b in &ib.bodies {
                        block_const_non_intr.insert(b.name.clone());
                    }
                    block_non_common_decls.push(d.clone());
                }
                DeclStmt::TypeDecl {
                    attrs, entities, ..
                } => {
                    let has_ext = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                    let has_intr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                    if has_ext || has_intr {
                        for ent in entities {
                            if has_ext {
                                bs.ext_names.insert(ent.name.clone());
                                block_const_non_intr.insert(ent.name.clone());
                            }
                            if has_intr {
                                bs.intr_names.insert(ent.name.clone());
                            }
                        }
                    }
                    block_non_common_decls.push(d.clone());
                }
                _ => block_non_common_decls.push(d.clone()),
            }
        }
        bs.saved_const_extra_non_intr =
            core::mem::replace(&mut self.const_extra_non_intr, block_const_non_intr);
        bs.saved_const_extra_intr =
            core::mem::replace(&mut self.const_extra_intr, bs.intr_names.clone());
        bs.saved_const_non_var_names = self.const_non_var_names.clone();
        self.const_non_var_names.extend(block_non_var_names);
        bs.saved_const_ptr_alloc_vars = self.const_ptr_alloc_vars.clone();
        let block_attrs = collect_attr_decls(&block_non_common_decls);
        bs.alloc_names = block_attrs.alloc;
        bs.ptr_names = block_attrs.ptr;
        bs.target_names = block_attrs.target;
        bs.extra_dims = block_attrs.dims;
        bs
    }

    /// Records the outer bindings of `nm` once, before the BLOCK first redeclares it.
    fn save_block_shadow(&self, bs: &mut BlockScope, nm: &str) {
        bs.shadowed.entry(String::from(nm)).or_insert_with(|| {
            (
                self.local_map.get(nm).copied(),
                self.var_types.get(nm).cloned(),
                self.constants.get(nm).cloned(),
            )
        });
        if !bs.shadowed_extra.contains_key(nm) {
            bs.shadowed_extra.insert(
                String::from(nm),
                BlockShadowedExtra {
                    derived_id: self.derived_map.get(nm).copied(),
                    generics: self.generics.get(nm).cloned(),
                    mod_var: self.mod_vars.get(nm).cloned(),
                    visible_proc: self.visible_procs.get(nm).cloned(),
                    stmt_func: self.stmt_funcs.get(nm).cloned(),
                    dim_specs: self.dim_specs_map.get(nm).cloned(),
                    prev_external: self.external_names.get(nm).cloned(),
                    prev_intrinsic: self.intrinsic_names.get(nm).cloned(),
                    was_non_intr_entity: self.non_intr_entities.contains(nm),
                    was_shadowed_host: self.shadowed_host_names.contains(nm),
                },
            );
        }
    }

    /// Hides the outer meanings of `nm` for the BLOCK, keeping its derived type or generic
    /// when the BLOCK's own declarations extend them.
    fn shadow_block_name(
        &mut self,
        bs: &mut BlockScope,
        nm: &str,
        keep_derived: bool,
        keep_generic: bool,
    ) {
        self.save_block_shadow(bs, nm);
        if !keep_derived {
            self.derived_map.remove(nm);
        }
        if !keep_generic {
            self.generics.remove(nm);
            self.const_non_var_names.remove(nm);
        }
        self.mod_vars.remove(nm);
        self.visible_procs.remove(nm);
        self.stmt_funcs.remove(nm);
        self.dim_specs_map.remove(nm);
        self.external_names.remove(nm);
        self.intrinsic_names.remove(nm);
        self.non_intr_entities.remove(nm);
        self.const_ptr_alloc_vars.remove(nm);
        self.shadowed_host_names.insert(String::from(nm));
    }

    /// Allocates the frame local of a BLOCK variable and records its run-time bounds, scoped
    /// deallocation, and default initialization.
    fn register_block_stack_local(
        &mut self,
        bs: &mut BlockScope,
        l: BlockStackLocal<'_>,
    ) -> LocalId {
        let eb = l.ty.base;
        let lid = self.alloc_local(
            bs.mangled(l.name),
            l.ty.clone(),
            LocalStorage::Stack,
            l.alloc,
            l.ptr,
        );
        self.locals[lid.0 as usize].is_block_scoped = true;
        if !l.dims.is_empty() || matches!(eb, BaseType::Character(CharLen::Dynamic)) {
            bs.pending_specs.push((lid, l.dims, l.char_len, eb));
        }
        let has_dyn_char = matches!(eb, BaseType::Character(CharLen::Dynamic));
        let needs_dyn_alloc = !l.alloc
            && !l.ptr
            && (l
                .ty
                .array
                .as_ref()
                .is_some_and(|a| a.const_len().is_none() && !a.uses_descriptor())
                || has_dyn_char);
        if needs_dyn_alloc || has_dyn_char {
            bs.scoped_allocs.push(lid);
        }
        if l.alloc || (!l.ptr && self.ctx.types.type_has_allocatable(l.ty)) {
            bs.scoped_allocatables.push(lid);
        }
        if l.default_init
            && !l.alloc
            && !l.ptr
            && let Some(def_cv) = default_const_for_type(l.ty, &self.ctx.types)
        {
            bs.init_stmts.push((
                Some(lid),
                HirStmt {
                    label: None,
                    kind: HirStmtKind::Assign {
                        lhs: HirExpr::new(l.ty.clone(), HirExprKind::Local(lid), l.span),
                        rhs: HirExpr::new(
                            FType::scalar(l.ty.base),
                            HirExprKind::Const(def_cv),
                            l.span,
                        ),
                    },
                    span: l.span,
                },
            ));
        }
        lid
    }

    /// Allocates the static global of a saved BLOCK entity and the local bound to it.
    fn register_block_static_local(
        &mut self,
        bs: &BlockScope,
        name: &str,
        ty: &FType,
        alloc: bool,
        ptr: bool,
    ) -> (GlobalId, LocalId) {
        let gname = bs.mangled(name);
        let gid = self.create_static_local_global(&gname, ty, alloc, ptr);
        let lid = self.alloc_local(gname, ty.clone(), LocalStorage::Global(gid), alloc, ptr);
        self.locals[lid.0 as usize].is_block_scoped = true;
        (gid, lid)
    }

    /// Hides the outer meanings of the names the BLOCK declares as derived types, procedures,
    /// and interfaces, and records PARAMETER and SAVE statements.
    fn block_shadow_declared_names(&mut self, bs: &mut BlockScope, decls: &[DeclStmt]) {
        for d in decls {
            match d {
                DeclStmt::Parameter { items, .. } => {
                    for (n, _) in items {
                        bs.f77_params.insert(n.clone());
                    }
                }
                DeclStmt::TypeDef(td) => {
                    bs.declared_type_names.insert(td.name.clone());
                    self.shadow_block_name(
                        bs,
                        &td.name,
                        true,
                        decls_have_generic_name(decls, &td.name),
                    );
                    self.local_map.remove(&td.name);
                    self.constants.remove(&td.name);
                    self.var_types.remove(&td.name);
                    let did = self.ctx.types.alloc_derived(
                        td.name.clone(),
                        None,
                        td.is_sequence,
                        td.bind_c,
                    );
                    self.derived_map.insert(td.name.clone(), did);
                }
                DeclStmt::Procedure {
                    attrs, entities, ..
                } => {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    for ent in entities {
                        self.shadow_block_name(
                            bs,
                            &ent.name,
                            false,
                            !is_ptr && decls_have_generic_name(decls, &ent.name),
                        );
                        self.local_map.remove(&ent.name);
                        self.constants.remove(&ent.name);
                        self.var_types.remove(&ent.name);
                    }
                }
                DeclStmt::Interface(ib) => {
                    for sub in &ib.bodies {
                        self.shadow_block_name(
                            bs,
                            &sub.name,
                            false,
                            !ib.is_abstract && decls_have_generic_name(decls, &sub.name),
                        );
                        self.local_map.remove(&sub.name);
                        self.constants.remove(&sub.name);
                        self.var_types.remove(&sub.name);
                    }
                    if !ib.is_abstract
                        && let Some(GenericSpec::Name(gname)) = &ib.spec
                    {
                        self.save_block_shadow(bs, gname);
                        self.local_map.remove(gname);
                        self.constants.remove(gname);
                        self.mod_vars.remove(gname);
                        self.var_types.remove(gname);
                        self.stmt_funcs.remove(gname);
                        self.const_ptr_alloc_vars.remove(gname);
                        self.shadowed_host_names.insert(gname.clone());
                    }
                }
                DeclStmt::Save { items, .. } => {
                    if items.is_empty() {
                        bs.save_all = true;
                    } else {
                        for it in items {
                            if let SaveItem::Var(v) = it {
                                bs.saved_names.insert(v.clone());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn block_register_decls(&mut self, bs: &mut BlockScope, decls: &[DeclStmt]) {
        for d in decls {
            match d {
                DeclStmt::TypeDef(td) => self.block_type_def(bs, td),
                DeclStmt::Dimension { items, span: dspan }
                | DeclStmt::Allocatable { items, span: dspan }
                | DeclStmt::Pointer { items, span: dspan }
                | DeclStmt::Target { items, span: dspan } => {
                    let is_ap =
                        matches!(d, DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. });
                    for (n, ds) in items {
                        check_self_spec_refs(n, None, None, ds, *dspan, &mut self.ctx.errors);
                        self.shadow_block_attr(bs, n, ds, *dspan);
                        if is_ap && !bs.declared_type_names.contains(n) {
                            bs.seen_ptr_alloc.insert(n.clone());
                            self.const_ptr_alloc_vars.insert(n.clone());
                        }
                    }
                }
                DeclStmt::Save { items, span: sspan } => {
                    for it in items {
                        if let SaveItem::Var(n) = it {
                            self.shadow_block_attr(bs, n, &[], *sspan);
                        }
                    }
                }
                DeclStmt::Data {
                    groups,
                    span: dspan,
                } => {
                    let mut dnames = BTreeSet::new();
                    for grp in groups {
                        collect_data_target_names(&grp.targets, &mut dnames);
                    }
                    for n in dnames {
                        self.shadow_block_attr(bs, &n, &[], *dspan);
                    }
                }
                DeclStmt::Parameter { items, span } => self.block_parameter_stmt(bs, items, *span),
                DeclStmt::TypeDecl {
                    ty,
                    attrs,
                    entities,
                    span,
                } => self.block_type_decl(bs, decls, ty, attrs, entities, *span),
                DeclStmt::External { names, span } => {
                    self.block_ext_or_intr_stmt(bs, decls, names, *span, true);
                }
                DeclStmt::Intrinsic { names, span } => {
                    self.block_ext_or_intr_stmt(bs, decls, names, *span, false);
                }
                DeclStmt::Procedure {
                    attrs, entities, ..
                } => {
                    let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                    for ent in entities {
                        if is_ptr || bs.seen_ptr_alloc.contains(&ent.name) {
                            bs.seen_ptr_alloc.insert(ent.name.clone());
                            self.const_ptr_alloc_vars.insert(ent.name.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        check_derived_group_layout(self.ctx, &bs.type_spans);
    }

    /// Applies an attribute statement or DATA reference to BLOCK name `n`.
    fn shadow_block_attr(&mut self, bs: &mut BlockScope, n: &str, ds: &[DimSpec], sp: Span) {
        if bs.declared_type_names.contains(n) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                sp,
                format!(
                    "derived type `{n}` cannot have variable attributes or storage association"
                ),
            ));
        } else {
            let ap = bs.alloc_names.contains(n) || bs.ptr_names.contains(n);
            if !bs.decl_types.contains_key(n) {
                if bs.attr_shadowed.insert(String::from(n)) {
                    self.shadow_block_name(bs, n, false, false);
                    if bs.seen_ptr_alloc.contains(n) {
                        self.const_ptr_alloc_vars.insert(String::from(n));
                    }
                    if !bs.f77_params.contains(n) && !bs.declared_params.contains(n) {
                        self.constants.remove(n);
                        self.non_intr_entities.insert(String::from(n));
                    }
                    self.local_map.remove(n);
                    self.var_types.remove(n);
                }
                if !ds.is_empty()
                    && let Some(bt) = implicit_type_of(&self.implicit, n)
                {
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
            } else if !ds.is_empty()
                && !bs.declared_params.contains(n)
                && !bs.proc_names.contains(n)
                && let Some(cur_ty) = bs.decl_types.get(n).cloned()
            {
                self.refine_block_attr_type(bs, n, &cur_ty, ds, ap);
            }
        }
    }

    /// Adds the dimensions of an attribute statement to the declared type `cur_ty` of `n`
    /// and moves the local to static storage when it becomes a saved constant-size array.
    fn refine_block_attr_type(
        &mut self,
        bs: &mut BlockScope,
        n: &str,
        cur_ty: &FType,
        ds: &[DimSpec],
        ap: bool,
    ) {
        let env = self.const_env();
        if let Some(new_ty) = self.ctx.try_refine_attr_type(cur_ty, ds, ap, &env) {
            bs.decl_types.insert(String::from(n), new_ty.clone());
            self.var_types.insert(String::from(n), new_ty.clone());
            if let Some(&lid) = self.local_map.get(n) {
                self.locals[lid.0 as usize].ty = new_ty.clone();
                let is_const_len = new_ty
                    .array
                    .as_ref()
                    .is_some_and(|a| a.const_len().is_some());
                let is_dyn_char = matches!(
                    new_ty.base,
                    BaseType::Character(CharLen::Dynamic | CharLen::Assumed)
                );
                if is_const_len && !is_dyn_char {
                    bs.scoped_allocs.retain(|&id| id != lid);
                }
                if is_const_len
                    && !is_dyn_char
                    && (bs.save_all || bs.saved_names.contains(n) || bs.save_attr_vars.contains(n))
                {
                    let eff_alloc = self.locals[lid.0 as usize].is_allocatable;
                    let eff_ptr = self.locals[lid.0 as usize].is_pointer;
                    let gname = bs.mangled(n);
                    let gid = self.create_static_local_global(&gname, &new_ty, eff_alloc, eff_ptr);
                    let explicit_cv = bs.local_inits.get(n).and_then(|o| o.as_ref());
                    self.ctx.globals[gid.0 as usize].init_bytes = init_bytes_or_default(
                        explicit_cv,
                        &new_ty,
                        eff_alloc || eff_ptr,
                        &self.ctx.types,
                    );
                    self.locals[lid.0 as usize].storage = LocalStorage::Global(gid);
                    bs.init_stmts.retain(|(ol, _)| *ol != Some(lid));
                    let has_const = bs.local_inits.get(n).is_some_and(Option::is_some);
                    if has_const {
                        bs.pending_inits.retain(|pi| pi.0 != lid);
                    } else {
                        for pi in &mut bs.pending_inits {
                            if pi.0 == lid {
                                pi.2 = new_ty.clone();
                                pi.4 = true;
                            }
                        }
                    }
                } else {
                    for pi in &mut bs.pending_inits {
                        if pi.0 == lid {
                            pi.2 = new_ty.clone();
                        }
                    }
                    for (ol, stmt) in &mut bs.init_stmts {
                        if *ol == Some(lid)
                            && let HirStmtKind::Assign { lhs, rhs } = &mut stmt.kind
                        {
                            lhs.ty = new_ty.clone();
                            if let HirExprKind::Const(cv) = &mut rhs.kind
                                && matches!(cv, ConstVal::Array { .. })
                            {
                                *cv = coerce_datavals_const(cv.clone(), &new_ty, &self.ctx.types);
                                rhs.ty = cv.ftype();
                            }
                        }
                    }
                }
            }
        }
    }

    fn block_type_def(&mut self, bs: &mut BlockScope, td: &DerivedTypeDef) {
        if bs.vars.contains(&td.name)
            || bs.evaluated_params.contains(&td.name)
            || bs.decl_types.contains_key(&td.name)
            || bs.proc_names.contains(&td.name)
            || bs.ext_names.contains(&td.name)
            || bs.intr_names.contains(&td.name)
            || bs.attr_shadowed.contains(&td.name)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                td.span,
                format!("duplicate declaration for derived type `{}`", td.name),
            ));
            return;
        }
        let Some(&did) = self
            .derived_map
            .get(&td.name)
            .filter(|id| !bs.type_defs.contains(id))
        else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                td.span,
                format!("duplicate declaration for derived type `{}`", td.name),
            ));
            return;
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
        bs.type_defs.push(did);
        bs.type_spans.push((did, td.span));
        bs.type_names.insert(td.name.clone());
        self.ctx.types.relayout_derived_group(&bs.type_defs);
    }

    fn block_parameter_stmt(&mut self, bs: &mut BlockScope, items: &[(String, Expr)], span: Span) {
        for (pname, expr) in items {
            if bs.evaluated_params.contains(pname)
                || bs.vars.contains(pname)
                || bs.type_names.contains(pname)
                || bs.ext_names.contains(pname)
                || bs.intr_names.contains(pname)
                || bs.proc_names.contains(pname)
            {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("duplicate declaration for `{pname}`"),
                ));
                continue;
            }
            if bs.alloc_names.contains(pname)
                || bs.ptr_names.contains(pname)
                || bs.saved_names.contains(pname)
                || bs.target_names.contains(pname)
            {
                self.ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        span,
                                        format!(
                                            "PARAMETER `{pname}` cannot have ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                                        ),
                                    ));
            }
            self.shadow_block_name(bs, pname, false, false);
            self.local_map.remove(pname);
            self.constants.remove(pname);
            self.var_types.remove(pname);
            self.non_intr_entities.insert(pname.clone());
            if let Some(dt) = bs.decl_types.get(pname) {
                self.var_types.insert(pname.clone(), dt.clone());
            }
            let raw = {
                let env = self.const_env();
                eval_const_expr(expr, &env)
            };
            let mut eff_ty = bs.decl_types.get(pname).cloned();
            let imp_bt = implicit_type_of(&self.implicit, pname);
            if eff_ty.is_none()
                && !bs.typed_names.contains(pname)
                && let Some(ds) = bs.extra_dims.get(pname)
                && !ds.is_empty()
                && let Some(bt) = imp_bt
            {
                let env = self.const_env();
                let array = self.ctx.resolve_dims(ds, false, &env);
                eff_ty = Some(FType { base: bt, array });
            }
            if let Some(val) = record_f77_param(
                pname,
                span,
                raw,
                eff_ty.as_mut(),
                bs.typed_names.contains(pname),
                imp_bt,
                &mut bs.pending_f77,
                &self.ctx.types,
                &mut self.ctx.errors,
            ) {
                self.local_map.remove(pname);
                self.constants.insert(pname.clone(), val);
                if let Some(ty) = eff_ty {
                    self.var_types.insert(pname.clone(), ty);
                } else {
                    self.var_types.remove(pname);
                }
            } else {
                self.local_map.remove(pname);
                self.constants.remove(pname);
                if !bs.decl_types.contains_key(pname) {
                    self.var_types.remove(pname);
                }
            }
            bs.declared_params.insert(pname.clone());
            bs.evaluated_params.insert(pname.clone());
        }
    }

    fn block_type_decl(
        &mut self,
        bs: &mut BlockScope,
        decls: &[DeclStmt],
        ty: &TypeSpec,
        attrs: &[AttrSpec],
        entities: &[EntityDecl],
        span: Span,
    ) {
        let is_param = attrs.iter().any(|a| matches!(a, AttrSpec::Parameter));
        let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
        let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
        let is_save_attr = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
        let is_target_attr = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
        let is_ext_attr = attrs.iter().any(|a| matches!(a, AttrSpec::External));
        let is_intr_attr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
        if attrs.iter().any(|a| {
            matches!(
                a,
                AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
            )
        }) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                String::from("INTENT, OPTIONAL, and VALUE attributes are not allowed inside BLOCK"),
            ));
        }
        let bind_c = attrs.iter().find_map(|a| match a {
            AttrSpec::BindC(n) => Some(n.clone()),
            _ => None,
        });
        if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
            self.ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    span,
                                    String::from(
                                        "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                                    ),
                                ));
        }
        let base_dims: Vec<DimSpec> = attrs
            .iter()
            .find_map(|a| match a {
                AttrSpec::Dimension(ds) => Some(ds.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let type_char_len = match ty {
            TypeSpec::Character { len: Some(cl), .. } => Some(cl.clone()),
            _ => None,
        };
        let base_ty = self.resolve_type_spec_or(ty, span, BaseType::Real(self.ctx.opts.kinds.real));
        let a = TypeDeclAttrs {
            ty,
            is_param,
            is_alloc,
            is_ptr,
            is_save_attr,
            is_target_attr,
            is_ext_attr,
            is_intr_attr,
            bind_c,
            base_dims,
            type_char_len,
            base_ty,
        };
        for ent in entities {
            self.block_type_decl_entity(bs, decls, &a, ent);
        }
    }

    fn block_type_decl_entity(
        &mut self,
        bs: &mut BlockScope,
        decls: &[DeclStmt],
        a: &TypeDeclAttrs<'_>,
        ent: &EntityDecl,
    ) {
        let &TypeDeclAttrs {
            ty,
            is_param,
            is_alloc,
            is_ptr,
            is_save_attr,
            is_target_attr,
            is_ext_attr,
            is_intr_attr,
            ref bind_c,
            ref base_dims,
            base_ty,
            ..
        } = a;
        let is_dup = bs.vars.contains(&ent.name)
            || bs.decl_types.contains_key(&ent.name)
            || bs.type_names.contains(&ent.name)
            || ((is_param || !bs.f77_params.contains(&ent.name))
                && bs.evaluated_params.contains(&ent.name));
        if is_dup {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!("duplicate declaration for `{}`", ent.name),
            ));
            return;
        }
        let eff_alloc = is_alloc || bs.alloc_names.contains(&ent.name);
        let eff_ptr = is_ptr || bs.ptr_names.contains(&ent.name);
        let eff_ext = is_ext_attr || bs.ext_names.contains(&ent.name);
        let eff_intr = is_intr_attr || bs.intr_names.contains(&ent.name);
        self.shadow_block_name(
            bs,
            &ent.name,
            false,
            (eff_ext || eff_intr) && decls_have_generic_name(decls, &ent.name),
        );
        self.local_map.remove(&ent.name);
        self.constants.remove(&ent.name);
        self.var_types.remove(&ent.name);
        // DIMENSION-statement bounds are copied out of `bs`, which the helpers below mutate.
        let extra_dims: Vec<DimSpec>;
        let dims_slice: &[DimSpec] = if !ent.dims.is_empty() {
            &ent.dims
        } else if !base_dims.is_empty() {
            base_dims
        } else if let Some(ed) = bs.extra_dims.get(&ent.name) {
            extra_dims = ed.clone();
            &extra_dims
        } else {
            &[]
        };
        let eff = EntityAttrs {
            alloc: eff_alloc,
            ptr: eff_ptr,
            ext: eff_ext,
            intr: eff_intr,
        };
        if eff_ext || eff_intr {
            self.block_proc_type_entity(bs, a, ent, eff, dims_slice);
            return;
        }
        if bind_c.is_some() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                String::from("BIND(C) variable attribute is only allowed in a MODULE"),
            ));
        }
        let own_dims = if !ent.dims.is_empty() {
            ent.dims.as_slice()
        } else {
            base_dims.as_slice()
        };
        check_self_spec_refs(
            &ent.name,
            Some(ty),
            ent.char_len.as_ref(),
            own_dims,
            ent.span,
            &mut self.ctx.errors,
        );
        let (eb, array, cl_errs) = {
            let env = self.const_env();
            let mut cl_errs = Vec::new();
            let mut eb = base_ty;
            if let Some(cl) = &ent.char_len {
                eb = resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs);
            }
            let array = self
                .ctx
                .resolve_dims(dims_slice, eff_alloc || eff_ptr, &env);
            (eb, array, cl_errs)
        };
        self.ctx.errors.extend(cl_errs);
        let mut ftype = FType { base: eb, array };
        if is_param || bs.f77_params.contains(&ent.name) {
            if is_save_attr
                || bs.saved_names.contains(&ent.name)
                || is_target_attr
                || bs.target_names.contains(&ent.name)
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
                false,
                DeclRole::Parameter,
                ent.span,
                &mut self.ctx.errors,
            );
        } else {
            if eff_ptr && (is_target_attr || bs.target_names.contains(&ent.name)) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!(
                        "`{}` cannot have both POINTER and TARGET attributes",
                        ent.name
                    ),
                ));
            }
            bs.var_meta.push((
                ent.name.clone(),
                dims_slice.to_vec(),
                ent.init.is_some(),
                ent.span,
            ));
        }
        bs.decl_types.insert(ent.name.clone(), ftype.clone());
        self.var_types.insert(ent.name.clone(), ftype.clone());
        if is_param || bs.f77_params.contains(&ent.name) {
            self.non_intr_entities.insert(ent.name.clone());
        } else if is_alloc || is_ptr || bs.seen_ptr_alloc.contains(&ent.name) {
            bs.seen_ptr_alloc.insert(ent.name.clone());
            self.const_ptr_alloc_vars.insert(ent.name.clone());
        }
        if is_param {
            bs.declared_params.insert(ent.name.clone());
            bs.evaluated_params.insert(ent.name.clone());
            let raw = {
                let env = self.const_env();
                match &ent.init {
                    Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                    Some(EntityInit::DataVals(dv)) => eval_data_vals_const(dv, &env),
                    _ => None,
                }
            };
            self.local_map.remove(&ent.name);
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
                    raw,
                    Some(&mut ftype),
                    None,
                    &self.ctx.types,
                    &mut self.ctx.errors,
                )
            {
                self.constants.insert(ent.name.clone(), coerced);
            }
            self.var_types.insert(ent.name.clone(), ftype);
        } else if bs.f77_params.contains(&ent.name) {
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
            self.local_map.remove(&ent.name);
            if let Some(coerced) = finalize_pending_f77_param(
                &ent.name,
                &mut ftype,
                &mut bs.pending_f77,
                &self.ctx.types,
                &mut self.ctx.errors,
            ) {
                self.constants.insert(ent.name.clone(), coerced);
            } else {
                self.constants.remove(&ent.name);
            }
            self.var_types.insert(ent.name.clone(), ftype);
        } else {
            self.block_var_entity(bs, a, ent, eff, ftype, dims_slice);
        }
    }

    /// Typed entity with the EXTERNAL or INTRINSIC attribute.
    fn block_proc_type_entity(
        &mut self,
        bs: &mut BlockScope,
        a: &TypeDeclAttrs<'_>,
        ent: &EntityDecl,
        eff: EntityAttrs,
        dims_slice: &[DimSpec],
    ) {
        let &TypeDeclAttrs {
            is_param,
            is_save_attr,
            is_target_attr,
            ref bind_c,
            base_ty,
            ..
        } = a;
        let EntityAttrs {
            alloc: eff_alloc,
            ptr: eff_ptr,
            ext: eff_ext,
            intr: eff_intr,
        } = eff;
        let mut cl_errs = Vec::new();
        let eb = {
            let env = self.const_env();
            if let Some(cl) = &ent.char_len {
                resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs)
            } else {
                base_ty
            }
        };
        self.ctx.errors.extend(cl_errs);
        if matches!(eb, BaseType::Character(CharLen::Deferred)) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!(
                    "EXTERNAL/INTRINSIC function `{}` cannot have deferred CHARACTER length",
                    ent.name
                ),
            ));
        }
        if bind_c.is_some() && !eff_ext {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                String::from("BIND(C) variable attribute is only allowed in a MODULE"),
            ));
        }
        if eff_ext && eff_intr {
            self.ctx.errors.push(FortranError::new(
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
            || bs.f77_params.contains(&ent.name)
            || is_save_attr
            || bs.saved_names.contains(&ent.name)
            || is_target_attr
            || bs.target_names.contains(&ent.name)
            || ent.init.is_some()
        {
            self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ent.span,
                                            format!(
                                                "EXTERNAL/INTRINSIC procedure `{}` cannot have array, ALLOCATABLE, POINTER, PARAMETER, SAVE, TARGET, or initializer attributes",
                                                ent.name
                                            ),
                                        ));
        }
        bs.proc_names.insert(ent.name.clone());
        let ft = FType::scalar(eb);
        self.var_types.insert(ent.name.clone(), ft.clone());
        bs.decl_types.insert(ent.name.clone(), ft.clone());
        if eff_ext {
            self.external_names
                .insert(ent.name.clone(), ExternalNameInfo::local(ent.name.clone()));
            if bind_c.is_some() {
                let norm_bind_c = validate_bind_c_name(bind_c, ent.span, &mut self.ctx.errors);
                if let Some(sig) =
                    bind_procedure_decl_sig(&ent.name, false, false, &norm_bind_c, None, Some(&ft))
                {
                    self.visible_procs.insert(ent.name.clone(), sig);
                }
            }
        }
        if eff_intr {
            self.intrinsic_names
                .insert(ent.name.clone(), ent.name.clone());
        }
    }

    /// Typed BLOCK variable: static when saved or constant-initialized, otherwise a stack
    /// local initialized on entry.
    fn block_var_entity(
        &mut self,
        bs: &mut BlockScope,
        a: &TypeDeclAttrs<'_>,
        ent: &EntityDecl,
        eff: EntityAttrs,
        ftype: FType,
        dims_slice: &[DimSpec],
    ) {
        let &TypeDeclAttrs {
            is_save_attr,
            ref type_char_len,
            ..
        } = a;
        let EntityAttrs {
            alloc: eff_alloc,
            ptr: eff_ptr,
            ..
        } = eff;
        let eb = ftype.base;
        bs.vars.insert(ent.name.clone());
        self.non_intr_entities.insert(ent.name.clone());
        let mut init_errs = Vec::new();
        let valid_init = ent.init.as_ref().filter(|init| {
            check_entity_init_valid(
                &ent.name,
                ent.span,
                init,
                eff_alloc,
                eff_ptr,
                &mut init_errs,
            )
        });
        let raw_const_init = {
            let env = self.const_env();
            match valid_init {
                Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                Some(EntityInit::Pointer(e)) => is_null_ast_expr(e, &env).then_some(ConstVal::Null),
                Some(EntityInit::DataVals(dv)) => coerce_data_vals_init(dv, &ftype, &env),
                None => None,
            }
        };
        let const_init = match (valid_init, raw_const_init) {
            (Some(EntityInit::Value(e)), Some(cv)) => {
                let c = coerce_compact_entity_init(cv, &ftype, &self.ctx.types);
                if c.is_none() {
                    init_errs.push(FortranError::new(
                        Phase::Sema,
                        e.span,
                        format!("incompatible initializer for `{}`", ent.name),
                    ));
                }
                c
            }
            (Some(EntityInit::DataVals(_)), None) => {
                init_errs.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!(
                        "invalid or non-constant DATA initializer for `{}`",
                        ent.name
                    ),
                ));
                None
            }
            (_, other) => other,
        };
        self.ctx.errors.extend(init_errs);
        bs.local_inits.insert(ent.name.clone(), const_init.clone());
        let has_static_save = is_save_attr
            || const_init.is_some()
            || matches!(valid_init, Some(EntityInit::Pointer(_)));
        if has_static_save {
            bs.save_attr_vars.insert(ent.name.clone());
        }
        // Block-local variable shadows any outer PARAMETER of the same name.
        self.constants.remove(&ent.name);
        // Only promote to static global if explicit SAVE or constant initializer
        // (F2008: explicit initialization in BLOCK implies SAVE; non-constant init
        // stays stack-allocated so runtime expression runs on entry).
        let use_static = (has_static_save || bs.save_all || bs.saved_names.contains(&ent.name))
            && ftype
                .array
                .as_ref()
                .is_none_or(|a| a.const_len().is_some() || a.uses_descriptor())
            && !matches!(eb, BaseType::Character(CharLen::Dynamic | CharLen::Assumed));
        if use_static {
            let (gid, lid) =
                self.register_block_static_local(bs, &ent.name, &ftype, eff_alloc, eff_ptr);
            let has_const = const_init.is_some();
            self.ctx.globals[gid.0 as usize].init_bytes = init_bytes_or_default(
                const_init.as_ref(),
                &ftype,
                eff_alloc || eff_ptr,
                &self.ctx.types,
            );
            self.local_map.insert(ent.name.clone(), lid);
            self.var_types.insert(ent.name.clone(), ftype.clone());
            // Defer non-constant / pointer initializers until all BLOCK
            // declarations are registered so forward targets resolve locally.
            if !has_const && let Some(init) = valid_init {
                bs.pending_inits.push((
                    lid,
                    ent.name.clone(),
                    ftype.clone(),
                    init.clone(),
                    true,
                    ent.span,
                ));
            }
        } else {
            let has_explicit_init = matches!(
                valid_init,
                Some(EntityInit::Value(_) | EntityInit::Pointer(_))
            ) || const_init.is_some();
            let eff_cl = ent.char_len.as_ref().or(type_char_len.as_ref()).cloned();
            let lid = self.register_block_stack_local(
                bs,
                BlockStackLocal {
                    name: &ent.name,
                    ty: &ftype,
                    alloc: eff_alloc,
                    ptr: eff_ptr,
                    dims: dims_slice.to_vec(),
                    char_len: eff_cl,
                    default_init: !has_explicit_init,
                    span: ent.span,
                },
            );
            self.local_map.insert(ent.name.clone(), lid);
            self.var_types.insert(ent.name.clone(), ftype.clone());
            if let Some(init @ (EntityInit::Value(_) | EntityInit::Pointer(_))) = valid_init {
                bs.pending_inits.push((
                    lid,
                    ent.name.clone(),
                    ftype.clone(),
                    init.clone(),
                    false,
                    ent.span,
                ));
            } else if let Some(cv) = const_init {
                let coerced = coerce_datavals_const(cv, &ftype, &self.ctx.types);
                let rhs_ty = coerced.ftype();
                bs.init_stmts.push((
                    Some(lid),
                    HirStmt {
                        label: None,
                        kind: HirStmtKind::Assign {
                            lhs: HirExpr::new(ftype.clone(), HirExprKind::Local(lid), ent.span),
                            rhs: HirExpr::new(rhs_ty, HirExprKind::Const(coerced), ent.span),
                        },
                        span: ent.span,
                    },
                ));
            }
        }
    }

    /// EXTERNAL (`external`) or INTRINSIC statement in a BLOCK.
    fn block_ext_or_intr_stmt(
        &mut self,
        bs: &mut BlockScope,
        decls: &[DeclStmt],
        names: &[String],
        span: Span,
        external: bool,
    ) {
        for n in names {
            let other_attr = if external {
                bs.intr_names.contains(n)
            } else {
                bs.ext_names.contains(n)
            };
            if other_attr {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{n}` cannot have both EXTERNAL and INTRINSIC attributes"),
                ));
                bs.proc_names.insert(n.clone());
                continue;
            }
            if bs.declares_non_proc(n) {
                let msg = if external {
                    format!(
                        "EXTERNAL procedure `{n}` cannot be an array, ALLOCATABLE, POINTER, PARAMETER, or variable"
                    )
                } else {
                    format!("INTRINSIC procedure `{n}` conflicts with local entity in BLOCK")
                };
                self.ctx
                    .errors
                    .push(FortranError::new(Phase::Sema, span, msg));
                bs.proc_names.insert(n.clone());
                continue;
            }
            if !bs.proc_names.contains(n) {
                self.shadow_block_name(bs, n, false, decls_have_generic_name(decls, n));
                self.var_types.remove(n);
            }
            self.local_map.remove(n);
            self.constants.remove(n);
            bs.proc_names.insert(n.clone());
            if external {
                self.external_names
                    .insert(n.clone(), ExternalNameInfo::local(n.clone()));
            } else {
                self.intrinsic_names.insert(n.clone(), n.clone());
            }
        }
    }

    /// Pass A: computes the signatures of the BLOCK's INTERFACE bodies, one list per
    /// declaration.
    fn block_interface_bodies(
        &mut self,
        bs: &mut BlockScope,
        decls: &[DeclStmt],
    ) -> Vec<Vec<ModuleProcSig>> {
        let block_iface_hints = collect_scope_proc_hints(
            &self.visible_procs,
            decls,
            &bs.ptr_names,
            &BTreeSet::new(),
            true,
            &BTreeSet::new(),
        );
        let mut block_iface_body_sigs: Vec<Vec<ModuleProcSig>> = Vec::new();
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
                    if !bs.seen_iface_bodies.insert(sub.name.clone())
                        || bs.vars.contains(&sub.name)
                        || bs.evaluated_params.contains(&sub.name)
                        || bs.f77_params.contains(&sub.name)
                        || bs.type_names.contains(&sub.name)
                        || bs.ext_names.contains(&sub.name)
                        || bs.intr_names.contains(&sub.name)
                        || bs.attr_shadowed.contains(&sub.name)
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            sub.span,
                            format!(
                                "INTERFACE body `{}` conflicts with local entity in BLOCK",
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
                        Some(&block_iface_hints),
                        None,
                        None,
                        false,
                        true,
                        &link,
                    );
                    sig.is_abstract = ib.is_abstract;
                    self.shadow_block_name(
                        bs,
                        &sub.name,
                        false,
                        !ib.is_abstract && decls_have_generic_name(decls, &sub.name),
                    );
                    self.local_map.remove(&sub.name);
                    self.constants.remove(&sub.name);
                    self.var_types.remove(&sub.name);
                    bs.proc_names.insert(sub.name.clone());
                    self.visible_procs.insert(sub.name.clone(), sig.clone());
                    body_sigs.push(sig);
                }
            }
            block_iface_body_sigs.push(body_sigs);
        }
        block_iface_body_sigs
    }

    /// Pass B: a `PROCEDURE(...)` declaration statement.
    fn block_procedure_stmt(&mut self, bs: &mut BlockScope, decls: &[DeclStmt], d: &DeclStmt) {
        let DeclStmt::Procedure {
            interface,
            ret_type,
            attrs,
            entities,
            span: pspan,
        } = d
        else {
            return;
        };
        let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
        let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
        let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
        let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
        let has_attr_dim = attrs.iter().any(|a| matches!(a, AttrSpec::Dimension(_)));
        if attrs.iter().any(|a| {
            matches!(
                a,
                AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
            )
        }) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                *pspan,
                String::from("INTENT, OPTIONAL, and VALUE attributes are not allowed inside BLOCK"),
            ));
        }
        let bind_c = attrs.iter().find_map(|a| match a {
            AttrSpec::BindC(n) => Some(n.clone()),
            _ => None,
        });
        if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *pspan,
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
            *pspan,
        );
        for ent in entities {
            let eff_ptr = is_ptr || bs.ptr_names.contains(&ent.name);
            let eff_alloc = is_alloc || bs.alloc_names.contains(&ent.name);
            let has_dims =
                has_attr_dim || !ent.dims.is_empty() || bs.extra_dims.contains_key(&ent.name);
            if eff_alloc || has_dims {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!("PROCEDURE `{}` cannot be an array or ALLOCATABLE", ent.name),
                ));
            }
            let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut self.ctx.errors);
            let registered = if eff_ptr {
                self.block_proc_pointer_entity(bs, ent, is_save, is_target, bind_c.is_some())
            } else {
                self.block_non_pointer_proc_entity(bs, decls, ent, is_save, is_target)
            };
            if !registered {
                continue;
            }
            if eff_ptr && iface_sig.as_ref().is_some_and(|s| s.is_elemental) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!(
                        "procedure pointer `{}` cannot have an ELEMENTAL interface",
                        ent.name
                    ),
                ));
            }
            if let Some(sig) = bind_procedure_decl_sig(
                &ent.name,
                eff_ptr,
                eff_ptr,
                &norm_bind_c,
                iface_sig.as_ref(),
                explicit_ret.as_ref(),
            ) {
                self.visible_procs.insert(ent.name.clone(), sig);
            }
        }
    }

    /// Procedure pointer entity of a BLOCK `PROCEDURE` statement; `false` when rejected.
    fn block_proc_pointer_entity(
        &mut self,
        bs: &mut BlockScope,
        ent: &EntityDecl,
        is_save: bool,
        is_target: bool,
        has_bind_c: bool,
    ) -> bool {
        if is_target || bs.target_names.contains(&ent.name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!(
                    "`{}` cannot have both POINTER and TARGET attributes",
                    ent.name
                ),
            ));
        }
        if bs.ext_names.contains(&ent.name) || bs.intr_names.contains(&ent.name) {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!(
                    "EXTERNAL/INTRINSIC procedure `{}` cannot have POINTER attribute",
                    ent.name
                ),
            ));
            return false;
        }
        if has_bind_c {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!(
                    "BIND(C) on local PROCEDURE pointer `{}` is only allowed in a MODULE",
                    ent.name
                ),
            ));
        }
        if bs.vars.contains(&ent.name)
            || bs.decl_types.contains_key(&ent.name)
            || bs.type_names.contains(&ent.name)
            || bs.evaluated_params.contains(&ent.name)
            || bs.f77_params.contains(&ent.name)
            || bs.non_ptr_procs.contains(&ent.name)
            || bs.seen_iface_bodies.contains(&ent.name)
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!("duplicate declaration for `{}`", ent.name),
            ));
            return false;
        }
        self.shadow_block_name(bs, &ent.name, false, false);
        self.constants.remove(&ent.name);
        bs.vars.insert(ent.name.clone());
        self.non_intr_entities.insert(ent.name.clone());
        let ftype = FType::scalar(BaseType::Procedure);
        let is_static =
            bs.save_all || is_save || bs.saved_names.contains(&ent.name) || ent.init.is_some();
        let lid = if is_static {
            let (gid, lid) = self.register_block_static_local(bs, &ent.name, &ftype, false, true);
            self.ctx.globals[gid.0 as usize].init_bytes = Some(alloc::vec![0u8; 8]);
            lid
        } else {
            self.register_block_stack_local(
                bs,
                BlockStackLocal {
                    name: &ent.name,
                    ty: &ftype,
                    alloc: false,
                    ptr: true,
                    dims: Vec::new(),
                    char_len: None,
                    default_init: false,
                    span: ent.span,
                },
            )
        };
        self.local_map.insert(ent.name.clone(), lid);
        self.var_types.insert(ent.name.clone(), ftype.clone());
        bs.decl_types.insert(ent.name.clone(), ftype.clone());
        self.const_ptr_alloc_vars.insert(ent.name.clone());
        if let Some(init) = &ent.init {
            if !matches!(init, EntityInit::Pointer(_)) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    ent.span,
                    format!(
                        "PROCEDURE `{}` initializer requires POINTER attribute and `=>` syntax",
                        ent.name
                    ),
                ));
            } else {
                bs.pending_inits.push((
                    lid,
                    ent.name.clone(),
                    ftype,
                    init.clone(),
                    is_static,
                    ent.span,
                ));
            }
        }
        true
    }

    /// Non-pointer entity of a BLOCK `PROCEDURE` statement; `false` when rejected.
    fn block_non_pointer_proc_entity(
        &mut self,
        bs: &mut BlockScope,
        decls: &[DeclStmt],
        ent: &EntityDecl,
        is_save: bool,
        is_target: bool,
    ) -> bool {
        if ent.init.is_some() {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!(
                    "PROCEDURE `{}` initializer requires POINTER attribute and `=>` syntax",
                    ent.name
                ),
            ));
        }
        if is_save
            || bs.saved_names.contains(&ent.name)
            || is_target
            || bs.target_names.contains(&ent.name)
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
        if bs.ext_names.contains(&ent.name)
            || bs.intr_names.contains(&ent.name)
            || bs.vars.contains(&ent.name)
            || bs.decl_types.contains_key(&ent.name)
            || bs.evaluated_params.contains(&ent.name)
            || bs.f77_params.contains(&ent.name)
            || bs.type_names.contains(&ent.name)
            || bs.seen_iface_bodies.contains(&ent.name)
            || !bs.non_ptr_procs.insert(ent.name.clone())
        {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                ent.span,
                format!(
                    "duplicate or conflicting PROCEDURE declaration for `{}`",
                    ent.name
                ),
            ));
            return false;
        }
        self.shadow_block_name(
            bs,
            &ent.name,
            false,
            decls_have_generic_name(decls, &ent.name),
        );
        self.local_map.remove(&ent.name);
        self.constants.remove(&ent.name);
        self.var_types.remove(&ent.name);
        bs.proc_names.insert(ent.name.clone());
        self.external_names
            .insert(ent.name.clone(), ExternalNameInfo::local(ent.name.clone()));
        true
    }

    /// Pass C: generic, operator, and assignment INTERFACE blocks.
    fn block_generic_interfaces(
        &mut self,
        bs: &mut BlockScope,
        decls: &[DeclStmt],
        block_iface_body_sigs: Vec<Vec<ModuleProcSig>>,
    ) {
        for (d, body_sigs) in decls.iter().zip(block_iface_body_sigs) {
            if let DeclStmt::Interface(ib) = d {
                let mut m_errs = Vec::new();
                let members = collect_interface_members(
                    ib,
                    body_sigs,
                    &self.visible_procs,
                    |mp| {
                        bs.ptr_names.contains(mp)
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
                            let collides_block_abs =
                                self.visible_procs.get(gname).is_some_and(|p| p.is_abstract)
                                    && bs.seen_iface_bodies.contains(gname);
                            if bs.vars.contains(gname)
                                || collides_block_abs
                                || bs.evaluated_params.contains(gname)
                                || bs.f77_params.contains(gname)
                                || bs.attr_shadowed.contains(gname)
                            {
                                self.ctx.errors.push(FortranError::new(
                                            Phase::Sema,
                                            ib.span,
                                            format!(
                                                "generic INTERFACE `{gname}` conflicts with local entity or ABSTRACT INTERFACE in BLOCK"
                                            ),
                                        ));
                                continue;
                            }
                            self.save_block_shadow(bs, gname);
                            self.local_map.remove(gname);
                            self.constants.remove(gname);
                            self.mod_vars.remove(gname);
                            self.var_types.remove(gname);
                            self.stmt_funcs.remove(gname);
                            self.shadowed_host_names.insert(gname.clone());
                            bs.generic_names.insert(gname.clone());
                            let entry = self.generics.entry(gname.clone()).or_default();
                            entry.splice(0..0, members);
                        }
                        GenericSpec::Operator(op) => {
                            let valid =
                                filter_operator_members(op, members, ib.span, &mut self.ctx.errors);
                            if !valid.is_empty() {
                                if bs.saved_operators.is_none() {
                                    bs.saved_operators = Some(self.operators.clone());
                                }
                                let entry = self.operators.entry(op.clone()).or_default();
                                entry.splice(0..0, valid);
                            }
                        }
                        GenericSpec::Assignment => {
                            let valid =
                                filter_assignment_members(members, ib.span, &mut self.ctx.errors);
                            if !valid.is_empty() {
                                if bs.saved_assignments.is_none() {
                                    bs.saved_assignments = Some(self.assignments.clone());
                                }
                                self.assignments.splice(0..0, valid);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Storage and initializer checks of the BLOCK's typed variables.
    fn block_check_var_storage(&mut self, bs: &mut BlockScope) {
        for (vname, raw_ds, has_init, vspan) in core::mem::take(&mut bs.var_meta) {
            if let Some(&lid) = self.local_map.get(&vname) {
                let loc_ty = self.locals[lid.0 as usize].ty.clone();
                let loc_alloc = self.locals[lid.0 as usize].is_allocatable;
                let loc_ptr = self.locals[lid.0 as usize].is_pointer;
                validate_decl_storage_type(
                    &vname,
                    &loc_ty,
                    &raw_ds,
                    loc_alloc,
                    loc_ptr,
                    false,
                    DeclRole::LocalVar,
                    vspan,
                    &mut self.ctx.errors,
                );
                if has_init
                    && !loc_alloc
                    && !loc_ptr
                    && (matches!(loc_ty.base, BaseType::Character(CharLen::Dynamic))
                        || loc_ty
                            .array
                            .as_ref()
                            .is_some_and(|a| a.const_len().is_none()))
                {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        vspan,
                        format!("automatic object `{vname}` cannot have an explicit initializer"),
                    ));
                } else if let Some(Some(ConstVal::Array { elems, .. })) = bs.local_inits.get(&vname)
                    && let Some(expected_len) = loc_ty.array.as_ref().and_then(ArrayType::const_len)
                    && elems.len() != expected_len
                {
                    self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                vspan,
                                format!(
                                    "initializer element count ({}) does not match array `{vname}` size ({expected_len})",
                                    elems.len()
                                ),
                            ));
                }
            }
        }
    }

    fn block_attr_only_vars(&mut self, bs: &mut BlockScope, span: Span) {
        let mut attr_only_names: BTreeSet<String> = BTreeSet::new();
        for n in bs
            .extra_dims
            .keys()
            .chain(bs.alloc_names.iter())
            .chain(bs.ptr_names.iter())
            .chain(bs.target_names.iter())
            .chain(bs.saved_names.iter())
        {
            if !bs.decl_types.contains_key(n)
                && !bs.f77_params.contains(n)
                && !bs.proc_names.contains(n)
                && !bs.type_names.contains(n)
            {
                attr_only_names.insert(n.clone());
            }
        }
        for name in attr_only_names {
            self.shadow_block_name(bs, &name, false, false);
            self.constants.remove(&name);
            self.non_intr_entities.insert(name.clone());
            let eff_alloc = bs.alloc_names.contains(&name);
            let eff_ptr = bs.ptr_names.contains(&name);
            if eff_alloc || eff_ptr {
                self.const_ptr_alloc_vars.insert(name.clone());
            }
            if eff_ptr && bs.target_names.contains(&name) {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("`{name}` cannot have both POINTER and TARGET attributes"),
                ));
            }
            let eb = match implicit_type_of(&self.implicit, &name) {
                Some(bt) => bt,
                None => {
                    self.ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("undeclared variable `{name}` (IMPLICIT NONE)"),
                    ));
                    BaseType::Real(self.ctx.opts.kinds.real)
                }
            };
            let dims_vec = bs.extra_dims.get(&name).cloned().unwrap_or_default();
            let env = self.const_env();
            let array = self.ctx.resolve_dims(&dims_vec, eff_alloc || eff_ptr, &env);
            let ftype = FType { base: eb, array };
            validate_decl_storage_type(
                &name,
                &ftype,
                &dims_vec,
                eff_alloc,
                eff_ptr,
                false,
                DeclRole::LocalVar,
                span,
                &mut self.ctx.errors,
            );
            bs.decl_types.insert(name.clone(), ftype.clone());
            let is_save = bs.save_all || bs.saved_names.contains(&name);
            let use_static = is_save
                && ftype
                    .array
                    .as_ref()
                    .is_none_or(|a| a.const_len().is_some() || a.uses_descriptor())
                && !matches!(eb, BaseType::Character(CharLen::Dynamic | CharLen::Assumed));
            let lid = if use_static {
                let (gid, lid) =
                    self.register_block_static_local(bs, &name, &ftype, eff_alloc, eff_ptr);
                if !eff_alloc && !eff_ptr {
                    self.ctx.globals[gid.0 as usize].init_bytes =
                        default_init_bytes_for_type(&ftype, &self.ctx.types);
                }
                lid
            } else {
                self.register_block_stack_local(
                    bs,
                    BlockStackLocal {
                        name: &name,
                        ty: &ftype,
                        alloc: eff_alloc,
                        ptr: eff_ptr,
                        dims: dims_vec,
                        char_len: None,
                        default_init: true,
                        span,
                    },
                )
            };
            self.local_map.insert(name.clone(), lid);
            self.var_types.insert(name, ftype);
        }
    }

    /// Lowers the deferred entity initializers once every BLOCK declaration is registered.
    fn block_lower_pending_inits(&mut self, bs: &mut BlockScope) {
        for (lid, vname, ftype, init, is_static, ispan) in core::mem::take(&mut bs.pending_inits) {
            let init_stmt_opt = match &init {
                EntityInit::Pointer(e) => {
                    let rhs = self.lower_pointer_rhs(ftype.base, e);
                    if is_null_intrinsic(&rhs) && !is_moldless_null_intrinsic(&rhs) {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            String::from("NULL() in pointer initializer cannot have MOLD argument"),
                        ));
                    }
                    let lhs = HirExpr::new(ftype, HirExprKind::Local(lid), ispan);
                    self.check_pointer_assign_compat(
                        &lhs,
                        &rhs,
                        expr_has_paren_in_designator(e),
                        ispan,
                    );
                    Some(HirStmt {
                        label: None,
                        kind: HirStmtKind::PointerAssign { lhs, rhs },
                        span: ispan,
                    })
                }
                EntityInit::Value(e) => {
                    let he = self.lower_expr(e);
                    self.reject_assumed_size(&he, "variable initializer");
                    if is_null_intrinsic(&he)
                        || !const_base_assignable(he.ty.base, ftype.base, &self.ctx.types)
                        || (he.ty.is_array() && he.ty.rank() != ftype.rank())
                    {
                        self.ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            e.span,
                            format!("incompatible initializer for `{vname}`"),
                        ));
                    }
                    let rhs = if (ftype.base.is_numeric() && he.ty.base.is_numeric())
                        || (ftype.base.is_logical() && he.ty.base.is_logical())
                    {
                        Self::coerce_expr_base(he, ftype.base)
                    } else {
                        he
                    };
                    Some(HirStmt {
                        label: None,
                        kind: HirStmtKind::Assign {
                            lhs: HirExpr::new(ftype, HirExprKind::Local(lid), ispan),
                            rhs,
                        },
                        span: ispan,
                    })
                }
                _ => None,
            };
            if let Some(init_stmt) = init_stmt_opt {
                let stmt = if is_static {
                    let tag = bs.mangled(&vname);
                    self.emit_once_guarded_init(&tag, init_stmt, ispan)
                } else {
                    init_stmt
                };
                bs.init_stmts.push((None, stmt));
            }
        }
    }

    /// DATA statements of the specification part and the body.
    fn block_data_stmts(&mut self, bs: &mut BlockScope, decls: &[DeclStmt], body: &[Stmt]) {
        let mut block_data_groups: Vec<(&DataGroup, bool)> = Vec::new();
        for d in decls {
            if let DeclStmt::Data { groups, .. } = d {
                for g in groups {
                    block_data_groups.push((g, false));
                }
            }
        }
        let mut block_body_data: Vec<&DataGroup> = Vec::new();
        collect_body_data(body, &mut block_body_data);
        for g in block_body_data {
            block_data_groups.push((g, true));
        }
        let mut block_data_names = BTreeSet::new();
        for (grp, _) in &block_data_groups {
            collect_data_target_names(&grp.targets, &mut block_data_names);
        }
        for dname in block_data_names {
            if !bs.decl_types.contains_key(&dname)
                && !bs.f77_params.contains(&dname)
                && !bs.type_names.contains(&dname)
                && !bs.proc_names.contains(&dname)
                && !bs.generic_names.contains(&dname)
            {
                self.shadow_block_name(bs, &dname, false, false);
                self.local_map.remove(&dname);
                self.var_types.remove(&dname);
                self.constants.remove(&dname);
                self.non_intr_entities.insert(dname);
            }
        }
        for (grp, from_body) in block_data_groups {
            let mut dv_errs = Vec::new();
            let expanded = {
                let env = self.const_env();
                expand_data_vals(&grp.values, &env, &mut dv_errs)
            };
            self.ctx.errors.extend(dv_errs);
            let mut vi = 0usize;
            for tgt in &grp.targets {
                self.apply_data_target(
                    tgt,
                    &expanded,
                    &mut vi,
                    &bs.decl_types,
                    &bs.alloc_names,
                    &bs.ptr_names,
                    &bs.type_names,
                    from_body,
                    true,
                );
            }
        }
    }

    /// Restores the bindings and name sets the BLOCK shadowed.
    fn close_block_scope(&mut self, bs: BlockScope) {
        self.restore_shadowed_names(bs.shadowed);
        for (name, prev) in bs.shadowed_extra {
            match prev.derived_id {
                Some(did) => {
                    self.derived_map.insert(name.clone(), did);
                }
                None => {
                    self.derived_map.remove(&name);
                }
            }
            match prev.generics {
                Some(g) => {
                    self.generics.insert(name.clone(), g);
                }
                None => {
                    self.generics.remove(&name);
                }
            }
            match prev.mod_var {
                Some(mv) => {
                    self.mod_vars.insert(name.clone(), mv);
                }
                None => {
                    self.mod_vars.remove(&name);
                }
            }
            match prev.visible_proc {
                Some(vp) => {
                    self.visible_procs.insert(name.clone(), vp);
                }
                None => {
                    self.visible_procs.remove(&name);
                }
            }
            match prev.stmt_func {
                Some(sf) => {
                    self.stmt_funcs.insert(name.clone(), sf);
                }
                None => {
                    self.stmt_funcs.remove(&name);
                }
            }
            match prev.dim_specs {
                Some(ds) => {
                    self.dim_specs_map.insert(name.clone(), ds);
                }
                None => {
                    self.dim_specs_map.remove(&name);
                }
            }
            if let Some(target) = prev.prev_external {
                self.external_names.insert(name.clone(), target);
            } else {
                self.external_names.remove(&name);
            }
            if let Some(target) = prev.prev_intrinsic {
                self.intrinsic_names.insert(name.clone(), target);
            } else {
                self.intrinsic_names.remove(&name);
            }
            if prev.was_non_intr_entity {
                self.non_intr_entities.insert(name.clone());
            } else {
                self.non_intr_entities.remove(&name);
            }
            if !prev.was_shadowed_host {
                self.shadowed_host_names.remove(&name);
            }
        }
        if let Some(ops) = bs.saved_operators {
            self.operators = ops;
        }
        if let Some(asgs) = bs.saved_assignments {
            self.assignments = asgs;
        }
        self.const_extra_non_intr = bs.saved_const_extra_non_intr;
        self.const_extra_intr = bs.saved_const_extra_intr;
        self.const_non_var_names = bs.saved_const_non_var_names;
        self.const_ptr_alloc_vars = bs.saved_const_ptr_alloc_vars;
    }
}
