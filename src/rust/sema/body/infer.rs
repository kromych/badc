//! Bidirectional hint inference for locals, collections, channels, destructuring, and closures.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::RustError;
use crate::rust::sema::generics::*;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    is_dotdot_expr, is_untyped_float_expr, is_untyped_int_expr, is_var_path, pat_binds_name,
    type_expr_has_infer,
};

impl<'a> BodyChecker<'a> {
    pub(in crate::rust::sema) fn resolve_partial_type_expr(
        &mut self,
        te: &TypeExpr,
        actual: TypeId,
    ) -> Result<TypeId, RustError> {
        match &te.kind {
            TypeExprKind::Infer => Ok(actual),
            TypeExprKind::Ref { mutable, inner } => match self.sema.types.get(actual).clone() {
                TypeKind::Ref { inner: act_in, .. } => {
                    let elem_ty = match (&inner.kind, self.sema.types.get(act_in).clone()) {
                        (TypeExprKind::Slice(sl_el), TypeKind::Array { elem, .. }) => {
                            let el = self.resolve_partial_type_expr(sl_el, elem)?;
                            self.sema.types.intern_slice(el)
                        }
                        (TypeExprKind::Slice(sl_el), TypeKind::Slice(elem)) => {
                            let el = self.resolve_partial_type_expr(sl_el, elem)?;
                            self.sema.types.intern_slice(el)
                        }
                        (TypeExprKind::Slice(sl_el), _)
                            if self.sema.vec_elem_ty(act_in).is_some() =>
                        {
                            let elem = self.sema.vec_elem_ty(act_in).unwrap();
                            let el = self.resolve_partial_type_expr(sl_el, elem)?;
                            self.sema.types.intern_slice(el)
                        }
                        _ => self.resolve_partial_type_expr(inner, act_in)?,
                    };
                    Ok(self.sema.types.intern_ref(*mutable, elem_ty))
                }
                _ => {
                    let elem_ty = self.resolve_partial_type_expr(inner, actual)?;
                    Ok(self.sema.types.intern_ref(*mutable, elem_ty))
                }
            },
            TypeExprKind::Ptr { mutable, inner } => {
                let inner_act = self.sema.types.deref_inner(actual).unwrap_or(actual);
                let elem_ty = match (&inner.kind, self.sema.types.get(inner_act).clone()) {
                    (TypeExprKind::Slice(sl_el), TypeKind::Array { elem, .. }) => {
                        let el = self.resolve_partial_type_expr(sl_el, elem)?;
                        self.sema.types.intern_slice(el)
                    }
                    (TypeExprKind::Slice(sl_el), TypeKind::Slice(elem)) => {
                        let el = self.resolve_partial_type_expr(sl_el, elem)?;
                        self.sema.types.intern_slice(el)
                    }
                    _ => self.resolve_partial_type_expr(inner, inner_act)?,
                };
                Ok(self.sema.types.intern_ptr(*mutable, elem_ty))
            }
            TypeExprKind::Slice(el) => {
                let act_el = match self.sema.types.get(actual).clone() {
                    TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => e,
                    _ => actual,
                };
                let resolved_el = self.resolve_partial_type_expr(el, act_el)?;
                Ok(self.sema.types.intern_slice(resolved_el))
            }
            TypeExprKind::Array(el, len_expr) => {
                let (act_el, act_len) = match self.sema.types.get(actual).clone() {
                    TypeKind::Array { elem, len } => (elem, len),
                    _ => (actual, 0),
                };
                let resolved_el = self.resolve_partial_type_expr(el, act_el)?;
                let len = if matches!(len_expr.kind, ExprKind::Path { ref segs, .. } if segs.as_slice() == ["_"])
                {
                    act_len
                } else {
                    let (cv, _) = self.sema.eval_const_expr(
                        len_expr,
                        Some(TY_USIZE),
                        self.mod_id,
                        self.self_ty,
                    )?;
                    cv.as_i128().unwrap_or(act_len as i128) as u64
                };
                Ok(self.sema.types.intern_array(resolved_el, len))
            }
            TypeExprKind::Tuple(es) => {
                if let TypeKind::Tuple(tt) = self.sema.types.get(actual).clone()
                    && tt.elems.len() == es.len()
                {
                    let mut out = Vec::with_capacity(es.len());
                    for (e, &ae) in es.iter().zip(tt.elems.iter()) {
                        out.push(self.resolve_partial_type_expr(e, ae)?);
                    }
                    return Ok(self.sema.types.intern_tuple(out));
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            TypeExprKind::Path { segs, args } if !args.is_empty() => {
                if let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
                    && let Some((og, _)) = self.sema.mono_type_origin.get(&actual)
                    && *og == gid
                {
                    return Ok(actual);
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            TypeExprKind::FnPtr {
                params,
                ret,
                abi,
                is_variadic,
            } => {
                if let TypeKind::FnPtr(fp) = self.sema.types.get(actual).clone()
                    && fp.params.len() == params.len()
                {
                    let mut out_p = Vec::with_capacity(params.len());
                    for (p, &ap) in params.iter().zip(fp.params.iter()) {
                        out_p.push(self.resolve_partial_type_expr(p, ap)?);
                    }
                    let out_r = match ret {
                        Some(r) => self.resolve_partial_type_expr(r, fp.ret)?,
                        None => TY_UNIT,
                    };
                    return Ok(self.sema.types.intern_fn_ptr(FnPtrType {
                        params: out_p,
                        ret: out_r,
                        is_c_abi: abi.as_deref() == Some("C"),
                        is_variadic: *is_variadic,
                    }));
                }
                self.sema.resolve_type(te, self.mod_id, self.self_ty)
            }
            _ => self.sema.resolve_type(te, self.mod_id, self.self_ty),
        }
    }

    pub(super) fn partial_type_seed_hint(
        &mut self,
        te: &TypeExpr,
        fallback: Option<TypeId>,
    ) -> Option<TypeId> {
        if !type_expr_has_infer(te) {
            return self.sema.resolve_type(te, self.mod_id, self.self_ty).ok();
        }
        fallback
    }

    pub(super) fn infer_local_hint(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        self.scan_stmts_for_var_hint(name, rem_stmts, tail, block_expected)
    }

    pub(super) fn infer_pat_hint_from_block(
        &mut self,
        pat: &Pat,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        match &pat.kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self.infer_local_hint(name, stmts, tail, None),
            PatKind::Tuple {
                elems: ps,
                rest_pos: None,
            } if !ps.is_empty() => {
                let mut raw = Vec::with_capacity(ps.len());
                let mut any_found = false;
                for p in ps {
                    let h = self.infer_pat_hint_from_block(p, stmts, tail);
                    if h.is_some() {
                        any_found = true;
                    }
                    raw.push(h);
                }
                if !any_found {
                    return None;
                }
                let elems: Vec<TypeId> = raw.into_iter().map(|h| h.unwrap_or(TY_I32)).collect();
                Some(self.sema.types.intern_tuple(elems))
            }
            _ => None,
        }
    }

    fn scan_stmts_for_method_args(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        self.scan_stmts_for_method_args_inner(var, methods, arity, None, stmts, tail, default_nums)
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_stmts_for_single_method_arg(
        &mut self,
        var: &str,
        method: &str,
        arity: usize,
        arg_idx: usize,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        self.scan_stmts_for_method_args_inner(
            var,
            &[method],
            arity,
            Some(arg_idx),
            stmts,
            tail,
            default_nums,
        )
        .and_then(|v| v.into_iter().next())
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_stmts_for_method_args_inner(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        only_arg: Option<usize>,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        let env_mark = self.hint_env.len();
        let mut found = None;
        for (si, st) in stmts.iter().enumerate() {
            match &st.kind {
                StmtKind::Let {
                    pat,
                    ty,
                    init,
                    else_blk,
                } => {
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok());
                    if let Some(ie) = init
                        && let Some(ts) = self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            ie,
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    if let Some(eb) = else_blk
                        && let Some(ts) = self.scan_stmts_for_method_args_inner(
                            var,
                            methods,
                            arity,
                            only_arg,
                            &eb.stmts,
                            eb.tail.as_deref(),
                            default_nums,
                        )
                    {
                        found = Some(ts);
                        break;
                    }
                    if pat_binds_name(pat, var) {
                        break;
                    }
                    let inferred = ann
                        .or_else(|| {
                            init.as_ref()
                                .and_then(|ie| self.quick_infer_expr_ty_ex(ie, default_nums))
                        })
                        .or_else(|| {
                            if !default_nums
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && bname != var
                                && let Some(ie) = init
                                && is_untyped_int_expr(ie)
                            {
                                self.infer_local_hint(bname, &stmts[si + 1..], tail, None)
                                    .filter(|&t| self.sema.types.is_int(t))
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            if self.ctor_hint_depth < 2
                                && let PatKind::Ident {
                                    name: bname,
                                    subpat: None,
                                    ..
                                } = &pat.kind
                                && bname != var
                                && let Some(ie) = init
                            {
                                self.ctor_hint_depth += 1;
                                let h = self.infer_collection_ctor_hint(
                                    bname,
                                    ie,
                                    &stmts[si + 1..],
                                    tail,
                                    None,
                                    default_nums,
                                );
                                self.ctor_hint_depth -= 1;
                                h
                            } else {
                                None
                            }
                        });
                    if let Some(bty) = inferred {
                        self.push_pat_hint_bindings(pat, bty, var);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        expr,
                        default_nums,
                    ) {
                        found = Some(ts);
                        break;
                    }
                }
                _ => {}
            }
        }
        if found.is_none()
            && let Some(te) = tail
        {
            found = self.scan_expr_for_method_args(var, methods, arity, only_arg, te, default_nums);
        }
        self.hint_env.truncate(env_mark);
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_expr_for_method_args(
        &mut self,
        var: &str,
        methods: &[&str],
        arity: usize,
        only_arg: Option<usize>,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<Vec<TypeId>> {
        match &expr.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                if methods.contains(&method.as_str())
                    && args.len() == arity
                    && is_var_path(receiver, var)
                {
                    if let Some(idx) = only_arg {
                        if let Some(t) = self.quick_infer_expr_ty_ex(&args[idx], default_nums) {
                            return Some(vec![t]);
                        }
                    } else {
                        let mut out = Vec::with_capacity(arity);
                        let mut ok = true;
                        for a in args {
                            if let Some(t) = self.quick_infer_expr_ty_ex(a, default_nums) {
                                out.push(t);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            return Some(out);
                        }
                    }
                }
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    receiver,
                    default_nums,
                ) {
                    return Some(ts);
                }
                for a in args {
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        a,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            ExprKind::Call { callee, args } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    callee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                for a in args {
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        a,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => self
                .scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &block.stmts,
                    block.tail.as_deref(),
                    default_nums,
                ),
            ExprKind::Closure { body, .. } => {
                self.scan_expr_for_method_args(var, methods, arity, only_arg, body, default_nums)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_method_args(var, methods, arity, only_arg, cond, default_nums)
                .or_else(|| {
                    self.scan_stmts_for_method_args_inner(
                        var,
                        methods,
                        arity,
                        only_arg,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        default_nums,
                    )
                })
                .or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            e,
                            default_nums,
                        )
                    })
                }),
            ExprKind::While { cond, body, .. } => self
                .scan_expr_for_method_args(var, methods, arity, only_arg, cond, default_nums)
                .or_else(|| {
                    self.scan_stmts_for_method_args_inner(
                        var,
                        methods,
                        arity,
                        only_arg,
                        &body.stmts,
                        body.tail.as_deref(),
                        default_nums,
                    )
                }),
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                }
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res.or_else(|| {
                    else_expr.as_deref().and_then(|e| {
                        self.scan_expr_for_method_args(
                            var,
                            methods,
                            arity,
                            only_arg,
                            e,
                            default_nums,
                        )
                    })
                })
            }
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, var);
                }
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    iter,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let mark = self.hint_env.len();
                let iter_elem = self.infer_for_iter_elem_ty(iter, default_nums);
                if let Some(et) = iter_elem {
                    self.push_pat_hint_bindings(pat, et, var);
                }
                let res = self.scan_stmts_for_method_args_inner(
                    var,
                    methods,
                    arity,
                    only_arg,
                    &body.stmts,
                    body.tail.as_deref(),
                    default_nums,
                );
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                if let Some(ts) = self.scan_expr_for_method_args(
                    var,
                    methods,
                    arity,
                    only_arg,
                    scrutinee,
                    default_nums,
                ) {
                    return Some(ts);
                }
                let sty = self.quick_infer_expr_ty(scrutinee);
                for a in arms {
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&a.pat, st, var);
                    }
                    let res = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        &a.body,
                        default_nums,
                    );
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                None
            }
            ExprKind::Unary { expr: e, .. }
            | ExprKind::Try(e)
            | ExprKind::Cast { expr: e, .. }
            | ExprKind::Field { base: e, .. } => {
                self.scan_expr_for_method_args(var, methods, arity, only_arg, e, default_nums)
            }
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::AssertEq { lhs, rhs, .. }
            | ExprKind::Assign { lhs, rhs }
            | ExprKind::CompoundAssign { lhs, rhs, .. }
            | ExprKind::Index {
                base: lhs,
                index: rhs,
            } => self
                .scan_expr_for_method_args(var, methods, arity, only_arg, lhs, default_nums)
                .or_else(|| {
                    self.scan_expr_for_method_args(var, methods, arity, only_arg, rhs, default_nums)
                }),
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if let Some(ts) = self.scan_expr_for_method_args(
                        var,
                        methods,
                        arity,
                        only_arg,
                        e,
                        default_nums,
                    ) {
                        return Some(ts);
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn scan_stmts_for_extend_elem_ty(
        &mut self,
        var: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        default_nums: bool,
    ) -> Option<TypeId> {
        for st in stmts {
            match &st.kind {
                StmtKind::Let { pat, init, .. } => {
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_for_extend_elem_ty(var, ie, default_nums)
                    {
                        return Some(t);
                    }
                    if pat_binds_name(pat, var) {
                        return None;
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_extend_elem_ty(var, expr, default_nums) {
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
        tail.and_then(|t| self.scan_expr_for_extend_elem_ty(var, t, default_nums))
    }

    fn scan_expr_for_extend_elem_ty(
        &mut self,
        var: &str,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "extend" && args.len() == 1 && is_var_path(receiver, var) => {
                self.infer_for_iter_elem_ty(&args[0], default_nums)
            }
            ExprKind::Block { block, .. }
            | ExprKind::Loop { body: block, .. }
            | ExprKind::While { body: block, .. }
            | ExprKind::For { body: block, .. } => self.scan_stmts_for_extend_elem_ty(
                var,
                &block.stmts,
                block.tail.as_deref(),
                default_nums,
            ),
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self
                .scan_stmts_for_extend_elem_ty(
                    var,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    default_nums,
                )
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_extend_elem_ty(var, e, default_nums))
                }),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn infer_collection_ctor_hint(
        &mut self,
        name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
        default_nums: bool,
    ) -> Option<TypeId> {
        let ExprKind::Call { callee, .. } = &init.kind else {
            return None;
        };
        let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &callee.kind
        else {
            return None;
        };
        if segs.len() < 2 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
            return None;
        }
        let ctor = segs.last()?.as_str();
        let mut gid = self
            .sema
            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)?;
        for _ in 0..4 {
            let tpl = &self.sema.generic_types[gid.0 as usize];
            if let crate::rust::sema::generics::GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { segs: asegs, .. },
                ..
            }) = &tpl.kind
                && let Some(next_gid) = self.sema.resolve_generic_type_path(asegs, tpl.mod_id)
            {
                gid = next_gid;
            } else {
                break;
            }
        }
        if let Some(exp_ty) = block_expected
            && tail.is_some_and(|t| is_var_path(t, name))
            && self
                .sema
                .mono_type_origin
                .get(&exp_ty)
                .is_some_and(|(og, _)| *og == gid)
        {
            return Some(exp_ty);
        }
        let type_name = self.sema.generic_types[gid.0 as usize].name.clone();
        if matches!(ctor, "new" | "with_capacity") {
            match type_name.as_str() {
                "Vec" | "BinaryHeap" => {
                    let elem = self
                        .scan_stmts_for_method_args(
                            name,
                            &["push"],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                        .or_else(|| {
                            self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                        })?;
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], init.span)
                        .ok();
                }
                "VecDeque" | "LinkedList" => {
                    let elem = self
                        .scan_stmts_for_method_args(
                            name,
                            &["push_back", "push_front"],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                        .or_else(|| {
                            self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                        })?;
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(elem)], init.span)
                        .ok();
                }
                "HashSet" | "IndexSet" => {
                    let elem = self
                        .scan_stmts_for_method_args(
                            name,
                            &[
                                "insert",
                                "insert_full",
                                "insert_sorted",
                                "insert_unique_unchecked",
                            ],
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| ts[0])
                        .or_else(|| {
                            self.scan_stmts_for_extend_elem_ty(name, rem_stmts, tail, default_nums)
                                .map(|et| match self.sema.types.get(et) {
                                    TypeKind::Ref {
                                        mutable: false,
                                        inner,
                                    } if !self.sema.types.is_unsized(*inner) => *inner,
                                    _ => et,
                                })
                        })?;
                    let mut margs = vec![MonoArg::Type(elem)];
                    let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    for (idx, gp) in g_params.iter().enumerate().skip(1) {
                        let def_ty = match gp {
                            GenericParam::Type {
                                default: Some(d), ..
                            } => self.sema.resolve_type(d, g_mod, None).ok(),
                            _ => None,
                        }
                        .or_else(|| {
                            if idx == 1 {
                                self.sema.resolve_type_path(
                                    &[
                                        String::new(),
                                        String::from("core"),
                                        String::from("hash"),
                                        String::from("RandomState"),
                                    ],
                                    self.mod_id,
                                    None,
                                )
                            } else {
                                None
                            }
                        })?;
                        margs.push(MonoArg::Type(def_ty));
                    }
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, margs, init.span)
                        .ok();
                }
                "BTreeSet" => {
                    let ts = self.scan_stmts_for_method_args(
                        name,
                        &["insert"],
                        1,
                        rem_stmts,
                        tail,
                        default_nums,
                    )?;
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(ts[0])], init.span)
                        .ok();
                }
                "HashMap" | "IndexMap" => {
                    let kv = self
                        .scan_stmts_for_method_args(
                            name,
                            &[
                                "insert",
                                "insert_full",
                                "insert_sorted",
                                "insert_unique_unchecked",
                            ],
                            2,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .map(|ts| (ts[0], ts[1]))
                        .or_else(|| {
                            self.scan_stmts_for_method_args(
                                name,
                                &["shift_insert", "insert_before"],
                                3,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                            .map(|ts| (ts[1], ts[2]))
                        })
                        .or_else(|| {
                            let et = self.scan_stmts_for_extend_elem_ty(
                                name,
                                rem_stmts,
                                tail,
                                default_nums,
                            )?;
                            if let TypeKind::Tuple(tt) = self.sema.types.get(et)
                                && tt.elems.len() == 2
                            {
                                let peel = |t: TypeId| match self.sema.types.get(t) {
                                    TypeKind::Ref {
                                        mutable: false,
                                        inner,
                                    } if !self.sema.types.is_unsized(*inner) => *inner,
                                    _ => t,
                                };
                                Some((peel(tt.elems[0]), peel(tt.elems[1])))
                            } else {
                                None
                            }
                        })?;
                    let mut margs = vec![MonoArg::Type(kv.0), MonoArg::Type(kv.1)];
                    let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    for (idx, gp) in g_params.iter().enumerate().skip(2) {
                        let def_ty = match gp {
                            GenericParam::Type {
                                default: Some(d), ..
                            } => self.sema.resolve_type(d, g_mod, None).ok(),
                            _ => None,
                        }
                        .or_else(|| {
                            if idx == 2 {
                                self.sema.resolve_type_path(
                                    &[
                                        String::new(),
                                        String::from("core"),
                                        String::from("hash"),
                                        String::from("RandomState"),
                                    ],
                                    self.mod_id,
                                    None,
                                )
                            } else {
                                None
                            }
                        })?;
                        margs.push(MonoArg::Type(def_ty));
                    }
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, margs, init.span)
                        .ok();
                }
                "RawTable" => {
                    let val_ty = self
                        .scan_stmts_for_single_method_arg(
                            name,
                            "insert",
                            3,
                            1,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .or_else(|| {
                            self.scan_stmts_for_single_method_arg(
                                name,
                                "insert",
                                3,
                                2,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                            .and_then(|ht| {
                                let p0 = self
                                    .sema
                                    .closures
                                    .get(&ht)
                                    .and_then(|ci| ci.params.first().copied())
                                    .or_else(|| match self.sema.types.get(ht) {
                                        TypeKind::FnPtr(fp) => fp.params.first().copied(),
                                        _ => None,
                                    })?;
                                Some(self.sema.types.deref_inner(p0).unwrap_or(p0))
                            })
                        })?;
                    let mut margs = vec![MonoArg::Type(val_ty)];
                    let g_params = self.sema.generic_types[gid.0 as usize].generics.clone();
                    let g_mod = self.sema.generic_types[gid.0 as usize].mod_id;
                    for gp in g_params.iter().skip(1) {
                        if let GenericParam::Type {
                            default: Some(d), ..
                        } = gp
                            && let Ok(dt) = self.sema.resolve_type(d, g_mod, None)
                        {
                            margs.push(MonoArg::Type(dt));
                        }
                    }
                    if margs.len() == g_params.len() {
                        return self
                            .sema
                            .instantiate_generic_type_mono(gid, margs, init.span)
                            .ok();
                    }
                }
                "Punctuated" => {
                    let t_ty = self
                        .scan_stmts_for_single_method_arg(
                            name,
                            "push_value",
                            1,
                            0,
                            rem_stmts,
                            tail,
                            default_nums,
                        )
                        .or_else(|| {
                            self.scan_stmts_for_single_method_arg(
                                name,
                                "push",
                                1,
                                0,
                                rem_stmts,
                                tail,
                                default_nums,
                            )
                        });
                    let p_ty = self.scan_stmts_for_single_method_arg(
                        name,
                        "push_punct",
                        1,
                        0,
                        rem_stmts,
                        tail,
                        default_nums,
                    );
                    if let (Some(tt), Some(pt)) = (t_ty, p_ty) {
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                gid,
                                vec![MonoArg::Type(tt), MonoArg::Type(pt)],
                                init.span,
                            )
                            .ok();
                    }
                }
                "BTreeMap" => {
                    let ts = self.scan_stmts_for_method_args(
                        name,
                        &["insert"],
                        2,
                        rem_stmts,
                        tail,
                        default_nums,
                    )?;
                    return self
                        .sema
                        .instantiate_generic_type_mono(
                            gid,
                            vec![MonoArg::Type(ts[0]), MonoArg::Type(ts[1])],
                            init.span,
                        )
                        .ok();
                }
                _ => {}
            }
        }
        // Generic fallback for any 1-type-parameter container/wrapper (e.g. `Attr::none`, `VecAttr::none`):
        // inspect its inherent methods whose parameter has type `T` or `Option<T>` and infer `T` from calls on `name`.
        if self.sema.generic_types[gid.0 as usize].generics.len() == 1
            && matches!(
                self.sema.generic_types[gid.0 as usize].generics[0],
                GenericParam::Type { .. }
            )
        {
            let mut method_specs: Vec<(String, usize, usize, bool)> = Vec::new();
            for imp in &self.sema.generic_impls {
                if imp.block.generics.len() != 1 {
                    continue;
                }
                let GenericParam::Type { name: tname, .. } = &imp.block.generics[0] else {
                    continue;
                };
                let TypeExprKind::Path { segs: tsegs, .. } = &imp.block.target.kind else {
                    continue;
                };
                if self.sema.resolve_generic_type_path(tsegs, imp.mod_id) != Some(gid) {
                    continue;
                }
                for it in &imp.block.items {
                    if let ItemKind::Fn(f) = &it.kind
                        && matches!(f.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let arity = f.params.len() - 1;
                        for (arg_idx, p) in f.params.iter().skip(1).enumerate() {
                            if let FnParam::Typed { ty, .. } = p {
                                match &ty.kind {
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.len() == 1
                                        && pargs.is_empty()
                                        && psegs[0] == *tname =>
                                    {
                                        method_specs.push((f.name.clone(), arity, arg_idx, false));
                                    }
                                    TypeExprKind::Path {
                                        segs: psegs,
                                        args: pargs,
                                    } if psegs.last().map(String::as_str) == Some("Option")
                                        && pargs.len() == 1
                                        && matches!(
                                            &pargs[0],
                                            GenericArg::Type(TypeExpr {
                                                kind: TypeExprKind::Path { segs: isegs, args: iargs },
                                                ..
                                            }) if isegs.len() == 1 && iargs.is_empty() && isegs[0] == *tname
                                        ) =>
                                    {
                                        method_specs.push((f.name.clone(), arity, arg_idx, true));
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            for (mname, arity, arg_idx, is_opt) in method_specs {
                if let Some(mut t) = self.scan_stmts_for_single_method_arg(
                    name,
                    &mname,
                    arity,
                    arg_idx,
                    rem_stmts,
                    tail,
                    default_nums,
                ) {
                    if is_opt {
                        let Some(inner) = (match self.sema.types.get(t) {
                            TypeKind::Enum(et) => et
                                .variants
                                .iter()
                                .find(|v| v.name == "Some" && v.fields.len() == 1)
                                .map(|v| v.fields[0].ty),
                            _ => None,
                        }) else {
                            continue;
                        };
                        t = inner;
                    }
                    return self
                        .sema
                        .instantiate_generic_type_mono(gid, vec![MonoArg::Type(t)], init.span)
                        .ok();
                }
            }
        }
        None
    }

    pub(super) fn infer_channel_ctor_hint(
        &mut self,
        tx_name: &str,
        init: &Expr,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let ExprKind::Call { callee, .. } = &init.kind else {
            return None;
        };
        let ExprKind::Path { segs, ty_args, .. } = &callee.kind else {
            return None;
        };
        if !ty_args.is_empty() {
            return None;
        }
        let fname = segs.last()?.as_str();
        if !matches!(fname, "channel" | "sync_channel") {
            return None;
        }
        let ts = self.scan_stmts_for_method_args(
            tx_name,
            &["send", "try_send"],
            1,
            rem_stmts,
            tail,
            false,
        )?;
        let sender_name = if fname == "sync_channel" {
            "SyncSender"
        } else {
            "Sender"
        };
        let tx_gid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("sync"),
                String::from("mpsc"),
                String::from(sender_name),
            ],
            self.mod_id,
        )?;
        let rx_gid = self.sema.resolve_generic_type_path(
            &[
                String::new(),
                String::from("core"),
                String::from("sync"),
                String::from("mpsc"),
                String::from("Receiver"),
            ],
            self.mod_id,
        )?;
        let tx_ty = self
            .sema
            .instantiate_generic_type_mono(tx_gid, vec![MonoArg::Type(ts[0])], init.span)
            .ok()?;
        let rx_ty = self
            .sema
            .instantiate_generic_type_mono(rx_gid, vec![MonoArg::Type(ts[0])], init.span)
            .ok()?;
        Some(self.sema.types.intern_tuple(vec![tx_ty, rx_ty]))
    }

    pub(super) fn infer_uninit_pat_ty(
        &mut self,
        pat: &Pat,
        rem: &[Stmt],
        tail: Option<&Expr>,
        expected: Option<TypeId>,
    ) -> Option<TypeId> {
        match &pat.kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self
                .infer_local_hint(name, rem, tail, expected)
                .or_else(|| self.infer_untyped_assign_fallback(name, rem, tail)),
            PatKind::Tuple { elems, .. } => {
                if elems.is_empty() {
                    return Some(TY_UNIT);
                }
                let mut tys = Vec::with_capacity(elems.len());
                for p in elems {
                    tys.push(self.infer_uninit_pat_ty(p, rem, tail, expected)?);
                }
                Some(self.sema.types.intern_tuple(tys))
            }
            PatKind::Wildcard => Some(TY_UNIT),
            _ => None,
        }
    }

    pub(super) fn scan_destr_assign_hint(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        name: &str,
        allow_untyped_default: bool,
    ) -> Option<TypeId> {
        let infer_rhs = |this: &mut Self, e: &Expr| -> Option<TypeId> {
            if !is_untyped_int_expr(e)
                && !is_untyped_float_expr(e)
                && let Some(t) = this.quick_infer_expr_ty(e)
            {
                return Some(t);
            }
            if allow_untyped_default {
                if is_untyped_int_expr(e) {
                    return Some(TY_I32);
                }
                if is_untyped_float_expr(e) {
                    return Some(TY_F64);
                }
            }
            None
        };
        if is_var_path(lhs, name) {
            return infer_rhs(self, rhs);
        }
        match (&lhs.kind, &rhs.kind) {
            (ExprKind::Tuple(ls), ExprKind::Tuple(rs)) => {
                let n = rs.len();
                let dot_pos = ls.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&ls[..p], &ls[p + 1..]),
                    None => (&ls[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (l, r) in prefix.iter().zip(rs.iter()) {
                        if let Some(t) =
                            self.scan_destr_assign_hint(l, r, name, allow_untyped_default)
                        {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, l) in suffix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_assign_hint(
                            l,
                            &rs[suf_start + j],
                            name,
                            allow_untyped_default,
                        ) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Array(ls), ExprKind::Array(rs)) => {
                let n = rs.len();
                let dot_pos = ls.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&ls[..p], &ls[p + 1..]),
                    None => (&ls[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (l, r) in prefix.iter().zip(rs.iter()) {
                        if let Some(t) =
                            self.scan_destr_assign_hint(l, r, name, allow_untyped_default)
                        {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, l) in suffix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_assign_hint(
                            l,
                            &rs[suf_start + j],
                            name,
                            allow_untyped_default,
                        ) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Array(ls), ExprKind::ArrayRepeat { value, .. }) => {
                for l in ls {
                    if !is_dotdot_expr(l)
                        && let Some(t) =
                            self.scan_destr_assign_hint(l, value, name, allow_untyped_default)
                    {
                        return Some(t);
                    }
                }
                None
            }
            (
                ExprKind::StructLit {
                    path: lpath,
                    fields: lfields,
                    ..
                },
                _,
            ) => {
                if let ExprKind::StructLit {
                    fields: rfields, ..
                } = &rhs.kind
                {
                    for (lname, lexpr) in lfields {
                        if let Some((_, rexpr)) = rfields.iter().find(|(rn, _)| rn == lname)
                            && let Some(t) = self.scan_destr_assign_hint(
                                lexpr,
                                rexpr,
                                name,
                                allow_untyped_default,
                            )
                        {
                            return Some(t);
                        }
                    }
                }
                if let Some(st_ty) = self
                    .sema
                    .resolve_type_path(lpath, self.mod_id, self.self_ty)
                    && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                {
                    for (lname, lexpr) in lfields {
                        if let Some(fi) = st.fields.iter().find(|f| f.name == *lname)
                            && let Some(t) = self.scan_destr_lhs_against_ty(lexpr, fi.ty, name)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (
                ExprKind::Call {
                    callee: lcallee,
                    args: largs,
                },
                _,
            ) => {
                if let ExprKind::Call { args: rargs, .. } = &rhs.kind {
                    let n = rargs.len();
                    let dot_pos = largs.iter().position(is_dotdot_expr);
                    let (prefix, suffix) = match dot_pos {
                        Some(p) => (&largs[..p], &largs[p + 1..]),
                        None => (&largs[..], &[][..]),
                    };
                    if prefix.len() + suffix.len() <= n {
                        for (l, r) in prefix.iter().zip(rargs.iter()) {
                            if let Some(t) =
                                self.scan_destr_assign_hint(l, r, name, allow_untyped_default)
                            {
                                return Some(t);
                            }
                        }
                        let suf_start = n - suffix.len();
                        for (j, l) in suffix.iter().enumerate() {
                            if let Some(t) = self.scan_destr_assign_hint(
                                l,
                                &rargs[suf_start + j],
                                name,
                                allow_untyped_default,
                            ) {
                                return Some(t);
                            }
                        }
                    }
                }
                if let ExprKind::Path { segs, .. } = &lcallee.kind {
                    if let Some(st_ty) =
                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    {
                        return self.scan_destr_lhs_against_ty(lhs, st_ty, name);
                    }
                    if let Some((et_ty, _)) =
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    {
                        return self.scan_destr_lhs_against_ty(lhs, et_ty, name);
                    }
                }
                None
            }
            _ => {
                if let Some(rty) = self.quick_infer_expr_ty(rhs) {
                    return self.scan_destr_lhs_against_ty(lhs, rty, name);
                }
                None
            }
        }
    }

    fn scan_destr_lhs_against_ty(&mut self, lhs: &Expr, ty: TypeId, name: &str) -> Option<TypeId> {
        if is_var_path(lhs, name) {
            return Some(ty);
        }
        match (&lhs.kind, self.sema.types.get(ty).clone()) {
            (ExprKind::Tuple(ls), TypeKind::Tuple(tt)) => {
                let n = tt.elems.len();
                let dot_pos = ls.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&ls[..p], &ls[p + 1..]),
                    None => (&ls[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (i, l) in prefix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_lhs_against_ty(l, tt.elems[i], name) {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, l) in suffix.iter().enumerate() {
                        if let Some(t) =
                            self.scan_destr_lhs_against_ty(l, tt.elems[suf_start + j], name)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Array(ls), TypeKind::Array { elem, .. }) => {
                for l in ls {
                    if !is_dotdot_expr(l)
                        && let Some(t) = self.scan_destr_lhs_against_ty(l, elem, name)
                    {
                        return Some(t);
                    }
                }
                None
            }
            (ExprKind::StructLit { fields, .. }, TypeKind::Struct(st)) => {
                for (fname, fexpr) in fields {
                    if let Some(fi) = st.fields.iter().find(|f| f.name == *fname)
                        && let Some(t) = self.scan_destr_lhs_against_ty(fexpr, fi.ty, name)
                    {
                        return Some(t);
                    }
                }
                None
            }
            (ExprKind::Call { args, .. }, TypeKind::Struct(st)) => {
                let n = st.fields.len();
                let dot_pos = args.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&args[..p], &args[p + 1..]),
                    None => (&args[..], &[][..]),
                };
                if prefix.len() + suffix.len() <= n {
                    for (i, a) in prefix.iter().enumerate() {
                        if let Some(t) = self.scan_destr_lhs_against_ty(a, st.fields[i].ty, name) {
                            return Some(t);
                        }
                    }
                    let suf_start = n - suffix.len();
                    for (j, a) in suffix.iter().enumerate() {
                        if let Some(t) =
                            self.scan_destr_lhs_against_ty(a, st.fields[suf_start + j].ty, name)
                        {
                            return Some(t);
                        }
                    }
                }
                None
            }
            (ExprKind::Call { callee, args }, TypeKind::Enum(et)) => {
                let vname = match &callee.kind {
                    ExprKind::Path { segs, .. } => segs.last().map(String::as_str).unwrap_or(""),
                    _ => "",
                };
                if let Some(var) = et.variants.iter().find(|v| v.name == vname) {
                    let n = var.fields.len();
                    let dot_pos = args.iter().position(is_dotdot_expr);
                    let (prefix, suffix) = match dot_pos {
                        Some(p) => (&args[..p], &args[p + 1..]),
                        None => (&args[..], &[][..]),
                    };
                    if prefix.len() + suffix.len() <= n {
                        for (i, a) in prefix.iter().enumerate() {
                            if let Some(t) =
                                self.scan_destr_lhs_against_ty(a, var.fields[i].ty, name)
                            {
                                return Some(t);
                            }
                        }
                        let suf_start = n - suffix.len();
                        for (j, a) in suffix.iter().enumerate() {
                            if let Some(t) = self.scan_destr_lhs_against_ty(
                                a,
                                var.fields[suf_start + j].ty,
                                name,
                            ) {
                                return Some(t);
                            }
                        }
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn infer_untyped_assign_fallback(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        for st in stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_untyped_assign(name, expr) {
                        return Some(t);
                    }
                }
                StmtKind::Let { pat, init, .. } => {
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_untyped_assign(name, ie)
                    {
                        return Some(t);
                    }
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        tail.and_then(|e| self.scan_expr_untyped_assign(name, e))
    }

    fn scan_expr_untyped_assign(&mut self, name: &str, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } => {
                if is_var_path(lhs, name) {
                    if is_untyped_int_expr(rhs) {
                        return Some(TY_I32);
                    } else if is_untyped_float_expr(rhs) {
                        return Some(TY_F64);
                    }
                }
                self.scan_destr_assign_hint(lhs, rhs, name, true)
            }
            ExprKind::Block { block, .. } => {
                self.infer_untyped_assign_fallback(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self
                .infer_untyped_assign_fallback(name, &then_blk.stmts, then_blk.tail.as_deref())
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_untyped_assign(name, e))
                }),
            _ => None,
        }
    }

    pub(super) fn infer_let_scrutinee_hint(
        &mut self,
        pat: &Pat,
        scrutinee: &Expr,
        body: &Block,
    ) -> Option<TypeId> {
        if !self.expr_has_unbound_generic_ret(scrutinee) {
            return None;
        }
        let PatKind::TupleStruct { path, elems, .. } = &pat.kind else {
            return None;
        };
        if elems.len() != 1 {
            return None;
        }
        let inner_ty = match &elems[0].kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)?,
            PatKind::Tuple { elems: telems, .. } if !telems.is_empty() => {
                let mut elem_tys = Vec::with_capacity(telems.len());
                for te in telems {
                    let PatKind::Ident {
                        name, subpat: None, ..
                    } = &te.kind
                    else {
                        return None;
                    };
                    let ty =
                        self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), None)?;
                    elem_tys.push(ty);
                }
                self.sema.types.intern_tuple(elem_tys)
            }
            _ => return None,
        };
        match path.last().map(String::as_str) {
            Some("Ok") => {
                let res_gid = self.sema.core_result_gid()?;
                let err_ty = if let TypeKind::Enum(ret_et) =
                    self.sema.types.get(self.ret_ty).clone()
                    && let Some(ev) = ret_et
                        .variants
                        .iter()
                        .find(|v| v.name == "Err" && v.fields.len() == 1)
                {
                    ev.fields[0].ty
                } else {
                    TY_UNIT
                };
                self.sema
                    .instantiate_generic_type_mono(
                        res_gid,
                        vec![MonoArg::Type(inner_ty), MonoArg::Type(err_ty)],
                        scrutinee.span,
                    )
                    .ok()
            }
            Some("Some") => {
                let opt_gid = self.sema.core_option_gid()?;
                self.sema
                    .instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(inner_ty)],
                        scrutinee.span,
                    )
                    .ok()
            }
            _ => None,
        }
    }

    pub(super) fn infer_closure_sig_hint(
        &mut self,
        name: &str,
        rem_stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        for st in rem_stmts {
            match &st.kind {
                StmtKind::Let { pat, ty, init, .. } => {
                    let ann = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok());
                    if let Some(ie) = init
                        && let Some(sig) = self.scan_expr_for_closure_sig(name, ie, ann)
                    {
                        return Some(sig);
                    }
                    if pat_binds_name(pat, name) {
                        return None;
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, expr, None) {
                        return Some(sig);
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        tail.and_then(|t| self.scan_expr_for_closure_sig(name, t, block_expected))
    }

    fn scan_expr_for_closure_sig(
        &mut self,
        name: &str,
        expr: &Expr,
        expected: Option<TypeId>,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        match &expr.kind {
            ExprKind::Call { callee, args } => {
                if is_var_path(callee, name) {
                    let mut ptys = Vec::with_capacity(args.len());
                    for a in args {
                        let aty = self.quick_infer_expr_ty(a).or_else(|| {
                            if is_untyped_int_expr(a) {
                                Some(TY_I32)
                            } else if is_untyped_float_expr(a) {
                                Some(TY_F64)
                            } else {
                                None
                            }
                        })?;
                        ptys.push(aty);
                    }
                    return Some((ptys, expected));
                }
                for a in args {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, None) {
                        return Some(sig);
                    }
                }
                self.scan_expr_for_closure_sig(name, callee, None)
            }
            ExprKind::Return { value: Some(v) } => {
                let rexp = if self.is_inferring_ret {
                    self.inferred_ret
                } else {
                    Some(self.ret_ty)
                };
                self.scan_expr_for_closure_sig(name, v, rexp)
            }
            ExprKind::AssertEq { lhs, rhs, .. } | ExprKind::Binary { lhs, rhs, .. } => self
                .scan_expr_for_closure_sig(name, lhs, None)
                .or_else(|| self.scan_expr_for_closure_sig(name, rhs, None)),
            ExprKind::Unary { expr: inner, .. } => {
                self.scan_expr_for_closure_sig(name, inner, None)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                for (i, a) in args.iter().enumerate() {
                    if is_var_path(a, name)
                        && let Some(rty) = self.quick_infer_expr_ty(receiver)
                        && let Some(sig) = self.method_param_closure_hint(rty, method, i)
                    {
                        return Some(sig);
                    }
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, a, None) {
                        return Some(sig);
                    }
                }
                self.scan_expr_for_closure_sig(name, receiver, None)
            }
            ExprKind::Block { block, .. } => {
                self.infer_closure_sig_hint(name, &block.stmts, block.tail.as_deref(), expected)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_closure_sig(name, cond, None)
                .or_else(|| {
                    self.infer_closure_sig_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        expected,
                    )
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_closure_sig(name, e, expected))
                }),
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, e, None) {
                        return Some(sig);
                    }
                }
                None
            }
            ExprKind::StructLit { fields, base, .. } => {
                for (_, fval) in fields {
                    if let Some(sig) = self.scan_expr_for_closure_sig(name, fval, None) {
                        return Some(sig);
                    }
                }
                base.as_deref()
                    .and_then(|b| self.scan_expr_for_closure_sig(name, b, None))
            }
            ExprKind::Match { scrutinee, arms } => {
                if let Some(sig) = self.scan_expr_for_closure_sig(name, scrutinee, None) {
                    return Some(sig);
                }
                let sty = self.quick_infer_expr_ty(scrutinee);
                for arm in arms {
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&arm.pat, st, name);
                    }
                    let res = self.scan_expr_for_closure_sig(name, &arm.body, expected);
                    self.hint_env.truncate(mark);
                    if let Some(sig) = res {
                        return Some(sig);
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn method_param_closure_hint(
        &mut self,
        rty: TypeId,
        method: &str,
        arg_idx: usize,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let mut cur = rty;
        loop {
            if let Some((impl_idx, imp_subst, fdecl, _attrs, imp_mod, _file)) =
                self.sema.find_generic_impl_method(cur, method)
            {
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if let Some(&pte) = typed_params.get(arg_idx) {
                    let mut all_gens = self.sema.generic_impls[impl_idx].block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    if let Some(sig) = self.closure_hint_for_param(
                        pte,
                        &all_gens,
                        imp_mod,
                        Some(cur),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                        None,
                    ) {
                        return Some(sig);
                    }
                }
            }
            if let Some((impl_idx, imp_subst, fdecl, _attrs, fn_mod, _file)) = self
                .sema
                .find_trait_impl_method_ex(cur, method, None, &[], true)
            {
                let typed_params: Vec<&TypeExpr> = fdecl
                    .params
                    .iter()
                    .filter_map(|p| match p {
                        FnParam::Typed { ty, .. } => Some(ty),
                        _ => None,
                    })
                    .collect();
                if let Some(&pte) = typed_params.get(arg_idx) {
                    let mut all_gens = self.sema.trait_impls[impl_idx].block.generics.clone();
                    all_gens.extend(fdecl.generics.iter().cloned());
                    if let Some(sig) = self.closure_hint_for_param(
                        pte,
                        &all_gens,
                        fn_mod,
                        Some(cur),
                        Some(&imp_subst),
                        &BTreeMap::new(),
                        &BTreeMap::new(),
                        None,
                    ) {
                        return Some(sig);
                    }
                }
            }
            if let TypeKind::Ref { inner, .. } = self.sema.types.get(cur)
                && !self.sema.types.is_unsized(*inner)
            {
                cur = *inner;
                continue;
            }
            break;
        }
        None
    }
}
