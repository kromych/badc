//! Module constants. A declaration has one entry, resolved on its first use;
//! a use while it resolves is a cycle. A constant whose initializer is not a
//! compile-time value becomes a global, checked on its first use as well.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, GlobalInfo, LoopTarget, MacroBodyFrame, MacroExprBinding, MacroReturnTarget,
    MacroVaFrame, ModuleScope, ScopeBinding, has_attr, is_stdlib_module_name, mangle_sym,
};
use crate::c3::ast::{
    Attribute, ConstDecl, ContractClause, ExprKind, ParamInOutMode, TypeExprKind, VarDecl,
};
use crate::c3::diag::C3Error;
use crate::c3::hir::{FaultId, FnId, GlobalId, LocalId, LocalInfo, TypedExpr};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ConstId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GlobalCheck {
    Pending,
    Checking,
    Done,
}

#[derive(Debug, Clone)]
pub(crate) enum ConstState {
    Unresolved,
    Evaluating,
    Value(TypeId, ConstVal),
    Global(GlobalId, GlobalCheck),
}

/// The generic arguments the declarations of an instance resolve under.
#[derive(Debug, Clone, Default)]
pub(crate) struct GenericEnv {
    types: BTreeMap<String, TypeId>,
    consts: BTreeMap<String, ConstVal>,
    const_types: BTreeMap<String, TypeId>,
}

#[derive(Debug, Clone)]
struct ConstEntry {
    module: String,
    unit: usize,
    /// None for a generic value parameter, which has its value from the start.
    decl: Option<ConstDecl>,
    env: Option<Box<GenericEnv>>,
    state: ConstState,
}

/// Every module constant. State changes made inside a speculative probe are
/// undone when it ends.
#[derive(Debug, Default)]
pub(crate) struct ConstTable {
    entries: Vec<ConstEntry>,
    by_decl: BTreeMap<(String, usize, u32, String), ConstId>,
    by_global: BTreeMap<GlobalId, ConstId>,
    journal: Vec<(ConstId, ConstState)>,
    probes: u32,
    /// The errors the checks of constants made globals reported.
    check_errors: Vec<C3Error>,
    /// The constants evaluated again when struct layouts change.
    layout_dependent: BTreeSet<ConstId>,
}

pub(crate) struct ProbeMark {
    entries: usize,
    journal: usize,
    check_errors: usize,
}

impl ConstTable {
    fn entry(&self, id: ConstId) -> &ConstEntry {
        &self.entries[id.0 as usize]
    }

    fn set_state(&mut self, id: ConstId, state: ConstState) {
        if let ConstState::Global(gid, _) = state {
            self.by_global.insert(gid, id);
        }
        let old = core::mem::replace(&mut self.entries[id.0 as usize].state, state);
        if self.probes > 0 {
            self.journal.push((id, old));
        }
    }

    pub(crate) fn begin_probe(&mut self) -> ProbeMark {
        self.probes += 1;
        ProbeMark {
            entries: self.entries.len(),
            journal: self.journal.len(),
            check_errors: self.check_errors.len(),
        }
    }

    pub(crate) fn end_probe(&mut self, mark: ProbeMark) {
        while self.journal.len() > mark.journal {
            let (id, old) = self.journal.pop().unwrap();
            let slot = &mut self.entries[id.0 as usize].state;
            if let ConstState::Global(gid, _) = *slot
                && !matches!(old, ConstState::Global(..))
            {
                self.by_global.remove(&gid);
            }
            *slot = old;
        }
        let len = mark.entries as u32;
        self.entries.truncate(mark.entries);
        self.by_decl.retain(|_, id| id.0 < len);
        self.by_global.retain(|_, id| id.0 < len);
        self.layout_dependent.retain(|id| id.0 < len);
        self.check_errors.truncate(mark.check_errors);
        self.probes -= 1;
    }

