//! Multi-module Fortran 90/77 semantic analyzer.
//!
//! Orders modules topologically by `USE` dependencies, provides built-in
//! `ISO_FORTRAN_ENV` and `ISO_C_BINDING` modules, resolves types, constants,
//! `COMMON` / `EQUIVALENCE` / `DATA` storage, generic `INTERFACE` overloads,
//! statement functions, and produces [`HirProgram`] plus exported [`ModuleInterface`]s.

pub(crate) mod body;
mod builtins;
pub(crate) mod const_eval;
mod data_init;
mod decl_rules;
pub(crate) mod format;
pub(crate) mod intrinsics;
mod module_spec;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;

use super::ast::*;
use super::diag::{FortranError, Phase};
use super::hir::*;
use super::kinds::Kinds;
use super::types::*;

use self::body::ProcAnalyzer;
use self::const_eval::{ConstEnv, ConstProcScope, eval_const_expr, resolve_type_spec_in_env};
use self::module_spec::analyze_module_spec;

pub(crate) use self::data_init::{
    ExpandedDataVal, StaticWriteMode, apply_data_target_with, coerce_compact_entity_init,
    coerce_data_vals_init, coerce_datavals_const, const_base_assignable, default_const_for_type,
    default_init_bytes_for_type, eval_data_vals_const, eval_equiv_offset, expand_data_vals,
    expanded_default_const_for_type, finalize_parameter_const, finalize_pending_f77_param,
    init_bytes_or_default, merge_common_init_bytes, record_f77_param, solve_equiv_components,
    try_coerce_const_val, try_coerce_scalar_const, validate_data_scalar_val,
    write_const_to_common_in, write_const_to_global_in, zero_const_for_type,
};
pub(crate) use self::decl_rules::{
    DeclRole, apply_implicit_rules, assignment_sig_valid, bind_procedure_decl_sig,
    check_derived_group_layout, check_entity_init_valid, collect_attr_decls,
    collect_interface_members, collect_typed_decl_names, decls_have_generic_name,
    external_link_name, filter_assignment_members, filter_operator_members, is_null_ast_expr,
    operator_sig_valid, populate_derived_type, resolve_entity_char_len, resolve_procedure_decl_sig,
    shared_names, validate_bind_c_name, validate_decl_storage_type, validate_storage_assoc_var,
};
pub(crate) use self::module_spec::{compute_use_clear_mask, visit_use_imports};

/// Maximum size in bytes permitted for any single static/stack Fortran object or COMMON block.
pub(crate) const MAX_STATIC_OBJECT_BYTES: u64 = 256 * 1024 * 1024;
pub(crate) const MAX_CONST_CHAR_LEN: usize = 1_048_576;
pub(crate) const ASSIGN_ACCESS_KEY: &str = "\0assign";

pub(crate) fn op_access_key(op: &str) -> String {
    format!("\0op:{op}")
}

/// One parsed Fortran source unit fed to semantic analysis.
#[derive(Debug, Clone)]
pub struct SourceUnit {
    pub file_name: String,
    /// When true (separate `-c` compilation), definitions in this unit are imported as
    /// external symbols rather than emitted locally.
    pub external_only: bool,
    pub file: SourceFile,
}

/// Semantic analysis options.
#[derive(Debug, Clone)]
pub struct SemaOptions {
    pub target: Target,
    pub kinds: Kinds,
    pub implicit_none: bool,
    /// External module interfaces loaded from `.mod` files on disk (for separate `-c` builds).
    pub external_modules: Vec<ModuleInterface>,
}

impl Default for SemaOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            kinds: Kinds::default(),
            implicit_none: false,
            external_modules: Vec::new(),
        }
    }
}

