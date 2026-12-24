//! Callee resolution, arguments, calling conventions, and inlining.

use super::super::comptime_val::*;
use super::super::eval::const_env;
use super::super::options::{self, BuiltinOption};
use super::super::{CALL_ARGS, CallModifier, CallPos, DeclBinding};
use super::{CallerState, FnAnalyzer, InlineFrame, LocalEntry, ResultLoc, Scope};
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    /// The function a decl literal callee `.name` names in `target_ty`.
    pub(super) fn decl_literal_fn(
        &mut self,
        callee_expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<FnTemplateKey> {
        self.decl_literal_binding(callee_expr, target_ty)?
            .fn_template(&self.sema.types)
            .cloned()
    }

    /// The declaration a decl literal callee `.name` names in `target_ty`.
    fn decl_literal_binding(
        &mut self,
        callee_expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<DeclBinding> {
        let ExprKind::EnumLiteral(mname) = &self.sema.files[self.file.0 as usize]
            .ast
            .expr(callee_expr)
            .kind
        else {
            return None;
        };
        let mname = mname.clone();
        let scope = self.sema.types.decl_literal_scope(target_ty?);
        let tcid = self.sema.types.container_id_of(scope)?;
        self.sema.resolve_container_decl(tcid, &mname)
    }

    pub(super) fn check_call(
        &mut self,
        callee_expr: ExprId,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
        let ce = self.sema.files[self.file.0 as usize]
            .ast
            .expr(callee_expr)
            .clone();

        // 1. Decl literal call: `.init(args...)` inferred from `target_ty`
        let decl = self.decl_literal_binding(callee_expr, target_ty);
        if let Some(key) = decl
            .as_ref()
            .and_then(|b| b.fn_template(&self.sema.types).cloned())
        {
            return self.call_fn_template(&key, None, arg_exprs, target_ty, pos);
        }
        if let Some((id, ty)) = decl.as_ref().and_then(DeclBinding::extern_fn) {
            return self.call_extern_fn(id, ty, None, arg_exprs, pos);
        }

        // 2. Method call (`obj.method(...)`) or namespace call (`Mod.func(...)`).
        if let ExprKind::Field {
            base,
            name,
            name_at,
        } = ce.kind.clone()
        {
            // Check namespace call first (comptime `Type` base).
            if let Some(cv) = self.try_eval_comptime(base, None)
                && cv.ty == TypeId::TYPE
                && let Some(target_t) = cv.val.as_type()
                && let Some(tcid) = self.sema.types.container_id_of(target_t)
                && let Some(binding) = self.sema.resolve_container_decl(tcid, &name)
            {
                return self.call_binding(binding, arg_exprs, target_ty, pos);
            }

            // Runtime receiver method call: `recv.method(args...)`
            let recv_ct = self.try_eval_comptime(base, None);
            let recv_hir = self.check_expr(base, None);
            let recv_struct_ty = match self.sema.types.get(recv_hir.ty) {
                TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                _ => recv_hir.ty,
            };
            let method = (self.sema.types.container_id_of(recv_struct_ty))
                .and_then(|tcid| self.sema.resolve_container_decl(tcid, &name));
            if let Some(key) = method
                .as_ref()
                .and_then(|b| b.fn_template(&self.sema.types).cloned())
            {
                return self.call_fn_template(
                    &key,
                    Some((recv_hir, recv_ct)),
                    arg_exprs,
                    target_ty,
                    pos,
                );
            }
            if let Some((id, ty)) = method.as_ref().and_then(DeclBinding::extern_fn) {
                return self.call_extern_fn(id, ty, Some(recv_hir), arg_exprs, pos);
            }
            if let Some(h) = self.call_known_fn(callee_expr, arg_exprs, target_ty, pos) {
                return h;
            }
            // Otherwise, `obj.fn_ptr_field(args...)`
            let field_hir = self.check_field(base, (&name, name_at), None, span);
            return self.call_indirect(field_hir, arg_exprs, pos);
        }

        // 3. Direct identifier call (`foo(args...)`).
        if let ExprKind::Ident(ref name) = ce.kind {
            if self.lookup_local(name).is_none() {
                if let Some(binding) = self.sema.lookup_lexical(self.cid, name) {
                    return self.call_binding(binding, arg_exprs, target_ty, pos);
                }
            } else if let Some(LocalEntry::Comptime(cv)) = self.lookup_local(name) {
                return self.call_binding(DeclBinding::Comptime(cv), arg_exprs, target_ty, pos);
            }
        }

        // 4. Indirect call through function pointer or comptime-resolved template.
        if !matches!(ce.kind, ExprKind::Call { .. })
            && let Some(h) = self.call_known_fn(callee_expr, arg_exprs, target_ty, pos)
        {
            return h;
        }
        let cal = self.check_expr(callee_expr, None);
        self.call_indirect(cal, arg_exprs, pos)
    }

    fn call_binding(
        &mut self,
        binding: DeclBinding,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
        pos: CallPos,
    ) -> HirExpr {
        if let Some(key) = binding.fn_template(&self.sema.types) {
            return self.call_fn_template(key, None, arg_exprs, target_ty, pos);
        }
        if let Some((id, ty)) = binding.extern_fn() {
            return self.call_extern_fn(id, ty, None, arg_exprs, pos);
        }
        let callee = self.binding_to_hir(binding, None, pos.span);
        self.call_indirect(callee, arg_exprs, pos)
    }

    /// A callee that is a comptime-known function body, such as a field of a
    /// comptime-known struct, is called directly, generic or not.
    fn call_known_fn(
        &mut self,
        callee_expr: ExprId,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
        pos: CallPos,
    ) -> Option<HirExpr> {
        let cv = self.try_eval_comptime(callee_expr, None)?;
        if let Some(key) = cv.fn_template(&self.sema.types) {
            return Some(self.call_fn_template(key, None, arg_exprs, target_ty, pos));
        }
        match cv.val {
            ComptimeVal::ExternFn(id) => Some(self.call_extern_fn(id, cv.ty, None, arg_exprs, pos)),
            _ => None,
        }
    }

    pub(super) fn call_fn_template(
        &mut self,
        key: &FnTemplateKey,
        receiver: Option<(HirExpr, Option<TypedComptime>)>,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
        let decl = self.sema.files[key.file.0 as usize]
            .ast
            .decl(key.decl)
            .clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return self.void_expr(span);
        };
        let proto = &fdecl.proto;

        let inline = self.sema.is_inline_fn(key);
        let returns_type = self.sema.is_bare_ident(key.file, proto.ret_ty, "type");
        if returns_type && !inline && pos.inline != Some(true) {
            let mut ct_args = Vec::new();
            for &ae in arg_exprs {
                let env = self.current_comptime_env();
                if let Some(cv) = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, &env, ae, None)
                {
                    ct_args.push(cv);
                }
            }
            if let Some(res) = self.sema.call_comptime_fn(key, &ct_args, self.site(span)) {
                return self.comptime_to_hir(res, target_ty, span);
            }
            return self.void_expr(span);
        }

        if self.sema.fn_failed(key) {
            return self.void_expr(span);
        }
        if inline && pos.inline == Some(false) {
            let msg = "cannot perform inline call with 'never_inline' modifier";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        let inline = inline || pos.inline == Some(true);
        // Evaluate parameter specs & runtime argument HIR expressions.
        let mut arg_specs: Vec<(TypeId, Option<TypedComptime>)> = Vec::new();
        let mut runtime_args: Vec<HirExpr> = Vec::new();
        let mut ct_env: BTreeMap<String, TypedComptime> = BTreeMap::new();

        let has_recv = receiver.is_some();
        for (pi, p) in proto.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__p{pi}"));
            let Ok(p_expected) = self.sema.declared_param_type(key, proto, pi, &ct_env) else {
                return self.void_expr(span);
            };
            let p_is_comptime =
                p.is_comptime || p_expected.is_some_and(|t| self.sema.comptime_only(t));

            if pi == 0 && has_recv {
                let (mut recv, recv_ct) = receiver.clone().unwrap();
                if p_is_comptime && let Some(cv) = recv_ct {
                    let coerced = if let Some(et) = p_expected {
                        self.sema.coerce_comptime(self.file, span, cv, et)
                    } else {
                        cv
                    };
                    ct_env.insert(pname, coerced.clone());
                    arg_specs.push((coerced.ty, Some(coerced)));
                    continue;
                }
                recv = match p_expected {
                    Some(et) => self.method_receiver(recv, et, span),
                    None => self.receiver_address(recv, span),
                };
                ct_env.insert(
                    pname,
                    TypedComptime::new(recv.ty, ComptimeVal::RuntimeValue),
                );
                arg_specs.push((recv.ty, None));
                runtime_args.push(recv);
                continue;
            }

            let arg_idx = if has_recv { pi - 1 } else { pi };
            let Some(&ae) = arg_exprs.get(arg_idx) else {
                break;
            };

            if p_is_comptime {
                let env = self.current_comptime_env();
                let diags = self.sema.reports;
                let cv = (self.sema)
                    .eval_comptime_expr(self.file, self.cid, &env, ae, p_expected)
                    .filter(|cv| !cv.val.holds_runtime());
                let Some(cv) = cv else {
                    if self.sema.reports == diags {
                        let at = self.sema.files[self.file.0 as usize].ast.expr(ae).span;
                        let note = "argument to comptime parameter must be comptime-known";
                        let notes = vec![(at, String::from(note))];
                        let msg = "unable to resolve comptime value";
                        self.sema.err_with_notes(self.file, at, msg, notes);
                    }
                    return self.void_expr(span);
                };
                let coerced = if let Some(et) = p_expected {
                    self.sema.coerce_comptime(self.file, span, cv, et)
                } else {
                    cv
                };
                ct_env.insert(pname, coerced.clone());
                arg_specs.push((coerced.ty, Some(coerced)));
            } else {
                if inline && let Some(cv) = self.try_eval_comptime(ae, p_expected) {
                    let coerced = match p_expected {
                        Some(et) => self.sema.coerce_comptime(self.file, span, cv, et),
                        None => cv,
                    };
                    ct_env.insert(pname, coerced.clone());
                    arg_specs.push((coerced.ty, Some(coerced)));
                    continue;
                }
                // Check if `anytype` parameter receives a comptime-only value (e.g. a `type` or tuple with comptime fields).
                if p_expected.is_none()
                    && let Some(cv) = self.try_eval_comptime(ae, None)
                    && self.sema.comptime_only(cv.ty)
                {
                    ct_env.insert(pname, cv.clone());
                    arg_specs.push((cv.ty, Some(cv)));
                    continue;
                }
                let mut h = self.check_expr(ae, p_expected);
                let final_ty = p_expected.unwrap_or(h.ty);
                h = self.coerce_value(ae, h, final_ty);
                ct_env.insert(
                    pname,
                    TypedComptime::new(final_ty, ComptimeVal::RuntimeValue),
                );
                arg_specs.push((final_ty, None));
                runtime_args.push(h);
            }
        }

        // An inline call may have run-time side effects and yield a type.
        if inline && let Some(body) = fdecl.body {
            return self.inline_call(key, proto, body, &arg_specs, runtime_args, span);
        }
        let eval_ret_ty =
            self.sema
                .instance_return_type(key, &const_env(&ct_env), proto.ret_ty, None);
        if eval_ret_ty.is_some_and(|rt| self.sema.comptime_only(rt))
            && let Some(ct_args) = self.comptime_call_args(&arg_specs, has_recv, arg_exprs)
            && let Some(res) = self.sema.call_comptime_fn(key, &ct_args, self.site(span))
        {
            return self.comptime_to_hir(res, target_ty, span);
        }

        let Some(fid) = self.sema.instantiate_fn(key, &arg_specs, self.site(span)) else {
            return self.void_expr(span);
        };
        let callee = &self.sema.hir_fns[fid.0 as usize];
        let (cc, decl) = (callee.callconv, (callee.file, callee.span));
        self.check_callable(cc, span, Some(decl));
        self.naked_runtime("call", span);
        let ret_ty = self.sema.hir_fns[fid.0 as usize].ret;
        let param_tys: Vec<TypeId> = self.sema.hir_fns[fid.0 as usize]
            .params
            .iter()
            .map(|&(_, t)| t)
            .collect();
        let mut coerced_args: Vec<HirExpr> = runtime_args
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                if let Some(&pt) = param_tys.get(i) {
                    self.coerce_hir(a, pt)
                } else {
                    a
                }
            })
            .collect();

        if proto.is_varargs {
            let fixed = proto.params.len().saturating_sub(usize::from(has_recv));
            let extra = arg_exprs.get(fixed..).unwrap_or_default();
            coerced_args.extend(self.check_call_args(&[], true, extra));
        }
        HirExpr {
            kind: HirExprKind::Call {
                must_tail: false,
                callee: fid,
                args: coerced_args,
                at: pos.lparen,
            },
            ty: ret_ty,
            span,
        }
    }

    /// A call of an inline function, analyzed as Zig's `analyzeCall` does
    /// one: the body here, in a block of the caller that `return` leaves,
    /// with the run-time arguments in locals. As Zig's
    /// `resolveAnalyzedBlock`, the call is comptime-known when one `return`
    /// leaves it with a known value.
    fn inline_call(
        &mut self,
        key: &FnTemplateKey,
        proto: &FnProto,
        body: ExprId,
        specs: &[(TypeId, Option<TypedComptime>)],
        args: Vec<HirExpr>,
        span: Span,
    ) -> HirExpr {
        // As an instantiation, an analysis that failed inlines nothing more.
        if self.sema.unit_failed == Some(true) {
            return self.void_expr(span);
        }
        let site = super::super::CallSite {
            inline: true,
            ..self.site(span)
        };
        let Some((env, params, _)) = self.sema.instance_params(key, proto, specs, site) else {
            return self.void_expr(span);
        };
        let comptime_args = specs.iter().any(|(_, c)| c.is_some());
        let recursive = |f: &InlineFrame| !f.comptime_args && f.key == *key;
        if !comptime_args && self.inlined.iter().any(recursive) {
            self.sema.err(self.file, span, "inline call is recursive");
            return self.void_expr(span);
        }
        self.sema.eval_steps += 1;
        if self.sema.eval_steps > self.sema.eval_quota {
            let msg = "comptime evaluation exceeded branch quota";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        if !self.sema.enter_nested(site) {
            return self.void_expr(span);
        }
        let ies = (self.sema.infers_error_set(key.file, proto.ret_ty))
            .then(|| self.sema.inline_error_set(key));
        let ret_ty = self
            .sema
            .instance_return_type(key, &const_env(&env), proto.ret_ty, ies)
            .unwrap_or(TypeId::VOID);
        self.sema.ensure_type_laid_out(ret_ty);
        let label = self.sema.fresh_label();
        let call = self.inlined.first().map_or(span, |f| f.call);
        self.inlined.push(InlineFrame {
            key: key.clone(),
            comptime_args,
            label,
            call,
        });
        let args: Vec<HirExpr> = (params.iter().zip(args))
            .map(|(&(_, ty), arg)| self.coerce_hir(arg, ty))
            .collect();
        let caller = self.enter_body(key, ret_ty, label);
        let mut stmts = Vec::new();
        for ((name, ty), arg) in params.into_iter().zip(args) {
            let local = self.alloc_local(name.clone(), ty, false, None, span);
            stmts.push(HirStmt::InitLocal {
                local,
                value: Some(arg),
                span,
            });
            let comptime_val = None;
            self.bind_local(
                name,
                LocalEntry::Runtime {
                    id: local,
                    ty,
                    comptime_val,
                },
            );
        }
        for (name, cv) in env {
            if !matches!(cv.val, ComptimeVal::RuntimeValue) {
                self.bind_local(name, LocalEntry::Comptime(cv));
            }
        }
        stmts.push(HirStmt::SourceFile(key.file));
        let outer_set = self.sema.open_inline_set(ies);
        let body = self.check_expr(body, Some(ret_ty));
        self.sema.close_inferred_set(outer_set);
        self.sema.leave_nested();
        let diverged = body.ty == TypeId::NORETURN;
        stmts.push(HirStmt::Expr(body));
        if !diverged {
            let end = self.implicit_return(ret_ty, span);
            stmts.push(HirStmt::Expr(end));
        }
        let popped = self.leave_body(caller);
        self.inlined.pop();
        self.finish_block(popped, Some(label), true, stmts, span)
    }

    /// Enters the body of the inline function `key`, whose `return`s break
    /// to `label` with a `ret_ty`: the caller's state, which it does not see.
    fn enter_body(&mut self, key: &FnTemplateKey, ret_ty: TypeId, label: u32) -> CallerState {
        let mut root = Scope::new();
        root.label = Some((String::from("return"), label));
        (root.break_rl, root.break_ty) = (ResultLoc::Ty(ret_ty), Some(ret_ty));
        use core::mem::take;
        CallerState {
            file: core::mem::replace(&mut self.file, key.file),
            cid: core::mem::replace(&mut self.cid, key.container),
            ret_ty: core::mem::replace(&mut self.ret_ty, ret_ty),
            scopes: core::mem::replace(&mut self.scopes, vec![root]),
            decl_places: take(&mut self.decl_places),
            comptime_field_read: take(&mut self.comptime_field_read),
        }
    }

    /// Returns to the caller's state `c`: the root scope of the body left.
    fn leave_body(&mut self, c: CallerState) -> Scope {
        (self.file, self.cid, self.ret_ty) = (c.file, c.cid, c.ret_ty);
        let mut scopes = c.scopes;
        core::mem::swap(&mut self.scopes, &mut scopes);
        self.decl_places = c.decl_places;
        self.comptime_field_read = c.comptime_field_read;
        scopes.swap_remove(0)
    }

    /// The end of a function body reached with no `return`: `return {}` of
    /// a function returning `void` or an error union with it, as Zig's
    /// `zirRetImplicit`; the end of any other is not reached.
    fn implicit_return(&mut self, ret_ty: TypeId, span: Span) -> HirExpr {
        let void = self.void_expr(span);
        let value = match self.sema.types.get(ret_ty) {
            _ if ret_ty == TypeId::VOID => None,
            TypeKind::ErrorUnion { payload, .. } if *payload == TypeId::VOID => Some(HirExpr {
                kind: HirExprKind::ErrorUnionOk(Box::new(void)),
                ty: ret_ty,
                span,
            }),
            _ => {
                return HirExpr {
                    kind: HirExprKind::Unreachable,
                    ty: TypeId::NORETURN,
                    span,
                };
            }
        };
        self.leave_fn(value.map(Box::new), span)
    }

    /// The arguments of a call to a function with parameters `params`, each
    /// coerced to its parameter's type; one past them, of a variadic callee,
    /// to the type [`Self::vararg_type`] gives it.
    fn check_call_args(
        &mut self,
        params: &[TypeId],
        is_varargs: bool,
        arg_exprs: &[ExprId],
    ) -> Vec<HirExpr> {
        let mut args = Vec::with_capacity(arg_exprs.len());
        for (i, &ae) in arg_exprs.iter().enumerate() {
            let expected = params.get(i).copied();
            let h = self.check_expr(ae, expected);
            let dst = match expected {
                Some(t) => t,
                None if is_varargs => self.vararg_type(&h),
                None => h.ty,
            };
            args.push(self.coerce_value(ae, h, dst));
        }
        args
    }

    /// The type a variadic argument `h` passes as, after Zig's
    /// `coerceVarArgParam`: a float narrower than `f64` as `f64`, an integer
    /// as the first of `c_int`, `c_long` and `c_longlong` of its signedness
    /// that holds it. A literal or an array is an error.
    fn vararg_type(&mut self, h: &HirExpr) -> TypeId {
        let msg = match self.sema.types.get(h.ty) {
            TypeKind::ComptimeInt | TypeKind::ComptimeFloat => Some(
                "integer and float literals passed to variadic function must be casted to a fixed-size number type",
            ),
            TypeKind::Array(_) => Some("arrays must be passed by reference to variadic function"),
            _ => None,
        };
        if let Some(msg) = msg {
            self.sema.err(self.file, h.span, msg);
            return h.ty;
        }
        let types = &self.sema.types;
        if types.float_bits(h.ty).is_some_and(|b| b < 64) {
            return TypeId::F64;
        }
        if let Some((signed, bits)) = types.int_info(h.ty) {
            let ranks = [
                (TypeId::C_INT, TypeId::C_UINT),
                (TypeId::C_LONG, TypeId::C_ULONG),
                (TypeId::C_LONGLONG, TypeId::C_ULONGLONG),
            ];
            for (s, u) in ranks {
                let c = if signed { s } else { u };
                if types.int_info(c).is_some_and(|(_, cb)| bits <= cb) {
                    return c;
                }
            }
        }
        h.ty
    }

    /// The receiver of a method call as its first parameter, of type `et`,
    /// takes it: by address (`val` -> `&val`) or through the pointer
    /// (`*T` -> `T`) as that parameter needs.
    fn method_receiver(&mut self, recv: HirExpr, et: TypeId, span: Span) -> HirExpr {
        let inner = self.sema.receiver_type(et);
        let recv = match (self.sema.types.get(inner), self.sema.types.get(recv.ty)) {
            (TypeKind::Pointer(ep), r) if ep.size == PtrSize::One => {
                match matches!(r, TypeKind::Pointer(_)) {
                    true => recv,
                    false => HirExpr {
                        kind: HirExprKind::AddrOf(Box::new(recv)),
                        ty: inner,
                        span,
                    },
                }
            }
            (TypeKind::Pointer(_), _) => recv,
            (_, TypeKind::Pointer(rp)) if rp.size == PtrSize::One && rp.child == inner => HirExpr {
                kind: HirExprKind::Deref(Box::new(recv)),
                ty: inner,
                span,
            },
            _ => recv,
        };
        self.coerce_hir(recv, et)
    }

    /// An array or vector operand of `@shuffle` or `@select` as a vector of `elem`.
    pub(super) fn vector_operand(&mut self, op: HirExpr, elem: TypeId) -> HirExpr {
        let len = match self.sema.types.get(op.ty) {
            TypeKind::Array(a) => a.len as u32,
            TypeKind::Vector(v) => v.len,
            _ if op.ty == TypeId::UNDEFINED => return op,
            _ => {
                let (en, on) = (
                    self.sema.types.type_name(elem),
                    self.sema.types.type_name(op.ty),
                );
                self.sema.err(
                    self.file,
                    op.span,
                    format!("expected vector of `{en}`, found `{on}`"),
                );
                return op;
            }
        };
        let vty = self.sema.types.intern_vector(len, elem);
        self.coerce_hir(op, vty)
    }

    /// The comptime values of a call's arguments: those analyzed as
    /// comptime-known and the others evaluated now; none when one is known
    /// only at run time.
    fn comptime_call_args(
        &mut self,
        specs: &[(TypeId, Option<TypedComptime>)],
        has_recv: bool,
        arg_exprs: &[ExprId],
    ) -> Option<Vec<TypedComptime>> {
        let mut out = Vec::with_capacity(specs.len());
        for (i, (ty, ct)) in specs.iter().enumerate() {
            let v = match ct {
                Some(v) => v.clone(),
                None => {
                    let ae = *arg_exprs.get(i.checked_sub(usize::from(has_recv))?)?;
                    let v = self.try_eval_comptime(ae, Some(*ty))?;
                    self.sema
                        .coerce_comptime(self.file, self.expr_span(ae), v, *ty)
                }
            };
            out.push(v);
        }
        Some(out)
    }

    /// The receiver of a method call as an `anytype` first parameter: Zig's
    /// `fieldCallBind` passes its address, or the receiver itself when it is
    /// a single-item pointer.
    fn receiver_address(&mut self, recv: HirExpr, span: Span) -> HirExpr {
        let single_ptr = matches!(self.sema.types.get(recv.ty),
            TypeKind::Pointer(p) if p.size == PtrSize::One);
        if single_ptr || self.sema.comptime_only(recv.ty) {
            return recv;
        }
        let child = recv.ty;
        let ty = self.place_ptr_ty(&recv, child, false);
        HirExpr {
            kind: HirExprKind::AddrOf(Box::new(recv)),
            ty,
            span,
        }
    }

    fn call_extern_fn(
        &mut self,
        id: ExternFnId,
        fn_ty: TypeId,
        receiver: Option<HirExpr>,
        arg_exprs: &[ExprId],
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
        self.check_callable(self.fn_callconv(fn_ty), span, None);
        self.naked_runtime("call", span);
        let (param_tys, ret_ty, is_varargs) = match self.sema.types.get(fn_ty).clone() {
            TypeKind::Fn(fi) => (fi.params, fi.ret, fi.is_varargs),
            _ => (Vec::new(), TypeId::VOID, false),
        };
        let mut args = Vec::with_capacity(arg_exprs.len() + 1);
        let mut rest = &param_tys[..];
        if let Some(recv) = receiver {
            let et = param_tys.first().copied().unwrap_or(recv.ty);
            args.push(self.method_receiver(recv, et, span));
            rest = param_tys.get(1..).unwrap_or(&[]);
        }
        args.extend(self.check_call_args(rest, is_varargs, arg_exprs));
        HirExpr {
            kind: HirExprKind::CallExtern {
                must_tail: false,
                callee: id,
                args,
                at: pos.lparen,
            },
            ty: ret_ty,
            span,
        }
    }

    fn call_indirect(&mut self, callee: HirExpr, arg_exprs: &[ExprId], pos: CallPos) -> HirExpr {
        let span = pos.span;
        let fn_ty = match self.sema.types.get(callee.ty).clone() {
            TypeKind::Pointer(p) if matches!(self.sema.types.get(p.child), TypeKind::Fn(_)) => {
                p.child
            }
            TypeKind::Fn(_) => callee.ty,
            // A callee that does not return leaves the call unreached.
            TypeKind::NoReturn => return callee,
            _ => {
                let name = self.sema.types.type_name(callee.ty);
                self.sema.err(
                    self.file,
                    callee.span,
                    format!("type `{name}` not a function"),
                );
                return self.void_expr(span);
            }
        };
        let (param_tys, ret_ty, is_varargs) = match self.sema.types.get(fn_ty).clone() {
            TypeKind::Fn(fi) if fi.is_generic(&self.sema.types) => {
                let note = "generic function being called must be comptime-known";
                self.sema.err_with_notes(
                    self.file,
                    callee.span,
                    "unable to resolve comptime value",
                    vec![(callee.span, note.into())],
                );
                return self.void_expr(span);
            }
            TypeKind::Fn(fi) => (fi.params, fi.ret, fi.is_varargs),
            _ => (Vec::new(), TypeId::VOID, false),
        };
        self.check_callable(self.fn_callconv(fn_ty), span, None);
        self.naked_runtime("call", span);
        let args = self.check_call_args(&param_tys, is_varargs, arg_exprs);
        HirExpr {
            kind: HirExprKind::CallIndirect {
                must_tail: false,
                callee: Box::new(callee),
                args,
                fn_ty,
                at: pos.lparen,
            },
            ty: ret_ty,
            span,
        }
    }

    /// The option operand `e` of a builtin; `None` after an error.
    pub(super) fn option_operand(
        &mut self,
        e: ExprId,
        opt: BuiltinOption,
    ) -> Option<TypedComptime> {
        let env = self.current_comptime_env();
        let mut frame = super::super::eval::EvalFrame::new(&env);
        let at = (self.file, self.cid);
        (self.sema.builtin_option(at, &mut frame, e, opt, true)).known()
    }

    /// Zig's `handleTailCall` checks the runtime function type after
    /// resolving generic arguments. A tail call returns from this function
    /// even when its value is discarded.
    fn check_modified_call(
        &mut self,
        node: ExprId,
        modifier: CallModifier,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        if modifier != CallModifier::AlwaysTail {
            return self.check_expr(node, target_ty);
        }
        let cp = self.sema.checkpoint();
        let ret = self.sema.hir_fns[self.fn_id.0 as usize].ret;
        let mut call = self.check_expr(node, Some(ret));
        if call.ty != ret {
            self.coerce_hir(call.clone(), ret);
        }
        if self.sema.reported_since(cp) {
            return self.void_expr(span);
        }
        let owner = &self.sema.hir_fns[self.fn_id.0 as usize];
        let params = || owner.params.iter().map(|&(_, t)| t);
        let matches = match &mut call.kind {
            HirExprKind::Call {
                callee, must_tail, ..
            } => {
                let f = &self.sema.hir_fns[callee.0 as usize];
                *must_tail = true;
                if owner.is_varargs && f.is_varargs {
                    self.sema.err(self.file,span,"unable to perform tail call: variadic calls cannot reuse the caller's frame");
                    return self.void_expr(span);
                }
                !f.is_varargs
                    && owner.callconv == f.callconv
                    && owner.stack_align == f.stack_align
                    && params().eq(f.params.iter().map(|&(_, t)| t))
            }
            HirExprKind::CallExtern {
                callee, must_tail, ..
            } => {
                let f = &self.sema.hir_extern_fns[callee.0 as usize];
                *must_tail = true;
                !f.is_varargs
                    && owner.callconv == f.callconv
                    && params().eq(f.params.iter().copied())
            }
            HirExprKind::CallIndirect {
                fn_ty, must_tail, ..
            } => {
                *must_tail = true;
                matches!(self.sema.types.get(*fn_ty), TypeKind::Fn(f)
                    if !f.is_varargs && owner.callconv == f.callconv
                    && owner.stack_align == f.stack_align
                    && params().eq(f.params.iter().copied()))
            }
            _ => false,
        };
        if !matches || owner.is_varargs || owner.ret != call.ty {
            self.sema.err(
                self.file,
                span,
                "unable to perform tail call: type of function being called does not match type of calling function",
            );
            return self.void_expr(span);
        }
        // As in Zig's handleTailCall, control leaves the enclosing runtime
        // function directly, without a break from an inline block or any
        // deferred statements after the call.
        HirExpr {
            kind: HirExprKind::Return(Some(Box::new(call))),
            ty: TypeId::NORETURN,
            span,
        }
    }

    /// `@call(modifier, f, args)`: the call it stands for. An argument tuple
    /// that contains a call is evaluated once, into a local.
    pub(super) fn check_call_builtin(
        &mut self,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let &[modifier, callee, tuple] = args else {
            let msg = "`@call` takes a modifier, a function and an argument tuple";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        };
        let args = [modifier, callee, tuple];
        let at = self.expr_span(modifier);
        let cv = self.option_operand(modifier, options::CALL_MODIFIER);
        let Some(m) = cv.and_then(|cv| self.sema.call_modifier(self.file, at, &cv)) else {
            return self.void_expr(span);
        };
        if self.sema.tuple_literal_elems(self.file, tuple).is_some() {
            let node = (self.sema).call_builtin_node(self.file, (args, span.start), 0, false, m);
            return self.check_modified_call(node, m, target_ty, span);
        }
        let bound = self.sema.files[self.file.0 as usize]
            .ast
            .any_expr(tuple, |k| {
                matches!(k, ExprKind::Call { .. } | ExprKind::BuiltinCall { .. })
            });
        let h = self.check_expr(tuple, None);
        let len = match self.sema.types.get(h.ty) {
            TypeKind::Struct(s) if s.is_tuple => s.fields.len(),
            _ => {
                let name = self.sema.types.type_name(h.ty);
                let msg = format!("`@call` takes an argument tuple, not `{name}`");
                self.sema.err(self.file, span, msg);
                return self.void_expr(span);
            }
        };
        if !bound {
            let node = (self.sema).call_builtin_node(self.file, (args, span.start), len, false, m);
            return self.check_modified_call(node, m, target_ty, span);
        }
        self.scopes.push(Scope::new());
        let lid = self.alloc_local(String::from(CALL_ARGS), h.ty, false, None, span);
        let entry = LocalEntry::Runtime {
            id: lid,
            ty: h.ty,
            comptime_val: None,
        };
        self.bind_local(String::from(CALL_ARGS), entry);
        let node = (self.sema).call_builtin_node(self.file, (args, span.start), len, true, m);
        let call = self.check_modified_call(node, m, target_ty, span);
        self.scopes.pop();
        let ty = call.ty;
        let init = HirStmt::InitLocal {
            local: lid,
            value: Some(h),
            span,
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init],
                result: Some(Box::new(call)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }
}
