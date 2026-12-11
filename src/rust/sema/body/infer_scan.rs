//! Forward variable-use scanning and quick bottom-up expression type inference.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::sema::generics::*;
use crate::rust::token::FloatSuffix;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{
    is_untyped_float_expr, is_untyped_int_expr, is_var_path, pat_binds_any_var, pat_binds_name,
    type_expr_has_infer, type_expr_mentions_ident,
};

impl<'a> BodyChecker<'a> {
    pub(super) fn unwrap_var_use(
        &mut self,
        expr: &Expr,
        name: &str,
        expected: TypeId,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } if segs.len() == 1
                && segs[0] == name
                && parent_ty_args.is_empty()
                && ty_args.is_empty() =>
            {
                Some(expected)
            }
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr: inner,
            } => self.unwrap_var_use(inner, name, expected),
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let ref_ty = self.sema.types.intern_ref(false, expected);
                self.unwrap_var_use(inner, name, ref_ty)
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr: inner,
            } => {
                let pointee = self.sema.types.deref_inner(expected)?;
                self.unwrap_var_use(inner, name, pointee)
            }
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinOpKind::Add
                | BinOpKind::Sub
                | BinOpKind::Mul
                | BinOpKind::Div
                | BinOpKind::Rem
                | BinOpKind::BitAnd
                | BinOpKind::BitOr
                | BinOpKind::BitXor => self
                    .unwrap_var_use(lhs, name, expected)
                    .or_else(|| self.unwrap_var_use(rhs, name, expected)),
                BinOpKind::Shl | BinOpKind::Shr => self.unwrap_var_use(lhs, name, expected),
                _ => None,
            },
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if method == "clone" && args.is_empty() => {
                self.unwrap_var_use(receiver, name, expected)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } if matches!(
                method.as_str(),
                "as_ref" | "as_mut" | "build" | "into_inner" | "get"
            ) && args.is_empty() =>
            {
                // `z.as_ref()` expecting `Option<&T>` -> `z` has type `Option<T>`.
                if (method == "as_ref" || method == "as_mut")
                    && let Some((gid, mono_args)) =
                        self.sema.mono_type_origin.get(&expected).cloned()
                    && self.sema.generic_types[gid.0 as usize].name == "Option"
                    && let Some(MonoArg::Type(inner_ref)) = mono_args.first()
                    && let Some(inner_t) = self.sema.types.deref_inner(*inner_ref)
                    && let Ok(opt_t) = self.sema.instantiate_generic_type_mono(
                        gid,
                        vec![MonoArg::Type(inner_t)],
                        expr.span,
                    )
                {
                    return self.unwrap_var_use(receiver, name, opt_t);
                }
                // Reverse-infer a generic builder receiver (e.g. `stream.build()` expecting
                // `RcVec<T>`, or `stream.as_mut()` expecting `RcVecMut<T>` -> `RcVecBuilder<T>`).
                let n_gi = self.sema.generic_impls.len();
                for idx in 0..n_gi {
                    let fdecl_opt =
                        self.sema.generic_impls[idx]
                            .block
                            .items
                            .iter()
                            .find_map(|it| match &it.kind {
                                ItemKind::Fn(f)
                                    if f.name == *method
                                        && f.generics.is_empty()
                                        && f.params.len() == 1
                                        && matches!(
                                            f.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        ) =>
                                {
                                    Some(f.ret.clone())
                                }
                                _ => None,
                            });
                    let Some(Some(ret_te)) = fdecl_opt else {
                        continue;
                    };
                    let imp_mod = self.sema.generic_impls[idx].mod_id;
                    let imp_gens = self.sema.generic_impls[idx].block.generics.clone();
                    let imp_target = self.sema.generic_impls[idx].block.target.clone();
                    if imp_gens.is_empty() {
                        continue;
                    }
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    self.sema.unify_type_expr(
                        &ret_te,
                        expected,
                        &imp_gens,
                        &mut inf_types,
                        &mut inf_consts,
                        imp_mod,
                        None,
                    );
                    if (!inf_types.is_empty() || !inf_consts.is_empty())
                        && let Some(recv_ty) = self.try_resolve_under(
                            &imp_target,
                            imp_mod,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                        )
                        && let Some(t) = self.unwrap_var_use(receiver, name, recv_ty)
                    {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Tuple(es) => {
                if let TypeKind::Tuple(ts) = self.sema.types.get(expected).clone()
                    && es.len() == ts.elems.len()
                {
                    for (e, &et) in es.iter().zip(ts.elems.iter()) {
                        if let Some(t) = self.unwrap_var_use(e, name, et) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::Array(es) => {
                if let TypeKind::Array { elem, .. } = self.sema.types.get(expected).clone() {
                    for e in es {
                        if let Some(t) = self.unwrap_var_use(e, name, elem) {
                            return Some(t);
                        }
                    }
                }
                None
            }
            ExprKind::StructLit { fields, base, .. } => {
                if let TypeKind::Struct(st) = self.sema.types.get(expected).clone() {
                    for (fname, fval) in fields {
                        if let Some(fi) = st.fields.iter().find(|f| f.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                }
                base.as_deref()
                    .and_then(|b| self.unwrap_var_use(b, name, expected))
            }
            ExprKind::Call { callee, args } if !args.is_empty() => {
                if let ExprKind::Path { segs, .. } = &callee.kind {
                    if args.len() == 1 {
                        if segs.len() >= 2 && segs.last().map(String::as_str) == Some("new") {
                            if let Some(inner) = self
                                .sema
                                .box_inner_ty(expected)
                                .or_else(|| self.sema.rc_inner_ty(expected))
                            {
                                return self.unwrap_var_use(&args[0], name, inner);
                            }
                            if let Some((gid, mono_args)) =
                                self.sema.mono_type_origin.get(&expected).cloned()
                                && self.sema.generic_types[gid.0 as usize].name
                                    == segs[segs.len() - 2]
                                && mono_args.len() == 1
                                && let MonoArg::Type(inner) = mono_args[0]
                            {
                                return self.unwrap_var_use(&args[0], name, inner);
                            }
                        }
                        if segs.last().map(String::as_str) == Some("Some")
                            && let Some((gid, mono_args)) =
                                self.sema.mono_type_origin.get(&expected).cloned()
                            && self.sema.generic_types[gid.0 as usize].name == "Option"
                            && let Some(MonoArg::Type(inner)) = mono_args.first()
                        {
                            return self.unwrap_var_use(&args[0], name, *inner);
                        }
                        if matches!(segs.last().map(String::as_str), Some("Ok" | "Err"))
                            && let Some((gid, mono_args)) =
                                self.sema.mono_type_origin.get(&expected).cloned()
                            && self.sema.generic_types[gid.0 as usize].name == "Result"
                        {
                            let idx = if segs.last().map(String::as_str) == Some("Ok") {
                                0
                            } else {
                                1
                            };
                            if let Some(MonoArg::Type(inner)) = mono_args.get(idx) {
                                return self.unwrap_var_use(&args[0], name, *inner);
                            }
                        }
                        // Unwrap single-arg identity generic calls such as `must_use(u)` / `identity(u)`.
                        if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                            let decl = &self.sema.generic_fns[gfid.0 as usize].decl;
                            if decl.generics.len() == 1
                                && let GenericParam::Type { name: gname, .. } = &decl.generics[0]
                                && decl.params.len() == 1
                                && let FnParam::Typed {
                                    ty:
                                        TypeExpr {
                                            kind:
                                                TypeExprKind::Path {
                                                    segs: psegs,
                                                    args: pargs,
                                                },
                                            ..
                                        },
                                    ..
                                } = &decl.params[0]
                                && psegs.len() == 1
                                && pargs.is_empty()
                                && psegs[0] == *gname
                                && let Some(TypeExpr {
                                    kind:
                                        TypeExprKind::Path {
                                            segs: rsegs,
                                            args: rargs,
                                        },
                                    ..
                                }) = &decl.ret
                                && rsegs.len() == 1
                                && rargs.is_empty()
                                && rsegs[0] == *gname
                            {
                                return self.unwrap_var_use(&args[0], name, expected);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && let Some(fn_name) = segs.last()
                        && let Some((_idx, imp_subst, fdecl, _attrs, imp_mod, _file)) =
                            self.sema.find_generic_impl_method(expected, fn_name)
                        && !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }))
                    {
                        let typed_params: Vec<&TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty),
                                _ => None,
                            })
                            .collect();
                        if typed_params.len() == args.len() {
                            for (a, pte) in args.iter().zip(typed_params.iter()) {
                                if let Some(pty) = self.try_resolve_under(
                                    pte,
                                    imp_mod,
                                    Some(expected),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                ) && let Some(t) = self.unwrap_var_use(a, name, pty)
                                {
                                    return Some(t);
                                }
                            }
                        }
                    }
                }
                None
            }
            ExprKind::Block { block, .. } => self.scan_stmts_for_var_hint(
                name,
                &block.stmts,
                block.tail.as_deref(),
                Some(expected),
            ),
            ExprKind::Match { arms, .. } => {
                for arm in arms {
                    if pat_binds_name(&arm.pat, name) {
                        continue;
                    }
                    if let Some(t) = self.unwrap_var_use(&arm.body, name, expected) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => self
                .scan_stmts_for_var_hint(
                    name,
                    &then_blk.stmts,
                    then_blk.tail.as_deref(),
                    Some(expected),
                )
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.unwrap_var_use(e, name, expected))
                }),
            ExprKind::IfLet {
                pat,
                then_blk,
                else_expr,
                ..
            } => {
                if !pat_binds_name(pat, name)
                    && let Some(t) = self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        Some(expected),
                    )
                {
                    return Some(t);
                }
                else_expr
                    .as_deref()
                    .and_then(|e| self.unwrap_var_use(e, name, expected))
            }
            _ => None,
        }
    }

    pub(super) fn scan_stmts_for_var_hint(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        let env_mark = self.hint_env.len();
        let shadowed = stmts
            .iter()
            .any(|st| matches!(&st.kind, StmtKind::Let { pat, .. } if pat_binds_name(pat, name)));
        if !shadowed
            && let Some(te) = tail
            && let Some(exp) = block_expected
            && let Some(t) = self.unwrap_var_use(te, name, exp)
        {
            return Some(t);
        }
        let mut found = None;
        let mut push_untyped_fallback: Option<TypeId> = None;
        for (idx_s, st) in stmts.iter().enumerate() {
            let rem_s = &stmts[idx_s + 1..];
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
                    if let Some(ie) = init {
                        if let Some(at) = ann
                            && let Some(t) = self.unwrap_var_use(ie, name, at)
                        {
                            found = Some(t);
                            break;
                        }
                        if let Some(t) = self.scan_expr_for_var_hint(name, ie) {
                            found = Some(t);
                            break;
                        }
                        if ann.is_none()
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &pat.kind
                            && bname != name
                            && self.unwrap_var_use(ie, name, TY_I32).is_some()
                            && let Some(bt) =
                                self.scan_stmts_for_var_hint(bname, rem_s, tail, block_expected)
                            && let Some(t) = self.unwrap_var_use(ie, name, bt)
                        {
                            found = Some(t);
                            break;
                        }
                    }
                    if let Some(eb) = else_blk
                        && let Some(t) =
                            self.scan_stmts_for_var_hint(name, &eb.stmts, eb.tail.as_deref(), None)
                    {
                        found = Some(t);
                        break;
                    }
                    if pat_binds_name(pat, name) {
                        break;
                    }
                    if let Some(bty) =
                        ann.or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)))
                    {
                        self.push_pat_hint_bindings(pat, bty, name);
                    }
                }
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_for_var_hint(name, expr) {
                        found = Some(t);
                        break;
                    }
                    if push_untyped_fallback.is_none()
                        && let ExprKind::MethodCall {
                            receiver,
                            method,
                            args,
                            ..
                        } = &expr.kind
                        && method == "push"
                        && args.len() == 1
                        && is_var_path(receiver, name)
                        && let Some(vgid) = self.sema.core_vec_gid()
                    {
                        let et = if is_untyped_int_expr(&args[0]) {
                            Some(TY_I32)
                        } else if is_untyped_float_expr(&args[0]) {
                            Some(TY_F64)
                        } else {
                            None
                        };
                        if let Some(et) = et {
                            push_untyped_fallback = self
                                .sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(et)],
                                    expr.span,
                                )
                                .ok();
                        }
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        if found.is_none()
            && let Some(te) = tail
        {
            if let Some(exp) = block_expected
                && let Some(t) = self.unwrap_var_use(te, name, exp)
            {
                found = Some(t);
            } else {
                found = self.scan_expr_for_var_hint(name, te);
            }
        }
        if found.is_none() {
            found = push_untyped_fallback;
        }
        self.hint_env.truncate(env_mark);
        found
    }

    pub(super) fn push_pat_hint_bindings(&mut self, pat: &Pat, sty: TypeId, skip_name: &str) {
        let mut cur_ty = sty;
        while let TypeKind::Ref { inner, .. } = self.sema.types.get(cur_ty).clone() {
            if matches!(pat.kind, PatKind::Ref { .. }) {
                break;
            }
            cur_ty = inner;
        }
        match &pat.kind {
            PatKind::Ident {
                name,
                by_ref,
                is_mut,
                ..
            } if name != skip_name => {
                let bty = if *by_ref {
                    self.sema.types.intern_ref(*is_mut, sty)
                } else {
                    sty
                };
                self.hint_env.push((name.clone(), bty));
            }
            PatKind::Tuple { elems, .. } => {
                if let TypeKind::Tuple(ts) = self.sema.types.get(cur_ty).clone() {
                    for (p, t) in elems.iter().zip(ts.elems.iter()) {
                        self.push_pat_hint_bindings(p, *t, skip_name);
                    }
                }
            }
            PatKind::TupleStruct { path, elems, .. } => {
                if let TypeKind::Enum(et) = self.sema.types.get(cur_ty).clone()
                    && let Some(vname) = path.last()
                    && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                {
                    for (p, fi) in elems.iter().zip(v.fields.iter()) {
                        self.push_pat_hint_bindings(p, fi.ty, skip_name);
                    }
                }
            }
            PatKind::Struct { path, fields, .. } => {
                let field_list: Option<Vec<(String, TypeId)>> =
                    match self.sema.types.get(cur_ty).clone() {
                        TypeKind::Struct(st) => {
                            Some(st.fields.iter().map(|f| (f.name.clone(), f.ty)).collect())
                        }
                        TypeKind::Enum(et) => path.last().and_then(|vname| {
                            et.variants
                                .iter()
                                .find(|v| v.name == *vname)
                                .map(|v| v.fields.iter().map(|f| (f.name.clone(), f.ty)).collect())
                        }),
                        _ => None,
                    };
                if let Some(flist) = field_list {
                    for pf in fields {
                        if let Some((_, fty)) = flist.iter().find(|(fnm, _)| fnm == &pf.name) {
                            self.push_pat_hint_bindings(&pf.pat, *fty, skip_name);
                        }
                    }
                }
            }
            PatKind::Ref { inner, .. } => {
                if let TypeKind::Ref { inner: it, .. } = self.sema.types.get(sty).clone() {
                    self.push_pat_hint_bindings(inner, it, skip_name);
                }
            }
            _ => {}
        }
    }

    pub(in crate::rust::sema) fn scan_expr_for_var_hint(
        &mut self,
        name: &str,
        expr: &Expr,
    ) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } => {
                if is_var_path(lhs, name)
                    && !is_untyped_int_expr(rhs)
                    && let Some(t) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(t);
                }
                if let Some(t) = self.scan_destr_assign_hint(lhs, rhs, name, false) {
                    return Some(t);
                }
                if let Some(lt) = self.quick_infer_expr_ty(lhs)
                    && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::CompoundAssign { op, lhs, rhs } => {
                if !matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
                    if is_var_path(lhs, name)
                        && !is_untyped_int_expr(rhs)
                        && let Some(t) = self.quick_infer_expr_ty(rhs)
                    {
                        return Some(t);
                    }
                    if let Some(lt) = self.quick_infer_expr_ty(lhs)
                        && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                    {
                        return Some(t);
                    }
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::Binary { op, lhs, rhs } => {
                if !matches!(
                    op,
                    BinOpKind::Shl | BinOpKind::Shr | BinOpKind::LogAnd | BinOpKind::LogOr
                ) {
                    if !is_untyped_int_expr(rhs)
                        && let Some(rt) = self.quick_infer_expr_ty(rhs)
                        && let Some(t) = self.unwrap_var_use(lhs, name, rt)
                    {
                        return Some(t);
                    }
                    if !is_untyped_int_expr(lhs)
                        && let Some(lt) = self.quick_infer_expr_ty(lhs)
                        && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                    {
                        return Some(t);
                    }
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::AssertEq { lhs, rhs, .. } => {
                if !is_untyped_int_expr(rhs)
                    && let Some(rt) = self.quick_infer_expr_ty(rhs)
                    && let Some(t) = self.unwrap_var_use(lhs, name, rt)
                {
                    return Some(t);
                }
                if !is_untyped_int_expr(lhs)
                    && let Some(lt) = self.quick_infer_expr_ty(lhs)
                    && let Some(t) = self.unwrap_var_use(rhs, name, lt)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, lhs)
                    .or_else(|| self.scan_expr_for_var_hint(name, rhs))
            }
            ExprKind::Unary { expr: inner, .. }
            | ExprKind::Cast { expr: inner, .. }
            | ExprKind::Field { base: inner, .. }
            | ExprKind::Try(inner) => self.scan_expr_for_var_hint(name, inner),
            ExprKind::Return { value: Some(v) } => {
                if !self.is_inferring_ret
                    && let Some(t) = self.unwrap_var_use(v, name, self.ret_ty)
                {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, v)
            }
            ExprKind::StructLit {
                path, fields, base, ..
            } => {
                if let Some(st_ty) = self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                    && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                {
                    for (fname, fval) in fields {
                        if let Some(fi) = st.fields.iter().find(|sf| sf.name == *fname)
                            && let Some(t) = self.unwrap_var_use(fval, name, fi.ty)
                        {
                            return Some(t);
                        }
                    }
                }
                for (_, fval) in fields {
                    if let Some(t) = self.scan_expr_for_var_hint(name, fval) {
                        return Some(t);
                    }
                }
                base.as_deref()
                    .and_then(|b| self.scan_expr_for_var_hint(name, b))
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                self.scan_stmts_for_var_hint(name, &block.stmts, block.tail.as_deref(), None)
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_for_var_hint(name, cond)
                .or_else(|| {
                    self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    )
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_var_hint(name, e))
                }),
            ExprKind::IfLet {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } => {
                if is_var_path(scrutinee, name) {
                    if let PatKind::TupleStruct { path, elems, .. } = &pat.kind
                        && path.last().map(String::as_str) == Some("Some")
                        && elems.len() == 1
                        && let PatKind::Ident {
                            name: bname,
                            subpat: None,
                            ..
                        } = &elems[0].kind
                        && let Some(inner_ty) = self.scan_stmts_for_var_hint(
                            bname,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                            None,
                        )
                        && let Some(ogid) = self.sema.core_option_gid()
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(inner_ty)],
                            scrutinee.span,
                        )
                    {
                        return Some(ot);
                    }
                    match &pat.kind {
                        PatKind::TupleStruct { path, .. } | PatKind::Path(path)
                            if path.len() >= 2 =>
                        {
                            if let Some(ty) = self.sema.resolve_type_path(
                                &path[..path.len() - 1],
                                self.mod_id,
                                self.self_ty,
                            ) {
                                return Some(ty);
                            }
                        }
                        PatKind::Struct { path, .. } => {
                            if let Some(ty) =
                                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
                            {
                                return Some(ty);
                            }
                            if path.len() >= 2
                                && let Some(ty) = self.sema.resolve_type_path(
                                    &path[..path.len() - 1],
                                    self.mod_id,
                                    self.self_ty,
                                )
                            {
                                return Some(ty);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                let res = if pat_binds_name(pat, name) {
                    None
                } else {
                    let mark = self.hint_env.len();
                    if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                        self.push_pat_hint_bindings(pat, sty, name);
                    }
                    let r = self.scan_stmts_for_var_hint(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                        None,
                    );
                    self.hint_env.truncate(mark);
                    r
                };
                res.or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_for_var_hint(name, e))
                })
            }
            ExprKind::While { cond, body, .. } => {
                self.scan_expr_for_var_hint(name, cond).or_else(|| {
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None)
                })
            }
            ExprKind::WhileLet {
                pat,
                scrutinee,
                body,
                ..
            } => {
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                if pat_binds_name(pat, name) {
                    return None;
                }
                let mark = self.hint_env.len();
                if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                    self.push_pat_hint_bindings(pat, sty, name);
                }
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::For {
                pat, iter, body, ..
            } => {
                if is_var_path(iter, name)
                    && let PatKind::Ident {
                        name: bname,
                        subpat: None,
                        ..
                    } = &pat.kind
                    && bname != name
                    && let Some(elem_ty) =
                        self.scan_stmts_for_var_hint(bname, &body.stmts, body.tail.as_deref(), None)
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(elem_ty)],
                        iter.span,
                    )
                {
                    return Some(vt);
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, iter) {
                    return Some(t);
                }
                let mark = self.hint_env.len();
                if let Some(ity) = self.quick_infer_expr_ty(iter) {
                    let elem_ty =
                        self.sema.vec_elem_ty(ity).or_else(|| {
                            let inner = self.sema.types.deref_inner(ity).unwrap_or(ity);
                            match self.sema.types.get(inner) {
                                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                                    if matches!(self.sema.types.get(ity), TypeKind::Ref { .. }) {
                                        Some(self.sema.types.intern_ref(false, *e))
                                    } else {
                                        Some(*e)
                                    }
                                }
                                _ => self.sema.core_trait_id("iter", "IntoIterator").and_then(
                                    |tid| self.sema.resolve_assoc_type(ity, Some(tid), "Item"),
                                ),
                            }
                        });
                    if let Some(et) = elem_ty {
                        self.push_pat_hint_bindings(pat, et, name);
                    }
                }
                let res =
                    self.scan_stmts_for_var_hint(name, &body.stmts, body.tail.as_deref(), None);
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::Match { scrutinee, arms } => {
                if is_var_path(scrutinee, name)
                    && let Some(mty) = arms.iter().find_map(|a| {
                        (!pat_binds_any_var(&a.pat) && !is_untyped_int_expr(&a.body))
                            .then(|| self.quick_infer_expr_ty(&a.body))
                            .flatten()
                    })
                {
                    for arm in arms {
                        if let PatKind::TupleStruct { path, elems, .. } = &arm.pat.kind
                            && elems.len() == 1
                            && let PatKind::Ident {
                                name: bname,
                                subpat: None,
                                ..
                            } = &elems[0].kind
                            && let Some(inner_ty) = self.unwrap_var_use(&arm.body, bname, mty)
                        {
                            if path.last().map(String::as_str) == Some("Some")
                                && let Some(opt_gid) = self.sema.core_option_gid()
                                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                                    opt_gid,
                                    vec![MonoArg::Type(inner_ty)],
                                    scrutinee.span,
                                )
                            {
                                return Some(ot);
                            }
                            if path.last().map(String::as_str) == Some("Ok")
                                && let Some(res_gid) = self.sema.core_result_gid()
                                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                                    res_gid,
                                    vec![MonoArg::Type(inner_ty), MonoArg::Type(TY_UNIT)],
                                    scrutinee.span,
                                )
                            {
                                return Some(rt);
                            }
                        }
                    }
                }
                if let Some(t) = self.scan_expr_for_var_hint(name, scrutinee) {
                    return Some(t);
                }
                let sty = self.quick_infer_expr_ty(scrutinee).or_else(|| {
                    if is_untyped_int_expr(scrutinee) {
                        Some(TY_I32)
                    } else if is_untyped_float_expr(scrutinee) {
                        Some(TY_F64)
                    } else {
                        None
                    }
                });
                for arm in arms {
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&arm.pat, st, name);
                    }
                    let mut res = None;
                    if let Some(g) = &arm.guard {
                        res = self.scan_expr_for_var_hint(name, g);
                    }
                    if res.is_none() {
                        res = self.scan_expr_for_var_hint(name, &arm.body);
                    }
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                None
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind {
                    if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty) {
                        let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                        for (a, &pt) in args.iter().zip(params.iter()) {
                            if let Some(t) = self.unwrap_var_use(a, name, pt) {
                                return Some(t);
                            }
                        }
                    } else if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
                    {
                        let (tpl_mod, tpl_generics, typed_params) = {
                            let tpl = &self.sema.generic_fns[gfid.0 as usize];
                            let ps: Vec<TypeExpr> = tpl
                                .decl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty.clone()),
                                    _ => None,
                                })
                                .collect();
                            (tpl.mod_id, tpl.decl.generics.clone(), ps)
                        };
                        let mut subst = SubstEnv::default();
                        for (gp, arg) in tpl_generics.iter().zip(ty_args.iter()) {
                            if let GenericParam::Type { name: gname, .. } = gp
                                && let GenericArg::Type(te) = arg
                                && !type_expr_has_infer(te)
                                && let Ok(tid) =
                                    self.sema.resolve_type(te, self.mod_id, self.self_ty)
                            {
                                subst.types.insert(gname.clone(), tid);
                            }
                        }
                        let pushed = !subst.types.is_empty();
                        if pushed {
                            self.sema.push_subst(subst);
                        }
                        let mut hint_found = None;
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !type_expr_has_infer(pte)
                                && let Ok(pt) = self.sema.resolve_type(pte, tpl_mod, None)
                                && let Some(t) = self.unwrap_var_use(a, name, pt)
                            {
                                hint_found = Some(t);
                                break;
                            }
                        }
                        if pushed {
                            self.sema.pop_subst();
                        }
                        if hint_found.is_some() {
                            return hint_found;
                        }
                    } else if segs.len() >= 2
                        && let Some(recv_ty) = self.sema.resolve_type_path_or_assoc(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) = self
                            .sema
                            .find_trait_impl_method(recv_ty, segs.last().unwrap(), None)
                    {
                        let typed_params: Vec<TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty.clone()),
                                _ => None,
                            })
                            .collect();
                        self.sema.push_subst(imp_subst);
                        let mut hint_found = None;
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !type_expr_has_infer(pte)
                                && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(recv_ty))
                                && let Some(t) = self.unwrap_var_use(a, name, pt)
                            {
                                hint_found = Some(t);
                                break;
                            }
                        }
                        self.sema.pop_subst();
                        if hint_found.is_some() {
                            return hint_found;
                        }
                    } else if let Some((enum_ty, v_idx)) =
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        && let TypeKind::Enum(et) = self.sema.types.get(enum_ty).clone()
                    {
                        for (a, fi) in args.iter().zip(et.variants[v_idx].fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                                return Some(t);
                            }
                        }
                    } else if let Some(st_ty) =
                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                        && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                        && st.is_tuple
                    {
                        for (a, fi) in args.iter().zip(st.fields.iter()) {
                            if let Some(t) = self.unwrap_var_use(a, name, fi.ty) {
                                return Some(t);
                            }
                        }
                    }
                }
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                self.scan_expr_for_var_hint(name, callee)
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                if matches!(
                    method.as_str(),
                    "split_at" | "split_at_mut" | "skip" | "take" | "nth"
                ) && args.len() == 1
                    && let Some(t) = self.unwrap_var_use(&args[0], name, TY_USIZE)
                {
                    return Some(t);
                }
                if method == "push"
                    && args.len() == 1
                    && is_var_path(receiver, name)
                    && let Some(vgid) = self.sema.core_vec_gid()
                    && let Some(et) = self.quick_infer_expr_ty(&args[0])
                    && let Ok(vt) = self.sema.instantiate_generic_type_mono(
                        vgid,
                        vec![MonoArg::Type(et)],
                        expr.span,
                    )
                {
                    return Some(vt);
                }
                if method == "clone_from"
                    && args.len() == 1
                    && is_var_path(receiver, name)
                    && let Some(at) = self.quick_infer_expr_ty(&args[0])
                    && let Some(inner) = self.sema.types.deref_inner(at)
                {
                    return Some(inner);
                }
                if matches!(method.as_str(), "get_or_insert" | "insert")
                    && args.len() == 1
                    && is_var_path(receiver, name)
                    && let Some(ogid) = self.sema.core_option_gid()
                    && let Some(et) = self.quick_infer_expr_ty(&args[0])
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        ogid,
                        vec![MonoArg::Type(et)],
                        expr.span,
                    )
                {
                    return Some(ot);
                }
                if method == "get_or_insert_with"
                    && args.len() == 1
                    && is_var_path(receiver, name)
                    && let Some(ogid) = self.sema.core_option_gid()
                {
                    let ret_ty = match &args[0].kind {
                        ExprKind::Closure { body, .. } => self.quick_infer_expr_ty(body),
                        _ => self.quick_infer_expr_ty(&args[0]).and_then(|ft| {
                            match self.sema.types.get(ft) {
                                TypeKind::FnPtr(fp) => Some(fp.ret),
                                _ => None,
                            }
                        }),
                    };
                    if let Some(et) = ret_ty
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(et)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                }
                // Infer receiver type from same-type integer methods like `min_cap.max(cap)`.
                if is_var_path(receiver, name)
                    && args.len() == 1
                    && matches!(
                        method.as_str(),
                        "min"
                            | "max"
                            | "checked_add"
                            | "checked_sub"
                            | "checked_mul"
                            | "checked_div"
                            | "checked_rem"
                            | "wrapping_add"
                            | "wrapping_sub"
                            | "wrapping_mul"
                            | "saturating_add"
                            | "saturating_sub"
                            | "saturating_mul"
                            | "overflowing_add"
                            | "overflowing_sub"
                            | "overflowing_mul"
                    )
                    && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                    && self.sema.types.is_int(aty)
                {
                    return Some(aty);
                }
                // Infer argument type from known receiver method signatures (e.g.
                // `x.checked_add(rem)` or `cursor.advance(len)`).
                if !args.is_empty()
                    && let Some(rty_raw) = self.quick_infer_expr_ty(receiver)
                {
                    let mut rty = rty_raw;
                    while let TypeKind::Ref { inner, .. } = self.sema.types.get(rty).clone() {
                        rty = inner;
                    }
                    if matches!(self.sema.types.get(rty), TypeKind::Ptr { .. }) && args.len() == 1 {
                        let ptr_arg_ty = match method.as_str() {
                            "add" | "sub" | "wrapping_add" | "wrapping_sub" | "byte_add"
                            | "byte_sub" => Some(TY_USIZE),
                            "offset" | "wrapping_offset" | "byte_offset" => Some(TY_ISIZE),
                            _ => None,
                        };
                        if let Some(pt) = ptr_arg_ty
                            && let Some(t) = self.unwrap_var_use(&args[0], name, pt)
                        {
                            return Some(t);
                        }
                    }
                    if self.sema.types.is_int(rty)
                        && args.len() == 1
                        && matches!(
                            method.as_str(),
                            "checked_add"
                                | "checked_sub"
                                | "checked_mul"
                                | "checked_div"
                                | "checked_rem"
                                | "wrapping_add"
                                | "wrapping_sub"
                                | "wrapping_mul"
                                | "saturating_add"
                                | "saturating_sub"
                                | "saturating_mul"
                                | "overflowing_add"
                                | "overflowing_sub"
                                | "overflowing_mul"
                                | "min"
                                | "max"
                        )
                        && let Some(t) = self.unwrap_var_use(&args[0], name, rty)
                    {
                        return Some(t);
                    }
                    if let Some(&fid) = self
                        .sema
                        .inherent_methods
                        .get(&(rty, method.clone()))
                        .or_else(|| self.sema.inherent_methods.get(&(rty_raw, method.clone())))
                    {
                        let params = self.sema.fn_sigs[fid.0 as usize].params.clone();
                        for (a, &pt) in args.iter().zip(params.iter().skip(1)) {
                            if let Some(t) = self.unwrap_var_use(a, name, pt) {
                                return Some(t);
                            }
                        }
                    } else if let Some((_imp_idx, imp_subst, fdecl, _fattrs, fn_mod, _fn_file)) =
                        self.sema
                            .find_generic_impl_method(rty, method)
                            .or_else(|| self.sema.find_trait_impl_method(rty, method, None))
                    {
                        let typed_params: Vec<TypeExpr> = fdecl
                            .params
                            .iter()
                            .filter_map(|p| match p {
                                FnParam::Typed { ty, .. } => Some(ty.clone()),
                                _ => None,
                            })
                            .collect();
                        self.sema.push_subst(imp_subst);
                        let mut found = None;
                        for (a, pte) in args.iter().zip(typed_params.iter()) {
                            if !type_expr_has_infer(pte)
                                && let Ok(pt) = self.sema.resolve_type(pte, fn_mod, Some(rty))
                                && let Some(t) = self.unwrap_var_use(a, name, pt)
                            {
                                found = Some(t);
                                break;
                            }
                        }
                        self.sema.pop_subst();
                        if found.is_some() {
                            return found;
                        }
                    }
                }
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                let recv_is_var_or_slice = is_var_path(receiver, name)
                    || matches!(
                        &receiver.kind,
                        ExprKind::Index { base, index }
                            if is_var_path(base, name)
                                && matches!(index.kind, ExprKind::Range { .. })
                    );
                if recv_is_var_or_slice && args.len() == 1 {
                    if matches!(
                        method.as_str(),
                        "copy_from_slice" | "clone_from_slice" | "swap_with_slice"
                    ) && let Some(at) = self.quick_infer_expr_ty(&args[0])
                    {
                        let inner = self.sema.types.deref_inner(at).unwrap_or(at);
                        let elem = match self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => self.sema.vec_elem_ty(inner),
                        };
                        if let Some(et) = elem {
                            return Some(self.sema.types.intern_slice(et));
                        }
                    } else if method == "fill"
                        && let Some(et) = self.quick_infer_expr_ty(&args[0])
                    {
                        return Some(self.sema.types.intern_slice(et));
                    }
                }
                if is_var_path(receiver, name) {
                    let mut uniq: Option<TypeId> = None;
                    let mut multi = self.sema.generic_impls.iter().any(|gi| {
                        gi.block.items.iter().any(|it| {
                            matches!(
                                &it.kind,
                                ItemKind::Fn(m)
                                    if m.name == *method
                                        && matches!(
                                            m.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                            )
                        })
                    }) || self.sema.traits.iter().any(|td| {
                        td.decl.items.iter().any(|it| {
                            matches!(
                                it,
                                TraitItem::Fn(m)
                                    if m.name == *method
                                        && matches!(
                                            m.params.first(),
                                            Some(FnParam::SelfParam { .. })
                                        )
                            )
                        })
                    });
                    if !multi {
                        for (&(ity, ref mname), &fid) in &self.sema.inherent_methods {
                            if mname == method {
                                let sig = &self.sema.fn_sigs[fid.0 as usize];
                                if sig.self_param.is_some() && sig.params.len() == args.len() + 1 {
                                    if uniq.is_some() {
                                        multi = true;
                                        break;
                                    }
                                    uniq = Some(ity);
                                }
                            }
                        }
                    }
                    if !multi && let Some(ity) = uniq {
                        return Some(ity);
                    }
                }
                self.scan_expr_for_var_hint(name, receiver)
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    if let Some(t) = self.scan_expr_for_var_hint(name, e) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::FormatPrint { args, .. } | ExprKind::Panic { args, .. } => {
                for a in args {
                    if let Some(t) = self.scan_expr_for_var_hint(name, a) {
                        return Some(t);
                    }
                }
                None
            }
            ExprKind::Let { scrutinee, .. } => self.scan_expr_for_var_hint(name, scrutinee),
            ExprKind::Range { start, end, .. } => {
                if let (Some(s), Some(e)) = (start, end) {
                    if let Some(et) = self.quick_infer_expr_ty(e)
                        && let Some(t) = self.unwrap_var_use(s, name, et)
                    {
                        return Some(t);
                    }
                    if let Some(st) = self.quick_infer_expr_ty(s)
                        && let Some(t) = self.unwrap_var_use(e, name, st)
                    {
                        return Some(t);
                    }
                }
                start
                    .as_deref()
                    .and_then(|s| self.scan_expr_for_var_hint(name, s))
                    .or_else(|| {
                        end.as_deref()
                            .and_then(|e| self.scan_expr_for_var_hint(name, e))
                    })
            }
            ExprKind::Index { base, index } => {
                if let ExprKind::Range { start, end, .. } = &index.kind {
                    if let Some(s) = start
                        && let Some(t) = self.unwrap_var_use(s, name, TY_USIZE)
                    {
                        return Some(t);
                    }
                    if let Some(e) = end
                        && let Some(t) = self.unwrap_var_use(e, name, TY_USIZE)
                    {
                        return Some(t);
                    }
                }
                if let Some(t) = self.unwrap_var_use(index, name, TY_USIZE) {
                    return Some(t);
                }
                self.scan_expr_for_var_hint(name, base)
                    .or_else(|| self.scan_expr_for_var_hint(name, index))
            }
            _ => None,
        }
    }

    pub(super) fn expr_has_unbound_generic_ret(&mut self, expr: &Expr) -> bool {
        fn fn_has_unbound_ret(fdecl: &FnDecl) -> bool {
            if fdecl.generics.is_empty() {
                return false;
            }
            let Some(ret_te) = &fdecl.ret else {
                return false;
            };
            fdecl.generics.iter().any(|gp| {
                if let GenericParam::Type { name, .. } = gp {
                    type_expr_mentions_ident(ret_te, name)
                        && !fdecl.params.iter().any(|p| match p {
                            FnParam::Typed { ty, .. } => type_expr_mentions_ident(ty, name),
                            FnParam::SelfParam { .. } => false,
                        })
                } else {
                    false
                }
            })
        }
        match &expr.kind {
            ExprKind::Try(inner) => self.expr_has_unbound_generic_ret(inner),
            ExprKind::Match { scrutinee, arms } => {
                self.expr_has_unbound_generic_ret(scrutinee)
                    || arms
                        .iter()
                        .any(|a| self.expr_has_unbound_generic_ret(&a.body))
            }
            ExprKind::Block { block, .. } => block
                .tail
                .as_deref()
                .is_some_and(|t| self.expr_has_unbound_generic_ret(t)),
            ExprKind::Call { callee, args } => {
                if args.iter().any(|a| self.expr_has_unbound_generic_ret(a)) {
                    return true;
                }
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                {
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        return fn_has_unbound_ret(&self.sema.generic_fns[gfid.0 as usize].decl);
                    }
                    if segs.len() >= 2
                        && let Some(tid) = self
                            .sema
                            .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let fn_name = segs.last().unwrap();
                        if self.sema.traits[tid.0 as usize]
                            .decl
                            .items
                            .iter()
                            .any(|it| {
                                matches!(
                                    it,
                                    TraitItem::Fn(f)
                                        if f.name == *fn_name
                                            && !matches!(
                                                f.params.first(),
                                                Some(FnParam::SelfParam { .. })
                                            )
                                )
                            })
                        {
                            return true;
                        }
                    }
                    if segs.len() >= 2
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                    {
                        let eff_gid = self.unwrap_generic_type_alias(gid);
                        let fn_name = segs.last().unwrap();
                        if let Some((_, imp, fdecl, _)) = self
                            .sema
                            .find_generic_impl_for_type_template(eff_gid, fn_name)
                        {
                            if fn_has_unbound_ret(&fdecl) {
                                return true;
                            }
                            if !matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. })) {
                                return imp.block.generics.iter().any(|gp| {
                                    if let GenericParam::Type { name, .. } = gp {
                                        !fdecl.params.iter().any(|p| match p {
                                            FnParam::Typed { ty, .. } => {
                                                type_expr_mentions_ident(ty, name)
                                                    || type_expr_mentions_ident(ty, "Self")
                                            }
                                            FnParam::SelfParam { .. } => true,
                                        })
                                    } else {
                                        false
                                    }
                                });
                            }
                        }
                        return false;
                    }
                }
                false
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ty_args,
            } if ty_args.is_empty() => {
                if args.is_empty() && matches!(method.as_str(), "into" | "try_into") {
                    return true;
                }
                let Some(rty) = self.quick_infer_expr_ty(receiver) else {
                    return false;
                };
                let mut cur = rty;
                loop {
                    if let Some((_, _, fdecl, ..)) = self.sema.find_generic_impl_method(cur, method)
                        && fn_has_unbound_ret(&fdecl)
                    {
                        return true;
                    }
                    if let Some((_, _, fdecl, ..)) =
                        self.sema.find_trait_impl_method(cur, method, None)
                        && fn_has_unbound_ret(&fdecl)
                    {
                        return true;
                    }
                    if let Some(inner) = self.sema.types.deref_inner(cur)
                        && !self.sema.types.is_unsized(inner)
                    {
                        cur = inner;
                    } else {
                        break;
                    }
                }
                false
            }
            _ => false,
        }
    }

    pub(super) fn infer_for_iter_elem_ty(
        &mut self,
        iter: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        if let ExprKind::Range { start, end, .. } = &iter.kind {
            return start
                .as_deref()
                .and_then(|e| self.quick_infer_expr_ty_ex(e, default_nums))
                .or_else(|| {
                    end.as_deref()
                        .and_then(|e| self.quick_infer_expr_ty_ex(e, default_nums))
                });
        }
        if let ExprKind::MethodCall {
            receiver,
            method,
            args,
            ..
        } = &iter.kind
            && args.is_empty()
        {
            if method == "enumerate"
                && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
            {
                return Some(self.sema.types.intern_tuple(vec![TY_USIZE, inner_elem]));
            }
            if matches!(method.as_str(), "iter" | "iter_mut")
                && let Some(rty) = self.quick_infer_expr_ty_ex(receiver, default_nums)
            {
                let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                let elem =
                    self.sema
                        .vec_elem_ty(inner)
                        .or_else(|| match self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => None,
                        });
                if let Some(e) = elem {
                    return Some(self.sema.types.intern_ref(method == "iter_mut", e));
                }
            }
            if matches!(method.as_str(), "copied" | "cloned")
                && let Some(inner_elem) = self.infer_for_iter_elem_ty(receiver, default_nums)
            {
                return Some(
                    self.sema
                        .types
                        .deref_inner(inner_elem)
                        .unwrap_or(inner_elem),
                );
            }
        }
        let ity = self.quick_infer_expr_ty_ex(iter, default_nums)?;
        self.sema.vec_elem_ty(ity).or_else(|| {
            let inner = self.sema.types.deref_inner(ity).unwrap_or(ity);
            match self.sema.types.get(inner) {
                TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => {
                    if matches!(self.sema.types.get(ity), TypeKind::Ref { .. }) {
                        Some(self.sema.types.intern_ref(false, *e))
                    } else {
                        Some(*e)
                    }
                }
                _ => self
                    .sema
                    .core_trait_id("iter", "IntoIterator")
                    .and_then(|tid| self.sema.resolve_assoc_type(ity, Some(tid), "Item")),
            }
        })
    }

    pub(super) fn quick_infer_expr_ty_ex(
        &mut self,
        expr: &Expr,
        default_nums: bool,
    ) -> Option<TypeId> {
        if !default_nums {
            return self.quick_infer_expr_ty(expr);
        }
        match &expr.kind {
            ExprKind::IntLit { suffix: None, .. } => Some(TY_I32),
            ExprKind::FloatLit { suffix: None, .. } => Some(TY_F64),
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr: inner,
            } => self.quick_infer_expr_ty_ex(inner, true),
            ExprKind::Unary {
                op: op @ (UnaryOp::AddrOf | UnaryOp::AddrOfMut),
                expr: inner,
            } => {
                let it = self.quick_infer_expr_ty_ex(inner, true)?;
                Some(self.sema.types.intern_ref(*op == UnaryOp::AddrOfMut, it))
            }
            ExprKind::Tuple(es) => {
                let mut tys = Vec::with_capacity(es.len());
                for e in es {
                    tys.push(self.quick_infer_expr_ty_ex(e, true)?);
                }
                Some(self.sema.types.intern_tuple(tys))
            }
            ExprKind::Array(es) => {
                let et = es
                    .iter()
                    .find_map(|e| self.quick_infer_expr_ty_ex(e, true))?;
                Some(self.sema.types.intern_array(et, es.len() as u64))
            }
            _ => self.quick_infer_expr_ty(expr),
        }
    }

    pub(super) fn quick_infer_expr_ty(&mut self, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::IntLit {
                suffix: Some(s), ..
            } => Some(self.sema.int_suffix_to_type(*s)),
            ExprKind::FloatLit {
                suffix: Some(FloatSuffix::F32),
                ..
            } => Some(TY_F32),
            ExprKind::FloatLit {
                suffix: Some(FloatSuffix::F64),
                ..
            } => Some(TY_F64),
            ExprKind::BoolLit(_) => Some(TY_BOOL),
            ExprKind::CharLit(_) => Some(TY_CHAR),
            ExprKind::ByteLit(_) => Some(TY_U8),
            ExprKind::StrLit(_) => Some(TY_STR_REF),
            ExprKind::Cast { expr: inner, ty } => {
                if !type_expr_has_infer(ty) {
                    return self.sema.resolve_type(ty, self.mod_id, self.self_ty).ok();
                }
                let src = self.quick_infer_expr_ty(inner)?;
                match &ty.kind {
                    TypeExprKind::Infer => Some(src),
                    TypeExprKind::Ptr { mutable, inner: pi }
                        if matches!(pi.kind, TypeExprKind::Infer) =>
                    {
                        let p = self.sema.types.deref_inner(src).unwrap_or(src);
                        Some(self.sema.types.intern_ptr(*mutable, p))
                    }
                    TypeExprKind::Ref { mutable, inner: ri }
                        if matches!(ri.kind, TypeExprKind::Infer) =>
                    {
                        let p = self.sema.types.deref_inner(src).unwrap_or(src);
                        Some(self.sema.types.intern_ref(*mutable, p))
                    }
                    _ => None,
                }
            }
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } => {
                if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() {
                    if let Some((_, t)) = self.hint_env.iter().rev().find(|(n, _)| n == &segs[0]) {
                        return Some(*t);
                    }
                    if let Some(t) = self.capturable_var_ty(&segs[0]) {
                        return Some(t);
                    }
                    if let Some((_, t)) = self.lookup_local_const(&segs[0]) {
                        return Some(t);
                    }
                }
                if let Some((_, t)) = self
                    .sema
                    .resolve_const_path(segs, self.mod_id, self.self_ty)
                {
                    return Some(t);
                }
                if let Some((_, t)) = self.sema.resolve_static_path(segs, self.mod_id) {
                    return Some(t);
                }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some((ety, _)) =
                        self.sema
                            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                {
                    return Some(ety);
                }
                if parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty)
                {
                    let sig = self.sema.fn_sigs[fid.0 as usize].clone();
                    if sig.rpit_sig.is_none() {
                        return Some(self.sema.types.intern_fn_ptr(FnPtrType {
                            params: sig.params,
                            ret: sig.ret,
                            is_c_abi: sig.is_c_abi,
                            is_variadic: false,
                        }));
                    }
                }
                None
            }
            ExprKind::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr: inner,
            } => self.quick_infer_expr_ty(inner),
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr: inner,
            } => {
                let it = self.quick_infer_expr_ty(inner)?;
                let mutable = matches!(
                    expr.kind,
                    ExprKind::Unary {
                        op: UnaryOp::AddrOfMut,
                        ..
                    }
                );
                Some(self.sema.types.intern_ref(mutable, it))
            }
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => {
                let it = self.quick_infer_expr_ty(inner)?;
                self.sema.types.deref_inner(it)
            }
            ExprKind::Closure {
                params, ret, body, ..
            } => {
                let mut ptys = Vec::with_capacity(params.len());
                for p in params {
                    let te = p.ty.as_ref()?;
                    if type_expr_has_infer(te) {
                        return None;
                    }
                    ptys.push(self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()?);
                }
                let rty = match ret {
                    Some(rt) if !type_expr_has_infer(rt) => {
                        self.sema.resolve_type(rt, self.mod_id, self.self_ty).ok()?
                    }
                    _ => self.quick_infer_expr_ty(body).unwrap_or(TY_UNIT),
                };
                Some(self.sema.types.intern_fn_ptr(FnPtrType {
                    params: ptys,
                    ret: rty,
                    is_c_abi: false,
                    is_variadic: false,
                }))
            }
            ExprKind::Tuple(es) => {
                let mut tys = Vec::with_capacity(es.len());
                for e in es {
                    tys.push(self.quick_infer_expr_ty(e)?);
                }
                Some(self.sema.types.intern_tuple(tys))
            }
            ExprKind::Array(es) => {
                let et = es.iter().find_map(|e| self.quick_infer_expr_ty(e))?;
                Some(self.sema.types.intern_array(et, es.len() as u64))
            }
            ExprKind::ArrayRepeat { value, count } => {
                let et = self.quick_infer_expr_ty(value)?;
                let (cv, _) = self
                    .sema
                    .eval_const_expr(count, Some(TY_USIZE), self.mod_id, self.self_ty)
                    .ok()?;
                let n = cv.as_i128()?;
                if n >= 0 {
                    Some(self.sema.types.intern_array(et, n as u64))
                } else {
                    None
                }
            }
            ExprKind::Index { base, .. } => {
                let mut bt = self.quick_infer_expr_ty(base)?;
                if let Some(vt) = self.sema.vec_elem_ty(bt) {
                    return Some(vt);
                }
                if let Some(bin) = self.sema.box_inner_ty(bt) {
                    bt = bin;
                }
                while let Some(inner) = self.sema.types.deref_inner(bt) {
                    bt = inner;
                }
                match self.sema.types.get(bt) {
                    TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                    _ => self.sema.vec_elem_ty(bt),
                }
            }
            ExprKind::StructLit { path, .. } => {
                self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
            }
            ExprKind::Try(inner) => {
                let it = self.quick_infer_expr_ty(inner)?;
                if let TypeKind::Enum(et) = self.sema.types.get(it)
                    && let Some(v) = et
                        .variants
                        .iter()
                        .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                {
                    Some(v.fields[0].ty)
                } else {
                    None
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let sty = self.quick_infer_expr_ty(scrutinee);
                for a in arms {
                    let mark = self.hint_env.len();
                    if let Some(st) = sty {
                        self.push_pat_hint_bindings(&a.pat, st, "");
                    }
                    let res = self.quick_infer_expr_ty(&a.body);
                    self.hint_env.truncate(mark);
                    if res.is_some() {
                        return res;
                    }
                }
                None
            }
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinOpKind::Shl | BinOpKind::Shr => self.quick_infer_expr_ty(lhs),
                BinOpKind::Eq
                | BinOpKind::Ne
                | BinOpKind::Lt
                | BinOpKind::Le
                | BinOpKind::Gt
                | BinOpKind::Ge
                | BinOpKind::LogAnd
                | BinOpKind::LogOr => Some(TY_BOOL),
                _ => self
                    .quick_infer_expr_ty(lhs)
                    .or_else(|| self.quick_infer_expr_ty(rhs)),
            },
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path { segs, .. } = &callee.kind {
                    if let Some(fid) = self.sema.resolve_fn_path(segs, self.mod_id, self.self_ty) {
                        return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                    }
                    if let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id) {
                        let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                        if let Some(ret_te) = &tpl.decl.ret
                            && !crate::rust::sema::type_expr_has_impl_trait(ret_te)
                        {
                            let mut inf_types = BTreeMap::new();
                            let mut inf_consts = BTreeMap::new();
                            let typed_params: Vec<&TypeExpr> = tpl
                                .decl
                                .params
                                .iter()
                                .filter_map(|p| match p {
                                    FnParam::Typed { ty, .. } => Some(ty),
                                    _ => None,
                                })
                                .collect();
                            for (a, pte) in args.iter().zip(typed_params.iter()) {
                                if let Some(at) = self.quick_infer_expr_ty(a) {
                                    self.sema.unify_type_expr(
                                        pte,
                                        at,
                                        &tpl.decl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        tpl.mod_id,
                                        None,
                                    );
                                }
                            }
                            if let Some(rt) = self.try_resolve_under(
                                ret_te,
                                tpl.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                            ) {
                                return Some(rt);
                            }
                        }
                    }
                    if let Some(st_ty) =
                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    {
                        return Some(st_ty);
                    }
                    if segs.len() >= 2
                        && let Some(recv_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                    {
                        let mname = segs.last().unwrap();
                        if let Some(&fid) =
                            self.sema.inherent_methods.get(&(recv_ty, mname.clone()))
                        {
                            return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                        }
                        if let Some((_idx, imp_subst, fdecl, _attrs, fn_mod, _file)) = self
                            .sema
                            .find_generic_impl_method(recv_ty, mname)
                            .or_else(|| self.sema.find_trait_impl_method(recv_ty, mname, None))
                            && fdecl.generics.is_empty()
                        {
                            if let Some(ref ret_te) = fdecl.ret {
                                if let Some(rt) = self.try_resolve_under(
                                    ret_te,
                                    fn_mod,
                                    Some(recv_ty),
                                    Some(&imp_subst),
                                    &BTreeMap::new(),
                                    &BTreeMap::new(),
                                ) {
                                    return Some(rt);
                                }
                            } else {
                                return Some(TY_UNIT);
                            }
                        }
                    }
                    if segs.len() >= 2
                        && let Some(et_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && matches!(self.sema.types.get(et_ty), TypeKind::Enum(_))
                    {
                        return Some(et_ty);
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("try_from")
                        && args.len() == 1
                        && let Some(dst_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                        && let Some(res_gid) = self.sema.core_result_gid()
                        && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                            res_gid,
                            vec![MonoArg::Type(dst_ty), MonoArg::Type(TY_UNIT)],
                            expr.span,
                        )
                    {
                        return Some(rt);
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("from")
                        && args.len() == 1
                        && let Some(dst_ty) = self.sema.resolve_type_path(
                            &segs[..segs.len() - 1],
                            self.mod_id,
                            self.self_ty,
                        )
                    {
                        return Some(dst_ty);
                    }
                    if segs.len() >= 2
                        && segs[segs.len() - 2] == "String"
                        && matches!(
                            segs.last().map(String::as_str),
                            Some("new" | "from" | "with_capacity")
                        )
                    {
                        return self.sema.core_string_ty();
                    }
                    if segs.last().map(String::as_str) == Some("Some")
                        && args.len() == 1
                        && let Some(ogid) = self.sema.core_option_gid()
                        && let Some(aty) = self.quick_infer_expr_ty(&args[0])
                        && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                            ogid,
                            vec![MonoArg::Type(aty)],
                            expr.span,
                        )
                    {
                        return Some(ot);
                    }
                    if segs.len() >= 2
                        && segs.last().map(String::as_str) == Some("new")
                        && args.len() == 1
                        && let Some(gid) = self
                            .sema
                            .resolve_generic_type_path(&segs[..segs.len() - 1], self.mod_id)
                        && self.sema.generic_types[gid.0 as usize].generics.len() == 1
                    {
                        let aty = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                            if is_untyped_int_expr(&args[0]) {
                                Some(TY_I32)
                            } else if is_untyped_float_expr(&args[0]) {
                                Some(TY_F64)
                            } else {
                                None
                            }
                        })?;
                        return self
                            .sema
                            .instantiate_generic_type_mono(gid, vec![MonoArg::Type(aty)], expr.span)
                            .ok();
                    }
                    if segs.len() == 1
                        && segs[0] == "Some"
                        && args.len() == 1
                        && let Some(ogid) = self.sema.core_option_gid()
                    {
                        let aty = self.quick_infer_expr_ty(&args[0]).or_else(|| {
                            if is_untyped_int_expr(&args[0]) {
                                Some(TY_I32)
                            } else if is_untyped_float_expr(&args[0]) {
                                Some(TY_F64)
                            } else {
                                None
                            }
                        })?;
                        return self
                            .sema
                            .instantiate_generic_type_mono(
                                ogid,
                                vec![MonoArg::Type(aty)],
                                expr.span,
                            )
                            .ok();
                    }
                }
                if let Some(cty) = self.quick_infer_expr_ty(callee) {
                    if let TypeKind::FnPtr(fp) = self.sema.types.get(cty) {
                        return Some(fp.ret);
                    }
                    if let Some(ci) = self.sema.closures.get(&cty) {
                        return Some(ci.ret);
                    }
                }
                None
            }
            ExprKind::MethodCall {
                receiver,
                method,
                args,
                ..
            } => {
                if method == "len" {
                    return Some(TY_USIZE);
                }
                if method == "is_empty" || method == "is_some" || method == "is_none" {
                    return Some(TY_BOOL);
                }
                if method == "to_string" {
                    return self.sema.core_string_ty();
                }
                if method == "as_str" {
                    return Some(TY_STR_REF);
                }
                if method == "clone" {
                    let mut rty = self.quick_infer_expr_ty(receiver)?;
                    if let Some(inner) = self.sema.types.deref_inner(rty)
                        && !self.sema.types.is_unsized(inner)
                        && (self
                            .sema
                            .find_trait_impl_method(inner, "clone", None)
                            .is_some()
                            || !self.sema.type_needs_drop(inner))
                    {
                        rty = inner;
                    }
                    return Some(rty);
                }
                if method == "to_owned" {
                    let rty = self.quick_infer_expr_ty(receiver)?;
                    if self.sema.types.is_str_ref(rty) {
                        return self.sema.core_string_ty();
                    }
                    return Some(rty);
                }
                if matches!(
                    method.as_str(),
                    "unwrap" | "expect" | "unwrap_unchecked" | "unwrap_or_default"
                ) {
                    let rty = self.quick_infer_expr_ty(receiver)?;
                    if let TypeKind::Enum(et) = self.sema.types.get(rty)
                        && let Some(v) = et
                            .variants
                            .iter()
                            .find(|v| (v.name == "Ok" || v.name == "Some") && v.fields.len() == 1)
                    {
                        return Some(v.fields[0].ty);
                    }
                }
                if matches!(
                    method.as_str(),
                    "to_le_bytes" | "to_be_bytes" | "to_ne_bytes"
                ) && args.is_empty()
                {
                    if let Some(rty) = self.quick_infer_expr_ty(receiver) {
                        let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        if self.sema.types.is_int(inner) || self.sema.types.is_float(inner) {
                            let sz = self.sema.types.size_of(inner);
                            return Some(self.sema.types.intern_array(TY_U8, sz));
                        }
                    }
                    return Some(self.sema.types.intern_slice(TY_U8));
                }
                let rty = self.quick_infer_expr_ty(receiver)?;
                if method == "iter" {
                    let elem = self.sema.vec_elem_ty(rty).or_else(|| {
                        let inner = self.sema.types.deref_inner(rty).unwrap_or(rty);
                        match self.sema.types.get(inner) {
                            TypeKind::Slice(e) | TypeKind::Array { elem: e, .. } => Some(*e),
                            _ => self.sema.vec_elem_ty(inner),
                        }
                    });
                    if let Some(et) = elem
                        && let Some(iter_gid) = self.sema.resolve_generic_type_path(
                            &[
                                String::new(),
                                String::from("core"),
                                String::from("slice"),
                                String::from("SliceIter"),
                            ],
                            self.mod_id,
                        )
                        && let Ok(it) = self.sema.instantiate_generic_type_mono(
                            iter_gid,
                            vec![MonoArg::Type(et)],
                            expr.span,
                        )
                    {
                        return Some(it);
                    }
                }
                let mut cur = rty;
                loop {
                    if let Some(&fid) = self.sema.inherent_methods.get(&(cur, method.clone())) {
                        return Some(self.sema.fn_sigs[fid.0 as usize].ret);
                    }
                    if let Some((_idx, imp_subst, fdecl, _attrs, imp_mod, _file)) =
                        self.sema.find_generic_impl_method(cur, method)
                        && fdecl.generics.is_empty()
                    {
                        if let Some(ref ret_te) = fdecl.ret {
                            if let Some(rt) = self.try_resolve_under(
                                ret_te,
                                imp_mod,
                                Some(cur),
                                Some(&imp_subst),
                                &BTreeMap::new(),
                                &BTreeMap::new(),
                            ) {
                                return Some(rt);
                            }
                        } else {
                            return Some(TY_UNIT);
                        }
                    }
                    if method == "into_iter"
                        && let Some(iitid) = self.sema.core_trait_id("iter", "IntoIterator")
                        && let Some(iter_ty) =
                            self.sema.resolve_assoc_type(cur, Some(iitid), "IntoIter")
                    {
                        return Some(iter_ty);
                    }
                    if let Some((_idx, imp_subst, fdecl, _attrs, fn_mod, _file)) =
                        self.sema.find_trait_impl_method(cur, method, None)
                        && fdecl.generics.is_empty()
                        && let Some(ref ret_te) = fdecl.ret
                        && let Some(rt) = self.try_resolve_under(
                            ret_te,
                            fn_mod,
                            Some(cur),
                            Some(&imp_subst),
                            &BTreeMap::new(),
                            &BTreeMap::new(),
                        )
                    {
                        return Some(rt);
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
            ExprKind::Field { base, field } => {
                let mut bty = self.quick_infer_expr_ty(base)?;
                while let TypeKind::Ref { inner, .. } = self.sema.types.get(bty)
                    && !self.sema.types.is_unsized(*inner)
                {
                    bty = *inner;
                }
                match self.sema.types.get(bty) {
                    TypeKind::Struct(st) => {
                        let target = match field {
                            FieldName::Named(n) => n.clone(),
                            FieldName::Index(i) => format!("{i}"),
                        };
                        st.fields.iter().find(|f| f.name == target).map(|f| f.ty)
                    }
                    TypeKind::Tuple(tt) => {
                        if let FieldName::Index(i) = field {
                            tt.elems.get(*i as usize).copied()
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
                // Detect `vec![...]` macro expansion or `{ let mut v = Vec::with_capacity(..); v.push(e); v }`.
                if let Some(tail) = &block.tail
                    && let ExprKind::Path { segs, .. } = &tail.kind
                    && segs.len() == 1
                    && let Some(vgid) = self.sema.core_vec_gid()
                {
                    let vname = &segs[0];
                    let is_vec_init = block.stmts.iter().any(|st| {
                        matches!(
                            &st.kind,
                            StmtKind::Let {
                                pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                init: Some(Expr { kind: ExprKind::Call { callee, .. }, .. }),
                                ..
                            } if name == vname && matches!(
                                &callee.kind,
                                ExprKind::Path { segs: csegs, .. }
                                if csegs.len() >= 2
                                    && csegs[csegs.len() - 2] == "Vec"
                                    && matches!(csegs.last().map(String::as_str), Some("new" | "with_capacity"))
                            )
                        )
                    });
                    if is_vec_init {
                        let env_mark = self.hint_env.len();
                        for st in &block.stmts {
                            if let StmtKind::Let {
                                pat:
                                    Pat {
                                        kind: PatKind::Ident { name, .. },
                                        ..
                                    },
                                init: Some(ie),
                                ..
                            } = &st.kind
                                && name != vname
                                && let Some(t) = self.quick_infer_expr_ty(ie)
                            {
                                self.hint_env.push((name.clone(), t));
                            }
                        }
                        let mut inferred_elem: Option<TypeId> = None;
                        for st in &block.stmts {
                            let push_arg = match &st.kind {
                                StmtKind::Expr { expr: se, .. } => match &se.kind {
                                    ExprKind::MethodCall {
                                        receiver,
                                        method,
                                        args: margs,
                                        ..
                                    } if method == "push"
                                        && margs.len() == 1
                                        && is_var_path(receiver, vname) =>
                                    {
                                        Some(&margs[0])
                                    }
                                    ExprKind::While { body, .. } => {
                                        body.stmts.iter().find_map(|wst| match &wst.kind {
                                            StmtKind::Expr { expr: wse, .. } => match &wse.kind {
                                                ExprKind::MethodCall {
                                                    receiver,
                                                    method,
                                                    args: margs,
                                                    ..
                                                } if method == "push"
                                                    && margs.len() == 1
                                                    && is_var_path(receiver, vname) =>
                                                {
                                                    Some(&margs[0])
                                                }
                                                _ => None,
                                            },
                                            _ => None,
                                        })
                                    }
                                    _ => None,
                                },
                                _ => None,
                            };
                            if let Some(arg) = push_arg
                                && let Some(et) = self.quick_infer_expr_ty(arg).or_else(|| {
                                    if is_untyped_int_expr(arg) {
                                        Some(TY_I32)
                                    } else if is_untyped_float_expr(arg) {
                                        Some(TY_F64)
                                    } else {
                                        None
                                    }
                                })
                            {
                                inferred_elem = Some(et);
                                break;
                            }
                        }
                        self.hint_env.truncate(env_mark);
                        if let Some(et) = inferred_elem {
                            return self
                                .sema
                                .instantiate_generic_type_mono(
                                    vgid,
                                    vec![MonoArg::Type(et)],
                                    expr.span,
                                )
                                .ok();
                        }
                    }
                }
                let env_mark = self.hint_env.len();
                for st in &block.stmts {
                    if let StmtKind::Let { pat, ty, init, .. } = &st.kind
                        && let PatKind::Ident {
                            name,
                            by_ref,
                            is_mut,
                            subpat: None,
                        } = &pat.kind
                    {
                        let bty = ty
                            .as_ref()
                            .filter(|te| !type_expr_has_infer(te))
                            .and_then(|te| {
                                self.sema.resolve_type(te, self.mod_id, self.self_ty).ok()
                            })
                            .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                        if let Some(mut bt) = bty {
                            if *by_ref {
                                bt = self.sema.types.intern_ref(*is_mut, bt);
                            }
                            self.hint_env.push((name.clone(), bt));
                        }
                    }
                }
                let res = block
                    .tail
                    .as_deref()
                    .and_then(|e| self.quick_infer_expr_ty(e));
                self.hint_env.truncate(env_mark);
                res
            }
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => then_blk
                .tail
                .as_deref()
                .and_then(|e| self.quick_infer_expr_ty(e))
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.quick_infer_expr_ty(e))
                }),
            _ => None,
        }
    }
}
