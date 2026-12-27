//! Contract (`[in]`/`[out]`/`[inout]`, `@require`, `@ensure`, `@return?`), const-immutability,
//! optional-discard, builtin alignment, and static-initializer validation.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::validate_casts::EvalNum;
use super::{Analyzer, OperatorKind};
use crate::c3::ast::{
    BinaryOp, CallArg, ContractClause, Expr, ExprKind, MacroDecl, ParamInOutMode, TypeExprKind,
    UnaryOp,
};
use crate::c3::hir::{FaultId, FnId, GlobalId, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId};

pub(crate) const MAX_BUILTIN_ALIGNMENT: i128 = 0x1000_0000; // 268_435_456

pub(crate) const PANIC_MODULE_RESERVED_NAMES: &[&str] = &[
    "message",
    "assert",
    "assert_violation",
    "assert_args",
    "require",
    "require_message",
    "ensure",
    "ensure_message",
    "ref_param",
    "ref_arg",
    "null_method",
    "null_pointer",
    "deref",
    "null_function",
    "no_method",
    "add_overflow",
    "sub_overflow",
    "mul_overflow",
    "neg_overflow",
    "div_zero",
    "rem_zero",
    "infinite_loop",
    "access_inner",
    "access_names",
    "access_len",
    "unaligned",
    "unwrap",
    "shift",
    "index",
    "index_negative",
    "index_bounds",
    "slice",
    "slice_start",
    "slice_start_negative",
    "slice_len_negative",
    "slice_end",
    "slice_range_negative",
    "slice_copy",
    "enum_negative",
    "enum_range",
];

impl Analyzer {
    pub(crate) fn check_panic_module_reserved_name(
        &mut self,
        name: &str,
        is_local: bool,
        span: Span,
    ) {
        if !is_local && PANIC_MODULE_RESERVED_NAMES.contains(&name) {
            self.err(
                span,
                format!("'{name}' is reserved in this module and may only be declared '@local'."),
            );
        }
    }

    pub(crate) fn check_contracts_no_rethrow(&mut self, clauses: &[ContractClause]) {
        for c in clauses {
            if expr_contains_rethrow(&c.cond) {
                self.err(c.span, "Rethrows using '!' is not allowed in contracts.");
            }
        }
    }

    pub(crate) fn resolve_doc_opt_returns(&mut self, exprs: &[Expr]) -> Vec<FaultId> {
        let mut visited = BTreeSet::new();
        self.resolve_doc_opt_returns_rec(&self.cur_mod.clone(), exprs, &mut visited)
    }

    pub(crate) fn resolve_doc_opt_returns_in_mod(
        &mut self,
        mname: &str,
        exprs: &[Expr],
    ) -> Vec<FaultId> {
        let mut visited = BTreeSet::new();
        self.resolve_doc_opt_returns_rec(mname, exprs, &mut visited)
    }

    fn resolve_doc_opt_returns_rec(
        &mut self,
        mname: &str,
        exprs: &[Expr],
        visited: &mut BTreeSet<(String, String)>,
    ) -> Vec<FaultId> {
        let saved_mod = core::mem::replace(&mut self.cur_mod, String::from(mname));
        let mut out = Vec::new();
        for e in exprs {
            if let ExprKind::Rethrow(sub) = &e.kind {
                let target: Option<(Option<String>, &str)> = match &sub.kind {
                    ExprKind::Ident(n) => Some((None, n.as_str())),
                    ExprKind::Path { segments, .. } if segments.len() >= 2 => {
                        let p = segments[..segments.len() - 1].join("::");
                        Some((Some(p), segments.last().unwrap().as_str()))
                    }
                    ExprKind::TypeProp { ty, prop, .. } if prop == "typeid" => match &ty.kind {
                        crate::c3::ast::TypeExprKind::Named { path, .. } if path.len() == 1 => {
                            Some((None, path[0].as_str()))
                        }
                        crate::c3::ast::TypeExprKind::Named { path, .. } if path.len() >= 2 => {
                            let p = path[..path.len() - 1].join("::");
                            Some((Some(p), path.last().unwrap().as_str()))
                        }
                        _ => None,
                    },
                    _ => None,
                };
                if let Some((qmod, item)) = target {
                    let sub_list = if let Some(ref mp) = qmod {
                        if let Some((fmod, fid)) = self.lookup_fn_qualified_with_mod(mp, item) {
                            self.fn_raw_opt_returns.get(&fid).cloned().or_else(|| {
                                self.alias_opt_returns
                                    .get(&(fmod.clone(), String::from(item)))
                                    .cloned()
                                    .map(|v| (fmod, v))
                            })
                        } else {
                            self.alias_opt_returns
                                .get(&(mp.clone(), String::from(item)))
                                .cloned()
                                .map(|v| (mp.clone(), v))
                        }
                    } else if let Some((fmod, fid)) = self.lookup_fn_in_scope_with_mod(item) {
                        self.fn_raw_opt_returns.get(&fid).cloned().or_else(|| {
                            self.alias_opt_returns
                                .get(&(fmod.clone(), String::from(item)))
                                .cloned()
                                .map(|v| (fmod, v))
                        })
                    } else {
                        self.lookup_alias_opt_returns_in_scope(item)
                    };
                    if let Some((owner_m, sub_exprs)) = sub_list {
                        let key = (owner_m.clone(), String::from(item));
                        if visited.insert(key) {
                            for fid in
                                self.resolve_doc_opt_returns_rec(&owner_m, &sub_exprs, visited)
                            {
                                if !out.contains(&fid) {
                                    out.push(fid);
                                }
                            }
                        }
                    }
                }
                continue;
            }
            if let Some(ConstVal::Fault(raw)) = self.eval_const_expr(e) {
                let fid = FaultId(raw);
                if !out.contains(&fid) {
                    out.push(fid);
                }
            }
        }
        self.cur_mod = saved_mod;
        out
    }

    fn lookup_alias_opt_returns_in_scope(&self, name: &str) -> Option<(String, Vec<Expr>)> {
        if let Some(v) = self
            .alias_opt_returns
            .get(&(self.cur_mod.clone(), String::from(name)))
        {
            return Some((self.cur_mod.clone(), v.clone()));
        }
        if let Some(m) = self.modules.get(&self.cur_mod) {
            for imp in &m.imports {
                if let Some(v) = self
                    .alias_opt_returns
                    .get(&(imp.clone(), String::from(name)))
                {
                    return Some((imp.clone(), v.clone()));
                }
            }
        }
        None
    }

    pub(crate) fn check_return_fault_contract(
        &mut self,
        coerced: &TypedExpr,
        allowed: Option<&[FaultId]>,
        span: Span,
    ) {
        let Some(allowed_list) = allowed else {
            return;
        };
        if let TypedExprKind::OptionalErr(ref inner) = coerced.kind
            && let TypedExprKind::Const(ConstVal::Fault(raw)) = inner.kind
            && !allowed_list.contains(&FaultId(raw))
        {
            self.err(span, "This value does not match declared optional returns.");
        }
    }

