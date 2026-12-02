use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::ast::{
    self, BinOp, BindingItem, BindingKind, BindingPattern, ForKind, FuncFlags, FuncType, Ident,
    MatchCase, SwitchCase,
};
use super::super::error::HareResult;
use super::super::hir::{
    ConstVal, FixedAbort, HirBindDest, HirBinding, HirExpr, HirExprKind, HirFunc, HirIterTarget,
    HirMatchCase, HirSwitchCase, ScopeId, SymId, SymKind, Symbol,
};
use super::super::types::{ArrayKind, SIZE_UNDEFINED, TyKind, TypeId};
use super::ty::BindingType;
use super::{Checker, ControlScopeKind, ScopeItem};

impl Checker {
    pub(crate) fn check_func_body(
        &mut self,
        sym: SymId,
        flags: FuncFlags,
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
        self.cur_ret_ty = sig.result;
        self.cur_locals.clear();
        self.scopes.clear();
        self.active_iter_slices.clear();
        let root_scope = self.push_scope(ControlScopeKind::Func, None);

        let mut params = Vec::with_capacity(sig.params.len());
        for (i, pinfo) in sig.params.iter().enumerate() {
            let pname = proto
                .params
                .get(i)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| pinfo.name.clone());
            let lid = self.alloc_local(pname.clone(), pinfo.ty, false, true);
            if pname != "_" {
                self.bind_local_item(pname, ScopeItem::Local(lid));
            }
            params.push(lid);
        }

