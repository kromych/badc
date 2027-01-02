//! Callee resolution, arguments, calling conventions, and inlining.

use super::super::comptime_val::*;
use super::super::eval::const_env;
use super::super::options::{self, BuiltinOption};
use super::super::{Arity, CALL_ARGS, CallForm, CallModifier, CallPos, DeclBinding};
use super::{CallerState, FnAnalyzer, InlineFrame, LocalEntry, ResultLoc, Scope, Scopes};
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

/// The receiver of a method call.
#[derive(Clone)]
pub(super) struct Receiver {
    value: HirExpr,
    known: Option<TypedComptime>,
    /// The expression, where it names a constant: the address that a method
    /// takes is the constant's, not that of a copy of its value.
    constant: Option<ExprId>,
}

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
        let at = (self.file, self.sema.callee_span(self.file, callee_expr));
        self.sema.resolve_member(tcid, &mname, at)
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

        // The callee of `@call` is an expression of its own: neither a decl
        // literal nor a method of its operand.
        let is_plain = pos.form == CallForm::Plain;

        // 1. Decl literal call: `.init(args...)` inferred from `target_ty`
        let decl = self.decl_literal_binding(callee_expr, target_ty.filter(|_| is_plain));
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
            // The same checked base supplies the namespace or method receiver.
            let recv_hir = self.check_captured(base, true);
            if self.has_ended() {
                return recv_hir;
            }
            let recv_ct = self
                .bound_constant(base)
                .or_else(|| self.constant_operand(&recv_hir));
            if let Some(cv) = &recv_ct
                && cv.ty == TypeId::TYPE
                && let Some(target_t) = cv.val.as_type()
                && let Some(tcid) = self.sema.types.container_id_of(target_t)
                && let Some(binding) =
                    (self.sema).resolve_member(tcid, &name, (self.file, pos.callee))
            {
                return self.call_binding(binding, arg_exprs, target_ty, pos);
            }

            // Runtime receiver method call: `recv.method(args...)`
            let recv_struct_ty = match self.sema.types.get(recv_hir.ty) {
                TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                _ => recv_hir.ty,
            };
            let method = (self.sema.types.container_id_of(recv_struct_ty))
                .filter(|_| is_plain)
                .and_then(|tcid| (self.sema).resolve_member(tcid, &name, (self.file, pos.callee)));
            // Zig reports a receiver at the `.` of the call.
            let recv_hir = match method.is_some() {
                true => HirExpr {
                    span: pos.callee,
                    ..recv_hir
                },
                false => recv_hir,
            };
            let recv = Receiver {
                constant: (recv_ct.is_some() && self.is_place_syntax(base)).then_some(base),
                value: recv_hir,
                known: recv_ct,
            };
            if let Some(key) = method
                .as_ref()
                .and_then(|b| b.fn_template(&self.sema.types).cloned())
            {
                return self.call_fn_template(&key, Some(recv), arg_exprs, target_ty, pos);
            }
            if let Some((id, ty)) = method.as_ref().and_then(DeclBinding::extern_fn) {
                return self.call_extern_fn(id, ty, Some(recv), arg_exprs, pos);
            }
            return match self.receiver_field(recv.value, recv.known, (&name, name_at), span) {
                super::access::Place::Fixed(v, first) => {
                    let binding = DeclBinding::Comptime(v);
                    let call = self.call_binding(binding, arg_exprs, target_ty, pos);
                    super::access::after(first, call)
                }
                super::access::Place::Runtime(h) => self.call_indirect(h, arg_exprs, pos),
            };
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
        let cal = self.check_expr(callee_expr, None);
        if let Some(cv) = self.known_operand(&cal)
            && let Some(key) = cv.fn_template(&self.sema.types)
        {
            let call = self.call_fn_template(key, None, arg_exprs, target_ty, pos);
            return Self::after_operand(cal, call);
        }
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

    pub(super) fn call_fn_template(
        &mut self,
        key: &FnTemplateKey,
        receiver: Option<Receiver>,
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
        let has_recv = receiver.is_some();
        let arity = Arity::of_decl(key.file, proto);
        if !(self.sema).takes_args((self.file, pos.callee), arity, arg_exprs.len(), has_recv) {
            return self.void_expr(span);
        }

        let inline = self.sema.is_inline_fn(key);
        if self.sema.fn_failed(key) {
            return self.void_expr(span);
        }
        if inline && pos.form.inline() == Some(false) {
            let msg = "cannot perform inline call with 'never_inline' modifier";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        let inline = inline || pos.form.inline() == Some(true);
        // As in Zig's `analyzeCall`, a declared comptime-only return type
        // makes the call, arguments included, comptime.
        let Ok(declared_ret) = self.sema.declared_return_type(key, proto) else {
            return self.void_expr(span);
        };
        let comptime_ret = declared_ret.filter(|&t| !inline && self.sema.comptime_only(t));
        // Evaluate parameter specs & runtime argument HIR expressions.
        let mut arg_specs: Vec<(TypeId, Option<TypedComptime>)> = Vec::new();
        let mut runtime_args: Vec<HirExpr> = Vec::new();
        let mut ct_env: BTreeMap<String, TypedComptime> = BTreeMap::new();

        for (pi, p) in proto.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__p{pi}"));
            let Ok(p_expected) = self.sema.declared_param_type(key, proto, pi, &ct_env) else {
                return self.void_expr(span);
            };
            let p_is_comptime =
                p.is_comptime || p_expected.is_some_and(|t| self.sema.comptime_only(t));

            if pi == 0 && has_recv {
                let recv = receiver.clone().unwrap();
                if (p_is_comptime || inline && p_expected == Some(recv.value.ty))
                    && let Some(cv) = recv.known
                {
                    let coerced = if let Some(et) = p_expected {
                        self.sema.coerce_comptime(self.file, span, cv, et)
                    } else {
                        cv
                    };
                    ct_env.insert(pname, coerced.clone());
                    arg_specs.push((coerced.ty, Some(coerced)));
                    continue;
                }
                let recv = match p_expected {
                    Some(et) => self.method_receiver(recv, et, span),
                    None => self.receiver_address(recv),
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

            let result_ty = pos.form.result_type(p_expected);
            // An inlined body can consume a pointer to comptime storage
            // even when its parameter has an ordinary pointer type.
            if p_is_comptime || comptime_ret.is_some() || inline && self.comptime_reference(ae) {
                let env = self.current_comptime_env();
                let diags = self.sema.reports;
                let cv = (self.sema)
                    .eval_comptime_expr(self.file, self.cid, &env, ae, result_ty)
                    .filter(|cv| !cv.val.holds_runtime());
                let Some(cv) = cv else {
                    if self.sema.reports == diags {
                        let at = self.sema.files[self.file.0 as usize].ast.expr(ae).span;
                        let notes = match comptime_ret.filter(|_| !p_is_comptime) {
                            Some(ret) => self.comptime_call_notes(key, proto, ret, span),
                            None => {
                                let note = "argument to comptime parameter must be comptime-known";
                                vec![(self.file, at, String::from(note))]
                            }
                        };
                        let msg = "unable to resolve comptime value";
                        self.sema.err_with_notes_in(self.file, at, msg, notes);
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
                let h = self.check_expr(ae, result_ty);
                if self.has_ended() {
                    let args = runtime_args.into_iter().chain([h]);
                    return self.effects_until_end(args.map(|a| (a, false)).collect());
                }
                let final_ty = p_expected.unwrap_or(h.ty);
                let h = self.coerce_hir(h, final_ty);
                if (inline || p_expected.is_none() && self.sema.comptime_only(final_ty))
                    && let Some(cv) = self.constant_operand(&h)
                {
                    ct_env.insert(pname, cv.clone());
                    arg_specs.push((cv.ty, Some(cv)));
                    continue;
                }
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
            return self.inline_call(key, proto, body, &arg_specs, runtime_args, pos);
        }
        let eval_ret_ty =
            self.sema
                .instance_return_type(key, &const_env(&ct_env), proto.ret_ty, None);
        if eval_ret_ty.is_some_and(|rt| self.sema.comptime_only(rt))
            && let Some(ct_args) = self.comptime_call_args(&arg_specs, &runtime_args)
            && let Some(res) = self.sema.call_comptime_fn(key, &ct_args, self.site(span))
        {
            let result = self.comptime_to_hir(res, target_ty, span);
            return runtime_args
                .into_iter()
                .rev()
                .fold(result, |tail, arg| Self::after_operand(arg, tail));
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
            coerced_args.extend(self.check_call_args(&[], true, (extra, pos.form)));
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

    /// Zig's notes for a call at `span` that its comptime-only return type
    /// `ret` makes comptime.
    fn comptime_call_notes(
        &self,
        key: &FnTemplateKey,
        proto: &FnProto,
        ret: TypeId,
        span: Span,
    ) -> Vec<(FileId, Span, String)> {
        let name = self.sema.types.type_name(ret);
        let ret_at = self.sema.files[key.file.0 as usize]
            .ast
            .expr(proto.ret_ty)
            .span;
        let mut notes = vec![
            (
                self.file,
                span,
                format!(
                    "call to function with comptime-only return type '{name}' is evaluated at comptime"
                ),
            ),
            (key.file, ret_at, String::from("return type declared here")),
        ];
        if ret == TypeId::TYPE {
            let why = String::from("types are not available at runtime");
            notes.push((self.file, span, why));
        }
        notes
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
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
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
            pointer_operand: pos.pointer_operand,
            comptime_pointer: None,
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
        let frame = self.inlined.pop().unwrap();
        if let Some(at) = frame.comptime_pointer
            && popped.breaks.len() > 1
        {
            self.sema.err_with_notes(
                frame.key.file,
                at,
                "runtime value contains reference to comptime var",
                vec![(
                    at,
                    "comptime var pointers are not available at runtime".into(),
                )],
            );
        }
        self.finish_block(popped, Some(label), true, stmts, span)
    }

    /// Enters the body of the inline function `key`, whose `return`s break
    /// to `label` with a `ret_ty`: the caller's state, which it does not see.
    fn enter_body(&mut self, key: &FnTemplateKey, ret_ty: TypeId, label: u32) -> CallerState {
        let mut root = Scope::new();
        root.label = Some((String::from("return"), label));
        root.break_rl = ResultLoc::Ty(ret_ty);
        let scopes = Scopes::of_body(root, self.scopes.flow());
        CallerState {
            file: core::mem::replace(&mut self.file, key.file),
            cid: core::mem::replace(&mut self.cid, key.container),
            ret_ty: core::mem::replace(&mut self.ret_ty, ret_ty),
            scopes: core::mem::replace(&mut self.scopes, scopes),
        }
    }

    /// Returns to the caller's state `c`: the root scope of the body left.
    fn leave_body(&mut self, c: CallerState) -> Scope {
        (self.file, self.cid, self.ret_ty) = (c.file, c.cid, c.ret_ty);
        let body = core::mem::replace(&mut self.scopes, c.scopes);
        self.sema.heap.flow = self.scopes.flow();
        body.into_root()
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
        (arg_exprs, form): (&[ExprId], CallForm),
    ) -> Vec<HirExpr> {
        let mut args = Vec::with_capacity(arg_exprs.len());
        for (i, &ae) in arg_exprs.iter().enumerate() {
            let expected = params.get(i).copied();
            let h = self.check_expr(ae, form.result_type(expected));
            if self.has_ended() {
                args.push(h);
                break;
            }
            let dst = match expected {
                Some(t) => t,
                None if is_varargs => self.vararg_type(&h),
                None => h.ty,
            };
            args.push(self.coerce_hir(h, dst));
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
    /// takes it: by address (`val` -> `&val`), which is constant where the
    /// place is, or through the pointer (`*T` -> `T`) as that parameter needs.
    fn method_receiver(&mut self, recv: Receiver, et: TypeId, span: Span) -> HirExpr {
        let inner = self.sema.receiver_type(et);
        let recv = match (
            self.sema.types.get(inner),
            self.sema.types.get(recv.value.ty),
        ) {
            (TypeKind::Pointer(ep), r) if ep.size == PtrSize::One => {
                match matches!(r, TypeKind::Pointer(_)) {
                    true => recv.value,
                    false => self.receiver_address(recv),
                }
            }
            (TypeKind::Pointer(_), _) => recv.value,
            (_, TypeKind::Pointer(rp)) if rp.size == PtrSize::One && rp.child == inner => HirExpr {
                kind: HirExprKind::Deref(Box::new(recv.value)),
                ty: inner,
                span,
            },
            _ => recv.value,
        };
        self.coerce_hir(recv, et)
    }

    /// A function with a comptime-only result can also use known values of
    /// ordinary parameters. Their checked operands include any receiver.
    fn comptime_call_args(
        &self,
        specs: &[(TypeId, Option<TypedComptime>)],
        args: &[HirExpr],
    ) -> Option<Vec<TypedComptime>> {
        let mut runtime = args.iter();
        specs
            .iter()
            .map(|(_, ct)| ct.clone().or_else(|| self.known_operand(runtime.next()?)))
            .collect()
    }

    /// The receiver of a method call as an `anytype` first parameter: Zig's
    /// `fieldCallBind` passes its address, or the receiver itself when it is
    /// a single-item pointer.
    fn receiver_address(&mut self, recv: Receiver) -> HirExpr {
        let single_ptr = matches!(self.sema.types.get(recv.value.ty),
            TypeKind::Pointer(p) if p.size == PtrSize::One);
        if single_ptr || self.sema.comptime_only(recv.value.ty) {
            return recv.value;
        }
        let span = recv.value.span;
        let place = match recv.constant {
            Some(e) => HirExpr {
                span,
                ..self.check_place_expr(e, None)
            },
            None => recv.value,
        };
        self.addr_of(place, span)
    }

    fn call_extern_fn(
        &mut self,
        id: ExternFnId,
        fn_ty: TypeId,
        receiver: Option<Receiver>,
        arg_exprs: &[ExprId],
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
        let TypeKind::Fn(sig) = self.sema.types.get(fn_ty).clone() else {
            return self.void_expr(span);
        };
        let arity = Arity::of_type(&sig, self.sema.extern_fn_decls.get(&id).copied());
        let has_recv = receiver.is_some();
        if !(self.sema).takes_args((self.file, pos.callee), arity, arg_exprs.len(), has_recv) {
            return self.void_expr(span);
        }
        if pos.form.inline() == Some(true) {
            self.sema
                .err(self.file, span, "inline call of extern function");
            return self.void_expr(span);
        }
        self.check_callable(self.fn_callconv(fn_ty), span, None);
        self.naked_runtime("call", span);
        let mut args = Vec::with_capacity(arg_exprs.len() + 1);
        let mut rest = &sig.params[..];
        if let (Some(recv), [first, others @ ..]) = (receiver, rest) {
            args.push(self.method_receiver(recv, *first, span));
            rest = others;
        }
        args.extend(self.check_call_args(rest, sig.is_varargs, (arg_exprs, pos.form)));
        HirExpr {
            kind: HirExprKind::CallExtern {
                must_tail: false,
                callee: id,
                args,
                at: pos.lparen,
            },
            ty: sig.ret,
            span,
        }
    }

    /// The declared function that the pointer `callee` holds, when it is known.
    fn known_function(&self, callee: &HirExpr) -> Option<FnTemplateKey> {
        let id = match self.known_operand(callee)?.val {
            ComptimeVal::FnConcrete(id) | ComptimeVal::Ptr(ComptimePtr::Fn(id)) => id,
            _ => return None,
        };
        let (key, bound) = self.sema.fn_origins.get(&id)?;
        bound.iter().all(Option::is_none).then(|| key.clone())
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
        let TypeKind::Fn(sig) = self.sema.types.get(fn_ty).clone() else {
            return self.void_expr(span);
        };
        if sig.is_generic(&self.sema.types) {
            let note = "generic function being called must be comptime-known";
            self.sema.err_with_notes(
                self.file,
                callee.span,
                "unable to resolve comptime value",
                vec![(callee.span, note.into())],
            );
            return self.void_expr(span);
        }
        let known = self.known_operand(&callee);
        let arity = Arity::of_type(&sig, known.and_then(|cv| self.sema.fn_declared_at(&cv)));
        if !(self.sema).takes_args((self.file, pos.callee), arity, arg_exprs.len(), false) {
            return self.void_expr(span);
        }
        if pos.form.inline() == Some(true) {
            if let Some(key) = self.known_function(&callee) {
                let call = self.call_fn_template(&key, None, arg_exprs, None, pos);
                return Self::after_operand(callee, call);
            }
            let msg = "modifier 'always_inline' requires a comptime-known function";
            self.sema.err(self.file, pos.callee, msg);
            return self.void_expr(span);
        }
        self.check_callable(self.fn_callconv(fn_ty), span, None);
        self.naked_runtime("call", span);
        let args = self.check_call_args(&sig.params, sig.is_varargs, (arg_exprs, pos.form));
        HirExpr {
            kind: HirExprKind::CallIndirect {
                must_tail: false,
                callee: Box::new(callee),
                args,
                fn_ty,
                at: pos.lparen,
            },
            ty: sig.ret,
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
                let msg = format!("expected a tuple, found `{name}`");
                self.sema.err(self.file, h.span, msg);
                return self.void_expr(span);
            }
        };
        if !bound {
            let node = (self.sema).call_builtin_node(self.file, (args, span.start), len, false, m);
            return self.check_modified_call(node, m, target_ty, span);
        }
        self.enter(Scope::new());
        let lid = self.alloc_local(String::from(CALL_ARGS), h.ty, false, None, span);
        let entry = LocalEntry::Runtime {
            id: lid,
            ty: h.ty,
            comptime_val: None,
        };
        self.bind_local(String::from(CALL_ARGS), entry);
        let node = (self.sema).call_builtin_node(self.file, (args, span.start), len, true, m);
        let call = self.check_modified_call(node, m, target_ty, span);
        self.leave();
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
