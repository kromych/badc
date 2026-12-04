//! Statement checking, control-flow lowering, and foreach desugaring for C3.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, GlobalInfo, LoopTarget, ScopeBinding, const_is_truthy};
use crate::c3c::ast::{
    BinaryOp, CasePattern, FnBody, FnDecl, IfCond, Stmt, StmtKind, TryChainElem, TypeExpr,
    TypeExprKind, VarDecl,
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
        let mut gty = self.globals[gid.0 as usize].ty;
        let is_zero_inferred = self.types.array_info(gty).is_some_and(|(_, n)| n == 0);
        let Some(ref init_expr) = decl.init else {
            self.global_inits[gid.0 as usize] = Some(GlobalInit::Zero);
            return;
        };
        if !is_zero_inferred && let Some(cv) = self.eval_const_for_type(init_expr, gty) {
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
        self.local_const_vals.clear();
        self.scopes.clear();
        self.scopes.push(BTreeMap::new());
        let prev_ginit = self.in_global_init;
        self.in_global_init = true;
        let checked = self.check_expr(init_expr, if is_zero_inferred { None } else { Some(gty) });
        if is_zero_inferred {
            if let Some((_, n)) = self.types.array_info(checked.ty)
                && n > 0
            {
                gty = if self.types.is_vector(gty) {
                    let elem = self.types.vector_info(gty).map_or(TypeId::INT, |(e, _)| e);
                    self.types.make_vector(elem, n)
                } else {
                    let elem = self.types.array_info(gty).map_or(TypeId::INT, |(e, _)| e);
                    self.types.make_array(elem, n)
                };
                self.globals[gid.0 as usize].ty = gty;
            } else {
                let is_vec = self.types.is_vector(gty);
                let _ = self.check_inferred_seq_len(0, is_vec, decl.span);
            }
        }
        let coerced = self.coerce_expr(checked, gty);
        self.in_global_init = prev_ginit;
        let locals = core::mem::take(&mut self.cur_locals);
        if locals.is_empty()
            && let Some(static_init) = self.try_extract_static_global_reloc(&coerced)
        {
            self.global_inits[gid.0 as usize] = Some(static_init);
            return;
        }
        self.global_inits[gid.0 as usize] = Some(GlobalInit::RuntimeExpr {
            expr: coerced,
            locals,
        });
    }

    fn try_extract_static_global_reloc(&self, expr: &TypedExpr) -> Option<GlobalInit> {
        let extract_gaddr = |e: &TypedExpr| -> Option<(GlobalId, i64)> {
            let mut cur = e;
            loop {
                match &cur.kind {
                    TypedExprKind::Cast { expr: sub, .. } => cur = sub,
                    TypedExprKind::AddrOf(inner) => match &inner.kind {
                        TypedExprKind::Global(tgid) => {
                            let g = &self.globals[tgid.0 as usize];
                            if !g.is_tlocal && !g.is_extern {
                                return Some((*tgid, 0));
                            }
                            return None;
                        }
                        _ => return None,
                    },
                    TypedExprKind::Const(ConstVal::GlobalAddr { gid, offset }) => {
                        let tgid = GlobalId(*gid);
                        let g = &self.globals[tgid.0 as usize];
                        if !g.is_tlocal && !g.is_extern {
                            return Some((tgid, *offset));
                        }
                        return None;
                    }
                    _ => return None,
                }
            }
        };
        if let Some((target, offset)) = extract_gaddr(expr) {
            return Some(GlobalInit::GlobalAddr { target, offset });
        }
        if let TypedExprKind::AnyMake { ptr, typeid } = &expr.kind
            && let TypedExprKind::Const(ConstVal::Typeid(tid)) = typeid.kind
            && let Some((target, 0)) = extract_gaddr(ptr)
        {
            return Some(GlobalInit::AnyGlobal {
                target,
                typeid: tid,
            });
        }
        None
    }

    pub(crate) fn check_fn_body(&mut self, mname: &str, fid: FnId, decl: &FnDecl) {
        self.cur_mod = String::from(mname);
        let sig = self.fn_sigs[fid.0 as usize].clone();
        self.cur_fn_id = Some(fid);
        self.cur_fn_name = decl.name.clone();
        self.cur_fn_ret = sig.ret;
        self.cur_fn_is_pure = self.pure_fns.contains(&fid);
        self.cur_fn_ensures = decl
            .contracts
            .iter()
            .filter(|c| c.is_ensure)
            .cloned()
            .collect();
        self.cur_locals.clear();
        self.local_tags.clear();
        self.local_const_vals.clear();
        self.scopes.clear();
        self.unwrapped_opt_locals.clear();
        self.loop_stack.clear();
        self.scopes.push(BTreeMap::new());

        let mut param_ids = Vec::new();
        for (i, p) in sig.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__param_{i}"));
            let lid = self.alloc_local(pname.clone(), p.ty, true);
            self.bind_local(pname, lid);
            param_ids.push(lid);
        }

        let mut body = Vec::new();
        if decl.body.is_some() {
            if self.safe_mode_panic_enabled() {
                for (i, p) in sig.params.iter().enumerate() {
                    let is_ref_syntax = decl.params.get(i).is_some_and(|ap| ap.is_ref);
                    let is_ref_doc = p.name.as_ref().is_some_and(|n| decl.ref_params.contains(n));
                    if (is_ref_syntax || is_ref_doc) && self.types.is_ptr(p.ty) {
                        let pname = p.name.as_deref().unwrap_or("self");
                        body.push(self.build_ref_param_null_check(
                            param_ids[i],
                            p.ty,
                            pname,
                            false,
                            false,
                            decl.span,
                        ));
                    }
                }
            }
            for c in decl.contracts.iter().filter(|c| !c.is_ensure) {
                body.push(self.check_contract_assert(c));
            }
        }
        let is_void_like = sig.ret == TypeId::VOID
            || (self.types.is_optional(sig.ret)
                && self.types.unwrap_optional(sig.ret) == TypeId::VOID);
        match &decl.body {
            Some(FnBody::Block(stmts, _)) => {
                body.extend(self.check_stmt_list(stmts));
                if is_void_like && !self.cur_fn_ensures.is_empty() {
                    let ensures = self.cur_fn_ensures.clone();
                    for c in &ensures {
                        body.push(self.check_contract_assert(c));
                    }
                }
            }
            Some(FnBody::Expr(expr)) => {
                if sig.ret == TypeId::VOID {
                    let checked = self.check_expr(expr, None);
                    body.push(TypedStmt {
                        span: expr.span,
                        kind: TypedStmtKind::Expr(checked),
                    });
                    let ensures = self.cur_fn_ensures.clone();
                    for c in &ensures {
                        body.push(self.check_contract_assert(c));
                    }
                } else if matches!(
                    expr.kind,
                    crate::c3c::ast::ExprKind::Call {
                        trailing_body: Some(_),
                        ..
                    }
                ) {
                    let checked = self.check_expr(expr, Some(sig.ret));
                    if checked.ty == TypeId::VOID {
                        body.push(TypedStmt {
                            span: expr.span,
                            kind: TypedStmtKind::Expr(checked),
                        });
                    } else {
                        let coerced = self.coerce_expr(checked, sig.ret);
                        body.push(TypedStmt {
                            span: expr.span,
                            kind: TypedStmtKind::Return(Some(coerced)),
                        });
                    }
                } else {
                    body.push(self.check_return_stmt(Some(expr), expr.span));
                }
            }
            None => {}
        }
        self.cur_fn_ensures.clear();
        self.cur_fn_id = None;

        self.typed_fns.push(TypedFn {
            id: fid,
            name: sig.name,
            link_name: sig.link_name,
            params: param_ids,
            locals: core::mem::take(&mut self.cur_locals),
            ret: sig.ret,
            is_exported: sig.is_exported,
            is_external_linkage: sig.is_external_linkage,
            is_stdlib: sig.is_stdlib,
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

    pub(crate) fn bind_local(&mut self, name: String, lid: LocalId) {
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name, ScopeBinding::Local(lid));
    }

    pub(crate) fn lookup_scope(&self, name: &str) -> Option<(ScopeBinding, TypeId)> {
        for scope in self.scopes.iter().rev() {
            if let Some(&binding) = scope.get(name) {
                let ty = match binding {
                    ScopeBinding::Local(lid) => self.cur_locals[lid.0 as usize].ty,
                    ScopeBinding::StaticGlobal(gid) => self.globals[gid.0 as usize].ty,
                };
                return Some((binding, ty));
            }
        }
        None
    }

    pub(crate) fn check_stmt_list(&mut self, stmts: &[Stmt]) -> Vec<TypedStmt> {
        let saved_unwrapped = self.unwrapped_opt_locals.clone();
        let mut out = Vec::new();
        for s in stmts {
            let ts = self.check_stmt(s);
            out.push(ts);
        }
        // Drop narrowings introduced inside this block, but keep invalidations
        // (removals caused by reassigning an outer optional local).
        self.unwrapped_opt_locals
            .retain(|k, _| saved_unwrapped.contains_key(k));
        out
    }

    fn catch_target_opt_locals(&self, cond: &IfCond) -> Vec<(LocalId, TypeId)> {
        let mut out = Vec::new();
        match cond {
            IfCond::CatchBind {
                expr, extra_exprs, ..
            } => {
                if let Some(pair) = self.opt_local_from_expr(expr) {
                    out.push(pair);
                }
                for ex in extra_exprs {
                    if let Some(pair) = self.opt_local_from_expr(ex) {
                        out.push(pair);
                    }
                }
            }
            IfCond::Expr(e) => {
                if let crate::c3c::ast::ExprKind::Catch(sub) = &e.kind
                    && let Some(pair) = self.opt_local_from_expr(sub)
                {
                    out.push(pair);
                }
            }
            _ => {}
        }
        out
    }

    pub(crate) fn collect_try_opt_locals(
        &self,
        expr: &crate::c3c::ast::Expr,
        out: &mut Vec<(LocalId, TypeId)>,
    ) {
        match &expr.kind {
            crate::c3c::ast::ExprKind::Try(sub) => {
                if let Some(pair) = self.opt_local_from_expr(sub) {
                    out.push(pair);
                }
            }
            crate::c3c::ast::ExprKind::Binary {
                op: BinaryOp::LogAnd,
                lhs,
                rhs,
            } => {
                self.collect_try_opt_locals(lhs, out);
                self.collect_try_opt_locals(rhs, out);
            }
            _ => {}
        }
    }

    fn try_target_opt_locals(&self, cond: &IfCond) -> Vec<(LocalId, TypeId)> {
        let mut out = Vec::new();
        match cond {
            IfCond::Expr(e) => self.collect_try_opt_locals(e, &mut out),
            IfCond::TryBind { chain, .. } => {
                for el in chain {
                    if let TryChainElem::Cond(c) = el {
                        self.collect_try_opt_locals(c, &mut out);
                    }
                }
            }
            _ => {}
        }
        out
    }

    fn opt_local_from_expr(&self, expr: &crate::c3c::ast::Expr) -> Option<(LocalId, TypeId)> {
        let crate::c3c::ast::ExprKind::Ident(ref name) = expr.kind else {
            return None;
        };
        let (ScopeBinding::Local(lid), ty) = self.lookup_scope(name)? else {
            return None;
        };
        if self.types.is_optional(ty) {
            Some((lid, self.types.unwrap_optional(ty)))
        } else {
            None
        }
    }

    pub(crate) fn stmt_always_exits(
        &self,
        stmt: &TypedStmt,
        ignore_break_label: Option<u32>,
    ) -> bool {
        match &stmt.kind {
            TypedStmtKind::Return(_)
            | TypedStmtKind::Continue(_)
            | TypedStmtKind::Nextcase { .. }
            | TypedStmtKind::Trap => true,
            TypedStmtKind::Break(lbl) | TypedStmtKind::BreakCatch(lbl) => {
                ignore_break_label != Some(*lbl)
            }
            TypedStmtKind::Expr(e) => match &e.kind {
                TypedExprKind::Builtin {
                    kind: crate::c3c::hir::C3Builtin::Trap,
                    ..
                }
                | TypedExprKind::Rethrow(_) => true,
                TypedExprKind::Call {
                    callee:
                        crate::c3c::hir::Callee::Direct(fid) | crate::c3c::hir::Callee::Extern(fid),
                    ..
                } => self.fn_sigs[fid.0 as usize].is_noreturn,
                TypedExprKind::BlockExpr { stmts, .. } => stmts
                    .iter()
                    .any(|s| self.stmt_always_exits(s, ignore_break_label)),
                _ => false,
            },
            TypedStmtKind::Block(stmts) | TypedStmtKind::FlatBlock(stmts) => stmts
                .iter()
                .any(|s| self.stmt_always_exits(s, ignore_break_label)),
            TypedStmtKind::If {
                then_br,
                else_br: Some(eb),
                ..
            } => {
                self.stmt_always_exits(then_br, ignore_break_label)
                    && self.stmt_always_exits(eb, ignore_break_label)
            }
            _ => false,
        }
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
                if let crate::c3c::ast::ExprKind::Call { callee, args, .. } = &e.kind
                    && let crate::c3c::ast::ExprKind::Ident(ref cname) = callee.kind
                    && cname == "$expand"
                    && args.len() == 1
                {
                    if self.macro_depth >= 32 {
                        self.err(span, "$expand recursion depth limit exceeded");
                    } else if let Some(ConstVal::String(bytes)) =
                        self.eval_const_expr(&args[0].value)
                        && let Ok(src) = core::str::from_utf8(&bytes)
                        && let Ok(parsed) = crate::c3c::parser::parse_stmts_snippet(src)
                    {
                        self.macro_depth += 1;
                        let checked = self.check_stmt_list(&parsed);
                        self.macro_depth -= 1;
                        return TypedStmt {
                            kind: TypedStmtKind::Block(checked),
                            span,
                        };
                    }
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    };
                }
                if let crate::c3c::ast::ExprKind::Ident(n) = &e.kind
                    && n.starts_with('$')
                    && (self.ct_var_env.contains_key(n) || self.ct_type_env.contains_key(n))
                {
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    };
                }
                if self.is_ct_mutation_expr(e) {
                    self.exec_ct_step(e);
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span,
                    };
                }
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
                    is_break_only: false,
                    scrut_ty: None,
                });
                let tbody = self.check_stmt(body);
                let tcond = cond.as_ref().map(|c| {
                    let ce = self.check_expr(c, Some(TypeId::BOOL));
                    self.coerce_to_bool(ce)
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
            StmtKind::Defer {
                kind,
                catch_var,
                body,
            } => {
                let (catch_local, tbody) = if let Some(vname) = catch_var {
                    self.scopes.push(BTreeMap::new());
                    let lid = self.alloc_local(vname.clone(), TypeId::FAULT, false);
                    self.bind_local(vname.clone(), lid);
                    let tb = self.check_stmt(body);
                    self.scopes.pop();
                    (Some(lid), tb)
                } else {
                    (None, self.check_stmt(body))
                };
                TypedStmt {
                    kind: TypedStmtKind::Defer {
                        kind: *kind,
                        catch_local,
                        body: Box::new(tbody),
                    },
                    span,
                }
            }
            StmtKind::Assert { cond, msg, args } => {
                self.build_assert_check(cond, msg.as_ref(), args, span)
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
                    kind: TypedStmtKind::FlatBlock(checked),
                    span,
                }
            }
            StmtKind::CtFor {
                init,
                cond,
                step,
                body,
            } => {
                let mut loop_vars: Vec<(String, Option<ConstVal>, Option<TypeId>)> = Vec::new();
                if let Some(init_stmt) = init {
                    let mut init_list: Vec<&Stmt> = Vec::new();
                    match &init_stmt.kind {
                        StmtKind::Block(stmts) => {
                            for s in stmts {
                                init_list.push(s);
                            }
                        }
                        _ => init_list.push(init_stmt),
                    }
                    for s in init_list {
                        match &s.kind {
                            StmtKind::VarDecl(vd) => {
                                let prev_v = self.ct_var_env.get(&vd.name).cloned();
                                let prev_t = self.ct_var_types.get(&vd.name).copied();
                                loop_vars.push((vd.name.clone(), prev_v, prev_t));
                                let val = vd
                                    .init
                                    .as_ref()
                                    .and_then(|e| self.eval_const_expr(e))
                                    .unwrap_or(ConstVal::Int(0));
                                self.ct_var_env.insert(vd.name.clone(), val);
                                self.ct_var_types.remove(&vd.name);
                            }
                            StmtKind::Expr(e) => self.exec_ct_step(e),
                            _ => {}
                        }
                    }
                }
                let mut out = Vec::new();
                for iter in 0..=65536 {
                    if let Some(c) = cond {
                        let err_c = self.errors.len();
                        let ok = self
                            .eval_const_expr(c)
                            .map(|v| const_is_truthy(&v))
                            .unwrap_or(false);
                        if self.errors.len() > err_c || !ok {
                            break;
                        }
                    }
                    if iter == 65536 {
                        self.err(span, "Too many iterations in '$for'.");
                        break;
                    }
                    let err_before = self.errors.len();
                    for s in body {
                        out.push(self.check_stmt(s));
                    }
                    if self.errors.len() > err_before {
                        break;
                    }
                    if let Some(st) = step {
                        self.exec_ct_step(st);
                    }
                }
                for (name, prev_v, prev_t) in loop_vars.into_iter().rev() {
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
                TypedStmt {
                    kind: TypedStmtKind::FlatBlock(out),
                    span,
                }
            }
            StmtKind::CtForeach {
                idx_var,
                val_var,
                iterable,
                body,
            } => self.check_ct_foreach_stmt(idx_var.as_ref(), val_var, iterable, body, span),
            StmtKind::CtSwitch {
                expr,
                cases,
                default,
            } => {
                let mut chosen: Option<&[Stmt]> = None;
                if let Some(scrut) = expr {
                    if let Some((sty, sv)) = self.eval_const_typed(scrut) {
                        for (pats, stmts) in cases {
                            if pats.iter().any(|p| self.ct_case_matches(p, &sv, Some(sty))) {
                                chosen = Some(stmts);
                                break;
                            }
                        }
                    }
                } else {
                    for (pats, stmts) in cases {
                        if pats.iter().any(|p| self.ct_case_is_truthy(p)) {
                            chosen = Some(stmts);
                            break;
                        }
                    }
                }
                let checked = self.check_stmt_list(chosen.unwrap_or(default.as_slice()));
                TypedStmt {
                    kind: TypedStmtKind::FlatBlock(checked),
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
            StmtKind::CtError(msg) => {
                let text = self
                    .eval_const_expr(msg)
                    .and_then(|v| match v {
                        ConstVal::String(b) => String::from_utf8(b).ok(),
                        _ => None,
                    })
                    .unwrap_or_else(|| String::from("$error"));
                self.err(span, text);
                TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span,
                }
            }
            StmtKind::InlineAsm {
                template,
                outputs,
                inputs,
                clobbers,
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
                        clobbers: clobbers.clone(),
                    },
                    span,
                }
            }
        }
    }

    fn check_ct_foreach_stmt(
        &mut self,
        idx_var: Option<&String>,
        val_var: &String,
        iterable: &crate::c3c::ast::Expr,
        body: &[Stmt],
        span: Span,
    ) -> TypedStmt {
        let enum_item_ty = self.ct_foreach_enum_item_ty(iterable);
        let items = self.eval_ct_iterable(iterable);
        let prev_idx_v = idx_var.and_then(|k| self.ct_var_env.get(k).cloned());
        let prev_idx_t = idx_var.and_then(|k| self.ct_var_types.get(k).copied());
        let prev_val_v = self.ct_var_env.get(val_var).cloned();
        let prev_val_t = self.ct_var_types.get(val_var).copied();
        let mut out = Vec::new();
        for (i, item) in items.into_iter().enumerate() {
            if let Some(iv) = idx_var {
                self.ct_var_env.insert(iv.clone(), ConstVal::Int(i as i128));
                self.ct_var_types.remove(iv);
            }
            self.ct_var_env.insert(val_var.clone(), item);
            if let Some(etid) = enum_item_ty {
                self.ct_var_types.insert(val_var.clone(), etid);
            } else {
                self.ct_var_types.remove(val_var);
            }
            for s in body {
                out.push(self.check_stmt(s));
            }
        }
        if let Some(v) = prev_val_v {
            self.ct_var_env.insert(val_var.clone(), v);
        } else {
            self.ct_var_env.remove(val_var);
        }
        if let Some(t) = prev_val_t {
            self.ct_var_types.insert(val_var.clone(), t);
        } else {
            self.ct_var_types.remove(val_var);
        }
        if let Some(iv) = idx_var {
            if let Some(v) = prev_idx_v {
                self.ct_var_env.insert(iv.clone(), v);
            } else {
                self.ct_var_env.remove(iv);
            }
            if let Some(t) = prev_idx_t {
                self.ct_var_types.insert(iv.clone(), t);
            } else {
                self.ct_var_types.remove(iv);
            }
        }
        TypedStmt {
            kind: TypedStmtKind::FlatBlock(out),
            span,
        }
    }

    fn ct_zero_elem(&self, elem_ty: TypeId) -> ConstVal {
        let u = self.types.underlying_repr(elem_ty);
        if self.types.is_slice(u) {
            ConstVal::String(Vec::new())
        } else {
            match self.types.get(u).kind {
                TypeKind::Bool => ConstVal::Bool(false),
                TypeKind::Float { .. } => ConstVal::Float(0.0),
                TypeKind::Int { signed: false, .. } => ConstVal::Uint(0),
                TypeKind::Ptr(_) | TypeKind::FnPtr { .. } => ConstVal::Null,
                _ => ConstVal::Int(0),
            }
        }
    }

    fn resolve_local_type_with_init(
        &mut self,
        te: &TypeExpr,
        init: Option<&crate::c3c::ast::Expr>,
    ) -> TypeId {
        if let TypeExprKind::Optional(ref inner) = te.kind {
            let inner_ty = self.resolve_local_type_with_init(inner, init);
            return self.types.make_optional(inner_ty);
        }
        if let TypeExprKind::InferredArray(ref elem_te)
        | TypeExprKind::InferredVector(ref elem_te) = te.kind
        {
            let is_vec = matches!(te.kind, TypeExprKind::InferredVector(_));
            let elem_ty = self.resolve_type(elem_te);
            let len = match init.map(|e| &e.kind) {
                Some(
                    crate::c3c::ast::ExprKind::InitList(elems)
                    | crate::c3c::ast::ExprKind::TypedInit { elems, .. },
                ) => {
                    let mut count = 0u64;
                    for el in elems {
                        if let crate::c3c::ast::ExprKind::CtVasplat(ref range) = el.value.kind {
                            count +=
                                self.vasplat_range_indices(range.as_ref(), el.span).len() as u64;
                        } else {
                            count += 1;
                        }
                    }
                    count
                }
                Some(crate::c3c::ast::ExprKind::VectorLit(elems)) => elems.len() as u64,
                Some(crate::c3c::ast::ExprKind::StringLit(b))
                | Some(crate::c3c::ast::ExprKind::BytesLit(b)) => {
                    let esz = self.types.size_of(elem_ty).max(1);
                    (b.len() as u64) / esz
                }
                _ => {
                    if let Some(init_e) = init {
                        let peek_ty = self.resolve_type_or_expr_type(init_e);
                        if let Some((_, n)) = self
                            .types
                            .array_info(peek_ty)
                            .or_else(|| self.types.vector_info(peek_ty))
                        {
                            n
                        } else if let Some(cv) = self.eval_const_expr(init_e) {
                            match cv {
                                ConstVal::Bytes(b) | ConstVal::String(b) => {
                                    let esz = self.types.size_of(elem_ty).max(1);
                                    (b.len() as u64) / esz
                                }
                                ConstVal::List(items) => items.len() as u64,
                                _ => u64::from(is_vec),
                            }
                        } else {
                            u64::from(is_vec)
                        }
                    } else {
                        u64::from(is_vec)
                    }
                }
            };
            if is_vec {
                let checked_len = if init.is_some() {
                    self.check_inferred_seq_len(len, true, te.span)
                } else {
                    len.max(1)
                };
                self.types.make_vector(elem_ty, checked_len)
            } else {
                let checked_len = if init.is_some() {
                    self.check_inferred_seq_len(len, false, te.span)
                } else {
                    len
                };
                self.types.make_array(elem_ty, checked_len)
            }
        } else {
            self.resolve_type(te)
        }
    }

    fn check_local_var(&mut self, vd: &VarDecl) -> TypedStmt {
        if !self.attrs_enabled(&vd.attrs) {
            return TypedStmt {
                kind: TypedStmtKind::Nop,
                span: vd.span,
            };
        }
        if vd.name.starts_with('$') && !vd.is_static && !vd.is_tlocal {
            let rest = &vd.name[1..];
            // Compile-time type variable: `var $FunctionType = $Typeof(...);` or `var $Rep;`
            if rest.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                let tid = if let Some(ref init_e) = vd.init {
                    match self.eval_const_expr(init_e) {
                        Some(ConstVal::Typeid(raw)) => self
                            .find_type_by_stable_id(raw)
                            .unwrap_or_else(|| self.resolve_typeof_preserving_fn(init_e)),
                        _ => self.resolve_typeof_preserving_fn(init_e),
                    }
                } else {
                    TypeId::INT
                };
                self.ct_type_env.insert(vd.name.clone(), tid);
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            }
            // Compile-time value variable: `var $x = ...;`, `typeid[] $types = {};`, `sz $i = 0;`
            let is_untyped_list_decl = vd.ty.as_ref().is_some_and(|te| {
                matches!(
                    &te.kind,
                    TypeExprKind::Named { path, generic_args }
                        if generic_args.is_empty() && path.len() == 1 && path[0] == "untypedlist"
                )
            });
            if let Some(ref init_e) = vd.init {
                let declared_ty = if is_untyped_list_decl {
                    None
                } else {
                    vd.ty.as_ref().map(|t| self.resolve_type(t))
                };
                if let Some(dt) = declared_ty
                    && let Some((elem_ty, arr_len)) = self
                        .types
                        .array_info(dt)
                        .or_else(|| self.types.vector_info(dt))
                    && let crate::c3c::ast::ExprKind::InitList(elems) = &init_e.kind
                    && elems
                        .iter()
                        .all(|el| el.designator.is_none() && !el.is_splat)
                {
                    let mut items = Vec::with_capacity(arr_len as usize);
                    let mut ok = true;
                    for el in elems {
                        if let Some(cv) = self.eval_const_expr(&el.value) {
                            items.push(cv);
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    if ok && (items.len() as u64) <= arr_len {
                        let zero = self.ct_zero_elem(elem_ty);
                        items.resize(arr_len as usize, zero);
                        self.ct_var_env
                            .insert(vd.name.clone(), ConstVal::List(items));
                        self.ct_var_types.insert(vd.name.clone(), dt);
                        return TypedStmt {
                            kind: TypedStmtKind::Nop,
                            span: vd.span,
                        };
                    }
                }
                if declared_ty.is_none()
                    && matches!(init_e.kind, crate::c3c::ast::ExprKind::InitList(_))
                    && let Some(val) = self.eval_const_expr(init_e)
                {
                    self.ct_var_env.insert(vd.name.clone(), val);
                    self.ct_var_types.remove(&vd.name);
                    self.ct_untyped_vars.insert(vd.name.clone());
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span: vd.span,
                    };
                }
                if let Some(dt) = declared_ty
                    && let Some(val) = self.eval_const_for_type(init_e, dt)
                {
                    self.ct_var_env.insert(vd.name.clone(), val);
                    self.ct_var_types.insert(vd.name.clone(), dt);
                    self.ct_untyped_vars.remove(&vd.name);
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span: vd.span,
                    };
                }
                if let Some((eval_ty, val)) = self.eval_const_typed(init_e) {
                    let final_ty = declared_ty.unwrap_or(eval_ty);
                    self.ct_var_env.insert(vd.name.clone(), val);
                    self.ct_var_types.insert(vd.name.clone(), final_ty);
                    if declared_ty.is_none() {
                        self.ct_untyped_vars.insert(vd.name.clone());
                    } else {
                        self.ct_untyped_vars.remove(&vd.name);
                    }
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span: vd.span,
                    };
                }
                if let crate::c3c::ast::ExprKind::Field { base, name } = &init_e.kind
                    && let Some(owner_tid) = self.try_resolve_expr_as_type_id(base)
                    && let Some(mval) = self.resolve_type_member_const(owner_tid, name)
                {
                    self.ct_var_env.insert(vd.name.clone(), mval);
                    self.ct_var_types.remove(&vd.name);
                    self.ct_untyped_vars.insert(vd.name.clone());
                    return TypedStmt {
                        kind: TypedStmtKind::Nop,
                        span: vd.span,
                    };
                }
            } else {
                let declared_ty = if is_untyped_list_decl {
                    None
                } else {
                    vd.ty.as_ref().map(|t| self.resolve_type(t))
                };
                let init_val = if is_untyped_list_decl {
                    ConstVal::List(Vec::new())
                } else if let Some(dt) = declared_ty
                    && let Some((elem_ty, arr_len)) = self
                        .types
                        .array_info(dt)
                        .or_else(|| self.types.vector_info(dt))
                {
                    let zero = self.ct_zero_elem(elem_ty);
                    ConstVal::List(alloc::vec![zero; arr_len as usize])
                } else {
                    ConstVal::Int(0)
                };
                self.ct_var_env.insert(vd.name.clone(), init_val);
                if let Some(dt) = declared_ty {
                    self.ct_var_types.insert(vd.name.clone(), dt);
                    self.ct_untyped_vars.remove(&vd.name);
                } else {
                    self.ct_var_types.remove(&vd.name);
                    self.ct_untyped_vars.insert(vd.name.clone());
                }
                return TypedStmt {
                    kind: TypedStmtKind::Nop,
                    span: vd.span,
                };
            }
        }
        let resolved_ty = vd
            .ty
            .as_ref()
            .map(|te| self.resolve_local_type_with_init(te, vd.init.as_ref()));

        if vd.is_static || vd.is_tlocal {
            if vd.is_tlocal && self.is_compiler_rt_mod(&self.cur_mod) {
                self.err(vd.span, "Thread locals may not be used in compiler-rt.");
            }
            if super::has_attr(&vd.attrs, "export") {
                self.err(
                    vd.span,
                    "'@export' is not a valid local static variable attribute.",
                );
            }
            if vd.no_init
                && let Some(t) = resolved_ty
                && self.type_requires_mustinit(t)
            {
                self.err(
                    vd.span,
                    format!(
                        "`{}` requires initialization ('@mustinit'); remove '@noinit'.",
                        self.types.type_name(t)
                    ),
                );
            }
            return self.check_static_local_var(vd, resolved_ty);
        }

        let prebound_lid = if let Some(t) = resolved_ty
            && !self.types.array_info(t).is_some_and(|(_, n)| n == 0)
            && self.lookup_scope(&vd.name).is_none()
            && self.lookup_global_in_scope(&vd.name).is_none()
            && self.lookup_const_in_scope(&vd.name).is_none()
        {
            let lid = self.alloc_local(vd.name.clone(), t, false);
            self.bind_local(vd.name.clone(), lid);
            Some(lid)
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

        if vd.no_init && self.type_requires_mustinit(ty) {
            self.err(
                vd.span,
                format!(
                    "`{}` requires initialization ('@mustinit'); remove '@noinit'.",
                    self.types.type_name(ty)
                ),
            );
        }
        let lid = if let Some(existing) = prebound_lid {
            existing
        } else {
            let lid = self.alloc_local(vd.name.clone(), ty, false);
            self.bind_local(vd.name.clone(), lid);
            lid
        };
        if !vd.attrs.is_empty() {
            let ltags: Vec<crate::c3c::ast::Attribute> = self
                .expand_attrs(&vd.attrs)
                .into_iter()
                .filter(|a| a.name == "tag")
                .collect();
            if !ltags.is_empty() {
                self.local_tags.insert(lid, ltags);
            }
        }
        if vd.is_const
            && let Some(ref init_e) = vd.init
            && let Some(cv) = self
                .eval_const_for_type(init_e, ty)
                .or_else(|| self.eval_const_expr(init_e))
        {
            self.local_const_vals.insert(lid, cv);
        }
        TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: lid,
                init,
                zero_init: !vd.no_init,
            },
            span: vd.span,
        }
    }

    fn check_static_local_var(&mut self, vd: &VarDecl, resolved_ty: Option<TypeId>) -> TypedStmt {
        let span = vd.span;
        let prev_ginit = self.in_global_init;
        self.in_global_init = true;
        let (ty, const_init, runtime_init) = match (resolved_ty, &vd.init) {
            (Some(t), Some(init_e)) => {
                if let Some(cv) = self.eval_const_for_type(init_e, t) {
                    if let ConstVal::String(bytes) = &cv
                        && self.types.is_slice(t)
                    {
                        (t, GlobalInit::StringSlice(bytes.clone()), None)
                    } else if let Some(bytes) = self.serialize_const_bytes(&cv, t) {
                        (t, GlobalInit::Bytes(bytes), None)
                    } else {
                        let checked = self.check_expr(init_e, Some(t));
                        let coerced = self.coerce_expr(checked, t);
                        (t, GlobalInit::Zero, Some(coerced))
                    }
                } else {
                    let checked = self.check_expr(init_e, Some(t));
                    let coerced = self.coerce_expr(checked, t);
                    (t, GlobalInit::Zero, Some(coerced))
                }
            }
            (Some(t), None) => (t, GlobalInit::Zero, None),
            (None, Some(init_e)) => {
                let checked = self.check_expr(init_e, None);
                let t = checked.ty;
                if let Some(cv) = self.eval_const_for_type(init_e, t) {
                    if let ConstVal::String(bytes) = &cv
                        && self.types.is_slice(t)
                    {
                        (t, GlobalInit::StringSlice(bytes.clone()), None)
                    } else if let Some(bytes) = self.serialize_const_bytes(&cv, t) {
                        (t, GlobalInit::Bytes(bytes), None)
                    } else {
                        (t, GlobalInit::Zero, Some(checked))
                    }
                } else {
                    (t, GlobalInit::Zero, Some(checked))
                }
            }
            (None, None) => {
                self.err(span, "`var` declaration requires an initializer");
                (TypeId::INT, GlobalInit::Zero, None)
            }
        };
        self.in_global_init = prev_ginit;

        let gid = GlobalId(self.globals.len() as u32);
        let mod_clean = self.cur_mod.replace("::", "_");
        let link_name = format!("__c3_static_{mod_clean}_{}_{}", vd.name, gid.0);
        self.globals.push(GlobalInfo {
            id: gid,
            name: vd.name.clone(),
            link_name,
            ty,
            is_const: vd.is_const && runtime_init.is_none(),
            is_tlocal: vd.is_tlocal,
            is_extern: false,
            is_exported: false,
            is_external_linkage: false,
            is_stdlib: super::is_stdlib_module_name(&self.cur_mod),
        });
        self.global_inits.push(Some(const_init));
        self.scopes
            .last_mut()
            .unwrap()
            .insert(vd.name.clone(), ScopeBinding::StaticGlobal(gid));

        if let Some(init_expr) = runtime_init {
            let guard_id = GlobalId(self.globals.len() as u32);
            let guard_link = format!("__c3_static_guard_{mod_clean}_{}_{}", vd.name, guard_id.0);
            self.globals.push(GlobalInfo {
                id: guard_id,
                name: format!("__guard_{}", vd.name),
                link_name: guard_link,
                ty: TypeId::BOOL,
                is_const: false,
                is_tlocal: vd.is_tlocal,
                is_extern: false,
                is_exported: false,
                is_external_linkage: false,
                is_stdlib: super::is_stdlib_module_name(&self.cur_mod),
            });
            self.global_inits.push(Some(GlobalInit::Zero));

            let guard_ref = TypedExpr {
                kind: TypedExprKind::Global(guard_id),
                ty: TypeId::BOOL,
                span,
            };
            let not_init = TypedExpr {
                kind: TypedExprKind::Unary {
                    op: crate::c3c::hir::TypedUnaryOp::LogNot,
                    expr: Box::new(guard_ref.clone()),
                },
                ty: TypeId::BOOL,
                span,
            };
            let set_guard = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(guard_ref),
                        rhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Bool(true)),
                            ty: TypeId::BOOL,
                            span,
                        }),
                    },
                    ty: TypeId::BOOL,
                    span,
                }),
                span,
            };
            let set_val = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(TypedExpr {
                            kind: TypedExprKind::Global(gid),
                            ty,
                            span,
                        }),
                        rhs: Box::new(init_expr),
                    },
                    ty,
                    span,
                }),
                span,
            };
            TypedStmt {
                kind: TypedStmtKind::If {
                    label_id: None,
                    cond: not_init,
                    then_br: Box::new(TypedStmt {
                        kind: TypedStmtKind::Block(alloc::vec![set_val, set_guard]),
                        span,
                    }),
                    else_br: None,
                },
                span,
            }
        } else {
            TypedStmt {
                kind: TypedStmtKind::Nop,
                span,
            }
        }
    }

    fn check_contract_assert(&mut self, clause: &crate::c3c::ast::ContractClause) -> TypedStmt {
        self.build_contract_check(clause)
    }

    fn check_return_stmt(
        &mut self,
        opt_e: Option<&crate::c3c::ast::Expr>,
        span: Span,
    ) -> TypedStmt {
        if let Some(target) = self.macro_ret_stack.last() {
            let exit_label = target.exit_label;
            let want_ty = target.expected_ty.or(target.result_ty);
            let caller_hint = target.caller_hint;
            return match opt_e {
                None => {
                    if let Some(t) = self.macro_ret_stack.last_mut() {
                        t.used_return = true;
                    }
                    TypedStmt {
                        kind: TypedStmtKind::Break(exit_label),
                        span,
                    }
                }
                Some(e) => {
                    let void_opt = self.types.make_optional(TypeId::VOID);
                    let cur_expected = self.macro_ret_stack.last().and_then(|t| t.expected_ty);
                    let pre_result = self.macro_ret_stack.last().and_then(|t| t.result_ty);
                    if cur_expected.is_none()
                        && pre_result.is_none()
                        && matches!(&e.kind, crate::c3c::ast::ExprKind::InitList(elems) if elems.is_empty())
                    {
                        let lid = self
                            .macro_ret_stack
                            .last()
                            .and_then(|t| t.result_local)
                            .unwrap_or_else(|| {
                                self.alloc_local(String::from("__c3_macro_ret"), TypeId::INT, false)
                            });
                        if let Some(t) = self.macro_ret_stack.last_mut() {
                            t.result_local = Some(lid);
                            t.used_return = true;
                        }
                        return TypedStmt {
                            kind: TypedStmtKind::Break(exit_label),
                            span,
                        };
                    }
                    let hint = if cur_expected.is_none() && pre_result == Some(void_opt) {
                        None
                    } else if want_ty.is_some() {
                        want_ty
                    } else if matches!(
                        e.kind,
                        crate::c3c::ast::ExprKind::InitList(_)
                            | crate::c3c::ast::ExprKind::OptionalFault(_)
                            | crate::c3c::ast::ExprKind::Lambda { .. }
                    ) {
                        caller_hint
                    } else {
                        None
                    };
                    let checked = self.check_expr(e, hint);
                    let cur_result = self.macro_ret_stack.last().and_then(|t| t.result_ty);
                    let mut rty = cur_expected.or(cur_result).unwrap_or(checked.ty);
                    if cur_expected.is_none() {
                        if cur_result == Some(void_opt)
                            && checked.ty != void_opt
                            && checked.ty != TypeId::VOID
                        {
                            let inner = self.types.unwrap_optional(checked.ty);
                            rty = self.types.make_optional(inner);
                        } else if let Some(prev) = cur_result
                            && !self.types.is_optional(prev)
                            && (matches!(checked.kind, TypedExprKind::OptionalErr(_))
                                || self.types.is_optional(checked.ty))
                        {
                            rty = self.types.make_optional(prev);
                        }
                    }
                    let coerced = self.coerce_expr(checked, rty);
                    let existing_lid = self.macro_ret_stack.last().and_then(|t| t.result_local);
                    let lid = if rty == TypeId::VOID {
                        None
                    } else if let Some(l) = existing_lid {
                        if let Some(info) = self.cur_locals.get_mut(l.0 as usize)
                            && info.ty != rty
                        {
                            info.ty = rty;
                        }
                        Some(l)
                    } else {
                        Some(self.alloc_local(String::from("__c3_macro_ret"), rty, false))
                    };
                    if let Some(t) = self.macro_ret_stack.last_mut() {
                        t.result_ty = Some(rty);
                        if lid.is_some() {
                            t.result_local = lid;
                        }
                        t.used_return = true;
                    }
                    let is_err_ret = matches!(coerced.kind, TypedExprKind::OptionalErr(_));
                    let mut stmts = Vec::with_capacity(2);
                    if let Some(res_lid) = lid {
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(TypedExpr {
                                kind: TypedExprKind::Assign {
                                    lhs: Box::new(TypedExpr {
                                        kind: TypedExprKind::Local(res_lid),
                                        ty: rty,
                                        span,
                                    }),
                                    rhs: Box::new(coerced),
                                },
                                ty: rty,
                                span,
                            }),
                            span,
                        });
                        if self.types.is_optional(rty) && !is_err_ret {
                            stmts.push(TypedStmt {
                                kind: TypedStmtKind::If {
                                    label_id: None,
                                    cond: TypedExpr {
                                        kind: TypedExprKind::Binary {
                                            op: BinaryOp::Ne,
                                            lhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::OptionalFault(Box::new(
                                                    TypedExpr {
                                                        kind: TypedExprKind::Local(res_lid),
                                                        ty: rty,
                                                        span,
                                                    },
                                                )),
                                                ty: TypeId::FAULT,
                                                span,
                                            }),
                                            rhs: Box::new(TypedExpr {
                                                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                                ty: TypeId::FAULT,
                                                span,
                                            }),
                                        },
                                        ty: TypeId::BOOL,
                                        span,
                                    },
                                    then_br: Box::new(TypedStmt {
                                        kind: TypedStmtKind::BreakCatch(exit_label),
                                        span,
                                    }),
                                    else_br: None,
                                },
                                span,
                            });
                        }
                    } else {
                        stmts.push(TypedStmt {
                            kind: TypedStmtKind::Expr(coerced),
                            span,
                        });
                    }
                    stmts.push(TypedStmt {
                        kind: if is_err_ret {
                            TypedStmtKind::BreakCatch(exit_label)
                        } else {
                            TypedStmtKind::Break(exit_label)
                        },
                        span,
                    });
                    TypedStmt {
                        kind: TypedStmtKind::Block(stmts),
                        span,
                    }
                }
            };
        }
        let ret_ty = self.cur_fn_ret;
        let ensures = self.cur_fn_ensures.clone();
        match opt_e {
            None => {
                let ret_stmt = if self.types.is_optional(ret_ty)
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
                };
                if ensures.is_empty() {
                    return ret_stmt;
                }
                let mut stmts = Vec::with_capacity(ensures.len() + 1);
                for c in &ensures {
                    stmts.push(self.check_contract_assert(c));
                }
                stmts.push(ret_stmt);
                TypedStmt {
                    kind: TypedStmtKind::Block(stmts),
                    span,
                }
            }
            Some(e) => {
                let checked = self.check_expr(e, Some(ret_ty));
                let coerced = self.coerce_expr(checked, ret_ty);
                if ensures.is_empty() {
                    return TypedStmt {
                        kind: TypedStmtKind::Return(Some(coerced)),
                        span,
                    };
                }
                let ret_lid = self.alloc_local(String::from("__c3_ret_val"), ret_ty, false);
                let mut stmts = Vec::with_capacity(ensures.len() + 2);
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: ret_lid,
                        init: Some(coerced),
                        zero_init: false,
                    },
                    span,
                });
                self.scopes.push(BTreeMap::new());
                self.bind_local(String::from("__c3_ret_val"), ret_lid);
                if self.types.is_optional(ret_ty) {
                    let inner_ty = self.types.unwrap_optional(ret_ty);
                    let saved_unwrapped = self.unwrapped_opt_locals.clone();
                    self.unwrapped_opt_locals.insert(ret_lid, inner_ty);
                    let mut ensure_stmts = Vec::with_capacity(ensures.len());
                    for c in &ensures {
                        ensure_stmts.push(self.check_contract_assert(c));
                    }
                    self.unwrapped_opt_locals = saved_unwrapped;
                    let ok_cond = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: BinaryOp::Eq,
                            lhs: Box::new(TypedExpr {
                                kind: TypedExprKind::OptionalFault(Box::new(TypedExpr {
                                    kind: TypedExprKind::Local(ret_lid),
                                    ty: ret_ty,
                                    span,
                                })),
                                ty: TypeId::FAULT,
                                span,
                            }),
                            rhs: Box::new(TypedExpr {
                                kind: TypedExprKind::Const(ConstVal::Uint(0)),
                                ty: TypeId::FAULT,
                                span,
                            }),
                        },
                        ty: TypeId::BOOL,
                        span,
                    };
                    stmts.push(TypedStmt {
                        kind: TypedStmtKind::If {
                            label_id: None,
                            cond: ok_cond,
                            then_br: Box::new(TypedStmt {
                                kind: TypedStmtKind::Block(ensure_stmts),
                                span,
                            }),
                            else_br: None,
                        },
                        span,
                    });
                } else {
                    for c in &ensures {
                        stmts.push(self.check_contract_assert(c));
                    }
                }
                self.scopes.pop();
                stmts.push(TypedStmt {
                    kind: TypedStmtKind::Return(Some(TypedExpr {
                        kind: TypedExprKind::Local(ret_lid),
                        ty: ret_ty,
                        span,
                    })),
                    span,
                });
                TypedStmt {
                    kind: TypedStmtKind::Block(stmts),
                    span,
                }
            }
        }
    }

    fn check_if_stmt(
        &mut self,
        label: Option<String>,
        cond: &IfCond,
        then_br: &Stmt,
        else_br: Option<&Stmt>,
        span: Span,
    ) -> TypedStmt {
        let try_narrows = self.try_target_opt_locals(cond);
        let catch_narrows = self.catch_target_opt_locals(cond);
        self.scopes.push(BTreeMap::new());
        let cond_expr = match cond {
            IfCond::Expr(e) => {
                let ce = self.check_expr(e, Some(TypeId::BOOL));
                self.coerce_to_bool(ce)
            }
            IfCond::VarBind {
                ty,
                name,
                expr,
                extra,
            } => {
                let want = ty.as_ref().map(|t| self.resolve_type(t));
                let ce = self.check_expr(expr, want);
                let vty = want.unwrap_or(ce.ty);
                let coerced = self.coerce_expr(ce, vty);
                let lid = self.alloc_local(name.clone(), vty, false);
                self.bind_local(name.clone(), lid);
                let init_s = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(coerced),
                        zero_init: false,
                    },
                    span: expr.span,
                };
                let cond_val = if let Some(ex) = extra {
                    let ex_ce = self.check_expr(ex, Some(TypeId::BOOL));
                    self.coerce_to_bool(ex_ce)
                } else {
                    self.coerce_to_bool(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: vty,
                        span: expr.span,
                    })
                };
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init_s],
                        value: Some(Box::new(cond_val)),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
            IfCond::TryBind {
                ty,
                name,
                expr,
                chain,
            } => self.check_try_bind_cond(ty.as_ref(), name, expr, chain),
            IfCond::CatchBind {
                name,
                expr,
                extra_exprs,
            } => self.check_catch_bind_cond(name.as_ref(), expr, extra_exprs),
        };
        let label_id = label.map(|lbl| {
            let lid = self.alloc_label();
            self.loop_stack.push(LoopTarget {
                label: Some(lbl),
                label_id: lid,
                is_switch: false,
                is_break_only: true,
                scrut_ty: None,
            });
            lid
        });
        let before_if = self.unwrapped_opt_locals.clone();
        for &(lid, inner) in &try_narrows {
            self.unwrapped_opt_locals.insert(lid, inner);
        }
        let then_s = self.check_stmt(then_br);
        let after_then = self.unwrapped_opt_locals.clone();
        self.scopes.pop();
        self.unwrapped_opt_locals = before_if.clone();
        for &(lid, inner) in &catch_narrows {
            self.unwrapped_opt_locals.insert(lid, inner);
        }
        let else_s = else_br.map(|eb| Box::new(self.check_stmt(eb)));
        let after_else = self.unwrapped_opt_locals.clone();
        let then_exits = self.stmt_always_exits(&then_s, label_id);
        let else_exits = else_s
            .as_deref()
            .is_some_and(|eb| self.stmt_always_exits(eb, label_id));
        let mut merged = before_if;
        if !then_exits {
            merged.retain(|k, _| after_then.contains_key(k));
        }
        if !else_exits {
            merged.retain(|k, _| after_else.contains_key(k));
        }
        if !catch_narrows.is_empty() && then_exits {
            for &(lid, inner) in &catch_narrows {
                if else_s.is_none() || after_else.contains_key(&lid) {
                    merged.insert(lid, inner);
                }
            }
        } else if !try_narrows.is_empty() && else_exits {
            for &(lid, inner) in &try_narrows {
                if after_then.contains_key(&lid) {
                    merged.insert(lid, inner);
                }
            }
        }
        self.unwrapped_opt_locals = merged;
        if label_id.is_some() {
            self.loop_stack.pop();
        }
        TypedStmt {
            kind: TypedStmtKind::If {
                label_id,
                cond: cond_expr,
                then_br: Box::new(then_s),
                else_br: else_s,
            },
            span,
        }
    }

    fn check_catch_bind_cond(
        &mut self,
        name: Option<&String>,
        expr: &crate::c3c::ast::Expr,
        extra_exprs: &[crate::c3c::ast::Expr],
    ) -> TypedExpr {
        let lid = if let Some(n) = name {
            let id = self.alloc_local(n.clone(), TypeId::FAULT, false);
            self.bind_local(n.clone(), id);
            Some(id)
        } else if !extra_exprs.is_empty() {
            Some(self.alloc_local(String::from("__catch_tmp"), TypeId::FAULT, false))
        } else {
            None
        };
        let oe = self.check_expr(expr, None);
        let mut acc = TypedExpr {
            kind: TypedExprKind::CatchBind {
                local: lid,
                expr: Box::new(oe),
            },
            ty: TypeId::BOOL,
            span: expr.span,
        };
        for ex in extra_exprs {
            let next_oe = self.check_expr(ex, None);
            let next_cb = TypedExpr {
                kind: TypedExprKind::CatchBind {
                    local: lid,
                    expr: Box::new(next_oe),
                },
                ty: TypeId::BOOL,
                span: ex.span,
            };
            let merged_span = acc.span.merge(ex.span);
            acc = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogOr,
                    lhs: Box::new(acc),
                    rhs: Box::new(next_cb),
                },
                ty: TypeId::BOOL,
                span: merged_span,
            };
        }
        acc
    }

    fn check_single_try_bind(
        &mut self,
        ty: Option<&TypeExpr>,
        name: &str,
        bind_expr: &crate::c3c::ast::Expr,
    ) -> TypedExpr {
        let explicit_inner = ty.map(|t| self.resolve_type(t));
        let expected_opt = explicit_inner.map(|t| self.types.make_optional(t));
        let mut oe = self.check_expr(bind_expr, expected_opt);
        let inner_ty = if !self.types.is_optional(oe.ty) {
            self.err(
                bind_expr.span,
                format!(
                    "`try` requires an optional expression, got `{}`",
                    self.types.type_name(oe.ty)
                ),
            );
            let fallback = explicit_inner.unwrap_or(oe.ty);
            let lid = self.alloc_local(String::from(name), fallback, false);
            self.bind_local(String::from(name), lid);
            return TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Bool(false)),
                ty: TypeId::BOOL,
                span: bind_expr.span,
            };
        } else {
            let src_inner = self.types.unwrap_optional(oe.ty);
            if src_inner == TypeId::VOID {
                self.err(bind_expr.span, "cannot bind a value from `void?` optional");
                let fallback = explicit_inner.unwrap_or(TypeId::INT);
                let lid = self.alloc_local(String::from(name), fallback, false);
                self.bind_local(String::from(name), lid);
                return TypedExpr {
                    kind: TypedExprKind::Const(ConstVal::Bool(false)),
                    ty: TypeId::BOOL,
                    span: bind_expr.span,
                };
            }
            if let Some(want_inner) = explicit_inner {
                let want_opt = self.types.make_optional(want_inner);
                oe = self.coerce_expr(oe, want_opt);
                want_inner
            } else {
                src_inner
            }
        };
        let lid = self.alloc_local(String::from(name), inner_ty, false);
        self.bind_local(String::from(name), lid);
        TypedExpr {
            kind: TypedExprKind::TryBind {
                local: lid,
                expr: Box::new(oe),
            },
            ty: TypeId::BOOL,
            span: bind_expr.span,
        }
    }

    fn check_try_bind_cond(
        &mut self,
        ty: Option<&TypeExpr>,
        name: &str,
        expr: &crate::c3c::ast::Expr,
        chain: &[TryChainElem],
    ) -> TypedExpr {
        let (bind_expr, tail_cond) = if chain.is_empty()
            && let crate::c3c::ast::ExprKind::Binary {
                op: BinaryOp::LogAnd,
                ref lhs,
                ref rhs,
            } = expr.kind
        {
            (lhs.as_ref(), Some(rhs.as_ref()))
        } else {
            (expr, None)
        };
        let mut acc = self.check_single_try_bind(ty, name, bind_expr);
        if let Some(rhs_e) = tail_cond {
            let rc = self.check_expr(rhs_e, Some(TypeId::BOOL));
            let rc = self.coerce_to_bool(rc);
            acc = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogAnd,
                    lhs: Box::new(acc),
                    rhs: Box::new(rc),
                },
                ty: TypeId::BOOL,
                span: expr.span,
            };
        }
        for el in chain {
            let rhs = match el {
                TryChainElem::Bind {
                    ty: bty,
                    name: bname,
                    expr: bexpr,
                } => self.check_single_try_bind(bty.as_ref(), bname, bexpr),
                TryChainElem::Cond(ce) => {
                    let rc = self.check_expr(ce, Some(TypeId::BOOL));
                    self.coerce_to_bool(rc)
                }
            };
            let merged_span = acc.span.merge(rhs.span);
            acc = TypedExpr {
                kind: TypedExprKind::Binary {
                    op: BinaryOp::LogAnd,
                    lhs: Box::new(acc),
                    rhs: Box::new(rhs),
                },
                ty: TypeId::BOOL,
                span: merged_span,
            };
        }
        acc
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
                self.coerce_to_bool(ce)
            }
            IfCond::VarBind {
                ty,
                name,
                expr,
                extra,
            } => {
                let want = ty.as_ref().map(|t| self.resolve_type(t));
                let ce = self.check_expr(expr, want);
                let vty = want.unwrap_or(ce.ty);
                let coerced = self.coerce_expr(ce, vty);
                let lid = self.alloc_local(name.clone(), vty, false);
                self.bind_local(name.clone(), lid);
                let init_s = TypedStmt {
                    kind: TypedStmtKind::VarInit {
                        local: lid,
                        init: Some(coerced),
                        zero_init: false,
                    },
                    span: expr.span,
                };
                let cond_val = if let Some(ex) = extra {
                    let ex_ce = self.check_expr(ex, Some(TypeId::BOOL));
                    self.coerce_to_bool(ex_ce)
                } else {
                    self.coerce_to_bool(TypedExpr {
                        kind: TypedExprKind::Local(lid),
                        ty: vty,
                        span: expr.span,
                    })
                };
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![init_s],
                        value: Some(Box::new(cond_val)),
                    },
                    ty: TypeId::BOOL,
                    span: expr.span,
                }
            }
            IfCond::TryBind {
                ty,
                name,
                expr,
                chain,
            } => self.check_try_bind_cond(ty.as_ref(), name, expr, chain),
            IfCond::CatchBind {
                name,
                expr,
                extra_exprs,
            } => self.check_catch_bind_cond(name.as_ref(), expr, extra_exprs),
        };
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
            is_break_only: false,
            scrut_ty: None,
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
        let init_s = init.map(|s| match &s.kind {
            StmtKind::Block(stmts) => TypedStmt {
                kind: TypedStmtKind::Block(self.check_stmt_list(stmts)),
                span: s.span,
            },
            _ => self.check_stmt(s),
        });
        let cond_e = cond.map(|c| {
            // `for (init; T name = expr; step)` binds `name` in the loop's scope (visible in body & step).
            if let crate::c3c::ast::ExprKind::StmtExpr(ref stmts) = c.kind
                && stmts.len() == 2
                && let StmtKind::VarDecl(ref vd) = stmts[0].kind
                && let StmtKind::Expr(ref tail_e) = stmts[1].kind
            {
                let decl_stmt = self.check_local_var(vd);
                let te = self.check_expr(tail_e, Some(TypeId::BOOL));
                let cond_bool = self.coerce_to_bool(te);
                TypedExpr {
                    kind: TypedExprKind::BlockExpr {
                        stmts: alloc::vec![decl_stmt],
                        value: Some(Box::new(cond_bool)),
                    },
                    ty: TypeId::BOOL,
                    span: c.span,
                }
            } else {
                let ce = self.check_expr(c, Some(TypeId::BOOL));
                self.coerce_to_bool(ce)
            }
        });
        let step_e = step.map(|s| self.check_expr(s, None));
        let lid = self.alloc_label();
        self.loop_stack.push(LoopTarget {
            label,
            label_id: lid,
            is_switch: false,
            is_break_only: false,
            scrut_ty: None,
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
        let declared_elem_ty = elem_ty_expr.map(|te| self.resolve_type(te));
        let coll_expected = if let crate::c3c::ast::ExprKind::InitList(ref elems) = collection.kind
            && let Some(et) = declared_elem_ty
        {
            Some(self.types.make_array(et, elems.len() as u64))
        } else {
            None
        };
        let coll = self.check_expr(collection, coll_expected);
        let coll_ty = coll.ty;
        if self.is_fam_array_type(self.types.unwrap_distinct(coll_ty)) {
            self.err(
                collection.span,
                "It is not possible to enumerate over a flexible array member.",
            );
        }
        // For fixed arrays / operator containers that are lvalues, store a pointer instead of
        // copying so `foreach (&x : arr)` mutates in place and `@operator(&[])` takes `&self`.
        let capture_by_ptr = (self.types.array_info(coll_ty).is_some()
            || self.types.vector_info(coll_ty).is_some()
            || self
                .find_operator(coll_ty, crate::c3c::sema::OperatorKind::Len)
                .is_some())
            && !self.types.is_ptr(coll_ty)
            && matches!(
                coll.kind,
                TypedExprKind::Local(_)
                    | TypedExprKind::Global(_)
                    | TypedExprKind::Deref(_)
                    | TypedExprKind::Field { bitfield: None, .. }
                    | TypedExprKind::Index { .. }
            );
        let (stored_ty, stored_init) = if capture_by_ptr {
            let pty = self.types.make_ptr(coll_ty);
            (
                pty,
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(coll)),
                    ty: pty,
                    span,
                },
            )
        } else {
            (coll_ty, coll)
        };
        // Materialize collection (or pointer to it) in a local so it is evaluated once.
        let coll_local = self.alloc_local(String::from("__fe_coll"), stored_ty, false);
        let init_coll = TypedStmt {
            kind: TypedStmtKind::VarInit {
                local: coll_local,
                init: Some(stored_init),
                zero_init: false,
            },
            span,
        };

        let (coll_elem_ty, len_expr, access, op_idx_ty) =
            self.foreach_collection_info(coll_local, stored_ty, elem_by_ref, span);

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
                .or(op_idx_ty)
                .unwrap_or(TypeId::ISZ);
            if !self.types.is_int(ity)
                && !matches!(
                    self.types.get(self.types.unwrap_distinct(ity)).kind,
                    crate::c3c::types::TypeKind::Enum(_)
                )
            {
                self.err(
                    span,
                    format!(
                        "Index variable must be an integer or enum type, not '{}'.",
                        self.types.type_name(ity)
                    ),
                );
            }
            let user_idx = self.alloc_local(idx_name.clone(), ity, false);
            self.bind_local(idx_name.clone(), user_idx);
            let raw_idx = TypedExpr {
                kind: TypedExprKind::Local(idx_local),
                ty: TypeId::USZ,
                span,
            };
            let val = self.cast_internal(raw_idx, ity);
            body_prefix.push(TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: user_idx,
                    init: Some(val),
                    zero_init: false,
                },
                span,
            });
        }

        let idx_ref = TypedExpr {
            kind: TypedExprKind::Local(idx_local),
            ty: TypeId::USZ,
            span,
        };
        let op_idx_arg = if let Some(ety) = op_idx_ty {
            TypedExpr {
                kind: TypedExprKind::Cast {
                    expr: Box::new(idx_ref.clone()),
                    from: TypeId::USZ,
                    to: ety,
                },
                ty: ety,
                span,
            }
        } else {
            idx_ref.clone()
        };
        let (bind_ty, bind_init) = match access {
            ForeachAccess::Ptr(base_ptr_expr) => {
                let elem_sz = self.types.size_of(coll_elem_ty);
                let elem_lval = TypedExpr {
                    kind: TypedExprKind::Index {
                        base: Box::new(base_ptr_expr),
                        index: Box::new(idx_ref),
                        elem_size: elem_sz,
                        bound: None,
                    },
                    ty: coll_elem_ty,
                    span,
                };
                if elem_by_ref {
                    let raw_pty = self.types.make_ptr(coll_elem_ty);
                    let target_pty = match declared_elem_ty {
                        Some(dt) if self.types.is_ptr(dt) => dt,
                        Some(dt) => self.types.make_ptr(dt),
                        None => raw_pty,
                    };
                    let addr = TypedExpr {
                        kind: TypedExprKind::AddrOf(Box::new(elem_lval)),
                        ty: raw_pty,
                        span,
                    };
                    (target_pty, self.coerce_expr(addr, target_pty))
                } else {
                    let target_ty = declared_elem_ty.unwrap_or(coll_elem_ty);
                    (target_ty, self.coerce_expr(elem_lval, target_ty))
                }
            }
            ForeachAccess::OpIndexRef(coll_obj, ref_fid) => {
                let ptr_call =
                    self.build_operator_call(ref_fid, coll_obj, alloc::vec![op_idx_arg], span);
                if elem_by_ref {
                    let target_pty = match declared_elem_ty {
                        Some(dt) if self.types.is_ptr(dt) => dt,
                        Some(dt) => self.types.make_ptr(dt),
                        None => ptr_call.ty,
                    };
                    (target_pty, self.coerce_expr(ptr_call, target_pty))
                } else {
                    let elem_val = TypedExpr {
                        kind: TypedExprKind::Deref(Box::new(ptr_call)),
                        ty: coll_elem_ty,
                        span,
                    };
                    let target_ty = declared_elem_ty.unwrap_or(coll_elem_ty);
                    (target_ty, self.coerce_expr(elem_val, target_ty))
                }
            }
            ForeachAccess::OpIndex(coll_obj, idx_fid) => {
                let elem_val =
                    self.build_operator_call(idx_fid, coll_obj, alloc::vec![op_idx_arg], span);
                let target_ty = declared_elem_ty.unwrap_or(coll_elem_ty);
                (target_ty, self.coerce_expr(elem_val, target_ty))
            }
        };
        let elem_local = self.alloc_local(String::from(elem_name), bind_ty, false);
        self.bind_local(String::from(elem_name), elem_local);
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
            is_break_only: false,
            scrut_ty: None,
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
        elem_by_ref: bool,
        span: Span,
    ) -> (TypeId, TypedExpr, ForeachAccess, Option<TypeId>) {
        let local_expr = TypedExpr {
            kind: TypedExprKind::Local(coll_local),
            ty: coll_ty,
            span,
        };
        // Auto-dereference pointer to collection (`&arr`, `List*`, `Slice*`, etc.)
        let (eff_expr, eff_ty, from_ptr) = if let Some(inner) = self.types.ptr_elem(coll_ty) {
            (
                TypedExpr {
                    kind: TypedExprKind::Deref(Box::new(local_expr.clone())),
                    ty: inner,
                    span,
                },
                inner,
                Some(local_expr.clone()),
            )
        } else {
            (local_expr, coll_ty, None)
        };
        if let Some(elem) = self.types.slice_elem(eff_ty) {
            let pty = self.types.make_ptr(elem);
            let len = TypedExpr {
                kind: TypedExprKind::SliceLen(Box::new(eff_expr.clone())),
                ty: TypeId::USZ,
                span,
            };
            let ptr = TypedExpr {
                kind: TypedExprKind::SlicePtr(Box::new(eff_expr)),
                ty: pty,
                span,
            };
            return (elem, len, ForeachAccess::Ptr(ptr), None);
        }
        if let Some((elem, n)) = self
            .types
            .array_info(eff_ty)
            .or_else(|| self.types.vector_info(eff_ty))
        {
            let pty = self.types.make_ptr(elem);
            let len = TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Uint(u128::from(n))),
                ty: TypeId::USZ,
                span,
            };
            let ptr = if let Some(raw_ptr) = from_ptr {
                TypedExpr {
                    kind: TypedExprKind::Cast {
                        expr: Box::new(raw_ptr),
                        from: coll_ty,
                        to: pty,
                    },
                    ty: pty,
                    span,
                }
            } else {
                TypedExpr {
                    kind: TypedExprKind::AddrOf(Box::new(eff_expr)),
                    ty: pty,
                    span,
                }
            };
            return (elem, len, ForeachAccess::Ptr(ptr), None);
        }
        // User container implementing `@operator(len)` + `@operator(&[])` / `@operator([])`
        if let Some(len_fid) = self.find_operator(eff_ty, crate::c3c::sema::OperatorKind::Len) {
            let idx_ref_fid = self.find_operator(eff_ty, crate::c3c::sema::OperatorKind::IndexRef);
            let idx_fid = self.find_operator(eff_ty, crate::c3c::sema::OperatorKind::Index);
            let chosen = if elem_by_ref {
                idx_ref_fid.map(|f| (true, f))
            } else {
                idx_fid
                    .map(|f| (false, f))
                    .or_else(|| idx_ref_fid.map(|f| (true, f)))
            };
            if let Some((is_ref_op, op_fid)) = chosen {
                let len_call =
                    self.build_operator_call(len_fid, eff_expr.clone(), Vec::new(), span);
                let len = self.cast_internal(len_call, TypeId::USZ);
                let op_ret = self.fn_sigs[op_fid.0 as usize].ret;
                let raw_op_idx_ty = self.fn_sigs[op_fid.0 as usize].params.get(1).map(|p| p.ty);
                if let Some(pt) = raw_op_idx_ty
                    && !self.types.is_int(pt)
                    && !matches!(
                        self.types.get(self.types.unwrap_distinct(pt)).kind,
                        crate::c3c::types::TypeKind::Enum(_)
                    )
                {
                    self.err(
                        span,
                        "Only types indexed by integers or enums may be used with 'foreach'.",
                    );
                }
                let op_idx_ty = raw_op_idx_ty;
                let elem = if is_ref_op {
                    self.types.ptr_elem(op_ret).unwrap_or(op_ret)
                } else {
                    op_ret
                };
                let acc = if is_ref_op {
                    ForeachAccess::OpIndexRef(eff_expr, op_fid)
                } else {
                    ForeachAccess::OpIndex(eff_expr, op_fid)
                };
                return (elem, len, acc, op_idx_ty);
            }
        }
        // Struct with `.entries` pointer and `.size` / `.len` (e.g. `List{T}`)
        if let Some((e_off, e_ty, _)) = self.types.lookup_field(eff_ty, "entries")
            && let Some(elem) = self.types.ptr_elem(e_ty)
            && let Some((s_off, s_ty, _)) = self
                .types
                .lookup_field(eff_ty, "size")
                .or_else(|| self.types.lookup_field(eff_ty, "len"))
        {
            let len = self.cast_internal(
                TypedExpr {
                    kind: TypedExprKind::Field {
                        base: Box::new(eff_expr.clone()),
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
                    base: Box::new(eff_expr),
                    offset: e_off,
                    bitfield: None,
                },
                ty: e_ty,
                span,
            };
            return (elem, len, ForeachAccess::Ptr(ptr), None);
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
            ForeachAccess::Ptr(TypedExpr {
                kind: TypedExprKind::Const(ConstVal::Null),
                ty: TypeId::VOID_PTR,
                span,
            }),
            None,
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
            is_break_only: false,
            scrut_ty,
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
                            kind: TypedExprKind::Const(ConstVal::Typeid(
                                self.types.stable_typeid(tid),
                            )),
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
            self.coerce_to_bool(checked)
        }
    }

    fn check_nextcase_stmt(
        &mut self,
        label: Option<&str>,
        target: Option<&crate::c3c::ast::Expr>,
        is_default: bool,
        span: Span,
    ) -> TypedStmt {
        let sw = self
            .loop_stack
            .iter()
            .rev()
            .find(|l| {
                l.is_switch
                    && match label {
                        Some(name) => l.label.as_deref() == Some(name),
                        None => true,
                    }
            })
            .cloned();
        if let Some(l) = sw {
            let target_expr = if let Some(te) = target {
                if let Some(sty) = l.scrut_ty {
                    Some(self.check_switch_pattern_expr(te, Some(sty)))
                } else {
                    self.err(
                        span,
                        "`nextcase` with target expression requires a switch expression",
                    );
                    None
                }
            } else {
                None
            };
            TypedStmt {
                kind: TypedStmtKind::Nextcase {
                    label_id: l.label_id,
                    target_case: if is_default { Some(usize::MAX) } else { None },
                    target_expr,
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
            if !allow_switch && (l.is_switch || l.is_break_only) {
                continue;
            }
            if l.is_break_only && label.is_none() {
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
    fn is_ct_mutation_expr(&self, expr: &crate::c3c::ast::Expr) -> bool {
        use crate::c3c::ast::{AssignOp, ExprKind, TypeExprKind, UnaryOp};
        match &expr.kind {
            ExprKind::Assign { op, lhs, .. } => {
                if matches!(&lhs.kind, ExprKind::Ident(n) if n.starts_with('$')) {
                    return true;
                }
                *op == AssignOp::Assign
                    && matches!(
                        &lhs.kind,
                        ExprKind::TypeProp { ty, prop }
                            if prop == "typeid"
                                && matches!(
                                    &ty.kind,
                                    TypeExprKind::Named { path, generic_args }
                                        if generic_args.is_empty() && path.len() == 1
                                )
                    )
            }
            ExprKind::Unary { op, expr: sub } => {
                matches!(
                    op,
                    UnaryOp::PreInc | UnaryOp::PostInc | UnaryOp::PreDec | UnaryOp::PostDec
                ) && matches!(&sub.kind, ExprKind::Ident(n) if self.ct_var_env.contains_key(n))
            }
            _ => false,
        }
    }
}

enum ForeachAccess {
    Ptr(TypedExpr),
    OpIndex(TypedExpr, crate::c3c::hir::FnId),
    OpIndexRef(TypedExpr, crate::c3c::hir::FnId),
}

pub(crate) fn patch_macro_ret_stmts(
    stmts: &mut [TypedStmt],
    lid: LocalId,
    new_ty: TypeId,
    types: &crate::c3c::types::TypeTable,
) {
    for s in stmts {
        patch_macro_ret_stmt(s, lid, new_ty, types);
    }
}

fn patch_macro_ret_stmt(
    stmt: &mut TypedStmt,
    lid: LocalId,
    new_ty: TypeId,
    types: &crate::c3c::types::TypeTable,
) {
    match &mut stmt.kind {
        TypedStmtKind::Block(list) | TypedStmtKind::FlatBlock(list) => {
            patch_macro_ret_stmts(list, lid, new_ty, types)
        }
        TypedStmtKind::Expr(e) => patch_macro_ret_expr(e, lid, new_ty, types),
        TypedStmtKind::VarInit { init: Some(e), .. } => patch_macro_ret_expr(e, lid, new_ty, types),
        TypedStmtKind::If {
            cond,
            then_br,
            else_br,
            ..
        } => {
            patch_macro_ret_expr(cond, lid, new_ty, types);
            patch_macro_ret_stmt(then_br, lid, new_ty, types);
            if let Some(eb) = else_br {
                patch_macro_ret_stmt(eb, lid, new_ty, types);
            }
        }
        TypedStmtKind::Loop {
            cond, step, body, ..
        } => {
            if let Some(c) = cond {
                patch_macro_ret_expr(c, lid, new_ty, types);
            }
            if let Some(st) = step {
                patch_macro_ret_expr(st, lid, new_ty, types);
            }
            patch_macro_ret_stmt(body, lid, new_ty, types);
        }
        TypedStmtKind::DoWhile { body, cond, .. } => {
            patch_macro_ret_stmt(body, lid, new_ty, types);
            if let Some(c) = cond {
                patch_macro_ret_expr(c, lid, new_ty, types);
            }
        }
        TypedStmtKind::Switch { expr, cases, .. } => {
            if let Some(sc) = expr {
                patch_macro_ret_expr(sc, lid, new_ty, types);
            }
            for c in cases {
                patch_macro_ret_stmts(&mut c.stmts, lid, new_ty, types);
            }
        }
        TypedStmtKind::Defer { body, .. } => patch_macro_ret_stmt(body, lid, new_ty, types),
        TypedStmtKind::Return(Some(e)) | TypedStmtKind::Assert { cond: e, .. } => {
            patch_macro_ret_expr(e, lid, new_ty, types);
        }
        _ => {}
    }
}

fn patch_macro_ret_expr(
    expr: &mut TypedExpr,
    lid: LocalId,
    new_ty: TypeId,
    types: &crate::c3c::types::TypeTable,
) {
    match &mut expr.kind {
        TypedExprKind::Local(l) if *l == lid => {
            expr.ty = new_ty;
        }
        TypedExprKind::Assign { lhs, rhs } => {
            if matches!(lhs.kind, TypedExprKind::Local(l) if l == lid) && lhs.ty != new_ty {
                lhs.ty = new_ty;
                expr.ty = new_ty;
                if matches!(rhs.kind, TypedExprKind::OptionalErr(_)) {
                    rhs.ty = new_ty;
                } else if types.is_optional(new_ty) && !types.is_optional(rhs.ty) {
                    let old_rhs = core::mem::replace(
                        rhs.as_mut(),
                        TypedExpr {
                            kind: TypedExprKind::Const(ConstVal::Int(0)),
                            ty: TypeId::VOID,
                            span: expr.span,
                        },
                    );
                    *rhs.as_mut() = TypedExpr {
                        kind: TypedExprKind::OptionalOk(Box::new(old_rhs)),
                        ty: new_ty,
                        span: expr.span,
                    };
                }
            } else {
                patch_macro_ret_expr(lhs, lid, new_ty, types);
                patch_macro_ret_expr(rhs, lid, new_ty, types);
            }
        }
        TypedExprKind::BlockExpr { stmts, value } => {
            patch_macro_ret_stmts(stmts, lid, new_ty, types);
            if let Some(v) = value {
                patch_macro_ret_expr(v, lid, new_ty, types);
            }
        }
        TypedExprKind::OptionalFault(sub)
        | TypedExprKind::OptionalVal(sub)
        | TypedExprKind::OptionalOk(sub)
        | TypedExprKind::OptionalErr(sub)
        | TypedExprKind::Rethrow(sub)
        | TypedExprKind::ForceUnwrap(sub)
        | TypedExprKind::Deref(sub)
        | TypedExprKind::AddrOf(sub)
        | TypedExprKind::Bitcast(sub)
        | TypedExprKind::Unary { expr: sub, .. }
        | TypedExprKind::Cast { expr: sub, .. } => {
            patch_macro_ret_expr(sub, lid, new_ty, types);
        }
        TypedExprKind::Binary { lhs, rhs, .. } | TypedExprKind::OptionalOr { lhs, rhs } => {
            patch_macro_ret_expr(lhs, lid, new_ty, types);
            patch_macro_ret_expr(rhs, lid, new_ty, types);
        }
        TypedExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            patch_macro_ret_expr(cond, lid, new_ty, types);
            patch_macro_ret_expr(then_expr, lid, new_ty, types);
            patch_macro_ret_expr(else_expr, lid, new_ty, types);
        }
        TypedExprKind::Call { args, .. } | TypedExprKind::Builtin { args, .. } => {
            for a in args {
                patch_macro_ret_expr(a, lid, new_ty, types);
            }
        }
        _ => {}
    }
}