    pub(crate) fn global_const(&self, gid: GlobalId) -> Option<ConstId> {
        self.by_global.get(&gid).copied()
    }

    pub(crate) fn decl(&self, id: ConstId) -> Option<&ConstDecl> {
        self.entry(id).decl.as_ref()
    }
}

/// A constant with a declared type and an initializer list, which is
/// evaluated once struct layouts are resolved.
pub(crate) fn is_aggregate_const(c: &ConstDecl) -> bool {
    c.ty.is_some()
        && matches!(
            c.value.kind,
            ExprKind::InitList(_) | ExprKind::TypedInit { .. } | ExprKind::VectorLit(_)
        )
}

fn has_inferred_len(c: &ConstDecl) -> bool {
    c.ty.as_ref().is_some_and(|t| {
        matches!(
            t.kind,
            TypeExprKind::InferredArray(_) | TypeExprKind::InferredVector(_)
        )
    })
}

macro_rules! check_context {
    ($($field:ident: $ty:ty,)*) => {
        /// The state an initializer or a body is checked under. A declaration
        /// resolved in the middle of another check is checked under a fresh one.
        #[derive(Default)]
        struct CheckContext {
            $($field: $ty,)*
        }

        impl Analyzer {
            fn swap_check_context(&mut self, ctx: &mut CheckContext) {
                $(core::mem::swap(&mut self.$field, &mut ctx.$field);)*
            }
        }
    };
}

check_context! {
    cur_mod: String,
    cur_unit_idx: usize,
    generic_type_env: BTreeMap<String, TypeId>,
    generic_const_env: BTreeMap<String, ConstVal>,
    generic_const_types: BTreeMap<String, TypeId>,
    generic_infer_mod: Option<String>,
    cur_fn_id: Option<FnId>,
    cur_fn_name: String,
    cur_fn_ret: TypeId,
    cur_fn_is_pure: bool,
    cur_fn_ensures: Vec<ContractClause>,
    cur_fn_opt_returns: Option<Vec<FaultId>>,
    cur_fn_is_naked: bool,
    cur_fn_param_locals: BTreeSet<LocalId>,
    evaluating_local_init: Option<LocalId>,
    evaluating_global: Option<GlobalId>,
    in_global_init: bool,
    const_checks_open: bool,
    in_addr_of_operand: u32,
    in_addr_of_deref: bool,
    in_unevaluated_context: bool,
    in_defined_probe: bool,
    defer_stack: Vec<(usize, usize)>,
    local_inout: BTreeMap<LocalId, ParamInOutMode>,
    const_locals: BTreeSet<LocalId>,
    temp_stack_locals: BTreeSet<LocalId>,
    switch_nextcases: Vec<(u32, Vec<(TypedExpr, Span)>)>,
    lifted_opt_call_spans: BTreeSet<Span>,
    cur_locals: Vec<LocalInfo>,
    local_tags: BTreeMap<LocalId, Vec<Attribute>>,
    local_const_vals: BTreeMap<LocalId, ConstVal>,
    scopes: Vec<BTreeMap<String, ScopeBinding>>,
    unwrapped_opt_locals: BTreeMap<LocalId, TypeId>,
    loop_stack: Vec<LoopTarget>,
    scope_ends: Vec<u32>,
    cur_stmt_start: u32,
    ct_var_env: BTreeMap<String, ConstVal>,
    ct_var_types: BTreeMap<String, TypeId>,
    ct_untyped_vars: BTreeSet<String>,
    ct_type_env: BTreeMap<String, TypeId>,
    ct_uninit_vars: BTreeSet<String>,
    ct_uninit_types: BTreeSet<String>,
    macro_unbound_ellipsis_params: BTreeSet<String>,
    macro_scope_floors: Vec<usize>,
    macro_expr_frames: Vec<BTreeMap<String, Option<MacroExprBinding>>>,
    macro_body_frames: Vec<MacroBodyFrame>,
    macro_va_frames: Vec<MacroVaFrame>,
    macro_ret_stack: Vec<MacroReturnTarget>,
    macro_owner_stack: Vec<(String, usize)>,
    macro_call_site: Option<(Span, String, usize)>,
    macro_depth: u32,
    last_ct_ret_ty: Option<TypeId>,
}

