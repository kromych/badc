//! Statement checking, control-flow lowering, and foreach desugaring for C3.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, LoopTarget, const_is_truthy};
use crate::c3c::ast::{
    BinaryOp, CasePattern, FnBody, FnDecl, IfCond, Stmt, StmtKind, TypeExprKind, VarDecl,
};
use crate::c3c::hir::{
    FnId, GlobalId, GlobalInit, LocalId, LocalInfo, TypedCasePattern, TypedExpr, TypedExprKind,
    TypedFn, TypedStmt, TypedStmtKind, TypedSwitchCase,
};
use crate::c3c::span::Span;
use crate::c3c::types::{ConstVal, TypeId, TypeKind};

impl Analyzer {
    pub(crate) fn check_global_init(&mut self, mname: &str, gid: GlobalId, decl: &VarDecl) {
        self.cur_mod = String::from(mname);
        if decl.is_extern {
            return;
        }
        let gty = self.globals[gid.0 as usize].ty;
        let Some(ref init_expr) = decl.init else {
            self.global_inits[gid.0 as usize] = Some(GlobalInit::Zero);
            return;
        };
        if let Some(cv) = self.eval_const_for_type(init_expr, gty) {
            if let ConstVal::String(bytes) = &cv
                && self.types.is_slice(gty)
            {
                self.global_inits[gid.0 as usize] = Some(GlobalInit::StringSlice(bytes.clone()));
                return;
            }
            if let Some(bytes) = self.serialize_const_bytes(&cv, gty) {
                self.global_inits[gid.0 as usize] = Some(GlobalInit::Bytes(bytes));
                return;
            }
        }
        // Fallback: runtime initializer expression.
        self.cur_locals.clear();
        self.scopes.clear();
        self.scopes.push(BTreeMap::new());
        let checked = self.check_expr(init_expr, Some(gty));
        let coerced = self.coerce_expr(checked, gty);
        self.global_inits[gid.0 as usize] = Some(GlobalInit::RuntimeExpr(coerced));
    }

    pub(crate) fn check_fn_body(&mut self, mname: &str, fid: FnId, decl: &FnDecl) {
        self.cur_mod = String::from(mname);
        let sig = self.fn_sigs[fid.0 as usize].clone();
        self.cur_fn_ret = sig.ret;
        self.cur_locals.clear();
        self.scopes.clear();
        self.loop_stack.clear();
        self.scopes.push(BTreeMap::new());

        let mut param_ids = Vec::new();
        for (i, p) in sig.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__param_{i}"));
            let lid = self.alloc_local(pname.clone(), p.ty, true);
            self.scopes.last_mut().unwrap().insert(pname, lid);
            param_ids.push(lid);
        }

        let body = match &decl.body {
            Some(FnBody::Block(stmts, _)) => self.check_stmt_list(stmts),
            Some(FnBody::Expr(expr)) => {
                let expected = if sig.ret == TypeId::VOID {
                    None
                } else {
                    Some(sig.ret)
                };
                let checked = self.check_expr(expr, expected);
                if sig.ret == TypeId::VOID {
                    alloc::vec![TypedStmt {
                        span: expr.span,
                        kind: TypedStmtKind::Expr(checked),
                    }]
                } else {
                    let coerced = self.coerce_expr(checked, sig.ret);
                    alloc::vec![TypedStmt {
                        span: expr.span,
                        kind: TypedStmtKind::Return(Some(coerced)),
                    }]
                }
            }
            None => Vec::new(),
        };

