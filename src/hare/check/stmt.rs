use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::ast::{
    self, BinOp, BindingItem, BindingKind, BindingPattern, ForKind, FuncType, Ident, MatchCase,
    SwitchCase,
};
use super::super::error::HareResult;
use super::super::hir::{
    ConstVal, FixedAbort, HirBindDest, HirBinding, HirExpr, HirExprKind, HirFunc, HirIterTarget,
    HirMatchCase, HirSwitchCase, LocalScope, SymId, SymKind, Symbol,
};
use super::super::types::{ArrayKind, SIZE_UNDEFINED, TagPath, TyKind, TypeId};
use super::{Checker, ControlScopeKind, ScopeItem};

impl Checker {
    pub(crate) fn check_func_body(
        &mut self,
        sym: SymId,
        proto: &FuncType,
        body_ast: &ast::Expr,
    ) -> HareResult<HirFunc> {
        let fn_ty = match self.symbols[sym.0 as usize].kind {
            SymKind::Func { ty, .. } => ty,
            _ => unreachable!(),
        };
        let sig = match self.types.get(fn_ty).kind.clone() {
            TyKind::Func(s) => s,
            _ => unreachable!(),
        };
        let prev_fn_sym = self.cur_fn_sym.replace(sym);
        let res = (|| -> HareResult<HirFunc> {
            self.cur_ret_ty = sig.result;
            self.cur_variadism = sig.variadism;
            self.reset_fn_state();
            self.push_scope(ControlScopeKind::Func, None);

            let mut params = Vec::with_capacity(sig.params.len());
            for (i, pinfo) in sig.params.iter().enumerate() {
                let pname = proto
                    .params
                    .get(i)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| pinfo.name.clone());
                // A parameter is in scope throughout the body.
                let decl = super::super::error::Loc {
                    line: 0,
                    col: 0,
                    ..body_ast.loc
                };
                let lid = self.alloc_local(pname.clone(), pinfo.ty, false, Some(decl));
                if pname != "_" {
                    self.bind_local_item(pname, ScopeItem::Local(lid));
                }
                params.push(lid);
            }

            let mut body = self.check_expr(body_ast, Some(sig.result))?;
            if body.ty != TypeId::NEVER {
                self.coerce_in_place(&mut body, sig.result)?;
            }
            self.default_flexible(&mut body);
            self.pop_scope();
            let locals = core::mem::take(&mut self.cur_locals);
            Ok(HirFunc {
                sym,
                params,
                locals,
                body,
            })
        })();
        self.cur_fn_sym = prev_fn_sym;
        res
    }

    pub(crate) fn check_compound(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        stmts: &[ast::Expr],
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        self.check_block(loc, label, stmts, None, hint)
    }

    /// An expression list (6.7.50): a compound expression, or a switch or
    /// match case's body with the case's binding in its scope.
    fn check_block(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        stmts: &[ast::Expr],
        local_bind: Option<(&str, TypeId)>,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let scope_id =
            self.push_scope_with_hint(ControlScopeKind::Compound, label.map(String::from), hint);
        if let Some((name, ty)) = local_bind {
            let end = stmts.last().map_or(loc.line, end_line);
            self.scope_ends.push(end);
            let lid = self.alloc_local(String::from(name), ty, false, Some(loc));
            self.scope_ends.pop();
            self.bind_local_item(String::from(name), ScopeItem::Local(lid));
        }
        let mut hstmts: Vec<HirExpr> = Vec::with_capacity(stmts.len());
        for s in stmts {
            if hstmts.last().is_some_and(|e| e.ty == TypeId::NEVER) {
                return self.err(
                    s.loc,
                    "an expression of type never may not be followed by another expression",
                );
            }
            let hs = self.check_expr(s, None)?;
            if self.type_contains_error(hs.ty) {
                return self.err(s.loc, "unhandled error expression");
            }
            hstmts.push(hs);
        }
        let sc = self.pop_scope();
        let ends_never = hstmts.last().is_some_and(|e| e.ty == TypeId::NEVER);
        // A block reduces its yields' types; its hint only types them (6.7.50.2, 6.7.50.8).
        let ty = if sc.has_yield_or_break_val {
            let mut rtypes = sc.result_types;
            if !ends_never {
                rtypes.push(TypeId::VOID);
            }
            self.merge_result_types(&rtypes, None, loc)?
        } else if ends_never {
            TypeId::NEVER
        } else {
            TypeId::VOID
        };
        // The `yield void` ending a block that falls through (6.7.50.7).
        if !ends_never && self.types.dealias(ty) != TypeId::VOID {
            hstmts.push(HirExpr {
                loc,
                ty: TypeId::NEVER,
                kind: HirExprKind::Yield {
                    target: scope_id,
                    value: None,
                },
            });
        }
        let mut block = HirExpr {
            loc,
            ty,
            kind: HirExprKind::Compound {
                scope: scope_id,
                stmts: hstmts,
            },
        };
        self.coerce_yields(&mut block, scope_id, ty, None)?;
        Ok(block)
    }

    pub(crate) fn check_binding(
        &mut self,
        loc: super::super::error::Loc,
        kind: BindingKind,
        is_static: bool,
        items: &[BindingItem],
    ) -> HareResult<HirExpr> {
        if kind == BindingKind::Def {
            for it in items {
                let BindingPattern::Single(Some(name)) = &it.pattern else {
                    return self.err(it.loc, "def requires an identifier");
                };
                let (ty, val) = self.eval_const_decl(it.loc, it.ty.as_ref(), &it.init)?;
                self.bind_local_item(name.clone(), ScopeItem::Const { ty, val });
            }
            return Ok(HirExpr {
                loc,
                ty: TypeId::VOID,
                kind: HirExprKind::Const(ConstVal::Void),
            });
        }

        let is_const = kind == BindingKind::Const;
        let mut out = Vec::with_capacity(items.len());
        for it in items {
            let bty = match &it.ty {
                Some(t) => Some(self.resolve_type_binding_kind(t)?),
                None => None,
            };
            let (ty, hinit) = self.check_binding_init(it.loc, bty, &it.init, false, false)?;

            if is_static {
                let cv = self.eval_const(&hinit)?;
                match &it.pattern {
                    BindingPattern::Single(None) => {}
                    BindingPattern::Single(Some(name)) => {
                        self.alloc_static_local(name, ty, is_const, cv, it.loc);
                    }
                    BindingPattern::Tuple(names) => {
                        if !names.iter().any(Option::is_some) {
                            return self
                                .err(it.loc, "tuple unpacking must bind at least one variable");
                        }
                        let ConstVal::Tuple(items) = cv else {
                            return self
                                .err(it.loc, "static tuple unpacking requires tuple constant");
                        };
                        if items.len() != names.len() {
                            return self.err(it.loc, "tuple unpacking arity mismatch");
                        }
                        for (name_opt, (_, ety, eval)) in names.iter().zip(items) {
                            if let Some(name) = name_opt {
                                self.alloc_static_local(name, ety, is_const, eval, it.loc);
                            }
                        }
                    }
                }
                continue;
            }

            let dest = self.bind_pattern(&it.pattern, ty, is_const, it.loc)?;
            out.push(HirBinding { dest, init: hinit });
        }
        Ok(HirExpr {
            loc,
            ty: TypeId::VOID,
            kind: HirExprKind::Binding(out),
        })
    }

    fn alloc_static_local(
        &mut self,
        name: &str,
        ty: TypeId,
        is_const: bool,
        init: ConstVal,
        loc: super::super::error::Loc,
    ) {
        self.anon_counter += 1;
        let link_name = format!(".static.{name}.{}", self.anon_counter);
        let sym = self.alloc_sym(Symbol {
            id: SymId(0),
            ident: Ident::single(String::from(name)),
            link_name,
            exported: false,
            imported: false,
            kind: SymKind::Global {
                ty,
                is_const,
                threadlocal: false,
                defined_here: true,
                init: Some(init),
                owner_fn: self.cur_fn_sym,
                scope: Some(LocalScope {
                    file: loc.file,
                    decl_line: loc.line,
                    end_line: self.scope_ends.last().copied().unwrap_or(0),
                }),
                artificial: false,
            },
        });
        self.bind_local_item(String::from(name), ScopeItem::Sym(sym));
    }

    pub(crate) fn bind_pattern(
        &mut self,
        pat: &BindingPattern,
        ty: TypeId,
        is_const: bool,
        loc: super::super::error::Loc,
    ) -> HareResult<HirBindDest> {
        match pat {
            BindingPattern::Single(None) => Ok(HirBindDest::Discard),
            BindingPattern::Single(Some(name)) => {
                let lid = self.alloc_local(name.clone(), ty, is_const, Some(loc));
                self.bind_local_item(name.clone(), ScopeItem::Local(lid));
                Ok(HirBindDest::Local(lid))
            }
            BindingPattern::Tuple(names) => {
                if !names.iter().any(Option::is_some) {
                    return self.err(loc, "tuple unpacking must bind at least one variable");
                }
                let TyKind::Tuple(elems) = self.types.get(self.types.dealias(ty)).kind.clone()
                else {
                    return self.err(loc, "cannot unpack non-tuple value");
                };
                if elems.len() != names.len() {
                    return self.err(loc, "tuple unpacking arity mismatch");
                }
                let mut slots = Vec::with_capacity(names.len());
                for (name_opt, elem) in names.iter().zip(&elems) {
                    if let Some(name) = name_opt {
                        let lid = self.alloc_local(name.clone(), elem.ty, is_const, Some(loc));
                        self.bind_local_item(name.clone(), ScopeItem::Local(lid));
                        slots.push((elem.offset, Some(lid)));
                    } else {
                        slots.push((elem.offset, None));
                    }
                }
                Ok(HirBindDest::Tuple(slots))
            }
        }
    }

    /// True if `expr` directly names immutable (`const`) storage rather than
    /// a mutable binding or indirection through a pointer/slice.
    pub(crate) fn is_const_lvalue(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::LocalRef(lid) => self.cur_locals[lid.0 as usize].is_const,
            HirExprKind::GlobalRef(sid) => matches!(
                self.symbols[sid.0 as usize].kind,
                SymKind::Global { is_const: true, .. }
            ),
            HirExprKind::Field { obj, .. } | HirExprKind::TupleIndex { obj, .. } => {
                let obj_ty = self.types.dealias(obj.ty);
                if matches!(self.types.get(obj_ty).kind, TyKind::Pointer { .. }) {
                    false
                } else {
                    self.is_const_lvalue(obj)
                }
            }
            HirExprKind::Index { obj, .. } | HirExprKind::Slice { obj, .. } => {
                let obj_ty = self.types.dealias(obj.ty);
                if matches!(self.types.get(obj_ty).kind, TyKind::Array { .. }) {
                    self.is_const_lvalue(obj)
                } else {
                    false
                }
            }
            HirExprKind::Unary {
                op: ast::UnOp::Deref,
                ..
            } => false,
            _ => false,
        }
    }

    pub(crate) fn check_assign(
        &mut self,
        loc: super::super::error::Loc,
        op: Option<BinOp>,
        target: Option<&ast::Expr>,
        value: &ast::Expr,
    ) -> HareResult<HirExpr> {
        let Some(targ_ast) = target else {
            let hval = self.check_expr(value, None)?;
            return Ok(HirExpr {
                loc,
                ty: TypeId::VOID,
                kind: HirExprKind::Assign {
                    op: None,
                    target: None,
                    value: Box::new(hval),
                },
            });
        };
        let htarg = self.check_expr(targ_ast, None)?;
        let is_lvalue = matches!(
            htarg.kind,
            HirExprKind::LocalRef(_)
                | HirExprKind::GlobalRef(_)
                | HirExprKind::Field { .. }
                | HirExprKind::TupleIndex { .. }
                | HirExprKind::Index { .. }
                | HirExprKind::Slice { .. }
                | HirExprKind::Unary {
                    op: ast::UnOp::Deref,
                    ..
                }
        );
        if !is_lvalue {
            return self.err(targ_ast.loc, "cannot assign to non-lvalue expression");
        }
        if self.types.size_of(htarg.ty) == SIZE_UNDEFINED {
            return self.err(targ_ast.loc, "cannot assign to object with undefined size");
        }
        if self.opts.strict_const && self.is_const_lvalue(&htarg) {
            return self.err(targ_ast.loc, "cannot assign to const object");
        }
        let mut hval = self.check_expr(value, Some(htarg.ty))?;
        if let Some(bop) = op {
            if matches!(htarg.kind, HirExprKind::Slice { .. }) {
                return self.err(loc, "cannot use compound assignment on slice");
            }
            // `e1 op= e2` is `e1 = e1 op e2`, `e2` assignable to `e1` (6.7.47).
            if !self.types.arith_applies(bop, htarg.ty) {
                return self.err(
                    loc,
                    format!(
                        "invalid type '{}' for compound assignment",
                        self.types.format_type(htarg.ty)
                    ),
                );
            }
            self.coerce_in_place(&mut hval, htarg.ty)?;
        } else {
            // Preserve expandable array literal `[v...]` when slice-assigning (`s[..] = [0.0...]`)
            // so lowering fills `0..len(s)` instead of coercing to a 1-element slice.
            let keep_expandable_for_slice = matches!(
                self.types.get(self.types.dealias(htarg.ty)).kind,
                TyKind::Slice(_)
            ) && matches!(
                self.types.get(self.types.dealias(hval.ty)).kind,
                TyKind::Array {
                    kind: ArrayKind::Expandable(_),
                    ..
                }
            ) && self.types.is_assignable(htarg.ty, hval.ty);
            if !keep_expandable_for_slice {
                self.coerce_in_place(&mut hval, htarg.ty)?;
            }
        }
        Ok(HirExpr {
            loc,
            ty: TypeId::VOID,
            kind: HirExprKind::Assign {
                op,
                target: Some(Box::new(htarg)),
                value: Box::new(hval),
            },
        })
    }

    fn finish_if_else(
        &mut self,
        loc: super::super::error::Loc,
        hthen: &mut HirExpr,
        else_br: Option<&ast::Expr>,
        hint: Option<TypeId>,
    ) -> HareResult<(TypeId, Option<Box<HirExpr>>)> {
        let mut he = match else_br {
            Some(e) => self.check_expr(e, hint)?,
            None => HirExpr {
                loc,
                ty: TypeId::VOID,
                kind: HirExprKind::Const(ConstVal::Void),
            },
        };
        let ty = self.merge_result_types(&[hthen.ty, he.ty], hint, loc)?;
        self.coerce_branch(hthen, ty, hint)?;
        self.coerce_branch(&mut he, ty, hint)?;
        let implicit = else_br.is_none() && self.types.dealias(ty) == TypeId::VOID;
        Ok((ty, (!implicit).then(|| Box::new(he))))
    }

    pub(crate) fn check_if(
        &mut self,
        loc: super::super::error::Loc,
        cond: &ast::Expr,
        then_br: &ast::Expr,
        else_br: Option<&ast::Expr>,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let hcond = self.check_expr(cond, Some(TypeId::BOOL))?;
        if self.types.dealias(hcond.ty) != TypeId::BOOL {
            return self.err(cond.loc, "if condition must be bool");
        }
        let mut hthen = self.check_expr(then_br, hint)?;
        let (ty, helse) = self.finish_if_else(loc, &mut hthen, else_br, hint)?;
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::If {
                cond: Box::new(hcond),
                then_br: Box::new(hthen),
                else_br: helse,
            },
        })
    }

    pub(crate) fn check_if_let(
        &mut self,
        loc: super::super::error::Loc,
        binding: &ast::Expr,
        then_br: &ast::Expr,
        else_br: Option<&ast::Expr>,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let ast::ExprKind::Binding { kind, items, .. } = &binding.kind else {
            return self.err(loc, "expected binding in if (let ...)");
        };
        if items.len() != 1 {
            return self.err(loc, "if (let ...) accepts a single binding");
        }
        let it = &items[0];
        let BindingPattern::Single(name_opt) = &it.pattern else {
            return self.err(it.loc, "if (let ...) requires a single binding");
        };
        let Some(ref ty_ast) = it.ty else {
            return self.err(it.loc, "if (let ...) requires a type annotation");
        };
        let target_ty = self.resolve_type(ty_ast)?;
        let hinit = self.check_expr(&it.init, None)?;
        if !self.is_valid_type_test(hinit.ty, target_ty) {
            return self.err(
                it.loc,
                format!(
                    "type '{}' is not a valid match target for '{}'",
                    self.types.format_type(target_ty),
                    self.types.format_type(hinit.ty)
                ),
            );
        }
        if name_opt.is_some() && self.types.dealias(target_ty) == TypeId::NULL {
            return self.err(it.loc, "null is not a valid type for a binding");
        }
        let is_const = *kind == BindingKind::Const;

        self.push_scope(ControlScopeKind::Lexical, None);
        self.scope_ends.push(end_line(then_br));
        let lid = if let Some(name) = name_opt {
            let id = self.alloc_local(name.clone(), target_ty, is_const, Some(it.loc));
            self.bind_local_item(name.clone(), ScopeItem::Local(id));
            Some(id)
        } else {
            None
        };
        let hthen_res = self.check_expr(then_br, hint);
        self.scope_ends.pop();
        self.pop_scope();
        let mut hthen = hthen_res?;

        let (ty, helse) = self.finish_if_else(loc, &mut hthen, else_br, hint)?;
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::IfLet {
                local: lid,
                expected_ty: target_ty,
                tag: self.types.test_path(hinit.ty, target_ty),
                init: Box::new(hinit),
                then_br: Box::new(hthen),
                else_br: helse,
            },
        })
    }

    /// The paths in an iterator's `source` value to its `done` member and to `elem`.
    fn iterator_paths(&self, source: TypeId, elem: TypeId) -> (Option<TagPath>, Option<TagPath>) {
        let TyKind::Tagged(ms) = &self.types.get(self.types.dealias(source)).kind else {
            return (None, None);
        };
        let done = ms
            .iter()
            .copied()
            .find(|&m| self.types.dealias(m) == TypeId::DONE);
        let done = done.and_then(|d| self.types.tag_path(source, d));
        (done, self.types.tag_path(source, elem))
    }

    fn deref_collection_ty(
        &self,
        mut ty: TypeId,
        loc: super::super::error::Loc,
    ) -> HareResult<TypeId> {
        let mut seen = alloc::collections::BTreeSet::new();
        loop {
            let d = self.types.dealias(ty);
            if let TyKind::Pointer { nullable, referent } = self.types.get(d).kind {
                if nullable {
                    return self.err(loc, "cannot automatically dereference nullable pointer");
                }
                if !seen.insert(d) {
                    return self.err(loc, "cyclic pointer type in auto-dereference");
                }
                ty = referent;
            } else {
                return Ok(d);
            }
        }
    }

    pub(crate) fn check_for(
        &mut self,
        expr: &ast::Expr,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let loc = expr.loc;
        let ast::ExprKind::For {
            kind,
            label,
            bindings,
            cond,
            afterthought,
            body,
            else_br,
        } = &expr.kind
        else {
            unreachable!()
        };
        let kind = *kind;
        let label = label.as_deref();
        let bindings = bindings.as_deref();
        let cond = cond.as_deref();
        let afterthought = afterthought.as_deref();
        let else_br = else_br.as_deref();
        let scope_id =
            self.push_scope_with_hint(ControlScopeKind::Loop, label.map(String::from), hint);
        self.scope_ends.push(end_line(body));
        let mut hbind = None;
        let mut hcond = None;
        let mut hafter = None;
        let mut iter_target = None;

        let mut pushed_iter_slice = false;
        match kind {
            ForKind::Accumulator => {
                if let Some(b) = bindings {
                    hbind = Some(Box::new(self.check_expr(b, None)?));
                }
                if let Some(c) = cond {
                    let hc = self.check_expr(c, Some(TypeId::BOOL))?;
                    if self.types.dealias(hc.ty) != TypeId::BOOL {
                        return self.err(c.loc, "for condition must be bool");
                    }
                    hcond = Some(Box::new(hc));
                }
                if let Some(a) = afterthought {
                    hafter = Some(Box::new(self.check_expr(a, None)?));
                }
            }
            ForKind::EachValue | ForKind::EachPointer | ForKind::EachIterator => {
                let Some(ast::Expr {
                    kind:
                        ast::ExprKind::Binding {
                            kind: bkind, items, ..
                        },
                    ..
                }) = bindings
                else {
                    return self.err(loc, "expected binding in for-each loop");
                };
                let it = &items[0];
                let explicit_ty = match &it.ty {
                    Some(t) => Some((t.loc, self.resolve_type(t)?)),
                    None => None,
                };
                let init_hint = explicit_ty.and_then(|(_, rty)| match kind {
                    ForKind::EachValue => Some(self.types.mk_array(rty, ArrayKind::Unbounded)),
                    ForKind::EachPointer => match self.types.get(self.types.dealias(rty)).kind {
                        TyKind::Pointer { referent, .. } => {
                            Some(self.types.mk_array(referent, ArrayKind::Unbounded))
                        }
                        _ => None,
                    },
                    ForKind::EachIterator => {
                        let mut members = Vec::new();
                        if let TyKind::Tagged(ref ms) = self.types.get(self.types.dealias(rty)).kind
                        {
                            members.extend_from_slice(ms);
                        } else {
                            members.push(rty);
                        }
                        members.push(TypeId::DONE);
                        Some(self.types.mk_tagged(members))
                    }
                    ForKind::Accumulator => None,
                });
                let hsrc = self.check_expr(&it.init, init_hint)?;
                let elem_ty = match kind {
                    ForKind::EachValue | ForKind::EachPointer => {
                        let cty = self.deref_collection_ty(hsrc.ty, it.loc)?;
                        let base_elem = match self.types.get(cty).kind {
                            TyKind::Slice(e) => {
                                if let Some(sref) = Self::iter_subject_of(&hsrc) {
                                    self.active_iter_slices.push(sref);
                                    pushed_iter_slice = true;
                                }
                                e
                            }
                            TyKind::Array {
                                elem,
                                kind: ArrayKind::Bounded(_) | ArrayKind::Expandable(_),
                            } => elem,
                            _ => {
                                return self
                                    .err(it.loc, "for-each requires bounded array or slice");
                            }
                        };
                        if kind == ForKind::EachPointer {
                            if self.opts.strict_const
                                && matches!(self.types.get(cty).kind, TyKind::Array { .. })
                                && self.is_const_lvalue(&hsrc)
                            {
                                return self.err(
                                    it.loc,
                                    "cannot take mutable element pointer from const array",
                                );
                            }
                            self.types.mk_pointer(base_elem, false)
                        } else {
                            base_elem
                        }
                    }
                    ForKind::EachIterator => {
                        let TyKind::Tagged(ref ms) =
                            self.types.get(self.types.dealias(hsrc.ty)).kind
                        else {
                            return self
                                .err(it.loc, "for => iterator must return tagged union with done");
                        };
                        let done_count = ms
                            .iter()
                            .filter(|&&m| self.types.dealias(m) == TypeId::DONE)
                            .count();
                        if done_count == 0 {
                            return self
                                .err(it.loc, "for => iterator tagged union must include done");
                        }
                        if done_count > 1 {
                            return self.err(
                                it.loc,
                                "for => iterator tagged union must not contain multiple done types",
                            );
                        }
                        let rem: Vec<TypeId> = ms
                            .iter()
                            .copied()
                            .filter(|&m| self.types.dealias(m) != TypeId::DONE)
                            .collect();
                        match rem.len() {
                            0 => TypeId::NEVER,
                            1 => rem[0],
                            _ => self.types.mk_tagged(rem),
                        }
                    }
                    ForKind::Accumulator => unreachable!(),
                };
                let bind_ty = match explicit_ty {
                    Some((tloc, resolved)) => {
                        if !self.types.is_assignable(resolved, elem_ty) {
                            return self.err(
                                tloc,
                                format!(
                                    "for-each element type '{}' is not assignable to '{}'",
                                    self.types.format_type(elem_ty),
                                    self.types.format_type(resolved)
                                ),
                            );
                        }
                        resolved
                    }
                    None => elem_ty,
                };
                let mut dest =
                    self.bind_pattern(&it.pattern, bind_ty, *bkind == BindingKind::Const, it.loc)?;
                // A declared type other than the element's binds it to a local, converted.
                let mut bind = None;
                if self.types.dealias(bind_ty) != self.types.dealias(elem_ty) {
                    let lid = self.alloc_local(String::new(), elem_ty, false, None);
                    let mut init = HirExpr {
                        loc: it.loc,
                        ty: elem_ty,
                        kind: HirExprKind::LocalRef(lid),
                    };
                    self.coerce_in_place(&mut init, bind_ty)?;
                    let dest = core::mem::replace(&mut dest, HirBindDest::Local(lid));
                    bind = Some(Box::new(HirExpr {
                        loc: it.loc,
                        ty: TypeId::VOID,
                        kind: HirExprKind::Binding(alloc::vec![HirBinding { dest, init }]),
                    }));
                }
                let (done_tag, elem_tag) = match kind {
                    ForKind::EachIterator => self.iterator_paths(hsrc.ty, elem_ty),
                    _ => (None, None),
                };
                iter_target = Some(HirIterTarget {
                    dest,
                    elem_ty,
                    source: Box::new(hsrc),
                    bind,
                    done_tag,
                    elem_tag,
                });
            }
        }

        let body_res = self.check_expr(body, None);
        if pushed_iter_slice {
            self.active_iter_slices.pop();
        }
        let hbody = body_res?;
        if self.type_contains_error(hbody.ty) {
            return self.err(body.loc, "unhandled error expression in loop body");
        }
        self.scope_ends.pop();
        let sc = self.pop_scope();
        let helse = match else_br {
            Some(e) => Some(Box::new(self.check_expr(e, hint)?)),
            None => None,
        };
        let mut rtypes = sc.result_types;
        // A condition that evaluates to true makes the loop never end; it is dropped.
        let is_infinite = kind == ForKind::Accumulator
            && match &hcond {
                None => true,
                Some(c) => matches!(self.eval_const(c), Ok(ConstVal::Bool(true))),
            };
        let hcond = hcond.filter(|_| !is_infinite);
        if !is_infinite {
            if let Some(ref he) = helse {
                rtypes.push(he.ty);
            } else {
                rtypes.push(TypeId::VOID);
            }
        }
        let ty = if !rtypes.is_empty() {
            self.merge_result_types(&rtypes, hint, loc)?
        } else if is_infinite {
            TypeId::NEVER
        } else {
            TypeId::VOID
        };
        // A loop that may end has the value of its else branch, void if absent.
        let mut helse = helse;
        if !is_infinite && self.types.dealias(ty) != TypeId::VOID {
            helse = Some(Box::new(match helse {
                Some(mut he) => {
                    self.coerce_branch(&mut he, ty, hint)?;
                    *he
                }
                None => self.void_as(loc, ty)?,
            }));
        }
        let mut lp = HirExpr {
            loc,
            ty,
            kind: HirExprKind::For {
                scope: scope_id,
                kind,
                bindings: hbind,
                cond: hcond,
                afterthought: hafter,
                body: Box::new(hbody),
                else_br: helse,
                iter_target,
            },
        };
        self.coerce_yields(&mut lp, scope_id, ty, hint)?;
        Ok(lp)
    }

    pub(crate) fn check_switch(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        value: &ast::Expr,
        cases: &[SwitchCase],
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let mut hval = self.check_expr(value, None)?;
        self.lower_flexible_expr(&mut hval);
        let vd = self.types.dealias(hval.ty);
        if !self.types.is_integer(vd)
            && !self.types.is_enum(vd)
            && !matches!(
                self.types.get(vd).kind,
                TyKind::Prim(ast::PrimType::Bool | ast::PrimType::Rune | ast::PrimType::Str)
            )
        {
            return self.err(
                value.loc,
                format!(
                    "cannot switch on type '{}'",
                    self.types.format_type(hval.ty)
                ),
            );
        }
        let scope_id =
            self.push_scope_with_hint(ControlScopeKind::Switch, label.map(String::from), hint);
        let mut hcases = Vec::with_capacity(cases.len());
        let mut case_tys = Vec::new();
        let mut has_default = false;
        let mut seen_ints = alloc::collections::BTreeSet::<i128>::new();
        let mut seen_bools = [false; 2];
        let mut seen_strs = alloc::collections::BTreeSet::<Vec<u8>>::new();
        for c in cases {
            if c.options.is_empty() {
                if has_default {
                    return self.err(c.loc, "duplicate default case in switch");
                }
                has_default = true;
            }
            let mut opts = Vec::with_capacity(c.options.len());
            for o in &c.options {
                let mut ho = self.check_expr(o, Some(hval.ty))?;
                self.coerce_in_place(&mut ho, hval.ty)?;
                let cv = self.eval_const(&ho)?;
                match &cv {
                    ConstVal::Bool(b) => {
                        let idx = usize::from(*b);
                        if seen_bools[idx] {
                            return self.err(o.loc, "duplicate case value in switch");
                        }
                        seen_bools[idx] = true;
                    }
                    ConstVal::Str(bytes) => {
                        if !seen_strs.insert(bytes.clone()) {
                            return self.err(o.loc, "duplicate case value in switch");
                        }
                    }
                    _ => {
                        let Some(iv) = super::const_to_i128(&cv) else {
                            return self.internal_err(o.loc, "switch case value not scalar");
                        };
                        if !seen_ints.insert(iv) {
                            return self.err(o.loc, "duplicate case value in switch");
                        }
                    }
                }
                opts.push(cv);
            }
            let body = self.check_block(c.loc, None, &c.body, None, hint)?;
            case_tys.push(body.ty);
            hcases.push(HirSwitchCase {
                options: opts,
                body,
            });
        }
        if !has_default {
            let exhaustive = match &self.types.get(vd).kind {
                TyKind::Prim(ast::PrimType::Bool) => seen_bools[0] && seen_bools[1],
                TyKind::Enum { variants, .. } => variants.values().all(|v| seen_ints.contains(v)),
                _ if self.types.is_integer(vd) => self
                    .types
                    .int_bounds(vd)
                    .is_some_and(|(lo, hi)| (seen_ints.len() as i128) == hi - lo + 1),
                _ => false,
            };
            if !exhaustive {
                return self.err(loc, "switch expression is not exhaustive");
            }
        }
        let sc = self.pop_scope();
        let mut all_tys = sc.result_types;
        all_tys.extend(case_tys);
        let ty = self.merge_result_types(&all_tys, hint, loc)?;
        for c in &mut hcases {
            self.coerce_branch(&mut c.body, ty, hint)?;
        }
        let mut sw = HirExpr {
            loc,
            ty,
            kind: HirExprKind::Switch {
                scope: scope_id,
                value: Box::new(hval),
                cases: hcases,
            },
        };
        self.coerce_yields(&mut sw, scope_id, ty, hint)?;
        Ok(sw)
    }

    pub(crate) fn check_match(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        value: &ast::Expr,
        cases: &[MatchCase],
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let hval = self.check_expr(value, None)?;
        let vd = self.types.dealias(hval.ty);
        let valid_match = match self.types.get(vd).kind {
            TyKind::Tagged(_) | TyKind::Pointer { nullable: true, .. } => true,
            TyKind::Pointer {
                nullable: false,
                referent,
            } => matches!(
                self.types.get(self.types.dealias(referent)).kind,
                TyKind::Tagged(_)
            ),
            _ => false,
        };
        if !valid_match {
            return self.err(loc, "match requires a tagged union or nullable pointer");
        }
        let scope_id =
            self.push_scope_with_hint(ControlScopeKind::Match, label.map(String::from), hint);
        let mut hcases = Vec::with_capacity(cases.len());
        let mut case_tys = Vec::new();
        let mut has_default = false;
        let mut seen_case_tys = alloc::collections::BTreeSet::<TypeId>::new();
        for c in cases {
            let cty = match &c.ty {
                Some(t) => {
                    let resolved = self.resolve_type(t)?;
                    if !self.is_valid_type_test(hval.ty, resolved) {
                        return self.err(
                            t.loc,
                            format!(
                                "invalid match case type '{}' for '{}'",
                                self.types.format_type(resolved),
                                self.types.format_type(hval.ty)
                            ),
                        );
                    }
                    if !seen_case_tys.insert(resolved) {
                        return self.err(t.loc, "duplicate match case type");
                    }
                    Some(resolved)
                }
                None => {
                    if has_default {
                        return self.err(c.loc, "duplicate default case in match");
                    }
                    has_default = true;
                    None
                }
            };
            let local_bind = match (&c.name, cty) {
                (Some(n), Some(t)) => {
                    if self.types.dealias(t) == TypeId::NULL {
                        return self.err(c.loc, "null is not a valid type for a binding");
                    }
                    Some((n.as_str(), t))
                }
                _ => None,
            };
            let next_lid = super::super::hir::LocalId(self.cur_locals.len() as u32);
            let local = local_bind.map(|_| next_lid);
            let body = self.check_block(c.loc, None, &c.body, local_bind, hint)?;
            case_tys.push(body.ty);
            hcases.push(HirMatchCase {
                local,
                ty: cty,
                tag: cty.and_then(|t| self.types.test_path(hval.ty, t)),
                body,
            });
        }
        let sc = self.pop_scope();
        let case_types: Vec<TypeId> = seen_case_tys.into_iter().collect();
        let code = crate::diag::Code::MATCH_NOT_EXHAUSTIVE;
        if !has_default
            && self.diag.may_emit(code)
            && let Some(missing) = self.match_uncovered(hval.ty, &case_types)
        {
            let text = format!(
                "match expression is not exhaustive: no case for '{}'",
                self.types.format_type(missing)
            );
            let file = self.source_files.get(loc.file).cloned().unwrap_or_default();
            let at = crate::diag::Loc::new(file, loc.line);
            self.diag.emit(code, Some(at), text);
        }
        let mut all_tys = sc.result_types;
        all_tys.extend(case_tys);
        let ty = self.merge_result_types(&all_tys, hint, loc)?;
        for c in &mut hcases {
            self.coerce_branch(&mut c.body, ty, hint)?;
        }
        let mut m = HirExpr {
            loc,
            ty,
            kind: HirExprKind::Match {
                scope: scope_id,
                value: Box::new(hval),
                cases: hcases,
            },
        };
        self.coerce_yields(&mut m, scope_id, ty, hint)?;
        Ok(m)
    }

    /// The first type of the matching expression's type `ty` that none of
    /// `cases` selects: a tagged union member, `null`, or the non-null pointer.
    fn match_uncovered(&mut self, ty: TypeId, cases: &[TypeId]) -> Option<TypeId> {
        let TyKind::Pointer { nullable, referent } = self.types.get(self.types.dealias(ty)).kind
        else {
            return self.types.tagged_uncovered(ty, cases);
        };
        let is_null = |t| self.types.dealias(t) == TypeId::NULL;
        if nullable && !cases.iter().any(|&c| is_null(c)) {
            return Some(TypeId::NULL);
        }
        let wants: Vec<TypeId> = (cases.iter().filter(|&&c| !is_null(c)))
            .map(|&c| self.types.pointer_case_referent(c))
            .collect();
        let TyKind::Tagged(_) = self.types.get(self.types.dealias(referent)).kind else {
            return wants
                .is_empty()
                .then(|| self.types.mk_pointer(referent, false));
        };
        let missing = self.types.tagged_uncovered(referent, &wants)?;
        if self.types.size_of(missing) == 0 {
            return Some(missing);
        }
        Some(self.types.mk_pointer(missing, false))
    }

    pub(crate) fn check_break_or_yield(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        value: Option<&ast::Expr>,
        is_break: bool,
    ) -> HareResult<HirExpr> {
        let idx = self.find_control_scope(label, is_break, loc)?;
        let target = self.scopes[idx].id;
        let scope_hint = self.scopes[idx].hint;
        let hval = match value {
            Some(v) => {
                // The hint types the value; the scope's result type converts it (6.7.50.2).
                let hv = self.check_expr(v, scope_hint)?;
                self.scopes[idx].result_types.push(hv.ty);
                self.scopes[idx].has_yield_or_break_val = true;
                Some(Box::new(hv))
            }
            None => {
                self.scopes[idx].result_types.push(TypeId::VOID);
                if !is_break {
                    self.scopes[idx].has_yield_or_break_val = true;
                }
                None
            }
        };
        let kind = if is_break {
            HirExprKind::Break {
                target,
                value: hval,
            }
        } else {
            HirExprKind::Yield {
                target,
                value: hval,
            }
        };
        Ok(HirExpr {
            loc,
            ty: TypeId::NEVER,
            kind,
        })
    }

    pub(crate) fn check_continue(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
    ) -> HareResult<HirExpr> {
        let idx = self.find_control_scope(label, true, loc)?;
        let target = self.scopes[idx].id;
        Ok(HirExpr {
            loc,
            ty: TypeId::NEVER,
            kind: HirExprKind::Continue { target },
        })
    }

    pub(crate) fn check_return(
        &mut self,
        loc: super::super::error::Loc,
        value: Option<&ast::Expr>,
    ) -> HareResult<HirExpr> {
        if self
            .scopes
            .iter()
            .any(|s| s.kind == ControlScopeKind::Defer)
        {
            return self.err(loc, "cannot return from defer expression");
        }
        let hval = match value {
            Some(v) => {
                let mut hv = self.check_expr(v, Some(self.cur_ret_ty))?;
                self.coerce_in_place(&mut hv, self.cur_ret_ty)?;
                Some(Box::new(hv))
            }
            None => {
                if self.types.dealias(self.cur_ret_ty) != TypeId::VOID
                    && !self.types.is_assignable(self.cur_ret_ty, TypeId::VOID)
                {
                    return self.err(loc, "bare return in function returning non-void type");
                }
                if self.types.dealias(self.cur_ret_ty) != TypeId::VOID {
                    let mut v = HirExpr {
                        loc,
                        ty: TypeId::VOID,
                        kind: HirExprKind::Const(ConstVal::Void),
                    };
                    self.coerce_in_place(&mut v, self.cur_ret_ty)?;
                    Some(Box::new(v))
                } else {
                    None
                }
            }
        };
        Ok(HirExpr {
            loc,
            ty: TypeId::NEVER,
            kind: HirExprKind::Return { value: hval },
        })
    }

    pub(crate) fn check_defer(
        &mut self,
        loc: super::super::error::Loc,
        inner: &ast::Expr,
    ) -> HareResult<HirExpr> {
        self.push_scope(ControlScopeKind::Defer, None);
        let hinner = self.check_expr(inner, None);
        self.pop_scope();
        let hinner = hinner?;
        if self.type_contains_error(hinner.ty) {
            return self.err(inner.loc, "unhandled error expression in defer");
        }
        Ok(HirExpr {
            loc,
            ty: TypeId::VOID,
            kind: HirExprKind::Defer(Box::new(hinner)),
        })
    }

    pub(crate) fn check_assert_expr(
        &mut self,
        loc: super::super::error::Loc,
        cond: Option<&ast::Expr>,
        message: Option<&ast::Expr>,
        is_static: bool,
    ) -> HareResult<HirExpr> {
        if is_static {
            self.check_static_assert(loc, cond, message)?;
            return Ok(HirExpr {
                loc,
                ty: TypeId::VOID,
                kind: HirExprKind::Const(ConstVal::Void),
            });
        }

        let hcond = match cond {
            Some(c) => {
                let hc = self.check_expr(c, Some(TypeId::BOOL))?;
                if self.types.dealias(hc.ty) != TypeId::BOOL {
                    return self.err(c.loc, "assert condition must be bool");
                }
                Some(Box::new(hc))
            }
            None => None,
        };
        let hmsg = match message {
            Some(m) => {
                let mut hm = self.check_expr(m, Some(TypeId::STR))?;
                self.coerce_in_place(&mut hm, TypeId::STR)?;
                Some(Box::new(hm))
            }
            None => None,
        };
        let ty = if hcond.is_none() {
            TypeId::NEVER
        } else {
            TypeId::VOID
        };
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::Assert {
                cond: hcond,
                message: hmsg,
                fixed: FixedAbort::AnonAssertionFailed,
            },
        })
    }

    fn find_control_scope(
        &self,
        label: Option<&str>,
        loops_only: bool,
        loc: super::super::error::Loc,
    ) -> HareResult<usize> {
        for (i, sc) in self.scopes.iter().enumerate().rev() {
            if sc.kind == ControlScopeKind::Func {
                break;
            }
            if sc.kind == ControlScopeKind::Defer {
                return self.err(loc, "cannot transfer control out of defer expression");
            }
            if let Some(lbl) = label {
                if sc.label.as_deref() == Some(lbl) {
                    if loops_only && sc.kind != ControlScopeKind::Loop {
                        return self.err(loc, format!("label ':{lbl}' does not name a loop"));
                    }
                    if !loops_only && sc.kind == ControlScopeKind::Loop {
                        return self.err(loc, format!("cannot yield to loop label ':{lbl}'"));
                    }
                    return Ok(i);
                }
            } else if loops_only {
                if sc.kind == ControlScopeKind::Loop {
                    return Ok(i);
                }
            } else if !matches!(sc.kind, ControlScopeKind::Loop | ControlScopeKind::Lexical) {
                return Ok(i);
            }
        }
        self.err(loc, "no matching enclosing scope for break/continue/yield")
    }

    fn merge_result_types(
        &mut self,
        tys: &[TypeId],
        hint: Option<TypeId>,
        loc: super::super::error::Loc,
    ) -> HareResult<TypeId> {
        let live: Vec<TypeId> = tys
            .iter()
            .copied()
            .filter(|&t| t != TypeId::NEVER)
            .collect();
        // never is assignable to the hint, so branches that all end take its type.
        if let Some(h) = hint
            && !tys.is_empty()
            && live.iter().all(|&t| self.types.is_assignable(h, t))
        {
            return Ok(h);
        }
        if live.is_empty() {
            return Ok(TypeId::NEVER);
        }
        // A single type is the result unchanged, a flexible one included (6.10).
        if let [t] = live[..]
            && self.types.is_flexible(t)
        {
            return Ok(t);
        }
        let live: Vec<TypeId> = live.iter().map(|&t| self.hinted_type(t, hint)).collect();
        let Some(reduced) = self.types.reduce_result(&live) else {
            return self.err(loc, "incompatible result types (ambiguous null)");
        };
        if self.types.layout_overflows(reduced) {
            return self.err(loc, "type is too big");
        }
        Ok(reduced)
    }
}

/// The line an expression ends on: a block's closing brace, otherwise the
/// line it starts on.
fn end_line(e: &ast::Expr) -> u32 {
    match &e.kind {
        ast::ExprKind::Compound { end, .. } => end.line,
        _ => e.loc.line,
    }
}