/// Exported procedure signature stored in a [`ModuleInterface`].
#[derive(Debug, Clone)]
pub struct ModuleProcSig {
    pub name: String,
    pub link_name: String,
    pub kind: SubprogramKind,
    pub result_name: Option<String>,
    pub ret_type: FType,
    pub params: Vec<ParamSig>,
    pub is_elemental: bool,
    pub bind_c: bool,
    pub has_explicit_interface: bool,
    pub is_same_file_implicit: bool,
    pub is_abstract: bool,
    pub is_separate_iface: bool,
    pub ret_is_pointer: bool,
    pub ret_is_allocatable: bool,
    pub proc_id: Option<ProcId>,
    pub param_dim_specs: BTreeMap<String, Vec<DimSpec>>,
    pub param_char_lens: BTreeMap<String, CharLenSpec>,
}

/// Exported module variable metadata stored in a [`ModuleInterface`].
#[derive(Debug, Clone)]
pub struct ModuleVarSig {
    pub name: String,
    pub link_name: String,
    pub ty: FType,
    pub is_allocatable: bool,
    pub is_pointer: bool,
    /// As `HirLocal::is_shared`.
    pub is_shared: bool,
    pub global_id: Option<GlobalId>,
    pub common_alias: Option<(Option<String>, u64)>,
}

/// Metadata for an `EXTERNAL` or bare `PROCEDURE()` name in a module or procedure scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalNameInfo {
    /// Canonical external target name (preserved across `USE` renaming chains).
    pub target: String,
    /// Implicit return type fixed by the defining scope's `IMPLICIT` rules (when untyped).
    pub implicit_ret: Option<BaseType>,
    /// True when `implicit_ret` is fixed by an enclosing/imported scope rather than local `IMPLICIT` rules.
    pub fixed_implicit: bool,
}

impl ExternalNameInfo {
    pub fn local(target: String) -> Self {
        Self {
            target,
            implicit_ret: None,
            fixed_implicit: false,
        }
    }

    pub fn fixed(target: String, implicit_ret: Option<BaseType>) -> Self {
        Self {
            target,
            implicit_ret,
            fixed_implicit: true,
        }
    }
}

/// Exported interface of one Fortran `MODULE` (used both in-memory and for `.mod` files).
#[derive(Debug, Clone, Default)]
pub struct ModuleInterface {
    pub name: String,
    pub constants: BTreeMap<String, ConstVal>,
    pub derived_types: BTreeMap<String, DerivedType>,
    pub vars: BTreeMap<String, ModuleVarSig>,
    pub procs: BTreeMap<String, ModuleProcSig>,
    /// Generic interface name -> list of specific procedure names (in this module or imported).
    pub generics: BTreeMap<String, Vec<ModuleProcSig>>,
    /// Defined operator (`+`, `.cross.`, ...) -> specific procedures.
    pub operators: BTreeMap<String, Vec<ModuleProcSig>>,
    /// Defined assignment (`=`) -> specific subroutines.
    pub assignments: Vec<ModuleProcSig>,
    /// Public visibility defaults / explicit visibility.
    pub private_names: BTreeSet<String>,
    /// Standalone `EXTERNAL` or bare `PROCEDURE()` names (local -> target & implicit type).
    pub external_names: BTreeMap<String, ExternalNameInfo>,
    /// Standalone `INTRINSIC` names (local -> canonical intrinsic name).
    pub intrinsic_names: BTreeMap<String, String>,
    /// Enclosing module `IMPLICIT` rules inherited by module procedures (empty = `IMPLICIT NONE`).
    pub implicit_rules: BTreeMap<u8, BaseType>,
}