#[cfg(debug_assertions)]
type ContextMark = (String, usize, Option<FnId>, [usize; 8], u32, bool);

impl Analyzer {
    #[cfg(debug_assertions)]
    fn context_mark(&self) -> ContextMark {
        let lens = [
            self.cur_locals.len(),
            self.scopes.len(),
            self.loop_stack.len(),
            self.defer_stack.len(),
            self.macro_expr_frames.len(),
            self.macro_body_frames.len(),
            self.ct_var_env.len(),
            self.generic_type_env.len(),
        ];
        let (m, u, f) = (self.cur_mod.clone(), self.cur_unit_idx, self.cur_fn_id);
        (m, u, f, lens, self.in_addr_of_operand, self.in_global_init)
    }

    /// Runs `f` in a fresh check context for a declaration of `module` and
    /// `unit`, then puts the caller's context back.
    pub(crate) fn in_decl_context<R>(
        &mut self,
        module: &str,
        unit: usize,
        env: Option<&GenericEnv>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        #[cfg(debug_assertions)]
        let outer = self.context_mark();
        let mut ctx = CheckContext {
            cur_mod: String::from(module),
            cur_unit_idx: unit,
            scopes: alloc::vec![BTreeMap::new()],
            ..CheckContext::default()
        };
        if let Some(env) = env {
            ctx.generic_type_env = env.types.clone();
            ctx.generic_const_env = env.consts.clone();
            ctx.generic_const_types = env.const_types.clone();
        }
        self.swap_check_context(&mut ctx);
        let out = f(self);
        self.swap_check_context(&mut ctx);
        debug_assert!(
            ctx.loop_stack.is_empty()
                && ctx.defer_stack.is_empty()
                && ctx.macro_body_frames.is_empty(),
            "a declaration check left its statement or macro state behind"
        );
        #[cfg(debug_assertions)]
        debug_assert_eq!(
            self.context_mark(),
            outer,
            "the caller's check context changed"
        );
        out
    }

    fn generic_env_here(&self) -> Option<Box<GenericEnv>> {
        let empty = self.generic_type_env.is_empty()
            && self.generic_const_env.is_empty()
            && self.generic_const_types.is_empty();
        (!empty).then(|| {
            Box::new(GenericEnv {
                types: self.generic_type_env.clone(),
                consts: self.generic_const_env.clone(),
                const_types: self.generic_const_types.clone(),
            })
        })
    }

    /// Registers a constant declaration, or finds the entry an earlier pass
    /// made for it, and binds its name in `mname`. A `@weak` declaration
    /// does not replace a name already bound; another declaration does.
    pub(crate) fn register_const(
        &mut self,
        mname: &str,
        uidx: usize,
        c: &ConstDecl,
        weak: bool,
    ) -> ConstId {
        let key = (String::from(mname), uidx, c.span.start, c.name.clone());
        let id = match self.const_table.by_decl.get(&key) {
            Some(&id) => id,
            None => {
                let id = ConstId(self.const_table.entries.len() as u32);
                let env = self.generic_env_here();
                self.const_table.entries.push(ConstEntry {
                    module: String::from(mname),
                    unit: uidx,
                    decl: Some(c.clone()),
                    env,
                    state: ConstState::Unresolved,
                });
                self.const_table.by_decl.insert(key, id);
                id
            }
        };
        let is_local = self
            .modules
            .get(mname)
            .is_some_and(|m| m.local_vis.contains(&(uidx, c.name.clone())));
        let bind = |map: &mut BTreeMap<String, ConstId>| {
            if !weak || !map.contains_key(&c.name) {
                map.insert(c.name.clone(), id);
            }
        };
        if has_attr(&c.attrs, "builtin") {
            bind(
                &mut self
                    .modules
                    .entry(String::from("__prelude__"))
                    .or_insert_with(ModuleScope::new)
                    .consts,
            );
        }
        let m = self
            .modules
            .entry(String::from(mname))
            .or_insert_with(ModuleScope::new);
        if is_local {
            m.local_consts.insert((uidx, c.name.clone()), id);
            m.consts.entry(c.name.clone()).or_insert(id);
        } else {
            bind(&mut m.consts);
        }
        id
    }