    pub(crate) fn check_static_ensure_on_return(
        &mut self,
        raw_expr: &Expr,
        coerced: &TypedExpr,
        ensures: &[ContractClause],
        span: Span,
    ) {
        if ensures.is_empty() || matches!(coerced.kind, TypedExprKind::OptionalErr(_)) {
            return;
        }
        let ret_cv = self.extract_const_val_from_typed(coerced).or_else(|| {
            let em = self.errors.len();
            let cv = self.eval_const_expr(raw_expr);
            self.errors.truncate(em);
            cv
        });
        let Some(cv) = ret_cv else {
            return;
        };
        let ret_val_ty = self.types.unwrap_optional(coerced.ty);
        let prev_v = self.ct_var_env.insert(String::from("__c3_ret_val"), cv);
        let prev_t = self
            .ct_var_types
            .insert(String::from("__c3_ret_val"), ret_val_ty);
        for c in ensures {
            let em = self.errors.len();
            let res = self.eval_const_expr(&c.cond);
            if self.errors.len() > em {
                self.errors.truncate(em);
                continue;
            }
            if let Some(val) = res
                && !super::const_is_truthy(&val)
            {
                let msg = if let Some(ref m) = c.msg {
                    format!("@ensure \"{}\" violated: '{m}'.", c.cond_text)
                } else {
                    format!("@ensure \"{}\" violated.", c.cond_text)
                };
                self.err(span, msg);
            }
        }
        if let Some(v) = prev_v {
            self.ct_var_env.insert(String::from("__c3_ret_val"), v);
        } else {
            self.ct_var_env.remove("__c3_ret_val");
        }
        if let Some(t) = prev_t {
            self.ct_var_types.insert(String::from("__c3_ret_val"), t);
        } else {
            self.ct_var_types.remove("__c3_ret_val");
        }
    }

    pub(crate) fn extract_const_val_from_typed(&self, expr: &TypedExpr) -> Option<ConstVal> {
        match &expr.kind {
            TypedExprKind::Const(cv) => Some(cv.clone()),
            TypedExprKind::OptionalOk(inner) => self.extract_const_val_from_typed(inner),
            TypedExprKind::Cast { expr: sub, to, .. } => match self.eval_typed_const_num(expr) {
                Some(EvalNum::Signed(v)) => Some(ConstVal::Int(v)),
                Some(EvalNum::Unsigned(u)) => Some(ConstVal::Uint(u)),
                Some(EvalNum::Float(f)) => Some(ConstVal::Float(f)),
                None => {
                    if *to == sub.ty {
                        self.extract_const_val_from_typed(sub)
                    } else {
                        None
                    }
                }
            },
            _ => match self.eval_typed_const_num(expr) {
                Some(EvalNum::Signed(v)) => Some(ConstVal::Int(v)),
                Some(EvalNum::Unsigned(u)) => Some(ConstVal::Uint(u)),
                Some(EvalNum::Float(f)) => Some(ConstVal::Float(f)),
                None => None,
            },
        }
    }

    pub(crate) fn check_macro_requires(
        &mut self,
        mdecl: &MacroDecl,
        caller_unit: usize,
        call_span: Span,
        allow_runtime_asserts: bool,
    ) -> Vec<TypedStmt> {
        let mut out = Vec::new();
        let Some(ref dc) = mdecl.doc_contracts else {
            return out;
        };
        for c in dc.clauses.iter().filter(|cl| !cl.is_ensure) {
            let em = self.errors.len();
            let ct_res = self.eval_const_expr(&c.cond);
            if self.errors.len() > em {
                if self.fatal_errors.is_empty() {
                    self.errors.truncate(em);
                } else {
                    continue;
                }
            } else if let Some(val) = ct_res {
                if !super::const_is_truthy(&val) {
                    let msg = if let Some(ref m) = c.msg {
                        format!("@require \"{}\" violated: '{m}'.", c.cond_text)
                    } else {
                        format!("@require \"{}\" violated.", c.cond_text)
                    };
                    self.err_in_unit(caller_unit, call_span, msg);
                }
                continue;
            }
            if allow_runtime_asserts && self.cur_fn_id.is_some() && !self.initializer.static_storage
            {
                out.push(self.build_contract_check(c));
            }
        }
        out
    }

    pub(crate) fn check_fn_static_requires(
        &mut self,
        fid: FnId,
        final_args: &[TypedExpr],
        call_span: Span,
    ) {
        let sig = self.fn_sigs[fid.0 as usize].clone();
        if sig.requires.is_empty() {
            return;
        }
        if let Some(start) = self.active_requires.iter().position(|id| *id == fid) {
            // A nested call in a requirement can re-enter this check.
            // The cycle is a declaration error, even if the caller later
            // discards diagnostics from a speculative constant fold.
            let (unit, at) = self
                .pending_fn_bodies
                .iter()
                .find(|(_, _, id, _)| *id == fid)
                .map_or((self.cur_unit_idx, call_span), |(_, unit, _, decl)| {
                    (*unit, decl.name_span)
                });
            let caller = core::mem::replace(&mut self.cur_unit_idx, unit);
            self.fatal_err(
                at,
                "Contract resolution exceeded the maximum depth for this function; remaining contracts will be ignored.",
            );
            self.cur_unit_idx = caller;
            // Report a cycle only once, including mutual recursion.
            for id in &self.active_requires[start..] {
                self.fn_sigs[id.0 as usize].requires.clear();
            }
            return;
        }
        let mut bound_names: Vec<(String, Option<ConstVal>, Option<TypeId>)> = Vec::new();
        for (p, arg) in sig.params.iter().zip(final_args.iter()) {
            let Some(ref pname) = p.name else {
                continue;
            };
            if let Some(cv) = self.extract_const_val_from_typed(arg) {
                let prev_v = self.ct_var_env.insert(pname.clone(), cv);
                let prev_t = self.ct_var_types.insert(pname.clone(), p.ty);
                bound_names.push((pname.clone(), prev_v, prev_t));
            }
        }
        if bound_names.is_empty() {
            return;
        }
        self.active_requires.push(fid);
        let saved_mod = core::mem::replace(&mut self.cur_mod, sig.module);
        for c in &sig.requires {
            if let Some(ref filter) = c.param_filter
                && !bound_names.iter().any(|(n, _, _)| n == filter)
            {
                continue;
            }
            // Only statically evaluate clauses whose referenced parameters are all constant.
            let non_const_param_used = sig.params.iter().any(|p| {
                p.name.as_ref().is_some_and(|pn| {
                    !bound_names.iter().any(|(bn, _, _)| bn == pn)
                        && expr_mentions_ident(&c.cond, pn)
                })
            });
            if non_const_param_used {
                continue;
            }
            let em = self.errors.len();
            let res = self.eval_const_expr(&c.cond);
            if self.errors.len() > em {
                self.errors.truncate(em);
                continue;
            }
            if let Some(val) = res
                && !super::const_is_truthy(&val)
            {
                let msg = if let Some(ref m) = c.msg {
                    format!("@require \"{}\" violated: '{m}'.", c.cond_text)
                } else {
                    format!("@require \"{}\" violated.", c.cond_text)
                };
                self.err(call_span, msg);
            }
        }
        self.cur_mod = saved_mod;
        self.active_requires.pop();
        for (name, prev_v, prev_t) in bound_names.into_iter().rev() {
            if let Some(v) = prev_v {
                self.ct_var_env.insert(name.clone(), v);
            } else {
                self.ct_var_env.remove(&name);
            }
            if let Some(t) = prev_t {
                self.ct_var_types.insert(name, t);
            } else {
                self.ct_var_types.remove(&name);
            }
        }
    }

