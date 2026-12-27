//! Call resolution, generic argument inference, and argument conversion.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, C3Builtin, CallArg, Callee, ConstVal, Expr, ExprKind, FnBody, FnId, MacroDecl,
    MacroParamKind, OperatorKind, Span, TypeId, TypeKind, TypedExpr, TypedExprKind, TypedStmt,
    TypedStmtKind, fnv1a_64_nonzero, make_opt_fault_branch,
};

impl Analyzer {
    /// A snippet has its own offsets. Report failures at the source
    /// argument, where the caller can find the expansion.
    pub(crate) fn parse_expansion<T>(
        &mut self,
        arg: &Expr,
        parse: fn(&str) -> Result<T, Vec<crate::c3::C3Error>>,
    ) -> Option<T> {
        if self.macro_depth >= 32 {
            self.err(arg.span, "$expand recursion depth limit exceeded");
            return None;
        }
        let Some(src) = self.eval_const_string(arg) else {
            self.err(arg.span, "Expected a constant string for $expand.");
            return None;
        };
        match parse(&src) {
            Ok(parsed) => Some(parsed),
            Err(errs) => {
                let reason = errs.first().map_or("invalid syntax", |e| &e.message);
                self.err(arg.span, format!("Invalid $expand source: {reason}"));
                None
            }
        }
    }