    /// Binds `name` in `mname` to a value known without a declaration: a
    /// generic value parameter of an instance.
    pub(crate) fn register_const_value(
        &mut self,
        mname: &str,
        name: &str,
        ty: TypeId,
        val: ConstVal,
    ) {
        let id = ConstId(self.const_table.entries.len() as u32);
        self.const_table.entries.push(ConstEntry {
            module: String::from(mname),
            unit: self.cur_unit_idx,
            decl: None,
            env: None,
            state: ConstState::Value(ty, val),
        });
        if let Some(m) = self.modules.get_mut(mname) {
            m.consts.insert(String::from(name), id);
        }
    }

    pub(crate) fn const_state(&self, id: ConstId) -> &ConstState {
        &self.const_table.entry(id).state
    }

    /// The value of constant `id`, evaluated on first use. None while it
    /// cannot be evaluated yet, when it is a global, and for a use from its
    /// own initializer.
    pub(crate) fn resolve_const(&mut self, id: ConstId) -> Option<(TypeId, ConstVal)> {
        let e = self.const_table.entry(id);
        match &e.state {
            ConstState::Value(ty, v) => return Some((*ty, v.clone())),
            ConstState::Unresolved => {}
            ConstState::Evaluating | ConstState::Global(..) => return None,
        }
        let decl = e.decl.clone()?;
        let needs_layouts = is_aggregate_const(&decl)
            || has_inferred_len(&decl) && !self.pending_structs.is_empty();
        if needs_layouts && !self.const_aggregates_open {
            return None;
        }
        let (module, unit, env) = (e.module.clone(), e.unit, e.env.clone());
        self.const_table.set_state(id, ConstState::Evaluating);
        let res = self.in_decl_context(&module, unit, env.as_deref(), |this| {
            this.eval_const_decl(&decl)
        });
        let Some((ty, val)) = res else {
            self.const_table.set_state(id, ConstState::Unresolved);
            return None;
        };
        self.const_table
            .set_state(id, ConstState::Value(ty, val.clone()));
        if !self.const_aggregates_open
            && (env.is_some() || super::expr_may_depend_on_layout(&decl.value))
        {
            self.structs_need_fixpoint = true;
            self.const_table.layout_dependent.insert(id);
        }
        Some((ty, val))
    }

    /// Evaluates the constants whose values may depend on struct layouts
    /// again; true when one changed.
    pub(crate) fn reevaluate_layout_consts(&mut self) -> bool {
        let mut changed = false;
        for id in self.const_table.layout_dependent.clone() {
            let e = self.const_table.entry(id);
            let (ConstState::Value(_, prev), Some(decl)) = (&e.state, &e.decl) else {
                continue;
            };
            let (prev, decl) = (prev.clone(), decl.clone());
            let (module, unit, env) = (e.module.clone(), e.unit, e.env.clone());
            let res = self.in_decl_context(&module, unit, env.as_deref(), |this| {
                this.eval_const_decl(&decl)
            });
            if let Some((ty, val)) = res
                && val != prev
            {
                self.const_table.set_state(id, ConstState::Value(ty, val));
                changed = true;
            }
        }
        changed
    }

