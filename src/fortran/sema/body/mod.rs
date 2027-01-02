//! Per-procedure semantic analysis: implicit typing, `COMMON`/`EQUIVALENCE`/`DATA`,
//! statement functions, overload resolution, intrinsics, I/O, and `CONTAINS` captures.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::const_eval::{ConstEnv, ConstProcScope};
use super::{
    ExternalNameInfo, ModuleProcSig, ModuleVarSig, SemaCtx, compute_use_clear_mask,
    visit_use_imports,
};

macro_rules! proc_scope {
    ($s:expr) => {
        crate::fortran::sema::const_eval::ConstProcScope {
            external_names: Some(&$s.external_names),
            intrinsic_names: Some(&$s.intrinsic_names),
            procs: Some(&$s.visible_procs),
            vars: Some(&$s.mod_vars),
            non_intr_names: Some(&$s.non_intr_entities),
            extra_non_intr: (!$s.const_extra_non_intr.is_empty())
                .then_some(&$s.const_extra_non_intr),
            extra_intr: (!$s.const_extra_intr.is_empty()).then_some(&$s.const_extra_intr),
            generics: Some(&$s.generics),
            stmt_funcs: Some(&$s.stmt_funcs),
            non_var_names: (!$s.const_non_var_names.is_empty()).then_some(&$s.const_non_var_names),
            ptr_vars: Some(&$s.const_ptr_alloc_vars),
        }
    };
}

mod block;
mod call;
mod entry;
mod expr;
mod init;
mod intrinsics;
mod io;
mod sig;
mod stmt;
mod unit;

pub(crate) use self::call::{base_types_compatible, char_const_lens_match};
pub(crate) use self::init::{collect_data_target_names_pub, root_var_name_pub};
pub(crate) use self::sig::{
    check_self_spec_refs, collect_scope_proc_hints, compute_subprogram_sig,
    compute_subprogram_sig_with_host, default_implicit_table, implicit_type_of,
};

use self::init::alloc_static_local_global;

pub(super) enum ProcRefLookup {
    Found(HirCallee),
    InvalidIntrinsic,
    NotProc,
}

/// Enclosing procedure scope visible to internal `CONTAINS` procedures via host association.
pub(crate) struct HostView<'a> {
    pub host_locals: &'a mut Vec<HirLocal>,
    pub host_local_map: &'a BTreeMap<String, LocalId>,
    pub host_constants: &'a BTreeMap<String, ConstVal>,
    pub host_derived: &'a BTreeMap<String, DerivedId>,
    pub host_mod_vars: &'a BTreeMap<String, ModuleVarSig>,
    pub host_procs: &'a BTreeMap<String, ModuleProcSig>,
    pub host_generics: &'a BTreeMap<String, Vec<ModuleProcSig>>,
    pub host_operators: &'a BTreeMap<String, Vec<ModuleProcSig>>,
    pub host_assignments: &'a Vec<ModuleProcSig>,
    pub host_implicit: &'a BTreeMap<u8, BaseType>,
    pub host_external_names: &'a BTreeMap<String, ExternalNameInfo>,
    pub host_intrinsic_names: &'a BTreeMap<String, String>,
    pub host_non_intr_entities: &'a BTreeSet<String>,
    pub host_stmt_funcs: &'a BTreeMap<String, StmtFuncDef>,
    pub host_var_types: &'a BTreeMap<String, FType>,
    pub host_optional_lids: &'a BTreeSet<LocalId>,
    pub host_intent_in_lids: &'a BTreeSet<LocalId>,
    pub host_shared_lids: &'a BTreeSet<LocalId>,
    pub shared_captures: Vec<LocalId>,
    pub shared_capture_map: BTreeMap<LocalId, usize>,
}

/// Saved outer lexical bindings restored on exit from `BLOCK`.
pub(super) type ShadowedBindings =
    BTreeMap<String, (Option<LocalId>, Option<FType>, Option<ConstVal>)>;