/// Complete semantic analysis state shared across all program units.
pub(crate) struct SemaCtx {
    pub opts: SemaOptions,
    /// A VOLATILE declaration can affect other procedures through host
    /// association, COMMON and EQUIVALENCE. Until HIR tracks the individual
    /// objects, require the whole compilation to be free of such declarations.
    movable_slots: bool,
    pub types: TypeTable,
    pub commons: Vec<HirCommonBlock>,
    pub common_map: BTreeMap<String, CommonId>,
    pub globals: Vec<HirGlobal>,
    pub procs: Vec<HirProc>,
    pub extern_procs: Vec<HirExternProc>,
    pub extern_proc_map: BTreeMap<String, ExternProcId>,
    /// Top-level external procedure signatures defined in this compilation (keyed by lowercase name).
    pub defined_ext_procs: BTreeMap<String, ModuleProcSig>,
    /// All known module interfaces (built-in + external `.mod` + compiled in this invocation).
    pub modules: BTreeMap<String, ModuleInterface>,
    /// Modules defined locally in this compilation (to emit `.mod` files for).
    pub emitted_modules: Vec<String>,
    pub main_proc: Option<ProcId>,
    pub errors: Vec<FortranError>,
    /// The errors constant evaluation reports itself, moved to `errors` once per unit.
    pub const_errors: core::cell::RefCell<Vec<FortranError>>,
    pub next_anon_id: u32,
}

impl SemaCtx {
    fn new(opts: SemaOptions) -> Self {
        let target = opts.target;
        let mut ctx = Self {
            // Imported module variables have no volatility metadata.
            movable_slots: opts.external_modules.iter().all(|m| m.vars.is_empty()),
            opts,
            types: TypeTable::for_target(target),
            commons: Vec::new(),
            common_map: BTreeMap::new(),
            globals: Vec::new(),
            procs: Vec::new(),
            extern_procs: Vec::new(),
            extern_proc_map: BTreeMap::new(),
            defined_ext_procs: BTreeMap::new(),
            modules: BTreeMap::new(),
            emitted_modules: Vec::new(),
            main_proc: None,
            errors: Vec::new(),
            const_errors: core::cell::RefCell::new(Vec::new()),
            next_anon_id: 0,
        };
        ctx.register_builtin_modules();
        let ext_mods = ctx.opts.external_modules.clone();
        for m in ext_mods {
            ctx.import_external_module(m);
        }
        ctx
    }