    /// The default value of parameter `key.2` of function `key.1` in module
    /// `key.0`, checked where a call omits it. A default value whose check
    /// reaches the same default again has none.
    fn check_default_value(
        &mut self,
        key: (String, String, usize),
        def_expr: &Expr,
        ty: TypeId,
    ) -> TypedExpr {
        if self.default_values.contains(&key) {
            let msg = format!("the default value of `{}` depends on itself", key.1);
            self.err(def_expr.span, msg);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty,
                span: def_expr.span,
            };
        }
        self.default_values.insert(key.clone());
        let ce = self.check_expr(def_expr, Some(ty));
        self.default_values.remove(&key);
        ce
    }

    pub(super) fn check_call(
        &mut self,
        callee: &Expr,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        is_pure_call: bool,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let expanded_args = self.expand_vasplat_args(args);
        let args = expanded_args.as_slice();

        if args.len() == 1
            && let ExprKind::TypeProp { ty, prop, .. } = &callee.kind
            && matches!(prop.as_str(), "has_tag" | "get_tag")
        {
            let tid = self.resolve_type(ty);
            let owner = self.type_tag_owner(tid);
            return self.check_tag_query(&owner, prop, &args[0].value, expected, span);
        }
        if args.len() == 1
            && let ExprKind::Field { base, name } = &callee.kind
            && matches!(name.as_str(), "has_tag" | "get_tag")
            && let Some(owner) = self.tag_owner_of_expr(base)
        {
            return self.check_tag_query(&owner, name, &args[0].value, expected, span);
        }

        // `Type::is_generic(Template)` compile-time predicate in runtime/contract expressions.
        if let ExprKind::TypeProp { ty, prop, .. } = &callee.kind
            && prop == "is_generic"
        {
            let tid = self.resolve_type(ty);
            let val = if let [arg] = args {
                self.validate_and_eval_is_generic(tid, &arg.value)
            } else {
                self.err(span, "'is_generic' requires an argument.");
                false
            };
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(val)),
                ty: TypeId::BOOL,
                span,
            };
        }

        // `@body(args...)` invocation inside a trailing-block macro
        if let ExprKind::Ident(s) = &callee.kind
            && s == "@body"
        {
            return self.expand_macro_body_call(args, span);
        }

        // `$eval("path::@macro")(args...)` / `$eval("fn_name")(args...)`
        if let ExprKind::CtEval(sub) = &callee.kind {
            if let Some(ConstVal::String(bytes)) = self.eval_const_expr(sub)
                && let Ok(name) = core::str::from_utf8(&bytes)
            {
                let trimmed = name.trim();
                let synth_callee = if trimmed.contains("::") {
                    Expr {
                        kind: ExprKind::Path {
                            segments: trimmed.split("::").map(String::from).collect(),
                            generic_args: Vec::new(),
                        },
                        span: callee.span,
                    }
                } else {
                    Expr {
                        kind: ExprKind::Ident(String::from(trimmed)),
                        span: callee.span,
                    }
                };
                return self.check_call(
                    &synth_callee,
                    args,
                    trailing_body,
                    is_pure_call,
                    expected,
                    span,
                );
            }
            self.err(span, "$eval requires a compile-time string");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }

        // `Enum::from_ordinal(idx)` and `Enum::lookup_field(field, value)`
        if args.len() == 1
            && let Some(enum_ty) = self.resolve_enum_type_prop_callee(callee, "from_ordinal")
        {
            let (backing, vcount) = match self.types.get(enum_ty).kind {
                TypeKind::Enum(ref el) => (el.backing, el.variants.len()),
                _ => (TypeId::INT, 0),
            };
            let idx = self.check_expr(&args[0].value, Some(backing));
            if self.types.is_vector(idx.ty) {
                return self.check_from_ordinal_vector(enum_ty, idx, args[0].span, span);
            }
            if let Some(cnum) = self.eval_typed_const_num(&idx) {
                let bad = match cnum {
                    crate::c3::sema::validate_casts::EvalNum::Signed(v) => {
                        v < 0 || (v as u128) >= vcount as u128
                    }
                    crate::c3::sema::validate_casts::EvalNum::Unsigned(u) => u >= vcount as u128,
                    crate::c3::sema::validate_casts::EvalNum::Float(_) => true,
                };
                if bad {
                    self.err(
                        args[0].span,
                        format!(
                            "Enum ordinal out of range (expected 0..{}).",
                            vcount.saturating_sub(1)
                        ),
                    );
                }
            }
            let idx_u = self.types.unwrap_distinct(idx.ty);
            let idx_is_int_or_enum = self.types.is_int(idx_u)
                || matches!(
                    self.types.get(idx_u).kind,
                    TypeKind::Enum(ref el)
                        if !el.is_constset && self.types.is_int(self.types.underlying_repr(el.backing))
                );
            let idx = if idx_is_int_or_enum || self.is_diverging_expr(&idx) {
                self.cast_internal(idx, backing)
            } else {
                self.coerce_index_expr(idx, backing, false)
            };
            return TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(idx),
                    from: backing,
                    to: enum_ty,
                },
                ty: enum_ty,
                span,
            };
        }
        if args.len() == 2
            && let Some(enum_ty) = self.resolve_enum_type_prop_callee(callee, "lookup_field")
        {
            return self.lower_enum_lookup_field(enum_ty, &args[0].value, &args[1].value, span);
        }

        // Substitute hygienic `#expr` macro parameter when used directly as call callee (`#fn(args)`).
        if let ExprKind::Ident(ref s) = callee.kind
            && let Some(binding) = self
                .macro_expr_frames
                .last()
                .and_then(|frame| frame.get(s))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            let subst_callee = binding.expr.clone();
            if let ExprKind::Field { ref base, ref name } = subst_callee.kind {
                let recv =
                    self.with_macro_binding_context(&binding, |this| this.check_lvalue_expr(base));
                return if self.types.is_optional(recv.ty) {
                    self.lift_one_opt(recv, span, |this, inner| {
                        this.check_method_call_on_recv(
                            inner,
                            name,
                            args,
                            trailing_body,
                            expected,
                            span,
                        )
                    })
                } else {
                    self.check_method_call_on_recv(recv, name, args, trailing_body, expected, span)
                };
            }
            // Resolve macro/direct fn/indirect fnptr callee in caller context, then restore
            // macro context so call arguments evaluate in macro scope.
            let (caller_mac, caller_fn, checked_callee) =
                self.with_macro_binding_context(&binding, |this| {
                    let caller_mac = this.resolve_macro_callee(&subst_callee, span);
                    let caller_fn = if caller_mac.is_none() {
                        this.resolve_fn_callee(&subst_callee, span)
                    } else {
                        None
                    };
                    let checked_callee = if caller_mac.is_none() && caller_fn.is_none() {
                        Some(this.check_expr(&subst_callee, None))
                    } else {
                        None
                    };
                    (caller_mac, caller_fn, checked_callee)
                });
            if let Some((mmod, mdecl)) = caller_mac {
                return self.invoke_resolved_macro(
                    &mmod,
                    &mdecl,
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
            if let Some(fid) = caller_fn {
                self.check_pure_call(Some(fid), is_pure_call, span);
                return self.build_direct_call(fid, None, args, span);
            }
            if let Some(cc) = checked_callee
                && matches!(
                    self.types.get(self.types.unwrap_distinct(cc.ty)).kind,
                    TypeKind::FnPtr { .. }
                )
            {
                self.check_pure_call(None, is_pure_call, span);
                return self.build_indirect_call(cc, args, span);
            }
            return self.check_call(
                &subst_callee,
                args,
                trailing_body,
                is_pure_call,
                expected,
                span,
            );
        }

        // Builtin `bitcast(expr, TargetType)`, `$reflect(expr)`, `$expand(str)`, and `unreachable()`.
        if let ExprKind::Ident(s) = &callee.kind {
            if s == "$reflect" && args.len() == 1 {
                let err_mark = self.errors.len();
                if let Some(m @ ConstVal::Member { .. }) = self.eval_const_expr(&args[0].value)
                    && self.errors.len() == err_mark
                {
                    return TypedExpr {
                        kind: TypedExprKind::Const(m),
                        ty: TypeId::INT,
                        span,
                    };
                }
                self.errors.truncate(err_mark);
                let tid = self.resolve_type_or_expr_type(&args[0].value);
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Typeid(self.types.stable_typeid(tid))),
                    ty: TypeId::TYPEID,
                    span,
                };
            }
            if s == "$expand" && args.len() == 1 {
                if let Some(parsed) =
                    self.parse_expansion(&args[0].value, crate::c3::parser::parse_expr_snippet)
                {
                    self.macro_depth += 1;
                    let res = self.check_expr(&parsed, expected);
                    self.macro_depth -= 1;
                    return res;
                }
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::VOID),
                    span,
                };
            }
            if s == "bitcast"
                && args.len() == 2
                && self.lookup_scope(s).is_none()
                && !self
                    .modules
                    .get(&self.cur_mod)
                    .is_some_and(|m| m.macros.contains_key("bitcast"))
                && self.resolve_macro_callee(callee, span).is_none()
            {
                let target_ty = self.resolve_type_or_expr_type(&args[1].value);
                let src = self.check_expr(&args[0].value, None);
                let src_sz = self.types.size_of(src.ty);
                let dst_sz = self.types.size_of(target_ty);
                if src_sz != dst_sz {
                    self.err(
                        span,
                        format!(
                            "bitcast requires equal sizes (`{}` is {src_sz} bytes, `{}` is {dst_sz} bytes)",
                            self.types.type_name(src.ty),
                            self.types.type_name(target_ty),
                        ),
                    );
                    return TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Int(0)),
                        ty: target_ty,
                        span,
                    };
                }
                return TypedExpr {
                    kind: TypedExprKind::Bitcast(Box::new(src)),
                    ty: target_ty,
                    span,
                };
            }
            if s == "unreachable"
                && args.is_empty()
                && self.lookup_scope(s).is_none()
                && self.resolve_macro_callee(callee, span).is_none()
                && self.resolve_fn_callee(callee, span).is_none()
            {
                return TypedExpr {
                    kind: TypedExprKind::Builtin {
                        kind: C3Builtin::Trap,
                        args: Vec::new(),
                    },
                    ty: TypeId::VOID,
                    span,
                };
            }
        }

        // Method call: `receiver.method(args)` or `receiver.$eval(expr)(args)`
        if let ExprKind::Field { base, name } = &callee.kind {
            return self.check_method_call(base, name, args, trailing_body, expected, span);
        }
        if let ExprKind::FieldEval { base, name_expr } = &callee.kind {
            if let Some(name) = self.eval_const_str_name(name_expr) {
                return self.check_method_call(base, &name, args, trailing_body, expected, span);
            }
            self.err(
                name_expr.span,
                "`$eval` method name must be a compile-time string",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }

        // Type-qualified method call: `NativeMutex.lock(&self.mtx)` or `Foo.$eval(...)(&foo)`
        if let ExprKind::TypeAccess { ty, name } = &callee.kind {
            let rty = self.resolve_type(ty);
            if let Some(res) = self.try_check_type_qualified_method_call(
                rty,
                name,
                args,
                trailing_body,
                expected,
                span,
            ) {
                return res;
            }
        }
        if let ExprKind::TypePropEval { ty, prop_expr } = &callee.kind {
            if let Some(prop) = self.eval_const_str_name(prop_expr) {
                let rty = self.resolve_type(ty);
                if let Some(res) = self.try_check_type_qualified_method_call(
                    rty,
                    &prop,
                    args,
                    trailing_body,
                    expected,
                    span,
                ) {
                    return res;
                }
            } else {
                self.err(
                    prop_expr.span,
                    "`$eval` method name must be a compile-time string",
                );
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: expected.unwrap_or(TypeId::INT),
                    span,
                };
            }
        }

        // Macro call vs function call: higher-priority scope wins (e.g. current module or
        // `@builtin` prelude beats auto-imported `std::core::*` macros like `alloc::free`),
        // and never let an inaccessible `@local`/`@private` macro shadow an accessible function.
        let mac_cand = self.resolve_macro_callee(callee, span);
        if let Some((ref mmod, ref mdecl)) = mac_cand
            && self.is_item_accessible(mmod, &mdecl.name)
        {
            let fn_has_higher_prio = matches!(&callee.kind, ExprKind::Ident(n)
            if self.lookup_scope(n).is_none()
                && self.lookup_fn_in_scope_with_mod(n).is_some_and(|(fmod, _)| {
                    self.is_item_accessible(&fmod, n)
                        && self.module_scope_priority(&fmod)
                            < self.module_scope_priority(mmod)
                }));
            if !fn_has_higher_prio {
                let (mmod, mdecl) = mac_cand.unwrap();
                return self.invoke_resolved_macro(
                    &mmod,
                    &mdecl,
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
        }

        // Direct or qualified function call
        if let Some(fid) = self.resolve_fn_callee(callee, span) {
            self.check_pure_call(Some(fid), is_pure_call, span);
            return self.build_direct_call(fid, None, args, span);
        }

        // Implicit generic function call inference: `foo(args...)` for `fn foo(...) <T>`.
        if let Some(fid) = self.try_infer_generic_fn_callee(callee, args, expected, span) {
            self.check_pure_call(Some(fid), is_pure_call, span);
            return self.build_direct_call(fid, None, args, span);
        }
        if let Some((mmod, mdecl)) =
            self.try_infer_generic_macro_callee(callee, args, expected, span)
        {
            return self.invoke_resolved_macro(&mmod, &mdecl, args, trailing_body, expected, span);
        }

        // Fallback to inaccessible macro so visibility diagnostic is still reported.
        if let Some((mmod, mdecl)) = mac_cand {
            self.check_visibility(&mmod, &mdecl.name, span);
            return self.invoke_resolved_macro(&mmod, &mdecl, args, trailing_body, expected, span);
        }

        // Indirect function-pointer call (including distinct & optional `FnPtr?` call lifting)
        let callee_name = Self::expr_display_name(callee);
        let before_callee = self.errors.len();
        let cexpr = self.check_expr(callee, None);
        if self.types.is_optional(cexpr.ty)
            && matches!(
                self.types
                    .get(
                        self.types
                            .unwrap_distinct(self.types.unwrap_optional(cexpr.ty))
                    )
                    .kind,
                TypeKind::FnPtr { .. }
            )
        {
            self.check_pure_call(None, is_pure_call, span);
            return self.lift_one_opt(cexpr, span, |this, fn_expr| {
                this.build_indirect_call_named(fn_expr, callee_name, args, span)
            });
        }
        if matches!(
            self.types.get(self.types.unwrap_distinct(cexpr.ty)).kind,
            TypeKind::FnPtr { .. }
        ) {
            self.check_pure_call(None, is_pure_call, span);
            return self.build_indirect_call_named(cexpr, callee_name, args, span);
        }

        if self.errors.len() == before_callee {
            self.err(span, "callee is not callable");
        }
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: expected.unwrap_or(TypeId::INT),
            span,
        }
    }

    /// `Enum::from_ordinal` of an integer vector: the enum vector of the
    /// lanes' variants, each constant lane checked.
    fn check_from_ordinal_vector(
        &mut self,
        enum_ty: TypeId,
        idx: TypedExpr,
        arg_span: Span,
        span: Span,
    ) -> TypedExpr {
        let poisoned = |idx: TypedExpr| TypedExpr { span, ..idx };
        let (elem, _) = self.types.vector_info(idx.ty).unwrap_or((TypeId::INT, 0));
        if !self.types.is_int(self.types.underlying_repr(elem)) {
            self.err(arg_span, "The ordinal should be an integer.");
            return poisoned(idx);
        }
        let vcount = match self.types.get(enum_ty).kind {
            TypeKind::Enum(ref el) if !el.is_constset => el.variants.len() as u128,
            _ => {
                self.err(
                    arg_span,
                    "'from_ordinal' on constsets does not take vectors.",
                );
                return poisoned(idx);
            }
        };
        for lane in self.eval_typed_const_lanes(&idx).unwrap_or_default() {
            let msg = match lane {
                crate::c3::sema::validate_casts::EvalNum::Signed(v) if v < 0 => {
                    String::from("'from_ordinal' doesn't work on negative numbers.")
                }
                crate::c3::sema::validate_casts::EvalNum::Signed(v) if v as u128 >= vcount => {
                    format!(
                        "The ordinal '{v}' exceeds the max ordinal '{}'.",
                        vcount.saturating_sub(1)
                    )
                }
                crate::c3::sema::validate_casts::EvalNum::Unsigned(u) if u >= vcount => format!(
                    "The ordinal '{u}' exceeds the max ordinal '{}'.",
                    vcount.saturating_sub(1)
                ),
                _ => continue,
            };
            self.err(arg_span, msg);
            return poisoned(idx);
        }
        let Some(to) = self.types.vector_with_elem(idx.ty, enum_ty) else {
            return poisoned(idx);
        };
        self.wrap_enum_cast_safety(idx, to, span)
    }

    /// Members of a generic group are instantiated together, so inside an
    /// instance of `owner_mod`'s group a parameter the call leaves open takes
    /// the instance's binding.
    fn bind_group_params(
        &self,
        owner_mod: &str,
        params: &[crate::c3::ast::GenericParam],
        inferred: &mut BTreeMap<String, TypeId>,
    ) {
        if self
            .generic_inst_origin
            .get(&self.cur_mod)
            .is_none_or(|(m, _)| m != owner_mod)
        {
            return;
        }
        let Some(scope) = self.modules.get(&self.cur_mod) else {
            return;
        };
        for gp in params {
            if !inferred.contains_key(&gp.name)
                && let Some(&t) = scope.types.get(&gp.name)
            {
                inferred.insert(gp.name.clone(), t);
            }
        }
    }

    fn try_infer_generic_fn_callee(
        &mut self,
        callee: &Expr,
        args: &[CallArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<FnId> {
        let (owner_mod, item_name) = match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                self.find_generic_item_in_scope(name)?
            }
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                self.find_generic_item_qualified(&prefix, leaf)?
            }
            _ => return None,
        };
        let tmpl = self
            .generic_items
            .get(&(owner_mod.clone(), item_name.clone()))?
            .clone();
        let crate::c3::ast::TopDecl::Fn(f) = &tmpl.decl else {
            return None;
        };
        if f.receiver_type.is_some()
            || f.generic_params.is_empty()
            || !f.generic_params.iter().all(|gp| gp.is_type)
        {
            return None;
        }
        let param_names: alloc::collections::BTreeSet<&str> =
            f.generic_params.iter().map(|gp| gp.name.as_str()).collect();
        let mut inferred: BTreeMap<String, TypeId> = BTreeMap::new();
        let ((), _) = self.with_speculative_probe(|this| {
            for (i, a) in args.iter().enumerate() {
                let Some(p) = f.params.get(i) else {
                    break;
                };
                let Some(ref pte) = p.ty else {
                    continue;
                };
                if !this.type_expr_mentions_any(pte, &param_names) {
                    continue;
                }
                let arg_ty = this.check_expr(&a.value, None).ty;
                this.unify_generic_type_expr(pte, arg_ty, &param_names, &mut inferred);
            }
            if inferred.len() < f.generic_params.len()
                && let Some(exp_ty) = expected
                && this.type_expr_mentions_any(&f.ret, &param_names)
            {
                this.unify_generic_type_expr(&f.ret, exp_ty, &param_names, &mut inferred);
            }
        });
        self.bind_group_params(&owner_mod, &f.generic_params, &mut inferred);
        if inferred.len() != f.generic_params.len() {
            return None;
        }
        let inst =
            self.instantiate_generic_item_with_types(&owner_mod, &item_name, &inferred, span)?;
        self.modules
            .get(&inst)
            .and_then(|m| m.fns.get(&item_name))
            .copied()
    }

    fn try_infer_generic_macro_callee(
        &mut self,
        callee: &Expr,
        args: &[CallArg],
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<(String, MacroDecl)> {
        let (owner_mod, item_name) = match &callee.kind {
            ExprKind::Ident(name) => {
                if self.lookup_scope(name).is_some() {
                    return None;
                }
                self.find_generic_item_in_scope(name)?
            }
            ExprKind::Path {
                segments,
                generic_args,
            } if generic_args.is_empty() && segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                self.find_generic_item_qualified(&prefix, leaf)?
            }
            _ => return None,
        };
        let tmpl = self
            .generic_items
            .get(&(owner_mod.clone(), item_name.clone()))?
            .clone();
        let crate::c3::ast::TopDecl::Macro(m) = &tmpl.decl else {
            return None;
        };
        if m.receiver_type.is_some()
            || m.generic_params.is_empty()
            || !m.generic_params.iter().all(|gp| gp.is_type)
        {
            return None;
        }
        let param_names: alloc::collections::BTreeSet<&str> =
            m.generic_params.iter().map(|gp| gp.name.as_str()).collect();
        let mut inferred: BTreeMap<String, TypeId> = BTreeMap::new();
        let ((), _) = self.with_speculative_probe(|this| {
            for (i, a) in args.iter().enumerate() {
                let Some(p) = m.params.get(i) else {
                    break;
                };
                let Some(ref pte) = p.ty else {
                    continue;
                };
                if !this.type_expr_mentions_any(pte, &param_names) {
                    continue;
                }
                let arg_ty = this.check_expr(&a.value, None).ty;
                this.unify_generic_type_expr(pte, arg_ty, &param_names, &mut inferred);
            }
            if inferred.len() < m.generic_params.len()
                && let Some(exp_ty) = expected
            {
                if let Some(ref ret_te) = m.ret
                    && this.type_expr_mentions_any(ret_te, &param_names)
                {
                    this.unify_generic_type_expr(ret_te, exp_ty, &param_names, &mut inferred);
                } else if let FnBody::Expr(ref body_e) = m.body
                    && let ExprKind::TypedInit { ref ty, .. } | ExprKind::Cast { ref ty, .. } =
                        body_e.kind
                    && this.type_expr_mentions_any(ty, &param_names)
                {
                    this.unify_generic_type_expr(ty, exp_ty, &param_names, &mut inferred);
                }
            }
        });
        self.bind_group_params(&owner_mod, &m.generic_params, &mut inferred);
        if inferred.len() != m.generic_params.len() {
            return None;
        }
        let inst =
            self.instantiate_generic_item_with_types(&owner_mod, &item_name, &inferred, span)?;
        let mdecl = self
            .modules
            .get(&inst)
            .and_then(|ms| ms.macros.get(&item_name))
            .cloned()?;
        Some((inst, mdecl))
    }

    fn type_expr_mentions_any(
        &self,
        te: &crate::c3::ast::TypeExpr,
        names: &alloc::collections::BTreeSet<&str>,
    ) -> bool {
        use crate::c3::ast::TypeExprKind;
        match &te.kind {
            TypeExprKind::Named { path, generic_args } => {
                (path.len() == 1 && names.contains(path[0].as_str()))
                    || generic_args.iter().any(|ga| match ga {
                        crate::c3::ast::GenericArg::Type(t) => {
                            self.type_expr_mentions_any(t, names)
                        }
                        _ => false,
                    })
            }
            TypeExprKind::Ptr(i)
            | TypeExprKind::Slice(i)
            | TypeExprKind::Array(i, _)
            | TypeExprKind::InferredArray(i)
            | TypeExprKind::Vector(i, _)
            | TypeExprKind::InferredVector(i)
            | TypeExprKind::Optional(i) => self.type_expr_mentions_any(i, names),
            TypeExprKind::FnPtr { ret, params, .. } => {
                self.type_expr_mentions_any(ret, names)
                    || params.iter().any(|p| self.type_expr_mentions_any(p, names))
            }
            _ => false,
        }
    }

    fn unify_generic_type_expr(
        &self,
        te: &crate::c3::ast::TypeExpr,
        actual: TypeId,
        names: &alloc::collections::BTreeSet<&str>,
        out: &mut BTreeMap<String, TypeId>,
    ) {
        use crate::c3::ast::TypeExprKind;
        match &te.kind {
            TypeExprKind::Named { path, generic_args }
                if path.len() == 1
                    && generic_args.is_empty()
                    && names.contains(path[0].as_str()) =>
            {
                out.entry(path[0].clone()).or_insert(actual);
            }
            TypeExprKind::Named { path, generic_args } if !generic_args.is_empty() => {
                let unw = self.types.unwrap_optional(actual);
                let full = self.types.type_name(unw);
                if let Some((mod_part, short)) = full.rsplit_once("::")
                    && path.last().is_some_and(|leaf| leaf == short)
                    && let Some(gargs) = self.generic_inst_args.get(mod_part)
                    && gargs.len() == generic_args.len()
                {
                    for (ga, (_, cv)) in generic_args.iter().zip(gargs.iter()) {
                        if let (crate::c3::ast::GenericArg::Type(sub_te), ConstVal::Typeid(raw)) =
                            (ga, cv)
                            && let Some(sub_tid) = self.find_type_by_stable_id(*raw)
                        {
                            self.unify_generic_type_expr(sub_te, sub_tid, names, out);
                        }
                    }
                }
            }
            TypeExprKind::Slice(inner) => {
                if let Some(elem) = self
                    .types
                    .slice_elem(actual)
                    .or_else(|| self.types.array_info(actual).map(|(e, _)| e))
                    .or_else(|| self.types.vector_info(actual).map(|(e, _)| e))
                {
                    self.unify_generic_type_expr(inner, elem, names, out);
                }
            }
            TypeExprKind::Ptr(inner) => {
                if let Some(pe) = self.types.ptr_elem(actual) {
                    self.unify_generic_type_expr(inner, pe, names, out);
                }
            }
            TypeExprKind::Array(inner, _) | TypeExprKind::InferredArray(inner) => {
                if let Some((ae, _)) = self.types.array_info(actual) {
                    self.unify_generic_type_expr(inner, ae, names, out);
                }
            }
            TypeExprKind::Vector(inner, _) | TypeExprKind::InferredVector(inner) => {
                if let Some((ve, _)) = self.types.vector_info(actual) {
                    self.unify_generic_type_expr(inner, ve, names, out);
                }
            }
            TypeExprKind::Optional(inner) => {
                let unw = self.types.unwrap_optional(actual);
                self.unify_generic_type_expr(inner, unw, names, out);
            }
            _ => {}
        }
    }

    fn module_scope_priority(&self, owner: &str) -> usize {
        if owner == self.cur_mod {
            return 0;
        }
        if let Some(m) = self.modules.get(&self.cur_mod)
            && let Some(pos) = m.imports.iter().position(|imp| imp == owner)
        {
            return pos + 1;
        }
        usize::MAX
    }

    fn invoke_resolved_macro(
        &mut self,
        mmod: &str,
        mdecl: &MacroDecl,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let eff_mod = if mmod == "__prelude__" {
            self.prelude_macro_origin
                .get(&mdecl.name)
                .cloned()
                .unwrap_or_else(|| String::from(mmod))
        } else {
            String::from(mmod)
        };
        let munit = if eff_mod == self.cur_mod
            && self.modules.get(&eff_mod).is_some_and(|m| {
                m.local_macros
                    .contains_key(&(self.eff_unit_idx(), mdecl.name.clone()))
            }) {
            self.eff_unit_idx()
        } else {
            self.macro_units
                .get(&(eff_mod.clone(), mdecl.name.clone()))
                .or_else(|| {
                    self.macro_units
                        .get(&(String::from(mmod), mdecl.name.clone()))
                })
                .copied()
                .unwrap_or(self.cur_unit_idx)
        };
        self.expand_macro_call(
            (&eff_mod, munit),
            mdecl,
            None,
            args,
            trailing_body,
            expected,
            span,
        )
    }

    fn try_check_type_qualified_method_call(
        &mut self,
        rty: TypeId,
        method_name: &str,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> Option<TypedExpr> {
        let mut candidates = alloc::vec![rty];
        let unw = self.types.unwrap_distinct(rty);
        if unw != rty {
            candidates.push(unw);
        }
        let base_len = candidates.len();
        for i in 0..base_len {
            match self.types.get(candidates[i]).kind {
                TypeKind::Vector { elem, len } if len > 0 => {
                    let w = self.types.make_vector(elem, 0);
                    if !candidates.contains(&w) {
                        candidates.push(w);
                    }
                }
                TypeKind::Array { elem, len } if len > 0 => {
                    let w = self.types.make_array(elem, 0);
                    if !candidates.contains(&w) {
                        candidates.push(w);
                    }
                }
                _ => {}
            }
        }
        for (_, anc) in self.types.inline_ancestors(rty) {
            if !candidates.contains(&anc) {
                candidates.push(anc);
            }
        }
        for &cty in &candidates {
            if let Some((mmod, munit, mdecl)) = self
                .macro_methods
                .get(&(cty, String::from(method_name)))
                .cloned()
            {
                self.check_method_visibility(cty, method_name, span);
                let (recv, rest) = if let Some(first) = args.first() {
                    (Some(self.check_expr(&first.value, None)), &args[1..])
                } else {
                    (None, args)
                };
                return Some(self.expand_macro_call(
                    (&mmod, munit),
                    &mdecl,
                    recv,
                    rest,
                    trailing_body,
                    expected,
                    span,
                ));
            }
        }
        for &cty in &candidates {
            if let Some(&fid) = self.methods.get(&(cty, String::from(method_name))) {
                self.check_method_visibility(cty, method_name, span);
                let (recv, rest) = if let Some(first) = args.first() {
                    (Some(self.check_expr(&first.value, None)), &args[1..])
                } else {
                    (None, args)
                };
                return Some(self.build_direct_call(fid, recv, rest, span));
            }
        }
        None
    }

    fn check_method_call(
        &mut self,
        base: &Expr,
        method_name: &str,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if let Some(error) = self.builtin_member_error(base) {
            return error;
        }
        let recv = self.check_lvalue_expr(base);
        if self.types.is_optional(recv.ty) {
            return self.lift_one_opt(recv, span, |this, inner| {
                this.check_method_call_on_recv(
                    inner,
                    method_name,
                    args,
                    trailing_body,
                    expected,
                    span,
                )
            });
        }
        self.check_method_call_on_recv(recv, method_name, args, trailing_body, expected, span)
    }

    /// True when `name` on a value of `ty` is a built-in member, which a method
    /// of that name does not replace: `len` of an array, a vector, or a slice
    /// without `[]`, `ptr` of a slice or `any`, `type` of `any`, and `ordinal`
    /// of an enum.
    fn is_builtin_member(&self, ty: TypeId, name: &str) -> bool {
        let flat = self.types.unwrap_distinct(ty);
        match (&self.types.get(flat).kind, name) {
            (TypeKind::Array { .. } | TypeKind::Vector { .. }, "len") => true,
            (TypeKind::Slice(_), "len") => self.find_operator(ty, OperatorKind::Index).is_none(),
            (TypeKind::Slice(_) | TypeKind::Any, "ptr") | (TypeKind::Any, "type") => true,
            (TypeKind::Enum(e), "ordinal") => !e.is_constset,
            _ => false,
        }
    }

    fn check_method_call_on_recv(
        &mut self,
        recv: TypedExpr,
        method_name: &str,
        args: &[CallArg],
        trailing_body: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let rty = recv.ty;
        let deref_ty = self.types.ptr_elem(rty);

        // `@tag` queries on functions, lambdas, and struct members.
        if matches!(method_name, "has_tag" | "get_tag") && args.len() == 1 {
            let owner = match recv.kind {
                TypedExprKind::FnRef(fid) => Some(self.fn_tag_owner(fid)),
                TypedExprKind::Const(ConstVal::Member {
                    owner_ty,
                    field_idx,
                }) => Some(self.field_tag_owner(owner_ty, field_idx)),
                _ => None,
            };
            if let Some(owner) = owner {
                return self.check_tag_query(&owner, method_name, &args[0].value, expected, span);
            }
        }

        if self.is_builtin_member(rty, method_name) {
            self.err(
                span,
                "This value cannot be invoked, did you accidentally add ()?",
            );
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }
        self.ensure_pending_method_registered(rty, method_name);
        if let Some(dt) = deref_ty {
            self.ensure_pending_method_registered(dt, method_name);
        }

        // Search exact type, pointee type, EVERY step of any `Distinct` typedef chain
        // (e.g. `PathPosix -> PathCommon -> String -> char[]`), and inline parents.
        let mut candidates = alloc::vec![rty];
        if let Some(dt) = deref_ty {
            candidates.push(dt);
        }
        let push_distinct_chain = |mut cur: TypeId, out: &mut Vec<TypeId>| {
            for _ in 0..self.types.len() {
                if let TypeKind::Distinct { inner, .. } = self.types.get(cur).kind {
                    if !out.contains(&inner) {
                        out.push(inner);
                    }
                    cur = inner;
                } else {
                    break;
                }
            }
        };
        push_distinct_chain(rty, &mut candidates);
        if let Some(dt) = deref_ty {
            push_distinct_chain(dt, &mut candidates);
        }
        // Append the 64-bit integer aliases (`usz`/`uptr` <-> `ulong`, `sz`/`iptr` <-> `long`)
        // and wildcard vector (`T[<*>]`) / array (`T[*]`) method receiver candidates.
        let base_cands_len = candidates.len();
        for i in 0..base_cands_len {
            let cty = candidates[i];
            let alias_int = match cty {
                TypeId::USZ | TypeId::UPTR => Some(TypeId::ULONG),
                TypeId::ISZ | TypeId::IPTR => Some(TypeId::LONG),
                TypeId::ULONG => Some(TypeId::USZ),
                TypeId::LONG => Some(TypeId::ISZ),
                _ => None,
            };
            if let Some(at) = alias_int
                && !candidates.contains(&at)
            {
                candidates.push(at);
            }
            match self.types.get(cty).kind {
                TypeKind::Vector { elem, len } if len > 0 => {
                    let wild = self.types.make_vector(elem, 0);
                    if !candidates.contains(&wild) {
                        candidates.push(wild);
                    }
                }
                TypeKind::Array { elem, len } if len > 0 => {
                    let wild = self.types.make_array(elem, 0);
                    if !candidates.contains(&wild) {
                        candidates.push(wild);
                    }
                }
                _ => {}
            }
        }
        // Check macro methods first
        for &cty in &candidates {
            if let Some((mmod, munit, mdecl)) = self
                .macro_methods
                .get(&(cty, String::from(method_name)))
                .cloned()
            {
                self.check_method_visibility(cty, method_name, span);
                let eff_recv = if let Some(dty) = deref_ty
                    && cty != rty
                    && mdecl
                        .params
                        .first()
                        .is_some_and(|p| p.kind != MacroParamKind::Ref)
                {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv
                };
                return self.expand_macro_call(
                    (&mmod, munit),
                    &mdecl,
                    Some(eff_recv),
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
        }
        for &cty in &candidates {
            if let Some(&fid) = self.methods.get(&(cty, String::from(method_name))) {
                self.check_method_visibility(cty, method_name, span);
                return self.build_direct_call(fid, Some(recv), args, span);
            }
        }

        // Method inheritance through `inline` struct fields.
        let base_struct_ty = deref_ty.unwrap_or(rty);
        for (offset, anc_ty) in self.types.inline_ancestors(base_struct_ty) {
            let anc_base = self.types.unwrap_distinct(anc_ty);
            let sub_recv = |recv_expr: TypedExpr| {
                let obj = if let Some(dty) = deref_ty {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv_expr)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv_expr
                };
                TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(obj),
                        offset,
                        bitfield: None,
                        member: None,
                    },
                    ty: anc_ty,
                    span,
                }
            };
            for &aty in &[anc_ty, anc_base] {
                if let Some((mmod, munit, mdecl)) = self
                    .macro_methods
                    .get(&(aty, String::from(method_name)))
                    .cloned()
                {
                    return self.expand_macro_call(
                        (&mmod, munit),
                        &mdecl,
                        Some(sub_recv(recv)),
                        args,
                        trailing_body,
                        expected,
                        span,
                    );
                }
                if let Some(&fid) = self.methods.get(&(aty, String::from(method_name))) {
                    self.check_method_visibility(aty, method_name, span);
                    return self.build_direct_call(fid, Some(sub_recv(recv)), args, span);
                }
            }
            if self.types.is_interface(anc_ty)
                && self
                    .types
                    .interface_layout(anc_ty)
                    .is_some_and(|il| il.methods.iter().any(|m| m.name == method_name))
            {
                return self.check_method_call_on_recv(
                    sub_recv(recv),
                    method_name,
                    args,
                    trailing_body,
                    expected,
                    span,
                );
            }
        }

        // Dynamic dispatch on an `interface` value (or pointer to interface).
        let iface_ty_opt = if self.types.is_interface(rty) {
            Some((rty, recv.clone()))
        } else if let Some(dty) = deref_ty
            && self.types.is_interface(dty)
        {
            Some((
                dty,
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(recv.clone())),
                    ty: dty,
                    span,
                },
            ))
        } else {
            None
        };
        if let Some((ity, irecv)) = iface_ty_opt
            && let Some(il) = self.types.interface_layout(ity).cloned()
            && let Some(msig) = il.methods.iter().find(|m| m.name == method_name)
        {
            let targs = self.check_interface_call_args(ity, msig, args, span);
            let method_hash =
                fnv1a_64_nonzero(format!("iface:{}::{}", il.name, msig.name).as_bytes());
            let mut targets = Vec::new();
            let mut seen_tids = alloc::collections::BTreeSet::new();
            let all_type_count = self.types.len();
            for tid_raw in 0..all_type_count {
                let cty = TypeId(tid_raw as u32);
                if !matches!(
                    self.types.get(cty).kind,
                    TypeKind::Struct(_)
                        | TypeKind::Distinct { .. }
                        | TypeKind::Enum(_)
                        | TypeKind::Bitstruct(_)
                ) {
                    continue;
                }
                if self.type_implements_interface(cty, ity).is_ok()
                    && let Some((fid, off)) = self.find_method_for_type(cty, method_name)
                    && !self.fn_sigs[fid.0 as usize].is_extern
                {
                    let tid_val = self.types.stable_typeid(cty);
                    if seen_tids.insert(tid_val) {
                        targets.push((tid_val, fid, off));
                    }
                }
            }
            let on_miss = if !msig.is_optional && self.safe_mode_panic_enabled() {
                Some(Box::new(self.build_safe_panic_stmt(
                    String::from("No method could be found on target"),
                    format!("No method '{method_name}' could be found on target"),
                    Vec::new(),
                    span,
                )))
            } else {
                None
            };
            return TypedExpr {
                kind: TypedExprKind::InterfaceCall {
                    receiver: Box::new(irecv),
                    args: targs,
                    param_tys: msig.params.clone(),
                    method_hash,
                    targets,
                    is_optional: msig.is_optional,
                    on_miss,
                },
                ty: msig.ret,
                span,
            };
        }

        // Check function pointer field (including distinct or optional `FnPtr` fields): `obj.cb(args)`
        if let Some((off, fty, _)) = self
            .types
            .lookup_field(deref_ty.unwrap_or(rty), method_name)
        {
            let opt_inner = self.types.unwrap_optional(fty);
            let fp_kind = self
                .types
                .get(self.types.unwrap_distinct(opt_inner))
                .kind
                .clone();
            if matches!(fp_kind, TypeKind::FnPtr { .. }) {
                let base_obj = if let Some(dty) = deref_ty {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv
                };
                let fp = TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(base_obj),
                        offset: off,
                        bitfield: None,
                        member: None,
                    },
                    ty: fty,
                    span,
                };
                if self.types.is_optional(fty) {
                    return self.lift_one_opt(fp, span, |this, inner_fp| {
                        this.build_indirect_call(inner_fp, args, span)
                    });
                }
                return self.build_indirect_call(fp, args, span);
            }
        }

        // Check enum associated `FnPtr` value (`c.func(args)` on `enum Col : int (IntFn func)`).
        let enum_cand = self.types.unwrap_inline_distinct(deref_ty.unwrap_or(rty));
        if let TypeKind::Enum(el) = self.types.get(enum_cand).kind.clone()
            && let Some((idx, (_, fty))) = el
                .assoc_fields
                .iter()
                .enumerate()
                .find(|(_, (fnm, _))| fnm == method_name)
        {
            let opt_inner = self.types.unwrap_optional(*fty);
            if matches!(
                self.types.get(self.types.unwrap_distinct(opt_inner)).kind,
                TypeKind::FnPtr { .. }
            ) {
                let base_obj = if let Some(dty) = deref_ty {
                    TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(recv)),
                        ty: dty,
                        span,
                    }
                } else {
                    recv
                };
                let enum_obj = if base_obj.ty != enum_cand {
                    let from = base_obj.ty;
                    TypedExpr {
                        kind: TypedExprKind::Cast {
                            expr: Box::new(base_obj),
                            from,
                            to: enum_cand,
                        },
                        ty: enum_cand,
                        span,
                    }
                } else {
                    base_obj
                };
                let fp = TypedExpr {
                    kind: TypedExprKind::EnumAssoc {
                        enum_ty: enum_cand,
                        expr: Box::new(enum_obj),
                        assoc_idx: idx,
                    },
                    ty: *fty,
                    span,
                };
                if self.types.is_optional(*fty) {
                    return self.lift_one_opt(fp, span, |this, inner_fp| {
                        this.build_indirect_call(inner_fp, args, span)
                    });
                }
                return self.build_indirect_call(fp, args, span);
            }
        }

        self.err(
            span,
            format!(
                "There is no member or method '{method_name}' on '{}'",
                super::super::eval::short_type_display(&self.types, rty)
            ),
        );
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: expected.unwrap_or(TypeId::INT),
            span,
        }
    }

    fn check_interface_call_args(
        &mut self,
        ity: TypeId,
        msig: &crate::c3::types::InterfaceMethodSig,
        args: &[CallArg],
        span: Span,
    ) -> Vec<TypedExpr> {
        let Some((iface_mod, param_sigs)) = self
            .iface_method_params
            .get(&(ity, msig.name.clone()))
            .cloned()
        else {
            let mut targs = Vec::new();
            for (i, a) in args.iter().enumerate() {
                let pt = msig.params.get(i).copied();
                let ce = self.check_expr(&a.value, pt);
                targs.push(if let Some(p) = pt {
                    self.coerce_expr(ce, p)
                } else {
                    ce
                });
            }
            return targs;
        };
        let mut ordered: Vec<Option<TypedExpr>> = alloc::vec![None; param_sigs.len()];
        let mut pos_idx = 0usize;
        let mut arg_idx = 0usize;
        while arg_idx < args.len() {
            let a = &args[arg_idx];
            if let Some(ref aname) = a.name {
                if let Some((pi, ps)) = param_sigs
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.name.as_deref() == Some(aname.as_str()))
                {
                    let ce = self.check_expr(&a.value, Some(ps.ty));
                    ordered[pi] = Some(self.coerce_expr(ce, ps.ty));
                } else {
                    self.err(a.span, format!("unknown named argument `{aname}`"));
                }
                arg_idx += 1;
            } else if pos_idx < param_sigs.len() {
                if let Some(elem_ty) = param_sigs[pos_idx].vararg_elem {
                    let slice_ty = param_sigs[pos_idx].ty;
                    let mut va_args = Vec::new();
                    while arg_idx < args.len() && args[arg_idx].name.is_none() {
                        va_args.push(&args[arg_idx]);
                        arg_idx += 1;
                    }
                    ordered[pos_idx] = Some(self.pack_typed_varargs(
                        elem_ty,
                        slice_ty,
                        &va_args,
                        param_sigs[pos_idx].is_vararg_untyped,
                        span,
                    ));
                    pos_idx += 1;
                } else {
                    let pty = param_sigs[pos_idx].ty;
                    let ce = self.check_expr(&a.value, Some(pty));
                    ordered[pos_idx] = Some(self.coerce_expr(ce, pty));
                    pos_idx += 1;
                    arg_idx += 1;
                }
            } else {
                arg_idx += 1;
            }
        }
        let mut final_args = Vec::with_capacity(param_sigs.len());
        for (i, slot) in ordered.into_iter().enumerate() {
            if let Some(v) = slot {
                final_args.push(v);
            } else if let Some(elem_ty) = param_sigs[i].vararg_elem {
                final_args.push(self.pack_typed_varargs(
                    elem_ty,
                    param_sigs[i].ty,
                    &[],
                    param_sigs[i].is_vararg_untyped,
                    span,
                ));
            } else if let Some(ref def_expr) = param_sigs[i].default {
                let prev_mod = if !iface_mod.is_empty() {
                    Some(core::mem::replace(&mut self.cur_mod, iface_mod.clone()))
                } else {
                    None
                };
                let saved_scopes = core::mem::take(&mut self.scopes);
                let saved_mos = core::mem::take(&mut self.macro_owner_stack);
                let key = (iface_mod.clone(), msig.name.clone(), i);
                let ce = self.check_default_value(key, def_expr, param_sigs[i].ty);
                self.macro_owner_stack = saved_mos;
                self.scopes = saved_scopes;
                if let Some(pm) = prev_mod {
                    self.cur_mod = pm;
                }
                final_args.push(self.coerce_expr(ce, param_sigs[i].ty));
            } else {
                self.err(
                    span,
                    format!("missing argument {} in call to `{}`", i + 1, msig.name),
                );
                final_args.push(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: param_sigs[i].ty,
                    span,
                });
            }
        }
        final_args
    }

    fn build_direct_call(
        &mut self,
        fid: FnId,
        receiver: Option<TypedExpr>,
        args: &[CallArg],
        span: Span,
    ) -> TypedExpr {
        let sig = self.fn_sigs[fid.0 as usize].clone();
        let param_offset = usize::from(receiver.is_some() && !sig.params.is_empty());
        if let Some(&fmt_idx) = self.fn_format_attrs.get(&fid) {
            let va_start_param = sig
                .params
                .iter()
                .position(|p| p.vararg_elem.is_some())
                .or_else(|| sig.is_variadic.then_some(sig.params.len()));
            self.check_format_attr_call(fmt_idx, args, param_offset, va_start_param);
        }
        self.check_named_args_in_order(args, |aname| {
            sig.params
                .iter()
                .position(|p| p.name.as_deref() == Some(aname))
                .map(|i| i.saturating_sub(param_offset))
        });
        let mut ordered: Vec<Option<TypedExpr>> = alloc::vec![None; sig.params.len()];
        let mut extra_variadic: Vec<TypedExpr> = Vec::new();
        let mut pos_idx = 0usize;

        if let Some(recv) = receiver
            && let Some(first_param) = sig.params.first()
        {
            let adapted = if recv.ty == first_param.ty {
                recv
            } else if self.types.ptr_elem(first_param.ty) == Some(recv.ty)
                || (self.types.is_ptr(first_param.ty) && !self.types.is_ptr(recv.ty))
            {
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(recv)),
                    ty: first_param.ty,
                    span,
                }
            } else if self.types.ptr_elem(recv.ty) == Some(first_param.ty)
                || (!self.types.is_ptr(first_param.ty) && self.types.is_ptr(recv.ty))
            {
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(recv)),
                    ty: first_param.ty,
                    span,
                }
            } else {
                self.coerce_expr(recv, first_param.ty)
            };
            ordered[0] = Some(adapted);
            pos_idx = 1;
        }

        let mut has_lifted_opt = false;
        let mut splat_setup: Vec<TypedStmt> = Vec::new();
        let mut arg_idx = 0usize;
        while arg_idx < args.len() {
            let a = &args[arg_idx];
            if a.is_splat
                && a.name.is_none()
                && (pos_idx >= sig.params.len() || sig.params[pos_idx].vararg_elem.is_none())
            {
                if let Some(elems) = self.try_expand_runtime_splat(a, &mut splat_setup) {
                    for elem_e in elems {
                        if pos_idx < sig.params.len() {
                            let pty = sig.params[pos_idx].ty;
                            ordered[pos_idx] = Some(self.coerce_expr(elem_e, pty));
                            pos_idx += 1;
                        } else {
                            extra_variadic.push(elem_e);
                        }
                    }
                    arg_idx += 1;
                    continue;
                }
                let _ = self.check_expr(&a.value, None);
                self.err(
                    a.span,
                    "Only a value with a length known at compile time can be splatted.",
                );
                arg_idx += 1;
                continue;
            }
            if let Some(ref aname) = a.name {
                if let Some((pi, ps)) = sig
                    .params
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.name.as_deref() == Some(aname.as_str()))
                {
                    let ce = self.check_expr(&a.value, Some(ps.ty));
                    if self.types.is_optional(ce.ty) && !self.types.is_optional(ps.ty) {
                        has_lifted_opt = true;
                        ordered[pi] = Some(ce);
                    } else {
                        ordered[pi] = Some(self.coerce_expr(ce, ps.ty));
                    }
                } else {
                    self.err(a.span, format!("unknown named argument `{aname}`"));
                }
                arg_idx += 1;
            } else if pos_idx < sig.params.len() {
                if let Some(elem_ty) = sig.params[pos_idx].vararg_elem {
                    let slice_ty = sig.params[pos_idx].ty;
                    let mut va_args = Vec::new();
                    while arg_idx < args.len() && args[arg_idx].name.is_none() {
                        va_args.push(&args[arg_idx]);
                        arg_idx += 1;
                    }
                    let packed = self.pack_typed_varargs(
                        elem_ty,
                        slice_ty,
                        &va_args,
                        sig.params[pos_idx].is_vararg_untyped,
                        span,
                    );
                    if self.types.is_optional(packed.ty) && !self.types.is_optional(slice_ty) {
                        has_lifted_opt = true;
                    }
                    ordered[pos_idx] = Some(packed);
                    pos_idx += 1;
                } else {
                    let pty = sig.params[pos_idx].ty;
                    let ce = self.check_expr(&a.value, Some(pty));
                    if self.types.is_optional(ce.ty) && !self.types.is_optional(pty) {
                        has_lifted_opt = true;
                        ordered[pos_idx] = Some(ce);
                    } else {
                        ordered[pos_idx] = Some(self.coerce_expr(ce, pty));
                    }
                    pos_idx += 1;
                    arg_idx += 1;
                }
            } else {
                let mut ve = self.check_expr(&a.value, None);
                if sig.is_extern && matches!(ve.kind, TypedExprKind::StringLit(_)) {
                    ve = self.coerce_expr(ve, TypeId::CHAR_PTR);
                }
                extra_variadic.push(ve);
                arg_idx += 1;
            }
        }

        let mut final_args = Vec::new();
        for (i, slot) in ordered.into_iter().enumerate() {
            if let Some(v) = slot {
                final_args.push(v);
            } else if let Some(elem_ty) = sig.params[i].vararg_elem {
                final_args.push(self.pack_typed_varargs(
                    elem_ty,
                    sig.params[i].ty,
                    &[],
                    sig.params[i].is_vararg_untyped,
                    span,
                ));
            } else if let Some(ref def_expr) = sig.params[i].default {
                let prev_mod = if !sig.module.is_empty() {
                    Some(core::mem::replace(&mut self.cur_mod, sig.module.clone()))
                } else {
                    None
                };
                let saved_scopes = core::mem::take(&mut self.scopes);
                let saved_mos = core::mem::take(&mut self.macro_owner_stack);
                let key = (sig.module.clone(), sig.name.clone(), i);
                let ce = self.check_default_value(key, def_expr, sig.params[i].ty);
                self.macro_owner_stack = saved_mos;
                self.scopes = saved_scopes;
                if let Some(pm) = prev_mod {
                    self.cur_mod = pm;
                }
                final_args.push(self.coerce_expr(ce, sig.params[i].ty));
            } else {
                self.err(
                    span,
                    format!("missing argument {} in call to `{}`", i + 1, sig.name),
                );
                final_args.push(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Int(0)),
                    ty: sig.params[i].ty,
                    span,
                });
            }
        }
        final_args.extend(extra_variadic);
        for (i, p) in sig.params.iter().enumerate() {
            if let Some(arg_e) = final_args.get(i) {
                self.check_call_arg_inout_and_const(p.inout_mode, arg_e, arg_e.span);
                if p.nonnull
                    && self.types.is_ptr(p.ty)
                    && matches!(arg_e.kind, TypedExprKind::Const(ConstVal::Null))
                {
                    self.err(arg_e.span, "You may not pass null to the '&' parameter.");
                }
            }
        }
        self.check_fn_static_requires(fid, &final_args, span);

        let call_expr = if has_lifted_opt {
            self.wrap_lifted_opt_call(fid, &sig, final_args, span)
        } else {
            TypedExpr {
                kind: TypedExprKind::Call {
                    callee: if sig.is_extern {
                        Callee::Extern(fid)
                    } else {
                        Callee::Direct(fid)
                    },
                    args: final_args,
                },
                ty: sig.ret,
                span,
            }
        };
        if splat_setup.is_empty() {
            call_expr
        } else {
            let rty = call_expr.ty;
            TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: splat_setup,
                    value: Some(Box::new(call_expr)),
                },
                ty: rty,
                span,
            }
        }
    }

    pub(super) fn pack_typed_varargs(
        &mut self,
        elem_ty: TypeId,
        slice_ty: TypeId,
        va_args: &[&CallArg],
        is_untyped_any: bool,
        span: Span,
    ) -> TypedExpr {
        if va_args.len() == 1 && va_args[0].is_splat {
            let e = self.check_expr(&va_args[0].value, None);
            let eu = self.types.unwrap_optional(e.ty);
            let elem_is_any = self.types.slice_elem(eu) == Some(TypeId::ANY)
                || self
                    .types
                    .array_info(eu)
                    .is_some_and(|(el, _)| el == TypeId::ANY);
            if !is_untyped_any || elem_is_any {
                if self.types.is_optional(e.ty) {
                    return self.lift_one_opt(e, span, |this, inner| {
                        this.coerce_splat_to_slice(inner, slice_ty, span)
                    });
                }
                return self.coerce_splat_to_slice(e, slice_ty, span);
            }
        }
        if va_args.is_empty() {
            let pty = self.types.make_ptr(elem_ty);
            return TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Null),
                        ty: pty,
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: slice_ty,
                span,
            };
        }
        let mut stmts = Vec::new();
        let mut flat_items: Vec<(TypedExpr, Span)> = Vec::with_capacity(va_args.len());
        for a in va_args {
            if a.is_splat
                && let Some(elems) = self.try_expand_runtime_splat(a, &mut stmts)
            {
                for el in elems {
                    flat_items.push((el, a.span));
                }
                continue;
            }
            let raw = self.check_expr(
                &a.value,
                if elem_ty == TypeId::ANY {
                    None
                } else {
                    Some(elem_ty)
                },
            );
            flat_items.push((raw, a.span));
        }
        let mut packed = Vec::with_capacity(flat_items.len());
        let mut opt_lifted: Vec<(crate::c3::hir::LocalId, TypeId, TypedExpr)> = Vec::new();
        for (i, (mut raw, aspan)) in flat_items.into_iter().enumerate() {
            let ce = if elem_ty == TypeId::ANY {
                if self.types.is_optional(raw.ty) {
                    let oty = raw.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(format!("__va_opt_{i}"), oty, false);
                    opt_lifted.push((olid, oty, raw));
                    raw = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: aspan,
                        })),
                        ty: ity,
                        span: aspan,
                    };
                }
                if !is_untyped_any && raw.ty == TypeId::ANY {
                    raw
                } else if !is_untyped_any && matches!(self.types.get(raw.ty).kind, TypeKind::Ptr(_))
                {
                    self.coerce_expr(raw, TypeId::ANY)
                } else {
                    let rty = raw.ty;
                    let box_lid = self.alloc_local(format!("__va_any_{i}"), rty, false);
                    stmts.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: box_lid,
                            init: Some(raw),
                            zero_init: false,
                        },
                        span: aspan,
                    });
                    let ptr_expr = TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(box_lid),
                            ty: rty,
                            span: aspan,
                        })),
                        ty: self.types.make_ptr(rty),
                        span: aspan,
                    };
                    self.coerce_expr(ptr_expr, TypeId::ANY)
                }
            } else {
                if self.types.is_optional(raw.ty) && !self.types.is_optional(elem_ty) {
                    let oty = raw.ty;
                    let ity = self.types.unwrap_optional(oty);
                    let olid = self.alloc_local(format!("__va_opt_{i}"), oty, false);
                    opt_lifted.push((olid, oty, raw));
                    raw = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(olid),
                            ty: oty,
                            span: aspan,
                        })),
                        ty: ity,
                        span: aspan,
                    };
                }
                self.coerce_expr(raw, elem_ty)
            };
            packed.push(ce);
        }
        let arr_ty = self.types.make_array(elem_ty, packed.len() as u64);
        let arr_local = self.alloc_local(String::from("__va_arr"), arr_ty, false);
        let count = packed.len() as u128;
        stmts.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: arr_local,
                init: Some(TypedExpr {
                    kind: TypedExprKind::ArrayLit(packed),
                    ty: arr_ty,
                    span,
                }),
                zero_init: true,
            },
            span,
        });
        let pty = self.types.make_ptr(elem_ty);
        let slice_expr = TypedExpr {
            kind: TypedExprKind::SliceMake {
                ptr: Box::new(TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                        kind: TypedExprKind::Local(arr_local),
                        ty: arr_ty,
                        span,
                    })),
                    ty: pty,
                    span,
                }),
                len: Box::new(TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Uint(count)),
                    ty: TypeId::USZ,
                    span,
                }),
            },
            ty: slice_ty,
            span,
        };
        let packed_block = TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts,
                value: Some(Box::new(slice_expr)),
            },
            ty: slice_ty,
            span,
        };
        if opt_lifted.is_empty() {
            return packed_block;
        }
        let res_opt_ty = self.types.make_optional(slice_ty);
        let out_lid = self.alloc_local(String::from("__va_opt_res"), res_opt_ty, false);
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        let mut body_stmt = TypedStmt {
            kind: TypedStmtKind::Expr(TypedExpr {
                kind: TypedExprKind::Assign {
                    lhs: Box::new(out_ref.clone()),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(packed_block)),
                        ty: res_opt_ty,
                        span,
                    }),
                },
                ty: res_opt_ty,
                span,
            }),
            span,
        };
        for (olid, oty, oexpr) in opt_lifted.into_iter().rev() {
            let br = make_opt_fault_branch(olid, oty, &out_ref, res_opt_ty, body_stmt, span);
            body_stmt = TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: olid,
                            init: Some(oexpr),
                            zero_init: false,
                        },
                        span,
                    },
                    br,
                ]),
                span,
            };
        }
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: alloc::vec![
                    TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: out_lid,
                            init: None,
                            zero_init: true,
                        },
                        span,
                    },
                    body_stmt,
                ],
                value: Some(Box::new(out_ref)),
            },
            ty: res_opt_ty,
            span,
        }
    }

    fn coerce_splat_to_slice(&mut self, e: TypedExpr, slice_ty: TypeId, span: Span) -> TypedExpr {
        if self.types.is_slice(e.ty) {
            return self.coerce_expr(e, slice_ty);
        }
        if let Some((elem, n)) = self
            .types
            .array_info(e.ty)
            .or_else(|| self.types.vector_info(e.ty))
        {
            let (init_s, tmp_ref) = self.alloc_temp_storage("__va_splat_arr", e.ty, e, false, span);
            let pty = self.types.make_ptr(elem);
            if self.types.slice_elem(slice_ty) == Some(TypeId::ANY) && elem != TypeId::ANY {
                let mut stmts = alloc::vec![init_s];
                let base_ptr = TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(tmp_ref)),
                    ty: pty,
                    span,
                };
                let esz = self.types.size_of(elem);
                let tid_val = self.types.stable_typeid(elem);
                let mut any_elems = Vec::with_capacity(n as usize);
                for i in 0..n {
                    let elem_lval = TypedExpr {
                        kind: TypedExprKind::Index {
                            base: Box::new(base_ptr.clone()),
                            index: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Int(i128::from(i))),
                                ty: TypeId::ISZ,
                                span,
                            }),
                            elem_size: esz,
                            bound: None,
                        },
                        ty: elem,
                        span,
                    };
                    let ptr_e = TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(elem_lval)),
                        ty: pty,
                        span,
                    };
                    any_elems.push(TypedExpr {
                        kind: TypedExprKind::AnyMake {
                            ptr: Box::new(ptr_e),
                            typeid: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Typeid(tid_val)),
                                ty: TypeId::TYPEID,
                                span,
                            }),
                        },
                        ty: TypeId::ANY,
                        span,
                    });
                }
                let any_arr_ty = self.types.make_array(TypeId::ANY, n);
                let any_arr_lid =
                    self.alloc_local(String::from("__va_splat_any"), any_arr_ty, false);
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: any_arr_lid,
                        init: Some(TypedExpr {
                            kind: TypedExprKind::ArrayLit(any_elems),
                            ty: any_arr_ty,
                            span,
                        }),
                        zero_init: true,
                    },
                    span,
                });
                let sl = TypedExpr {
                    kind: TypedExprKind::SliceMake {
                        ptr: Box::new(TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(any_arr_lid),
                                ty: any_arr_ty,
                                span,
                            })),
                            ty: self.types.make_ptr(TypeId::ANY),
                            span,
                        }),
                        len: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                            ty: TypeId::USZ,
                            span,
                        }),
                    },
                    ty: slice_ty,
                    span,
                };
                return TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts,
                        value: Some(Box::new(sl)),
                    },
                    ty: slice_ty,
                    span,
                };
            }
            let sl = TypedExpr {
                kind: TypedExprKind::SliceMake {
                    ptr: Box::new(TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(tmp_ref)),
                        ty: pty,
                        span,
                    }),
                    len: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: self.types.make_slice(elem),
                span,
            };
            let sl = self.coerce_expr(sl, slice_ty);
            return TypedExpr {
                kind: TypedExprKind::BlockExpr {
                    stmts: alloc::vec![init_s],
                    value: Some(Box::new(sl)),
                },
                ty: slice_ty,
                span,
            };
        }
        self.coerce_expr(e, slice_ty)
    }

    fn build_indirect_call(&mut self, cexpr: TypedExpr, args: &[CallArg], span: Span) -> TypedExpr {
        self.build_indirect_call_named(cexpr, None, args, span)
    }

    fn build_indirect_call_named(
        &mut self,
        cexpr: TypedExpr,
        callee_name: Option<String>,
        args: &[CallArg],
        span: Span,
    ) -> TypedExpr {
        let base_ty = self.types.unwrap_distinct(cexpr.ty);
        if let TypeKind::FnPtr {
            ret,
            params,
            variadic,
        } = self.types.get(base_ty).kind.clone()
        {
            let call_meta: Option<crate::c3::sema::FnCallMeta> =
                if let TypedExprKind::FnRef(fid) = cexpr.kind {
                    let s = &self.fn_sigs[fid.0 as usize];
                    Some((
                        s.module.clone(),
                        s.params.iter().map(|p| p.name.clone()).collect(),
                        s.params.iter().map(|p| p.default.clone()).collect(),
                    ))
                } else if let Some(&fid) = self
                    .fn_type_origin
                    .get(&cexpr.ty)
                    .or_else(|| self.fn_type_origin.get(&base_ty))
                {
                    let s = &self.fn_sigs[fid.0 as usize];
                    Some((
                        s.module.clone(),
                        s.params.iter().map(|p| p.name.clone()).collect(),
                        s.params.iter().map(|p| p.default.clone()).collect(),
                    ))
                } else {
                    self.fn_type_call_meta
                        .get(&cexpr.ty)
                        .or_else(|| self.fn_type_call_meta.get(&base_ty))
                        .cloned()
                };
            let (mut chk_stmts, checked_callee) =
                self.wrap_fnptr_null_check(cexpr, callee_name, span);
            let mut slot_args: Vec<Option<TypedExpr>> = alloc::vec![None; params.len()];
            let mut extra_args: Vec<TypedExpr> = Vec::new();
            let mut pos_idx = 0usize;
            for a in args {
                if let Some(ref aname) = a.name
                    && let Some((_, ref pnames, _)) = call_meta
                    && let Some(pi) = pnames
                        .iter()
                        .position(|n| n.as_deref() == Some(aname.as_str()))
                {
                    let pt = params.get(pi).copied();
                    let ce = self.check_expr(&a.value, pt);
                    slot_args[pi] = Some(if let Some(p) = pt {
                        self.coerce_expr(ce, p)
                    } else {
                        ce
                    });
                    continue;
                }
                if a.is_splat
                    && a.name.is_none()
                    && let Some(elems) = self.try_expand_runtime_splat(a, &mut chk_stmts)
                {
                    for elem_e in elems {
                        while pos_idx < slot_args.len() && slot_args[pos_idx].is_some() {
                            pos_idx += 1;
                        }
                        if pos_idx < params.len() {
                            let pt = params[pos_idx];
                            slot_args[pos_idx] = Some(self.coerce_expr(elem_e, pt));
                            pos_idx += 1;
                        } else {
                            extra_args.push(elem_e);
                        }
                    }
                    continue;
                }
                while pos_idx < slot_args.len() && slot_args[pos_idx].is_some() {
                    pos_idx += 1;
                }
                let pt = params.get(pos_idx).copied();
                let ce = self.check_expr(&a.value, pt);
                if pos_idx < params.len() {
                    slot_args[pos_idx] = Some(if let Some(p) = pt {
                        self.coerce_expr(ce, p)
                    } else {
                        ce
                    });
                    pos_idx += 1;
                } else {
                    extra_args.push(ce);
                }
            }
            let mut targs = Vec::with_capacity(params.len() + extra_args.len());
            let mut missing_required = false;
            for (pi, slot) in slot_args.into_iter().enumerate() {
                if let Some(te) = slot {
                    targs.push(te);
                } else if let Some((ref dmod, _, ref pdefs)) = call_meta
                    && let Some(Some(def_e)) = pdefs.get(pi)
                {
                    let pt = params[pi];
                    let prev_m = core::mem::replace(&mut self.cur_mod, dmod.clone());
                    let de = self.check_expr(def_e, Some(pt));
                    self.cur_mod = prev_m;
                    targs.push(self.coerce_expr(de, pt));
                } else {
                    missing_required = true;
                }
            }
            targs.extend(extra_args);
            if !variadic && targs.len() > params.len() {
                self.err(
                    args.last().map_or(span, |a| a.span),
                    "This argument would exceed the number of parameters.",
                );
            } else if missing_required || targs.len() < params.len() {
                self.err(span, "Too few arguments in function pointer call.");
            }
            let call = TypedExpr {
                kind: TypedExprKind::Call {
                    callee: Callee::Indirect(Box::new(checked_callee)),
                    args: targs,
                },
                ty: ret,
                span,
            };
            return if chk_stmts.is_empty() {
                call
            } else {
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: chk_stmts,
                        value: Some(Box::new(call)),
                    },
                    ty: ret,
                    span,
                }
            };
        }
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: TypeId::INT,
            span,
        }
    }
}