    pub(crate) fn check_call_arg_inout_and_const(
        &mut self,
        mode: ParamInOutMode,
        arg: &TypedExpr,
        span: Span,
    ) {
        if matches!(mode, ParamInOutMode::Out | ParamInOutMode::InOut) {
            if self.expr_is_in_param_ref(arg) {
                self.err(
                    span,
                    "An 'in' parameter may not be passed into a function or macro as an 'out' or 'inout' argument.",
                );
                return;
            }
            if self.expr_is_const_ref_or_slice(arg) {
                self.err(
                    span,
                    "A const parameter may not be passed into a function or macro as an 'out' or 'inout' argument.",
                );
                return;
            }
        }
        if matches!(mode, ParamInOutMode::In | ParamInOutMode::InOut)
            && self.expr_is_out_param_ref(arg)
        {
            self.err(
                span,
                "An 'out' parameter may not be passed into a function or macro as an 'in' or 'inout' argument.",
            );
        }
    }

    pub(crate) fn expr_is_in_param_ref(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Local(lid) => self.local_inout.get(lid) == Some(&ParamInOutMode::In),
            TypedExprKind::Cast { expr: sub, .. } | TypedExprKind::Bitcast(sub) => {
                self.expr_is_in_param_ref(sub)
            }
            TypedExprKind::SliceMake { ptr, .. } => self.expr_is_in_param_ref(ptr),
            TypedExprKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub,
                lhs,
                ..
            } if self.types.is_ptr(expr.ty) => self.expr_is_in_param_ref(lhs),
            TypedExprKind::AddrOf(inner) => match &inner.kind {
                TypedExprKind::Deref(ptr) => self.expr_is_in_param_ref(ptr),
                TypedExprKind::Index { base, .. } => match &base.kind {
                    TypedExprKind::SlicePtr(sl) => self.slice_expr_is_direct_in_param(sl),
                    TypedExprKind::Local(lid) if self.types.is_ptr(base.ty) => {
                        self.local_inout.get(lid) == Some(&ParamInOutMode::In)
                    }
                    _ => false,
                },
                _ => false,
            },
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.expr_is_in_param_ref(val),
            _ => false,
        }
    }

    fn slice_expr_is_direct_in_param(&self, sl: &TypedExpr) -> bool {
        match &sl.kind {
            TypedExprKind::Local(lid) => self.local_inout.get(lid) == Some(&ParamInOutMode::In),
            TypedExprKind::SliceMake { ptr, .. } => self.ptr_from_direct_in_slice(ptr),
            TypedExprKind::Cast { expr: sub, .. } => self.slice_expr_is_direct_in_param(sub),
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.slice_expr_is_direct_in_param(val),
            _ => false,
        }
    }

    fn ptr_from_direct_in_slice(&self, ptr: &TypedExpr) -> bool {
        match &ptr.kind {
            TypedExprKind::SlicePtr(sl) => self.slice_expr_is_direct_in_param(sl),
            TypedExprKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub,
                lhs,
                ..
            } => self.ptr_from_direct_in_slice(lhs),
            TypedExprKind::Cast { expr: sub, .. } | TypedExprKind::Bitcast(sub) => {
                self.ptr_from_direct_in_slice(sub)
            }
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.ptr_from_direct_in_slice(val),
            _ => false,
        }
    }

    pub(crate) fn expr_is_out_param_ref(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Local(lid) => self.local_inout.get(lid) == Some(&ParamInOutMode::Out),
            TypedExprKind::Cast { expr: sub, .. } | TypedExprKind::Bitcast(sub) => {
                self.expr_is_out_param_ref(sub)
            }
            TypedExprKind::SliceMake { ptr, .. } => self.expr_is_out_param_ref(ptr),
            TypedExprKind::SlicePtr(sl) => self.expr_is_out_param_ref(sl),
            TypedExprKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub,
                lhs,
                ..
            } if self.types.is_ptr(expr.ty) => self.expr_is_out_param_ref(lhs),
            TypedExprKind::AddrOf(inner) => self.lvalue_is_out_param(inner),
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.expr_is_out_param_ref(val),
            _ => false,
        }
    }

    // C3 checks the directly indexed parameter, not an arbitrary expression
    // derived from it. wrap_deref_safety first saves the pointer in a temporary.
    fn indexed_parameter_mode(&self, obj: &TypedExpr) -> Option<ParamInOutMode> {
        let source = if let TypedExprKind::BlockExpr {
            stmts,
            value: Some(value),
        } = &obj.kind
            && let TypedExprKind::Deref(ptr) = &value.kind
            && let TypedExprKind::Local(id) = ptr.kind
            && let TypedStmtKind::VarInit {
                local,
                init: Some(init),
                ..
            } = &stmts.first()?.kind
            && *local == id
        {
            init
        } else if let TypedExprKind::Deref(ptr) = &obj.kind {
            ptr.as_ref()
        } else {
            obj
        };
        let TypedExprKind::Local(id) = source.kind else {
            return None;
        };
        self.local_inout.get(&id).copied()
    }

    pub(crate) fn check_out_param_index_read(&mut self, obj: &TypedExpr, span: Span) {
        if self.in_defined_probe || self.in_unevaluated_context || self.operand.writing {
            return;
        }
        // Plain dereferences already check the read in check_unary.
        if !matches!(obj.kind, TypedExprKind::Deref(_))
            && self.indexed_parameter_mode(obj) == Some(ParamInOutMode::Out)
        {
            self.err(span, "'out' parameters may not be read.");
        }
    }

    pub(crate) fn is_in_param_write_target(&self, lhs: &TypedExpr) -> bool {
        match &lhs.kind {
            TypedExprKind::Deref(ptr) => self.expr_is_in_param_ref(ptr),
            TypedExprKind::Field { base, .. } => self.is_in_param_write_target(base),
            TypedExprKind::Index { base, .. } => {
                if let TypedExprKind::SlicePtr(ref sl) = base.kind {
                    return self.slice_expr_is_direct_in_param(sl);
                }
                if self.types.is_ptr(base.ty) {
                    // `p[0] = 1` where `p: int*` (`[in] p`): forbidden when `p` is directly `[in]`
                    // or decayed from a dereferenced `[in]` array (`(*ap)[0] = 1`),
                    // not when `p` was loaded from `*pp` (`pp: int**` `[in]`).
                    return match &base.kind {
                        TypedExprKind::Local(lid) => {
                            self.local_inout.get(lid) == Some(&ParamInOutMode::In)
                        }
                        // Only a directly dereferenced array retains the contract
                        // after decay. C3 permits p.field[i] and p[0][i] writes.
                        TypedExprKind::AddrOf(inner) => {
                            self.indexed_parameter_mode(inner) == Some(ParamInOutMode::In)
                        }
                        TypedExprKind::Cast { expr: sub, .. } if !self.types.is_ptr(sub.ty) => {
                            self.is_in_param_write_target(sub)
                        }
                        _ => false,
                    };
                }
                self.is_in_param_write_target(base)
            }
            TypedExprKind::Cast { expr: sub, .. } => self.is_in_param_write_target(sub),
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.is_in_param_write_target(val),
            _ => false,
        }
    }

    pub(crate) fn lvalue_is_out_param(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Deref(ptr) => self.expr_is_out_param_ref(ptr),
            TypedExprKind::Field { base, .. } => self.lvalue_is_out_param(base),
            TypedExprKind::Index { base, .. } => {
                if let TypedExprKind::SlicePtr(ref sl) = base.kind {
                    return self.expr_is_out_param_ref(sl) || self.lvalue_is_out_param(sl);
                }
                if self.types.is_ptr(base.ty) {
                    return self.expr_is_out_param_ref(base);
                }
                self.lvalue_is_out_param(base)
            }
            TypedExprKind::Cast { expr: sub, .. } => self.lvalue_is_out_param(sub),
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.lvalue_is_out_param(val),
            _ => false,
        }
    }

    pub(crate) fn check_out_param_read(&mut self, expr: &TypedExpr, span: Span) {
        if self.in_defined_probe || self.in_unevaluated_context || self.operand.writing {
            return;
        }
        if self.lvalue_is_out_param(expr) {
            self.err(span, "'out' parameters may not be read.");
        }
    }

    pub(crate) fn is_const_slice_data(&self, sl: &TypedExpr) -> bool {
        if self
            .operators
            .contains_key(&(sl.ty, OperatorKind::IndexAssign))
        {
            return false;
        }
        match &sl.kind {
            TypedExprKind::StringLit(_) | TypedExprKind::BytesLit(_) => true,
            // Taking the address of an indexed constant can materialize
            // its slice descriptor. Only the backing array decides whether
            // an element is writable, e.g. a constant slice can refer to a
            // mutable global array.
            TypedExprKind::Global(gid) => {
                let g = &self.globals[gid.0 as usize];
                g.is_const
                    && !g.is_extern
                    && g.const_init.as_ref().is_some_and(|init| {
                        matches!(
                            init.kind,
                            TypedExprKind::Const(ConstVal::GlobalSlice { .. })
                                | TypedExprKind::StringLit(_)
                                | TypedExprKind::BytesLit(_)
                        ) && self.is_const_slice_data(init)
                    })
            }
            TypedExprKind::Const(ConstVal::GlobalSlice { gid, .. }) => {
                if *gid == u32::MAX {
                    false
                } else {
                    let g = &self.globals[*gid as usize];
                    g.is_const && !g.is_extern
                }
            }
            TypedExprKind::Local(lid) => self.const_locals.contains(lid),
            TypedExprKind::SliceMake { ptr, .. } => self.expr_is_const_ref_or_slice(ptr),
            TypedExprKind::Cast { expr: sub, .. } => self.is_const_slice_data(sub),
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.is_const_slice_data(val),
            _ => false,
        }
    }

    pub(crate) fn is_const_write_target(&self, lhs: &TypedExpr) -> bool {
        match &lhs.kind {
            TypedExprKind::Local(lid) => self.const_locals.contains(lid),
            TypedExprKind::Global(gid) => {
                let g = &self.globals[gid.0 as usize];
                g.is_const && !g.is_extern
            }
            TypedExprKind::EnumAssoc { .. } => true,
            TypedExprKind::Field { base, .. } => self.is_const_write_target(base),
            TypedExprKind::Index { base, .. } => {
                if let TypedExprKind::SlicePtr(ref sl) = base.kind {
                    return self.is_const_slice_data(sl);
                }
                if self.types.is_ptr(base.ty) {
                    // `const int* P = null; P[0] = 5;` is ALLOWED (`P` is const, not `*P`),
                    // unless `base` is an address into a const aggregate (`&CA[0]`).
                    return match &base.kind {
                        TypedExprKind::AddrOf(inner) => self.is_const_write_target(inner),
                        TypedExprKind::Cast { expr: sub, .. } if !self.types.is_ptr(sub.ty) => {
                            self.is_const_write_target(sub)
                        }
                        _ => false,
                    };
                }
                self.is_const_write_target(base)
            }
            TypedExprKind::Deref(ptr) => match &ptr.kind {
                TypedExprKind::AddrOf(inner) => self.is_const_write_target(inner),
                _ => false,
            },
            TypedExprKind::Cast { expr: sub, .. } => self.is_const_write_target(sub),
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.is_const_write_target(val),
            _ => false,
        }
    }

    pub(crate) fn expr_is_const_ref_or_slice(&self, expr: &TypedExpr) -> bool {
        if self
            .operators
            .contains_key(&(expr.ty, OperatorKind::IndexAssign))
        {
            return false;
        }
        if self.types.is_slice(expr.ty) {
            return self.is_const_slice_data(expr);
        }
        match &expr.kind {
            TypedExprKind::AddrOf(inner) => self.is_const_write_target(inner),
            TypedExprKind::SlicePtr(slice) => self.is_const_slice_data(slice),
            TypedExprKind::Const(ConstVal::GlobalAddr { gid, .. }) => {
                let g = &self.globals[*gid as usize];
                g.is_const && !g.is_extern
            }
            TypedExprKind::EnumAssoc { .. } => self.types.is_ptr(expr.ty),
            TypedExprKind::Local(lid) => self.const_locals.contains(lid),
            TypedExprKind::Cast { expr: sub, .. } | TypedExprKind::Bitcast(sub) => {
                self.expr_is_const_ref_or_slice(sub)
            }
            TypedExprKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub,
                lhs,
                ..
            } if self.types.is_ptr(expr.ty) => self.expr_is_const_ref_or_slice(lhs),
            TypedExprKind::BlockExpr {
                value: Some(val), ..
            } => self.expr_is_const_ref_or_slice(val),
            _ => false,
        }
    }

    pub(crate) fn check_lvalue_write_allowed(&mut self, lhs: &TypedExpr, span: Span) {
        if self.in_defined_probe {
            return;
        }
        if self.is_in_param_write_target(lhs) {
            self.err(span, "'in' parameters may not be assigned to.");
        } else if self.is_const_write_target(lhs) {
            self.err(span, "You cannot assign to an element of a constant.");
        }
    }

    pub(crate) fn check_discarded_stmt_expr(&mut self, raw_e: &Expr, checked: &TypedExpr) {
        if matches!(
            &raw_e.kind,
            ExprKind::Cast { ty, .. }
                if matches!(ty.kind, crate::c3::ast::TypeExprKind::Prim(crate::c3::ast::PrimType::Void))
        ) {
            return;
        }
        let call_attrs = self.direct_call_discard_flags(raw_e, checked);
        if self.types.is_optional(checked.ty) {
            let lifted_from_arg = self.lifted_call_result(checked).is_some();
            if matches!(raw_e.kind, ExprKind::Assign { .. }) && !lifted_from_arg {
                return;
            }
            if lifted_from_arg {
                self.err(
                    raw_e.span,
                    "The result of this call is optional due to its argument and cannot be discarded.",
                );
                return;
            }
            if let Some((_, true, _)) = call_attrs {
                return;
            }
            if let Some((_, _, is_macro)) = call_attrs {
                let kind_str = if is_macro { "macro" } else { "function" };
                self.err(
                    raw_e.span,
                    format!(
                        "An optional value was discarded: The {kind_str} returns '{}', which is an optional. You can either assign it to a variable or explicitly ignore it with '(void)'.",
                        self.types.type_name(checked.ty)
                    ),
                );
            } else {
                self.err(
                    raw_e.span,
                    "An optional value was discarded, you can assign it to a variable or use '(void)' to ignore it.",
                );
            }
            return;
        }
        if let Some((true, _, is_macro)) = call_attrs {
            let kind_str = if is_macro { "macro" } else { "function" };
            self.err(
                raw_e.span,
                format!("The called {kind_str} is marked `@nodiscard`."),
            );
            return;
        }
        if self.macro_depth == 0
            && matches!(
                raw_e.kind,
                ExprKind::Binary {
                    op: BinaryOp::Eq
                        | BinaryOp::Ne
                        | BinaryOp::Lt
                        | BinaryOp::Le
                        | BinaryOp::Gt
                        | BinaryOp::Ge,
                    ..
                }
            )
        {
            self.err(raw_e.span, "This equals check was discarded.");
        }
    }

    /// Returns `Some((is_nodiscard, is_maydiscard, is_macro))` when `raw_e` is a direct call.
    fn direct_call_discard_flags(
        &mut self,
        raw_e: &Expr,
        checked: &TypedExpr,
    ) -> Option<(bool, bool, bool)> {
        if let ExprKind::Call { callee, .. } = &raw_e.kind {
            if let Some((_, mdecl)) = self.resolve_macro_callee(callee, raw_e.span) {
                let attrs = self.expand_attrs(&mdecl.attrs);
                return Some((
                    super::has_attr(&attrs, "nodiscard"),
                    super::has_attr(&attrs, "maydiscard"),
                    true,
                ));
            }
            match &callee.kind {
                ExprKind::Ident(name) => {
                    if let Some(fid) = self.lookup_fn_in_scope(name) {
                        let s = &self.fn_sigs[fid.0 as usize];
                        return Some((s.is_nodiscard, s.is_maydiscard, false));
                    }
                }
                ExprKind::Path { segments, .. } if segments.len() >= 2 => {
                    let item = segments.last().unwrap();
                    let mpath = segments[..segments.len() - 1].join("::");
                    if let Some((_, fid)) = self.lookup_fn_qualified_with_mod(&mpath, item) {
                        let s = &self.fn_sigs[fid.0 as usize];
                        return Some((s.is_nodiscard, s.is_maydiscard, false));
                    }
                }
                ExprKind::TypeAccess { ty, name } => {
                    let rty = self.resolve_type(ty);
                    if let Some(flags) = self.lookup_method_discard_flags(rty, name) {
                        return Some(flags);
                    }
                }
                ExprKind::Field { base, name } => {
                    let rty = if let Some(tid) = self.try_resolve_expr_as_type_id(base) {
                        tid
                    } else {
                        let (be_ty, _) = self.with_speculative_probe(|this| {
                            let saved_in_def = this.in_defined_probe;
                            this.in_defined_probe = true;
                            let be = this.check_expr(base, None);
                            this.in_defined_probe = saved_in_def;
                            be.ty
                        });
                        self.types.unwrap_optional(be_ty)
                    };
                    if let Some(flags) = self.lookup_method_discard_flags(rty, name) {
                        return Some(flags);
                    }
                    if let crate::c3::types::TypeKind::Ptr(elem) = self.types.get(rty).kind
                        && let Some(flags) = self.lookup_method_discard_flags(elem, name)
                    {
                        return Some(flags);
                    }
                }
                _ => {}
            }
        }
        if let Some(fid) = extract_direct_callee_fn(checked) {
            let s = &self.fn_sigs[fid.0 as usize];
            return Some((s.is_nodiscard, s.is_maydiscard, false));
        }
        None
    }

    fn lookup_method_discard_flags(
        &mut self,
        rty: TypeId,
        name: &str,
    ) -> Option<(bool, bool, bool)> {
        let mut cands = alloc::vec![rty];
        let unw = self.types.unwrap_distinct(rty);
        if unw != rty {
            cands.push(unw);
        }
        for (_, anc) in self.types.inline_ancestors(rty) {
            if !cands.contains(&anc) {
                cands.push(anc);
            }
        }
        if unw != rty {
            for (_, anc) in self.types.inline_ancestors(unw) {
                if !cands.contains(&anc) {
                    cands.push(anc);
                }
            }
        }
        for cand in cands {
            if let Some((_, _, mdecl)) =
                self.macro_methods.get(&(cand, String::from(name))).cloned()
            {
                let attrs = self.expand_attrs(&mdecl.attrs);
                return Some((
                    super::has_attr(&attrs, "nodiscard"),
                    super::has_attr(&attrs, "maydiscard"),
                    true,
                ));
            }
            if let Some(&fid) = self.methods.get(&(cand, String::from(name))) {
                let s = &self.fn_sigs[fid.0 as usize];
                return Some((s.is_nodiscard, s.is_maydiscard, false));
            }
        }
        None
    }

    pub(crate) fn check_named_args_in_order<F>(&mut self, args: &[CallArg], mut find_param_idx: F)
    where
        F: FnMut(&str) -> Option<usize>,
    {
        let mut last_named_idx: Option<usize> = None;
        for a in args {
            let Some(ref aname) = a.name else {
                continue;
            };
            let Some(pi) = find_param_idx(aname) else {
                continue;
            };
            if let Some(prev) = last_named_idx
                && pi < prev
            {
                self.err(
                    a.span,
                    "Named arguments must always be declared in parameter order.",
                );
                return;
            }
            last_named_idx = Some(pi);
        }
    }

    /// Resolve a format index where the attribute is declared. Zero is
    /// the default only for the argument-less form.
    pub(super) fn format_index(&mut self, attrs: &[crate::c3::ast::Attribute]) -> Option<usize> {
        let attr = attrs.iter().find(|a| a.name == "format")?;
        let Some(e) = attr.args.first() else {
            return Some(0);
        };
        let index = match self.eval_const_expr(e) {
            Some(ConstVal::Int(n)) => usize::try_from(n).ok(),
            Some(ConstVal::Uint(n)) => usize::try_from(n).ok(),
            _ => None,
        };
        if index.is_none() {
            self.err(e.span, "Expected an integer compile time constant value.");
        }
        index
    }

    pub(crate) fn check_format_attr_call(
        &mut self,
        fmt_idx: usize,
        args: &[CallArg],
        param_offset: usize,
        va_start_param: Option<usize>,
    ) {
        if args.iter().any(|a| a.is_splat) {
            return;
        }
        let Some(arg_fmt_idx) = fmt_idx
            .checked_sub(param_offset)
            .filter(|&i| i < args.len())
        else {
            return;
        };
        if args.iter().take(arg_fmt_idx + 1).any(|a| a.name.is_some()) {
            return;
        }
        let Some(fmt_arg) = args.get(arg_fmt_idx) else {
            return;
        };
        let em = self.errors.len();
        let fmt_cv = self.with_initializer(
            super::InitializerContext {
                static_storage: false,
                ..self.initializer
            },
            |this| this.eval_const_expr(&fmt_arg.value),
        );
        self.errors.truncate(em);
        let Some(ConstVal::String(bytes) | ConstVal::Bytes(bytes)) = fmt_cv else {
            return;
        };
        let mut needed_va = 0usize;
        let len = bytes.len();
        let mut i = 0usize;
        while i < len {
            if bytes[i] != b'%' {
                i += 1;
                continue;
            }
            i += 1;
            if i >= len {
                self.err(
                    fmt_arg.span,
                    "Unexpected end of formatting string mid format declaration.",
                );
                return;
            }
            if bytes[i] == b'%' {
                i += 1;
                continue;
            }
            while i < len && matches!(bytes[i], b'-' | b'+' | b'0' | b'#' | b' ') {
                i += 1;
            }
            if i >= len {
                self.err(
                    fmt_arg.span,
                    "Unexpected end of formatting string mid format declaration.",
                );
                return;
            }
            if bytes[i] == b'*' {
                needed_va += 1;
                i += 1;
            } else {
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i >= len {
                self.err(
                    fmt_arg.span,
                    "Unexpected end of formatting string mid format declaration.",
                );
                return;
            }
            if bytes[i] == b'.' {
                i += 1;
                if i >= len {
                    self.err(
                        fmt_arg.span,
                        "Unexpected end of formatting string mid format declaration.",
                    );
                    return;
                }
                if bytes[i] == b'*' {
                    needed_va += 1;
                    i += 1;
                } else if bytes[i].is_ascii_digit() {
                    while i < len && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    self.err(
                        fmt_arg.span,
                        "Expected a format width or '*' in the format string but got another character.",
                    );
                    return;
                }
            }
            if i >= len {
                self.err(
                    fmt_arg.span,
                    "Unexpected end of formatting string mid format declaration.",
                );
                return;
            }
            let c = bytes[i];
            match c {
                b's' | b'c' | b'd' | b'X' | b'x' | b'B' | b'b' | b'o' | b'a' | b'A' | b'F'
                | b'f' | b'e' | b'E' | b'g' | b'G' | b'p' | b'H' | b'h' => {
                    needed_va += 1;
                    i += 1;
                }
                b'u' => {
                    self.err(
                        fmt_arg.span,
                        "Format strings do not support '%u'; use '%d' instead.",
                    );
                    return;
                }
                _ => {
                    if (32..127).contains(&c) {
                        self.err(
                            fmt_arg.span,
                            format!(
                                "Unexpected escape sequence '%{}' in format declaration.",
                                c as char
                            ),
                        );
                    } else {
                        self.err(fmt_arg.span, "Unexpected character in format declaration.");
                    }
                    return;
                }
            }
        }
        if let Some(va_p) = va_start_param
            && let Some(va_arg_start) = va_p.checked_sub(param_offset)
            && args.iter().take(va_arg_start).all(|a| a.name.is_none())
        {
            let vacount = args.get(va_arg_start..).map_or(0, |tail| {
                tail.iter().take_while(|a| a.name.is_none()).count()
            });
            if needed_va > vacount {
                self.err(
                    fmt_arg.span,
                    "Too few arguments were provided for the formatting string.",
                );
            } else if needed_va < vacount {
                self.err(
                    fmt_arg.span,
                    "Too many arguments were provided for the formatting string.",
                );
            }
        }
    }

    pub(crate) fn validate_builtin_call_rules(&mut self, name: &str, args: &[Expr], _span: Span) {
        match name {
            "atomic_fetch_nand" if args.len() >= 5 => {
                if let Some(extra) = args.get(5) {
                    self.err(extra.span, "Too many arguments.");
                }
                if !matches!(
                    self.eval_const_expr(&args[2]),
                    Some(ConstVal::Bool(_) | ConstVal::Int(_) | ConstVal::Uint(_))
                ) {
                    self.err(
                        args[2].span,
                        "'is_volatile' must be a compile time constant.",
                    );
                }
                match self.eval_const_int(&args[3]) {
                    Some(0..=6) => {}
                    Some(_) => self.err(args[3].span, "Expected a constant integer value < 7."),
                    None => self.err(args[3].span, "Ordering must be a compile time constant."),
                }
                self.check_builtin_align_arg(&args[4], true);
            }
            "unaligned_load" if args.len() >= 2 => {
                self.check_builtin_align_arg(&args[1], false);
            }
            "unaligned_store" if args.len() >= 3 => {
                self.check_builtin_align_arg(&args[2], false);
            }
            "memcpy" | "memcpy_inline" | "memmove" if args.len() >= 6 => {
                self.check_builtin_align_arg(&args[4], true);
                self.check_builtin_align_arg(&args[5], true);
            }
            "memset" | "memset_inline" if args.len() >= 5 => {
                self.check_builtin_align_arg(&args[4], true);
            }
            _ => {}
        }
    }

    fn check_builtin_align_arg(&mut self, arg: &Expr, allow_zero: bool) {
        let Some(v) = self.eval_const_int(arg) else {
            self.err(arg.span, "Expected a constant power-of-two alignment.");
            return;
        };
        if v == 0 {
            if !allow_zero {
                self.err(arg.span, "Alignment must not be zero.");
            }
            return;
        }
        if v < 0 || (v & (v - 1)) != 0 {
            self.err(arg.span, "Expected a power-of-two alignment.");
            return;
        }
        if v > MAX_BUILTIN_ALIGNMENT {
            self.err(
                arg.span,
                format!("Alignment must be less or equal to {MAX_BUILTIN_ALIGNMENT}."),
            );
        }
    }

    pub(crate) fn validate_static_initializer(
        &mut self,
        expr: &TypedExpr,
        owner_gid: Option<GlobalId>,
        span: Span,
        nonconst: &str,
    ) {
        if self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false)
        {
            return;
        }
        if !self.is_runtime_const_typed_expr(expr, owner_gid)
            && self.fold_initializer(expr).is_none()
        {
            self.err(span, nonconst);
        }
    }

    pub(crate) fn is_runtime_const_typed_expr(
        &self,
        expr: &TypedExpr,
        owner_gid: Option<GlobalId>,
    ) -> bool {
        match &expr.kind {
            TypedExprKind::OptionalOk(inner) | TypedExprKind::OptionalErr(inner) => {
                self.is_runtime_const_typed_expr(inner, owner_gid)
            }
            TypedExprKind::Const(cv) => match cv {
                ConstVal::GlobalAddr { gid, .. } | ConstVal::GlobalSlice { gid, .. } => {
                    *gid == u32::MAX || !self.globals[*gid as usize].is_tlocal
                }
                ConstVal::Member { .. } => false,
                _ => true,
            },
            TypedExprKind::StringLit(_)
            | TypedExprKind::CStringLit(_)
            | TypedExprKind::BytesLit(_)
            | TypedExprKind::FnRef(_) => true,
            TypedExprKind::Global(gid) => {
                if owner_gid == Some(*gid) {
                    return false;
                }
                let g = &self.globals[gid.0 as usize];
                (g.is_const || g.artificial) && !g.is_extern && !g.is_tlocal
            }
            TypedExprKind::Cast { expr: sub, to, .. } => {
                let ut = self.types.underlying_repr(*to);
                let uf = self.types.underlying_repr(sub.ty);
                if self.types.is_float(ut) != self.types.is_float(uf)
                    && (self.types.is_int(ut) || self.types.is_int(uf))
                {
                    return self.eval_typed_const_num(expr).is_some();
                }
                self.is_runtime_const_typed_expr(sub, owner_gid)
            }
            TypedExprKind::Bitcast(sub)
            | TypedExprKind::VectorSplat(sub)
            | TypedExprKind::SliceLen(sub)
            | TypedExprKind::SlicePtr(sub) => self.is_runtime_const_typed_expr(sub, owner_gid),
            TypedExprKind::Unary { expr: sub, .. } => {
                self.eval_typed_const_num(expr).is_some()
                    || self.is_runtime_const_typed_expr(sub, owner_gid)
            }
            TypedExprKind::Binary {
                op: BinaryOp::Add | BinaryOp::Sub,
                lhs,
                rhs,
            } if self.types.is_ptr(expr.ty) || self.types.is_int(expr.ty) => {
                self.is_runtime_const_typed_expr(lhs, owner_gid)
                    && self.is_runtime_const_typed_expr(rhs, owner_gid)
            }
            TypedExprKind::Binary { .. } => self.eval_typed_const_num(expr).is_some(),
            TypedExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.is_const_truthy_cond(cond) {
                    self.is_runtime_const_typed_expr(then_expr, owner_gid)
                } else if self.is_const_falsy_cond(cond) {
                    self.is_runtime_const_typed_expr(else_expr, owner_gid)
                } else {
                    false
                }
            }
            TypedExprKind::SliceMake { ptr, len } => {
                self.is_runtime_const_typed_expr(ptr, owner_gid)
                    && self.is_runtime_const_typed_expr(len, owner_gid)
            }
            TypedExprKind::AnyMake { ptr, typeid } => {
                self.is_runtime_const_typed_expr(ptr, owner_gid)
                    && self.is_runtime_const_typed_expr(typeid, owner_gid)
            }
            TypedExprKind::ArrayLit(items) => items
                .iter()
                .all(|it| self.is_runtime_const_typed_expr(it, owner_gid)),
            TypedExprKind::StructLit { fields } => fields
                .iter()
                .all(|fi| self.is_runtime_const_typed_expr(&fi.value, owner_gid)),
            // An integer recast does not initialize individual fields. A
            // wide bitstruct initializer can reside in a static object even
            // when its field has no immediate scalar representation.
            TypedExprKind::Field { base, bitfield, .. } => {
                (bitfield.is_none() || !self.int_recast(base))
                    && self.is_runtime_const_typed_expr(base, owner_gid)
            }
            TypedExprKind::Index { base, index, .. } => {
                // A fixed array is indexed through its address in HIR.
                // Knowing that address does not make its contents constant.
                let array = match &base.kind {
                    TypedExprKind::AddrOf(array) => array,
                    _ => base,
                };
                self.is_runtime_const_typed_expr(index, owner_gid)
                    && self.is_runtime_const_typed_expr(array, owner_gid)
            }
            TypedExprKind::AddrOf(inner) => self.is_addr_const_eval(inner, owner_gid),
            TypedExprKind::BlockExpr { stmts, value } => {
                let stmts_ok = stmts.iter().all(|s| match &s.kind {
                    TypedStmtKind::Nop => true,
                    TypedStmtKind::Expr(TypedExpr {
                        kind: TypedExprKind::Assign { lhs, rhs },
                        ..
                    }) => {
                        matches!(
                            lhs.kind,
                            TypedExprKind::Global(gid)
                                if self.globals[gid.0 as usize].artificial
                        ) && self.is_runtime_const_typed_expr(rhs, owner_gid)
                    }
                    _ => false,
                });
                stmts_ok
                    && value
                        .as_deref()
                        .is_some_and(|v| self.is_runtime_const_typed_expr(v, owner_gid))
            }
            _ => false,
        }
    }

    fn is_addr_const_eval(&self, inner: &TypedExpr, owner_gid: Option<GlobalId>) -> bool {
        if self.types.is_optional(inner.ty) {
            return false;
        }
        match &inner.kind {
            TypedExprKind::Global(gid) => !self.globals[gid.0 as usize].is_tlocal,
            TypedExprKind::Field { base, bitfield, .. } => {
                bitfield.is_none() && self.is_addr_const_eval(base, owner_gid)
            }
            TypedExprKind::Index { base, index, .. } => {
                if !self.is_runtime_const_typed_expr(index, owner_gid) {
                    return false;
                }
                if matches!(base.kind, TypedExprKind::SlicePtr(_)) || self.types.is_slice(base.ty) {
                    return false;
                }
                if self.types.is_ptr(base.ty) {
                    // Notice `coerce_expr` / array decay sometimes casts `Global(arr)` to `T*` via
                    // `AddrOf(Global(arr))` or `Cast`; `is_runtime_const_typed_expr` handles both.
                    return self.is_runtime_const_typed_expr(base, owner_gid);
                }
                self.is_addr_const_eval(base, owner_gid)
            }
            TypedExprKind::Deref(ptr) => self.is_runtime_const_typed_expr(ptr, owner_gid),
            TypedExprKind::Cast { expr: sub, .. } => {
                if self.types.is_ptr(inner.ty) {
                    self.is_runtime_const_typed_expr(sub, owner_gid)
                } else {
                    self.is_addr_const_eval(sub, owner_gid)
                }
            }
            TypedExprKind::Const(_)
            | TypedExprKind::ArrayLit(_)
            | TypedExprKind::StructLit { .. } => self.is_runtime_const_typed_expr(inner, owner_gid),
            _ => false,
        }
    }
}

