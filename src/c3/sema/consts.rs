//! Module constants. A declaration has one entry, resolved on its first use;
//! a use while it resolves is a cycle. A constant whose initializer is not a
//! compile-time value becomes a global.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::stmt::{InitRule, StaticInit};
use super::{
    Analyzer, GlobalInfo, LoopTarget, MacroBodyFrame, MacroExprBinding, MacroReturnTarget,
    MacroVaFrame, ModuleScope, ScopeBinding, has_attr, is_stdlib_module_name, mangle_sym,
};
use crate::c3::ast::{
    Attribute, ConstDecl, ContractClause, EnumDecl, Expr, ExprKind, ParamInOutMode, TypeExprKind,
};
use crate::c3::diag::C3Error;
use crate::c3::hir::{
    FaultId, FnId, GlobalId, GlobalInit, LocalId, LocalInfo, TypedExpr, TypedExprKind,
};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ConstId(u32);

/// The outcome of checking a constant's initializer.
pub(crate) enum ConstCheck {
    Failed(TypeId),
    Value(TypeId, ConstVal, StaticInit),
    Runtime(StaticInit),
}

#[derive(Debug, Clone)]
pub(crate) enum ConstState {
    Unresolved,
    Evaluating,
    Value(TypeId, ConstVal),
    /// Not a compile-time value; held by a global.
    Global(GlobalId),
    /// Its initializer reported an error; uses name the global silently.
    Failed(GlobalId),
}

/// What resolution has found out about a constant.
#[derive(Debug, Clone)]
struct ConstSlot {
    state: ConstState,
    /// The value the constant evaluator gives before declarations are final.
    provisional: Option<(TypeId, ConstVal)>,
    /// The checked initializer of a constant with a value.
    init: Option<StaticInit>,
    /// The global holding the constant once a use needs storage.
    storage: Option<GlobalId>,
    /// The array a slice constant's value points to.
    backing: Option<GlobalId>,
}

impl ConstSlot {
    fn new(state: ConstState) -> Self {
        ConstSlot {
            state,
            provisional: None,
            init: None,
            storage: None,
            backing: None,
        }
    }
}

/// An enum laid out with provisional values, and its declaration context.
pub(crate) type ProvisionalEnum = (String, usize, TypeId, EnumDecl, Option<Box<GenericEnv>>);

/// Whether enum `e` has variant or associated values to evaluate.
pub(crate) fn enum_has_values(e: &EnumDecl) -> bool {
    e.variants
        .iter()
        .any(|v| v.value.is_some() || !v.assoc_values.is_empty())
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
    slot: ConstSlot,
}

/// Every module constant; a speculative probe's slot changes are undone.
#[derive(Debug, Default)]
pub(crate) struct ConstTable {
    entries: Vec<ConstEntry>,
    by_decl: BTreeMap<(String, usize, u32, String), ConstId>,
    journal: Vec<(ConstId, ConstSlot)>,
    probes: u32,
    /// The errors the checks of constants reported.
    check_errors: Vec<C3Error>,
    /// The provisional values evaluated again when struct layouts change.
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

    /// The module, unit, and name of constant `id`.
    pub(crate) fn export_key(&self, id: ConstId) -> (String, usize, String) {
        let e = self.entry(id);
        let name = e.decl.as_ref().map_or_else(String::new, |c| c.name.clone());
        (e.module.clone(), e.unit, name)
    }

    fn slot(&self, id: ConstId) -> &ConstSlot {
        &self.entry(id).slot
    }

    fn update(&mut self, id: ConstId, f: impl FnOnce(&mut ConstSlot)) {
        let slot = &mut self.entries[id.0 as usize].slot;
        if self.probes > 0 {
            self.journal.push((id, slot.clone()));
        }
        f(slot);
    }

    fn set_state(&mut self, id: ConstId, state: ConstState) {
        self.update(id, |s| s.state = state);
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
            self.entries[id.0 as usize].slot = old;
        }
        let len = mark.entries as u32;
        self.entries.truncate(mark.entries);
        self.by_decl.retain(|_, id| id.0 < len);
        self.layout_dependent.retain(|id| id.0 < len);
        self.check_errors.truncate(mark.check_errors);
        self.probes -= 1;
    }
}

