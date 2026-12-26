//! Macro arguments, caller bindings, and expansion of macro bodies.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c3::sema::MacroCtBindings;

use super::{
    Analyzer, CallArg, ConstVal, Expr, ExprKind, FnBody, IntSuffix, MacroDecl, MacroParamKind,
    Span, TypeId, TypeKind, TypedExpr, TypedExprKind, TypedStmt, TypedStmtKind,
    make_opt_fault_branch, untyped_list_items,
};

enum MacroArgStep {
    Stmt(TypedStmt),
    OptCheck {
        opt_lid: crate::c3::hir::LocalId,
        opt_ty: TypeId,
        init: TypedExpr,
        span: Span,
    },
}

impl Analyzer {
    fn save_macro_bindings(&self) -> MacroCtBindings {
        MacroCtBindings {
            vars: self.ct_var_env.clone(),
            var_types: self.ct_var_types.clone(),
            untyped_vars: self.ct_untyped_vars.clone(),
            types: self.ct_type_env.clone(),
            uninit_vars: self.ct_uninit_vars.clone(),
            uninit_types: self.ct_uninit_types.clone(),
        }
    }

    fn swap_macro_bindings(&mut self, other: &mut MacroCtBindings) {
        use core::mem::swap;
        swap(&mut self.ct_var_env, &mut other.vars);
        swap(&mut self.ct_var_types, &mut other.var_types);
        swap(&mut self.ct_untyped_vars, &mut other.untyped_vars);
        swap(&mut self.ct_type_env, &mut other.types);
        swap(&mut self.ct_uninit_vars, &mut other.uninit_vars);
        swap(&mut self.ct_uninit_types, &mut other.uninit_types);
    }

    /// The index is evaluated inside the macro, but the argument itself
    /// refers to the caller's locals, compile-time names and outer vaargs.
    pub(crate) fn with_vaarg<R>(
        &mut self,
        index: &Expr,
        span: Span,
        f: impl FnOnce(&mut Self, &Expr) -> R,
    ) -> Option<R> {
        let Some(len) = self.macro_va_frames.last().map(|frame| frame.args.len()) else {
            self.err(
                span,
                "'$vaarg' can only be used inside of a macro with untyped varargs.",
            );
            return None;
        };
        let Some(i) = self.eval_const_int(index) else {
            self.err(index.span, "$vaarg index must be a compile-time integer");
            return None;
        };
        if i < 0 {
            self.err(index.span, format!("$vaarg index `{i}` cannot be negative"));
            return None;
        }
        let Some(idx) = usize::try_from(i).ok().filter(|n| *n < len) else {
            self.err(index.span, format!("$vaarg[{i}] out of bounds (len {len})"));
            return None;
        };
        let mut frame = self.macro_va_frames.pop().expect("checked vaarg frame");
        let arg = &frame.args[idx];
        self.swap_macro_bindings(&mut frame.caller_ct);
        let value = self.with_caller_context(
            frame.caller_mod.clone(),
            frame.caller_scope_depth,
            frame.caller_ret_depth,
            frame.caller_owner_depth,
            |this| f(this, arg),
        );
        self.swap_macro_bindings(&mut frame.caller_ct);
        self.macro_va_frames.push(frame);
        Some(value)
    }

    pub(crate) fn with_caller_context<R>(
        &mut self,
        eval_mod: String,
        scope_depth: usize,
        ret_depth: usize,
        owner_depth: usize,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let top_expr = self.macro_expr_frames.pop();
        let saved_mod = core::mem::replace(&mut self.cur_mod, eval_mod);
        let popped_scopes = if self.scopes.len() > scope_depth {
            self.scopes.split_off(scope_depth)
        } else {
            Vec::new()
        };
        let popped_rets = if self.macro_ret_stack.len() > ret_depth {
            self.macro_ret_stack.split_off(ret_depth)
        } else {
            Vec::new()
        };
        let popped_owners = if self.macro_owner_stack.len() > owner_depth {
            self.macro_owner_stack.split_off(owner_depth)
        } else {
            Vec::new()
        };
        let popped_floors = if self.macro_scope_floors.len() > owner_depth {
            self.macro_scope_floors.split_off(owner_depth)
        } else {
            Vec::new()
        };
        let popped_bound = if self.macro_bound_frames.len() > owner_depth {
            self.macro_bound_frames.split_off(owner_depth)
        } else {
            Vec::new()
        };
        let restored_unbound = if owner_depth == 0 {
            alloc::collections::BTreeSet::new()
        } else {
            self.macro_unbound_frames
                .get(owner_depth - 1)
                .cloned()
                .unwrap_or_default()
        };
        let saved_unbound =
            core::mem::replace(&mut self.macro_unbound_ellipsis_params, restored_unbound);
        let res = f(self);
        self.macro_unbound_ellipsis_params = saved_unbound;
        self.macro_bound_frames.extend(popped_bound);
        self.macro_scope_floors.extend(popped_floors);
        self.macro_owner_stack.extend(popped_owners);
        self.macro_ret_stack.extend(popped_rets);
        self.scopes.extend(popped_scopes);
        self.cur_mod = saved_mod;
        if let Some(ef) = top_expr {
            self.macro_expr_frames.push(ef);
        }
        res
    }

    /// The source text of the argument bound to the `#` parameter `param`,
    /// through `#` parameters passed on to other macros.
    pub(crate) fn stringify_hash_param(&mut self, param: &Expr) -> Option<String> {
        let ExprKind::Ident(name) = &param.kind else {
            return None;
        };
        let Some(binding) = (self.macro_expr_frames.iter().rev())
            .find_map(|f| f.get(name))
            .and_then(|o| o.as_ref())
            .cloned()
        else {
            self.err(
                param.span,
                format!("'{name}' could not be found, did you spell it right?"),
            );
            return None;
        };
        if matches!(&binding.expr.kind, ExprKind::Ident(n) if n.starts_with('#')) {
            return self.with_macro_binding_context(&binding, |this| {
                this.stringify_hash_param(&binding.expr)
            });
        }
        if binding.text.is_empty() {
            self.err(
                param.span,
                format!("'{name}' is bound to an expression without source text."),
            );
            return None;
        }
        Some(binding.text)
    }

    pub(crate) fn with_macro_binding_context<R>(
        &mut self,
        binding: &crate::c3::sema::MacroExprBinding,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        if let Some(ref snap) = binding.snapshot {
            let saved_mod = core::mem::replace(&mut self.cur_mod, binding.eval_mod.clone());
            let saved_scopes = core::mem::replace(&mut self.scopes, snap.scopes.clone());
            let saved_floors =
                core::mem::replace(&mut self.macro_scope_floors, snap.scope_floors.clone());
            let saved_expr_frames =
                core::mem::replace(&mut self.macro_expr_frames, snap.expr_frames.clone());
            let saved_rets = core::mem::replace(&mut self.macro_ret_stack, snap.ret_stack.clone());
            let od = snap.owner_stack.len();
            let restored_unbound = if od == 0 {
                alloc::collections::BTreeSet::new()
            } else {
                self.macro_unbound_frames
                    .get(od - 1)
                    .cloned()
                    .unwrap_or_default()
            };
            let saved_unbound =
                core::mem::replace(&mut self.macro_unbound_ellipsis_params, restored_unbound);
            let popped_bound = if self.macro_bound_frames.len() > od {
                self.macro_bound_frames.split_off(od)
            } else {
                Vec::new()
            };
            let saved_owners =
                core::mem::replace(&mut self.macro_owner_stack, snap.owner_stack.clone());
            let res = f(self);
            self.macro_owner_stack = saved_owners;
            self.macro_bound_frames.extend(popped_bound);
            self.macro_unbound_ellipsis_params = saved_unbound;
            self.macro_ret_stack = saved_rets;
            self.macro_expr_frames = saved_expr_frames;
            self.macro_scope_floors = saved_floors;
            self.scopes = saved_scopes;
            self.cur_mod = saved_mod;
            return res;
        }
        self.with_caller_context(
            binding.eval_mod.clone(),
            binding.caller_scope_depth,
            binding.caller_ret_depth,
            binding.caller_owner_depth,
            f,
        )
    }

    /// The caller's argument a `$vaarg[i]` names in the innermost variadic macro.
    pub(crate) fn vaarg_source(&mut self, expr: &Expr) -> Option<Expr> {
        let ExprKind::CtVaarg(idx_e) = &expr.kind else {
            return None;
        };
        let err_mark = self.errors.len();
        let idx = self.eval_const_int(idx_e);
        self.errors.truncate(err_mark);
        let idx = usize::try_from(idx?).ok()?;
        self.macro_va_frames.last()?.args.get(idx).cloned()
    }

    pub(crate) fn resolve_macro_expr_kind<'a>(&'a self, mut expr: &'a Expr) -> &'a Expr {
        let mut frame_idx = self.macro_expr_frames.len();
        while frame_idx > 0 {
            let ExprKind::Ident(name) = &expr.kind else {
                break;
            };
            if let Some(Some(binding)) = self.macro_expr_frames[frame_idx - 1].get(name.as_str()) {
                expr = &binding.expr;
                frame_idx -= 1;
            } else {
                break;
            }
        }
        expr
    }

