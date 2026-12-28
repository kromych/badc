//! Evaluation of function calls and parameter result types.

use super::super::comptime_val::*;
use super::super::options::Operand;
use super::super::{CallModifier, CallSite, EvalSite, Sema};
use super::{EvalFlow, EvalFrame, EvalMode, EvalStop, LocalSlot, const_env};
use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// What gives a call's arguments their result types.
#[derive(Clone, Copy)]
enum ParamTypes<'a> {
    /// The parameters of a function's declaration.
    Declared(&'a FnTemplateKey),
    /// Those of a function type, for a call through a pointer.
    OfType(&'a FnTypeInfo),
    /// The callee is no function; the call is an error.
    Unknown,
}

impl Sema {
    /// Execute a Zig function template at compile time with concrete comptime arguments.
    pub fn call_comptime_fn(
        &mut self,
        key: &FnTemplateKey,
        args: &[TypedComptime],
        site: CallSite,
    ) -> Option<TypedComptime> {
        self.call_fn_in(EvalMode::COMPTIME, &mut None, key, args, site)
    }

    fn call_fn_in(
        &mut self,
        mode: EvalMode,
        stop: &mut EvalStop,
        key: &FnTemplateKey,
        args: &[TypedComptime],
        site: CallSite,
    ) -> Option<TypedComptime> {
        self.nested(site, |s| s.call_comptime_fn_at(mode, stop, key, args, site))
    }

    fn call_comptime_fn_at(
        &mut self,
        mode: EvalMode,
        stop: &mut EvalStop,
        key: &FnTemplateKey,
        args: &[TypedComptime],
        site: CallSite,
    ) -> Option<TypedComptime> {
        self.eval_steps += 1;
        if self.eval_steps > self.eval_quota {
            self.err(
                site.file,
                site.span,
                "comptime evaluation exceeded branch quota",
            );
            return None;
        }
        let decl = self.files[key.file.0 as usize].ast.decl(key.decl).clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return None;
        };
        let body_expr = fdecl.body?;

        // The call is memoized by its arguments coerced to the parameter
        // types, unless one reaches a `comptime var`, which can change between
        // calls; a constant's slot cannot.
        let mut env = BTreeMap::new();
        let (mut memo_args, mut has_slot_arg) = (Vec::with_capacity(args.len()), false);
        for (i, p) in fdecl.proto.params.iter().enumerate() {
            let Some(arg) = args.get(i).cloned() else {
                break;
            };
            let coerced = match p.ty {
                _ if let Some(ty) = self.signature_type(key, Some(i)) => {
                    self.coerce_comptime(site.file, site.span, arg, ty)
                }
                ParamType::Expr(te) => {
                    if let Some(pty) = self.eval_type_expr(key.file, key.container, &env, te) {
                        self.coerce_comptime(site.file, site.span, arg, pty)
                    } else {
                        arg
                    }
                }
                ParamType::Anytype => arg,
            };
            has_slot_arg |= coerced.val.refs_comptime_var(&self.heap);
            memo_args.push((coerced.ty, coerced.val.to_key()));
            if let Some(ref pname) = p.name {
                env.insert(pname.clone(), LocalSlot::Const(coerced));
            }
        }
        let memo_key = (key.clone(), memo_args);
        if !has_slot_arg && let Some(cached) = self.comptime_fn_memo.get(&memo_key).cloned() {
            return Some(cached);
        }
        let diags = self.reports;
        let inferred = self
            .infers_error_set(key.file, fdecl.proto.ret_ty)
            .then(|| {
                // Inference may analyze a runtime body. An inline argument
                // pointing into this frame must then be a runtime parameter.
                let specs: Vec<_> = (args.iter())
                    .enumerate()
                    .map(|(i, a)| {
                        let known = !a.val.holds_runtime()
                            && (!a.val.refs_comptime_var(&self.heap)
                                || fdecl.proto.params.get(i).is_some_and(|p| p.is_comptime)
                                || self.comptime_only(a.ty));
                        (a.ty, known.then(|| a.clone()))
                    })
                    .collect();
                let (_, _, memo) = self.instance_params(key, &fdecl.proto, &specs, site)?;
                Some(self.inferred_error_set(&memo, &specs))
            });
        // The type of a run-time call does not depend on the values of its
        // run-time arguments.
        let mut typed_env = None;
        if mode.type_only && !site.inline && !self.is_inline_fn(key) {
            let env = typed_env.insert(env.clone());
            for p in fdecl.proto.params.iter().filter(|p| !p.is_comptime) {
                if let Some(name) = &p.name
                    && let Some(LocalSlot::Const(v)) = env.get_mut(name)
                    && !self.comptime_only(v.ty)
                {
                    v.val = ComptimeVal::RuntimeValue;
                }
            }
        }
        let env_of_type = typed_env.as_ref().unwrap_or(&env);
        let ret_ty =
            self.instance_return_type(key, env_of_type, fdecl.proto.ret_ty, inferred.flatten());
        if self.reports > diags {
            return None;
        }
        // The fields of the result type are resolved to tell.
        let ret_comptime_only = ret_ty.is_some_and(|t| self.comptime_only(t));
        // An @TypeOf operand is analyzed, not evaluated: only a call whose
        // result has no run-time representation runs.
        if mode.type_only
            && let Some(rt) = ret_ty
            && (!ret_comptime_only || args.iter().any(|a| a.val.holds_runtime()))
        {
            return Some(TypedComptime::new(rt, ComptimeVal::RuntimeValue));
        }
        // In a run-time context a call to a function that is not `inline` is a
        // run-time call unless its result type is comptime-only.
        let inline = site.inline || self.is_inline_fn(key);
        if mode.folding_runtime && ret_ty.is_some() && !ret_comptime_only && !inline {
            return None;
        }
        let mut frame = EvalFrame::new(&env);
        frame.ret_ty = ret_ty;
        let fn_name = fdecl.proto.name.as_deref().unwrap_or_default();
        frame.type_name = self.fn_type_name(key.container, fn_name, args);
        // A call returning a comptime-only type is comptime wherever it is made.
        frame.mode = EvalMode {
            folding_runtime: mode.folding_runtime && !ret_comptime_only,
            ..mode
        };
        let flow = self.eval_expr_flow(key.file, key.container, &mut frame, body_expr, ret_ty);
        let result = match flow {
            EvalFlow::Return(v) | EvalFlow::Value(v) => {
                let v = if let Some(rt) = ret_ty {
                    self.coerce_comptime(site.file, site.span, v, rt)
                } else {
                    v
                };
                Some(v)
            }
            _ => {
                *stop = frame.stop;
                None
            }
        };
        // Cache pure type-returning or non-mutating results (especially `fn(...) type`).
        if !has_slot_arg
            && self.reports == diags
            && let Some(ref res) = result
            && (ret_ty == Some(TypeId::TYPE) || res.ty == TypeId::TYPE)
        {
            self.comptime_fn_memo.insert(memo_key, res.clone());
        }
        result
    }

    /// `@call` at comptime: the call it stands for, over the argument tuple's
    /// value. At comptime `.always_tail` makes a plain call, and
    /// `.never_inline` and `.never_tail` are errors; while run-time code is
    /// folded, a modifier not yet known evaluates it as a plain call.
    fn eval_call_builtin(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        args: [ExprId; 3],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        let at = self.files[file.0 as usize].ast.expr(args[0]).span;
        let opt = super::super::options::CALL_MODIFIER;
        let m = match self.builtin_option((file, cid), frame, args[0], opt, false) {
            Operand::Known(cv) => match self.call_modifier(file, at, &cv) {
                Some(CallModifier::NeverInline | CallModifier::NeverTail)
                    if !frame.mode.folding_runtime =>
                {
                    let name = self.enum_tag_name(&cv).unwrap_or_default();
                    let msg = format!("unable to perform '{name}' call at compile-time");
                    self.err(file, at, msg);
                    return EvalFlow::Err;
                }
                Some(m @ (CallModifier::CompileTime | CallModifier::AlwaysInline)) => m,
                Some(_) => CallModifier::Auto,
                None => return EvalFlow::Err,
            },
            Operand::Runtime => CallModifier::Auto,
            Operand::Failed => return EvalFlow::Err,
        };
        if self.tuple_literal_elems(file, args[2]).is_some() {
            let node = self.call_builtin_node(file, (args, span.start), 0, false, m);
            return self.eval_expr_flow(file, cid, frame, node, target_ty);
        }
        let tv = match self.eval_expr_flow(file, cid, frame, args[2], None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let len = match self.types.get(tv.ty) {
            TypeKind::Struct(s) if s.is_tuple => s.fields.len(),
            _ => {
                let name = self.types.type_name(tv.ty);
                self.err(
                    file,
                    span,
                    format!("`@call` takes an argument tuple, not `{name}`"),
                );
                return EvalFlow::Err;
            }
        };
        frame.push_scope();
        frame.insert(String::from(super::super::CALL_ARGS), LocalSlot::Const(tv));
        let node = self.call_builtin_node(file, (args, span.start), len, true, m);
        let flow = self.eval_expr_flow(file, cid, frame, node, target_ty);
        frame.pop_scope();
        flow
    }

    pub(super) fn eval_builtin_call(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let EvalSite { file, cid, span } = site;
        if name == "call"
            && let &[modifier, callee, tuple] = args
        {
            return self.eval_call_builtin(site, frame, [modifier, callee, tuple], target_ty);
        }
        if matches!(name, "memcpy" | "memmove") && args.len() >= 2 {
            let dst = match self.eval_expr_flow(file, cid, frame, args[0], None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            let src = match self.eval_expr_flow(file, cid, frame, args[1], None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            self.exec_comptime_memcpy(&dst, &src);
            return EvalFlow::Value(TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
        }
        let res =
            self.eval_comptime_builtin(EvalSite { file, cid, span }, frame, name, args, target_ty);
        match (frame.arg_flow.take(), res) {
            (Some(flow), _) => flow,
            (None, Some(v)) => EvalFlow::Value(v),
            (None, None) => EvalFlow::Err,
        }
    }

    /// The call `callee_expr(arg_exprs)` at `call`, an inline call when an
    /// `.always_inline` modifier makes it one.
    pub(super) fn eval_comptime_call(
        &mut self,
        (call, cid): (CallSite, ContainerId),
        frame: &mut EvalFrame,
        callee_expr: ExprId,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> EvalFlow {
        let (file, span) = (call.file, call.span);
        // Check for method call `obj.method(args...)` or decl-literal call `.method(args...)`.
        let ce = self.files[file.0 as usize].ast.expr(callee_expr).clone();
        if let ExprKind::EnumLiteral(ref mname) = ce.kind
            && let Some(tt) = target_ty
            && let Some(tcid) = self
                .types
                .container_id_of(self.types.decl_literal_scope(tt))
            && let Some(key) = self
                .resolve_container_decl(tcid, mname)
                .and_then(|b| b.fn_template(&self.types).cloned())
        {
            let callee = ParamTypes::Declared(&key);
            let vals = match self.eval_call_args(file, cid, frame, callee, vec![], arg_exprs) {
                Ok(vals) => vals,
                Err(flow) => return flow,
            };
            return match self.call_fn_in(frame.mode, &mut frame.stop, &key, &vals, call) {
                Some(v) => EvalFlow::Value(v),
                None => EvalFlow::Err,
            };
        }
        if let ExprKind::Field { base, name, .. } = ce.kind {
            let base_val = match self.eval_expr_flow(file, cid, frame, base, None) {
                EvalFlow::Value(v) => v,
                other => return other,
            };
            // Namespace call: `Mod.func(...)` (base is `Type`).
            if base_val.ty == TypeId::TYPE {
                let target_t = match base_val.val.as_type() {
                    Some(t) => t,
                    None => return EvalFlow::Err,
                };
                if let Some(tcid) = self.types.container_id_of(target_t)
                    && let Some(key) = self
                        .resolve_container_decl(tcid, &name)
                        .and_then(|b| b.fn_template(&self.types).cloned())
                {
                    let callee = ParamTypes::Declared(&key);
                    let vals =
                        match self.eval_call_args(file, cid, frame, callee, vec![], arg_exprs) {
                            Ok(vals) => vals,
                            Err(flow) => return flow,
                        };
                    return match self.call_fn_in(frame.mode, &mut frame.stop, &key, &vals, call) {
                        Some(v) => EvalFlow::Value(v),
                        None => EvalFlow::Err,
                    };
                }
            } else {
                // Method call: `val.method(args...)` where `val` is a struct/enum/union (or pointer to one).
                let recv_struct_ty = match self.types.get(base_val.ty) {
                    TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                    _ => base_val.ty,
                };
                if let Some(tcid) = self.types.container_id_of(recv_struct_ty)
                    && let Some(binding) = self.resolve_container_decl(tcid, &name)
                    && (binding.fn_template(&self.types).is_some()
                        || frame.mode.type_only && binding.extern_fn().is_some())
                {
                    let key = binding.fn_template(&self.types);
                    let sig = binding
                        .extern_fn()
                        .and_then(|(_, ty)| match self.types.get(ty) {
                            TypeKind::Fn(sig) => Some(sig.clone()),
                            _ => None,
                        });
                    let first = match key {
                        Some(k) => self.param_result_type(k, 0, &[]),
                        None => sig.as_ref().and_then(|f| f.params.first().copied()),
                    };
                    let needs_ptr = first.is_some_and(|ty| {
                        matches!(self.types.get(self.receiver_type(ty)), TypeKind::Pointer(_))
                    });
                    let self_arg = if needs_ptr
                        && !matches!(self.types.get(base_val.ty), TypeKind::Pointer(_))
                    {
                        if let Some((slot, path, elem_ty, attrs)) =
                            self.resolve_var_place(file, cid, frame, base)
                        {
                            let pty = self.types.place_ptr(elem_ty, attrs);
                            TypedComptime::new(
                                pty,
                                ComptimeVal::Ptr(ComptimePtr::Slot {
                                    slot,
                                    path,
                                    offset: 0,
                                }),
                            )
                        } else if let Some((id, offset, ty, attrs)) =
                            self.resolve_comptime_global_lvalue(file, cid, frame, base)
                        {
                            // A global receiver is its own place, not a copy.
                            let pty = self.types.place_ptr(ty, attrs);
                            TypedComptime::new(pty, self.global_addr(id, offset))
                        } else if self.in_runtime_local(file, frame, base) {
                            // An implicit address in a method call has the
                            // same qualifiers as an explicit `&receiver`.
                            let attrs = self.runtime_place_attrs(file, cid, frame, base);
                            let pty = self.types.place_ptr(base_val.ty, attrs);
                            TypedComptime::new(pty, ComptimeVal::RuntimeValue)
                        } else {
                            let pty = self.types.intern_one_ptr(base_val.ty, true);
                            TypedComptime::new(
                                pty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: Box::new(base_val.val),
                                    ty: base_val.ty,
                                }),
                            )
                        }
                    } else if !needs_ptr
                        && matches!(self.types.get(base_val.ty), TypeKind::Pointer(_))
                    {
                        let deref = self
                            .read_comptime_ptr(&base_val.val, recv_struct_ty)
                            .unwrap_or(base_val.val);
                        TypedComptime::new(recv_struct_ty, deref)
                    } else {
                        base_val
                    };
                    let Some(key) = key else {
                        let Some(mut sig) = sig.filter(|f| !f.params.is_empty()) else {
                            self.err(file, span, "method requires a receiver parameter");
                            return EvalFlow::Err;
                        };
                        self.coerce_comptime(file, ce.span, self_arg, sig.params.remove(0));
                        return self.eval_call_type(file, cid, frame, span, &sig, arg_exprs);
                    };
                    let (callee, first) = (ParamTypes::Declared(key), vec![self_arg]);
                    let vals = match self.eval_call_args(file, cid, frame, callee, first, arg_exprs)
                    {
                        Ok(vals) => vals,
                        Err(flow) => return flow,
                    };
                    return match self.call_fn_in(frame.mode, &mut frame.stop, key, &vals, call) {
                        Some(v) => EvalFlow::Value(v),
                        None => EvalFlow::Err,
                    };
                }
            }
        }

        let callee_val = match self.eval_expr_flow(file, cid, frame, callee_expr, None) {
            EvalFlow::Value(v) => v,
            other => return other,
        };
        let key = callee_val.fn_template(&self.types);
        let fn_ty = match self.types.get(callee_val.ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => callee_val.ty,
        };
        let sig = match self.types.get(fn_ty) {
            TypeKind::Fn(sig) => Some(sig.clone()),
            _ => None,
        };
        if frame.mode.type_only
            && key.is_none()
            && let Some(sig) = &sig
            && !sig.is_generic(&self.types)
        {
            return self.eval_call_type(file, cid, frame, span, sig, arg_exprs);
        }
        let callee = match (key, &sig) {
            (Some(key), _) => ParamTypes::Declared(key),
            (None, Some(sig)) => ParamTypes::OfType(sig),
            (None, None) => ParamTypes::Unknown,
        };
        let vals = match self.eval_call_args(file, cid, frame, callee, vec![], arg_exprs) {
            Ok(vals) => vals,
            Err(flow) => return flow,
        };
        if let Some(key) = key {
            return match self.call_fn_in(frame.mode, &mut frame.stop, key, &vals, call) {
                Some(v) => EvalFlow::Value(v),
                None => EvalFlow::Err,
            };
        }
        match callee_val.val {
            ComptimeVal::FnConcrete(fid) | ComptimeVal::Ptr(ComptimePtr::Fn(fid))
                if let Some((key, bound)) = self.fn_origins.get(&fid).cloned() =>
            {
                let mut runtime = vals.into_iter();
                let args: Vec<_> = (bound.into_iter())
                    .map_while(|b| b.or_else(|| runtime.next()))
                    .collect();
                match self.call_fn_in(frame.mode, &mut frame.stop, &key, &args, call) {
                    Some(v) => EvalFlow::Value(v),
                    None => EvalFlow::Err,
                }
            }
            _ => {
                self.err(file, span, "expression is not callable at comptime");
                EvalFlow::Err
            }
        }
    }

    /// A call through an extern declaration or a function pointer in
    /// `@TypeOf` has a signature but need not have a body to evaluate.
    fn eval_call_type(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        span: Span,
        sig: &FnTypeInfo,
        args: &[ExprId],
    ) -> EvalFlow {
        let n = sig.params.len();
        if args.len() < n || !sig.is_varargs && args.len() != n {
            let min = if sig.is_varargs { "at least " } else { "" };
            self.err(
                file,
                span,
                format!("expected {min}{n} argument(s), found {}", args.len()),
            );
            return EvalFlow::Err;
        }
        for (i, &arg) in args.iter().enumerate() {
            let target = sig.params.get(i).copied();
            let val = match self.eval_expr_flow(file, cid, frame, arg, target) {
                EvalFlow::Value(v) => v,
                flow => return flow,
            };
            if let Some(ty) = target {
                let at = self.files[file.0 as usize].ast.expr(arg).span;
                self.coerce_comptime(file, at, val, ty);
            }
        }
        EvalFlow::Value(TypedComptime::new(sig.ret, ComptimeVal::RuntimeValue))
    }

    /// Appends the values of `arg_exprs` to `vals`, each evaluated with its
    /// parameter's type in `callee` as the result type when that type resolves.
    fn eval_call_args(
        &mut self,
        file: FileId,
        cid: ContainerId,
        frame: &mut EvalFrame,
        callee: ParamTypes<'_>,
        mut vals: Vec<TypedComptime>,
        arg_exprs: &[ExprId],
    ) -> Result<Vec<TypedComptime>, EvalFlow> {
        for &ae in arg_exprs {
            let target = match callee {
                ParamTypes::Declared(key) => self.param_result_type(key, vals.len(), &vals),
                ParamTypes::OfType(sig) => {
                    (sig.params.get(vals.len()).copied()).filter(|&t| t != TypeId::GENERIC)
                }
                ParamTypes::Unknown => None,
            };
            match self.eval_expr_flow(file, cid, frame, ae, target) {
                EvalFlow::Value(v) => vals.push(v),
                other => return Err(other),
            }
        }
        Ok(vals)
    }

    /// The type of parameter `idx` of `key` over the arguments `prior` before
    /// it, or `None` for `anytype` and a type that does not resolve.
    fn param_result_type(
        &mut self,
        key: &FnTemplateKey,
        idx: usize,
        prior: &[TypedComptime],
    ) -> Option<TypeId> {
        if let Some(t) = self.signature_type(key, Some(idx)) {
            return Some(t);
        }
        let DeclKind::Fn(fdecl) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
            return None;
        };
        let ParamType::Expr(te) = fdecl.proto.params.get(idx)?.ty else {
            return None;
        };
        let names: Vec<_> = fdecl.proto.params[..idx]
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let env: BTreeMap<_, _> = (names.into_iter().zip(prior))
            .filter_map(|(n, v)| Some((n?, v.clone())))
            .collect();
        let cp = self.checkpoint();
        let ty = self.eval_type_expr(key.file, key.container, &const_env(&env), te);
        if self.reported_since(cp) {
            self.rollback(cp);
            return None;
        }
        ty.filter(|&t| t != TypeId::GENERIC)
    }
}
