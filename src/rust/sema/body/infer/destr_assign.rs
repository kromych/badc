//! Uninitialized pattern, destructuring assignment, direct assignment, and `let` scrutinee hint inference.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(in super::super) fn infer_uninit_pat_ty(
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
                .infer_direct_concrete_assign(name, rem, tail)
                .filter(|&t| !self.sema.types.is_unsized(t))
                .map(|t| {
                    if let TypeKind::Ref {
                        mutable: amut,
                        inner: ainner,
                    } = *self.sema.types.get(t)
                        && let TypeKind::Array { elem: aelem, .. } = *self.sema.types.get(ainner)
                        && let Some(ht) = self.infer_local_hint(name, rem, tail, expected)
                        && let TypeKind::Ref {
                            mutable: hmut,
                            inner: hinner,
                        } = *self.sema.types.get(ht)
                        && (!hmut || amut)
                        && matches!(self.sema.types.get(hinner), TypeKind::Slice(se) if *se == aelem)
                    {
                        ht
                    } else {
                        t
                    }
                })
                .or_else(|| {
                    fn find_assigned_ctor_gid(
                        this: &BodyChecker<'_>,
                        var: &str,
                        e: &Expr,
                    ) -> Option<GenericTypeId> {
                        match &e.kind {
                            ExprKind::Assign { lhs, rhs } if is_var_path(lhs, var) => {
                                this.extract_unannotated_ctor_gid(rhs).or_else(|| {
                                    matches!(
                                        &rhs.kind,
                                        ExprKind::Block { block: vb, .. }
                                            if vb.tail.as_deref().is_some_and(|vt| {
                                                is_var_path(vt, "__v")
                                                    || is_var_path(vt, "__vec_lit")
                                                    || is_var_path(vt, "__vec_buf")
                                            })
                                    )
                                    .then(|| this.sema.core_vec_gid())
                                    .flatten()
                                })
                            }
                            ExprKind::Block { block, .. } => {
                                for s in &block.stmts {
                                    if let Some(g) = find_assigned_ctor_gid_stmt(this, var, s) {
                                        return Some(g);
                                    }
                                }
                                block
                                    .tail
                                    .as_deref()
                                    .and_then(|t| find_assigned_ctor_gid(this, var, t))
                            }
                            ExprKind::If {
                                then_blk,
                                else_expr,
                                ..
                            } => then_blk
                                .stmts
                                .iter()
                                .find_map(|s| find_assigned_ctor_gid_stmt(this, var, s))
                                .or_else(|| {
                                    then_blk
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_assigned_ctor_gid(this, var, t))
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|el| find_assigned_ctor_gid(this, var, el))
                                }),
                            ExprKind::IfLet(__il) => { let IfLetExpr {
                                then_blk,
                                else_expr,
                                ..
                            } = __il.as_ref(); then_blk
                                .stmts
                                .iter()
                                .find_map(|s| find_assigned_ctor_gid_stmt(this, var, s))
                                .or_else(|| {
                                    then_blk
                                        .tail
                                        .as_deref()
                                        .and_then(|t| find_assigned_ctor_gid(this, var, t))
                                })
                                .or_else(|| {
                                    else_expr
                                        .as_deref()
                                        .and_then(|el| find_assigned_ctor_gid(this, var, el))
                                }) },
                            ExprKind::Match { arms, .. } => arms
                                .iter()
                                .find_map(|a| find_assigned_ctor_gid(this, var, &a.body)),
                            _ => None,
                        }
                    }
                    fn find_assigned_ctor_gid_stmt(
                        this: &BodyChecker<'_>,
                        var: &str,
                        st: &Stmt,
                    ) -> Option<GenericTypeId> {
                        match &st.kind {
                            StmtKind::Expr { expr, .. } => find_assigned_ctor_gid(this, var, expr),
                            StmtKind::Let(__ls) if let LetStmt { init: Some(ie), .. } = __ls.as_ref() => {
                                find_assigned_ctor_gid(this, var, ie)
                            }
                            _ => None,
                        }
                    }
                    let prev_tgid = self.hint_target_gid;
                    if self.hint_target_gid.is_none() {
                        let found_gid = rem
                            .iter()
                            .find_map(|s| find_assigned_ctor_gid_stmt(self, name, s))
                            .or_else(|| tail.and_then(|t| find_assigned_ctor_gid(self, name, t)));
                        if found_gid.is_some() {
                            self.hint_target_gid = found_gid;
                        }
                    }
                    let res = self
                        .infer_local_hint(name, rem, tail, expected)
                        .and_then(|t| {
                            if !self.sema.types.is_unsized(t) {
                                return Some(t);
                            }
                            if let TypeKind::Slice(elem) = *self.sema.types.get(t)
                                && !self.sema.types.is_unsized(elem)
                                && let Some(vgid) = self.sema.core_vec_gid()
                                && self.hint_target_gid == Some(vgid)
                            {
                                return self
                                    .sema
                                    .instantiate_generic_type_mono(
                                        vgid,
                                        vec![MonoArg::Type(elem)],
                                        pat.span,
                                    )
                                    .ok();
                            }
                            None
                        });
                    self.hint_target_gid = prev_tgid;
                    res
                })
                .or_else(|| {
                    self.infer_untyped_assign_fallback(name, rem, tail)
                        .filter(|&t| !self.sema.types.is_unsized(t))
                }),
            PatKind::Or(pats) => pats
                .iter()
                .find_map(|p| self.infer_uninit_pat_ty(p, rem, tail, expected)),
            PatKind::Path(segs) => self
                .sema
                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                .map(|(et, _)| et)
                .or_else(|| self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)),
            PatKind::Tuple { elems, .. } => {
                if elems.is_empty() {
                    return Some(TY_UNIT);
                }
                let env_mark = self.hint_env.len();
                let mut resolved: Vec<Option<TypeId>> = vec![None; elems.len()];
                for _ in 0..elems.len() {
                    let mut progress = false;
                    for (i, p) in elems.iter().enumerate() {
                        if resolved[i].is_some() {
                            continue;
                        }
                        if let Some(ty) = self.infer_uninit_pat_ty(p, rem, tail, expected) {
                            resolved[i] = Some(ty);
                            if let PatKind::Ident {
                                name, subpat: None, ..
                            } = &p.kind
                            {
                                self.hint_env.push((name.clone(), Some(ty)));
                            }
                            progress = true;
                        }
                    }
                    if !progress || resolved.iter().all(Option::is_some) {
                        break;
                    }
                }
                self.hint_env.truncate(env_mark);
                let tys: Option<Vec<TypeId>> = resolved.into_iter().collect();
                Some(self.sema.types.intern_tuple(tys?))
            }
            PatKind::Wildcard => Some(TY_UNIT),
            PatKind::Struct(__sp) => { let StructPat { path, .. } = __sp.as_ref(); self.sema.resolve_type_path(path, self.mod_id, self.self_ty) }
            PatKind::TupleStruct(__ts) => { let TupleStructPat { path, .. } = __ts.as_ref(); self.sema.resolve_type_path(path, self.mod_id, self.self_ty) }
            _ => None,
        }
    }

    pub(in super::super) fn scan_destr_assign_hint(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        name: &str,
        allow_untyped_default: bool,
    ) -> Option<TypeId> {
        let infer_rhs = |this: &mut Self, e: &Expr| -> Option<TypeId> {
            let some_untyped = super::super::infer_scan::is_some_untyped_num(e);
            let vec_untyped = match &e.kind {
                ExprKind::Block { block, .. }
                    if block.tail.as_deref().is_some_and(|t| {
                        is_var_path(t, "__vec_buf")
                            || is_var_path(t, "__vec_lit")
                            || is_var_path(t, "__v")
                    }) =>
                {
                    block.stmts.iter().any(|st| match &st.kind {
                        StmtKind::Let(__ls) if let LetStmt {
                            pat,
                            init: Some(ie),
                            ..
                        } = __ls.as_ref() && pat_binds_name(pat, "__vec_val") => {
                            is_untyped_int_expr(ie) || is_untyped_float_expr(ie)
                        }
                        StmtKind::Expr { expr, .. } => match &expr.kind {
                            ExprKind::MethodCall(__mc)
                                if let MethodCallExpr { method, args, .. } = __mc.as_ref() && method == "push" && args.len() == 1 =>
                            {
                                is_untyped_int_expr(&args[0]) || is_untyped_float_expr(&args[0])
                            }
                            ExprKind::If { then_blk, .. } => then_blk.stmts.iter().any(|ist| {
                                matches!(
                                    &ist.kind,
                                    StmtKind::Let(__ls)
                                        if matches!(__ls.as_ref(), LetStmt { pat, init: Some(ie), .. } if pat_binds_name(pat, "__vec_val")
                                            && (is_untyped_int_expr(ie)
                                                || is_untyped_float_expr(ie))))
                            }),
                            _ => false,
                        },
                        _ => false,
                    })
                }
                _ => false,
            };
            if !is_untyped_int_expr(e)
                && !is_untyped_float_expr(e)
                && !some_untyped
                && !vec_untyped
                && let Some(t) = this.quick_infer_expr_ty(e)
            {
                return Some(t);
            }
            if allow_untyped_default {
                if (some_untyped || vec_untyped)
                    && let Some(t) = this.quick_infer_expr_ty(e)
                {
                    return Some(t);
                }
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
            (ExprKind::Array(ls), _) => {
                if let Some(rt) = infer_rhs(self, rhs) {
                    let elem_ty = match self.sema.types.get(rt) {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => None,
                    };
                    if let Some(et) = elem_ty {
                        for l in ls {
                            if !is_dotdot_expr(l)
                                && let Some(t) = self.unwrap_var_use(l, name, et)
                            {
                                return Some(t);
                            }
                        }
                    }
                }
                None
            }
            (ExprKind::StructLit(__sl2), _) => {
                let StructLitExpr {
                    path: lpath,
                    fields: lfields,
                    ..
                } = __sl2.as_ref();
                if let ExprKind::StructLit(__sl) = &rhs.kind
                    && let StructLitExpr {
                        fields: rfields, ..
                    } = __sl.as_ref()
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
            (ExprKind::StructLit(__sl), TypeKind::Struct(st)) => {
                let StructLitExpr { fields, .. } = __sl.as_ref();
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

    fn infer_direct_concrete_assign(
        &mut self,
        name: &str,
        stmts: &[Stmt],
        tail: Option<&Expr>,
    ) -> Option<TypeId> {
        let env_mark = self.hint_env.len();
        let mut found = None;
        for st in stmts {
            match &st.kind {
                StmtKind::Expr { expr, .. } => {
                    if let Some(t) = self.scan_expr_direct_concrete_assign(name, expr) {
                        found = Some(t);
                        break;
                    }
                }
                StmtKind::Let(__ls) => {
                    let LetStmt { pat, ty, init, .. } = __ls.as_ref();
                    if let Some(ie) = init
                        && let Some(t) = self.scan_expr_direct_concrete_assign(name, ie)
                    {
                        found = Some(t);
                        break;
                    }
                    if pat_binds_name(pat, name) {
                        self.hint_env.truncate(env_mark);
                        return None;
                    }
                    let bty = ty
                        .as_ref()
                        .filter(|te| !type_expr_has_infer(te))
                        .and_then(|te| self.sema.resolve_type(te, self.mod_id, self.self_ty).ok())
                        .or_else(|| init.as_ref().and_then(|ie| self.quick_infer_expr_ty(ie)));
                    if let Some(bt) = bty {
                        self.push_pat_hint_bindings(pat, bt, name);
                    } else {
                        self.push_pat_shadow_none(pat, name);
                    }
                }
                StmtKind::Item(_) => {}
            }
        }
        let res =
            found.or_else(|| tail.and_then(|e| self.scan_expr_direct_concrete_assign(name, e)));
        self.hint_env.truncate(env_mark);
        res
    }

    fn scan_expr_direct_concrete_assign(&mut self, name: &str, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::Assign { lhs, rhs } if is_var_path(lhs, name) => {
                if !is_untyped_int_expr(rhs)
                    && !is_untyped_float_expr(rhs)
                    && !super::super::expr_needs_inference_hint(rhs)
                    && !self.expr_has_unbound_generic_ret(rhs)
                    && let Some(t) = self.quick_infer_expr_ty(rhs)
                {
                    return Some(t);
                }
                None
            }
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                self.infer_direct_concrete_assign(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::TryBlock(__tb) => {
                let TryBlockExpr { body: block, .. } = __tb.as_ref();
                self.infer_direct_concrete_assign(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::While(__wh) => {
                let WhileExpr { body: block, .. } = __wh.as_ref();
                self.infer_direct_concrete_assign(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr { body: block, .. } = __wl.as_ref();
                self.infer_direct_concrete_assign(name, &block.stmts, block.tail.as_deref())
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                let mark = self.hint_env.len();
                if let Some(ity) = self.infer_for_iter_elem_ty(iter, false) {
                    self.push_pat_hint_bindings(pat, ity, name);
                } else {
                    self.push_pat_shadow_none(pat, name);
                }
                let res =
                    self.infer_direct_concrete_assign(name, &body.stmts, body.tail.as_deref());
                self.hint_env.truncate(mark);
                res
            }
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => self
                .scan_expr_direct_concrete_assign(name, cond)
                .or_else(|| {
                    let mark = self.hint_env.len();
                    self.push_cond_let_bindings(cond, name);
                    let res = self.infer_direct_concrete_assign(
                        name,
                        &then_blk.stmts,
                        then_blk.tail.as_deref(),
                    );
                    self.hint_env.truncate(mark);
                    res
                })
                .or_else(|| {
                    else_expr
                        .as_deref()
                        .and_then(|e| self.scan_expr_direct_concrete_assign(name, e))
                }),
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                self.scan_expr_direct_concrete_assign(name, scrutinee)
                    .or_else(|| {
                        let mark = self.hint_env.len();
                        if let Some(sty) = self.quick_infer_expr_ty(scrutinee) {
                            self.push_pat_hint_bindings(pat, sty, name);
                        } else {
                            self.push_pat_shadow_none(pat, name);
                        }
                        let res = self.infer_direct_concrete_assign(
                            name,
                            &then_blk.stmts,
                            then_blk.tail.as_deref(),
                        );
                        self.hint_env.truncate(mark);
                        res
                    })
                    .or_else(|| {
                        else_expr
                            .as_deref()
                            .and_then(|e| self.scan_expr_direct_concrete_assign(name, e))
                    })
            }
            ExprKind::Match { scrutinee, arms } => self
                .scan_expr_direct_concrete_assign(name, scrutinee)
                .or_else(|| {
                    let sty = self.quick_infer_expr_ty(scrutinee);
                    arms.iter().find_map(|a| {
                        let mark = self.hint_env.len();
                        if let Some(st) = sty {
                            self.push_pat_hint_bindings(&a.pat, st, name);
                        } else {
                            self.push_pat_shadow_none(&a.pat, name);
                        }
                        let res = self.scan_expr_direct_concrete_assign(name, &a.body);
                        self.hint_env.truncate(mark);
                        res
                    })
                }),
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
                StmtKind::Let(__ls) => {
                    let LetStmt { pat, init, .. } = __ls.as_ref();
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
            ExprKind::Match { arms, .. } => arms
                .iter()
                .find_map(|a| self.scan_expr_untyped_assign(name, &a.body)),
            _ => None,
        }
    }

    pub(in super::super) fn infer_let_scrutinee_hint(
        &mut self,
        pat: &Pat,
        scrutinee: &Expr,
        body: &Block,
        block_expected: Option<TypeId>,
    ) -> Option<TypeId> {
        fn expr_has_nested_infer_turbofish(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Path { args: __pa, .. } => {
                    let parent_ty_args = __pa.parent_ty_args();
                    let ty_args = __pa.ty_args();
                    parent_ty_args.iter().any(|ga| {
                        matches!(ga, GenericArg::Type(t) if super::super::ast_util::type_expr_has_infer(t))
                    }) || ty_args.iter().any(|ga| {
                        matches!(ga, GenericArg::Type(t) if super::super::ast_util::type_expr_has_infer(t))
                    })
                }
                ExprKind::Call { callee, args } => {
                    expr_has_nested_infer_turbofish(callee)
                        || args.iter().any(expr_has_nested_infer_turbofish)
                }
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        ty_args,
                        args,
                        ..
                    } = __mc.as_ref();
                    ty_args.iter().any(|ga| {
                        matches!(ga, GenericArg::Type(t) if super::super::ast_util::type_expr_has_infer(t))
                    }) || expr_has_nested_infer_turbofish(receiver)
                        || args.iter().any(expr_has_nested_infer_turbofish)
                }
                ExprKind::Try(inner) => expr_has_nested_infer_turbofish(inner),
                _ => false,
            }
        }
        fn expr_is_some_untyped(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Call { callee, args } => {
                    args.len() == 1
                        && (super::super::is_untyped_int_expr(&args[0])
                            || super::super::ast_util::is_untyped_num_lit(&args[0])
                            || is_untyped_float_expr(&args[0]))
                        && matches!(
                            &callee.kind,
                            ExprKind::Path { segs, args: __pa }
                                if __pa.parent_ty_args().is_empty()
                                    && __pa.ty_args().is_empty()
                                    && segs.last().map(String::as_str) == Some("Some")
                        )
                }
                ExprKind::Match { arms, .. } => arms.iter().any(|a| expr_is_some_untyped(&a.body)),
                ExprKind::If {
                    then_blk,
                    else_expr,
                    ..
                } => {
                    then_blk.tail.as_deref().is_some_and(expr_is_some_untyped)
                        || else_expr.as_deref().is_some_and(expr_is_some_untyped)
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    then_blk.tail.as_deref().is_some_and(expr_is_some_untyped)
                        || else_expr.as_deref().is_some_and(expr_is_some_untyped)
                }
                ExprKind::Block { block, .. } => {
                    block.tail.as_deref().is_some_and(expr_is_some_untyped)
                }
                _ => false,
            }
        }
        let is_some_untyped = expr_is_some_untyped(scrutinee);
        let is_map_trait_fn = matches!(
            &scrutinee.kind,
            ExprKind::MethodCall(__mc)
                if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); matches!(method.as_str(), "map" | "and_then" | "map_err")
                    && args.len() == 1
                    && matches!(
                        &match &args[0].kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                                expr,
                            } => expr.as_ref(),
                            _ => &args[0],
                        }
                        .kind,
                        ExprKind::Path { segs, args: __pa }
                            if segs.len() >= 2
                                && __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && self
                                    .sema
                                    .resolve_trait_path(&segs[..segs.len() - 1], self.mod_id)
                                    .is_some()
                    ) });
        if !self.expr_has_unbound_generic_ret(scrutinee)
            && !expr_has_nested_infer_turbofish(scrutinee)
            && !super::super::ast_util::is_bare_none_path(scrutinee)
            && !is_some_untyped
            && !is_map_trait_fn
        {
            return None;
        }
        let scrut_inner_gid = self.extract_scrutinee_unwrapped_gid(scrutinee);
        if let PatKind::TupleStruct(__ts) = &pat.kind
            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
            && path.last().map(String::as_str) == Some("Some")
            && elems.len() == 1
        {
            if let PatKind::Ident {
                name, subpat: None, ..
            } = &elems[0].kind
            {
                let prev_tgid = self.hint_target_gid;
                if prev_tgid.is_none()
                    && let Some(sg) = scrut_inner_gid
                {
                    self.hint_target_gid = Some(sg);
                }
                let h_opt =
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected);
                self.hint_target_gid = prev_tgid;
                let h_opt = h_opt.map(|h| {
                    if let TypeKind::Ref {
                        mutable: false,
                        inner,
                    } = *self.sema.types.get(h)
                    {
                        fn blk_mutates_deref(b: &Block, v: &str) -> bool {
                            fn expr_mutates_deref(e: &Expr, v: &str) -> bool {
                                match &e.kind {
                                    ExprKind::Assign { lhs, rhs }
                                    | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                                        matches!(
                                            &lhs.kind,
                                            ExprKind::Unary {
                                                op: UnaryOp::Deref,
                                                expr,
                                            } if is_var_path(expr, v)
                                        ) || expr_mutates_deref(lhs, v)
                                            || expr_mutates_deref(rhs, v)
                                    }
                                    ExprKind::Block { block, .. }
                                    | ExprKind::Loop { body: block, .. } => {
                                        blk_mutates_deref(block, v)
                                    }
                                    ExprKind::If {
                                        cond,
                                        then_blk,
                                        else_expr,
                                    } => {
                                        expr_mutates_deref(cond, v)
                                            || blk_mutates_deref(then_blk, v)
                                            || else_expr
                                                .as_deref()
                                                .is_some_and(|ee| expr_mutates_deref(ee, v))
                                    }
                                    ExprKind::IfLet(__il) => {
                                        let IfLetExpr {
                                            scrutinee,
                                            then_blk,
                                            else_expr,
                                            ..
                                        } = __il.as_ref();
                                        expr_mutates_deref(scrutinee, v)
                                            || blk_mutates_deref(then_blk, v)
                                            || else_expr
                                                .as_deref()
                                                .is_some_and(|ee| expr_mutates_deref(ee, v))
                                    }
                                    ExprKind::Match { scrutinee, arms } => {
                                        expr_mutates_deref(scrutinee, v)
                                            || arms.iter().any(|a| expr_mutates_deref(&a.body, v))
                                    }
                                    _ => false,
                                }
                            }
                            b.stmts.iter().any(|s| match &s.kind {
                                StmtKind::Expr { expr, .. } => expr_mutates_deref(expr, v),
                                StmtKind::Let(__ls) => {
                                    let LetStmt { init, else_blk, .. } = __ls.as_ref();
                                    init.as_ref().is_some_and(|ie| expr_mutates_deref(ie, v))
                                        || else_blk
                                            .as_ref()
                                            .is_some_and(|eb| blk_mutates_deref(eb, v))
                                }
                                StmtKind::Item(_) => false,
                            }) || b.tail.as_deref().is_some_and(|t| expr_mutates_deref(t, v))
                        }
                        if blk_mutates_deref(body, name) {
                            return self.sema.types.intern_ref(true, inner);
                        }
                    }
                    h
                });
                if let Some(h) = h_opt
                    && !self.sema.types.is_unsized(h)
                    && let Some(opt_gid) = self.sema.core_option_gid()
                    && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                        opt_gid,
                        vec![MonoArg::Type(h)],
                        scrutinee.span,
                    )
                {
                    return Some(ot);
                }
            }
            if let PatKind::Ref { mutable, inner } = &elems[0].kind
                && let PatKind::Ident {
                    name, subpat: None, ..
                } = &inner.kind
                && let Some(h) =
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
                && !self.sema.types.is_unsized(h)
                && let Some(opt_gid) = self.sema.core_option_gid()
            {
                let ref_h = self.sema.types.intern_ref(*mutable, h);
                if let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(ref_h)],
                    scrutinee.span,
                ) {
                    return Some(ot);
                }
            }
            if let PatKind::TupleStruct(__ts) = &elems[0].kind
                && let TupleStructPat {
                    path: ipath,
                    elems: ielems,
                    ..
                } = __ts.as_ref()
                && ipath.last().map(String::as_str) == Some("Ok")
                && ielems.len() == 1
                && let PatKind::Ident {
                    name, subpat: None, ..
                } = &ielems[0].kind
                && let Some(h) =
                    self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
                && !self.sema.types.is_unsized(h)
                && let Some(fs_tid) = self.sema.core_trait_id("str", "FromStr")
                && let Some(err_ty) = self.sema.resolve_assoc_type(h, Some(fs_tid), "Err")
                && let Some(res_gid) = self.sema.core_result_gid()
                && let Some(opt_gid) = self.sema.core_option_gid()
                && let Ok(rt) = self.sema.instantiate_generic_type_mono(
                    res_gid,
                    vec![MonoArg::Type(h), MonoArg::Type(err_ty)],
                    scrutinee.span,
                )
                && let Ok(ot) = self.sema.instantiate_generic_type_mono(
                    opt_gid,
                    vec![MonoArg::Type(rt)],
                    scrutinee.span,
                )
            {
                return Some(ot);
            }
        }
        if let PatKind::TupleStruct(__ts) = &pat.kind
            && let TupleStructPat { path, elems, .. } = __ts.as_ref()
            && path.last().map(String::as_str) == Some("Ok")
            && elems.len() == 1
            && let PatKind::Ident {
                name, subpat: None, ..
            } = &elems[0].kind
            && let Some(rt) = self.infer_generic_slice_method_ret_from_for_body(
                scrutinee,
                name,
                &body.stmts,
                body.tail.as_deref(),
            )
        {
            return Some(rt);
        }
        if let PatKind::Ident { name, .. } = &pat.kind
            && let Some(h) =
                self.infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
        {
            return Some(h);
        }
        if let PatKind::Tuple {
            elems: pelems,
            rest_pos: None,
        } = &pat.kind
            && !pelems.is_empty()
        {
            if let ExprKind::Tuple(eelems) = &scrutinee.kind
                && eelems.len() == pelems.len()
            {
                let mut res_tys = Vec::with_capacity(pelems.len());
                let mut all_ok = true;
                for (pe, ee) in pelems.iter().zip(eelems.iter()) {
                    let et = self
                        .infer_let_scrutinee_hint(pe, ee, body, block_expected)
                        .or_else(|| self.quick_infer_expr_ty(ee));
                    if let Some(t) = et {
                        res_tys.push(t);
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok {
                    return Some(self.sema.types.intern_tuple(res_tys));
                }
            }
            if let ExprKind::Call { callee, args } = &scrutinee.kind
                && let ExprKind::Path { segs, .. } = &callee.kind
                && let Some(gfid) = self.sema.resolve_generic_fn_path(segs, self.mod_id)
            {
                let tpl = self.sema.generic_fns[gfid.0 as usize].clone();
                if let Some(ret_te) = &tpl.decl.ret
                    && let TypeExprKind::Tuple(ret_tup) = &ret_te.kind
                    && ret_tup.len() == pelems.len()
                {
                    let mut inf_t = BTreeMap::new();
                    let mut inf_c = BTreeMap::new();
                    for (p, a) in tpl.decl.params.iter().zip(args.iter()) {
                        if let FnParam::Typed { ty: pte, .. } = p
                            && !matches!(a.kind, ExprKind::Closure { .. })
                            && let Some(aty) = self.quick_infer_expr_ty(a)
                        {
                            self.sema.unify_type_expr(
                                pte,
                                aty,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    for (pe, rte) in pelems.iter().zip(ret_tup.iter()) {
                        if let PatKind::Ident {
                            name, subpat: None, ..
                        } = &pe.kind
                            && let Some(h) = self.infer_local_hint(
                                name,
                                &body.stmts,
                                body.tail.as_deref(),
                                block_expected,
                            )
                        {
                            self.sema.unify_type_expr(
                                rte,
                                h,
                                &tpl.decl.generics,
                                &mut inf_t,
                                &mut inf_c,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    if (!inf_t.is_empty() || !inf_c.is_empty())
                        && let Some(rt) =
                            self.try_resolve_under(ret_te, tpl.mod_id, None, None, &inf_t, &inf_c)
                    {
                        return Some(rt);
                    }
                }
            }
            return None;
        }
        let PatKind::TupleStruct(__ts) = &pat.kind else {
            return None;
        };
        let TupleStructPat { path, elems, .. } = __ts.as_ref();
        if elems.len() != 1 {
            return None;
        }
        let inner_ty = match &elems[0].kind {
            PatKind::Ident {
                name, subpat: None, ..
            } => self
                .infer_local_hint(name, &body.stmts, body.tail.as_deref(), block_expected)
                .or_else(|| self.infer_dyn_trait_let_binding_hint(name, scrutinee, body))
                .or_else(|| {
                    let segs = core::slice::from_ref(name);
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                        .map(|(ety, _)| ety)
                        .or_else(|| self.sema.resolve_type_path(segs, self.mod_id, self.self_ty))
                })?,
            PatKind::TupleStruct(__ts) => {
                let TupleStructPat { path: ipath, .. } = __ts.as_ref();
                self.sema
                    .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                    .map(|(ety, _)| ety)
                    .or_else(|| {
                        self.sema
                            .resolve_type_path(ipath, self.mod_id, self.self_ty)
                    })?
            }
            PatKind::Struct(__sp) => {
                let StructPat { path: ipath, .. } = __sp.as_ref();
                self.sema
                    .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                    .map(|(ety, _)| ety)
                    .or_else(|| {
                        self.sema
                            .resolve_type_path(ipath, self.mod_id, self.self_ty)
                    })?
            }
            PatKind::Path(ipath) => self
                .sema
                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                .map(|(ety, _)| ety)
                .or_else(|| {
                    self.sema
                        .resolve_type_path(ipath, self.mod_id, self.self_ty)
                })?,
            PatKind::Tuple { elems: telems, .. } if !telems.is_empty() => {
                let mut elem_tys = Vec::with_capacity(telems.len());
                for te in telems {
                    let ty = match &te.kind {
                        PatKind::Ident {
                            name, subpat: None, ..
                        } => self
                            .infer_local_hint(
                                name,
                                &body.stmts,
                                body.tail.as_deref(),
                                block_expected,
                            )
                            .or_else(|| {
                                let segs = core::slice::from_ref(name);
                                self.sema
                                    .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                    .map(|(ety, _)| ety)
                                    .or_else(|| {
                                        self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                                    })
                            })?,
                        PatKind::Path(ipath) => self
                            .sema
                            .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                            .map(|(ety, _)| ety)
                            .or_else(|| {
                                self.sema
                                    .resolve_type_path(ipath, self.mod_id, self.self_ty)
                            })?,
                        PatKind::TupleStruct(__ts) => {
                            let TupleStructPat { path: ipath, .. } = __ts.as_ref();
                            self.sema
                                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                .map(|(ety, _)| ety)
                                .or_else(|| {
                                    self.sema
                                        .resolve_type_path(ipath, self.mod_id, self.self_ty)
                                })?
                        }
                        PatKind::Struct(__sp) => {
                            let StructPat { path: ipath, .. } = __sp.as_ref();
                            self.sema
                                .resolve_enum_variant_path(ipath, self.mod_id, self.self_ty)
                                .map(|(ety, _)| ety)
                                .or_else(|| {
                                    self.sema
                                        .resolve_type_path(ipath, self.mod_id, self.self_ty)
                                })?
                        }
                        _ => return None,
                    };
                    elem_tys.push(ty);
                }
                self.sema.types.intern_tuple(elem_tys)
            }
            _ => return None,
        };
        if self.sema.types.is_unsized(inner_ty) {
            return None;
        }
        match path.last().map(String::as_str) {
            Some("Ok") => {
                let res_gid = self.sema.core_result_gid()?;
                let parse_err_ty = if matches!(
                    &scrutinee.kind,
                    ExprKind::MethodCall(__mc)
                        if { let MethodCallExpr { method, args, .. } = __mc.as_ref(); method == "parse" && args.is_empty() })
                {
                    self.sema
                        .core_trait_id("str", "FromStr")
                        .and_then(|fs_tid| {
                            self.sema.resolve_assoc_type(inner_ty, Some(fs_tid), "Err")
                        })
                } else {
                    None
                };
                let err_ty = parse_err_ty
                    .or_else(|| {
                        if let TypeKind::Enum(ret_et) = self.sema.types.get(self.ret_ty).clone()
                            && let Some(ev) = ret_et
                                .variants
                                .iter()
                                .find(|v| v.name == "Err" && v.fields.len() == 1)
                        {
                            Some(ev.fields[0].ty)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(TY_UNIT);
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
            Some("Break") => {
                let cf_gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from("ControlFlow"),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(
                        cf_gid,
                        vec![MonoArg::Type(inner_ty), MonoArg::Type(TY_UNIT)],
                        scrutinee.span,
                    )
                    .ok()
            }
            Some("Continue") => {
                let cf_gid = self.sema.resolve_generic_type_path(
                    &[
                        String::new(),
                        String::from("core"),
                        String::from("ops"),
                        String::from("ControlFlow"),
                    ],
                    self.mod_id,
                )?;
                self.sema
                    .instantiate_generic_type_mono(
                        cf_gid,
                        vec![MonoArg::Type(TY_UNIT), MonoArg::Type(inner_ty)],
                        scrutinee.span,
                    )
                    .ok()
            }
            _ => None,
        }
    }

    fn infer_dyn_trait_let_binding_hint(
        &mut self,
        var_name: &str,
        scrutinee: &Expr,
        body: &Block,
    ) -> Option<TypeId> {
        let ExprKind::Call { callee, .. } = &scrutinee.kind else {
            return None;
        };
        let ExprKind::Path { segs, args: __pa } = &callee.kind else {
            return None;
        };
        let ty_args = __pa.ty_args();
        if segs.len() != 2 || !ty_args.is_empty() {
            return None;
        }
        let shints = self
            .sema
            .subst_stack
            .last()
            .and_then(|s| s.trait_bound_args.get(&segs[0]))
            .cloned()?;
        fn collect_var_calls<'a>(e: &'a Expr, var: &str, out: &mut Vec<(&'a str, &'a [Expr])>) {
            match &e.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr {
                        receiver,
                        method,
                        args,
                        ..
                    } = __mc.as_ref();
                    if is_var_path(receiver, var) {
                        out.push((method.as_str(), args.as_slice()));
                    }
                    collect_var_calls(receiver, var, out);
                    for a in args {
                        collect_var_calls(a, var, out);
                    }
                }
                ExprKind::Call { callee, args } => {
                    collect_var_calls(callee, var, out);
                    for a in args {
                        collect_var_calls(a, var, out);
                    }
                }
                ExprKind::Try(inner)
                | ExprKind::Unary { expr: inner, .. }
                | ExprKind::Cast { expr: inner, .. }
                | ExprKind::Field { base: inner, .. } => collect_var_calls(inner, var, out),
                ExprKind::Binary { lhs, rhs, .. }
                | ExprKind::Assign { lhs, rhs }
                | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                    collect_var_calls(lhs, var, out);
                    collect_var_calls(rhs, var, out);
                }
                ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                    collect_var_calls_blk(block, var, out);
                }
                ExprKind::If {
                    cond,
                    then_blk,
                    else_expr,
                } => {
                    collect_var_calls(cond, var, out);
                    collect_var_calls_blk(then_blk, var, out);
                    if let Some(ee) = else_expr {
                        collect_var_calls(ee, var, out);
                    }
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr {
                        scrutinee,
                        then_blk,
                        else_expr,
                        ..
                    } = __il.as_ref();
                    collect_var_calls(scrutinee, var, out);
                    collect_var_calls_blk(then_blk, var, out);
                    if let Some(ee) = else_expr {
                        collect_var_calls(ee, var, out);
                    }
                }
                ExprKind::Return { value: Some(v) } => collect_var_calls(v, var, out),
                _ => {}
            }
        }
        fn collect_var_calls_blk<'a>(
            blk: &'a Block,
            var: &str,
            out: &mut Vec<(&'a str, &'a [Expr])>,
        ) {
            for st in &blk.stmts {
                match &st.kind {
                    StmtKind::Expr { expr, .. } => collect_var_calls(expr, var, out),
                    StmtKind::Let(__ls)
                        if let LetStmt {
                            init: Some(ie),
                            else_blk,
                            ..
                        } = __ls.as_ref() =>
                    {
                        collect_var_calls(ie, var, out);
                        if let Some(eb) = else_blk {
                            collect_var_calls_blk(eb, var, out);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(t) = &blk.tail {
                collect_var_calls(t, var, out);
            }
        }
        let mut calls = Vec::new();
        collect_var_calls_blk(body, var_name, &mut calls);
        if calls.is_empty() {
            return None;
        }
        let fn_name = &segs[1];
        for (btid, bargs) in shints {
            let (tr_mod, tr_gens, fdecl) = {
                let tr = &self.sema.traits[btid.0 as usize];
                let Some(fdecl) = tr.decl.items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == *fn_name && !f.generics.is_empty() => {
                        Some(f.clone())
                    }
                    _ => None,
                }) else {
                    continue;
                };
                (tr.mod_id, tr.decl.generics.clone(), fdecl)
            };
            let Some(ret_te) = &fdecl.ret else {
                continue;
            };
            let TypeExprKind::Path { args: rargs, .. } = &ret_te.kind else {
                continue;
            };
            let Some(GenericArg::Type(inner_te)) = rargs.first() else {
                continue;
            };
            let TypeExprKind::Ref { inner: dt_te, .. } = &inner_te.kind else {
                continue;
            };
            let TypeExprKind::DynTrait(__dt) = &dt_te.kind else {
                continue;
            };
            let DynTraitTypeExpr {
                path: dt_path,
                args: dt_args,
                ..
            } = __dt.as_ref();
            let Some(dt_tid) = self.sema.resolve_trait_path(dt_path, tr_mod) else {
                continue;
            };
            let (dt_mod, dt_gens, dt_items) = {
                let dtr = &self.sema.traits[dt_tid.0 as usize];
                (
                    dtr.mod_id,
                    dtr.decl.generics.clone(),
                    dtr.decl.items.clone(),
                )
            };
            let mut inf_t = BTreeMap::new();
            let mut inf_c = BTreeMap::new();
            let mut bi = 0usize;
            for gp in &tr_gens {
                if let GenericParam::Type(__tp) = gp
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                {
                    if let Some(&bt) = bargs.get(bi) {
                        inf_t.insert(name.clone(), bt);
                    }
                    bi += 1;
                }
            }
            for (mname, margs) in &calls {
                let Some(dm) = dt_items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == *mname && f.params.len() == margs.len() + 1 => {
                        Some(f)
                    }
                    _ => None,
                }) else {
                    continue;
                };
                let mut dt_inf_t = BTreeMap::new();
                let mut dt_inf_c = BTreeMap::new();
                for (p, ma) in dm.params.iter().skip(1).zip(margs.iter()) {
                    let arg_ty = self.quick_infer_expr_ty(ma).or_else(|| {
                        // Local untyped `let mut vec = Vec::new()/Vec::with_capacity(...)`
                        // passed by `&mut vec` to a packed decoder method -> `&mut Vec<T>`.
                        let (is_ref, is_mut, inner_ma) = match &ma.kind {
                            ExprKind::Unary {
                                op: UnaryOp::AddrOf,
                                expr,
                            } => (true, false, expr.as_ref()),
                            ExprKind::Unary {
                                op: UnaryOp::AddrOfMut,
                                expr,
                            } => (true, true, expr.as_ref()),
                            _ => (false, false, ma),
                        };
                        let ExprKind::Path { segs: vsegs, .. } = &inner_ma.kind else {
                            return None;
                        };
                        if vsegs.len() != 1 {
                            return None;
                        }
                        let vname = &vsegs[0];
                        let is_local_vec = body.stmts.iter().any(|st| {
                            matches!(
                                &st.kind,
                                StmtKind::Let(__ls) if matches!(__ls.as_ref(), LetStmt {
                                    pat: Pat { kind: PatKind::Ident { name, .. }, .. },
                                    ty: None,
                                    init: Some(Expr { kind: ExprKind::Call { callee, .. }, .. }),
                                    ..
                                } if name == vname
                                    && matches!(
                                        &callee.kind,
                                        ExprKind::Path { segs, args: __pa }
                                            if __pa.parent_ty_args().is_empty()
                                                && __pa.ty_args().is_empty()
                                                && segs.len() >= 2
                                                && segs[segs.len() - 2] == "Vec"
                                                && matches!(segs.last().map(String::as_str), Some("new" | "with_capacity"))
                                    )))
                        });
                        if !is_local_vec {
                            return None;
                        }
                        let elem_ty = *bargs.first()?;
                        if self.sema.types.is_unsized(elem_ty) {
                            return None;
                        }
                        let vgid = self.sema.core_vec_gid()?;
                        let vty = self
                            .sema
                            .instantiate_generic_type_mono(vgid, vec![MonoArg::Type(elem_ty)], ma.span)
                            .ok()?;
                        Some(if is_ref {
                            self.sema.types.intern_ref(is_mut, vty)
                        } else {
                            vty
                        })
                    });
                    if let FnParam::Typed { ty: pte, .. } = p
                        && let Some(at) = arg_ty
                    {
                        self.sema.unify_type_expr(
                            pte,
                            at,
                            &dt_gens,
                            &mut dt_inf_t,
                            &mut dt_inf_c,
                            dt_mod,
                            None,
                        );
                    }
                }
                for (dt_gp, dt_ga) in dt_gens.iter().zip(dt_args.iter()) {
                    if let (GenericParam::Type(__tp), GenericArg::Type(ga_te)) = (dt_gp, dt_ga)
                        && let TypeGenericParam { name: dname, .. } = __tp.as_ref()
                        && let Some(&bound_ty) = dt_inf_t.get(dname)
                    {
                        self.sema.unify_type_expr(
                            ga_te,
                            bound_ty,
                            &fdecl.generics,
                            &mut inf_t,
                            &mut inf_c,
                            tr_mod,
                            None,
                        );
                    }
                }
            }
            if let Some(resolved_inner) =
                self.try_resolve_under(inner_te, tr_mod, None, None, &inf_t, &inf_c)
            {
                return Some(resolved_inner);
            }
        }
        None
    }

    pub(in super::super) fn extract_scrutinee_unwrapped_gid(
        &mut self,
        scrutinee: &Expr,
    ) -> Option<GenericTypeId> {
        let mut cur = scrutinee;
        loop {
            match &cur.kind {
                ExprKind::Try(inner) => cur = inner.as_ref(),
                ExprKind::Block { block, .. }
                    if block.stmts.is_empty()
                        && let Some(t) = block.tail.as_deref() =>
                {
                    cur = t;
                }
                _ => break,
            }
        }
        let ExprKind::MethodCall(__mc) = &cur.kind else {
            return None;
        };
        let MethodCallExpr {
            receiver, method, ..
        } = __mc.as_ref();
        let raw_rty = self.quick_infer_expr_ty(receiver)?;
        let rty = self.sema.types.deref_inner(raw_rty).unwrap_or(raw_rty);
        let (_, _, fdecl, _, imp_mod, _) = self
            .sema
            .find_generic_impl_method(rty, method)
            .or_else(|| self.sema.find_trait_impl_method(rty, method, None))?;
        let mut cur_te = fdecl.ret?;
        let mut cur_mod = imp_mod;
        for _ in 0..3 {
            let (exp_mod, exp_te) = self.expand_type_alias_for_unify(cur_mod, cur_te);
            let TypeExprKind::Path { segs, args } = &exp_te.kind else {
                return None;
            };
            let raw_g = self.sema.resolve_generic_type_path(segs, exp_mod)?;
            let gid = self.unwrap_generic_type_alias(raw_g);
            if Some(gid) == self.sema.core_result_gid() || Some(gid) == self.sema.core_option_gid()
            {
                let Some(GenericArg::Type(inner_te)) = args.first() else {
                    return None;
                };
                cur_te = inner_te.clone();
                cur_mod = exp_mod;
                continue;
            }
            return Some(gid);
        }
        None
    }
}