    /// Evaluates a constant's initializer with the constant evaluator.
    fn eval_const_decl(&mut self, c: &ConstDecl) -> Option<(TypeId, ConstVal)> {
        if !c
            .ty
            .as_ref()
            .is_none_or(|t| self.can_resolve_type_silently(t))
        {
            return None;
        }
        // Once layouts are final the initializer is evaluated for the
        // constant's type; before, an initializer list is not evaluated.
        let err_mark = self.errors.len();
        let mut res = None;
        if self.const_aggregates_open
            && let Some(ty) = self.const_decl_type(c)
        {
            res = self.eval_const_for_type(&c.value, ty).map(|v| (ty, v));
        }
        if (res.is_none() || self.errors.len() > err_mark) && !is_aggregate_const(c) {
            self.errors.truncate(err_mark);
            res = self.eval_const_scalar(c);
        }
        if self.errors.len() > err_mark {
            self.errors.truncate(err_mark);
            return None;
        }
        let (ty, val) = res?;
        if let ConstVal::String(ref b) = val
            && let Some((elem, len)) = self.types.array_info(ty)
            && !self.types.is_vector(ty)
            && self.types.int_info(elem).is_some_and(|(bits, _)| bits == 8)
            && (b.len() as u64) <= len
        {
            let mut padded = b.clone();
            padded.resize(len as usize, 0);
            return Some((ty, ConstVal::Bytes(padded)));
        }
        Some((ty, val))
    }

    fn eval_const_scalar(&mut self, c: &ConstDecl) -> Option<(TypeId, ConstVal)> {
        let typed_enum = c.ty.as_ref().and_then(|t| {
            let resolved = self.resolve_type(t);
            let unw = self.types.unwrap_distinct(resolved);
            matches!(self.types.get(unw).kind, TypeKind::Enum(_)).then_some(resolved)
        });
        if let Some(ety) = typed_enum {
            return self.eval_const_for_type(&c.value, ety).map(|v| (ety, v));
        }
        let (eval_ty, val) = self.eval_const_typed(&c.value)?;
        let ty =
            c.ty.as_ref()
                .map(|t| self.resolve_const_type(t, &c.value, Some(&val)))
                .unwrap_or(eval_ty);
        Some((ty, val))
    }

    /// The type of a constant from its declaration, or from its initializer
    /// when it has none; None when that reports an error.
    fn const_decl_type(&mut self, c: &ConstDecl) -> Option<TypeId> {
        let err_mark = self.errors.len();
        let ty = match c.ty.as_ref() {
            Some(t) => match &t.kind {
                TypeExprKind::InferredArray(elem) | TypeExprKind::InferredVector(elem) => {
                    let pre = self.eval_const_typed(&c.value);
                    match pre {
                        Some((et, ref ev))
                            if !matches!(ev, ConstVal::Bytes(_) | ConstVal::String(_))
                                && let Some((_, n)) = self.types.array_info(et)
                                && n > 0 =>
                        {
                            let elem_ty = self.resolve_type(elem);
                            if matches!(t.kind, TypeExprKind::InferredArray(_)) {
                                self.types.make_array(elem_ty, n)
                            } else {
                                self.types.make_vector(elem_ty, n)
                            }
                        }
                        _ => self.resolve_const_type(t, &c.value, pre.as_ref().map(|(_, v)| v)),
                    }
                }
                _ => self.resolve_const_type(t, &c.value, None),
            },
            None => self.resolve_type_or_expr_type(&c.value),
        };
        if self.errors.len() > err_mark {
            self.errors.truncate(err_mark);
            return None;
        }
        Some(ty)
    }