    fn check_frame_decls(&mut self, decls: &[DeclStmt]) {
        for decl in decls {
            match decl {
                DeclStmt::TypeDecl { attrs, .. } | DeclStmt::Procedure { attrs, .. }
                    if attrs.iter().any(|a| matches!(a, AttrSpec::Volatile)) =>
                {
                    self.movable_slots = false;
                }
                DeclStmt::TypeDef(d) => self.check_frame_decls(&d.components),
                DeclStmt::Interface(i) => {
                    for p in &i.bodies {
                        self.check_frame_decls(&p.decls);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn const_env<'a>(
        &'a self,
        constants: &'a BTreeMap<String, ConstVal>,
        var_types: &'a BTreeMap<String, FType>,
        derived_map: &'a BTreeMap<String, DerivedId>,
    ) -> ConstEnv<'a> {
        ConstEnv {
            constants,
            loop_vars: None,
            var_types,
            derived_map,
            implicit: None,
            proc_scope: ConstProcScope::default(),
            types: &self.types,
            kinds: self.opts.kinds,
            const_errors: Some(&self.const_errors),
            step_budget: None,
            require_const: false,
        }
    }

    pub fn get_or_create_common(&mut self, name: Option<&str>) -> CommonId {
        let key = name.map(String::from).unwrap_or_default();
        if let Some(&id) = self.common_map.get(&key) {
            return id;
        }
        let id = CommonId(self.commons.len() as u32);
        let link_name = match name {
            Some(n) => format!("{n}_"),
            None => String::from("__BLNK__"),
        };
        self.commons.push(HirCommonBlock {
            id,
            name: name.map(String::from),
            link_name,
            size: 0,
            align: 8,
            init_bytes: None,
        });
        self.common_map.insert(key, id);
        id
    }

    pub fn get_or_create_extern_proc(
        &mut self,
        link_name: &str,
        ret_type: FType,
        has_explicit_interface: bool,
        ret_is_pointer: bool,
        ret_is_allocatable: bool,
    ) -> ExternProcId {
        if let Some(&id) = self.extern_proc_map.get(link_name) {
            let ep = &mut self.extern_procs[id.0 as usize];
            if has_explicit_interface && !ep.has_explicit_interface {
                ep.has_explicit_interface = true;
                ep.ret_type = ret_type;
                ep.ret_is_pointer = ret_is_pointer;
                ep.ret_is_allocatable = ret_is_allocatable;
            }
            return id;
        }
        let id = ExternProcId(self.extern_procs.len() as u32);
        self.extern_procs.push(HirExternProc {
            id,
            link_name: String::from(link_name),
            ret_type,
            has_explicit_interface,
            ret_is_pointer,
            ret_is_allocatable,
        });
        self.extern_proc_map.insert(String::from(link_name), id);
        id
    }

    pub fn alloc_proc_id(&mut self, proc: HirProc) -> ProcId {
        let id = ProcId(self.procs.len() as u32);
        self.procs.push(proc);
        self.procs[id.0 as usize].id = id;
        id
    }

    /// Resolve an AST [`TypeSpec`] to a scalar [`BaseType`].
    pub fn resolve_type_spec(
        &self,
        ts: &TypeSpec,
        env: &ConstEnv<'_>,
        span: super::span::Span,
    ) -> Result<BaseType, FortranError> {
        resolve_type_spec_in_env(ts, env, false, span)
    }

    /// Resolve AST [`DimSpec`]s to static [`ArrayType`].
    pub fn resolve_dims(
        &self,
        dims: &[DimSpec],
        is_alloc_or_ptr: bool,
        env: &ConstEnv<'_>,
    ) -> Option<ArrayType> {
        if dims.is_empty() {
            return None;
        }
        if dims.iter().any(|d| matches!(d, DimSpec::AssumedRank)) {
            return Some(ArrayType {
                kind: ArrayKind::AssumedRank,
                dims: Vec::new(),
            });
        }
        if is_alloc_or_ptr {
            return Some(ArrayType {
                kind: ArrayKind::Deferred,
                dims: alloc::vec![StaticDim::Deferred { lower_const: None }; dims.len()],
            });
        }
        let mut sdims = Vec::with_capacity(dims.len());
        let mut has_assumed_size = false;
        let mut has_deferred = false;
        for d in dims {
            match d {
                DimSpec::Explicit { lower, upper } => {
                    let lo = match lower {
                        Some(le) => eval_const_expr(le, env).and_then(|v| v.as_i64()),
                        None => Some(1),
                    };
                    let hi = eval_const_expr(upper, env).and_then(|v| v.as_i64());
                    match (lo, hi) {
                        (Some(l), Some(h)) => sdims.push(StaticDim::Const { lower: l, upper: h }),
                        _ => sdims.push(StaticDim::Dynamic { lower_const: lo }),
                    }
                }
                DimSpec::AssumedSize { lower } => {
                    has_assumed_size = true;
                    let lo = match lower {
                        Some(le) => eval_const_expr(le, env).and_then(|v| v.as_i64()),
                        None => Some(1),
                    };
                    sdims.push(StaticDim::AssumedSize { lower_const: lo });
                }
                DimSpec::Deferred { lower } => {
                    has_deferred = true;
                    let lo = match lower {
                        Some(le) => eval_const_expr(le, env).and_then(|v| v.as_i64()),
                        None => Some(1),
                    };
                    sdims.push(StaticDim::Deferred { lower_const: lo });
                }
                DimSpec::AssumedRank => {}
            }
        }
        let kind = if has_deferred {
            ArrayKind::AssumedShape
        } else if has_assumed_size {
            ArrayKind::AssumedSize
        } else {
            ArrayKind::Explicit
        };
        Some(ArrayType { kind, dims: sdims })
    }

    /// Re-resolve standalone attribute dimensions (`DIMENSION`/`COMMON`/`TARGET`) for an
    /// entity whose existing type had no array dims or explicit non-constant (`Dynamic`) dims.
    pub fn try_refine_attr_type(
        &self,
        cur_ty: &FType,
        ds: &[DimSpec],
        is_alloc_or_ptr: bool,
        env: &ConstEnv<'_>,
    ) -> Option<FType> {
        if ds.is_empty()
            || !cur_ty
                .array
                .as_ref()
                .is_none_or(|a| !a.uses_descriptor() && a.const_len().is_none())
        {
            return None;
        }
        let new_arr = self.resolve_dims(ds, is_alloc_or_ptr, env)?;
        if new_arr.const_len().is_some() || cur_ty.array.is_none() {
            Some(FType {
                base: cur_ty.base,
                array: Some(new_arr),
            })
        } else {
            None
        }
    }
}

fn visit_decls_uses(decls: &[DeclStmt], f: &mut impl FnMut(&str)) {
    for d in decls {
        if let DeclStmt::Interface(ib) = d {
            for b in &ib.bodies {
                visit_subprogram_uses(b, f);
            }
        }
    }
}

fn visit_stmts_uses(stmts: &[Stmt], f: &mut impl FnMut(&str)) {
    for st in stmts {
        match &st.kind {
            StmtKind::Block { decls, body, .. } => {
                visit_decls_uses(decls, f);
                visit_stmts_uses(body, f);
            }
            StmtKind::If {
                then_body,
                else_ifs,
                else_body,
                ..
            } => {
                visit_stmts_uses(then_body, f);
                for (_, b) in else_ifs {
                    visit_stmts_uses(b, f);
                }
                visit_stmts_uses(else_body, f);
            }
            StmtKind::SelectCase { cases, .. } => {
                for c in cases {
                    visit_stmts_uses(&c.body, f);
                }
            }
            StmtKind::Do { body, .. } | StmtKind::Forall { body, .. } => {
                visit_stmts_uses(body, f);
            }
            StmtKind::Where {
                then_body,
                else_wheres,
                ..
            } => {
                visit_stmts_uses(then_body, f);
                for (_, b) in else_wheres {
                    visit_stmts_uses(b, f);
                }
            }
            _ => {}
        }
    }
}

fn visit_subprogram_uses(sub: &Subprogram, f: &mut impl FnMut(&str)) {
    for u in &sub.uses {
        f(&u.module_name);
    }
    visit_decls_uses(&sub.decls, f);
    visit_stmts_uses(&sub.body, f);
    for c in &sub.contains {
        visit_subprogram_uses(c, f);
    }
}

fn visit_module_uses(m: &ModuleUnit, f: &mut impl FnMut(&str)) {
    if let Some(ref p) = m.parent_module {
        f(p);
    }
    for u in &m.uses {
        f(&u.module_name);
    }
    visit_decls_uses(&m.decls, f);
    for c in &m.contains {
        visit_subprogram_uses(c, f);
    }
}

/// Collect all module names referenced by `USE` statements in a [`SourceFile`].
pub fn collect_unit_uses(file: &SourceFile) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut record = |name: &str| {
        if seen.insert(String::from(name)) {
            out.push(String::from(name));
        }
    };
    for unit in &file.units {
        match unit {
            ProgramUnit::MainProgram(p) => {
                for u in &p.uses {
                    record(&u.module_name);
                }
                visit_decls_uses(&p.decls, &mut record);
                visit_stmts_uses(&p.body, &mut record);
                for c in &p.contains {
                    visit_subprogram_uses(c, &mut record);
                }
            }
            ProgramUnit::Module(m) => visit_module_uses(m, &mut record),
            ProgramUnit::Subprogram(s) => visit_subprogram_uses(s, &mut record),
            ProgramUnit::BlockData(b) => {
                for u in &b.uses {
                    record(&u.module_name);
                }
                visit_decls_uses(&b.decls, &mut record);
            }
        }
    }
    out
}

/// Collect all `MODULE` names defined in a [`SourceFile`].
pub fn collect_defined_modules(file: &SourceFile) -> Vec<String> {
    let mut out = Vec::new();
    for u in &file.units {
        if let ProgramUnit::Module(m) = u
            && m.parent_module.is_none()
        {
            out.push(m.name.clone());
        }
    }
    out
}

/// Check whether a module name is a built-in intrinsic module.
pub fn is_intrinsic_module(name: &str) -> bool {
    matches!(
        name,
        "iso_fortran_env" | "iso_c_binding" | "ieee_arithmetic" | "ieee_exceptions"
    )
}

/// Analyze one or more parsed Fortran source units into a typed [`HirProgram`]
/// and the list of [`ModuleInterface`]s defined by non-external units.
pub fn analyze_units(
    units: &[SourceUnit],
    opts: SemaOptions,
) -> Result<(HirProgram, Vec<ModuleInterface>), Vec<FortranError>> {
    let analysis = analyze_for_lowering(units, opts)?;
    Ok((analysis.hir, analysis.modules))
}

pub(super) struct Analysis {
    pub hir: HirProgram,
    pub modules: Vec<ModuleInterface>,
    pub movable_slots: bool,
}

pub(super) fn analyze_for_lowering(
    units: &[SourceUnit],
    opts: SemaOptions,
) -> Result<Analysis, Vec<FortranError>> {
    let mut ctx = SemaCtx::new(opts);

    // Collect references to all modules, external subprograms, block data, and main programs.
    let mut mod_list: Vec<(usize, bool, &ModuleUnit)> = Vec::new();
    let mut ext_subs: Vec<(usize, bool, &Subprogram)> = Vec::new();
    let mut block_datas: Vec<(usize, bool, &BlockDataUnit)> = Vec::new();
    let mut mains: Vec<(usize, bool, &MainProgram)> = Vec::new();

    for (u_idx, su) in units.iter().enumerate() {
        for pu in &su.file.units {
            match pu {
                ProgramUnit::Module(m) => {
                    ctx.check_frame_decls(&m.decls);
                    mod_list.push((u_idx, su.external_only, m));
                }
                ProgramUnit::Subprogram(s) => ext_subs.push((u_idx, su.external_only, s)),
                ProgramUnit::BlockData(b) => {
                    ctx.check_frame_decls(&b.decls);
                    block_datas.push((u_idx, su.external_only, b));
                }
                ProgramUnit::MainProgram(p) => mains.push((u_idx, su.external_only, p)),
            }
        }
    }

    // Topologically order modules by `USE` dependencies.
    let ordered_mods = topo_sort_modules(&mod_list);

    /// A thunk declares a subset of its master's specification part, analyzed first, so
    /// what it reports again is dropped.
    fn drop_thunk_repeats(errors: &mut Vec<FortranError>, start: usize, sub: &Subprogram) {
        if !matches!(sub.entry, Some(EntryRole::Thunk { .. })) {
            return;
        }
        let mut k = start;
        while k < errors.len() {
            if errors[..start].contains(&errors[k]) {
                errors.remove(k);
            } else {
                k += 1;
            }
        }
    }

    fn tag_errors(ctx: &mut SemaCtx, start: usize, file: &str) {
        for e in ctx.const_errors.take() {
            if !ctx.errors[start..].contains(&e) {
                ctx.errors.push(e);
            }
        }
        for err in &mut ctx.errors[start..] {
            if err.file.is_none() {
                err.file = Some(String::from(file));
            }
        }
    }

    // Pass 1: Process each MODULE specification part and register module procedure signatures.
    let mut mod_proc_jobs: Vec<(usize, bool, String, &Subprogram, ProcId)> = Vec::new();
    for idx in ordered_mods {
        let (u_idx, ext_only, m) = mod_list[idx];
        let err_start = ctx.errors.len();
        analyze_module_spec(&mut ctx, u_idx, ext_only, m, &mut mod_proc_jobs);
        tag_errors(&mut ctx, err_start, &units[u_idx].file_name);
    }

    // Pass 2: Pre-register all external SUBROUTINE / FUNCTION signatures.
    let mut ext_proc_jobs: Vec<(usize, bool, &Subprogram, ProcId)> = Vec::new();
    for &(u_idx, ext_only, sub) in &ext_subs {
        let err_start = ctx.errors.len();
        if sub.is_module_proc || sub.is_separate_module_proc {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!(
                    "MODULE subprogram `{}` is only allowed inside a MODULE or SUBMODULE",
                    sub.name
                ),
            ));
            tag_errors(&mut ctx, err_start, &units[u_idx].file_name);
            continue;
        }
        let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
        let link = external_link_name(&sub.name, &norm_bind_c);
        let sig = body::compute_subprogram_sig(&mut ctx, sub, None, &link);
        tag_errors(&mut ctx, err_start, &units[u_idx].file_name);
        let mut stub = HirProc::new_stub(
            sub.name.clone(),
            link.clone(),
            sub.kind,
            sig.ret_type.clone(),
            !ext_only && !matches!(sub.entry, Some(EntryRole::Master { .. })),
            ext_only,
            sub.span,
        );
        stub.end_label = sub.end_label;
        stub.source_file = u_idx as u32;
        let pid = ctx.alloc_proc_id(stub);
        let mut reg_sig = sig;
        reg_sig.proc_id = Some(pid);
        reg_sig.is_same_file_implicit = !reg_sig.is_elemental
            && !reg_sig.bind_c
            && !reg_sig.ret_is_pointer
            && !reg_sig.ret_is_allocatable
            && !reg_sig.ret_type.uses_descriptor()
            && reg_sig.params.iter().all(|p| {
                !p.is_optional
                    && !p.is_value
                    && !p.is_allocatable
                    && !p.is_pointer
                    && !p.ty.uses_descriptor()
                    && p.intent.is_none()
            });
        ctx.defined_ext_procs.insert(sub.name.clone(), reg_sig);
        if !ext_only {
            ext_proc_jobs.push((u_idx, ext_only, sub, pid));
        }
    }

