//! Block body checking (`check_block_inner_ex`) and `let` statement orchestration.

mod helpers;
mod let_binding;
mod let_binding_apply;
mod let_binding_fallback;
mod let_binding_seed;
mod let_partial_check;
mod let_partial_seed;
mod let_pre_init;
mod let_tuple;
mod let_tuple_match;

use super::local_items::has_items;
use super::*;
use helpers::*;
pub(crate) use helpers::{patch_provisional_either_block, patch_provisional_either_expr};

pub(super) type ClosureSigHint = Option<(Vec<TypeId>, Option<TypeId>)>;

impl<'a> BodyChecker<'a> {
    pub(super) fn check_block_inner_ex(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
        labeled_loop_idx: Option<usize>,
    ) -> Result<HirBlock, RustError> {
        let propagate_rpit_to_tail = self.rpit_ret_active;
        self.rpit_ret_active = false;
        let items_wl_start = has_items(block).then(|| self.sema.mono_worklist.len());
        let outer_mod = match items_wl_start {
            Some(_) => Some(self.enter_block_items(block)?),
            None => None,
        };
        let res = self.check_block_inner_body(
            block,
            expected,
            labeled_loop_idx,
            items_wl_start,
            propagate_rpit_to_tail,
        );
        if let Some(outer) = outer_mod {
            self.mod_id = outer;
        }
        res
    }