    /// Makes constant `id`, which has no compile-time value, a global whose
    /// initializer is checked on its first use or in the globals pass.
    fn const_to_global(&mut self, id: ConstId, ty: TypeId) {
        let e = self.const_table.entry(id).clone();
        let Some(c) = e.decl else { return };
        let mname = e.module;
        let uidx = e.unit;
        let gid = GlobalId(self.globals.len() as u32);
        let is_ext = self.unit_external_only.get(uidx).copied().unwrap_or(false);
        self.globals.push(GlobalInfo {
            id: gid,
            name: c.name.clone(),
            link_name: mangle_sym(&mname, &c.name),
            ty,
            is_const: true,
            is_tlocal: false,
            is_extern: is_ext,
            is_exported: false,
            is_external_linkage: false,
            is_stdlib: is_stdlib_module_name(&mname),
            qualified_name: format!("{mname}::{}", c.name),
            source_file: uidx as u32,
            local: None,
            artificial: false,
            const_init: None,
            is_nostrip: false,
        });
        self.global_inits.push(None);
        let is_local = self
            .modules
            .get(&mname)
            .is_some_and(|m| m.local_vis.contains(&(uidx, c.name.clone())));
        let m = self
            .modules
            .entry(mname.clone())
            .or_insert_with(ModuleScope::new);
        if is_local {
            m.local_globals.insert((uidx, c.name.clone()), gid);
        } else {
            m.globals.insert(c.name.clone(), gid);
        }
        if has_attr(&c.attrs, "builtin") {
            self.modules
                .entry(String::from("__prelude__"))
                .or_insert_with(ModuleScope::new)
                .globals
                .insert(c.name.clone(), gid);
        }
        let check = if is_ext {
            GlobalCheck::Done
        } else {
            self.pending_globals
                .push((mname, uidx, gid, const_var_decl(&c)));
            GlobalCheck::Pending
        };
        self.const_table
            .set_state(id, ConstState::Global(gid, check));
    }

    /// Settles the constants the passes could not evaluate: one that may yet
    /// evaluate once later declarations exist stays in `pending_consts`, and
    /// the others become globals. Returns the ones left for after the enums
    /// when `defer_for_enums` is set.
    pub(crate) fn resolve_deferred_consts(
        &mut self,
        deferred: Vec<ConstId>,
        defer_for_enums: bool,
    ) -> Vec<ConstId> {
        let saved_open = core::mem::replace(&mut self.const_aggregates_open, true);
        let mut queue = Vec::new();
        for id in deferred {
            if self.resolve_const(id).is_none()
                && matches!(self.const_state(id), ConstState::Unresolved)
            {
                queue.push(id);
            }
        }
        if defer_for_enums {
            self.const_aggregates_open = saved_open;
            return queue;
        }
        let waiting = self.consts_waiting_on_others(&queue);
        for (id, waits) in queue.into_iter().zip(waiting) {
            let e = self.const_table.entry(id);
            let (module, unit, env) = (e.module.clone(), e.unit, e.env.clone());
            let Some(c) = e.decl.clone() else { continue };
            self.const_table.set_state(id, ConstState::Evaluating);
            let ty = self.in_decl_context(&module, unit, env.as_deref(), |this| {
                this.const_decl_type(&c)
            });
            if !self.pass4_complete && (waits || ty.is_none()) {
                self.const_table.set_state(id, ConstState::Unresolved);
                self.pending_consts.push(id);
                continue;
            }
            // The type is computed again with its errors reported.
            let ty = match (ty, &c.ty) {
                (Some(ty), _) => ty,
                (None, Some(t)) => self.in_decl_context(&module, unit, env.as_deref(), |this| {
                    this.resolve_const_type(t, &c.value, None)
                }),
                (None, None) if waits => TypeId::INT,
                (None, None) => self.in_decl_context(&module, unit, env.as_deref(), |this| {
                    this.resolve_type_or_expr_type(&c.value)
                }),
            };
            self.const_table.set_state(id, ConstState::Unresolved);
            self.const_to_global(id, ty);
        }
        self.const_aggregates_open = saved_open;
        Vec::new()
    }