    // Pass 3: Analyze BLOCK DATA units (initializes COMMON blocks).
    for &(u_idx, ext_only, bd) in &block_datas {
        if !ext_only {
            let err_start = ctx.errors.len();
            analyze_block_data(&mut ctx, bd);
            tag_errors(&mut ctx, err_start, &units[u_idx].file_name);
        }
    }

    // Pass 4: Analyze bodies of module procedures, external procedures, and PROGRAM.
    for (u_idx, ext_only, mod_name, sub, pid) in mod_proc_jobs {
        if !ext_only {
            let err_start = ctx.errors.len();
            ProcAnalyzer::analyze_subprogram(&mut ctx, sub, Some(&mod_name), None, pid);
            tag_errors(&mut ctx, err_start, &units[u_idx].file_name);
            drop_thunk_repeats(&mut ctx.errors, err_start, sub);
        }
    }

    for (u_idx, _ext_only, sub, pid) in ext_proc_jobs {
        let err_start = ctx.errors.len();
        ProcAnalyzer::analyze_subprogram(&mut ctx, sub, None, None, pid);
        tag_errors(&mut ctx, err_start, &units[u_idx].file_name);
        drop_thunk_repeats(&mut ctx.errors, err_start, sub);
    }

    for &(u_idx, ext_only, main_prog) in &mains {
        if ext_only {
            continue;
        }
        let pname = main_prog
            .name
            .clone()
            .unwrap_or_else(|| String::from("__fortran_main"));
        let mut stub = HirProc::new_stub(
            pname,
            String::from("__fortran_main"),
            SubprogramKind::Subroutine,
            FType::scalar(BaseType::Void),
            false,
            false,
            main_prog.span,
        );
        stub.end_label = main_prog.end_label;
        stub.source_file = u_idx as u32;
        let pid = ctx.alloc_proc_id(stub);
        ctx.main_proc = Some(pid);
        let err_start = ctx.errors.len();
        ProcAnalyzer::analyze_main_program(&mut ctx, main_prog, pid);
        tag_errors(&mut ctx, err_start, &units[u_idx].file_name);
    }