        let mut body = self.check_expr(body_ast, Some(sig.result))?;
        if body.ty != TypeId::NEVER {
            self.coerce_in_place(&mut body, sig.result)?;
        }
        self.pop_scope();
        let locals = core::mem::take(&mut self.cur_locals);
        Ok(HirFunc {
            sym,
            ty: fn_ty,
            flags,
            params,
            locals,
            body,
            root_scope,
        })
    }

    pub(crate) fn check_compound(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        stmts: &[ast::Expr],
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let scope_id =
            self.push_scope_with_hint(ControlScopeKind::Compound, label.map(String::from), hint);
        let mut hstmts = Vec::with_capacity(stmts.len());
        for s in stmts {
            let hs = self.check_expr(s, None)?;
            if self.type_contains_error(hs.ty) {
                return self.err(s.loc, "unhandled error expression");
            }
            hstmts.push(hs);
        }
        let sc = self.pop_scope();
        let ends_never = hstmts.last().is_some_and(|e| e.ty == TypeId::NEVER);
        let ty = if sc.has_yield_or_break_val {
            let mut rtypes = sc.result_types;
            if !ends_never {
                rtypes.push(TypeId::VOID);
            }
            self.merge_result_types(&rtypes, hint, loc)?
        } else if ends_never {
            TypeId::NEVER
        } else {
            TypeId::VOID
        };
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::Compound {
                scope: scope_id,
                stmts: hstmts,
            },
        })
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
            let hint = bty.map(|b| match b {
                BindingType::Concrete(id) => id,
                BindingType::ContextualArray(elem) => {
                    self.types.mk_array(elem, ArrayKind::Unbounded)
                }
            });
            let mut hinit = self.check_expr(&it.init, hint)?;
            let ty = match bty {
                Some(BindingType::Concrete(t)) => {
                    if self.types.size_of(t) == super::super::types::SIZE_UNDEFINED {
                        return self.err(it.loc, "cannot initialize binding of undefined size");
                    }
                    if self.types.dealias(t) == TypeId::NEVER {
                        return self.err(it.loc, "cannot declare binding of type never");
                    }
                    self.coerce_in_place(&mut hinit, t)?;
                    t
                }
                Some(BindingType::ContextualArray(elem)) => {
                    let n = match self.types.get(self.types.dealias(hinit.ty)).kind {
                        TyKind::Array {
                            kind: ArrayKind::Bounded(n),
                            ..
                        } => n,
                        _ => {
                            return self.err(
                                it.loc,
                                "contextual array requires bounded array initializer",
                            );
                        }
                    };
                    let concrete = self.types.mk_array(elem, ArrayKind::Bounded(n));
                    self.coerce_in_place(&mut hinit, concrete)?;
                    concrete
                }
                None => {
                    if matches!(hinit.ty, TypeId::NULL | TypeId::UNDEFINED | TypeId::NEVER) {
                        return self.err(
                            it.init.loc,
                            "cannot infer binding type from null, @undefined, or never",
                        );
                    }
                    if let TyKind::Array {
                        elem,
                        kind: ArrayKind::Bounded(0),
                    } = self.types.get(hinit.ty).kind
                        && elem == TypeId::VOID
                    {
                        return self.err(it.init.loc, "cannot infer type of empty array literal");
                    }
                    if self.types.size_of(hinit.ty) == super::super::types::SIZE_UNDEFINED {
                        return self.err(it.init.loc, "cannot bind value of undefined size");
                    }
                    self.lower_flexible_expr(&mut hinit)
                }
            };

            if is_static {
                let cv = self.eval_const(&hinit)?;
                match &it.pattern {
                    BindingPattern::Single(None) => {}
                    BindingPattern::Single(Some(name)) => {
                        self.anon_counter += 1;
                        let link_name = format!(".static.{}.{}", name, self.anon_counter);
                        let sym = self.alloc_sym(Symbol {
                            id: SymId(0),
                            ident: Ident::single(name.clone()),
                            link_name,
                            exported: false,
                            imported: false,
                            kind: SymKind::Global {
                                ty,
                                is_const,
                                threadlocal: false,
                                defined_here: true,
                                init: Some(cv),
                            },
                        });
                        self.bind_local_item(name.clone(), ScopeItem::Sym(sym));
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
                                self.anon_counter += 1;
                                let link_name = format!(".static.{}.{}", name, self.anon_counter);
                                let sym = self.alloc_sym(Symbol {
                                    id: SymId(0),
                                    ident: Ident::single(name.clone()),
                                    link_name,
                                    exported: false,
                                    imported: false,
                                    kind: SymKind::Global {
                                        ty: ety,
                                        is_const,
                                        threadlocal: false,
                                        defined_here: true,
                                        init: Some(eval),
                                    },
                                });
                                self.bind_local_item(name.clone(), ScopeItem::Sym(sym));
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
                let lid = self.alloc_local(name.clone(), ty, is_const, false);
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
                        let lid = self.alloc_local(name.clone(), elem.ty, is_const, false);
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
            let mut hval = self.check_expr(value, None)?;
            self.lower_flexible_expr(&mut hval);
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
            let td = self.types.dealias(htarg.ty);
            let vd = self.types.dealias(hval.ty);
            let op_ok = if vd == TypeId::NEVER {
                match bop {
                    BinOp::Land | BinOp::Lor | BinOp::Lxor => td == TypeId::BOOL,
                    BinOp::Mod
                    | BinOp::Band
                    | BinOp::Bor
                    | BinOp::Bxor
                    | BinOp::Shl
                    | BinOp::Shr => self.types.is_integer(td),
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => self.types.is_numeric(td),
                    _ => false,
                }
            } else {
                match bop {
                    BinOp::Land | BinOp::Lor | BinOp::Lxor => {
                        td == TypeId::BOOL && vd == TypeId::BOOL
                    }
                    BinOp::Mod
                    | BinOp::Band
                    | BinOp::Bor
                    | BinOp::Bxor
                    | BinOp::Shl
                    | BinOp::Shr => self.types.is_integer(td) && self.types.is_integer(vd),
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                        self.types.is_numeric(td) && self.types.is_numeric(vd)
                    }
                    _ => false,
                }
            };
            if !op_ok {
                return self.err(
                    loc,
                    format!(
                        "invalid operand types '{}' and '{}' for compound assignment",
                        self.types.format_type(htarg.ty),
                        self.types.format_type(hval.ty)
                    ),
                );
            }
            if matches!(bop, BinOp::Shl | BinOp::Shr) {
                self.lower_flexible_expr(&mut hval);
            } else if self.types.promote_numeric(htarg.ty, hval.ty) == Some(htarg.ty) {
                self.promote_operand_in_place(&mut hval, htarg.ty)?;
            } else {
                self.coerce_in_place(&mut hval, htarg.ty)?;
            }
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
        let Some(else_ast) = else_br else {
            let mut void_else = HirExpr {
                loc,
                ty: TypeId::VOID,
                kind: HirExprKind::Const(ConstVal::Void),
            };
            let ty = self.merge_two_types(&mut hthen, &mut void_else, hint, loc)?;
            return Ok(HirExpr {
                loc,
                ty,
                kind: HirExprKind::If {
                    cond: Box::new(hcond),
                    then_br: Box::new(hthen),
                    else_br: None,
                },
            });
        };
        let mut helse = self.check_expr(else_ast, hint)?;
        let ty = self.merge_two_types(&mut hthen, &mut helse, hint, loc)?;
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::If {
                cond: Box::new(hcond),
                then_br: Box::new(hthen),
                else_br: Some(Box::new(helse)),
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
        let is_const = *kind == BindingKind::Const;

        self.push_scope(ControlScopeKind::Compound, None);
        let lid = if let Some(name) = name_opt {
            let id = self.alloc_local(name.clone(), target_ty, is_const, false);
            self.bind_local_item(name.clone(), ScopeItem::Local(id));
            Some(id)
        } else {
            None
        };
        let mut hthen = self.check_expr(then_br, hint)?;
        self.pop_scope();

        let (ty, helse) = if let Some(else_ast) = else_br {
            let mut he = self.check_expr(else_ast, hint)?;
            let t = self.merge_two_types(&mut hthen, &mut he, hint, loc)?;
            (t, Some(Box::new(he)))
        } else {
            let mut void_else = HirExpr {
                loc,
                ty: TypeId::VOID,
                kind: HirExprKind::Const(ConstVal::Void),
            };
            let t = self.merge_two_types(&mut hthen, &mut void_else, hint, loc)?;
            (t, None)
        };
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::IfLet {
                local: lid,
                expected_ty: target_ty,
                init: Box::new(hinit),
                then_br: Box::new(hthen),
                else_br: helse,
            },
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_for(
        &mut self,
        loc: super::super::error::Loc,
        kind: ForKind,
        label: Option<&str>,
        bindings: Option<&ast::Expr>,
        cond: Option<&ast::Expr>,
        afterthought: Option<&ast::Expr>,
        body: &ast::Expr,
        else_br: Option<&ast::Expr>,
        hint: Option<TypeId>,
    ) -> HareResult<HirExpr> {
        let scope_id =
            self.push_scope_with_hint(ControlScopeKind::Loop, label.map(String::from), hint);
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
                let hsrc = self.check_expr(&it.init, None)?;
                let elem_ty = match kind {
                    ForKind::EachValue | ForKind::EachPointer => {
                        let (hsrc_d, auto_d) = self.auto_deref(hsrc.clone(), it.loc)?;
                        let cty = if auto_d {
                            match self.types.get(self.types.dealias(hsrc_d.ty)).kind {
                                TyKind::Pointer { referent, .. } => referent,
                                _ => unreachable!(),
                            }
                        } else {
                            hsrc_d.ty
                        };
                        let base_elem = match self.types.get(self.types.dealias(cty)).kind {
                            TyKind::Slice(e) => {
                                if let Some(sref) = Self::slice_ref_of(&hsrc) {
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
                let bind_ty = match &it.ty {
                    Some(t) => self.resolve_type(t)?,
                    None => elem_ty,
                };
                let dest =
                    self.bind_pattern(&it.pattern, bind_ty, *bkind == BindingKind::Const, it.loc)?;
                iter_target = Some(HirIterTarget {
                    dest,
                    source: Box::new(hsrc),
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
        let sc = self.pop_scope();
        let helse = match else_br {
            Some(e) => Some(Box::new(self.check_expr(e, hint)?)),
            None => None,
        };
        let mut rtypes = sc.result_types;
        let is_infinite = kind == ForKind::Accumulator
            && match &hcond {
                None => true,
                Some(c) => matches!(c.kind, HirExprKind::Const(ConstVal::Bool(true))),
            };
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
        Ok(HirExpr {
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
        })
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
                    | TyKind::Pointer { .. }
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
                        if let Some(iv) = super::const_to_i128(&cv)
                            && !seen_ints.insert(iv)
                        {
                            return self.err(o.loc, "duplicate case value in switch");
                        }
                    }
                }
                opts.push(cv);
            }
            let cscope = self.push_scope_with_hint(ControlScopeKind::Compound, None, hint);
            let mut body_stmts = Vec::with_capacity(c.body.len());
            for s in &c.body {
                let hs = self.check_expr(s, None)?;
                if self.type_contains_error(hs.ty) {
                    return self.err(s.loc, "unhandled error expression");
                }
                body_stmts.push(hs);
            }
            let csc = self.pop_scope();
            let bty = if csc.has_yield_or_break_val {
                self.merge_result_types(&csc.result_types, hint, c.loc)?
            } else if body_stmts.last().is_some_and(|e| e.ty == TypeId::NEVER) {
                TypeId::NEVER
            } else {
                TypeId::VOID
            };
            case_tys.push(bty);
            hcases.push(HirSwitchCase {
                options: opts,
                body: HirExpr {
                    loc: c.loc,
                    ty: bty,
                    kind: HirExprKind::Compound {
                        scope: cscope,
                        stmts: body_stmts,
                    },
                },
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
        if all_tys.is_empty() {
            all_tys = case_tys;
        }
        let ty = self.merge_result_types(&all_tys, hint, loc)?;
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::Switch {
                scope: scope_id,
                value: Box::new(hval),
                cases: hcases,
            },
        })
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
                    Some(resolved)
                }
                None => None,
            };
            let cscope = self.push_scope_with_hint(ControlScopeKind::Compound, None, hint);
            let local = match (&c.name, cty) {
                (Some(n), Some(t)) => {
                    let lid = self.alloc_local(n.clone(), t, false, false);
                    self.bind_local_item(n.clone(), ScopeItem::Local(lid));
                    Some(lid)
                }
                _ => None,
            };
            let mut body_stmts = Vec::with_capacity(c.body.len());
            for s in &c.body {
                let hs = self.check_expr(s, None)?;
                if self.type_contains_error(hs.ty) {
                    return self.err(s.loc, "unhandled error expression");
                }
                body_stmts.push(hs);
            }
            let csc = self.pop_scope();
            let bty = if csc.has_yield_or_break_val {
                self.merge_result_types(&csc.result_types, hint, c.loc)?
            } else if body_stmts.last().is_some_and(|e| e.ty == TypeId::NEVER) {
                TypeId::NEVER
            } else {
                TypeId::VOID
            };
            case_tys.push(bty);
            hcases.push(HirMatchCase {
                local,
                ty: cty,
                body: HirExpr {
                    loc: c.loc,
                    ty: bty,
                    kind: HirExprKind::Compound {
                        scope: cscope,
                        stmts: body_stmts,
                    },
                },
            });
        }
        let sc = self.pop_scope();
        let mut all_tys = sc.result_types;
        if all_tys.is_empty() {
            all_tys = case_tys;
        }
        let ty = self.merge_result_types(&all_tys, hint, loc)?;
        Ok(HirExpr {
            loc,
            ty,
            kind: HirExprKind::Match {
                scope: scope_id,
                value: Box::new(hval),
                cases: hcases,
            },
        })
    }

    pub(crate) fn check_break(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        value: Option<&ast::Expr>,
    ) -> HareResult<HirExpr> {
        let idx = self.find_control_scope(label, true, loc)?;
        let target = self.scopes[idx].id;
        let scope_hint = self.scopes[idx].hint;
        let hval = match value {
            Some(v) => {
                let mut hv = self.check_expr(v, scope_hint)?;
                if let Some(h) = scope_hint {
                    if self.types.is_assignable(h, hv.ty) {
                        self.coerce_in_place(&mut hv, h)?;
                    } else {
                        self.lower_flexible_expr(&mut hv);
                    }
                } else {
                    self.lower_flexible_expr(&mut hv);
                }
                self.scopes[idx].result_types.push(hv.ty);
                self.scopes[idx].has_yield_or_break_val = true;
                Some(Box::new(hv))
            }
            None => {
                self.scopes[idx].result_types.push(TypeId::VOID);
                None
            }
        };
        Ok(HirExpr {
            loc,
            ty: TypeId::NEVER,
            kind: HirExprKind::Break {
                target,
                value: hval,
            },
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

    pub(crate) fn check_yield(
        &mut self,
        loc: super::super::error::Loc,
        label: Option<&str>,
        value: Option<&ast::Expr>,
    ) -> HareResult<HirExpr> {
        let idx = self.find_control_scope(label, false, loc)?;
        let target = self.scopes[idx].id;
        let scope_hint = self.scopes[idx].hint;
        let hval = match value {
            Some(v) => {
                let mut hv = self.check_expr(v, scope_hint)?;
                if let Some(h) = scope_hint {
                    if self.types.is_assignable(h, hv.ty) {
                        self.coerce_in_place(&mut hv, h)?;
                    } else {
                        self.lower_flexible_expr(&mut hv);
                    }
                } else {
                    self.lower_flexible_expr(&mut hv);
                }
                self.scopes[idx].result_types.push(hv.ty);
                self.scopes[idx].has_yield_or_break_val = true;
                Some(Box::new(hv))
            }
            None => {
                self.scopes[idx].result_types.push(TypeId::VOID);
                self.scopes[idx].has_yield_or_break_val = true;
                None
            }
        };
        Ok(HirExpr {
            loc,
            ty: TypeId::NEVER,
            kind: HirExprKind::Yield {
                target,
                value: hval,
            },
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
        let scope = self.scopes.last().map(|s| s.id).unwrap_or(ScopeId(0));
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
            kind: HirExprKind::Defer {
                scope,
                expr: Box::new(hinner),
            },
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
            let msg = self.eval_assert_msg(message)?;
            if let Some(c) = cond {
                let hc = self.check_expr(c, Some(TypeId::BOOL))?;
                if self.types.dealias(hc.ty) != TypeId::BOOL {
                    return self.err(loc, "static assert condition must be bool");
                }
                match self.eval_const(&hc)? {
                    ConstVal::Bool(true) => {
                        return Ok(HirExpr {
                            loc,
                            ty: TypeId::VOID,
                            kind: HirExprKind::Const(ConstVal::Void),
                        });
                    }
                    ConstVal::Bool(false) => {
                        return self.err(loc, format!("static assertion failed: {msg}"));
                    }
                    _ => return self.err(loc, "static assert condition is not constant"),
                }
            } else {
                return self.err(loc, format!("static abort: {msg}"));
            }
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
            } else if sc.kind != ControlScopeKind::Loop {
                return Ok(i);
            }
        }
        self.err(loc, "no matching enclosing scope for break/continue/yield")
    }

    fn merge_two_types(
        &mut self,
        a: &mut HirExpr,
        b: &mut HirExpr,
        hint: Option<TypeId>,
        loc: super::super::error::Loc,
    ) -> HareResult<TypeId> {
        if a.ty == TypeId::NEVER {
            return Ok(b.ty);
        }
        if b.ty == TypeId::NEVER {
            return Ok(a.ty);
        }
        if a.ty == b.ty {
            return Ok(a.ty);
        }
        if let Some(h) = hint
            && self.types.is_assignable(h, a.ty)
            && self.types.is_assignable(h, b.ty)
        {
            self.coerce_in_place(a, h)?;
            self.coerce_in_place(b, h)?;
            return Ok(h);
        }
        let Some(reduced) = self.types.reduce_result(&[a.ty, b.ty]) else {
            return self.err(loc, "incompatible branch result types (ambiguous null)");
        };
        if self.types.layout_overflows(reduced) {
            return self.err(loc, "type is too big");
        }
        self.coerce_in_place(a, reduced)?;
        self.coerce_in_place(b, reduced)?;
        Ok(reduced)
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
        if live.is_empty() {
            return Ok(TypeId::NEVER);
        }
        if let Some(h) = hint
            && live.iter().all(|&t| self.types.is_assignable(h, t))
        {
            return Ok(h);
        }
        let Some(reduced) = self.types.reduce_result(&live) else {
            return self.err(loc, "incompatible result types (ambiguous null)");
        };
        if self.types.layout_overflows(reduced) {
            return self.err(loc, "type is too big");
        }
        Ok(reduced)
    }
}