    /// For each constant of `queue`, whether its initializer names another
    /// one of the same module that waits on a third, transitively.
    fn consts_waiting_on_others(&self, queue: &[ConstId]) -> Vec<bool> {
        let mut active = alloc::vec![true; queue.len()];
        loop {
            let mut names: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
            for (i, &id) in queue.iter().enumerate() {
                let e = self.const_table.entry(id);
                if active[i]
                    && let Some(c) = &e.decl
                {
                    names
                        .entry(e.module.as_str())
                        .or_default()
                        .insert(c.name.clone());
                }
            }
            let mut pruned = false;
            for (i, &id) in queue.iter().enumerate() {
                let e = self.const_table.entry(id);
                let mentions = e.decl.as_ref().is_some_and(|c| {
                    names
                        .get(e.module.as_str())
                        .is_some_and(|n| self.expr_mentions_any_name(&c.value, n))
                });
                if active[i] && !mentions {
                    active[i] = false;
                    pruned = true;
                }
            }
            if !pruned {
                return active;
            }
        }
    }

    /// A use of global `gid` by name. A constant made a global has its
    /// initializer checked now, in a check of another initializer or a
    /// body, when it is not yet; a use while it is checked is a cycle,
    /// unless only its address is taken.
    pub(crate) fn use_named_global(&mut self, gid: GlobalId, span: Span) {
        let Some(id) = self.const_table.global_const(gid) else {
            if self.evaluating_global == Some(gid) && self.in_addr_of_operand == 0 {
                self.err(
                    span,
                    "This looks like the initialization of the variable was circular.",
                );
            }
            return;
        };
        match *self.const_state(id) {
            ConstState::Global(_, GlobalCheck::Pending) if self.const_checks_open => {
                self.check_const_global(id)
            }
            ConstState::Global(_, GlobalCheck::Checking) if self.in_addr_of_operand == 0 => {
                let Some(c) = self.const_table.decl(id) else {
                    return;
                };
                if c.ty.is_some() {
                    self.err(
                        span,
                        "This looks like the initialization of the variable was circular.",
                    );
                } else {
                    let msg = format!("Recursive definition of '{}'.", c.name);
                    let at = c.name_span;
                    self.err(at, msg);
                }
            }
            _ => {}
        }
    }

    /// Checks the initializer of constant `id`, a global, when it is pending.
    pub(crate) fn check_const_global(&mut self, id: ConstId) {
        let e = self.const_table.entry(id);
        let ConstState::Global(gid, GlobalCheck::Pending) = e.state else {
            return;
        };
        let Some(c) = e.decl.clone() else { return };
        let (module, unit, env) = (e.module.clone(), e.unit, e.env.clone());
        self.const_table
            .set_state(id, ConstState::Global(gid, GlobalCheck::Checking));
        let vd = const_var_decl(&c);
        let mark = self.errors.len();
        self.in_decl_context(&module, unit, env.as_deref(), |this| {
            this.const_checks_open = true;
            this.check_global_init(&module, gid, &vd)
        });
        let errs = &self.errors[mark..];
        self.const_table.check_errors.extend_from_slice(errs);
        self.const_table
            .set_state(id, ConstState::Global(gid, GlobalCheck::Done));
    }

    /// Reports again the errors of constant checks a caller discarded with
    /// its own: they belong to the constant, which is not checked again.
    pub(crate) fn restore_const_check_errors(&mut self) {
        for e in core::mem::take(&mut self.const_table.check_errors) {
            if !self.errors.contains(&e) {
                self.errors.push(e);
            }
        }
    }
}

fn const_var_decl(c: &ConstDecl) -> VarDecl {
    VarDecl {
        ty: c.ty.clone(),
        name: c.name.clone(),
        init: Some(c.value.clone()),
        is_const: true,
        is_static: false,
        is_tlocal: false,
        is_extern: false,
        no_init: false,
        attrs: c.attrs.clone(),
        span: c.span,
    }
}