    pub(super) fn expand_macro_body_call(&mut self, args: &[CallArg], span: Span) -> TypedExpr {
        let Some(frame) = self.macro_body_frames.pop() else {
            self.err(span, "`@body` used outside a trailing-body macro");
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: TypeId::VOID,
                span,
            };
        };
        // Evaluate or bind arguments passed to `@body(...)` in the macro's scope first.
        let macro_mod = self.cur_mod.clone();
        let macro_scope_depth = self.scopes.len();
        let macro_ret_depth = self.macro_ret_stack.len();
        let macro_owner_depth = self.macro_owner_stack.len();
        let mut body_expr_frame: BTreeMap<String, Option<crate::c3::sema::MacroExprBinding>> =
            BTreeMap::new();
        let mut body_ct_vars: Vec<(String, Option<TypeId>, ConstVal)> = Vec::new();
        let mut body_ct_types: Vec<(String, TypeId)> = Vec::new();
        for a in args {
            if a.name.is_some() {
                self.err(
                    a.span,
                    "Named arguments are not supported for body parameters.",
                );
            }
        }
        let mut arg_vals: Vec<Option<TypedExpr>> = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            let bname = frame.params.get(i).map(String::as_str).unwrap_or("");
            if bname.starts_with('#') {
                body_expr_frame.insert(
                    String::from(bname),
                    Some(crate::c3::sema::MacroExprBinding {
                        expr: a.value.clone(),
                        text: a.text.clone(),
                        caller_scope_depth: macro_scope_depth,
                        caller_ret_depth: macro_ret_depth,
                        caller_owner_depth: macro_owner_depth,
                        eval_mod: macro_mod.clone(),
                        snapshot: Some(crate::c3::sema::MacroContextSnapshot {
                            scopes: self.scopes.clone(),
                            scope_floors: self.macro_scope_floors.clone(),
                            expr_frames: self.macro_expr_frames.clone(),
                            ret_stack: self.macro_ret_stack.clone(),
                            owner_stack: self.macro_owner_stack.clone(),
                        }),
                    }),
                );
                arg_vals.push(None);
                continue;
            }
            if let Some(stripped) = bname.strip_prefix('$') {
                if stripped
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase())
                {
                    let tid = self.resolve_type_or_expr_type(&a.value);
                    body_ct_types.push((String::from(bname), tid));
                } else {
                    let exp = frame.param_types.get(i).copied().flatten();
                    let mark = self.errors.len();
                    if let Some((ty, cv)) = self.macro_const_arg(&a.value, exp) {
                        body_ct_vars.push((
                            String::from(bname),
                            (ty != TypeId::VOID).then_some(ty),
                            cv,
                        ));
                    } else if self.errors.len() == mark {
                        self.err(
                            a.span,
                            "A compile-time parameter requires a value known at compile time.",
                        );
                    }
                }
                arg_vals.push(None);
                continue;
            }
            let exp = frame.param_types.get(i).copied().flatten();
            let v = self.check_expr(&a.value, exp);
            let v = if let Some(et) = exp {
                self.coerce_expr(v, et)
            } else {
                v
            };
            arg_vals.push(Some(v));
        }

        // Switch to caller's lexical scope, macro-return depth, module, and visibility owner stack
        // so body statements see caller locals, imports, `@private`/`@local` symbols, and `return`.
        let saved_ct_vars = self.ct_var_env.clone();
        let saved_ct_var_tys = self.ct_var_types.clone();
        let saved_ct_types = self.ct_type_env.clone();
        for (k, t, v) in body_ct_vars {
            self.ct_var_env.insert(k.clone(), v);
            if let Some(ty) = t {
                self.ct_var_types.insert(k, ty);
            } else {
                self.ct_var_types.remove(&k);
            }
        }
        for (k, t) in body_ct_types {
            self.ct_type_env.insert(k, t);
        }
        let out_stmts = self.with_caller_context(
            frame.caller_mod.clone(),
            frame.caller_depth,
            frame.caller_ret_depth,
            frame.caller_owner_depth,
            |this| {
                let pushed_expr_frame = !body_expr_frame.is_empty();
                if pushed_expr_frame {
                    this.macro_expr_frames.push(body_expr_frame);
                }
                this.scopes.push(BTreeMap::new());
                let mut out_stmts = Vec::new();
                for (i, bname) in frame.params.iter().enumerate() {
                    if bname.is_empty() || bname.starts_with('#') || bname.starts_with('$') {
                        continue;
                    }
                    let aval = arg_vals
                        .get(i)
                        .and_then(|o| o.clone())
                        .unwrap_or(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::INT,
                            span,
                        });
                    let lid = this.alloc_local(bname.clone(), aval.ty, false);
                    this.bind_local(bname.clone(), lid);
                    out_stmts.push(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: lid,
                            init: Some(aval),
                            zero_init: false,
                        },
                        span,
                    });
                }
                for s in &frame.stmts {
                    out_stmts.push(this.check_stmt(s));
                }
                this.scopes.pop();
                if pushed_expr_frame {
                    this.macro_expr_frames.pop();
                }
                out_stmts
            },
        );
        self.ct_var_env = saved_ct_vars;
        self.ct_var_types = saved_ct_var_tys;
        self.ct_type_env = saved_ct_types;
        self.macro_body_frames.push(frame);

        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: out_stmts,
                value: None,
            },
            ty: TypeId::VOID,
            span,
        }
    }

    fn expand_macro_splat_arg(
        &mut self,
        arg: &CallArg,
        arg_steps: &mut Vec<MacroArgStep>,
    ) -> Vec<CallArg> {
        if let ExprKind::Ident(ref name) = arg.value.kind {
            if self.macro_unbound_ellipsis_params.contains(name) {
                return Vec::new();
            }
            if name.starts_with('$')
                && let Some(cv) = self.ct_var_env.get(name).cloned()
            {
                if let ConstVal::List(items) = cv {
                    return items
                        .iter()
                        .filter_map(|it| {
                            crate::c3::sema::eval::const_val_to_ast_expr(it, arg.span).map(|e| {
                                CallArg {
                                    name: None,
                                    name_expr: None,
                                    value: e,
                                    is_splat: false,
                                    span: arg.span,
                                    text: String::new(),
                                }
                            })
                        })
                        .collect();
                }
                if let Some(e) = crate::c3::sema::eval::const_val_to_ast_expr(&cv, arg.span) {
                    return alloc::vec![CallArg {
                        name: arg.name.clone(),
                        name_expr: arg.name_expr.clone(),
                        value: e,
                        is_splat: false,
                        span: arg.span,
                        text: String::new(),
                    }];
                }
            }
            let defined = self.lookup_scope(name).is_some()
                || self.lookup_global_in_scope(name).is_some()
                || self.find_const_in_scope(name).is_some()
                || self.ct_var_env.contains_key(name)
                || self
                    .macro_expr_frames
                    .iter()
                    .rev()
                    .find_map(|f| f.get(name))
                    .is_some_and(|o| o.is_some())
                || self.lookup_fn_in_scope(name).is_some();
            if !defined {
                self.err(arg.value.span, format!("'{name}' could not be found."));
                return Vec::new();
            }
            if self
                .macro_bound_frames
                .last()
                .is_some_and(|s| s.contains(name))
            {
                return alloc::vec![CallArg {
                    name: arg.name.clone(),
                    name_expr: arg.name_expr.clone(),
                    value: arg.value.clone(),
                    is_splat: false,
                    span: arg.span,
                    text: arg.text.clone(),
                }];
            }
        }
        if arg.name.is_some() || arg.name_expr.is_some() {
            return alloc::vec![CallArg {
                name: arg.name.clone(),
                name_expr: arg.name_expr.clone(),
                value: arg.value.clone(),
                is_splat: false,
                span: arg.span,
                text: arg.text.clone(),
            }];
        }
        if let ExprKind::InitList(ref elems) = arg.value.kind {
            return elems
                .iter()
                .map(|el| CallArg {
                    name: None,
                    name_expr: None,
                    value: el.value.clone(),
                    is_splat: false,
                    span: el.span,
                    text: String::new(),
                })
                .collect();
        }
        let mut sv = self.check_expr(&arg.value, None);
        if self.types.is_optional(sv.ty) {
            let opt_ty = sv.ty;
            let inner_ty = self.types.unwrap_optional(opt_ty);
            let opt_lid = self.alloc_local(String::from("__mac_splat_opt"), opt_ty, false);
            arg_steps.push(MacroArgStep::OptCheck {
                opt_lid,
                opt_ty,
                init: sv,
                span: arg.span,
            });
            sv = TypedExpr {
                kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                    kind: TypedExprKind::Local(opt_lid),
                    ty: opt_ty,
                    span: arg.span,
                })),
                ty: inner_ty,
                span: arg.span,
            };
        }
        // A constant slice needs no run-time temporary. Index its binding
        // so the macro sees both the value and the declared element type.
        if self.types.is_slice(sv.ty)
            && matches!(arg.value.kind, ExprKind::Ident(_) | ExprKind::Path { .. })
            && let Some(n) = self.const_slice_len(&sv)
        {
            return Self::macro_splat_indices(&arg.value, n, arg.span);
        }
        let sv_ty = sv.ty;
        let tmp_lid = self.alloc_local(String::from("__c3_splat"), sv_ty, false);
        let sname = format!("__c3_splat_{}", tmp_lid.0);
        self.bind_local(sname.clone(), tmp_lid);
        arg_steps.push(MacroArgStep::Stmt(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: tmp_lid,
                init: Some(sv),
                zero_init: false,
            },
            span: arg.span,
        }));
        let base_expr = Expr {
            kind: ExprKind::Ident(sname),
            span: arg.span,
        };
        let ut = self.types.unwrap_distinct(sv_ty);
        if let TypeKind::Struct(sl) = self.types.get(ut).kind.clone() {
            let mut out = Vec::with_capacity(sl.fields.len());
            for f in &sl.fields {
                out.push(CallArg {
                    name: None,
                    name_expr: None,
                    value: Expr {
                        kind: ExprKind::Field {
                            base: Box::new(base_expr.clone()),
                            name: f.name.clone(),
                        },
                        span: arg.span,
                    },
                    is_splat: false,
                    span: arg.span,
                    text: String::new(),
                });
            }
            return out;
        }
        let count_opt = self
            .types
            .array_info(ut)
            .or_else(|| self.types.vector_info(ut))
            .map(|(_, n)| n)
            .or_else(|| {
                if self.types.is_slice(ut)
                    && let ExprKind::Slice {
                        start,
                        end,
                        is_len,
                        start_from_end,
                        end_from_end,
                        ..
                    } = &arg.value.kind
                {
                    if *is_len
                        && let Some(ee) = end.as_deref()
                        && let Some(n) = self.eval_const_int(ee)
                        && n >= 0
                    {
                        return Some(n as u64);
                    }
                    if !*start_from_end
                        && !*end_from_end
                        && let Some(ee) = end.as_deref()
                        && let Some(hi) = self.eval_const_int(ee)
                    {
                        let lo = start
                            .as_deref()
                            .and_then(|s| self.eval_const_int(s))
                            .unwrap_or(0);
                        if hi >= lo {
                            return Some((hi - lo + 1) as u64);
                        }
                    }
                }
                None
            });
        if let Some(n) = count_opt {
            return Self::macro_splat_indices(&base_expr, n, arg.span);
        }
        alloc::vec![CallArg {
            name: None,
            name_expr: None,
            value: base_expr,
            is_splat: false,
            span: arg.span,
            text: String::new(),
        }]
    }

    fn macro_splat_indices(base_expr: &Expr, n: u64, span: Span) -> Vec<CallArg> {
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            out.push(CallArg {
                name: None,
                name_expr: None,
                value: Expr {
                    kind: ExprKind::Index {
                        base: Box::new(base_expr.clone()),
                        index: Box::new(Expr {
                            kind: ExprKind::IntLit(u128::from(i), IntSuffix::None),
                            span,
                        }),
                        from_end: false,
                    },
                    span,
                },
                is_splat: false,
                span,
                text: String::new(),
            });
        }
        out
    }

    fn macro_const_arg(
        &mut self,
        expr: &Expr,
        param: Option<TypeId>,
    ) -> Option<(TypeId, ConstVal)> {
        if let Some(ty) = param {
            let value = self.checked_ct_initializer(expr, ty)?;
            return Some((ty, value));
        }
        let mark = self.errors.len();
        let Some((actual, value)) = self.eval_const_typed(expr) else {
            // A non-foldable builtin may leave its operands unchecked. Report
            // invalid arguments before falling back to "not a constant".
            if self.errors.len() == mark {
                self.check_expr(expr, None);
            }
            return None;
        };
        // A list representing a typed sequence retains its element type.
        if matches!(value, ConstVal::List(_))
            && !matches!(
                self.types.get(self.types.unwrap_distinct(actual)).kind,
                TypeKind::Array { .. } | TypeKind::Vector { .. } | TypeKind::Slice(_)
            )
        {
            return Some((TypeId::VOID, value));
        }
        Some((actual, value))
    }

    pub(super) fn resolve_macro_param_ty(
        &mut self,
        owner_mod: &str,
        mp: &crate::c3::ast::MacroParam,
    ) -> Option<TypeId> {
        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
        let pty = mp.ty.as_ref().map(|t| self.resolve_type(t)).filter(|&t| {
            !matches!(
                self.types.get(t).kind,
                TypeKind::Vector { len: 0, .. } | TypeKind::Array { len: 0, .. }
            )
        });
        self.cur_mod = prev;
        pty
    }

    fn resolve_macro_param_ty_for_arg(
        &mut self,
        owner_mod: &str,
        mp: &crate::c3::ast::MacroParam,
        arg: &Expr,
    ) -> Option<TypeId> {
        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
        let raw = mp.ty.as_ref().map(|t| self.resolve_type(t));
        self.cur_mod = prev;
        let tid = raw?;
        match self.types.get(tid).kind {
            TypeKind::Vector { len: 0, .. } => {
                matches!(arg.kind, ExprKind::InitList(_) | ExprKind::VectorLit(_)).then_some(tid)
            }
            TypeKind::Array { len: 0, .. } => matches!(
                arg.kind,
                ExprKind::InitList(_) | ExprKind::StringLit(_) | ExprKind::BytesLit(_)
            )
            .then_some(tid),
            _ => Some(tid),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bind_macro_single_arg(
        &mut self,
        owner_mod: &str,
        mp: &crate::c3::ast::MacroParam,
        arg: &CallArg,
        caller_mod: &str,
        caller_scope_depth: usize,
        caller_macro_ret_depth: usize,
        caller_owner_depth: usize,
        expr_frame: &mut BTreeMap<String, Option<crate::c3::sema::MacroExprBinding>>,
        new_ct_types: &mut Vec<(String, TypeId)>,
        new_ct_vars: &mut Vec<(String, TypeId, ConstVal)>,
        pending_locals: &mut Vec<(String, crate::c3::hir::LocalId)>,
        arg_steps: &mut Vec<MacroArgStep>,
        span: Span,
    ) {
        match mp.kind {
            MacroParamKind::Expr => {
                if mp.ty.is_some() {
                    let pty = self.resolve_macro_param_ty_for_arg(owner_mod, mp, &arg.value);
                    let saved_ct = self.ct_var_env.clone();
                    let ce = self.check_expr(&arg.value, pty);
                    if let Some(pt) = pty {
                        let pt = self.inferred_len_type(pt, &ce, arg.span);
                        let _ = self.coerce_expr(ce, pt);
                    }
                    self.ct_var_env = saved_ct;
                }
                expr_frame.insert(
                    mp.name.clone(),
                    Some(crate::c3::sema::MacroExprBinding {
                        expr: arg.value.clone(),
                        text: arg.text.clone(),
                        caller_scope_depth,
                        caller_ret_depth: caller_macro_ret_depth,
                        caller_owner_depth,
                        eval_mod: String::from(caller_mod),
                        snapshot: None,
                    }),
                );
            }
            MacroParamKind::CtType => {
                if let ExprKind::Ident(ref n) = arg.value.kind
                    && !self.in_defined_probe
                    && self.ct_uninit_types.contains(n)
                {
                    self.err(arg.span, format!("You need to assign a type to '{n}'."));
                }
                let tid = self.resolve_type_or_expr_type(&arg.value);
                new_ct_types.push((mp.name.clone(), tid));
            }
            MacroParamKind::CtValue => {
                if self.is_extern_const_expr(&arg.value) {
                    self.err(
                        arg.span,
                        "A compile-time parameter requires a value known at compile time. Did you mistakenly pass a runtime variable?",
                    );
                    return;
                }
                let param_ty = self.resolve_macro_param_ty(owner_mod, mp);
                if let (Some(pt), ExprKind::Ident(vn)) = (param_ty, &arg.value.kind)
                    && let Some(ev) = self.lookup_enum_variant_const(pt, vn)
                {
                    new_ct_vars.push((mp.name.clone(), pt, ev));
                } else {
                    let err_before = self.errors.len();
                    if let Some((stored_ty, cv)) = self.macro_const_arg(&arg.value, param_ty) {
                        new_ct_vars.push((mp.name.clone(), stored_ty, cv));
                    } else if self.errors.len() == err_before {
                        self.err(
                            arg.span,
                            "A compile-time parameter requires a value known at compile time.",
                        );
                    }
                }
            }
            MacroParamKind::Normal | MacroParamKind::Ref => {
                let pty = self.resolve_macro_param_ty_for_arg(owner_mod, mp, &arg.value);
                if pty.is_none() && matches!(arg.value.kind, ExprKind::InitList(_)) {
                    self.err(
                        arg.span,
                        "Untyped initializer lists cannot be passed to untyped macro parameters without an explicit type.",
                    );
                }
                let ce = self.check_expr(&arg.value, pty);
                let pty = if pty.is_none() && ce.ty == TypeId::CT_UNTYPED_LIST {
                    let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                    let raw = mp.ty.as_ref().map(|t| self.resolve_type(t));
                    self.cur_mod = prev;
                    raw
                } else {
                    pty
                };
                let pty = pty.map(|t| self.inferred_len_type(t, &ce, arg.span));
                let val_expr = if let Some(pt) = pty {
                    if self.types.is_optional(ce.ty) && !self.types.is_optional(pt) {
                        let opt_ty = ce.ty;
                        let inner_ty = self.types.unwrap_optional(opt_ty);
                        let opt_lid = self.alloc_local(String::from("__mac_opt"), opt_ty, false);
                        arg_steps.push(MacroArgStep::OptCheck {
                            opt_lid,
                            opt_ty,
                            init: ce,
                            span,
                        });
                        let unwrapped = TypedExpr {
                            kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                                kind: TypedExprKind::Local(opt_lid),
                                ty: opt_ty,
                                span,
                            })),
                            ty: inner_ty,
                            span,
                        };
                        self.coerce_expr(unwrapped, pt)
                    } else {
                        self.coerce_expr(ce, pt)
                    }
                } else if mp.kind == MacroParamKind::Normal && self.types.is_optional(ce.ty) {
                    let opt_ty = ce.ty;
                    let inner_ty = self.types.unwrap_optional(opt_ty);
                    let opt_lid = self.alloc_local(String::from("__mac_opt"), opt_ty, false);
                    arg_steps.push(MacroArgStep::OptCheck {
                        opt_lid,
                        opt_ty,
                        init: ce,
                        span,
                    });
                    TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(opt_lid),
                            ty: opt_ty,
                            span,
                        })),
                        ty: inner_ty,
                        span,
                    }
                } else {
                    ce
                };
                let is_raw_ptr = matches!(self.types.get(val_expr.ty).kind, TypeKind::Ptr(_));
                let vty = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                    self.types.make_ptr(val_expr.ty)
                } else {
                    val_expr.ty
                };
                let bind_val = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                    TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(val_expr)),
                        ty: vty,
                        span,
                    }
                } else {
                    val_expr
                };
                let lid = self.alloc_local(mp.name.clone(), vty, false);
                arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(bind_val),
                        zero_init: false,
                    },
                    span,
                }));
                pending_locals.push((mp.name.clone(), lid));
            }
        }
    }

    fn wrap_macro_arg_steps(
        &mut self,
        arg_steps: Vec<MacroArgStep>,
        result: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        let has_opt = arg_steps
            .iter()
            .any(|s| matches!(s, MacroArgStep::OptCheck { .. }));
        if !has_opt {
            // An expression macro may forward a lifted call directly. Its
            // own result is then governed by the macro's discard contract.
            if let Some(id) = self.lifted_call_result(&result) {
                self.cur_locals[id.0 as usize].is_lifted_call_result = false;
            }
            if arg_steps.is_empty() {
                return result;
            }
            let mut stmts: Vec<TypedStmt> = arg_steps
                .into_iter()
                .map(|s| match s {
                    MacroArgStep::Stmt(st) => st,
                    MacroArgStep::OptCheck { .. } => unreachable!(),
                })
                .collect();
            let rty = result.ty;
            match result.kind {
                TypedExprKind::BlockExpr {
                    stmts: inner,
                    value,
                } => {
                    stmts.extend(inner);
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr { stmts, value },
                        ty: rty,
                        span,
                    };
                }
                _ => {
                    return TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts,
                            value: Some(Box::new(result)),
                        },
                        ty: rty,
                        span,
                    };
                }
            }
        }
        let res_opt_ty = self.types.make_optional(result.ty);
        let out_lid = self.alloc_local(String::from("__mac_opt_res"), res_opt_ty, false);
        self.cur_locals[out_lid.0 as usize].is_lifted_call_result = true;
        let out_ref = TypedExpr {
            kind: TypedExprKind::Local(out_lid),
            ty: res_opt_ty,
            span,
        };
        let mut body_stmt = if result.ty == TypeId::VOID {
            TypedStmt {
                kind: TypedStmtKind::Expr(result),
                span,
            }
        } else {
            let ok_rhs = if self.types.is_optional(result.ty) {
                result
            } else {
                TypedExpr {
                    kind: TypedExprKind::OptionalOk(Box::new(result)),
                    ty: res_opt_ty,
                    span,
                }
            };
            TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(out_ref.clone()),
                        rhs: Box::new(ok_rhs),
                    },
                    ty: res_opt_ty,
                    span,
                }),
                span,
            }
        };
        for step in arg_steps.into_iter().rev() {
            body_stmt = match step {
                MacroArgStep::Stmt(st) => TypedStmt {
                    kind: TypedStmtKind::Block(alloc::vec![st, body_stmt]),
                    span,
                },
                MacroArgStep::OptCheck {
                    opt_lid,
                    opt_ty,
                    init,
                    span: sp,
                } => {
                    let br =
                        make_opt_fault_branch(opt_lid, opt_ty, &out_ref, res_opt_ty, body_stmt, sp);
                    TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![
                            TypedStmt {
                                kind: TypedStmtKind::VarInit {
                                    local: opt_lid,
                                    init: Some(init),
                                    zero_init: false,
                                },
                                span: sp,
                            },
                            br,
                        ]),
                        span: sp,
                    }
                }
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

    #[allow(clippy::too_many_arguments)]
    fn bind_macro_receiver(
        &mut self,
        owner_mod: &str,
        mp0: &crate::c3::ast::MacroParam,
        mut recv: TypedExpr,
        new_ct_vars: &mut Vec<(String, TypeId, ConstVal)>,
        arg_steps: &mut Vec<MacroArgStep>,
        pending_locals: &mut Vec<(String, crate::c3::hir::LocalId)>,
        span: Span,
    ) {
        if mp0.kind == MacroParamKind::CtValue {
            let cv = match &recv.kind {
                TypedExprKind::Const(c) => Some(c.clone()),
                TypedExprKind::StringLit(b) => Some(ConstVal::String(b.clone())),
                TypedExprKind::BytesLit(b) => Some(ConstVal::Bytes(b.clone())),
                _ => None,
            };
            if let Some(c) = cv {
                let pt = self
                    .resolve_macro_param_ty(owner_mod, mp0)
                    .unwrap_or(recv.ty);
                new_ct_vars.push((mp0.name.clone(), pt, c));
                return;
            }
        }
        let mp0_ty = if mp0.kind == MacroParamKind::Normal {
            self.resolve_macro_param_ty(owner_mod, mp0)
        } else {
            None
        };
        let mp0_wants_ptr = mp0.kind == MacroParamKind::Ref
            || mp0_ty.is_some_and(|t| matches!(self.types.get(t).kind, TypeKind::Ptr(_)));
        if let Some(pt) = mp0_ty
            && !mp0_wants_ptr
            && pt != recv.ty
            && self.can_implicitly_convert(recv.ty, pt)
        {
            recv = self.coerce_expr(recv, pt);
        }
        let recv_was_ptr = matches!(self.types.get(recv.ty).kind, TypeKind::Ptr(_));
        let vty = if mp0_wants_ptr && !recv_was_ptr {
            self.types.make_ptr(recv.ty)
        } else {
            recv.ty
        };
        let bind_val = if mp0_wants_ptr && !recv_was_ptr {
            TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(recv)),
                ty: vty,
                span,
            }
        } else {
            recv
        };
        let (vty, bind_val) = if let Some(pt) = mp0_ty
            && mp0_wants_ptr
            && pt != vty
            && self.can_implicitly_convert(vty, pt)
        {
            (pt, self.coerce_expr(bind_val, pt))
        } else {
            (vty, bind_val)
        };
        let lid = self.alloc_local(mp0.name.clone(), vty, false);
        arg_steps.push(MacroArgStep::Stmt(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lid,
                init: Some(bind_val),
                zero_init: false,
            },
            span,
        }));
        if mp0.kind == MacroParamKind::Ref && recv_was_ptr && self.safe_mode_panic_enabled() {
            arg_steps.push(MacroArgStep::Stmt(
                self.build_ref_param_null_check(lid, vty, &mp0.name, true, true, span),
            ));
        }
        pending_locals.push((mp0.name.clone(), lid));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn expand_macro_call(
        &mut self,
        owner: (&str, usize),
        mdecl: &MacroDecl,
        receiver: Option<TypedExpr>,
        args: &[CallArg],
        trailing: Option<&crate::c3::ast::TrailingBody>,
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        if self.macro_limit_exceeded || self.macro_depth >= 64 {
            if !self.macro_limit_exceeded {
                self.macro_limit_exceeded = true;
                self.err(span, "Failure evaluating macro, max call depth reached.");
            }
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            };
        }
        let mark = self.errors.len();
        let caller_unit = self.diagnostic_unit();
        let exp_m_attrs = self.expand_attrs(&mdecl.attrs);
        let param_off = usize::from(receiver.is_some() && !mdecl.params.is_empty());
        let macro_va_start = mdecl
            .params
            .iter()
            .position(|p| p.is_vararg_typed)
            .or_else(|| {
                mdecl.is_variadic.then(|| {
                    mdecl
                        .params
                        .iter()
                        .position(|p| p.is_kw_only)
                        .unwrap_or(mdecl.params.len())
                })
            });
        if let Some(fmt_idx) = self.format_index(&exp_m_attrs) {
            self.check_format_attr_call(fmt_idx, args, param_off, macro_va_start);
        }
        self.check_named_args_in_order(args, |aname| {
            mdecl
                .params
                .iter()
                .position(|p| {
                    p.name == aname || p.name.strip_prefix(['#', '$', '&']) == Some(aname)
                })
                .map(|i| i.saturating_sub(param_off))
        });
        self.macro_depth += 1;
        // Temp scope for synthetic splat locals visible to caller-context `#expr` and `$vaarg`.
        self.scopes.push(BTreeMap::new());
        let caller_scope_depth = self.scopes.len();
        let caller_macro_ret_depth = self.macro_ret_stack.len();
        let caller_owner_depth = self.macro_owner_stack.len();
        let caller_mod = self.cur_mod.clone();
        let mut caller_ct = self.save_macro_bindings();
        let mut expr_frame: BTreeMap<String, Option<crate::c3::sema::MacroExprBinding>> =
            BTreeMap::new();
        let mut pending_locals: Vec<(String, crate::c3::hir::LocalId)> = Vec::new();
        let mut arg_steps: Vec<MacroArgStep> = Vec::new();
        let mut new_ct_types: Vec<(String, TypeId)> = Vec::new();
        let mut new_ct_vars: Vec<(String, TypeId, ConstVal)> = Vec::new();
        let mut unset_ct_vars: Vec<String> = Vec::new();
        let mut va_exprs: Vec<Expr> = Vec::new();
        let mut bound = alloc::vec![false; mdecl.params.len()];
        let mut pos_pi = 0usize;

        let param_inout_mode = |mp_name: &str| -> crate::c3::ast::ParamInOutMode {
            let clean = mp_name.strip_prefix(['#', '$', '&']).unwrap_or(mp_name);
            mdecl
                .doc_contracts
                .as_ref()
                .and_then(|dc| {
                    dc.params
                        .iter()
                        .find(|p| p.name == mp_name || p.name == clean)
                })
                .map_or(crate::c3::ast::ParamInOutMode::Any, |p| p.mode)
        };

        if let Some(recv) = receiver
            && let Some(mp0) = mdecl.params.first()
        {
            let mode0 = param_inout_mode(&mp0.name);
            if mode0 != crate::c3::ast::ParamInOutMode::Any {
                let recv_chk = if self.types.is_ptr(recv.ty) {
                    recv.clone()
                } else {
                    let pty = self.types.make_ptr(recv.ty);
                    TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(recv.clone())),
                        ty: pty,
                        span,
                    }
                };
                self.check_call_arg_inout_and_const(mode0, &recv_chk, span);
            }
            self.bind_macro_receiver(
                owner.0,
                mp0,
                recv,
                &mut new_ct_vars,
                &mut arg_steps,
                &mut pending_locals,
                span,
            );
            bound[0] = true;
            pos_pi = 1;
        }

        // Evaluate arguments strictly left-to-right in caller scope before introducing macro
        // bindings, expanding `...splat` arguments in place and honoring named/typed-vararg params.
        let mut arg_i = 0usize;
        while arg_i < args.len() {
            while pos_pi < mdecl.params.len() && bound[pos_pi] {
                pos_pi += 1;
            }
            let a = &args[arg_i];
            // Typed vararg macro parameter: `int... values` or `args...`
            if a.name.is_none()
                && pos_pi < mdecl.params.len()
                && mdecl.params[pos_pi].is_vararg_typed
            {
                let mp = &mdecl.params[pos_pi];
                let elem_ty = self
                    .resolve_macro_param_ty(owner.0, mp)
                    .unwrap_or(TypeId::ANY);
                if mp.kind == MacroParamKind::CtValue {
                    let mut items = Vec::new();
                    while arg_i < args.len() && args[arg_i].name.is_none() {
                        let cur_a = &args[arg_i];
                        if cur_a.is_splat {
                            if let Some(ConstVal::List(sub)) = self.eval_const_expr(&cur_a.value) {
                                items.extend(sub);
                            } else {
                                self.err(cur_a.span, "The splat must be a compile time value.");
                            }
                        } else if let Some(cv) = self.eval_const_expr(&cur_a.value) {
                            items.push(cv);
                        } else {
                            self.err(cur_a.span, "All vaargs must be constant values.");
                        }
                        arg_i += 1;
                    }
                    let slice_ty = self.types.make_slice(elem_ty);
                    new_ct_vars.push((mp.name.clone(), slice_ty, ConstVal::List(items)));
                    bound[pos_pi] = true;
                    pos_pi += 1;
                    continue;
                }
                let slice_ty = self.types.make_slice(elem_ty);
                let mut va_slice = Vec::new();
                while arg_i < args.len() && args[arg_i].name.is_none() {
                    va_slice.push(&args[arg_i]);
                    arg_i += 1;
                }
                let mut packed = self.pack_typed_varargs(elem_ty, slice_ty, &va_slice, false, span);
                if self.types.is_optional(packed.ty) {
                    let opt_ty = packed.ty;
                    let inner_ty = self.types.unwrap_optional(opt_ty);
                    let opt_lid = self.alloc_local(String::from("__mac_va_opt"), opt_ty, false);
                    arg_steps.push(MacroArgStep::OptCheck {
                        opt_lid,
                        opt_ty,
                        init: packed,
                        span,
                    });
                    packed = TypedExpr {
                        kind: TypedExprKind::OptionalVal(Box::new(TypedExpr {
                            kind: TypedExprKind::Local(opt_lid),
                            ty: opt_ty,
                            span,
                        })),
                        ty: inner_ty,
                        span,
                    };
                }
                let lid = self.alloc_local(mp.name.clone(), packed.ty, false);
                arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(packed),
                        zero_init: false,
                    },
                    span,
                }));
                pending_locals.push((mp.name.clone(), lid));
                bound[pos_pi] = true;
                pos_pi += 1;
                continue;
            }
            if let Some(ref aname) = a.name {
                if let Some((pi, mp)) = mdecl.params.iter().enumerate().find(|(_, p)| {
                    p.name == *aname || p.name.strip_prefix(['#', '$', '&']) == Some(aname.as_str())
                }) {
                    if a.is_splat {
                        // Named splat forwarding (`fill_with: ...fill_with`, `#init: ...#init`):
                        // forward the value as-is when defined, or leave unbound when omitted.
                        let is_defined = if let ExprKind::Ident(ref name) = a.value.kind {
                            !self.macro_unbound_ellipsis_params.contains(name)
                                && (self.lookup_scope(name).is_some()
                                    || self.lookup_global_in_scope(name).is_some()
                                    || self.find_const_in_scope(name).is_some()
                                    || self.ct_var_env.contains_key(name)
                                    || self
                                        .macro_expr_frames
                                        .iter()
                                        .rev()
                                        .find_map(|f| f.get(name))
                                        .is_some_and(|o| o.is_some())
                                    || self.lookup_fn_in_scope(name).is_some())
                        } else {
                            true
                        };
                        if is_defined {
                            let fwd = CallArg {
                                name: None,
                                name_expr: None,
                                value: a.value.clone(),
                                is_splat: false,
                                span: a.span,
                                text: a.text.clone(),
                            };
                            self.bind_macro_single_arg(
                                owner.0,
                                mp,
                                &fwd,
                                &caller_mod,
                                caller_scope_depth,
                                caller_macro_ret_depth,
                                caller_owner_depth,
                                &mut expr_frame,
                                &mut new_ct_types,
                                &mut new_ct_vars,
                                &mut pending_locals,
                                &mut arg_steps,
                                a.span,
                            );
                            bound[pi] = true;
                        }
                    } else {
                        self.bind_macro_single_arg(
                            owner.0,
                            mp,
                            a,
                            &caller_mod,
                            caller_scope_depth,
                            caller_macro_ret_depth,
                            caller_owner_depth,
                            &mut expr_frame,
                            &mut new_ct_types,
                            &mut new_ct_vars,
                            &mut pending_locals,
                            &mut arg_steps,
                            a.span,
                        );
                        bound[pi] = true;
                    }
                } else {
                    self.err(a.span, format!("unknown named argument `{aname}`"));
                }
                arg_i += 1;
                continue;
            }
            let expanded_one = if a.is_splat {
                self.expand_macro_splat_arg(a, &mut arg_steps)
            } else {
                alloc::vec![a.clone()]
            };
            arg_i += 1;
            for item in &expanded_one {
                while pos_pi < mdecl.params.len() && bound[pos_pi] {
                    pos_pi += 1;
                }
                if pos_pi < mdecl.params.len()
                    && !mdecl.params[pos_pi].is_vararg_typed
                    && !mdecl.params[pos_pi].is_kw_only
                {
                    let mp = &mdecl.params[pos_pi];
                    self.bind_macro_single_arg(
                        owner.0,
                        mp,
                        item,
                        &caller_mod,
                        caller_scope_depth,
                        caller_macro_ret_depth,
                        caller_owner_depth,
                        &mut expr_frame,
                        &mut new_ct_types,
                        &mut new_ct_vars,
                        &mut pending_locals,
                        &mut arg_steps,
                        item.span,
                    );
                    bound[pos_pi] = true;
                    pos_pi += 1;
                } else {
                    va_exprs.push(item.value.clone());
                }
            }
        }

        // Arguments run at the caller. A macro invoked inside an argument
        // must retain its own call site until that argument has been checked.
        let saved_call_site = self.macro_call_site.clone();
        if caller_owner_depth == 0 {
            self.macro_call_site = Some((span, caller_mod.clone(), caller_unit));
        }
        self.check_missing_macro_args(owner.0, mdecl, &bound, param_off, args, span);
        let saved_unbound_ellipsis = core::mem::take(&mut self.macro_unbound_ellipsis_params);
        self.fill_unbound_macro_defaults(
            owner.0,
            mdecl,
            &bound,
            caller_macro_ret_depth,
            caller_owner_depth,
            &mut expr_frame,
            &mut new_ct_types,
            &mut new_ct_vars,
            &mut unset_ct_vars,
            &mut pending_locals,
            &mut arg_steps,
            span,
        );

        for step in &arg_steps {
            if let MacroArgStep::Stmt(TypedStmt {
                kind:
                    TypedStmtKind::VarInit {
                        local,
                        init: Some(init_e),
                        ..
                    },
                span: st_span,
            }) = step
                && let Some((pname, _)) = pending_locals.iter().find(|(_, lid)| lid == local)
            {
                let mode = param_inout_mode(pname);
                if mode != crate::c3::ast::ParamInOutMode::Any {
                    self.check_call_arg_inout_and_const(mode, init_e, *st_span);
                }
            }
        }

        self.scopes.push(BTreeMap::new());
        for (name, tid) in new_ct_types {
            self.ct_uninit_types.remove(&name);
            self.ct_type_env.insert(name, tid);
        }
        for name in unset_ct_vars {
            self.ct_var_env.remove(&name);
            self.ct_var_types.remove(&name);
            self.ct_untyped_vars.remove(&name);
        }
        for (name, vty, cv) in new_ct_vars {
            self.ct_uninit_vars.remove(&name);
            if vty == TypeId::VOID && matches!(cv, ConstVal::List(_)) {
                self.ct_untyped_vars.insert(name.clone());
                self.ct_var_types.remove(&name);
                self.ct_var_env.insert(name, cv);
            } else {
                self.ct_untyped_vars.remove(&name);
                self.ct_var_env.insert(name.clone(), cv);
                self.ct_var_types.insert(name, vty);
            }
        }
        for (name, lid) in &pending_locals {
            let lty = self.cur_locals[lid.0 as usize].ty;
            if mdecl.ref_params.contains(name)
                && matches!(self.types.get(lty).kind, TypeKind::Ptr(_))
                && self.safe_mode_panic_enabled()
            {
                arg_steps.push(MacroArgStep::Stmt(
                    self.build_ref_param_null_check(*lid, lty, name, true, false, span),
                ));
            }
            self.bind_local(name.clone(), *lid);
        }

        self.macro_expr_frames.push(expr_frame);
        if !mdecl.is_variadic && !va_exprs.is_empty() {
            self.err(span, "Too many arguments in macro call.");
        }
        let has_untyped_va = mdecl.is_variadic && !mdecl.params.iter().any(|p| p.is_vararg_typed);
        if has_untyped_va {
            self.macro_va_frames.push(crate::c3::sema::MacroVaFrame {
                args: va_exprs,
                caller_ct: core::mem::take(&mut caller_ct),
                caller_scope_depth,
                caller_ret_depth: caller_macro_ret_depth,
                caller_owner_depth,
                caller_mod: caller_mod.clone(),
            });
        }
        let pushed_body = self.push_macro_trailing_body(
            owner.0,
            mdecl,
            trailing,
            caller_scope_depth,
            caller_macro_ret_depth,
            caller_owner_depth,
            &caller_mod,
        );
        let cur_bound_ellipsis = collect_bound_ellipsis_params(mdecl, &bound);
        self.macro_owner_stack
            .push((String::from(owner.0), owner.1));
        self.macro_scope_floors
            .push(self.scopes.len().saturating_sub(1));
        self.macro_unbound_frames
            .push(self.macro_unbound_ellipsis_params.clone());
        self.macro_bound_frames.push(cur_bound_ellipsis);
        self.cur_mod = String::from(owner.0);
        if self.errors.len() == mark {
            for rs in self.check_macro_requires(mdecl, caller_unit, span, true) {
                arg_steps.push(MacroArgStep::Stmt(rs));
            }
        }
        for (name, lid) in pending_locals {
            self.cur_locals[lid.0 as usize].is_runtime_binding = true;
            let mode = param_inout_mode(&name);
            if mode != crate::c3::ast::ParamInOutMode::Any {
                self.local_inout.insert(lid, mode);
            }
        }
        let is_const_macro = crate::c3::sema::has_attr(&exp_m_attrs, "const");
        // A failed binding leaves holes in the parameter environment. Skip
        // the body but unwind all the frames pushed for this expansion.
        let mut result = if self.errors.len() == mark {
            let body = self.eval_macro_body(mdecl, &exp_m_attrs, expected, span);
            self.fold_macro_result(body, span, mark, is_const_macro && arg_steps.is_empty())
        } else {
            TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(0)),
                ty: expected.unwrap_or(TypeId::INT),
                span,
            }
        };
        self.cur_mod = caller_mod;
        self.macro_bound_frames.pop();
        self.macro_unbound_frames.pop();
        self.macro_scope_floors.pop();
        self.macro_owner_stack.pop();
        if pushed_body {
            self.macro_body_frames.pop();
        }
        if has_untyped_va {
            caller_ct = self
                .macro_va_frames
                .pop()
                .expect("balanced variadic frames")
                .caller_ct;
        }
        self.macro_expr_frames.pop();
        self.swap_macro_bindings(&mut caller_ct);
        self.macro_unbound_ellipsis_params = saved_unbound_ellipsis;
        self.scopes.pop(); // macro body scope
        self.scopes.pop(); // splat temp scope
        self.macro_depth -= 1;
        self.macro_call_site = saved_call_site;
        if self.errors.len() > mark {
            return result;
        }
        // Keep definition spans during checking, then move an imported
        // expansion into the caller's file before adding its argument steps.
        if owner.1 != caller_unit {
            result.set_use_span(span);
        }
        let mut wrapped = self.wrap_macro_arg_steps(arg_steps, result, span);
        if wrapped.ty == TypeId::CT_UNTYPED_LIST && untyped_list_items(&wrapped).is_none() {
            wrapped = self.untyped_list_not_constant(span);
        }
        if is_const_macro
            && matches!(
                wrapped.kind,
                TypedExprKind::BlockExpr { ref stmts, .. } if !stmts.is_empty()
            )
        {
            self.err_in_unit(
                owner.1,
                mdecl.span,
                "The macro failed to fold to a constant value, despite being '@const'.",
            );
            self.note_last(caller_unit, span, "Macro called here.");
        }
        wrapped
    }

    fn fold_macro_result(
        &mut self,
        result: TypedExpr,
        span: Span,
        mark: usize,
        can_fold: bool,
    ) -> TypedExpr {
        if self.errors.len() > mark {
            return result;
        }
        let result = self.fold_untyped_list_macro(result, span);
        // Fold only the checked expansion, including the conversion at
        // each return. An ordinary argument still needs a run-time binding.
        if can_fold
            && matches!(result.kind, TypedExprKind::BlockExpr { .. })
            && let Some(cv) = self.fold_const(&result)
        {
            self.materialize_const_val(cv, Some(result.ty), None, span)
        } else {
            result
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_macro_trailing_body(
        &mut self,
        owner_mod: &str,
        mdecl: &MacroDecl,
        trailing: Option<&crate::c3::ast::TrailingBody>,
        caller_scope_depth: usize,
        caller_macro_ret_depth: usize,
        caller_owner_depth: usize,
        caller_mod: &str,
    ) -> bool {
        let Some(tb) = trailing else {
            return false;
        };
        let names = if tb.params.is_empty() {
            mdecl.body_param.clone().unwrap_or_default()
        } else {
            tb.params.clone()
        };
        let max_p = mdecl.body_param_types.len().max(tb.param_types.len());
        let mut param_types = Vec::with_capacity(max_p);
        for i in 0..max_p {
            let caller_t = tb
                .param_types
                .get(i)
                .and_then(|o| o.as_ref())
                .map(|te| self.resolve_type(te));
            let prev_mod = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
            let decl_t = mdecl
                .body_param_types
                .get(i)
                .and_then(|o| o.as_ref())
                .map(|te| self.resolve_type(te));
            self.cur_mod = prev_mod;
            if let (Some(declared), Some(actual)) = (decl_t, caller_t)
                && declared != actual
                && names.get(i).is_some_and(|name| name.starts_with('$'))
                && let Some(Some(te)) = tb.param_types.get(i)
            {
                self.err(
                    te.span,
                    format!(
                        "This parameter should be '{}' but was '{}'",
                        self.types.type_name(declared),
                        self.types.type_name(actual),
                    ),
                );
            }
            param_types.push(caller_t.or(decl_t));
        }
        self.macro_body_frames
            .push(crate::c3::sema::MacroBodyFrame {
                params: names,
                param_types,
                stmts: tb.stmts.clone(),
                caller_depth: caller_scope_depth,
                caller_ret_depth: caller_macro_ret_depth,
                caller_owner_depth,
                caller_mod: String::from(caller_mod),
            });
        true
    }

    /// Reports, with c3c's message, the first parameter of `mdecl` bound to
    /// neither an argument nor a default; `implicit` counts the receiver.
    fn check_missing_macro_args(
        &mut self,
        owner_mod: &str,
        mdecl: &MacroDecl,
        bound: &[bool],
        implicit: usize,
        args: &[CallArg],
        span: Span,
    ) {
        let params = &mdecl.params;
        let open = |j: usize| {
            let mp = &params[j];
            !bound[j] && mp.default.is_none() && !mp.is_optional_ellipsis && !mp.is_vararg_typed
        };
        let Some(i) = (0..params.len()).find(|&j| open(j)) else {
            return;
        };
        let va_index = (params.iter().position(|p| p.is_vararg_typed))
            .or(mdecl.is_variadic.then_some(params.len()));
        let count = params.len() + usize::from(mdecl.is_variadic);
        let missing = (i..params.len()).filter(|&j| open(j)).count();
        let name = &mdecl.name;
        let (at, msg) = if args.iter().any(|a| a.name.is_some()) {
            let pname = &params[i].name;
            (
                span,
                format!("The parameter '{pname}' must be set, did you forget it?"),
            )
        } else if count == 1 + implicit {
            let msg = match self.resolve_macro_param_ty(owner_mod, &params[i]) {
                Some(t) if params[i].ty.is_some() => format!(
                    "This call expected a parameter of type '{}', did you forget it?",
                    crate::c3::sema::eval::short_type_display(&self.types, t)
                ),
                _ => String::from("This call expected a parameter, did you forget it?"),
            };
            (span, msg)
        } else if args.is_empty() {
            let needed = count - implicit - usize::from(va_index.is_some());
            let msg = if va_index.is_some() {
                let s = if missing == 1 { "" } else { "s" };
                format!("'{name}' expects at least {missing} parameter{s}, but none were provided.")
            } else if missing != needed {
                format!("'{name}' expects {missing}-{needed} parameters, but none were provided.")
            } else {
                format!("'{name}' expects {needed} parameter(s), but none were provided.")
            };
            (span, msg)
        } else {
            let before_va = va_index.is_some_and(|v| i < v);
            let more = count - i - usize::from(before_va);
            let msg = if missing != more {
                format!(
                    "{missing}-{more} additional arguments were expected after this one, did you forget them?"
                )
            } else if more == 1 {
                String::from("1 more argument was expected after this one, did you forget it?")
            } else {
                format!("{more} more arguments were expected after this one, did you forget them?")
            };
            (args.last().map_or(span, |a| a.span), msg)
        };
        self.err(at, msg);
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_unbound_macro_defaults(
        &mut self,
        owner_mod: &str,
        mdecl: &MacroDecl,
        bound: &[bool],
        caller_macro_ret_depth: usize,
        caller_owner_depth: usize,
        expr_frame: &mut BTreeMap<String, Option<crate::c3::sema::MacroExprBinding>>,
        new_ct_types: &mut Vec<(String, TypeId)>,
        new_ct_vars: &mut Vec<(String, TypeId, ConstVal)>,
        unset_ct_vars: &mut Vec<String>,
        pending_locals: &mut Vec<(String, crate::c3::hir::LocalId)>,
        arg_steps: &mut Vec<MacroArgStep>,
        span: Span,
    ) {
        for (pi, mp) in mdecl.params.iter().enumerate() {
            if bound[pi] {
                continue;
            }
            if mp.is_vararg_typed {
                let elem_ty = self
                    .resolve_macro_param_ty(owner_mod, mp)
                    .unwrap_or(TypeId::ANY);
                let slice_ty = self.types.make_slice(elem_ty);
                let empty = self.pack_typed_varargs(elem_ty, slice_ty, &[], false, span);
                let lid = self.alloc_local(mp.name.clone(), slice_ty, false);
                arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(empty),
                        zero_init: false,
                    },
                    span,
                }));
                pending_locals.push((mp.name.clone(), lid));
                continue;
            }
            match mp.kind {
                MacroParamKind::Expr => {
                    if let Some(ref def) = mp.default {
                        expr_frame.insert(
                            mp.name.clone(),
                            Some(crate::c3::sema::MacroExprBinding {
                                expr: def.clone(),
                                text: mp.default_text.clone(),
                                caller_scope_depth: 0,
                                caller_ret_depth: caller_macro_ret_depth,
                                caller_owner_depth,
                                eval_mod: String::from(owner_mod),
                                snapshot: None,
                            }),
                        );
                    } else {
                        if mp.is_optional_ellipsis {
                            self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                        }
                        expr_frame.insert(mp.name.clone(), None);
                    }
                }
                MacroParamKind::CtType => {
                    if let Some(ref def) = mp.default {
                        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                        let tid = self.resolve_type_or_expr_type(def);
                        self.cur_mod = prev;
                        new_ct_types.push((mp.name.clone(), tid));
                    } else if mp.is_optional_ellipsis {
                        self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                    }
                }
                MacroParamKind::CtValue => {
                    let param_ty = self.resolve_macro_param_ty(owner_mod, mp);
                    if let Some(ref def) = mp.default {
                        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                        let evaluated = if let (Some(pt), ExprKind::Ident(vn)) =
                            (param_ty, &def.kind)
                            && let Some(ev) = self.lookup_enum_variant_const(pt, vn)
                        {
                            Some((pt, ev))
                        } else {
                            self.macro_const_arg(def, param_ty)
                        };
                        self.cur_mod = prev;
                        if let Some((stored_ty, cv)) = evaluated {
                            new_ct_vars.push((mp.name.clone(), stored_ty, cv));
                        }
                    } else {
                        if mp.is_optional_ellipsis {
                            self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                        }
                        unset_ct_vars.push(mp.name.clone());
                    }
                }
                MacroParamKind::Normal | MacroParamKind::Ref => {
                    if mp.default.is_none() && mp.is_optional_ellipsis {
                        self.macro_unbound_ellipsis_params.insert(mp.name.clone());
                        continue;
                    }
                    let pty = if let Some(ref def) = mp.default {
                        self.resolve_macro_param_ty_for_arg(owner_mod, mp, def)
                    } else {
                        self.resolve_macro_param_ty(owner_mod, mp)
                    };
                    let val_expr = if let Some(ref def) = mp.default {
                        let prev = core::mem::replace(&mut self.cur_mod, String::from(owner_mod));
                        let saved_scopes = core::mem::take(&mut self.scopes);
                        let saved_mos = core::mem::take(&mut self.macro_owner_stack);
                        let de = self.check_expr(def, pty);
                        let pty = pty.map(|t| self.inferred_len_type(t, &de, def.span));
                        self.macro_owner_stack = saved_mos;
                        self.scopes = saved_scopes;
                        self.cur_mod = prev;
                        if let Some(pt) = pty {
                            self.coerce_expr(de, pt)
                        } else {
                            de
                        }
                    } else {
                        let ty = pty.unwrap_or(TypeId::INT);
                        TypedExpr {
                            kind: TypedExprKind::Const(self.zero_const(ty)),
                            ty,
                            span,
                        }
                    };
                    let is_raw_ptr = matches!(self.types.get(val_expr.ty).kind, TypeKind::Ptr(_));
                    let vty = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                        self.types.make_ptr(val_expr.ty)
                    } else {
                        val_expr.ty
                    };
                    let bind_val = if mp.kind == MacroParamKind::Ref && !is_raw_ptr {
                        TypedExpr {
                            kind: TypedExprKind::AddrOf(Box::new(val_expr)),
                            ty: vty,
                            span,
                        }
                    } else {
                        val_expr
                    };
                    let lid = self.alloc_local(mp.name.clone(), vty, false);
                    arg_steps.push(MacroArgStep::Stmt(TypedStmt {
                        kind: TypedStmtKind::VarInit {
                            local: lid,
                            init: Some(bind_val),
                            zero_init: false,
                        },
                        span,
                    }));
                    pending_locals.push((mp.name.clone(), lid));
                }
            }
        }
    }

    fn collect_macro_return_candidates<'a>(
        &mut self,
        stmts: &'a [crate::c3::ast::Stmt],
        local_names: &mut alloc::collections::BTreeSet<String>,
        out_exprs: &mut Vec<&'a Expr>,
        has_rethrow: &mut bool,
    ) {
        use crate::c3::ast::StmtKind;
        for s in stmts {
            if !*has_rethrow && Self::stmt_has_direct_rethrow(s) {
                *has_rethrow = true;
            }
            match &s.kind {
                StmtKind::VarDecl(vd) if !vd.name.starts_with('$') => {
                    local_names.insert(vd.name.clone());
                }
                StmtKind::MultiVarDecl(vds) => {
                    for vd in vds {
                        if !vd.name.starts_with('$') {
                            local_names.insert(vd.name.clone());
                        }
                    }
                }
                StmtKind::Return(Some(e)) => {
                    out_exprs.push(e);
                }
                StmtKind::Block(inner) => {
                    self.collect_macro_return_candidates(
                        inner,
                        local_names,
                        out_exprs,
                        has_rethrow,
                    );
                }
                StmtKind::If {
                    then_br, else_br, ..
                } => {
                    self.collect_macro_return_candidates(
                        core::slice::from_ref(then_br),
                        local_names,
                        out_exprs,
                        has_rethrow,
                    );
                    if let Some(eb) = else_br {
                        self.collect_macro_return_candidates(
                            core::slice::from_ref(eb),
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                    }
                }
                StmtKind::CtIf {
                    cond,
                    then_stmts,
                    else_stmts,
                } => {
                    let err_mark = self.errors.len();
                    let eval_res = self.eval_const_expr(cond);
                    if self.errors.len() > err_mark {
                        self.errors.truncate(err_mark);
                        self.collect_macro_return_candidates(
                            then_stmts,
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                        self.collect_macro_return_candidates(
                            else_stmts,
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                    } else {
                        let take_then =
                            eval_res.is_some_and(|v| crate::c3::sema::const_is_truthy(&v));
                        let br = if take_then { then_stmts } else { else_stmts };
                        self.collect_macro_return_candidates(
                            br,
                            local_names,
                            out_exprs,
                            has_rethrow,
                        );
                    }
                }
                _ => {}
            }
        }
    }

    fn expr_mentions_any_ident(expr: &Expr, names: &alloc::collections::BTreeSet<String>) -> bool {
        if names.is_empty() {
            return false;
        }
        match &expr.kind {
            ExprKind::Ident(n) => names.contains(n),
            ExprKind::Unary { expr: sub, .. }
            | ExprKind::ForceUnwrap(sub)
            | ExprKind::Rethrow(sub)
            | ExprKind::OptionalFault(sub)
            | ExprKind::Cast { expr: sub, .. }
            | ExprKind::Field { base: sub, .. }
            | ExprKind::Lengthof(sub) => Self::expr_mentions_any_ident(sub, names),
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Elvis { lhs, rhs }
            | ExprKind::OptionalOr { lhs, rhs }
            | ExprKind::Assign { lhs, rhs, .. }
            | ExprKind::Index {
                base: lhs,
                index: rhs,
                ..
            } => {
                Self::expr_mentions_any_ident(lhs, names)
                    || Self::expr_mentions_any_ident(rhs, names)
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                Self::expr_mentions_any_ident(cond, names)
                    || Self::expr_mentions_any_ident(then_expr, names)
                    || Self::expr_mentions_any_ident(else_expr, names)
            }
            ExprKind::Call { callee, args, .. } => {
                Self::expr_mentions_any_ident(callee, names)
                    || args
                        .iter()
                        .any(|a| Self::expr_mentions_any_ident(&a.value, names))
            }
            ExprKind::InitList(elems) | ExprKind::TypedInit { elems, .. } => elems
                .iter()
                .any(|el| Self::expr_mentions_any_ident(&el.value, names)),
            _ => false,
        }
    }

    fn stmt_has_direct_rethrow(stmt: &crate::c3::ast::Stmt) -> bool {
        use crate::c3::ast::{IfCond, StmtKind};
        use crate::c3::sema::validate_contracts::expr_contains_rethrow;
        match &stmt.kind {
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => expr_contains_rethrow(e),
            StmtKind::VarDecl(vd) => vd.init.as_ref().is_some_and(expr_contains_rethrow),
            StmtKind::Block(ss) => ss.iter().any(Self::stmt_has_direct_rethrow),
            StmtKind::If {
                cond,
                then_br,
                else_br,
                ..
            } => {
                let c_has = match cond {
                    IfCond::Expr(e) => expr_contains_rethrow(e),
                    IfCond::VarBind { expr, extra, .. } => {
                        expr_contains_rethrow(expr)
                            || extra.as_deref().is_some_and(expr_contains_rethrow)
                    }
                    IfCond::TryBind { expr, .. } => expr_contains_rethrow(expr),
                    IfCond::CatchBind {
                        expr, extra_exprs, ..
                    } => {
                        expr_contains_rethrow(expr) || extra_exprs.iter().any(expr_contains_rethrow)
                    }
                };
                c_has
                    || Self::stmt_has_direct_rethrow(then_br)
                    || else_br
                        .as_deref()
                        .is_some_and(Self::stmt_has_direct_rethrow)
            }
            _ => false,
        }
    }

    // Without a declared type, a macro returning only brace lists must
    // fold before the caller can convert its result to an aggregate.
    fn macro_list_ret_ty(&mut self, mdecl: &MacroDecl, list: &Expr) -> TypeId {
        match &mdecl.ret {
            Some(ty) => {
                let decl = self.resolve_type(ty);
                if self.is_inferred_len(decl) {
                    self.with_speculative_probe(|this| this.check_expr(list, Some(decl)).ty)
                        .0
                } else {
                    decl
                }
            }
            None => TypeId::CT_UNTYPED_LIST,
        }
    }

    fn preinfer_macro_block_ret_ty(
        &mut self,
        mdecl: &MacroDecl,
        stmts: &[crate::c3::ast::Stmt],
    ) -> Option<TypeId> {
        let mut local_names = alloc::collections::BTreeSet::new();
        let mut exprs = Vec::new();
        let mut has_rethrow = false;
        self.collect_macro_return_candidates(stmts, &mut local_names, &mut exprs, &mut has_rethrow);
        if let Some(first) = exprs.first()
            && exprs
                .iter()
                .all(|e| matches!(e.kind, ExprKind::InitList(_)))
        {
            return Some(self.macro_list_ret_ty(mdecl, first));
        }
        // Mixed returns can give a list its type, e.g. an early `return {};`
        // followed by a return of a local slice.
        exprs.retain(|e| {
            !matches!(e.kind, ExprKind::InitList(_))
                && !Self::expr_mentions_any_ident(e, &local_names)
        });
        if exprs.is_empty() {
            return None;
        }
        // Only perform multi-return preinference when there are >= 2 returns or a `!` rethrow
        // (single-return macros without `!` naturally infer from their sole return).
        if exprs.len() < 2 && !has_rethrow {
            return None;
        }
        let mut unified: Option<TypeId> = None;
        for e in exprs {
            let ((te_ty, used_ret), ok) = self.with_speculative_probe(|this| {
                this.macro_ret_stack
                    .push(crate::c3::sema::MacroReturnTarget {
                        exit_label: 0,
                        expected_ty: None,
                        caller_hint: None,
                        result_local: None,
                        result_ty: None,
                        used_return: false,
                        ensures: Vec::new(),
                        opt_returns: None,
                        is_always_const: false,
                    });
                let te = this.check_expr(e, None);
                let dummy = this.macro_ret_stack.pop().unwrap();
                (te.ty, dummy.used_return)
            });
            if used_ret {
                has_rethrow = true;
            }
            if !ok || te_ty == TypeId::VOID {
                continue;
            }
            if self.types.is_optional(te_ty) {
                has_rethrow = true;
            }
            let base_ty = self.types.unwrap_optional(te_ty);
            if base_ty == TypeId::VOID {
                continue;
            }
            unified = Some(match unified {
                None => base_ty,
                Some(prev) if prev == base_ty => prev,
                Some(prev)
                    if (self.types.is_int(prev) || self.types.is_float(prev))
                        && (self.types.is_int(base_ty) || self.types.is_float(base_ty)) =>
                {
                    self.common_arith_type(prev, base_ty)
                }
                Some(prev) => prev,
            });
        }
        let ty = unified?;
        Some(if has_rethrow {
            self.types.make_optional(ty)
        } else {
            ty
        })
    }

    fn eval_macro_body(
        &mut self,
        mdecl: &MacroDecl,
        exp_m_attrs: &[crate::c3::ast::Attribute],
        expected: Option<TypeId>,
        span: Span,
    ) -> TypedExpr {
        let explicit_ret = mdecl
            .ret
            .as_ref()
            .map(|t| self.resolve_type(t))
            .filter(|&t| {
                !matches!(
                    self.types.get(t).kind,
                    TypeKind::Vector { len: 0, .. } | TypeKind::Array { len: 0, .. }
                )
            });
        let m_ensures: Vec<crate::c3::ast::ContractClause> = mdecl
            .doc_contracts
            .as_ref()
            .map(|dc| dc.clauses.iter().filter(|c| c.is_ensure).cloned().collect())
            .unwrap_or_default();
        let m_opt_returns = mdecl
            .doc_contracts
            .as_ref()
            .filter(|dc| !dc.opt_returns.is_empty())
            .map(|dc| self.resolve_doc_opt_returns(&dc.opt_returns));
        let is_always_const = crate::c3::sema::has_attr(exp_m_attrs, "const");
        let is_noreturn = crate::c3::sema::has_attr(exp_m_attrs, "noreturn");
        let ret_ty = explicit_ret.or(expected);
        match &mdecl.body {
            FnBody::Expr(e)
                if matches!(
                    e.kind,
                    ExprKind::Call {
                        trailing_body: Some(_),
                        ..
                    }
                ) =>
            {
                let exit_label = self.alloc_label();
                self.macro_exit_labels.insert(exit_label);
                self.macro_ret_stack
                    .push(crate::c3::sema::MacroReturnTarget {
                        exit_label,
                        expected_ty: explicit_ret,
                        caller_hint: expected,
                        result_local: None,
                        result_ty: None,
                        used_return: false,
                        ensures: m_ensures,
                        opt_returns: m_opt_returns,
                        is_always_const,
                    });
                let body_expr = self.check_expr(e, ret_ty);
                let target = self
                    .macro_ret_stack
                    .pop()
                    .expect("macro return target balanced");
                if target.used_return {
                    let default_ret = if target.result_local.is_some() {
                        TypeId::INT
                    } else {
                        TypeId::VOID
                    };
                    let ty = target.result_ty.or(ret_ty).unwrap_or(default_ret);
                    let macro_body = alloc::vec![TypedStmt {
                        kind: TypedStmtKind::Expr(body_expr),
                        span: e.span,
                    }];
                    self.wrap_macro_return_block(
                        exit_label,
                        target.result_local,
                        macro_body,
                        ty,
                        span,
                    )
                } else if let Some(eret) = explicit_ret {
                    self.coerce_expr(body_expr, eret)
                } else {
                    body_expr
                }
            }
            FnBody::Expr(e) => {
                let hint = if explicit_ret.is_none() && matches!(e.kind, ExprKind::InitList(_)) {
                    Some(self.macro_list_ret_ty(mdecl, e))
                } else {
                    ret_ty
                };
                let checked = self.check_expr(e, hint);
                let res = if let Some(eret) = explicit_ret {
                    self.coerce_expr(checked, eret)
                } else {
                    checked
                };
                if let Some(ref allowed) = m_opt_returns {
                    self.check_return_fault_contract(&res, Some(allowed.as_slice()), e.span);
                }
                if !m_ensures.is_empty() {
                    self.check_static_ensure_on_return(e, &res, &m_ensures, e.span);
                }
                res
            }
            FnBody::Block(stmts, _) => {
                let inferred_ret =
                    explicit_ret.or_else(|| self.preinfer_macro_block_ret_ty(mdecl, stmts));
                let exit_label = self.alloc_label();
                self.macro_exit_labels.insert(exit_label);
                self.macro_ret_stack
                    .push(crate::c3::sema::MacroReturnTarget {
                        exit_label,
                        expected_ty: inferred_ret,
                        caller_hint: expected,
                        result_local: None,
                        result_ty: None,
                        used_return: false,
                        ensures: m_ensures,
                        opt_returns: m_opt_returns,
                        is_always_const,
                    });
                let err_before_mbody = self.errors.len();
                let mut macro_body = Vec::new();
                for s in stmts {
                    if self.macro_limit_exceeded {
                        break;
                    }
                    macro_body.push(self.check_stmt(s));
                }
                if is_noreturn {
                    macro_body.push(TypedStmt {
                        kind: TypedStmtKind::Trap,
                        span,
                    });
                }
                let target = self
                    .macro_ret_stack
                    .pop()
                    .expect("macro return target balanced");
                if !target.used_return
                    && !is_noreturn
                    && !self.macro_limit_exceeded
                    && self.errors.len() == err_before_mbody
                    && explicit_ret.is_some_and(|t| self.types.unwrap_optional(t) != TypeId::VOID)
                    && !self.stmts_always_exit_fn(&macro_body)
                {
                    self.err(mdecl.span, "Missing return in macro.");
                }
                let default_ret = if target.result_local.is_some() {
                    TypeId::INT
                } else {
                    TypeId::VOID
                };
                let ty = target.result_ty.or(inferred_ret).unwrap_or(default_ret);
                if target.used_return {
                    self.wrap_macro_return_block(
                        exit_label,
                        target.result_local,
                        macro_body,
                        ty,
                        span,
                    )
                } else {
                    TypedExpr {
                        kind: TypedExprKind::BlockExpr {
                            stmts: macro_body,
                            value: None,
                        },
                        ty,
                        span,
                    }
                }
            }
        }
    }

    /// Extract a single checked return, through any compile-time branches.
    /// A literal needing static storage (such as a slice or an interface)
    /// must keep its initializer, without an intervening result local.
    fn direct_macro_return(
        mut body: &[TypedStmt],
        lid: crate::c3::hir::LocalId,
        label: u32,
    ) -> Option<&TypedExpr> {
        loop {
            let mut live = body
                .iter()
                .filter(|s| !matches!(s.kind, TypedStmtKind::Nop));
            let first = &live.next()?.kind;
            match (first, live.next().map(|s| &s.kind)) {
                (TypedStmtKind::Block(stmts) | TypedStmtKind::FlatBlock(stmts), None) => {
                    body = stmts
                }
                (
                    TypedStmtKind::Expr(TypedExpr {
                        kind: TypedExprKind::Assign { lhs, rhs },
                        ..
                    }),
                    Some(TypedStmtKind::Break(exit)),
                ) if *exit == label
                    && matches!(lhs.kind, TypedExprKind::Local(id) if id == lid)
                    && live.next().is_none() =>
                {
                    return Some(rhs);
                }
                _ => return None,
            }
        }
    }

    fn wrap_macro_return_block(
        &self,
        exit_label: u32,
        result_local: Option<crate::c3::hir::LocalId>,
        mut macro_body: Vec<TypedStmt>,
        ty: TypeId,
        span: Span,
    ) -> TypedExpr {
        if let Some(res_lid) = result_local {
            crate::c3::sema::stmt::patch_macro_ret_stmts(&mut macro_body, res_lid, ty, &self.types);
            if (self.initializer.static_storage || self.initializer.constant)
                && let Some(ret) = Self::direct_macro_return(&macro_body, res_lid, exit_label)
                && ret.ty == ty
            {
                return ret.clone();
            }
        }
        let mut out_stmts = Vec::new();
        if let Some(res_lid) = result_local {
            out_stmts.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: res_lid,
                    init: None,
                    zero_init: true,
                },
                span,
            });
        }
        out_stmts.push(TypedStmt {
            kind: TypedStmtKind::If {
                label_id: Some(exit_label),
                cond: TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Bool(true)),
                    ty: TypeId::BOOL,
                    span,
                },
                then_br: Box::new(TypedStmt {
                    kind: TypedStmtKind::Block(macro_body),
                    span,
                }),
                else_br: None,
            },
            span,
        });
        let value = result_local.map(|lid| {
            Box::new(TypedExpr {
                kind: TypedExprKind::Local(lid),
                ty,
                span,
            })
        });
        TypedExpr {
            kind: TypedExprKind::BlockExpr {
                stmts: out_stmts,
                value,
            },
            ty,
            span,
        }
    }
}

fn collect_bound_ellipsis_params(
    mdecl: &MacroDecl,
    bound: &[bool],
) -> alloc::collections::BTreeSet<String> {
    let mut out = alloc::collections::BTreeSet::new();
    for (i, mp) in mdecl.params.iter().enumerate() {
        if bound.get(i).copied().unwrap_or(false) && mp.is_optional_ellipsis {
            out.insert(mp.name.clone());
        }
    }
    out
}