    // Validate static/stack object and COMMON block sizes before IR lowering.
    for cb in &ctx.commons {
        if cb.size > MAX_STATIC_OBJECT_BYTES {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                super::span::Span::DUMMY,
                format!(
                    "COMMON/EQUIVALENCE storage `{}` size ({} bytes) exceeds limit",
                    cb.link_name, cb.size
                ),
            ));
        }
    }
    for g in &ctx.globals {
        if !g.is_external_only {
            let sz = ctx
                .types
                .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer);
            if sz > MAX_STATIC_OBJECT_BYTES {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    super::span::Span::DUMMY,
                    format!("variable `{}` size ({sz} bytes) exceeds limit", g.name),
                ));
            }
        }
    }
    for p in &ctx.procs {
        if p.is_external_only {
            continue;
        }
        for eg in &p.equiv_groups {
            if eg.size > MAX_STATIC_OBJECT_BYTES {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    p.span,
                    format!(
                        "EQUIVALENCE storage in `{}` ({} bytes) exceeds limit",
                        p.name, eg.size
                    ),
                ));
            }
        }
        for loc in &p.locals {
            if matches!(loc.storage, LocalStorage::Stack) {
                let sz = ctx
                    .types
                    .storage_size_of(&loc.ty, loc.is_allocatable || loc.is_pointer);
                if sz > MAX_STATIC_OBJECT_BYTES {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        p.span,
                        format!(
                            "local variable `{}` in `{}` ({sz} bytes) exceeds limit",
                            loc.name, p.name
                        ),
                    ));
                }
            }
        }
    }

    if !ctx.errors.is_empty() {
        return Err(ctx.errors);
    }

    let emitted: Vec<ModuleInterface> = ctx
        .emitted_modules
        .iter()
        .filter_map(|name| ctx.modules.get(name).cloned())
        .collect();

    let prog = HirProgram {
        types: ctx.types,
        commons: ctx.commons,
        globals: ctx.globals,
        procs: ctx.procs,
        extern_procs: ctx.extern_procs,
        main_proc: ctx.main_proc,
    };
    Ok(Analysis {
        hir: prog,
        modules: emitted,
        movable_slots: ctx.movable_slots,
    })
}