pub(crate) fn expr_contains_rethrow(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Rethrow(_) => true,
        ExprKind::Lambda { .. } => false,
        ExprKind::Unary { expr: sub, .. }
        | ExprKind::ForceUnwrap(sub)
        | ExprKind::OptionalFault(sub)
        | ExprKind::Cast { expr: sub, .. }
        | ExprKind::Field { base: sub, .. }
        | ExprKind::Lengthof(sub) => expr_contains_rethrow(sub),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Elvis { lhs, rhs }
        | ExprKind::OptionalOr { lhs, rhs }
        | ExprKind::Assign { lhs, rhs, .. }
        | ExprKind::Index {
            base: lhs,
            index: rhs,
            ..
        } => expr_contains_rethrow(lhs) || expr_contains_rethrow(rhs),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            expr_contains_rethrow(cond)
                || expr_contains_rethrow(then_expr)
                || expr_contains_rethrow(else_expr)
        }
        ExprKind::Call { callee, args, .. } => {
            expr_contains_rethrow(callee) || args.iter().any(|a| expr_contains_rethrow(&a.value))
        }
        ExprKind::InitList(elems) | ExprKind::TypedInit { elems, .. } => {
            elems.iter().any(|el| expr_contains_rethrow(&el.value))
        }
        _ => false,
    }
}