/// Saved outer lexical bindings restored on exit from `DO CONCURRENT`, `FORALL`, or implied-DO.
pub(super) struct SavedConstructVar {
    pub(super) local_id: Option<LocalId>,
    pub(super) var_type: Option<FType>,
    pub(super) const_val: Option<ConstVal>,
    pub(super) stmt_func: Option<StmtFuncDef>,
    pub(super) derived_id: Option<DerivedId>,
    pub(super) external_name: Option<ExternalNameInfo>,
    pub(super) intrinsic_name: Option<String>,
    pub(super) visible_proc: Option<ModuleProcSig>,
    pub(super) generics: Option<Vec<ModuleProcSig>>,
    pub(super) mod_var: Option<ModuleVarSig>,
    pub(super) was_non_intr: bool,
    pub(super) was_shadowed_host: bool,
    pub(super) was_const_non_var: bool,
    pub(super) was_const_ptr_alloc: bool,
}

pub(super) type ConstructVarShadow = BTreeMap<String, SavedConstructVar>;

/// Active DO-loop entry for resolving `EXIT` and `CYCLE`.
pub(super) struct ActiveLoop {
    pub(super) id: u32,
    pub(super) construct_name: Option<String>,
    pub(super) is_block: bool,
}

/// Sentinel `LocalId` base reserved for pre-lowered statement function formal parameters.
pub(super) const STMT_FN_PARAM_BASE: u32 = 0x8000_0000;

/// Pre-lowered statement function definition `f(x, y) = expr`.
#[derive(Clone)]
pub(crate) struct StmtFuncDef {
    pub(super) param_types: Vec<BaseType>,
    pub(super) body: HirExpr,
}

/// Semantic analyzer for one procedure, main program, or `BLOCK DATA`.
pub(crate) struct ProcAnalyzer<'a, 'h, 'hv> {
    pub(super) ctx: &'a mut SemaCtx,
    pub(super) proc_id: ProcId,
    pub(super) proc_name: String,
    pub(super) proc_link_name: String,
    pub(super) proc_kind: SubprogramKind,
    pub(super) is_elemental: bool,
    pub(super) result_name: Option<String>,
    pub(super) enclosing_module: Option<String>,
    pub(super) host: Option<&'h mut HostView<'hv>>,

    pub(super) implicit: BTreeMap<u8, BaseType>,
    pub(super) save_all: bool,
    pub(super) saved_vars: BTreeSet<String>,

    pub(super) constants: BTreeMap<String, ConstVal>,
    pub(super) derived_map: BTreeMap<String, DerivedId>,
    pub(super) mod_vars: BTreeMap<String, ModuleVarSig>,
    pub(super) visible_procs: BTreeMap<String, ModuleProcSig>,
    pub(super) generics: BTreeMap<String, Vec<ModuleProcSig>>,
    pub(super) operators: BTreeMap<String, Vec<ModuleProcSig>>,
    pub(super) assignments: Vec<ModuleProcSig>,

    pub(super) locals: Vec<HirLocal>,
    pub(super) local_map: BTreeMap<String, LocalId>,
    pub(super) result_local: Option<LocalId>,
    pub(super) optional_param_lids: BTreeSet<LocalId>,
    pub(super) intent_in_lids: BTreeSet<LocalId>,
    /// Members of EQUIVALENCE groups, dummy arguments with the TARGET attribute,
    /// and the variables of the host that are either or lie in a COMMON block.
    pub(super) shared_lids: BTreeSet<LocalId>,
    pub(super) active_do_lids: BTreeSet<LocalId>,
    pub(super) captured_host_locals: BTreeMap<LocalId, LocalId>,
    pub(super) var_types: BTreeMap<String, FType>,
    pub(super) dim_specs_map: BTreeMap<String, Vec<DimSpec>>,
    pub(super) char_len_specs_map: BTreeMap<String, CharLenSpec>,
    pub(super) init_exprs_map: BTreeMap<String, EntityInit>,

    pub(super) external_names: BTreeMap<String, ExternalNameInfo>,
    pub(super) intrinsic_names: BTreeMap<String, String>,
    pub(super) non_intr_entities: BTreeSet<String>,
    pub(super) const_extra_non_intr: BTreeSet<String>,
    pub(super) const_extra_intr: BTreeSet<String>,
    pub(super) const_non_var_names: BTreeSet<String>,
    pub(super) const_ptr_alloc_vars: BTreeSet<String>,
    pub(super) shadowed_host_names: BTreeSet<String>,
    pub(super) use_imported_names: BTreeSet<String>,
    pub(super) stmt_funcs: BTreeMap<String, StmtFuncDef>,
    pub(super) expanding_stmt_fns: BTreeSet<String>,
    pub(super) stmt_fn_expansions: usize,
    pub(super) stmt_fn_node_budget: usize,
    pub(super) assigned_vars: BTreeSet<String>,

    pub(super) formats: BTreeMap<u32, String>,
    /// The labels the unit's statements refer to, checked once its body is lowered.
    label_refs: Vec<(u32, Span, stmt::LabelUse)>,
    pub(super) namelists: BTreeMap<String, Vec<String>>,
    pub(super) equiv_groups: Vec<HirEquivGroup>,
    pub(super) loop_stack: Vec<ActiveLoop>,
    pub(super) next_loop_id: u32,
    pub(super) entry: Option<EntryRole>,
    pub(super) bind_c: bool,
}