/// A constant with a declared type and an initializer list.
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
        /// The state an initializer or a body is checked under.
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
    macro_limit_exceeded: bool,
    last_ct_ret_ty: Option<TypeId>,
    enum_layout_progress: Option<(TypeId, usize)>,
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

    /// Runs `f` in a fresh check context for a declaration of `module` and `unit`.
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

    pub(crate) fn generic_env_here(&self) -> Option<Box<GenericEnv>> {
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
                    slot: ConstSlot::new(ConstState::Unresolved),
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

    /// Binds `name` in `mname` to a generic value parameter of an instance.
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
            slot: ConstSlot::new(ConstState::Value(ty, val)),
        });
        if let Some(m) = self.modules.get_mut(mname) {
            m.consts.insert(String::from(name), id);
        }
    }

    pub(crate) fn const_state(&self, id: ConstId) -> &ConstState {
        &self.const_table.slot(id).state
    }

    /// Whether the declarations a constant of `module` may name are registered.
    pub(crate) fn const_is_final(&self, module: &str) -> bool {
        self.pass4_complete && !self.incomplete_modules.contains(module)
    }

    /// The value of constant `id`: once declarations are final, its checked
    /// initializer; before, a provisional value. None when it has none, when
    /// it is a global, and for a use from its own initializer.
    pub(crate) fn resolve_const(&mut self, id: ConstId) -> Option<(TypeId, ConstVal)> {
        let e = self.const_table.entry(id);
        match &e.slot.state {
            ConstState::Value(ty, v) => return Some((*ty, v.clone())),
            ConstState::Unresolved => {}
            _ => return None,
        }
        let decl = e.decl.clone()?;
        let (module, unit, env) = (e.module.clone(), e.unit, e.env.clone());
        if !self.const_is_final(&module) {
            let needs_layouts = is_aggregate_const(&decl)
                || has_inferred_len(&decl) && !self.pending_structs.is_empty();
            if needs_layouts && !self.const_aggregates_open {
                return None;
            }
            return self.provisional_const(id, &decl, &module, unit, env);
        }
        self.const_table.set_state(id, ConstState::Evaluating);
        let mark = self.errors.len();
        let res = self.in_decl_context(&module, unit, env.as_deref(), |this| {
            this.check_const_decl(&decl)
        });
        let ext = self.unit_external_only.get(unit).copied().unwrap_or(false);
        match res {
            ConstCheck::Value(ty, mut val, init) => {
                let storage = self.const_table.slot(id).storage;
                if let (
                    None,
                    ConstVal::GlobalValue {
                        gid: g, offset: 0, ..
                    },
                ) = (storage, &val)
                {
                    let g = GlobalId(*g);
                    self.const_table.update(id, |s| s.storage = Some(g));
                } else if let (Some(gid), ConstVal::GlobalValue { offset: 0, .. }) = (storage, &val)
                {
                    val = ConstVal::GlobalValue {
                        gid: gid.0,
                        offset: 0,
                        ty,
                    };
                }
                self.const_table.update(id, |s| {
                    s.state = ConstState::Value(ty, val.clone());
                    s.init = Some(init);
                });
                if let Some(gid) = storage {
                    self.fill_const_storage(id, gid, ty, &val);
                }
                Some((ty, val))
            }
            ConstCheck::Runtime(si) if ext => {
                self.const_to_global(id, si.ty, None);
                None
            }
            ConstCheck::Runtime(si) => {
                self.const_to_global(id, si.ty, Some(si));
                None
            }
            ConstCheck::Failed(ty) => {
                if ext {
                    self.errors.truncate(mark);
                    self.const_to_global(id, ty, None);
                    return None;
                }
                let errs = self.errors[mark..].to_vec();
                self.const_table.check_errors.extend(errs);
                let gid = self.const_storage(id, ty);
                self.const_table.set_state(id, ConstState::Failed(gid));
                None
            }
        }
    }

    /// The value the constant evaluator gives for constant `id` before
    /// declarations are final. TODO(#3148): resolve declarations on demand
    /// so that every use has the checked value.
    fn provisional_const(
        &mut self,
        id: ConstId,
        decl: &ConstDecl,
        module: &str,
        unit: usize,
        env: Option<Box<GenericEnv>>,
    ) -> Option<(TypeId, ConstVal)> {
        if let Some(p) = &self.const_table.slot(id).provisional {
            return Some(p.clone());
        }
        self.const_table.set_state(id, ConstState::Evaluating);
        let res = self.in_decl_context(module, unit, env.as_deref(), |this| {
            this.eval_const_decl(decl)
        });
        self.const_table.set_state(id, ConstState::Unresolved);
        let res = res?;
        self.const_table
            .update(id, |s| s.provisional = Some(res.clone()));
        if !self.const_aggregates_open
            && (env.is_some() || super::expr_may_depend_on_layout(&decl.value))
        {
            self.structs_need_fixpoint = true;
            self.const_table.layout_dependent.insert(id);
        }
        Some(res)
    }

    /// Evaluates again the provisional values that may depend on struct layouts.
    pub(crate) fn reevaluate_layout_consts(&mut self) -> bool {
        let mut changed = false;
        for id in self.const_table.layout_dependent.clone() {
            let e = self.const_table.entry(id);
            let (ConstState::Unresolved, Some((_, prev)), Some(decl)) =
                (&e.slot.state, &e.slot.provisional, &e.decl)
            else {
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
                self.const_table
                    .update(id, |s| s.provisional = Some((ty, val)));
                changed = true;
            }
        }
        changed
    }

    /// Checks and folds the initializer of constant `c`.
    fn check_const_decl(&mut self, c: &ConstDecl) -> ConstCheck {
        let declared =
            c.ty.as_ref()
                .map(|t| self.resolve_const_type(t, &c.value, None));
        self.check_const_init(declared, &c.value, c.span, InitRule::STATIC)
    }

    /// Checks the constant initializer `e` against `ty`, or infers it, and folds it.
    pub(crate) fn check_const_init(
        &mut self,
        ty: Option<TypeId>,
        e: &Expr,
        span: Span,
        rule: InitRule,
    ) -> ConstCheck {
        let mark = self.errors.len();
        let si = self.check_static_init(None, ty, e, span, rule);
        if self.errors.len() > mark {
            return ConstCheck::Failed(si.ty);
        }
        let Some(v) = si.value.clone() else {
            return ConstCheck::Runtime(si);
        };
        // An aggregate the evaluator placed in a global of its own.
        if let ConstVal::GlobalValue { gid, offset: 0, .. } = v {
            let g = &mut self.globals[gid as usize];
            if g.const_init.is_none() && si.ok {
                g.const_init = Some(si.expr.clone());
            }
            return ConstCheck::Value(si.ty, v, si);
        }
        // A vector keeps the packed form the constant evaluator gives it.
        let v = match v {
            ConstVal::String(b)
                if let Some((elem, len)) = self.types.array_info(si.ty)
                    && !self.types.is_vector(si.ty)
                    && self.types.int_info(elem).is_some_and(|(bits, _)| bits == 8)
                    && (b.len() as u64) <= len =>
            {
                let mut padded = b;
                padded.resize(len as usize, 0);
                ConstVal::Bytes(padded)
            }
            v if self.types.is_vector(si.ty) => v,
            v => self.lanes_of(v, si.ty),
        };
        ConstCheck::Value(si.ty, v, si)
    }

    /// The value of the enum constant expression `e` of type `ty`: checked
    /// under `rule` once declarations are final, None after a diagnostic;
    /// before, a provisional value or None. TODO(#3148): resolve
    /// declarations on demand so that every use has the checked value.
    pub(crate) fn enum_const_value(
        &mut self,
        e: &Expr,
        ty: TypeId,
        final_: bool,
        rule: InitRule,
    ) -> Option<ConstVal> {
        if !final_ {
            let mark = self.errors.len();
            let v = self.eval_const_for_type(e, ty);
            self.errors.truncate(mark);
            return v;
        }
        // An aggregate is held as its bytes, or by an object of its own when
        // it holds addresses, the forms a read at run time copies.
        let object = self.types.is_aggregate(ty)
            && !self.types.is_slice(ty)
            && !self.types.is_int128(ty)
            && !self.types.is_vector(ty);
        match self.check_const_init(Some(ty), e, e.span, rule) {
            ConstCheck::Value(_, v, si) if object && !matches!(v, ConstVal::GlobalValue { .. }) => {
                match self.serialize_const_bytes(&v, ty) {
                    Some(bytes) => Some(ConstVal::Bytes(bytes)),
                    None => Some(self.const_init_object(ty, si)),
                }
            }
            ConstCheck::Value(_, v, _) => Some(v),
            ConstCheck::Failed(_) => None,
            ConstCheck::Runtime(si) if self.types.is_aggregate(ty) => {
                Some(self.const_init_object(ty, si))
            }
            ConstCheck::Runtime(_) => {
                self.err(e.span, rule.nonconst);
                None
            }
        }
    }

    /// An object of type `ty` initialized from `si`.
    fn const_init_object(&mut self, ty: TypeId, si: StaticInit) -> ConstVal {
        let expr = si.expr.clone();
        let init = self.static_global_init(si);
        let gid = self.alloc_static_const_global(ty, init);
        self.globals[gid.0 as usize].const_init = Some(expr);
        ConstVal::GlobalValue {
            gid: gid.0,
            offset: 0,
            ty,
        }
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
        // Before layouts are final an initializer list is not evaluated.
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

    /// The declared or inferred type of a constant; None after an error.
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

    /// Lays out again the enums whose declarations are now final.
    pub(crate) fn finish_provisional_enums(&mut self) {
        for (mname, uidx, tid, edecl, env) in core::mem::take(&mut self.provisional_enums) {
            if !self.const_is_final(&mname) {
                self.provisional_enums.push((mname, uidx, tid, edecl, env));
                continue;
            }
            self.in_decl_context(&mname, uidx, env.as_deref(), |this| {
                this.finish_enum_layout(&mname, tid, &edecl, true);
            });
        }
    }

    /// Resolves the constants registered since the last call, or keeps them queued.
    pub(crate) fn resolve_pending_consts(&mut self) {
        let saved_open = core::mem::replace(&mut self.const_aggregates_open, true);
        for id in core::mem::take(&mut self.pending_consts) {
            let module = &self.const_table.entry(id).module;
            if !self.const_is_final(module) {
                self.pending_consts.push(id);
                continue;
            }
            let _ = self.resolve_const(id);
        }
        self.const_aggregates_open = saved_open;
    }

    /// The expression a use of constant `id` lowers to; None while it has no value.
    pub(crate) fn const_use(&mut self, id: ConstId, span: Span) -> Option<TypedExpr> {
        let value = self.resolve_const(id);
        let gid = match self.const_state(id) {
            ConstState::Value(..) | ConstState::Unresolved => {
                let (ty, cv) = value?;
                return Some(self.const_value_expr(id, ty, cv, span));
            }
            ConstState::Evaluating => self.const_cycle_use(id, span)?,
            &ConstState::Global(gid) | &ConstState::Failed(gid) => gid,
        };
        Some(TypedExpr {
            kind: TypedExprKind::Global(gid),
            ty: self.globals[gid.0 as usize].ty,
            span,
        })
    }

    /// A use of constant `id` from its own initializer: a cycle, reported as
    /// c3c does at the use when it is typed and at its name otherwise, unless
    /// only its address is taken.
    fn const_cycle_use(&mut self, id: ConstId, span: Span) -> Option<GlobalId> {
        let e = self.const_table.entry(id);
        let c = e.decl.clone()?;
        let (module, unit, env) = (e.module.clone(), e.unit, e.env.clone());
        let ty = match &c.ty {
            Some(t) if !has_inferred_len(&c) => Some(self.in_decl_context(
                &module,
                unit,
                env.as_deref(),
                |this| this.resolve_type(t),
            )),
            _ => None,
        };
        if self.in_addr_of_operand == 0 || ty.is_none() {
            if ty.is_some() {
                let msg = "This looks like the initialization of the variable was circular.";
                self.err(span, msg);
            } else {
                let msg = format!("Recursive definition of '{}'.", c.name);
                self.err(c.name_span, msg);
            }
        }
        Some(self.const_storage(id, ty.unwrap_or(TypeId::INT)))
    }

    /// The one object `&C` names for constant `id`; None while unresolved.
    pub(crate) fn const_addr_storage(&mut self, id: ConstId) -> Option<GlobalId> {
        let _ = self.resolve_const(id);
        match self.const_state(id).clone() {
            ConstState::Value(ty, val) => {
                if let Some(gid) = self.const_table.slot(id).storage {
                    return Some(gid);
                }
                let (init, const_init) = self.const_object_init(id, ty, &val)?;
                let gid = self.const_storage(id, ty);
                self.global_inits[gid.0 as usize] = Some(init);
                self.globals[gid.0 as usize].const_init = const_init;
                Some(gid)
            }
            ConstState::Global(gid) | ConstState::Failed(gid) => Some(gid),
            ConstState::Evaluating => {
                let e = self.const_table.entry(id);
                let c = e.decl.clone()?;
                let t = c.ty.as_ref().filter(|_| !has_inferred_len(&c))?;
                let (module, unit, env) = (e.module.clone(), e.unit, e.env.clone());
                let ty = self
                    .in_decl_context(&module, unit, env.as_deref(), |this| this.resolve_type(t));
                Some(self.const_storage(id, ty))
            }
            ConstState::Unresolved => None,
        }
    }

    /// The global holding constant `id` of type `ty`, made on first need.
    fn const_storage(&mut self, id: ConstId, ty: TypeId) -> GlobalId {
        if let Some(gid) = self.const_table.slot(id).storage {
            return gid;
        }
        let e = self.const_table.entry(id);
        let (module, unit) = (e.module.clone(), e.unit);
        let name = e.decl.as_ref().map_or_else(String::new, |c| c.name.clone());
        let gid = GlobalId(self.globals.len() as u32);
        self.globals.push(GlobalInfo {
            id: gid,
            name: name.clone(),
            link_name: mangle_sym(&module, &name),
            ty,
            is_const: true,
            is_tlocal: false,
            is_extern: false,
            is_exported: false,
            is_external_linkage: false,
            is_stdlib: is_stdlib_module_name(&module),
            qualified_name: format!("{module}::{name}"),
            source_file: unit as u32,
            local: None,
            artificial: false,
            const_init: None,
            is_nostrip: false,
        });
        self.global_inits.push(Some(GlobalInit::Zero));
        self.const_table.update(id, |s| s.storage = Some(gid));
        gid
    }

    /// The value of slice constant `id` holding `cv`: the slice of the one
    /// array its elements live in, made on first need.
    fn const_slice_value(
        &mut self,
        id: ConstId,
        ty: TypeId,
        cv: &ConstVal,
        span: Span,
    ) -> Option<ConstVal> {
        let ConstVal::List(items) = cv else {
            return None;
        };
        let elem_ty = self.types.slice_elem(ty)?;
        let gid = match self.const_table.slot(id).backing {
            Some(gid) => gid,
            None => self.alloc_const_slice_backing(items, elem_ty, span),
        };
        self.const_table.update(id, |s| s.backing = Some(gid));
        let len = items.len() as u64;
        Some(ConstVal::GlobalSlice { gid: gid.0, len })
    }

    /// The static and the checked initializer of the object holding constant `id`.
    fn const_object_init(
        &mut self,
        id: ConstId,
        ty: TypeId,
        val: &ConstVal,
    ) -> Option<(GlobalInit, Option<TypedExpr>)> {
        // A slice constant's object points at the array its value names.
        let span = Span::default();
        if let Some(v) = self.const_slice_value(id, ty, val, span) {
            let expr = TypedExpr {
                kind: TypedExprKind::Const(v),
                ty,
                span,
            };
            let init = GlobalInit::RuntimeExpr {
                expr: expr.clone(),
                locals: Vec::new(),
            };
            return Some((init, Some(expr)));
        }
        match self.const_table.slot(id).init.clone() {
            Some(si) => {
                let expr = si.ok.then(|| si.expr.clone());
                Some((self.static_global_init(si), expr))
            }
            None => Some((self.global_init_of_value(val, ty)?, None)),
        }
    }

    /// Fills the storage made while constant `id` was resolved.
    fn fill_const_storage(&mut self, id: ConstId, gid: GlobalId, ty: TypeId, val: &ConstVal) {
        let (init, const_init) = self
            .const_object_init(id, ty, val)
            .expect("a checked constant has a static initializer");
        self.global_inits[gid.0 as usize] = Some(init);
        self.globals[gid.0 as usize].const_init = const_init;
    }

    /// Makes constant `id` a global initialized from `si`, or an external one.
    fn const_to_global(&mut self, id: ConstId, ty: TypeId, si: Option<StaticInit>) {
        let gid = self.const_storage(id, ty);
        let g = &mut self.globals[gid.0 as usize];
        g.ty = ty;
        g.is_extern = si.is_none();
        let init = match si {
            Some(si) => {
                g.const_init = si.ok.then(|| si.expr.clone());
                Some(self.static_global_init(si))
            }
            None => None,
        };
        self.global_inits[gid.0 as usize] = init;
        let e = self.const_table.entry(id);
        let (mname, uidx) = (e.module.clone(), e.unit);
        let Some(c) = e.decl.clone() else { return };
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
        self.const_table.set_state(id, ConstState::Global(gid));
    }

    /// The value of constant `id`, or the storage of an aggregate one.
    fn const_value_expr(&mut self, id: ConstId, ty: TypeId, cv: ConstVal, span: Span) -> TypedExpr {
        let expr = |kind| TypedExpr { kind, ty, span };
        match cv {
            ConstVal::GlobalValue { gid, offset: 0, .. } => {
                return expr(TypedExprKind::Global(GlobalId(gid)));
            }
            v @ ConstVal::GlobalValue { .. } => return expr(TypedExprKind::Const(v)),
            ConstVal::GlobalSlice { gid, len } => {
                return expr(TypedExprKind::Const(ConstVal::GlobalSlice { gid, len }));
            }
            ConstVal::String(ref bytes) if self.types.is_ptr(ty) => {
                return expr(TypedExprKind::CStringLit(bytes.clone()));
            }
            ConstVal::String(ref bytes) if self.types.is_slice(ty) => {
                return expr(TypedExprKind::StringLit(bytes.clone()));
            }
            _ => {}
        }
        let slot = self.const_table.slot(id);
        let storage = slot.storage;
        if let Some(v) = self.const_slice_value(id, ty, &cv, span) {
            return expr(TypedExprKind::Const(v));
        }
        if self.types.is_aggregate(ty) && !self.types.is_slice(ty) && !self.types.is_int128(ty) {
            let gid = match storage {
                Some(gid) => Some(gid),
                None => self
                    .const_object_init(id, ty, &cv)
                    .map(|(init, const_init)| {
                        let gid = self.alloc_static_const_global(ty, init);
                        self.globals[gid.0 as usize].const_init = const_init;
                        gid
                    }),
            };
            if let Some(gid) = gid {
                self.const_table.update(id, |s| s.storage = Some(gid));
                return expr(TypedExprKind::Global(gid));
            }
        }
        expr(TypedExprKind::Const(cv))
    }

    /// A member read `expr` of a module constant, folded from its checked
    /// initializer: None when `expr` is not one, Some(None) when the member
    /// is not a constant, as a union member the initializer did not set.
    pub(crate) fn fold_const_member_read(
        &mut self,
        expr: &Expr,
    ) -> Option<Option<(TypeId, ConstVal)>> {
        let mut root = expr;
        while let ExprKind::Field { base, .. } | ExprKind::Index { base, .. } = &root.kind {
            root = base;
        }
        let id = self.named_const_of(root)?;
        self.resolve_const(id)?;
        self.const_table.slot(id).init.as_ref()?;
        let mark = self.errors.len();
        let te = self.check_expr(expr, None);
        if self.errors.len() > mark || !matches!(te.kind, TypedExprKind::Field { .. }) {
            self.errors.truncate(mark);
            return None;
        }
        Some(self.fold_const(&te).map(|v| (te.ty, v)))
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