fn expr_mentions_ident(expr: &Expr, target: &str) -> bool {
    match &expr.kind {
        ExprKind::Ident(n) => n == target,
        ExprKind::TypeProp { ty, .. } | ExprKind::TypeAccess { ty, .. } => matches!(
            &ty.kind,
            TypeExprKind::Named { path, .. } if path.len() == 1 && path[0] == target
        ),
        ExprKind::Unary {
            op: UnaryOp::AddrOf,
            ..
        } => false,
        ExprKind::Unary { expr: sub, .. }
        | ExprKind::ForceUnwrap(sub)
        | ExprKind::Rethrow(sub)
        | ExprKind::OptionalFault(sub)
        | ExprKind::Cast { expr: sub, .. }
        | ExprKind::Field { base: sub, .. }
        | ExprKind::Lengthof(sub) => expr_mentions_ident(sub, target),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Elvis { lhs, rhs }
        | ExprKind::OptionalOr { lhs, rhs }
        | ExprKind::Assign { lhs, rhs, .. }
        | ExprKind::Index {
            base: lhs,
            index: rhs,
            ..
        } => expr_mentions_ident(lhs, target) || expr_mentions_ident(rhs, target),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            expr_mentions_ident(cond, target)
                || expr_mentions_ident(then_expr, target)
                || expr_mentions_ident(else_expr, target)
        }
        ExprKind::Call { callee, args, .. } => {
            expr_mentions_ident(callee, target)
                || args.iter().any(|a| expr_mentions_ident(&a.value, target))
        }
        ExprKind::CtDefined(es) | ExprKind::Comma(es) | ExprKind::VectorLit(es) => {
            es.iter().any(|e| expr_mentions_ident(e, target))
        }
        ExprKind::InitList(elems) | ExprKind::TypedInit { elems, .. } => elems
            .iter()
            .any(|el| expr_mentions_ident(&el.value, target)),
        _ => false,
    }
}