impl<'a, 'h, 'hv> ProcAnalyzer<'a, 'h, 'hv> {
    pub fn analyze_main_program(ctx: &'a mut SemaCtx, main: &MainProgram, pid: ProcId) {
        let mut pa = Self::new(
            ctx,
            pid,
            main.name
                .clone()
                .unwrap_or_else(|| String::from("__fortran_main")),
            String::from("__fortran_main"),
            SubprogramKind::Subroutine,
            false,
            None,
            None,
            None,
        );
        pa.process_unit(
            &main.uses,
            &main.decls,
            &[],
            None,
            &main.body,
            &main.contains,
            None,
        );
    }

    pub fn analyze_subprogram(
        ctx: &'a mut SemaCtx,
        sub: &Subprogram,
        enclosing_module: Option<&str>,
        host: Option<&'h mut HostView<'hv>>,
        pid: ProcId,
    ) {
        let link = ctx.procs[pid.0 as usize].link_name.clone();
        let inherited = if sub.is_separate_module_proc {
            enclosing_module
                .and_then(|mn| ctx.modules.get(mn))
                .and_then(|m| m.procs.get(&sub.name))
                .cloned()
        } else {
            None
        };
        let proc_kind = inherited.as_ref().map_or(sub.kind, |s| s.kind);
        let res_name = inherited
            .as_ref()
            .and_then(|s| s.result_name.clone())
            .or_else(|| sub.result_name.clone());
        let is_elem = inherited
            .as_ref()
            .map_or(sub.is_elemental, |s| s.is_elemental);
        let mut pa = Self::new(
            ctx,
            pid,
            sub.name.clone(),
            link,
            proc_kind,
            is_elem,
            res_name,
            enclosing_module.map(String::from),
            host,
        );
        pa.entry = sub.entry.clone();
        pa.bind_c = inherited
            .as_ref()
            .map_or(sub.bind_c.is_some(), |s| s.bind_c);
        let inherited_params: Vec<DummyParam>;
        let eff_params: &[DummyParam] = if let Some(ref isig) = inherited {
            inherited_params = isig
                .params
                .iter()
                .map(|p| {
                    if p.is_alt_return {
                        DummyParam::AltReturn
                    } else {
                        DummyParam::Name(p.name.clone())
                    }
                })
                .collect();
            &inherited_params
        } else {
            &sub.params
        };
        pa.process_unit(
            &sub.uses,
            &sub.decls,
            eff_params,
            sub.return_type.as_ref(),
            &sub.body,
            &sub.contains,
            inherited.as_ref(),
        );
    }