        self.typed_fns.push(TypedFn {
            id: fid,
            name: sig.name,
            link_name: sig.link_name,
            params: param_ids,
            locals: core::mem::take(&mut self.cur_locals),
            ret: sig.ret,
            is_exported: sig.is_exported,
            is_noreturn: sig.is_noreturn,
            is_test: sig.is_test,
            source_file: self.cur_unit_idx as u32,
            init_priority: sig.init_priority,
            is_finalizer: sig.is_finalizer,
            body,
            span: decl.span,
        });
    }

    pub(crate) fn alloc_local(&mut self, name: String, ty: TypeId, is_param: bool) -> LocalId {
        let id = LocalId(self.cur_locals.len() as u32);
        self.cur_locals.push(LocalInfo {
            id,
            name,
            ty,
            is_param,
        });
        id
    }

    pub(crate) fn lookup_local(&self, name: &str) -> Option<(LocalId, TypeId)> {
        for scope in self.scopes.iter().rev() {
            if let Some(&lid) = scope.get(name) {
                let ty = self.cur_locals[lid.0 as usize].ty;
                return Some((lid, ty));
            }
        }
        None
    }

    pub(crate) fn check_stmt_list(&mut self, stmts: &[Stmt]) -> Vec<TypedStmt> {
        let mut out = Vec::new();
        for s in stmts {
            out.push(self.check_stmt(s));
        }
        out
    }

    pub(crate) fn check_stmt(&mut self, stmt: &Stmt) -> TypedStmt {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::Empty => TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            },
            StmtKind::Block(stmts) => {
                self.scopes.push(BTreeMap::new());
                let body = self.check_stmt_list(stmts);
                self.scopes.pop();
                TypedStmt {
                    kind: TypedStmtKind::Block(body),
                    span,
                }
            }
            StmtKind::VarDecl(vd) => self.check_local_var(vd),
            StmtKind::MultiVarDecl(vds) => {
                let mut stmts = Vec::new();
                for vd in vds {
                    stmts.push(self.check_local_var(vd));
                }
                TypedStmt {
                    kind: TypedStmtKind::Block(stmts),
                    span,
                }
            }
            StmtKind::Expr(e) => {
                let checked = self.check_expr(e, None);
                TypedStmt {
                    kind: TypedStmtKind::Expr(checked),
                    span,
                }
            }
            StmtKind::Return(opt_e) => self.check_return_stmt(opt_e.as_ref(), span),
            StmtKind::If {
                label,
                cond,
                then_br,
                else_br,
            } => self.check_if_stmt(label.clone(), cond, then_br, else_br.as_deref(), span),
            StmtKind::While { label, cond, body } => {
                self.check_while_stmt(label.clone(), cond, body, span)
            }
            StmtKind::DoWhile { label, body, cond } => {
                let lid = self.alloc_label();
                self.loop_stack.push(LoopTarget {
                    label: label.clone(),
                    label_id: lid,
                    is_switch: false,
                });
                let tbody = self.check_stmt(body);
                let tcond = cond.as_ref().map(|c| {
                    let ce = self.check_expr(c, Some(TypeId::BOOL));
                    self.coerce_expr(ce, TypeId::BOOL)
                });
                self.loop_stack.pop();
                TypedStmt {
                    kind: TypedStmtKind::DoWhile {
                        label_id: lid,
                        body: Box::new(tbody),
                        cond: tcond,
                    },
                    span,
                }
            }
            StmtKind::For {
                label,
                init,
                cond,
                step,
                body,
            } => self.check_for_stmt(
                label.clone(),
                init.as_deref(),
                cond.as_ref(),
                step.as_ref(),
                body,
                span,
            ),
            StmtKind::Foreach {
                label,
                reverse,
                index_var,
                elem_ty,
                elem_by_ref,
                elem_name,
                collection,
                body,
            } => self.check_foreach_stmt(
                label.clone(),
                *reverse,
                index_var.as_ref(),
                elem_ty.as_ref(),
                *elem_by_ref,
                elem_name,
                collection,
                body,
                span,
            ),
            StmtKind::Switch { label, expr, cases } => {
                self.check_switch_stmt(label.clone(), expr.as_ref(), cases, span)
            }
            StmtKind::Break(lbl) => {
                if let Some(lid) = self.resolve_loop_target(lbl.as_deref(), true) {
                    TypedStmt {
                        kind: TypedStmtKind::Break(lid),
                        span,
                    }
                } else {
                    self.err(span, "`break` outside loop or switch");
                    TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    }
                }
            }
            StmtKind::Continue(lbl) => {
                if let Some(lid) = self.resolve_loop_target(lbl.as_deref(), false) {
                    TypedStmt {
                        kind: TypedStmtKind::Continue(lid),
                        span,
                    }
                } else {
                    self.err(span, "`continue` outside loop");
                    TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    }
                }
            }
            StmtKind::Nextcase {
                label,
                target,
                is_default,
            } => self.check_nextcase_stmt(label.as_deref(), target.as_ref(), *is_default, span),
            StmtKind::Defer { kind, body } => {
                let tbody = self.check_stmt(body);
                TypedStmt {
                    kind: TypedStmtKind::Defer {
                        kind: *kind,
                        body: Box::new(tbody),
                    },
                    span,
                }
            }
            StmtKind::Assert { cond, msg } => {
                let ce = self.check_expr(cond, Some(TypeId::BOOL));
                let ce = self.coerce_expr(ce, TypeId::BOOL);
                let text = msg
                    .as_ref()
                    .and_then(|e| self.eval_const_expr(e))
                    .and_then(|cv| match cv {
                        ConstVal::String(b) => String::from_utf8(b).ok(),
                        _ => None,
                    })
                    .unwrap_or_else(|| String::from("assertion failed"));
                TypedStmt {
                    kind: TypedStmtKind::Assert {
                        cond: ce,
                        msg: text,
                    },
                    span,
                }
            }
            StmtKind::CtIf {
                cond,
                then_stmts,
                else_stmts,
            } => {
                let take = self
                    .eval_const_expr(cond)
                    .map(|v| const_is_truthy(&v))
                    .unwrap_or(false);
                let chosen = if take { then_stmts } else { else_stmts };
                let checked = self.check_stmt_list(chosen);
                TypedStmt {
                    kind: TypedStmtKind::Block(checked),
                    span,
                }
            }
            StmtKind::CtFor {
                init,
                cond,
                step,
                body,
            } => {
                let saved_ct = self.ct_var_env.clone();
                if let Some(init_stmt) = init {
                    match &init_stmt.kind {
                        StmtKind::VarDecl(vd) => {
                            let val = vd
                                .init
                                .as_ref()
                                .and_then(|e| self.eval_const_expr(e))
                                .unwrap_or(ConstVal::Int(0));
                            self.ct_var_env.insert(vd.name.clone(), val);
                        }
                        StmtKind::Expr(e) => self.exec_ct_step(e),
                        _ => {}
                    }
                }
                let mut out = Vec::new();
                for _ in 0..4096 {
                    if let Some(c) = cond {
                        let ok = self
                            .eval_const_expr(c)
                            .map(|v| const_is_truthy(&v))
                            .unwrap_or(false);
                        if !ok {
                            break;
                        }
                    }
                    for s in body {
                        out.push(self.check_stmt(s));
                    }
                    if let Some(st) = step {
                        self.exec_ct_step(st);
                    }
                }
                self.ct_var_env = saved_ct;
                TypedStmt {
                    kind: TypedStmtKind::Block(out),
                    span,
                }
            }
            StmtKind::CtForeach {
                idx_var,
                val_var,
                iterable,
                body,
            } => {
                let items = self.eval_ct_iterable(iterable);
                let saved_ct = self.ct_var_env.clone();
                let mut out = Vec::new();
                for (i, item) in items.into_iter().enumerate() {
                    if let Some(iv) = idx_var {
                        self.ct_var_env.insert(iv.clone(), ConstVal::Int(i as i128));
                    }
                    self.ct_var_env.insert(val_var.clone(), item);
                    for s in body {
                        out.push(self.check_stmt(s));
                    }
                }
                self.ct_var_env = saved_ct;
                TypedStmt {
                    kind: TypedStmtKind::Block(out),
                    span,
                }
            }
            StmtKind::CtSwitch {
                expr,
                cases,
                default,
            } => {
                let mut chosen: Option<&[Stmt]> = None;
                if let Some(scrut) = expr {
                    if let Some(sv) = self.eval_const_expr(scrut) {
                        for (pats, stmts) in cases {
                            if pats.iter().any(|p| {
                                self.eval_const_expr(p)
                                    .is_some_and(|pv| super::const_val_eq(&pv, &sv))
                            }) {
                                chosen = Some(stmts);
                                break;
                            }
                        }
                    }
                } else {
                    for (pats, stmts) in cases {
                        if pats
                            .iter()
                            .any(|p| self.eval_const_expr(p).is_some_and(|v| const_is_truthy(&v)))
                        {
                            chosen = Some(stmts);
                            break;
                        }
                    }
                }
                let checked = self.check_stmt_list(chosen.unwrap_or(default.as_slice()));
                TypedStmt {
                    kind: TypedStmtKind::Block(checked),
                    span,
                }
            }
            StmtKind::CtAssert { cond, msg } => {
                if let Some(v) = self.eval_const_expr(cond)
                    && !const_is_truthy(&v)
                {
                    let m = msg
                        .as_ref()
                        .and_then(|e| self.eval_const_expr(e))
                        .and_then(|cv| match cv {
                            ConstVal::String(b) => String::from_utf8(b).ok(),
                            _ => None,
                        })
                        .unwrap_or_else(|| String::from("$assert failed"));
                    self.err(span, m);
                }
                TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span,
                }
            }
            StmtKind::CtEcho(_) => TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            },
            StmtKind::InlineAsm {
                template,
                outputs,
                inputs,
                clobber_memory,
            } => {
                if !cfg!(feature = "inline-asm") {
                    self.err(span, "inline assembly requires the `inline-asm` feature");
                }
                let mut t_out = Vec::with_capacity(outputs.len());
                for (c, e) in outputs {
                    t_out.push((c.clone(), self.check_expr(e, None)));
                }
                let mut t_in = Vec::with_capacity(inputs.len());
                for (c, e) in inputs {
                    t_in.push((c.clone(), self.check_expr(e, None)));
                }
                TypedStmt {
                    kind: TypedStmtKind::InlineAsm {
                        template: template.clone(),
                        outputs: t_out,
                        inputs: t_in,
                        clobber_memory: *clobber_memory,
                    },
                    span,
                }
            }
        }
    }

    fn check_local_var(&mut self, vd: &VarDecl) -> TypedStmt {
        // Handle inferred-size array `int[*] a = { 1, 2, 3 };`
        let resolved_ty = if let Some(ref te) = vd.ty {
            if let TypeExprKind::InferredArray(ref elem_te) = te.kind {
                let elem_ty = self.resolve_type(elem_te);
                let len = match vd.init.as_ref().map(|e| &e.kind) {
                    Some(crate::c3c::ast::ExprKind::InitList(elems)) => elems.len() as u64,
                    Some(crate::c3c::ast::ExprKind::StringLit(b))
                    | Some(crate::c3c::ast::ExprKind::BytesLit(b)) => b.len() as u64,
                    _ => 0,
                };
                Some(self.types.make_array(elem_ty, len))
            } else {
                Some(self.resolve_type(te))
            }
        } else {
            None
        };

        let (ty, init) = match (resolved_ty, &vd.init) {
            (Some(t), Some(init_e)) => {
                let checked = self.check_expr(init_e, Some(t));
                let coerced = self.coerce_expr(checked, t);
                (t, Some(coerced))
            }
            (Some(t), None) => (t, None),
            (None, Some(init_e)) => {
                let checked = self.check_expr(init_e, None);
                let t = checked.ty;
                (t, Some(checked))
            }
            (None, None) => {
                self.err(vd.span, "`var` declaration requires an initializer");
                (TypeId::INT, None)
            }
        };

        let lid = self.alloc_local(vd.name.clone(), ty, false);
        self.scopes.last_mut().unwrap().insert(vd.name.clone(), lid);
        TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lid,
                init,
                zero_init: !vd.no_init,
            },
            span: vd.span,
        }
    }

    fn check_return_stmt(
        &mut self,
        opt_e: Option<&crate::c3c::ast::Expr>,
        span: Span,
    ) -> TypedStmt {
        let ret_ty = self.cur_fn_ret;
        match opt_e {
            None => {
                if self.types.is_optional(ret_ty)
                    && self.types.unwrap_optional(ret_ty) == TypeId::VOID
                {
                    let ok = TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::VOID,
                            span,
                        })),
                        ty: ret_ty,
                        span,
                    };
                    TypedStmt {
                        kind: TypedStmtKind::Return(Some(ok)),
                        span,
                    }
                } else {
                    TypedStmt {
                        kind: TypedStmtKind::Return(None),
                        span,
                    }
                }
            }
            Some(e) => {
                let checked = self.check_expr(e, Some(ret_ty));
                let coerced = self.coerce_expr(checked, ret_ty);
                TypedStmt {
                    kind: TypedStmtKind::Return(Some(coerced)),
                    span,
                }
            }
        }
    }

    fn check_if_stmt(
        &mut self,
        _label: Option<String>,
        cond: &IfCond,
        then_br: &Stmt,
        else_br: Option<&Stmt>,
        span: Span,
    ) -> TypedStmt {
        self.scopes.push(BTreeMap::new());
        let cond_expr = match cond {
            IfCond::Expr(e) => {
                let ce = self.check_expr(e, Some(TypeId::BOOL));
                self.coerce_expr(ce, TypeId::BOOL)
            }
            IfCond::TryBind { ty, name, expr } => {
                let oe = self.check_expr(expr, None);
                let inner_ty = ty
                    .as_ref()
                    .map(|t| self.resolve_type(t))
                    .unwrap_or_else(|| self.types.unwrap_optional(oe.ty));
                let lid = self.alloc_local(name.clone(), inner_ty, false);
                self.scopes.last_mut().unwrap().insert(name.clone(), lid);
                TypedExpr {
                    kind: TypedExprKind::TryBind {
                        local: lid,
                        expr: Box::new(oe),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
            IfCond::CatchBind { name, expr } => {
                let oe = self.check_expr(expr, None);
                let lid = name.as_ref().map(|n| {
                    let id = self.alloc_local(n.clone(), TypeId::FAULT, false);
                    self.scopes.last_mut().unwrap().insert(n.clone(), id);
                    id
                });
                TypedExpr {
                    kind: TypedExprKind::CatchBind {
                        local: lid,
                        expr: Box::new(oe),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
        };
        let then_s = self.check_stmt(then_br);
        self.scopes.pop();
        let else_s = else_br.map(|eb| Box::new(self.check_stmt(eb)));
        TypedStmt {
            kind: TypedStmtKind::If {
                cond: cond_expr,
                then_br: Box::new(then_s),
                else_br: else_s,
            },
            span,
        }
    }

    fn check_while_stmt(
        &mut self,
        label: Option<String>,
        cond: &IfCond,
        body: &Stmt,
        span: Span,
    ) -> TypedStmt {
        let lid = self.alloc_label();
        self.scopes.push(BTreeMap::new());
        let cond_expr = match cond {
            IfCond::Expr(e) => {
                let ce = self.check_expr(e, Some(TypeId::BOOL));
                self.coerce_expr(ce, TypeId::BOOL)
            }
            IfCond::TryBind { ty, name, expr } => {
                let oe = self.check_expr(expr, None);
                let inner_ty = ty
                    .as_ref()
                    .map(|t| self.resolve_type(t))
                    .unwrap_or_else(|| self.types.unwrap_optional(oe.ty));
                let var = self.alloc_local(name.clone(), inner_ty, false);
                self.scopes.last_mut().unwrap().insert(name.clone(), var);
                TypedExpr {
                    kind: TypedExprKind::TryBind {
                        local: var,
                        expr: Box::new(oe),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
            IfCond::CatchBind { name, expr } => {
                let oe = self.check_expr(expr, None);
                let var = name.as_ref().map(|n| {
                    let id = self.alloc_local(n.clone(), TypeId::FAULT, false);
                    self.scopes.last_mut().unwrap().insert(n.clone(), id);
                    id
                });
                TypedExpr {
                    kind: TypedExprKind::CatchBind {
                        local: var,
                        expr: Box::new(oe),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
        };
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
        });
        let tbody = self.check_stmt(body);
        self.loop_stack.pop();
        self.scopes.pop();
        TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: lid,
                cond: Some(cond_expr),
                step: None,
                body: Box::new(tbody),
            },
            span,
        }
    }

    fn check_for_stmt(
        &mut self,
        label: Option<String>,
        init: Option<&Stmt>,
        cond: Option<&crate::c3c::ast::Expr>,
        step: Option<&crate::c3c::ast::Expr>,
        body: &Stmt,
        span: Span,
    ) -> TypedStmt {
        self.scopes.push(BTreeMap::new());
        let init_s = init.map(|s| self.check_stmt(s));
        let cond_e = cond.map(|c| {
            let ce = self.check_expr(c, Some(TypeId::BOOL));
            self.coerce_expr(ce, TypeId::BOOL)
        });
        let step_e = step.map(|s| self.check_expr(s, None));
        let lid = self.alloc_label();
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
        });
        let tbody = self.check_stmt(body);
        self.loop_stack.pop();
        self.scopes.pop();

        let lp = TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: lid,
                cond: cond_e,
                step: step_e,
                body: Box::new(tbody),
            },
            span,
        };
        if let Some(is) = init_s {
            TypedStmt {
                kind: TypedStmtKind::Block(alloc::vec![is, lp]),
                span,
            }
        } else {
            lp
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_foreach_stmt(
        &mut self,
        label: Option<String>,
        reverse: bool,
        index_var: Option<&(Option<crate::c3c::ast::TypeExpr>, String)>,
        elem_ty_expr: Option<&crate::c3c::ast::TypeExpr>,
        elem_by_ref: bool,
        elem_name: &str,
        collection: &crate::c3c::ast::Expr,
        body: &Stmt,
        span: Span,
    ) -> TypedStmt {
        self.scopes.push(BTreeMap::new());
        let coll = self.check_expr(collection, None);
        let coll_ty = coll.ty;
        // Materialize collection in a local so it is evaluated once.
        let coll_local = self.alloc_local(String::from("__fe_coll"), coll_ty, false);
        let init_coll = TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: coll_local,
                init: Some(coll),
                zero_init: false,
            },
            span,
        };

        let (elem_ty, len_expr, base_ptr_expr) =
            self.foreach_collection_info(coll_local, coll_ty, span);
        let elem_ty = elem_ty_expr
            .map(|te| self.resolve_type(te))
            .unwrap_or(elem_ty);

        let len_local = self.alloc_local(String::from("__fe_len"), TypeId::USZ, false);
        let init_len = TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: len_local,
                init: Some(len_expr),
                zero_init: false,
            },
            span,
        };

        let idx_local = self.alloc_local(String::from("__fe_idx"), TypeId::USZ, false);
        let init_idx = TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: idx_local,
                init: Some(if reverse {
                    TypedExpr {
                        kind: TypedExprKind::Local(len_local),
                        ty: TypeId::USZ,
                        span,
                    }
                } else {
                    TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }
                }),
                zero_init: false,
            },
            span,
        };

        let cond = if reverse {
            TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Gt,
                    lhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(idx_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Const(ConstVal::Uint(0)),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            }
        } else {
            TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(idx_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                    rhs: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(len_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                },
                ty: TypeId::BOOL,
                span,
            }
        };

        let mut body_prefix = Vec::new();
        if reverse {
            body_prefix.push(TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::IncDec {
                        target: Box::new(TypedExpr {
                            kind: TypedExprKind::Local(idx_local),
                            ty: TypeId::USZ,
                            span,
                        }),
                        delta: -1,
                        is_post: false,
                    },
                    ty: TypeId::USZ,
                    span,
                }),
                span,
            });
        }

        if let Some((idx_ty_opt, idx_name)) = index_var {
            let ity = idx_ty_opt
                .as_ref()
                .map(|t| self.resolve_type(t))
                .unwrap_or(TypeId::USZ);
            let user_idx = self.alloc_local(idx_name.clone(), ity, false);
            self.scopes
                .last_mut()
                .unwrap()
                .insert(idx_name.clone(), user_idx);
            let val = self.coerce_expr(
                TypedExpr {
                    kind: TypedExprKind::Local(idx_local),
                    ty: TypeId::USZ,
                    span,
                },
                ity,
            );
            body_prefix.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: user_idx,
                    init: Some(val),
                    zero_init: false,
                },
                span,
            });
        }

        let elem_sz = self.types.size_of(elem_ty);
        let elem_lval = TypedExpr {
            kind: TypedExprKind::Index {
                base: Box::new(base_ptr_expr),
                index: Box::new(TypedExpr {
                    kind: TypedExprKind::Local(idx_local),
                    ty: TypeId::USZ,
                    span,
                }),
                elem_size: elem_sz,
                bound: None,
            },
            ty: elem_ty,
            span,
        };
        let (bind_ty, bind_init) = if elem_by_ref {
            let pty = self.types.make_ptr(elem_ty);
            (
                pty,
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(elem_lval)),
                    ty: pty,
                    span,
                },
            )
        } else {
            (elem_ty, elem_lval)
        };
        let elem_local = self.alloc_local(String::from(elem_name), bind_ty, false);
        self.scopes
            .last_mut()
            .unwrap()
            .insert(String::from(elem_name), elem_local);
        body_prefix.push(TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: elem_local,
                init: Some(bind_init),
                zero_init: false,
            },
            span,
        });

        let lid = self.alloc_label();
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
        });
        let user_body = self.check_stmt(body);
        self.loop_stack.pop();
        self.scopes.pop();

        body_prefix.push(user_body);
        let step = if reverse {
            None
        } else {
            Some(TypedExpr {
                kind: TypedExprKind::IncDec {
                    target: Box::new(TypedExpr {
                        kind: TypedExprKind::Local(idx_local),
                        ty: TypeId::USZ,
                        span,
                    }),
                    delta: 1,
                    is_post: false,
                },
                ty: TypeId::USZ,
                span,
            })
        };

        let lp = TypedStmt {
            kind: TypedStmtKind::Loop {
                label_id: lid,
                cond: Some(cond),
                step,
                body: Box::new(TypedStmt {
                    kind: TypedStmtKind::Block(body_prefix),
                    span,
                }),
            },
            span,
        };
        TypedStmt {
            kind: TypedStmtKind::Block(alloc::vec![init_coll, init_len, init_idx, lp]),
            span,
        }
    }

    fn foreach_collection_info(
        &mut self,
        coll_local: LocalId,
        coll_ty: TypeId,
        span: Span,
    ) -> (TypeId, TypedExpr, TypedExpr) {
        let local_expr = TypedExpr {
            kind: TypedExprKind::Local(coll_local),
            ty: coll_ty,
            span,
        };
        if let Some(elem) = self.types.slice_elem(coll_ty) {
            let pty = self.types.make_ptr(elem);
            let len = TypedExpr {
                kind: TypedExprKind::SliceLen(Box::new(local_expr.clone())),
                ty: TypeId::USZ,
                span,
            };
            let ptr = TypedExpr {
                kind: TypedExprKind::SlicePtr(Box::new(local_expr)),
                ty: pty,
                span,
            };
            return (elem, len, ptr);
        }
        if let Some((elem, n)) = self.types.array_info(coll_ty) {
            let pty = self.types.make_ptr(elem);
            let len = TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                ty: TypeId::USZ,
                span,
            };
            let ptr = TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(local_expr)),
                ty: pty,
                span,
            };
            return (elem, len, ptr);
        }
        // Struct with `.entries` pointer and `.size` / `.len` (e.g. `List{T}`)
        if let Some((e_off, e_ty, _)) = self.types.lookup_field(coll_ty, "entries")
            && let Some(elem) = self.types.ptr_elem(e_ty)
            && let Some((s_off, s_ty, _)) = self
                .types
                .lookup_field(coll_ty, "size")
                .or_else(|| self.types.lookup_field(coll_ty, "len"))
        {
            let len = self.coerce_expr(
                TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(local_expr.clone()),
                        offset: s_off,
                        bitfield: None,
                    },
                    ty: s_ty,
                    span,
                },
                TypeId::USZ,
            );
            let ptr = TypedExpr {
                kind: TypedExprKind::Field {
                    base: Box::new(local_expr),
                    offset: e_off,
                    bitfield: None,
                },
                ty: e_ty,
                span,
            };
            return (elem, len, ptr);
        }
        self.err(
            span,
            format!(
                "cannot iterate over `{}` with `foreach`",
                self.types.type_name(coll_ty)
            ),
        );
        (
            TypeId::INT,
            TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                ty: TypeId::USZ,
                span,
            },
            TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: TypeId::VOID_PTR,
                span,
            },
        )
    }

    fn check_switch_stmt(
        &mut self,
        label: Option<String>,
        expr: Option<&crate::c3c::ast::Expr>,
        cases: &[crate::c3c::ast::SwitchCase],
        span: Span,
    ) -> TypedStmt {
        let scrut = expr.map(|e| self.check_expr(e, None));
        let is_any_switch = scrut.as_ref().is_some_and(|s| s.ty == TypeId::ANY);
        let match_expr = scrut.map(|s| {
            if is_any_switch {
                TypedExpr {
                    kind: TypedExprKind::AnyTypeid(Box::new(s)),
                    ty: TypeId::TYPEID,
                    span,
                }
            } else {
                s
            }
        });
        let scrut_ty = match_expr.as_ref().map(|s| s.ty);

        let lid = self.alloc_label();
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: true,
        });

        let mut typed_cases = Vec::new();
        let mut default_idx = None;
        for (ci, c) in cases.iter().enumerate() {
            if c.patterns.is_empty() {
                default_idx = Some(ci);
            }
            let mut pats = Vec::new();
            for p in &c.patterns {
                match p {
                    CasePattern::Single(e) => {
                        let ce = self.check_switch_pattern_expr(e, scrut_ty);
                        pats.push(TypedCasePattern::Value(ce));
                    }
                    CasePattern::Range(lo, hi) => {
                        let vlo = self.check_switch_pattern_expr(lo, scrut_ty);
                        let vhi = self.check_switch_pattern_expr(hi, scrut_ty);
                        pats.push(TypedCasePattern::Range(vlo, vhi));
                    }
                    CasePattern::Type(te) => {
                        let tid = self.resolve_type(te);
                        pats.push(TypedCasePattern::Value(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Typeid(u64::from(tid.0) + 1)),
                            ty: TypeId::TYPEID,
                            span: te.span,
                        }));
                    }
                }
            }
            self.scopes.push(BTreeMap::new());
            let stmts = self.check_stmt_list(&c.stmts);
            self.scopes.pop();
            typed_cases.push(TypedSwitchCase {
                patterns: pats,
                stmts,
            });
        }
        self.loop_stack.pop();

        TypedStmt {
            kind: TypedStmtKind::Switch {
                label_id: lid,
                expr: match_expr,
                cases: typed_cases,
                default_idx,
            },
            span,
        }
    }

    fn check_switch_pattern_expr(
        &mut self,
        e: &crate::c3c::ast::Expr,
        scrut_ty: Option<TypeId>,
    ) -> TypedExpr {
        // Allow bare enum variant name in `switch (enum_val) { case RED: ... }`.
        if let Some(sty) = scrut_ty
            && let crate::c3c::ast::ExprKind::Ident(ref vname) = e.kind
            && let TypeKind::Enum(ref el) = self.types.get(sty).kind
            && let Some(v) = el.variants.iter().find(|v| &v.name == vname)
        {
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Int(v.value)),
                ty: sty,
                span: e.span,
            };
        }
        let checked = self.check_expr(e, scrut_ty);
        if let Some(sty) = scrut_ty {
            self.coerce_expr(checked, sty)
        } else {
            self.coerce_expr(checked, TypeId::BOOL)
        }
    }

    fn check_nextcase_stmt(
        &mut self,
        label: Option<&str>,
        _target: Option<&crate::c3c::ast::Expr>,
        is_default: bool,
        span: Span,
    ) -> TypedStmt {
        let sw = self.loop_stack.iter().rev().find(|l| {
            l.is_switch
                && match label {
                    Some(name) => l.label.as_deref() == Some(name),
                    None => true,
                }
        });
        if let Some(l) = sw {
            TypedStmt {
                kind: TypedStmtKind::Nextcase {
                    label_id: l.label_id,
                    target_case: if is_default { Some(usize::MAX) } else { None },
                },
                span,
            }
        } else {
            self.err(span, "`nextcase` outside switch");
            TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            }
        }
    }

    fn resolve_loop_target(&self, label: Option<&str>, allow_switch: bool) -> Option<u32> {
        for l in self.loop_stack.iter().rev() {
            if !allow_switch && l.is_switch {
                continue;
            }
            if let Some(want) = label {
                if l.label.as_deref() == Some(want) {
                    return Some(l.label_id);
                }
            } else {
                return Some(l.label_id);
            }
        }
        None
    }
}