impl Analyzer {
    pub(crate) fn is_extern_const_expr(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => self
                .lookup_global_in_scope(name)
                .and_then(|gid| self.globals.get(gid.0 as usize))
                .is_some_and(|g| g.is_const && g.is_extern),
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                self.lookup_global_qualified_with_mod(&prefix, leaf)
                    .and_then(|(_, gid)| self.globals.get(gid.0 as usize))
                    .is_some_and(|g| g.is_const && g.is_extern)
            }
            _ => false,
        }
    }

    pub(crate) fn validate_and_eval_is_generic(&mut self, tid: TypeId, arg: &Expr) -> bool {
        let extracted: Option<(Option<String>, &str)> = match &arg.kind {
            ExprKind::Ident(n) => Some((None, n.as_str())),
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && !segments.is_empty() => {
                let pref = (segments.len() > 1).then(|| segments[..segments.len() - 1].join("::"));
                segments.last().map(|s| (pref, s.as_str()))
            }
            ExprKind::TypeProp {
                ty: arg_ty,
                prop: arg_prop,
                ..
            } if arg_prop == "typeid" => match &arg_ty.kind {
                TypeExprKind::Named { path, generic_args }
                    if generic_args.is_empty() && !path.is_empty() =>
                {
                    let pref = (path.len() > 1).then(|| path[..path.len() - 1].join("::"));
                    path.last().map(|s| (pref, s.as_str()))
                }
                _ => None,
            },
            _ => None,
        };
        let Some((prefix_opt, name)) = extracted else {
            self.err(arg.span, "'is_generic' requires a generic type name.");
            return false;
        };
        let is_known_generic = self.builtin_generic_items.contains_key(name)
            || self.generic_items.keys().any(|(_, n)| n == name)
            || self.generic_templates.values().any(|tmpl| {
                tmpl.sections
                    .iter()
                    .any(|(_, s)| super::section_defines_symbol(s, name))
            })
            || prefix_opt
                .as_deref()
                .is_some_and(|p| self.find_generic_template(p).is_some());
        if !is_known_generic {
            self.err(arg.span, format!("'{name}' is not a generic type."));
            return false;
        }
        self.type_is_generic_of(tid, Some(name))
    }
}

fn extract_direct_callee_fn(expr: &TypedExpr) -> Option<FnId> {
    match &expr.kind {
        TypedExprKind::Call {
            callee: crate::c3::hir::Callee::Direct(fid),
            ..
        } => Some(*fid),
        TypedExprKind::BlockExpr {
            value: Some(val), ..
        } => extract_direct_callee_fn(val),
        TypedExprKind::OptionalOk(inner) | TypedExprKind::Cast { expr: inner, .. } => {
            extract_direct_callee_fn(inner)
        }
        _ => None,
    }
}