    pub fn analyze_block_data(ctx: &'a mut SemaCtx, bd: &BlockDataUnit, pid: ProcId) {
        let link = ctx.procs[pid.0 as usize].link_name.clone();
        let mut pa = Self::new(
            ctx,
            pid,
            bd.name
                .clone()
                .unwrap_or_else(|| String::from("__block_data")),
            link,
            SubprogramKind::Subroutine,
            false,
            None,
            None,
            None,
        );
        pa.process_unit(&bd.uses, &bd.decls, &[], None, &[], &[], None);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        ctx: &'a mut SemaCtx,
        proc_id: ProcId,
        proc_name: String,
        proc_link_name: String,
        proc_kind: SubprogramKind,
        is_elemental: bool,
        result_name: Option<String>,
        enclosing_module: Option<String>,
        host: Option<&'h mut HostView<'hv>>,
    ) -> Self {
        // Inherit IMPLICIT / IMPLICIT NONE from host procedure or enclosing module (ISO 1539 5.3).
        let implicit = if let Some(h) = host.as_deref() {
            h.host_implicit.clone()
        } else if let Some(ref mname) = enclosing_module
            && let Some(m) = ctx.modules.get(mname)
        {
            m.implicit_rules.clone()
        } else if ctx.opts.implicit_none {
            BTreeMap::new()
        } else {
            default_implicit_table(ctx.opts.kinds.int, ctx.opts.kinds.real)
        };
        let mut const_ptr_alloc_vars = BTreeSet::new();
        if let Some(h) = host.as_deref() {
            for (k, &lid) in h.host_local_map {
                let hl = &h.host_locals[lid.0 as usize];
                if hl.is_pointer || hl.is_allocatable {
                    const_ptr_alloc_vars.insert(k.clone());
                }
            }
        }
        Self {
            ctx,
            proc_id,
            proc_name,
            proc_link_name,
            proc_kind,
            is_elemental,
            result_name,
            enclosing_module,
            host,
            implicit,
            save_all: false,
            saved_vars: BTreeSet::new(),
            constants: BTreeMap::new(),
            derived_map: BTreeMap::new(),
            mod_vars: BTreeMap::new(),
            visible_procs: BTreeMap::new(),
            generics: BTreeMap::new(),
            operators: BTreeMap::new(),
            assignments: Vec::new(),
            locals: Vec::new(),
            local_map: BTreeMap::new(),
            result_local: None,
            optional_param_lids: BTreeSet::new(),
            intent_in_lids: BTreeSet::new(),
            shared_lids: BTreeSet::new(),
            active_do_lids: BTreeSet::new(),
            captured_host_locals: BTreeMap::new(),
            var_types: BTreeMap::new(),
            dim_specs_map: BTreeMap::new(),
            char_len_specs_map: BTreeMap::new(),
            init_exprs_map: BTreeMap::new(),
            external_names: BTreeMap::new(),
            intrinsic_names: BTreeMap::new(),
            non_intr_entities: BTreeSet::new(),
            const_extra_non_intr: BTreeSet::new(),
            const_extra_intr: BTreeSet::new(),
            const_non_var_names: BTreeSet::new(),
            const_ptr_alloc_vars,
            shadowed_host_names: BTreeSet::new(),
            use_imported_names: BTreeSet::new(),
            stmt_funcs: BTreeMap::new(),
            expanding_stmt_fns: BTreeSet::new(),
            stmt_fn_expansions: 0,
            stmt_fn_node_budget: 65_536,
            assigned_vars: BTreeSet::new(),
            formats: BTreeMap::new(),
            label_refs: Vec::new(),
            namelists: BTreeMap::new(),
            equiv_groups: Vec::new(),
            loop_stack: Vec::new(),
            next_loop_id: 0,
            entry: None,
            bind_c: false,
        }
    }