fn module_scope_key(m: &ModuleUnit) -> String {
    match &m.parent_module {
        Some(parent) => format!("{parent}:{}", m.name),
        None => m.name.clone(),
    }
}

fn topo_sort_modules(mods: &[(usize, bool, &ModuleUnit)]) -> Vec<usize> {
    let mut name_to_idx: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (_, _, m)) in mods.iter().enumerate() {
        name_to_idx.insert(module_scope_key(m), i);
    }

    let mut visited = alloc::vec![0u8; mods.len()];
    let mut order = Vec::with_capacity(mods.len());

    fn dfs(
        i: usize,
        mods: &[(usize, bool, &ModuleUnit)],
        name_to_idx: &BTreeMap<String, usize>,
        visited: &mut [u8],
        order: &mut Vec<usize>,
    ) {
        if visited[i] != 0 {
            return;
        }
        visited[i] = 1;
        visit_module_uses(mods[i].2, &mut |dep_name| {
            if let Some(&dep) = name_to_idx.get(dep_name) {
                dfs(dep, mods, name_to_idx, visited, order);
            }
        });
        visited[i] = 2;
        order.push(i);
    }

    for i in 0..mods.len() {
        dfs(i, mods, &name_to_idx, &mut visited, &mut order);
    }
    order
}

fn analyze_block_data(ctx: &mut SemaCtx, bd: &BlockDataUnit) {
    let idx = ctx.next_anon_id;
    ctx.next_anon_id += 1;
    let link = bd.name.as_deref().map_or_else(
        || format!("__block_data_{idx}"),
        |n| format!("__bd_{n}_{idx}"),
    );
    let pid = ctx.alloc_proc_id(HirProc::new_stub(
        bd.name
            .clone()
            .unwrap_or_else(|| String::from("__block_data")),
        link,
        SubprogramKind::Subroutine,
        FType::scalar(BaseType::Void),
        false,
        true,
        bd.span,
    ));
    ProcAnalyzer::analyze_block_data(ctx, bd, pid);
}