    fn check_block_inner_body(
        &mut self,
        block: &Block,
        expected: Option<TypeId>,
        labeled_loop_idx: Option<usize>,
        items_wl_start: Option<usize>,
        propagate_rpit_to_tail: bool,
    ) -> Result<HirBlock, RustError> {
        let mut stmts = Vec::with_capacity(block.stmts.len());
        type DeferredVecEntry = (LocalId, usize, usize, usize, BTreeMap<String, LocalId>);
        let mut block_deferred_vecs: Vec<DeferredVecEntry> = Vec::new();
        type PtbhUndoEntry = (String, Option<Vec<(TraitId, Vec<TypeId>)>>);
        let mut ptbh_undo: Vec<PtbhUndoEntry> = Vec::new();
        let block_closure_ret_hints = self.infer_block_closure_array_ret_hints(&block.stmts);
        let mut start_stmt_idx = 0usize;
        let mut did_recheck = false;
        let saved_block_tail_csig =
            if !block.stmts.is_empty() && block.tail.as_deref().is_some_and(expr_is_closure_like) {
                self.expected_closure_sig.take()
            } else {
                None
            };
        let (tail, ty) = 'recheck_block: loop {
            let mut diverged = false;
            let iter_start = start_stmt_idx;
            for stmt_idx in iter_start..block.stmts.len() {
                if let Some(li) = labeled_loop_idx
                    && self.loops[li].break_ty.is_none()
                    && let Some(tail_e) = block.tail.as_deref()
                    && let ExprKind::Call {
                        callee: tc,
                        args: targs,
                    } = &tail_e.kind
                    && targs.len() == 1
                    && let ExprKind::Path {
                        segs: tsegs,
                        args: __pa,
                    } = &tc.kind
                    && __pa.parent_ty_args().is_empty()
                    && __pa.ty_args().is_empty()
                    && tsegs.last().map(String::as_str) == Some("Ok")
                    && let Some(ok_ty) = self.quick_infer_expr_ty(&targs[0])
                    && let Some(rgid) = self.sema.core_result_gid()
                {
                    let lbl_opt = self.loops[li].label.clone();
                    let err_ty_opt = self.try_err_hint.or_else(|| {
                        fn find_break_err<'b>(
                            e: &'b Expr,
                            lbl: &Option<String>,
                        ) -> Option<&'b Expr> {
                            match &e.kind {
                                ExprKind::Break {
                                    label,
                                    value: Some(bv),
                                } if label == lbl => {
                                    if let ExprKind::Call { callee, args } = &bv.kind
                                        && args.len() == 1
                                        && let ExprKind::Path { segs, .. } = &callee.kind
                                        && segs.last().map(String::as_str) == Some("Err")
                                    {
                                        return Some(&args[0]);
                                    }
                                    None
                                }
                                ExprKind::Block { block, .. } => find_break_err_block(block, lbl),
                                ExprKind::If {
                                    then_blk,
                                    else_expr,
                                    ..
                                } => find_break_err_block(then_blk, lbl).or_else(|| {
                                    else_expr.as_deref().and_then(|ee| find_break_err(ee, lbl))
                                }),
                                ExprKind::IfLet(__il) => {
                                    let IfLetExpr {
                                        then_blk,
                                        else_expr,
                                        ..
                                    } = __il.as_ref();
                                    find_break_err_block(then_blk, lbl).or_else(|| {
                                        else_expr.as_deref().and_then(|ee| find_break_err(ee, lbl))
                                    })
                                }
                                ExprKind::Loop { body, .. } => find_break_err_block(body, lbl),
                                ExprKind::While(__wh) => {
                                    let WhileExpr { body, .. } = __wh.as_ref();
                                    find_break_err_block(body, lbl)
                                }
                                ExprKind::WhileLet(__wl) => {
                                    let WhileLetExpr { body, .. } = __wl.as_ref();
                                    find_break_err_block(body, lbl)
                                }
                                ExprKind::For(__fe) => {
                                    let ForExpr { body, .. } = __fe.as_ref();
                                    find_break_err_block(body, lbl)
                                }
                                ExprKind::Match { arms, .. } => {
                                    arms.iter().find_map(|a| find_break_err(&a.body, lbl))
                                }
                                _ => None,
                            }
                        }
                        fn find_break_err_block<'b>(
                            b: &'b Block,
                            lbl: &Option<String>,
                        ) -> Option<&'b Expr> {
                            for s in &b.stmts {
                                match &s.kind {
                                    StmtKind::Expr { expr, .. } => {
                                        if let Some(f) = find_break_err(expr, lbl) {
                                            return Some(f);
                                        }
                                    }
                                    StmtKind::Let(__ls) => {
                                        let LetStmt { init, else_blk, .. } = __ls.as_ref();
                                        if let Some(f) =
                                            init.as_ref().and_then(|e| find_break_err(e, lbl))
                                        {
                                            return Some(f);
                                        }
                                        if let Some(f) = else_blk
                                            .as_ref()
                                            .and_then(|eb| find_break_err_block(eb, lbl))
                                        {
                                            return Some(f);
                                        }
                                    }
                                    StmtKind::Item(_) => {}
                                }
                            }
                            b.tail.as_deref().and_then(|t| find_break_err(t, lbl))
                        }
                        for rem_st in &block.stmts[stmt_idx..] {
                            if let StmtKind::Expr { expr, .. } = &rem_st.kind
                                && let Some(err_e) = find_break_err(expr, &lbl_opt)
                                && let Some(et) = self.quick_infer_expr_ty(err_e)
                            {
                                return Some(et);
                            }
                        }
                        None
                    });
                    if let Some(err_ty) = err_ty_opt
                        && let Ok(res_ty) = self.sema.instantiate_generic_type_mono(
                            rgid,
                            vec![MonoArg::Type(ok_ty), MonoArg::Type(err_ty)],
                            tail_e.span,
                        )
                    {
                        self.loops[li].break_ty = Some(res_ty);
                    }
                }
                let st = &block.stmts[stmt_idx];
                match &st.kind {
                    StmtKind::Let(__ls) => {
                        let LetStmt {
                            pat,
                            ty,
                            init,
                            else_blk,
                        } = __ls.as_ref();
                        let cleaned_ty = ty.as_ref().map(|t| {
                            if crate::rust::sema::type_expr_has_impl_trait(t) {
                                crate::rust::sema::strip_impl_trait_to_infer(t)
                            } else {
                                t.clone()
                            }
                        });
                        let mut ann_ty = match &cleaned_ty {
                            Some(t) if !type_expr_has_infer(t) => {
                                Some(self.sema.resolve_type(t, self.mod_id, self.self_ty)?)
                            }
                            _ => self.body_type(pat_key(pat)),
                        };
                        let partial_ann = cleaned_ty
                            .as_ref()
                            .filter(|t| ann_ty.is_none() && type_expr_has_infer(t));
                        let mut closure_sig_hint: Option<(Vec<TypeId>, Option<TypeId>)> = None;
                        let mut hint_ty: Option<TypeId> = None;
                        let mut iter_item_hint: Option<TypeId> = None;
                        let prev_collect_ct = self.hint_collect_container.take();
                        let mut set_prov_try = false;
                        let prev_prov_try = self.provisional_try_ret;
                        let prev_prov_ok = self.provisional_result_ok;
                        let prev_prov_err = self.provisional_result_err;
                        let prev_arg_rfo_let = self.arg_future_output;
                        let prev_try_err_let = self.try_err_hint;
                        let prev_try_ok_let = self.try_ok_hint;
                        self.provisional_result_ok = None;
                        self.try_ok_hint = None;
                        if ann_ty.is_none() && init.is_none() {
                            let rem = &block.stmts[stmt_idx + 1..];
                            let prev_tgid = self.hint_target_gid;
                            if let Some(TypeExpr {
                                kind: TypeExprKind::Path { segs, .. },
                                ..
                            }) = partial_ann
                                && let Some(gid) =
                                    self.sema.resolve_generic_type_path(segs, self.mod_id)
                            {
                                self.hint_target_gid = Some(self.unwrap_generic_type_alias(gid));
                            }
                            ann_ty = self
                                .infer_uninit_pat_ty(pat, rem, block.tail.as_deref(), expected)
                                .filter(|&t| {
                                    !matches!(
                                        self.sema.types.get(t),
                                        TypeKind::Slice(_) | TypeKind::Str
                                    )
                                });
                            self.hint_target_gid = prev_tgid;
                        } else if ann_ty.is_none()
                            && let PatKind::Ident {
                                name,
                                by_ref,
                                is_mut,
                                subpat: None,
                            } = &pat.kind
                        {
                            let rem = &block.stmts[stmt_idx + 1..];
                            let by_ref_mut = (*by_ref).then_some(*is_mut);
                            if let Some(ie) = init {
                                (closure_sig_hint, hint_ty, iter_item_hint) = self
                                    .infer_let_ident_hints(
                                        name,
                                        by_ref_mut,
                                        ie,
                                        rem,
                                        block,
                                        expected,
                                        partial_ann,
                                        &block_closure_ret_hints,
                                        closure_sig_hint,
                                        hint_ty,
                                        iter_item_hint,
                                    );
                            }
                        } else {
                            hint_ty = self.infer_let_destructure_hints(
                                pat,
                                init,
                                block,
                                stmt_idx,
                                expected,
                                partial_ann,
                                ann_ty,
                                hint_ty,
                            );
                            if self.try_ok_hint != prev_try_ok_let
                                || self.provisional_result_ok != prev_prov_ok
                            {
                                set_prov_try = true;
                            }
                        }
                        let prev_csig = self.expected_closure_sig.clone();
                        self.expected_closure_sig = closure_sig_hint;
                        let prev_tuple_slots_let = self.hint_partial_tuple_slots.clone();
                        if self.hint_partial_tuple_slots.is_empty()
                            && ann_ty.is_none()
                            && let PatKind::Ident {
                                name: cname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(ie) = init
                            && matches!(ie.kind, ExprKind::Closure { .. })
                        {
                            fn find_tuple_destr_slots(
                                this: &mut BodyChecker<'_>,
                                cname: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                                depth: u32,
                            ) -> Option<Vec<Option<TypeId>>> {
                                if depth > 6 {
                                    return None;
                                }
                                for (si, s) in stmts.iter().enumerate() {
                                    match &s.kind {
                                        StmtKind::Let(__ls)
                                            if let LetStmt {
                                                pat: dp,
                                                init: Some(die),
                                                ..
                                            } = __ls.as_ref() =>
                                        {
                                            if let PatKind::Tuple {
                                                elems,
                                                rest_pos: None,
                                            } = &dp.kind
                                                && elems.len() >= 2
                                                && ast_util::expr_mentions_ident(die, cname)
                                            {
                                                let inner_rem = &stmts[si + 1..];
                                                let slots: Vec<Option<TypeId>> = elems
                                                    .iter()
                                                    .map(|ep| {
                                                        if let PatKind::Ident {
                                                            name: pname,
                                                            subpat: None,
                                                            ..
                                                        } = &ep.kind
                                                        {
                                                            this.infer_local_hint(
                                                                pname, inner_rem, tail, None,
                                                            )
                                                        } else {
                                                            None
                                                        }
                                                    })
                                                    .collect();
                                                if slots.iter().any(Option::is_some) {
                                                    return Some(slots);
                                                }
                                            }
                                            if let Some(s) = find_tuple_destr_in_expr(
                                                this,
                                                cname,
                                                die,
                                                depth + 1,
                                            ) {
                                                return Some(s);
                                            }
                                        }
                                        StmtKind::Expr { expr: se, .. } => {
                                            if let Some(s) =
                                                find_tuple_destr_in_expr(this, cname, se, depth + 1)
                                            {
                                                return Some(s);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                tail.and_then(|t| {
                                    find_tuple_destr_in_expr(this, cname, t, depth + 1)
                                })
                            }
                            fn find_tuple_destr_in_expr(
                                this: &mut BodyChecker<'_>,
                                cname: &str,
                                e: &Expr,
                                depth: u32,
                            ) -> Option<Vec<Option<TypeId>>> {
                                if depth > 6 || !ast_util::expr_mentions_ident(e, cname) {
                                    return None;
                                }
                                match &e.kind {
                                    ExprKind::Block { block: b, .. }
                                    | ExprKind::Loop { body: b, .. } => find_tuple_destr_slots(
                                        this,
                                        cname,
                                        &b.stmts,
                                        b.tail.as_deref(),
                                        depth + 1,
                                    ),
                                    ExprKind::Async(__ae) => {
                                        let AsyncExpr { body: b, .. } = __ae.as_ref();
                                        find_tuple_destr_slots(
                                            this,
                                            cname,
                                            &b.stmts,
                                            b.tail.as_deref(),
                                            depth + 1,
                                        )
                                    }
                                    ExprKind::Closure { body, .. } => {
                                        find_tuple_destr_in_expr(this, cname, body, depth + 1)
                                    }
                                    ExprKind::Call { callee, args } => {
                                        find_tuple_destr_in_expr(this, cname, callee, depth + 1)
                                            .or_else(|| {
                                                args.iter().find_map(|a| {
                                                    find_tuple_destr_in_expr(
                                                        this,
                                                        cname,
                                                        a,
                                                        depth + 1,
                                                    )
                                                })
                                            })
                                    }
                                    ExprKind::MethodCall(__mc) => {
                                        let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
                                        find_tuple_destr_in_expr(this, cname, receiver, depth + 1)
                                            .or_else(|| {
                                                args.iter().find_map(|a| {
                                                    find_tuple_destr_in_expr(
                                                        this,
                                                        cname,
                                                        a,
                                                        depth + 1,
                                                    )
                                                })
                                            })
                                    }
                                    ExprKind::Try(inner) | ExprKind::Field { base: inner, .. } => {
                                        find_tuple_destr_in_expr(this, cname, inner, depth + 1)
                                    }
                                    _ => None,
                                }
                            }
                            if let Some(slots) = find_tuple_destr_slots(
                                self,
                                cname,
                                &block.stmts[stmt_idx + 1..],
                                block.tail.as_deref(),
                                0,
                            ) {
                                self.hint_partial_tuple_slots = slots;
                            }
                        } else if self.hint_partial_tuple_slots.is_empty()
                            && ann_ty.is_none()
                            && hint_ty.is_none()
                            && let PatKind::Ident {
                                name: vname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && let Some(ie) = init
                            && {
                                fn expr_has_untyped_collect(e: &Expr) -> bool {
                                    match &e.kind {
                                        ExprKind::MethodCall(__mc) => {
                                            let MethodCallExpr {
                                                receiver,
                                                method,
                                                ty_args,
                                                args,
                                            } = __mc.as_ref();
                                            (method == "collect"
                                                && ty_args.is_empty()
                                                && args.is_empty())
                                                || expr_has_untyped_collect(receiver)
                                                || args.iter().any(expr_has_untyped_collect)
                                        }
                                        ExprKind::Call { callee, args } => {
                                            expr_has_untyped_collect(callee)
                                                || args.iter().any(expr_has_untyped_collect)
                                        }
                                        ExprKind::Closure { body, .. }
                                        | ExprKind::Try(body)
                                        | ExprKind::Field { base: body, .. } => {
                                            expr_has_untyped_collect(body)
                                        }
                                        ExprKind::Block { block: b, .. } => {
                                            b.stmts.iter().any(|s| match &s.kind {
                                                StmtKind::Expr { expr: le, .. } => {
                                                    expr_has_untyped_collect(le)
                                                }
                                                StmtKind::Let(__ls)
                                                    if let LetStmt { init: Some(le), .. } =
                                                        __ls.as_ref() =>
                                                {
                                                    expr_has_untyped_collect(le)
                                                }
                                                _ => false,
                                            }) || b
                                                .tail
                                                .as_deref()
                                                .is_some_and(expr_has_untyped_collect)
                                        }
                                        ExprKind::Async(__ae) => {
                                            let AsyncExpr { body: b, .. } = __ae.as_ref();
                                            b.stmts.iter().any(|s| match &s.kind {
                                                StmtKind::Expr { expr: le, .. } => {
                                                    expr_has_untyped_collect(le)
                                                }
                                                StmtKind::Let(__ls)
                                                    if let LetStmt { init: Some(le), .. } =
                                                        __ls.as_ref() =>
                                                {
                                                    expr_has_untyped_collect(le)
                                                }
                                                _ => false,
                                            }) || b
                                                .tail
                                                .as_deref()
                                                .is_some_and(expr_has_untyped_collect)
                                        }
                                        _ => false,
                                    }
                                }
                                expr_has_untyped_collect(ie)
                            }
                        {
                            fn scan_pat_tuple_slots(
                                this: &mut BodyChecker<'_>,
                                telems: &[Pat],
                                body_expr: Option<&Expr>,
                                body_blk: Option<&Block>,
                            ) -> Option<Vec<Option<TypeId>>> {
                                if telems.len() < 2 {
                                    return None;
                                }
                                let saved_tgid = this.hint_target_gid.take();
                                let saved_inner_tgid = this.hint_inner_target_gid.take();
                                let slots: Vec<Option<TypeId>> = telems
                                    .iter()
                                    .map(|ep| {
                                        let PatKind::Ident {
                                            name: bname,
                                            by_ref,
                                            subpat: None,
                                            ..
                                        } = &ep.kind
                                        else {
                                            return None;
                                        };
                                        let raw = if let Some(be) = body_expr {
                                            this.scan_expr_for_var_hint(bname, be)
                                        } else if let Some(bb) = body_blk {
                                            this.scan_stmts_for_var_hint(
                                                bname,
                                                &bb.stmts,
                                                bb.tail.as_deref(),
                                                None,
                                            )
                                        } else {
                                            None
                                        }?;
                                        let et = if *by_ref {
                                            this.sema.types.deref_inner(raw).unwrap_or(raw)
                                        } else {
                                            raw
                                        };
                                        (!this.sema.types.is_unsized(et)).then_some(et)
                                    })
                                    .collect();
                                this.hint_target_gid = saved_tgid;
                                this.hint_inner_target_gid = saved_inner_tgid;
                                slots.iter().any(Option::is_some).then_some(slots)
                            }
                            fn find_opt_tuple_match_in_expr(
                                this: &mut BodyChecker<'_>,
                                vname: &str,
                                e: &Expr,
                            ) -> Option<Vec<Option<TypeId>>> {
                                match &e.kind {
                                    ExprKind::Match { scrutinee, arms }
                                        if ast_util::is_var_path(scrutinee, vname) =>
                                    {
                                        for arm in arms {
                                            if let PatKind::TupleStruct(__ts) = &arm.pat.kind
                                                && let TupleStructPat { path, elems, .. } =
                                                    __ts.as_ref()
                                                && elems.len() == 1
                                                && matches!(
                                                    path.last().map(String::as_str),
                                                    Some("Some" | "Ok")
                                                )
                                                && let PatKind::Tuple {
                                                    elems: telems,
                                                    rest_pos: None,
                                                } = &elems[0].kind
                                                && let Some(slots) = scan_pat_tuple_slots(
                                                    this,
                                                    telems,
                                                    Some(&arm.body),
                                                    None,
                                                )
                                            {
                                                return Some(slots);
                                            }
                                        }
                                        None
                                    }
                                    ExprKind::IfLet(__il)
                                        if let IfLetExpr {
                                            pat,
                                            scrutinee,
                                            then_blk,
                                            ..
                                        } = __il.as_ref()
                                            && ast_util::is_var_path(scrutinee, vname) =>
                                    {
                                        if let PatKind::TupleStruct(__ts) = &pat.kind
                                            && let TupleStructPat { path, elems, .. } =
                                                __ts.as_ref()
                                            && elems.len() == 1
                                            && matches!(
                                                path.last().map(String::as_str),
                                                Some("Some" | "Ok")
                                            )
                                            && let PatKind::Tuple {
                                                elems: telems,
                                                rest_pos: None,
                                            } = &elems[0].kind
                                        {
                                            return scan_pat_tuple_slots(
                                                this,
                                                telems,
                                                None,
                                                Some(then_blk),
                                            );
                                        }
                                        None
                                    }
                                    ExprKind::Block { block: b, .. } => {
                                        find_opt_tuple_match_in_stmts(
                                            this,
                                            vname,
                                            &b.stmts,
                                            b.tail.as_deref(),
                                        )
                                    }
                                    _ => None,
                                }
                            }
                            fn find_opt_tuple_match_in_stmts(
                                this: &mut BodyChecker<'_>,
                                vname: &str,
                                stmts: &[Stmt],
                                tail: Option<&Expr>,
                            ) -> Option<Vec<Option<TypeId>>> {
                                for s in stmts {
                                    match &s.kind {
                                        StmtKind::Let(__ls)
                                            if let LetStmt {
                                                init: Some(die), ..
                                            } = __ls.as_ref() =>
                                        {
                                            if let Some(slots) =
                                                find_opt_tuple_match_in_expr(this, vname, die)
                                            {
                                                return Some(slots);
                                            }
                                        }
                                        StmtKind::Expr { expr: se, .. } => {
                                            if let Some(slots) =
                                                find_opt_tuple_match_in_expr(this, vname, se)
                                            {
                                                return Some(slots);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                tail.and_then(|t| find_opt_tuple_match_in_expr(this, vname, t))
                            }
                            if let Some(slots) = find_opt_tuple_match_in_stmts(
                                self,
                                vname,
                                &block.stmts[stmt_idx + 1..],
                                block.tail.as_deref(),
                            ) {
                                self.hint_partial_tuple_slots = slots;
                            }
                        }
                        let saved_rpit_inner_let = if let Some(ie) = init
                            && let ExprKind::Closure {
                                params: cparams, ..
                            } = &ie.kind
                            && !cparams.is_empty()
                            && cparams.iter().all(|cp| {
                                cp.ty
                                    .as_ref()
                                    .is_some_and(|t| !ast_util::type_expr_has_infer(t))
                            }) {
                            self.rpit_inner_fn_sig.take()
                        } else {
                            None
                        };

                        (hint_ty, set_prov_try) = self.apply_let_pre_init_hints(
                            pat,
                            init,
                            block,
                            stmt_idx,
                            expected,
                            ann_ty,
                            hint_ty,
                            set_prov_try,
                        );
                        let mut partial_sv_defer: Option<(GenericTypeId, u64, TypeId)> = None;
                        if !did_recheck
                            && ann_ty.is_none()
                            && else_blk.is_none()
                            && let Some(pt) = partial_ann
                            && let Some(ie) = init
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                            && let TypeExprKind::Path {
                                segs: psegs,
                                args: pargs,
                            } = &pt.kind
                            && pargs.len() == 1
                            && let GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::Array(elem_te, len_expr),
                                ..
                            }) = &pargs[0]
                            && type_expr_has_infer(elem_te)
                            && let Some(sv_gid) =
                                self.sema.resolve_generic_type_path(psegs, self.mod_id)
                            && stmts_have_push_on(
                                name,
                                &block.stmts[stmt_idx + 1..],
                                block.tail.as_deref(),
                            )
                            && let Ok((cv, _)) = self.sema.eval_const_expr(
                                len_expr,
                                Some(TY_USIZE),
                                self.mod_id,
                                self.self_ty,
                            )
                            && let Some(alen) = cv.as_i128().filter(|&v| v >= 0).map(|v| v as u64)
                        {
                            if matches!(elem_te.kind, TypeExprKind::Infer) {
                                let is_empty_sv_init = matches!(
                                    &ie.kind,
                                    ExprKind::Call { callee, args }
                                        if args.is_empty()
                                            && matches!(
                                                &callee.kind,
                                                ExprKind::Path { segs, .. }
                                                    if matches!(
                                                        segs.last().map(String::as_str),
                                                        Some("new" | "default")
                                                    )
                                            )
                                );
                                if is_empty_sv_init {
                                    if let Some(elem) = self
                                        .scan_stmts_for_method_args(
                                            name,
                                            &["push"],
                                            1,
                                            &block.stmts[stmt_idx + 1..],
                                            block.tail.as_deref(),
                                            false,
                                        )
                                        .map(|ts| ts[0])
                                        .filter(|&e| !self.sema.types.is_unsized(e))
                                        && let arr_ty = self.sema.types.intern_array(elem, alen)
                                        && let Ok(sv_ty) = self.sema.instantiate_generic_type_mono(
                                            sv_gid,
                                            vec![MonoArg::Type(arr_ty)],
                                            ie.span,
                                        )
                                    {
                                        ann_ty = Some(sv_ty);
                                    } else {
                                        let ph_arr = self.sema.types.intern_array(TY_UNIT, alen);
                                        partial_sv_defer = Some((sv_gid, alen, ph_arr));
                                    }
                                }
                            } else if let TypeExprKind::Tuple(pts) = &elem_te.kind {
                                fn find_smallvec_push_arg(e: &Expr) -> Option<&Expr> {
                                    match &e.kind {
                                        ExprKind::Block { block, .. } => {
                                            for st in &block.stmts {
                                                if let StmtKind::Expr { expr, .. } = &st.kind
                                                    && let Some(a) = find_smallvec_push_arg(expr)
                                                {
                                                    return Some(a);
                                                }
                                            }
                                            block.tail.as_deref().and_then(find_smallvec_push_arg)
                                        }
                                        ExprKind::If {
                                            then_blk,
                                            else_expr,
                                            ..
                                        } => then_blk
                                            .stmts
                                            .iter()
                                            .find_map(|st| match &st.kind {
                                                StmtKind::Expr { expr, .. } => {
                                                    find_smallvec_push_arg(expr)
                                                }
                                                _ => None,
                                            })
                                            .or_else(|| {
                                                then_blk
                                                    .tail
                                                    .as_deref()
                                                    .and_then(find_smallvec_push_arg)
                                            })
                                            .or_else(|| {
                                                else_expr
                                                    .as_deref()
                                                    .and_then(find_smallvec_push_arg)
                                            }),
                                        ExprKind::MethodCall(__mc)
                                            if let MethodCallExpr { method, args, .. } =
                                                __mc.as_ref()
                                                && method == "push"
                                                && args.len() == 1 =>
                                        {
                                            Some(&args[0])
                                        }
                                        _ => None,
                                    }
                                }
                                if let Some(parg) = find_smallvec_push_arg(ie) {
                                    let mut tup_slots = Vec::with_capacity(pts.len());
                                    let parg_elems = match &parg.kind {
                                        ExprKind::Tuple(es) if es.len() == pts.len() => {
                                            Some(es.as_slice())
                                        }
                                        _ => None,
                                    };
                                    for (j, pt_j) in pts.iter().enumerate() {
                                        let slot_ty = if !type_expr_has_infer(pt_j) {
                                            self.sema
                                                .resolve_type(pt_j, self.mod_id, self.self_ty)
                                                .ok()
                                        } else {
                                            None
                                        }
                                        .or_else(|| {
                                            parg_elems
                                                .and_then(|es| self.quick_infer_expr_ty(&es[j]))
                                        })
                                        .unwrap_or(TY_UNIT);
                                        tup_slots.push(slot_ty);
                                    }
                                    let ph_tup = self.sema.types.intern_tuple(tup_slots);
                                    let ph_arr = self.sema.types.intern_array(ph_tup, alen);
                                    partial_sv_defer = Some((sv_gid, alen, ph_arr));
                                }
                            }
                        }
                        if !did_recheck
                            && ann_ty.is_none()
                            && (partial_ann.is_none() || partial_sv_defer.is_some())
                            && else_blk.is_none()
                            && let Some(ie) = init
                            && let PatKind::Ident {
                                name, subpat: None, ..
                            } = &pat.kind
                            && let Some((cgid, is_fut_container)) = partial_sv_defer
                                .map(|(g, _, _)| (g, false))
                                .or_else(|| self.untyped_deferred_container_gid(ie))
                            && {
                                if partial_sv_defer.is_some() {
                                    true
                                } else {
                                    let is_opt = Some(cgid) == self.sema.core_option_gid();
                                    if is_opt {
                                        hint_ty.is_none()
                                            && stmts_have_assign_on(
                                                name,
                                                &block.stmts[stmt_idx + 1..],
                                                block.tail.as_deref(),
                                            )
                                    } else {
                                        hint_ty.is_none_or(|ht| {
                                            self.sema.mono_type_origin.get(&ht).map(|(g, _)| *g)
                                                != Some(self.unwrap_generic_type_alias(cgid))
                                        }) && (stmts_have_push_on(
                                            name,
                                            &block.stmts[stmt_idx + 1..],
                                            block.tail.as_deref(),
                                        ) || (Some(cgid) == self.sema.core_vec_gid()
                                            && stmts_have_mut_ref_on(
                                                name,
                                                &block.stmts[stmt_idx + 1..],
                                                block.tail.as_deref(),
                                            )))
                                    }
                                }
                            }
                            && let Some(ph_elem) = if let Some((_, _, ph_arr)) = partial_sv_defer {
                                Some(ph_arr)
                            } else if is_fut_container {
                                let ph_out = if !self.is_inferring_ret
                                    && let TypeKind::Enum(ret_et) =
                                        self.sema.types.get(self.ret_ty).clone()
                                    && let Some(ev) = ret_et
                                        .variants
                                        .iter()
                                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                                    && let Some(rgid) = self.sema.core_result_gid()
                                {
                                    fn block_uses_var_with_result_task_enum(
                                        stmts: &[Stmt],
                                        name: &str,
                                    ) -> bool {
                                        fn expr_has_map(e: &Expr, name: &str) -> bool {
                                            match &e.kind {
                                                ExprKind::MethodCall(__mc) => {
                                                    let MethodCallExpr {
                                                        receiver,
                                                        method,
                                                        args,
                                                        ..
                                                    } = __mc.as_ref();
                                                    if method == "map"
                                                        && args.len() == 1
                                                        && matches!(
                                                            &args[0].kind,
                                                            ExprKind::Path { segs, .. }
                                                                if segs.len() >= 2
                                                        )
                                                        && ast_util::expr_mentions_ident(
                                                            receiver, name,
                                                        )
                                                    {
                                                        return true;
                                                    }
                                                    expr_has_map(receiver, name)
                                                        || args
                                                            .iter()
                                                            .any(|a| expr_has_map(a, name))
                                                }
                                                ExprKind::Tuple(es) => {
                                                    es.iter().any(|x| expr_has_map(x, name))
                                                }
                                                ExprKind::Field { base, .. }
                                                | ExprKind::Unary { expr: base, .. }
                                                | ExprKind::Try(base) => expr_has_map(base, name),
                                                ExprKind::Block { block, .. }
                                                | ExprKind::Loop { body: block, .. } => {
                                                    block_uses_var_with_result_task_enum(
                                                        &block.stmts,
                                                        name,
                                                    ) || block
                                                        .tail
                                                        .as_deref()
                                                        .is_some_and(|t| expr_has_map(t, name))
                                                }
                                                ExprKind::While(__wh) => {
                                                    let WhileExpr { body: block, .. } =
                                                        __wh.as_ref();
                                                    block_uses_var_with_result_task_enum(
                                                        &block.stmts,
                                                        name,
                                                    ) || block
                                                        .tail
                                                        .as_deref()
                                                        .is_some_and(|t| expr_has_map(t, name))
                                                }
                                                ExprKind::WhileLet(__wl) => {
                                                    let WhileLetExpr { body: block, .. } =
                                                        __wl.as_ref();
                                                    block_uses_var_with_result_task_enum(
                                                        &block.stmts,
                                                        name,
                                                    ) || block
                                                        .tail
                                                        .as_deref()
                                                        .is_some_and(|t| expr_has_map(t, name))
                                                }
                                                _ => false,
                                            }
                                        }
                                        let has_res_enum = stmts.iter().any(|st| {
                                            matches!(
                                                &st.kind,
                                                StmtKind::Item(it) if matches!(
                                                    &it.kind,
                                                    ItemKind::Enum(ed) if ed.variants.iter().any(|v| {
                                                        matches!(
                                                            &v.kind,
                                                            StructKind::Tuple(tfs)
                                                                if tfs.len() == 1
                                                                    && matches!(
                                                                        &tfs[0].ty.kind,
                                                                        TypeExprKind::Path { segs, .. }
                                                                            if segs.last().map(String::as_str) == Some("Result")
                                                                    )
                                                        )
                                                    })
                                                )
                                            )
                                        });
                                        let has_map_in_block =
                                            stmts.iter().any(|st| match &st.kind {
                                                StmtKind::Expr { expr: e, .. } => {
                                                    expr_has_map(e, name)
                                                }
                                                StmtKind::Let(__ls)
                                                    if let LetStmt { init: Some(e), .. } =
                                                        __ls.as_ref() =>
                                                {
                                                    expr_has_map(e, name)
                                                }
                                                _ => false,
                                            });
                                        if has_res_enum && has_map_in_block {
                                            return true;
                                        }
                                        stmts.iter().any(|st| match &st.kind {
                                            StmtKind::Expr { expr, .. } => match &expr.kind {
                                                ExprKind::Loop { body, .. }
                                                | ExprKind::Block { block: body, .. } => {
                                                    block_uses_var_with_result_task_enum(
                                                        &body.stmts,
                                                        name,
                                                    )
                                                }
                                                ExprKind::While(wh) => {
                                                    block_uses_var_with_result_task_enum(
                                                        &wh.body.stmts,
                                                        name,
                                                    )
                                                }
                                                ExprKind::WhileLet(wl) => {
                                                    block_uses_var_with_result_task_enum(
                                                        &wl.body.stmts,
                                                        name,
                                                    )
                                                }
                                                _ => false,
                                            },
                                            _ => false,
                                        })
                                    }
                                    if block_uses_var_with_result_task_enum(
                                        &block.stmts[stmt_idx + 1..],
                                        name,
                                    ) {
                                        self.sema
                                            .instantiate_generic_type_mono(
                                                rgid,
                                                vec![
                                                    MonoArg::Type(TY_UNIT),
                                                    MonoArg::Type(ev.fields[0].ty),
                                                ],
                                                ie.span,
                                            )
                                            .unwrap_or(TY_UNIT)
                                    } else {
                                        TY_UNIT
                                    }
                                } else {
                                    TY_UNIT
                                };
                                let sa_mod = self.sema.generic_types[cgid.0 as usize].mod_id;
                                let ph_gid = self.sema.modules[sa_mod]
                                    .parent
                                    .and_then(|pm| {
                                        self.sema.resolve_generic_type_path(
                                            &[String::from("Pending")],
                                            pm,
                                        )
                                    })
                                    .or_else(|| {
                                        self.sema.resolve_generic_type_path(
                                            &[
                                                String::new(),
                                                String::from("core"),
                                                String::from("future"),
                                                String::from("Pending"),
                                            ],
                                            self.mod_id,
                                        )
                                    });
                                ph_gid.and_then(|pgid| {
                                    self.sema
                                        .instantiate_generic_type_mono(
                                            pgid,
                                            vec![MonoArg::Type(ph_out)],
                                            ie.span,
                                        )
                                        .ok()
                                })
                            } else {
                                Some(TY_UNIT)
                            }
                            && let Ok(placeholder_vty) = self.sema.instantiate_generic_type_mono(
                                cgid,
                                vec![MonoArg::Type(ph_elem)],
                                ie.span,
                            )
                        {
                            let hpat = self.check_pat(pat, placeholder_vty)?;
                            if let HirPatKind::Binding { local: lid, .. } = hpat.kind {
                                self.expected_closure_sig = prev_csig;
                                self.hint_partial_tuple_slots = prev_tuple_slots_let;
                                self.hint_collect_container = prev_collect_ct;
                                self.arg_future_output = prev_arg_rfo_let;
                                if let Some(ri) = saved_rpit_inner_let {
                                    self.rpit_inner_fn_sig = Some(ri);
                                }
                                self.provisional_result_ok = prev_prov_ok;
                                self.try_ok_hint = prev_try_ok_let;
                                if set_prov_try {
                                    self.provisional_try_ret = prev_prov_try;
                                    self.provisional_result_err = prev_prov_err;
                                    self.arg_future_output = prev_arg_rfo_let;
                                    self.try_err_hint = prev_try_err_let;
                                }
                                let provisional_result_ok = self.infer_vec_item_result_ok_hint(
                                    name,
                                    &block.stmts[stmt_idx + 1..],
                                    block.tail.as_deref(),
                                );
                                let hir_stmt_idx = stmts.len();
                                stmts.push(HirStmt::Let {
                                    pat: Box::new(hpat),
                                    init: Some(Box::new(HirExpr {
                                        kind: HirExprKind::Unit,
                                        ty: placeholder_vty,
                                        span: ie.span,
                                    })),
                                    span: st.span,
                                });
                                let allow_unit_fallback = Some(cgid) == self.sema.core_vec_gid()
                                    && !stmts_have_push_on(
                                        name,
                                        &block.stmts[stmt_idx + 1..],
                                        block.tail.as_deref(),
                                    );
                                self.deferred_empty_vecs.insert(
                                    lid,
                                    DeferredEmptyVec {
                                        container_gid: cgid,
                                        array_len: partial_sv_defer.map(|(_, n, _)| n),
                                        init_expr: ie.clone(),
                                        used_before_push: partial_sv_defer.is_some(),
                                        allow_unit_fallback,
                                        resolved_ty: None,
                                        resolved_init: None,
                                        provisional_result_ok,
                                    },
                                );
                                let scope_snap = self.scopes.last().cloned().unwrap_or_default();
                                let wl_snap = self.sema.mono_worklist.len();
                                block_deferred_vecs.push((
                                    lid,
                                    hir_stmt_idx,
                                    stmt_idx,
                                    wl_snap,
                                    scope_snap,
                                ));
                                continue;
                            }
                        }
                        let hir_init = match init {
                            Some(ie) => {
                                let check_res = if ann_ty.is_none()
                                    && let Some(pt) = partial_ann
                                {
                                    let seed = self.infer_partial_let_seed(
                                        pt, ie, pat, block, stmt_idx, hint_ty,
                                    );
                                    self.check_partial_let_init(
                                        pt,
                                        ie,
                                        seed,
                                        iter_item_hint,
                                        &mut ann_ty,
                                    )
                                } else {
                                    self.check_non_partial_let_init(
                                        pat,
                                        ie,
                                        block,
                                        stmt_idx,
                                        expected,
                                        ann_ty,
                                        hint_ty,
                                        iter_item_hint,
                                    )
                                };
                                self.expected_closure_sig = prev_csig;
                                self.hint_partial_tuple_slots = prev_tuple_slots_let;
                                self.hint_collect_container = prev_collect_ct;
                                self.arg_future_output = prev_arg_rfo_let;
                                if let Some(ri) = saved_rpit_inner_let {
                                    self.rpit_inner_fn_sig = Some(ri);
                                }
                                self.provisional_result_ok = prev_prov_ok;
                                self.try_ok_hint = prev_try_ok_let;
                                if set_prov_try {
                                    self.provisional_try_ret = prev_prov_try;
                                    self.provisional_result_err = prev_prov_err;
                                    self.arg_future_output = prev_arg_rfo_let;
                                    self.try_err_hint = prev_try_err_let;
                                }
                                let checked = match check_res {
                                    Ok(c) => c,
                                    Err(_)
                                        if ann_ty.is_none()
                                            && self.is_inferring_ret
                                            && self.inferred_ret.is_none()
                                            && self.partial_rpit_ret.is_some()
                                            && matches!(ie.kind, ExprKind::Closure { .. }) =>
                                    {
                                        self.rpit_needs_recheck = true;
                                        HirExpr {
                                            kind: HirExprKind::Unit,
                                            ty: TY_UNIT,
                                            span: ie.span,
                                        }
                                    }
                                    Err(err) => return Err(err),
                                };
                                let checked = if ann_ty.is_none() {
                                    self.maybe_deref_slice_scrutinee(ie, checked)
                                } else {
                                    checked
                                };
                                Some(checked)
                            }
                            None => {
                                self.expected_closure_sig = prev_csig;
                                self.hint_partial_tuple_slots = prev_tuple_slots_let;
                                self.hint_collect_container = prev_collect_ct;
                                self.arg_future_output = prev_arg_rfo_let;
                                if let Some(ri) = saved_rpit_inner_let {
                                    self.rpit_inner_fn_sig = Some(ri);
                                }
                                self.provisional_result_ok = prev_prov_ok;
                                self.try_ok_hint = prev_try_ok_let;
                                if set_prov_try {
                                    self.provisional_try_ret = prev_prov_try;
                                    self.provisional_result_err = prev_prov_err;
                                    self.arg_future_output = prev_arg_rfo_let;
                                    self.try_err_hint = prev_try_err_let;
                                }
                                None
                            }
                        };
                        let bind_ty = ann_ty
                            .or_else(|| hir_init.as_ref().map(|e| e.ty))
                            .ok_or_else(|| {
                                RustError::new(
                                    Phase::Sema,
                                    st.span,
                                    "cannot infer type for uninitialized `let` binding",
                                )
                            })?;

                        if let Some(eb) = else_blk {
                            let init_expr = hir_init.ok_or_else(|| {
                                RustError::new(
                                    Phase::Sema,
                                    st.span,
                                    "`let ... else` requires initializer",
                                )
                            })?;
                            // In `let <pat> = <init> else { <eb> };`, `<eb>` runs only when
                            // `<pat>` does NOT match, so `<pat>` bindings must not be in scope
                            // while checking `<eb>`.
                            let hir_else = self.check_block(eb, Some(TY_NEVER))?;
                            let hpat = self.check_pat(pat, bind_ty)?;
                            let mexpr = HirExpr {
                                kind: HirExprKind::Match(Box::new(HirMatch {
                                    scrutinee: Box::new(init_expr),
                                    arms: vec![
                                        HirMatchArm {
                                            pat: hpat,
                                            guard: None,
                                            body: HirExpr {
                                                kind: HirExprKind::Unit,
                                                ty: TY_UNIT,
                                                span: st.span,
                                            },
                                            span: st.span,
                                        },
                                        HirMatchArm {
                                            pat: HirPat {
                                                kind: HirPatKind::Wildcard,
                                                ty: bind_ty,
                                                span: eb.span,
                                            },
                                            guard: None,
                                            body: HirExpr {
                                                kind: HirExprKind::Block {
                                                    label_id: None,
                                                    block: Box::new(hir_else),
                                                },
                                                ty: TY_NEVER,
                                                span: eb.span,
                                            },
                                            span: eb.span,
                                        },
                                    ],
                                    drop_before_else: true,
                                })),
                                ty: TY_UNIT,
                                span: st.span,
                            };
                            stmts.push(HirStmt::Expr {
                                expr: mexpr,
                                span: st.span,
                            });
                        } else {
                            let before_locals = self.locals.len();
                            let hpat = self.check_pat(pat, bind_ty)?;
                            if let PatKind::Ident { name: lhs_name, .. } = &pat.kind {
                                if let Some(ref hi) = hir_init
                                    && let HirExprKind::Local(src_lid) = hi.kind
                                {
                                    let src_name = self.locals[src_lid.0 as usize].name.clone();
                                    if src_name != *lhs_name {
                                        if self.type_param_vars.contains(&src_name) {
                                            self.type_param_vars.insert(lhs_name.clone());
                                        }
                                        if let Some(hints) =
                                            self.param_trait_bound_hints.get(&src_name).cloned()
                                        {
                                            let prev =
                                                self.param_trait_bound_hints.get(lhs_name).cloned();
                                            ptbh_undo.push((lhs_name.clone(), prev));
                                            let entry = self
                                                .param_trait_bound_hints
                                                .entry(lhs_name.clone())
                                                .or_default();
                                            for h in hints {
                                                if !entry.contains(&h) {
                                                    entry.push(h);
                                                }
                                            }
                                        }
                                    }
                                } else if let Some(ref hi) = hir_init
                                    && let HirExprKind::CallDirect { callee, .. } = &hi.kind
                                    && let Some((owner_ty, owner_tids, ret_tids)) =
                                        self.sema.fn_ret_assoc_bounds.get(callee).cloned()
                                    && self.type_param_trait_bounds.iter().any(|(gname, btids)| {
                                        btids.iter().any(|bt| owner_tids.contains(bt))
                                            && self
                                                .sema
                                                .subst_stack
                                                .iter()
                                                .rev()
                                                .any(|s| s.types.get(gname) == Some(&owner_ty))
                                    })
                                {
                                    self.type_param_vars.insert(lhs_name.clone());
                                    let prev =
                                        self.param_trait_bound_hints.get(lhs_name).cloned();
                                    ptbh_undo.push((lhs_name.clone(), prev));
                                    let entry = self
                                        .param_trait_bound_hints
                                        .entry(lhs_name.clone())
                                        .or_default();
                                    for btid in ret_tids {
                                        let h = (btid, Vec::new());
                                        if !entry.contains(&h) {
                                            entry.push(h);
                                        }
                                    }
                                } else if let Some(ref hi) = hir_init
                                    && let peeled_hi = {
                                        let mut cur = hi;
                                        loop {
                                            match &cur.kind {
                                                HirExprKind::Unary {
                                                    op: UnaryOp::AddrOf | UnaryOp::AddrOfMut | UnaryOp::Deref,
                                                    expr,
                                                } => cur = expr,
                                                HirExprKind::CallDirect { callee, args }
                                                    if args.len() == 1
                                                        && matches!(
                                                            self.sema.fn_sigs[callee.0 as usize]
                                                                .name
                                                                .as_str(),
                                                            "deref" | "deref_mut"
                                                        ) =>
                                                {
                                                    cur = &args[0];
                                                }
                                                _ => break cur,
                                            }
                                        }
                                    }
                                    && let HirExprKind::Field {
                                        base, field_idx, ..
                                    } = &peeled_hi.kind
                                    && let base_ty = self
                                        .sema
                                        .types
                                        .deref_inner(base.ty)
                                        .unwrap_or(base.ty)
                                    && let Some((sgid, _)) =
                                        self.sema.mono_type_origin.get(&base_ty).cloned()
                                    && let GenericTypeKind::Struct(sd) =
                                        &self.sema.generic_types[sgid.0 as usize].kind
                                    && let Some(fty_te) = match &sd.kind {
                                        StructKind::Named(fs) => {
                                            fs.get(*field_idx).map(|f| &f.ty)
                                        }
                                        StructKind::Tuple(fs) => {
                                            fs.get(*field_idx).map(|f| &f.ty)
                                        }
                                        StructKind::Unit => None,
                                    }
                                    && let peeled_fty_te = match &fty_te.kind {
                                        TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                                        _ => fty_te,
                                    }
                                    && let TypeExprKind::Path { segs, args } = &peeled_fty_te.kind
                                    && segs.len() == 1
                                    && args.is_empty()
                                    && self
                                        .sema
                                        .generic_types[sgid.0 as usize]
                                        .generics
                                        .iter()
                                        .any(|gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] }))
                                {
                                    // `let cx = self.cx;` or `let infcx = self.infcx;` where field
                                    // has generic type param `I` / `&Infcx`: propagate trait-bound
                                    // hints so inherent methods on the concrete type do not shadow
                                    // trait methods.
                                    let eff_bind_ty = self
                                        .sema
                                        .types
                                        .deref_inner(bind_ty)
                                        .unwrap_or(bind_ty);
                                    let mut field_hints: Vec<(TraitId, Vec<TypeId>)> = self
                                        .ty_trait_bound_hints
                                        .get(&eff_bind_ty)
                                        .cloned()
                                        .unwrap_or_default();
                                    for (gname, btids) in &self.type_param_trait_bounds {
                                        if self
                                            .sema
                                            .subst_stack
                                            .iter()
                                            .rev()
                                            .any(|s| s.types.get(gname) == Some(&eff_bind_ty))
                                        {
                                            for &btid in btids {
                                                if !field_hints.iter().any(|(t, _)| *t == btid) {
                                                    field_hints.push((btid, Vec::new()));
                                                }
                                            }
                                        }
                                    }
                                    if !field_hints.is_empty() {
                                        self.type_param_vars.insert(lhs_name.clone());
                                        let prev = self
                                            .param_trait_bound_hints
                                            .insert(lhs_name.clone(), field_hints);
                                        ptbh_undo.push((lhs_name.clone(), prev));
                                    }
                                } else if let Some(ie) = init {
                                    if let ExprKind::Call { callee, .. } = &ie.kind
                                        && let ExprKind::Path { segs, .. } = &callee.kind
                                        && segs.len() == 2
                                        && let Some(btids) =
                                            self.type_param_trait_bounds.get(&segs[0]).cloned()
                                        && self.sema.subst_stack.iter().rev().any(|s| {
                                            s.types.get(&segs[0]) == Some(&bind_ty)
                                        })
                                    {
                                        self.type_param_vars.insert(lhs_name.clone());
                                        let prev =
                                            self.param_trait_bound_hints.get(lhs_name).cloned();
                                        ptbh_undo.push((lhs_name.clone(), prev));
                                        let entry = self
                                            .param_trait_bound_hints
                                            .entry(lhs_name.clone())
                                            .or_default();
                                        for btid in btids {
                                            let h = (btid, Vec::new());
                                            if !entry.contains(&h) {
                                                entry.push(h);
                                            }
                                        }
                                    } else {
                                        let mut assoc_hints =
                                            self.infer_assoc_ret_trait_bounds(ie);
                                        if !assoc_hints.is_empty() {
                                            let eff_bind_ty = self
                                                .sema
                                                .types
                                                .deref_inner(bind_ty)
                                                .unwrap_or(bind_ty);
                                            if let Some(thints) =
                                                self.ty_trait_bound_hints.get(&eff_bind_ty)
                                            {
                                                let mut merged: Vec<(TraitId, Vec<TypeId>)> =
                                                    Vec::new();
                                                for h in thints {
                                                    if !h.1.is_empty()
                                                        && assoc_hints.iter().any(|(t, _)| *t == h.0)
                                                        && !merged.contains(h)
                                                    {
                                                        merged.push(h.clone());
                                                    }
                                                }
                                                for h in assoc_hints {
                                                    if !merged.contains(&h) {
                                                        merged.push(h);
                                                    }
                                                }
                                                assoc_hints = merged;
                                            }
                                            let prev = self
                                                .param_trait_bound_hints
                                                .insert(lhs_name.clone(), assoc_hints);
                                            ptbh_undo.push((lhs_name.clone(), prev));
                                        } else if self.param_trait_bound_hints.contains_key(lhs_name)
                                        {
                                            let prev =
                                                self.param_trait_bound_hints.remove(lhs_name);
                                            ptbh_undo.push((lhs_name.clone(), prev));
                                        }
                                    }
                                }
                            }
                            if hir_init.is_none() {
                                for idx in before_locals..self.locals.len() {
                                    self.uninit_locals.insert(LocalId(idx as u32));
                                }
                            }
                            stmts.push(HirStmt::Let {
                                pat: Box::new(hpat),
                                init: hir_init.map(Box::new),
                                span: st.span,
                            });
                        }
                    }
                    StmtKind::Item(_) => {
                        // Already registered in the block pre-pass above.
                    }
                    StmtKind::Expr { expr, has_semi } => {
                        let stmt_exp = if !*has_semi && matches!(&expr.kind, ExprKind::Block { .. })
                        {
                            Some(TY_UNIT)
                        } else if *has_semi
                            && let ExprKind::Try(inner) = &expr.kind
                            && !matches!(
                                &inner.kind,
                                ExprKind::Block { .. }
                                    | ExprKind::If { .. }
                                    | ExprKind::IfLet(_)
                                    | ExprKind::Match { .. }
                            )
                            && !{
                                let unwrapped = match &inner.kind {
                                    ExprKind::Field {
                                        base,
                                        field: FieldName::Named(fnm),
                                    } if fnm == "await" => base.as_ref(),
                                    _ => inner.as_ref(),
                                };
                                matches!(
                                    &unwrapped.kind,
                                    ExprKind::Call { args, .. }
                                        if args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                                ) || matches!(
                                    &unwrapped.kind,
                                    ExprKind::MethodCall(mc)
                                        if mc.args.iter().any(|a| matches!(a.kind, ExprKind::Closure { .. }))
                                )
                            }
                            && self.expr_has_unbound_generic_ret(inner)
                        {
                            Some(TY_UNIT)
                        } else {
                            None
                        };
                        let e = match self.check_expr(expr, stmt_exp) {
                            Ok(e) => e,
                            Err(err) => {
                                if !did_recheck {
                                    let found = block_deferred_vecs.iter().find_map(
                                        |(lid, hir_idx, ast_idx, wl_snap, scope_snap)| {
                                            let dev = self.deferred_empty_vecs.get(lid)?;
                                            (dev.resolved_ty.is_some() && dev.used_before_push)
                                                .then(|| {
                                                    (
                                                        *lid,
                                                        *hir_idx,
                                                        *ast_idx,
                                                        *wl_snap,
                                                        scope_snap.clone(),
                                                    )
                                                })
                                        },
                                    );
                                    if let Some((lid, hir_idx, ast_idx, wl_snap, scope_snap)) =
                                        found
                                        && let Some(dev) = self.deferred_empty_vecs.remove(&lid)
                                        && let Some(real_ty) = dev.resolved_ty
                                    {
                                        block_deferred_vecs.retain(|(id, _, _, _, _)| *id != lid);
                                        did_recheck = true;
                                        self.rechecking_deferred_block = true;
                                        self.sema.discard_mono_worklist_from(wl_snap);
                                        let fresh_init =
                                            self.check_expr(&dev.init_expr, Some(real_ty))?;
                                        if let Some(HirStmt::Let { pat, init, .. }) =
                                            stmts.get_mut(hir_idx)
                                        {
                                            pat.ty = real_ty;
                                            *init = Some(Box::new(fresh_init));
                                        }
                                        stmts.truncate(hir_idx + 1);
                                        if let Some(top) = self.scopes.last_mut() {
                                            *top = scope_snap;
                                        }
                                        start_stmt_idx = ast_idx + 1;
                                        continue 'recheck_block;
                                    }
                                }
                                return Err(err);
                            }
                        };
                        if e.ty == TY_NEVER {
                            diverged = true;
                        }
                        let _ = has_semi;
                        stmts.push(HirStmt::Expr {
                            expr: e,
                            span: st.span,
                        });
                    }
                }
            }

            if saved_block_tail_csig.is_some() {
                self.expected_closure_sig = saved_block_tail_csig.clone();
            }
            let (tail, ty) = match &block.tail {
                Some(te) => {
                    let top_scope_depth = if self.captured_env.is_some() { 3 } else { 2 };
                    let tail_exp = expected
                        .or_else(|| labeled_loop_idx.and_then(|i| self.loops[i].break_ty))
                        .or(
                            if self.is_inferring_ret && self.scopes.len() <= top_scope_depth {
                                self.inferred_ret
                            } else {
                                None
                            },
                        );
                    let saved_tail_try_ok = self.try_ok_hint;
                    let saved_rpit_active = self.rpit_ret_active;
                    if tail_exp.is_none()
                        && (propagate_rpit_to_tail || self.scopes.len() <= top_scope_depth)
                        && self.is_inferring_ret
                        && self.rpit_ret_te.is_some()
                    {
                        self.rpit_ret_active = true;
                    }
                    let rpit_tail_ok = if tail_exp.is_none()
                        && self.scopes.len() <= 2
                        && self.is_inferring_ret
                        && self.inferred_ret.is_none()
                        && self.try_ok_hint.is_none()
                    {
                        self.provisional_result_ok
                    } else {
                        None
                    };
                    if let Some(ok_t) = rpit_tail_ok {
                        self.try_ok_hint = Some(ok_t);
                    }
                    let e_res = (|| -> Result<HirExpr, RustError> {
                        Ok(
                            if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(fut_out) = self.rpit_future_output
                                && let ExprKind::Async(__ae) = &te.kind
                                && let AsyncExpr {
                                    is_move,
                                    ret,
                                    body,
                                    capture_all_locals,
                                } = __ae.as_ref()
                            {
                                self.check_async_expr_with_out(
                                    *is_move,
                                    ret.as_deref(),
                                    body,
                                    *capture_all_locals,
                                    None,
                                    Some(fut_out),
                                    te.span,
                                )?
                            } else if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(fut_out) = self.rpit_future_output
                                && let ExprKind::Call { callee, args } = &te.kind
                                && args.len() == 1
                                && let ExprKind::Path { segs, args: __pa } = &callee.kind
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && segs.last().map(String::as_str) == Some("ready")
                                && let Some(gfid) =
                                    self.sema.resolve_generic_fn_path(segs, self.mod_id)
                                && self.sema.generic_fns[gfid.0 as usize].decl.generics.len() == 1
                                && let Some(ret_te) =
                                    self.sema.generic_fns[gfid.0 as usize].decl.ret.clone()
                                && let TypeExprKind::Path { segs: rsegs, .. } = &ret_te.kind
                                && let Some(rgid) = self.sema.resolve_generic_type_path(
                                    rsegs,
                                    self.sema.generic_fns[gfid.0 as usize].mod_id,
                                )
                                && let Ok(ready_ty) = self.sema.instantiate_generic_type_mono(
                                    rgid,
                                    vec![MonoArg::Type(fut_out)],
                                    te.span,
                                )
                            {
                                self.check_expr(te, Some(ready_ty))?
                            } else if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(ih) = self.rpit_iter_item
                            {
                                if let ExprKind::Call { callee, args } = &te.kind
                                    && args.len() == 1
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && let Some((egid, prev_idx, prev_ty)) =
                                        self.provisional_either_arm
                                    && let Some((cand_egid, cand_vidx)) = self
                                        .sema
                                        .resolve_generic_enum_variant_path(segs, self.mod_id)
                                    && cand_egid == egid
                                    && cand_vidx != prev_idx
                                    && cand_vidx < 2
                                    && prev_idx < 2
                                    && let Ok(harg) =
                                        self.check_iter_expr_with_item_hint(&args[0], ih)
                                    && let Ok(either_ty) = self.sema.instantiate_generic_type_mono(
                                        egid,
                                        if prev_idx == 0 {
                                            vec![MonoArg::Type(prev_ty), MonoArg::Type(harg.ty)]
                                        } else {
                                            vec![MonoArg::Type(harg.ty), MonoArg::Type(prev_ty)]
                                        },
                                        te.span,
                                    )
                                {
                                    let disc = match self.sema.types.get(either_ty) {
                                        TypeKind::Enum(et) => et
                                            .variants
                                            .get(cand_vidx)
                                            .map_or(cand_vidx as i128, |v| v.discriminant),
                                        _ => cand_vidx as i128,
                                    };
                                    HirExpr {
                                        kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                                            variant_idx: cand_vidx,
                                            discriminant: disc,
                                            fields: vec![(0, harg)],
                                        })),
                                        ty: either_ty,
                                        span: te.span,
                                    }
                                } else if let ExprKind::Call { callee, args } = &te.kind
                                    && args.len() == 1
                                    && let ExprKind::Path { segs, .. } = &callee.kind
                                    && matches!(
                                        segs.last().map(String::as_str),
                                        Some("Ok" | "Some")
                                    )
                                {
                                    let prev_arg0 = self.pending_arg0_hint.take();
                                    self.pending_arg0_hint = Some(PendingArgHint::IterItem(ih));
                                    let res = self.check_expr(te, None);
                                    self.pending_arg0_hint = prev_arg0;
                                    res?
                                } else if !self.rpit_iter_wrapped {
                                    let installed = if self.solves_locally()
                                        && let Some((ref rte, rmod)) = self.rpit_ret_te.clone()
                                    {
                                        let solved = crate::rust::sema::infer_cx::solve_expr::solve_generic_call_tree(
                                            self,
                                            te,
                                            None,
                                            None,
                                            self.try_ok_hint,
                                            self.try_err_hint,
                                            Some((rte, rmod)),
                                            None,
                                        );
                                        if !solved.is_empty() {
                                            self.solved_call_hints = solved;
                                            true
                                        } else {
                                            false
                                        }
                                    } else {
                                        false
                                    };
                                    let res = self.check_iter_expr_with_item_hint(te, ih);
                                    if installed {
                                        self.solved_call_hints.clear();
                                    }
                                    res?
                                } else {
                                    self.check_expr(te, tail_exp)?
                                }
                            } else if tail_exp.is_none()
                                && let Some((pr_mod, pr_te, _)) =
                                    self.expected_partial_ty.clone().or_else(|| {
                                        (self.scopes.len() <= 2)
                                            .then(|| self.partial_rpit_ret.clone())
                                            .flatten()
                                    })
                                && pr_mod == self.mod_id
                                && let ExprKind::MethodCall(__mc) = &te.kind
                                && let MethodCallExpr {
                                    receiver,
                                    method,
                                    ty_args,
                                    args,
                                } = __mc.as_ref()
                                && method == "collect"
                                && ty_args.is_empty()
                                && args.is_empty()
                            {
                                let prev_ep = self.expected_partial_ty.take();
                                let hrecv = self.check_expr(receiver, None);
                                self.expected_partial_ty = prev_ep;
                                let hrecv = hrecv?;
                                let synthetic_targs = vec![GenericArg::Type(pr_te)];
                                self.check_method_call_on_hir(
                                    hrecv,
                                    receiver.span,
                                    method,
                                    &synthetic_targs,
                                    args,
                                    None,
                                    te.span,
                                    0,
                                )?
                            } else if tail_exp.is_none()
                                && self.scopes.len() <= 2
                                && let Some(fut_out) = self.rpit_future_output
                            {
                                let prev_rfo = self.arg_future_output.replace(fut_out);
                                let res = self.check_expr(te, tail_exp);
                                self.arg_future_output = prev_rfo;
                                res?
                            } else if tail_exp.is_none()
                                && self.expected_partial_ty.is_none()
                                && self.scopes.len() <= 2
                                && let Some(pr) = self.partial_rpit_ret.clone()
                            {
                                let prev_ep = self.expected_partial_ty.replace(pr);
                                let res = self.check_expr(te, tail_exp);
                                self.expected_partial_ty = prev_ep;
                                res?
                            } else {
                                self.check_expr(te, tail_exp)?
                            },
                        )
                    })();
                    self.rpit_ret_active = saved_rpit_active;
                    if rpit_tail_ok.is_some() {
                        self.try_ok_hint = saved_tail_try_ok;
                    }
                    let e = e_res?;
                    let t = e.ty;
                    (Some(Box::new(e)), t)
                }
                None => (None, if diverged { TY_NEVER } else { TY_UNIT }),
            };

            struct DeferredRecheck {
                ast_idx: usize,
                hir_idx: usize,
                wl_snap: usize,
                scope_snap: BTreeMap<String, LocalId>,
                real_ty: TypeId,
                init_expr: Expr,
            }
            let mut recheck_target: Option<DeferredRecheck> = None;
            for (lid, hir_stmt_idx, ast_stmt_idx, wl_snap, scope_snap) in
                core::mem::take(&mut block_deferred_vecs)
            {
                if let Some(dev) = self.deferred_empty_vecs.remove(&lid) {
                    if let (Some(real_ty), Some(real_init)) = (dev.resolved_ty, dev.resolved_init) {
                        if dev.used_before_push && recheck_target.is_none() {
                            recheck_target = Some(DeferredRecheck {
                                ast_idx: ast_stmt_idx,
                                hir_idx: hir_stmt_idx,
                                wl_snap,
                                scope_snap,
                                real_ty,
                                init_expr: dev.init_expr,
                            });
                        } else if let Some(HirStmt::Let { pat, init, .. }) =
                            stmts.get_mut(hir_stmt_idx)
                        {
                            pat.ty = real_ty;
                            *init = Some(Box::new(real_init));
                        }
                    } else if dev.allow_unit_fallback {
                        let unit_vty = self.locals[lid.0 as usize].ty;
                        let real_init = self.check_expr(&dev.init_expr, Some(unit_vty))?;
                        if let Some(HirStmt::Let { pat, init, .. }) = stmts.get_mut(hir_stmt_idx) {
                            pat.ty = unit_vty;
                            *init = Some(Box::new(real_init));
                        }
                    } else {
                        self.check_expr(&dev.init_expr, None)?;
                    }
                }
            }
            if !did_recheck
                && let Some(DeferredRecheck {
                    ast_idx,
                    hir_idx,
                    wl_snap,
                    scope_snap,
                    real_ty,
                    init_expr,
                }) = recheck_target
            {
                did_recheck = true;
                self.rechecking_deferred_block = true;
                self.sema.discard_mono_worklist_from(wl_snap);
                let fresh_init = self.check_expr(&init_expr, Some(real_ty))?;
                if let Some(HirStmt::Let { pat, init, .. }) = stmts.get_mut(hir_idx) {
                    pat.ty = real_ty;
                    *init = Some(Box::new(fresh_init));
                }
                stmts.truncate(hir_idx + 1);
                if let Some(top) = self.scopes.last_mut() {
                    *top = scope_snap;
                }
                start_stmt_idx = ast_idx + 1;
                continue;
            }
            break (tail, ty);
        };
        if did_recheck {
            self.rechecking_deferred_block = false;
            self.sema
                .resurrect_discarded_fns_in_block(&stmts, tail.as_deref());
        }
        for (k, prev) in ptbh_undo.into_iter().rev() {
            if let Some(v) = prev {
                self.param_trait_bound_hints.insert(k, v);
            } else {
                self.param_trait_bound_hints.remove(&k);
            }
        }

        if let Some(block_wl_start) = items_wl_start {
            if self.sema.mono_worklist.len() > block_wl_start {
                self.drain_local_worklist(block_wl_start, false);
            }
            let local_rpits: Vec<FnId> = self.sema.modules[self.mod_id]
                .fns
                .values()
                .copied()
                .filter(|fid| self.sema.pending_rpit_fns.contains_key(fid))
                .collect();
            for rfid in local_rpits {
                if let Err(e) = self.sema.ensure_rpit_fn_checked(rfid) {
                    self.sema.pending_rpit_fns.remove(&rfid);
                    self.sema.fn_sigs[rfid.0 as usize].needs_rpit_body = false;
                    self.sema.errors.push(e);
                }
            }
            if self.sema.mono_worklist.len() > block_wl_start {
                self.drain_local_worklist(block_wl_start, false);
            }
        }

        Ok(HirBlock {
            stmts,
            tail,
            ty,
            span: block.span,
        })
    }
}