    pub(super) fn import_module(
        &mut self,
        mod_name: &str,
        u: Option<&UseStmt>,
        include_private: bool,
    ) {
        let Some(src) = self.ctx.modules.get(mod_name).cloned() else {
            if let Some(us) = u {
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    us.span,
                    format!("cannot find module `{mod_name}`"),
                ));
            }
            return;
        };

        let explicit_use = u.is_some();
        let use_span = u.map_or(Span::DUMMY, |us| us.span);
        visit_use_imports(
            &src,
            u,
            include_private,
            |local, remote| {
                let has_c = src.constants.contains_key(remote);
                let has_dt = src.derived_types.contains_key(remote);
                let has_v = src.vars.contains_key(remote);
                let ext_info = src.external_names.get(remote).cloned();
                let intr_target = src.intrinsic_names.get(remote).cloned();
                let proc_sig = src.procs.get(remote);
                let has_p = proc_sig.is_some() || ext_info.is_some() || intr_target.is_some();
                let has_g = src.generics.contains_key(remote);
                if explicit_use && (has_c || has_dt || has_v || has_p || has_g) {
                    self.shadowed_host_names.insert(String::from(local));
                    self.non_intr_entities.remove(local);
                    self.const_non_var_names.remove(local);
                    self.const_ptr_alloc_vars.remove(local);
                    let first = self.use_imported_names.insert(String::from(local));
                    let clr = compute_use_clear_mask(first, has_c, has_dt, has_v, has_p, has_g);
                    let prev_is_abstract =
                        self.visible_procs.get(local).is_some_and(|p| p.is_abstract);
                    if clr.consts {
                        self.constants.remove(local);
                    }
                    if clr.vars {
                        self.mod_vars.remove(local);
                    }
                    if clr.var_types {
                        self.var_types.remove(local);
                    }
                    if clr.procs || has_p {
                        self.visible_procs.remove(local);
                        self.external_names.remove(local);
                        self.intrinsic_names.remove(local);
                    }
                    if clr.generics {
                        self.generics.remove(local);
                    }
                    if clr.derived {
                        self.derived_map.remove(local);
                    }
                    if has_g && prev_is_abstract {
                        if !first {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                use_span,
                                format!(
                                    "USE-associated generic INTERFACE `{local}` conflicts with ABSTRACT INTERFACE of the same name"
                                ),
                            ));
                        }
                        if !has_p {
                            self.visible_procs.remove(local);
                        }
                    }
                    if proc_sig.is_some_and(|p| p.is_abstract) && self.generics.contains_key(local)
                    {
                        if !first {
                            self.ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                use_span,
                                format!(
                                    "USE-associated ABSTRACT INTERFACE `{local}` conflicts with generic INTERFACE of the same name"
                                ),
                            ));
                        }
                        self.generics.remove(local);
                    }
                }
                if let Some(c) = src.constants.get(remote) {
                    self.constants.insert(String::from(local), c.clone());
                }
                if let Some(dt) = src.derived_types.get(remote) {
                    self.derived_map.insert(String::from(local), dt.id);
                }
                if let Some(v) = src.vars.get(remote) {
                    self.mod_vars.insert(String::from(local), v.clone());
                    self.var_types.insert(String::from(local), v.ty.clone());
                    if v.is_pointer || v.is_allocatable {
                        self.const_ptr_alloc_vars.insert(String::from(local));
                    }
                }
                if let Some(p) = proc_sig {
                    self.visible_procs.insert(String::from(local), p.clone());
                }
                if let Some(mut info) = ext_info {
                    info.fixed_implicit = true;
                    self.external_names.insert(String::from(local), info);
                    self.intrinsic_names.remove(local);
                }
                if let Some(target) = intr_target {
                    self.intrinsic_names.insert(String::from(local), target);
                    self.external_names.remove(local);
                }
                if let Some(g) = src.generics.get(remote) {
                    self.generics
                        .entry(String::from(local))
                        .or_default()
                        .extend(g.clone());
                }
            },
            |op, list| {
                self.operators
                    .entry(String::from(op))
                    .or_default()
                    .extend(list.iter().cloned());
            },
            |assigns| self.assignments.extend(assigns.iter().cloned()),
        );
    }

    pub(super) fn is_main_program_name(&self, name: &str) -> bool {
        self.proc_link_name == "__fortran_main"
            && self.proc_name != "__fortran_main"
            && name == self.proc_name
            && !self.shadowed_host_names.contains(name)
    }

    pub(super) fn is_non_result_proc_name(&self, name: &str) -> bool {
        name == self.proc_name
            && self.proc_name != "__fortran_main"
            && !self.is_func_result_name(name)
    }

    pub(super) fn is_self_generic_name(&self, name: &str) -> bool {
        self.proc_link_name != "__fortran_main"
            && name == self.proc_name
            && self.generics.get(name).is_some_and(|list| {
                list.iter()
                    .any(|p| p.proc_id == Some(self.proc_id) || p.link_name == self.proc_link_name)
            })
    }

    pub(super) fn shadow_host_entity(&mut self, name: &str, keep_self_proc: bool) {
        self.shadow_host_entity_with(name, keep_self_proc, false);
    }

    pub(super) fn shadow_host_entity_with(
        &mut self,
        name: &str,
        keep_self_proc: bool,
        keep_generic: bool,
    ) {
        self.constants.remove(name);
        self.mod_vars.remove(name);
        self.var_types.remove(name);
        if !keep_self_proc {
            self.visible_procs.remove(name);
        }
        if !keep_generic {
            self.generics.remove(name);
            self.const_non_var_names.remove(name);
        }
        self.derived_map.remove(name);
        self.external_names.remove(name);
        self.intrinsic_names.remove(name);
        self.non_intr_entities.remove(name);
        self.const_ptr_alloc_vars.remove(name);
        self.use_imported_names.remove(name);
        self.shadowed_host_names.insert(String::from(name));
    }

    pub(super) fn proc_scope(&self) -> ConstProcScope<'_> {
        proc_scope!(self)
    }

    pub(super) fn default_logical(&self) -> BaseType {
        BaseType::Logical(self.ctx.opts.kinds.logical())
    }

    pub(super) fn const_env(&self) -> ConstEnv<'_> {
        self.ctx
            .const_env(&self.constants, &self.var_types, &self.derived_map)
            .with_implicit(&self.implicit)
            .with_proc_scope(self.proc_scope())
    }

    pub(super) fn lower_dim_specs(&mut self, ds_list: &[DimSpec]) -> Vec<HirDimExpr> {
        let mut hdims = Vec::with_capacity(ds_list.len());
        for ds in ds_list {
            let (lower_opt, upper_opt) = match ds {
                DimSpec::Explicit { lower, upper } => (lower.as_ref(), Some(upper)),
                DimSpec::AssumedSize { lower } | DimSpec::Deferred { lower } => {
                    (lower.as_ref(), None)
                }
                DimSpec::AssumedRank => continue,
            };
            let lo = match lower_opt {
                Some(le) => self.lower_scalar_int_index(le, "array lower bound"),
                None => HirExpr::new(
                    FType::scalar(BaseType::INT8),
                    HirExprKind::Const(ConstVal::Int(1, 8)),
                    Span::DUMMY,
                ),
            };
            let hi = upper_opt.map(|u| self.lower_scalar_int_index(u, "array upper bound"));
            hdims.push(HirDimExpr {
                lower: lo,
                upper: hi,
            });
        }
        hdims
    }

    pub(super) fn alloc_local(
        &mut self,
        name: String,
        ty: FType,
        storage: LocalStorage,
        is_allocatable: bool,
        is_pointer: bool,
    ) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        self.locals.push(HirLocal {
            id,
            name: name.clone(),
            ty,
            storage,
            is_allocatable,
            is_pointer,
            is_shared: false,
            is_block_scoped: false,
            dim_exprs: Vec::new(),
            char_len_expr: None,
            init_expr: None,
        });
        self.local_map.insert(name, id);
        id
    }

    /// Records that other names can reach the storage of the variables `names`.
    pub(super) fn mark_shared(&mut self, names: &BTreeSet<String>) {
        for lid in names.iter().filter_map(|n| self.local_map.get(n)) {
            self.locals[lid.0 as usize].is_shared = true;
        }
    }

    pub(super) fn resolve_local_type(
        &mut self,
        name: &str,
        declared_types: &BTreeMap<String, FType>,
        attr_alloc: &BTreeSet<String>,
        attr_ptr: &BTreeSet<String>,
        span: Span,
    ) -> FType {
        let mut ft = if let Some(ft) = declared_types.get(name) {
            ft.clone()
        } else if let Some(base) = implicit_type_of(&self.implicit, name) {
            FType::scalar(base)
        } else {
            self.ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("undeclared variable `{name}` (IMPLICIT NONE is active)"),
            ));
            FType::scalar(BaseType::Real(self.ctx.opts.kinds.real))
        };
        if ft.array.is_none()
            && let Some(ds) = self.dim_specs_map.get(name)
            && !ds.is_empty()
        {
            let env = self.const_env();
            ft.array = self.ctx.resolve_dims(
                ds,
                attr_alloc.contains(name) || attr_ptr.contains(name),
                &env,
            );
        }
        ft
    }

    pub(super) fn create_static_local_global(
        &mut self,
        name: &str,
        ty: &FType,
        is_allocatable: bool,
        is_pointer: bool,
    ) -> GlobalId {
        alloc_static_local_global(
            &mut self.ctx.globals,
            &mut self.ctx.next_anon_id,
            &self.proc_link_name,
            name,
            ty,
            is_allocatable,
            is_pointer,
        )
    }

    pub(super) fn is_array_name(&self, name: &str) -> bool {
        if let Some(&lid) = self.local_map.get(name) {
            return self.locals[lid.0 as usize].ty.is_array();
        }
        if self
            .constants
            .get(name)
            .is_some_and(|c| matches!(c, ConstVal::Array { .. }))
        {
            return true;
        }
        if let Some(mv) = self.mod_vars.get(name) {
            return mv.ty.is_array();
        }
        if !self.shadowed_host_names.contains(name)
            && let Some(h) = self.host.as_deref()
            && let Some(&hlid) = h.host_local_map.get(name)
        {
            return h.host_locals[hlid.0 as usize].ty.is_array();
        }
        false
    }
}
