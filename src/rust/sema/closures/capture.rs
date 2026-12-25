//! Closure capture scanning, field-capture analysis, and try-return patching.

use super::*;

impl<'a> BodyChecker<'a> {
    pub(super) fn record_capture(
        &self,
        name: &str,
        mode: u8,
        bound: &[BTreeSet<String>],
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
    ) {
        if bound.iter().rev().any(|s| s.contains(name)) {
            return;
        }
        if !self.has_capturable_var(name) {
            return;
        }
        if let Some(&idx) = indices.get(name) {
            if mode > out[idx].1 {
                out[idx].1 = mode;
            }
        } else {
            let idx = out.len();
            out.push((String::from(name), mode));
            indices.insert(String::from(name), idx);
        }
    }

    pub(super) fn field_chain_ty(&self, var: &str, fields: &[String]) -> Option<TypeId> {
        let (mut ty, rest) = if let Some(vty) = self.capturable_var_ty(var) {
            (vty, fields)
        } else if let Some((first, tail)) = fields.split_first()
            && self.lookup_local(var).is_none()
            && let Some(fty) = self.capturable_field_ty(var, first)
        {
            (fty, tail)
        } else {
            return None;
        };
        for fname in rest {
            match self.sema.types.get(ty) {
                TypeKind::Struct(st) => {
                    let fi = st.fields.iter().find(|f| f.name == *fname)?;
                    ty = fi.ty;
                }
                TypeKind::Tuple(tt) => {
                    let idx: usize = fname.parse().ok()?;
                    ty = *tt.elems.get(idx)?;
                }
                _ => return None,
            }
        }
        Some(ty)
    }

    pub(super) fn record_field_mode(
        bound: &[BTreeSet<String>],
        var: &str,
        field: &str,
        mode: u8,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        if bound.iter().any(|s| s.contains(var)) {
            return;
        }
        field_modes
            .entry((String::from(var), String::from(field)))
            .and_modify(|m| {
                if mode > *m {
                    *m = mode;
                }
            })
            .or_insert(mode);
    }

    pub(super) fn record_move_expr_capture(
        &mut self,
        expr: &Expr,
        bound: &[BTreeSet<String>],
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        if let Some(vname) = bare_ident_expr(expr) {
            self.record_capture(vname, 2, bound, out, indices);
        } else if let Some((vname, chain)) = field_chain_expr(expr)
            && !bound.iter().any(|s| s.contains(vname))
            && let Some(leaf_ty) = self.field_chain_ty(vname, &chain)
            && self.sema.type_is_non_copy_for_capture(leaf_ty)
        {
            self.record_capture(vname, 2, bound, out, indices);
            Self::record_field_mode(bound, vname, &chain[0], 2, field_modes);
        }
    }

    pub(super) fn record_mut_place_capture(
        &self,
        expr: &Expr,
        bound: &[BTreeSet<String>],
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        if let Some(root) = root_place_ident(expr) {
            self.record_capture(root, 1, bound, out, indices);
        }
        if let Some((vname, first_field)) = root_var_and_first_field(expr) {
            Self::record_field_mode(bound, vname, &first_field, 1, field_modes);
        }
    }

    pub(super) fn scan_block_captures(
        &mut self,
        blk: &Block,
        bound: &mut Vec<BTreeSet<String>>,
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        bound.push(BTreeSet::new());
        for st in &blk.stmts {
            match &st.kind {
                StmtKind::Let(__ls) => {
                    let LetStmt {
                        pat,
                        init,
                        else_blk,
                        ..
                    } = __ls.as_ref();
                    if let Some(ie) = init {
                        if self.pat_moves_non_copy(pat, ie) {
                            self.record_move_expr_capture(ie, bound, out, indices, field_modes);
                        }
                        self.scan_expr_captures(ie, bound, out, indices, field_modes);
                    }
                    if let Some(eb) = else_blk {
                        self.scan_block_captures(eb, bound, out, indices, field_modes);
                    }
                    collect_pat_bindings(pat, bound.last_mut().unwrap());
                }
                StmtKind::Expr { expr, .. } => {
                    self.scan_expr_captures(expr, bound, out, indices, field_modes);
                }
            }
        }
        if let Some(tail) = &blk.tail {
            self.scan_value_expr_captures(tail, bound, out, indices, field_modes);
        }
        bound.pop();
    }

    pub(crate) fn scan_value_expr_captures(
        &mut self,
        expr: &Expr,
        bound: &mut Vec<BTreeSet<String>>,
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        self.record_move_expr_capture(expr, bound, out, indices, field_modes);
        self.scan_expr_captures(expr, bound, out, indices, field_modes);
    }

    pub(super) fn method_takes_self_by_val(&mut self, ty: TypeId, method: &str) -> bool {
        fn param_is_val_self(p: &FnParam) -> bool {
            match p {
                FnParam::SelfParam { is_ref, .. } => !*is_ref,
                FnParam::Typed { pat, ty, .. } => {
                    matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                        && !matches!(ty.kind, TypeExprKind::Ref { .. })
                }
            }
        }
        fn param_is_typed_val_self(p: &FnParam) -> bool {
            matches!(
                p,
                FnParam::Typed { pat, ty, .. }
                    if matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
                        && !matches!(ty.kind, TypeExprKind::Ref { .. })
            )
        }
        if matches!(self.sema.types.get(ty), TypeKind::Ref { .. }) {
            return false;
        }
        if let Some(fid) = self.sema.get_inherent_method(ty, method) {
            return matches!(
                self.sema.fn_sigs[fid.0 as usize].self_param,
                Some((false, _))
            );
        }
        if let Some((_, _, fdecl, _, _)) = self.sema.find_generic_impl_method(ty, method) {
            return fdecl.params.first().is_some_and(param_is_val_self);
        }
        if matches!(self.sema.types.get(ty), TypeKind::Array { .. })
            && matches!(method, "into_iter" | "map")
        {
            return true;
        }
        // Inherent methods along the Deref / unsizing chain beat trait methods on `ty`.
        // Only `Box<T>` can move out of its inner value via plain `self`; arbitrary-self
        // receivers (`self: Box<Self>`, `self: Arc<Self>`) consume the outer smart pointer.
        let mut cur = ty;
        let mut via_box_only = true;
        for _ in 0..5 {
            let next = if let Some(box_in) = self.sema.box_inner_ty(cur) {
                Some(box_in)
            } else if let Some(rc_in) = self.sema.rc_inner_ty(cur) {
                via_box_only = false;
                Some(rc_in)
            } else if let Some(elem) = self.sema.vec_elem_ty(cur) {
                via_box_only = false;
                Some(self.sema.types.intern_slice(elem))
            } else if let TypeKind::Array { elem, .. } = self.sema.types.get(cur).clone() {
                via_box_only = false;
                Some(self.sema.types.intern_slice(elem))
            } else if self.sema.is_string_ty(cur) {
                via_box_only = false;
                Some(TY_STR)
            } else if let Some(dtid) = self.sema.core_trait_id("ops", "Deref")
                && let Some(target) = self.sema.resolve_assoc_type(cur, Some(dtid), "Target")
                && target != cur
            {
                via_box_only = false;
                Some(target)
            } else {
                None
            };
            let Some(mut dty) = next else {
                break;
            };
            while let TypeKind::Ref { inner, .. } = self.sema.types.get(dty).clone() {
                via_box_only = false;
                dty = inner;
            }
            if let Some(fid) = self.sema.get_inherent_method(dty, method) {
                let sig = &self.sema.fn_sigs[fid.0 as usize];
                if sig.self_param.is_none() && sig.params.first() == Some(&ty) {
                    return true;
                }
                return via_box_only && matches!(sig.self_param, Some((false, _)));
            }
            if let Some((_, _, fdecl, _, _)) = self.sema.find_generic_impl_method(dty, method) {
                let first = fdecl.params.first();
                if first.is_some_and(param_is_typed_val_self) {
                    return true;
                }
                return via_box_only && first.is_some_and(param_is_val_self);
            }
            if let TypeKind::DynTrait(dt) = self.sema.types.get(dty).clone()
                && let Some(tr) = self.sema.traits.get(dt.trait_id)
                && let Some(f) = tr.decl.items.iter().find_map(|it| match it {
                    TraitItem::Fn(f) if f.name == method => Some(f),
                    _ => None,
                })
            {
                let first = f.params.first();
                if first.is_some_and(param_is_typed_val_self) {
                    return true;
                }
                return via_box_only && first.is_some_and(param_is_val_self);
            }
            if matches!(self.sema.types.get(dty), TypeKind::Slice(_) | TypeKind::Str) {
                let sub = if matches!(self.sema.types.get(dty), TypeKind::Str) {
                    "str"
                } else {
                    "slice"
                };
                let is_builtin = (!method.starts_with("from_")
                    && self
                        .sema
                        .core_mod_id
                        .and_then(|cm| self.sema.modules[cm].submodules.get(sub).copied())
                        .is_some_and(|sm| {
                            self.sema.modules[sm].fns.contains_key(method)
                                || self.sema.modules[sm].generic_fns.contains_key(method)
                        }))
                    || matches!(
                        method,
                        "len"
                            | "is_empty"
                            | "as_ptr"
                            | "as_mut_ptr"
                            | "as_bytes"
                            | "as_bytes_mut"
                            | "to_vec"
                            | "to_string"
                            | "to_owned"
                            | "join"
                            | "repeat"
                            | "concat"
                    );
                if is_builtin {
                    return false;
                }
            }
            cur = dty;
        }
        if method == "into" {
            return true;
        }
        if let Some((_, _, fdecl, _, _)) =
            self.sema
                .find_trait_impl_method_ex(ty, method, None, &[], true)
        {
            return fdecl.params.first().is_some_and(param_is_val_self);
        }
        if let Some(box_in) = self.sema.box_inner_ty(ty)
            && !matches!(self.sema.types.get(box_in), TypeKind::Ref { .. })
            && let Some((_, _, fdecl, _, _)) =
                self.sema
                    .find_trait_impl_method_ex(box_in, method, None, &[], false)
        {
            return fdecl.params.first().is_some_and(param_is_val_self);
        }
        false
    }

    pub(super) fn scan_expr_captures(
        &mut self,
        expr: &Expr,
        bound: &mut Vec<BTreeSet<String>>,
        out: &mut Vec<(String, u8)>,
        indices: &mut BTreeMap<String, usize>,
        field_modes: &mut BTreeMap<(String, String), u8>,
    ) {
        match &expr.kind {
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                if segs.len() == 1 && parent_ty_args.is_empty() && ty_args.is_empty() {
                    self.record_capture(&segs[0], 0, bound, out, indices);
                }
            }
            ExprKind::QualifiedPath(_) => {}
            ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
                self.scan_block_captures(block, bound, out, indices, field_modes);
            }
            // The parser writes it as a `?` here.
            ExprKind::Yeet(_) => {}
            ExprKind::TryBlock(__tb) => {
                let TryBlockExpr { body: block, .. } = __tb.as_ref();
                self.scan_block_captures(block, bound, out, indices, field_modes);
            }
            ExprKind::ConstBlock(_) => {}
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                bound.push(BTreeSet::new());
                self.scan_expr_captures(cond, bound, out, indices, field_modes);
                self.scan_block_captures(then_blk, bound, out, indices, field_modes);
                bound.pop();
                if let Some(ee) = else_expr {
                    self.scan_expr_captures(ee, bound, out, indices, field_modes);
                }
            }
            ExprKind::IfLet(__il) => {
                let IfLetExpr {
                    pat,
                    scrutinee,
                    then_blk,
                    else_expr,
                } = __il.as_ref();
                if self.pat_moves_non_copy(pat, scrutinee) {
                    self.record_move_expr_capture(scrutinee, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                bound.push(BTreeSet::new());
                collect_pat_bindings(pat, bound.last_mut().unwrap());
                self.scan_block_captures(then_blk, bound, out, indices, field_modes);
                bound.pop();
                if let Some(ee) = else_expr {
                    self.scan_expr_captures(ee, bound, out, indices, field_modes);
                }
            }
            ExprKind::Let { pat, scrutinee } => {
                if self.pat_moves_non_copy(pat, scrutinee) {
                    self.record_move_expr_capture(scrutinee, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                if let Some(top) = bound.last_mut() {
                    collect_pat_bindings(pat, top);
                }
            }
            ExprKind::While(__wh) => {
                let WhileExpr { cond, body, .. } = __wh.as_ref();
                bound.push(BTreeSet::new());
                self.scan_expr_captures(cond, bound, out, indices, field_modes);
                self.scan_block_captures(body, bound, out, indices, field_modes);
                bound.pop();
            }
            ExprKind::WhileLet(__wl) => {
                let WhileLetExpr {
                    pat,
                    scrutinee,
                    body,
                    ..
                } = __wl.as_ref();
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                bound.push(BTreeSet::new());
                collect_pat_bindings(pat, bound.last_mut().unwrap());
                self.scan_block_captures(body, bound, out, indices, field_modes);
                bound.pop();
            }
            ExprKind::For(__fe) => {
                let ForExpr {
                    pat, iter, body, ..
                } = __fe.as_ref();
                self.record_move_expr_capture(iter, bound, out, indices, field_modes);
                self.scan_expr_captures(iter, bound, out, indices, field_modes);
                bound.push(BTreeSet::new());
                collect_pat_bindings(pat, bound.last_mut().unwrap());
                self.scan_block_captures(body, bound, out, indices, field_modes);
                bound.pop();
            }
            ExprKind::Match { scrutinee, arms } => {
                if arms
                    .iter()
                    .any(|a| self.pat_moves_non_copy(&a.pat, scrutinee))
                {
                    self.record_move_expr_capture(scrutinee, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(scrutinee, bound, out, indices, field_modes);
                for arm in arms {
                    bound.push(BTreeSet::new());
                    collect_pat_bindings(&arm.pat, bound.last_mut().unwrap());
                    if let Some(g) = &arm.guard {
                        self.scan_expr_captures(g, bound, out, indices, field_modes);
                    }
                    self.scan_value_expr_captures(&arm.body, bound, out, indices, field_modes);
                    bound.pop();
                }
            }
            ExprKind::Break { value, .. } | ExprKind::Return { value } => {
                if let Some(v) = value {
                    self.record_move_expr_capture(v, bound, out, indices, field_modes);
                    self.scan_expr_captures(v, bound, out, indices, field_modes);
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                if *op == UnaryOp::AddrOfMut {
                    self.record_mut_place_capture(inner, bound, out, indices, field_modes);
                }
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.scan_expr_captures(lhs, bound, out, indices, field_modes);
                self.scan_expr_captures(rhs, bound, out, indices, field_modes);
            }
            ExprKind::Assign { lhs, rhs } | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                self.record_mut_place_capture(lhs, bound, out, indices, field_modes);
                self.record_move_expr_capture(rhs, bound, out, indices, field_modes);
                self.scan_expr_captures(lhs, bound, out, indices, field_modes);
                self.scan_expr_captures(rhs, bound, out, indices, field_modes);
            }
            ExprKind::Cast { expr: inner, .. } => {
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Field { base: inner, field } => {
                if matches!(field, FieldName::Named(n) if n == "await") {
                    self.record_move_expr_capture(inner, bound, out, indices, field_modes);
                } else if let Some(fname) = field_name_key(field)
                    && let Some(vname) = bare_ident_expr(inner)
                    && !bound.iter().any(|s| s.contains(vname))
                    && (self.has_capturable_var(vname)
                        || (self.lookup_local(vname).is_none()
                            && self.has_capturable_field(vname, &fname)))
                {
                    Self::record_field_mode(bound, vname, &fname, 0, field_modes);
                }
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Try(inner) => {
                self.record_move_expr_capture(inner, bound, out, indices, field_modes);
                self.scan_expr_captures(inner, bound, out, indices, field_modes);
            }
            ExprKind::Call { callee, args } => {
                if let Some(root) = root_place_ident(callee)
                    && let Some(cty) = self.capturable_var_ty(root)
                    && let Some(ci) = self.sema.closures.get(&cty)
                {
                    let mode = if ci.consumes_env { 2 } else { 1 };
                    self.record_capture(root, mode, bound, out, indices);
                } else if let Some((vname, chain)) = field_chain_expr(callee)
                    && !bound.iter().any(|s| s.contains(vname))
                    && let Some(cty) = self.field_chain_ty(vname, &chain)
                    && let Some(ci) = self.sema.closures.get(&cty)
                {
                    let mode = if ci.consumes_env { 2 } else { 1 };
                    self.record_capture(vname, mode, bound, out, indices);
                    Self::record_field_mode(bound, vname, &chain[0], mode, field_modes);
                }
                self.scan_expr_captures(callee, bound, out, indices, field_modes);
                for a in args {
                    self.record_move_expr_capture(a, bound, out, indices, field_modes);
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    args,
                    ..
                } = __mc.as_ref();
                if let Some(vname) = bare_ident_expr(receiver)
                    && let Some(rty) = self.capturable_var_ty(vname)
                    && self.method_takes_self_by_val(rty, method)
                {
                    self.record_capture(vname, 2, bound, out, indices);
                } else if let Some((vname, chain)) = field_chain_expr(receiver)
                    && !bound.iter().any(|s| s.contains(vname))
                    && let Some(rty) = self.field_chain_ty(vname, &chain)
                    && self.method_takes_self_by_val(rty, method)
                    && self.sema.type_is_non_copy_for_capture(rty)
                {
                    self.record_capture(vname, 2, bound, out, indices);
                    Self::record_field_mode(bound, vname, &chain[0], 2, field_modes);
                } else if let Some(root) = root_place_ident(receiver)
                    && self.is_capturable_var_mut(root)
                {
                    self.record_mut_place_capture(receiver, bound, out, indices, field_modes);
                } else if let Some((vname, first_field)) = root_var_and_first_field(receiver)
                    && self.lookup_local(vname).is_none()
                    && self.is_capturable_field_mut(vname, &first_field)
                {
                    Self::record_field_mode(bound, vname, &first_field, 1, field_modes);
                }
                self.scan_expr_captures(receiver, bound, out, indices, field_modes);
                for a in args {
                    self.record_move_expr_capture(a, bound, out, indices, field_modes);
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::Index { base, index } => {
                self.scan_expr_captures(base, bound, out, indices, field_modes);
                self.scan_expr_captures(index, bound, out, indices, field_modes);
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => {
                for e in es {
                    self.record_move_expr_capture(e, bound, out, indices, field_modes);
                    self.scan_expr_captures(e, bound, out, indices, field_modes);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.scan_expr_captures(value, bound, out, indices, field_modes);
                self.scan_expr_captures(count, bound, out, indices, field_modes);
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { fields, base, .. } = __sl.as_ref();
                for (_, fe) in fields {
                    self.record_move_expr_capture(fe, bound, out, indices, field_modes);
                    self.scan_expr_captures(fe, bound, out, indices, field_modes);
                }
                if let Some(b) = base {
                    self.scan_expr_captures(b, bound, out, indices, field_modes);
                }
            }
            ExprKind::Range { start, end, .. } => {
                if let Some(s) = start {
                    self.scan_expr_captures(s, bound, out, indices, field_modes);
                }
                if let Some(e) = end {
                    self.scan_expr_captures(e, bound, out, indices, field_modes);
                }
            }
            ExprKind::FormatPrint(__fp) => {
                let FormatPrintExpr { args, .. } = __fp.as_ref();
                for a in args {
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::Panic(__pe) => {
                let PanicExpr { args, .. } = __pe.as_ref();
                for a in args {
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::FormatWrite(__fw) => {
                let FormatWriteExpr { target, args, .. } = __fw.as_ref();
                if let Some(root) = root_place_ident(target)
                    && self.is_capturable_var_mut(root)
                {
                    self.record_mut_place_capture(target, bound, out, indices, field_modes);
                } else if let Some((vname, first_field)) = root_var_and_first_field(target)
                    && self.lookup_local(vname).is_none()
                    && self.is_capturable_field_mut(vname, &first_field)
                {
                    Self::record_field_mode(bound, vname, &first_field, 1, field_modes);
                }
                self.scan_expr_captures(target, bound, out, indices, field_modes);
                for a in args {
                    self.scan_expr_captures(a, bound, out, indices, field_modes);
                }
            }
            ExprKind::AssertEq(__aq) => {
                let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
                self.scan_expr_captures(lhs, bound, out, indices, field_modes);
                self.scan_expr_captures(rhs, bound, out, indices, field_modes);
            }
            ExprKind::Closure {
                is_move: inner_move,
                params: cparams,
                body: cbody,
                ..
            } => {
                bound.push(BTreeSet::new());
                for cp in cparams {
                    collect_pat_bindings(&cp.pat, bound.last_mut().unwrap());
                }
                if *inner_move {
                    let mut inner_out = Vec::new();
                    let mut inner_idx = BTreeMap::new();
                    let mut inner_fmodes = BTreeMap::new();
                    self.scan_value_expr_captures(
                        cbody,
                        bound,
                        &mut inner_out,
                        &mut inner_idx,
                        &mut inner_fmodes,
                    );
                    for (vname, _) in inner_out {
                        self.record_capture(&vname, 2, bound, out, indices);
                    }
                    for ((vname, fname), _) in inner_fmodes {
                        Self::record_field_mode(bound, &vname, &fname, 2, field_modes);
                    }
                } else {
                    self.scan_value_expr_captures(cbody, bound, out, indices, field_modes);
                }
                bound.pop();
            }
            ExprKind::Async(__ae) => {
                let AsyncExpr {
                    is_move: inner_move,
                    body: ablk,
                    ..
                } = __ae.as_ref();
                let ablk_expr = Expr {
                    kind: ExprKind::Block {
                        label: None,
                        is_unsafe: false,
                        block: Box::new(ablk.clone()),
                    },
                    span: ablk.span,
                };
                if *inner_move {
                    let mut inner_out = Vec::new();
                    let mut inner_idx = BTreeMap::new();
                    let mut inner_fmodes = BTreeMap::new();
                    self.scan_value_expr_captures(
                        &ablk_expr,
                        bound,
                        &mut inner_out,
                        &mut inner_idx,
                        &mut inner_fmodes,
                    );
                    for (vname, _) in inner_out {
                        self.record_capture(&vname, 2, bound, out, indices);
                    }
                    for ((vname, fname), _) in inner_fmodes {
                        Self::record_field_mode(bound, &vname, &fname, 2, field_modes);
                    }
                } else {
                    self.scan_value_expr_captures(&ablk_expr, bound, out, indices, field_modes);
                }
            }
            ExprKind::InlineAsm(__ia) => {
                let InlineAsmExpr { operands, .. } = __ia.as_ref();
                for op in operands {
                    match &op.kind {
                        AsmOperandKind::In { expr, .. } | AsmOperandKind::Const(expr) => {
                            self.scan_value_expr_captures(expr, bound, out, indices, field_modes);
                        }
                        AsmOperandKind::Out { expr: Some(e), .. } => {
                            self.record_mut_place_capture(e, bound, out, indices, field_modes);
                            self.scan_expr_captures(e, bound, out, indices, field_modes);
                        }
                        AsmOperandKind::Out { expr: None, .. } => {}
                        AsmOperandKind::InOut {
                            in_expr,
                            out_expr,
                            is_split,
                            ..
                        } => {
                            if *is_split {
                                self.scan_value_expr_captures(
                                    in_expr,
                                    bound,
                                    out,
                                    indices,
                                    field_modes,
                                );
                                if let Some(oe) = out_expr {
                                    self.record_mut_place_capture(
                                        oe,
                                        bound,
                                        out,
                                        indices,
                                        field_modes,
                                    );
                                    self.scan_expr_captures(oe, bound, out, indices, field_modes);
                                }
                            } else {
                                self.record_mut_place_capture(
                                    in_expr,
                                    bound,
                                    out,
                                    indices,
                                    field_modes,
                                );
                                self.scan_expr_captures(in_expr, bound, out, indices, field_modes);
                            }
                        }
                        AsmOperandKind::Sym(_) => {}
                        AsmOperandKind::Label(blk) => {
                            let mut inner_bound = bound.clone();
                            self.scan_block_captures(
                                blk,
                                &mut inner_bound,
                                out,
                                indices,
                                field_modes,
                            );
                        }
                    }
                }
            }
            ExprKind::IntLit { .. }
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::ByteLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::ByteStrLit(_)
            | ExprKind::CStrLit(_)
            | ExprKind::OffsetOf { .. }
            | ExprKind::Continue { .. }
            | ExprKind::NakedAsm(_) => {}
        }
    }
}

pub(crate) fn field_name_key(field: &FieldName) -> Option<String> {
    match field {
        FieldName::Named(n) if n != "await" => Some(n.clone()),
        FieldName::Named(_) => None,
        FieldName::Index(i) => Some(i.to_string()),
    }
}

pub(super) fn field_chain_expr(expr: &Expr) -> Option<(&str, Vec<String>)> {
    let mut fields = Vec::new();
    let mut cur = expr;
    while let ExprKind::Field { base, field } = &cur.kind {
        let fname = field_name_key(field)?;
        fields.push(fname);
        cur = base;
    }
    if fields.is_empty() {
        return None;
    }
    let vname = bare_ident_expr(cur)?;
    fields.reverse();
    Some((vname, fields))
}

pub(super) fn root_var_and_first_field(expr: &Expr) -> Option<(&str, String)> {
    let mut cur = expr;
    loop {
        match &cur.kind {
            ExprKind::Field { base, field } => {
                if let Some(fname) = field_name_key(field)
                    && let Some(vname) = bare_ident_expr(base)
                {
                    return Some((vname, fname));
                }
                cur = base;
            }
            ExprKind::Index { base, .. } => cur = base,
            ExprKind::Unary {
                op: UnaryOp::Deref,
                expr: inner,
            } => cur = inner,
            _ => return None,
        }
    }
}

pub(super) fn bare_ident_expr(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Path { segs, args: __pa }
            if segs.len() == 1 && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
        {
            Some(segs[0].as_str())
        }
        _ => None,
    }
}

impl<'a> BodyChecker<'a> {
    pub(super) fn pat_moves_non_copy(&mut self, pat: &Pat, scrutinee: &Expr) -> bool {
        if !pat_moves_value(pat) {
            return false;
        }
        let ExprKind::Path { segs, args: __pa } = &scrutinee.kind else {
            return true;
        };
        let parent_ty_args = __pa.parent_ty_args();
        let ty_args = __pa.ty_args();
        if segs.len() != 1 || !parent_ty_args.is_empty() || !ty_args.is_empty() {
            return true;
        }
        let Some((_, ty)) = self.lookup_local(&segs[0]) else {
            return true;
        };
        self.pat_moves_non_copy_ty(pat, ty)
    }

    pub(super) fn pat_moves_non_copy_ty(&mut self, pat: &Pat, ty: TypeId) -> bool {
        if !self.sema.type_is_non_copy_for_capture(ty) {
            return false;
        }
        if !matches!(pat.kind, PatKind::Ref { .. })
            && matches!(self.sema.types.get(ty), TypeKind::Ref { .. })
        {
            return false;
        }
        match &pat.kind {
            PatKind::Ident { by_ref, subpat, .. } => {
                !*by_ref
                    || subpat
                        .as_deref()
                        .is_some_and(|sp| self.pat_moves_non_copy_ty(sp, ty))
            }
            PatKind::TupleStruct(__ts) => {
                let TupleStructPat {
                    path,
                    elems,
                    rest_pos,
                    ..
                } = __ts.as_ref();
                match self.sema.types.get(ty).clone() {
                    TypeKind::Enum(et) => {
                        if let Some(vname) = path.last()
                            && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                        {
                            let nf = v.fields.len();
                            return elems.iter().enumerate().any(|(i, p)| {
                                let fi = match rest_pos {
                                    Some(rp) if i >= *rp => nf.saturating_sub(elems.len() - i),
                                    _ => i,
                                };
                                v.fields.get(fi).map_or_else(
                                    || pat_moves_value(p),
                                    |f| self.pat_moves_non_copy_ty(p, f.ty),
                                )
                            });
                        }
                    }
                    TypeKind::Struct(st) => {
                        let nf = st.fields.len();
                        return elems.iter().enumerate().any(|(i, p)| {
                            let fi = match rest_pos {
                                Some(rp) if i >= *rp => nf.saturating_sub(elems.len() - i),
                                _ => i,
                            };
                            st.fields.get(fi).map_or_else(
                                || pat_moves_value(p),
                                |f| self.pat_moves_non_copy_ty(p, f.ty),
                            )
                        });
                    }
                    _ => {}
                }
                elems.iter().any(pat_moves_value)
            }
            PatKind::Tuple { elems, rest_pos } => {
                if let TypeKind::Tuple(tt) = self.sema.types.get(ty).clone() {
                    let nf = tt.elems.len();
                    return elems.iter().enumerate().any(|(i, p)| {
                        let fi = match rest_pos {
                            Some(rp) if i >= *rp as usize => nf.saturating_sub(elems.len() - i),
                            _ => i,
                        };
                        tt.elems.get(fi).map_or_else(
                            || pat_moves_value(p),
                            |&ety| self.pat_moves_non_copy_ty(p, ety),
                        )
                    });
                }
                elems.iter().any(pat_moves_value)
            }
            PatKind::Struct(__sp) => {
                let StructPat { path, fields, .. } = __sp.as_ref();
                match self.sema.types.get(ty).clone() {
                    TypeKind::Struct(st) => {
                        return fields.iter().any(|fp| {
                            st.fields.iter().find(|f| f.name == fp.name).map_or_else(
                                || pat_moves_value(&fp.pat),
                                |f| self.pat_moves_non_copy_ty(&fp.pat, f.ty),
                            )
                        });
                    }
                    TypeKind::Enum(et) => {
                        if let Some(vname) = path.last()
                            && let Some(v) = et.variants.iter().find(|v| v.name == *vname)
                        {
                            return fields.iter().any(|fp| {
                                v.fields.iter().find(|f| f.name == fp.name).map_or_else(
                                    || pat_moves_value(&fp.pat),
                                    |f| self.pat_moves_non_copy_ty(&fp.pat, f.ty),
                                )
                            });
                        }
                    }
                    _ => {}
                }
                fields.iter().any(|fp| pat_moves_value(&fp.pat))
            }
            PatKind::Or(alts) => alts.iter().any(|a| self.pat_moves_non_copy_ty(a, ty)),
            PatKind::Slice(__sl) => {
                let SlicePat {
                    prefix,
                    rest,
                    suffix,
                    ..
                } = __sl.as_ref();
                if let TypeKind::Array { elem, .. } | TypeKind::Slice(elem) =
                    *self.sema.types.get(ty)
                {
                    return prefix.iter().any(|p| self.pat_moves_non_copy_ty(p, elem))
                        || (rest.as_ref().is_some_and(|r| r.is_some())
                            && self.sema.type_is_non_copy_for_capture(elem))
                        || suffix.iter().any(|p| self.pat_moves_non_copy_ty(p, elem));
                }
                pat_moves_value(pat)
            }
            PatKind::Ref { .. }
            | PatKind::Wildcard
            | PatKind::Lit(_)
            | PatKind::Range { .. }
            | PatKind::Path(..)
            | PatKind::QualifiedPath(_) => false,
        }
    }
}

pub(super) fn pat_moves_value(pat: &Pat) -> bool {
    match &pat.kind {
        PatKind::Ident { by_ref, subpat, .. } => {
            !*by_ref || subpat.as_deref().is_some_and(pat_moves_value)
        }
        PatKind::Tuple { elems, .. } => elems.iter().any(pat_moves_value),
        PatKind::TupleStruct(__ts) => {
            let TupleStructPat { elems, .. } = __ts.as_ref();
            elems.iter().any(pat_moves_value)
        }
        PatKind::Struct(__sp) => {
            let StructPat { fields, .. } = __sp.as_ref();
            fields.iter().any(|fp| pat_moves_value(&fp.pat))
        }
        PatKind::Slice(__sl) => {
            let SlicePat {
                prefix,
                rest,
                suffix,
                ..
            } = __sl.as_ref();
            prefix.iter().any(pat_moves_value)
                || rest.as_ref().is_some_and(|r| r.is_some())
                || suffix.iter().any(pat_moves_value)
        }
        PatKind::Or(alts) => alts.iter().any(pat_moves_value),
        PatKind::Ref { .. }
        | PatKind::Wildcard
        | PatKind::Lit(_)
        | PatKind::Range { .. }
        | PatKind::Path(..)
        | PatKind::QualifiedPath(_) => false,
    }
}

pub(super) fn root_place_ident(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Path { segs, args: __pa }
            if segs.len() == 1 && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty() =>
        {
            Some(segs[0].as_str())
        }
        ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => root_place_ident(base),
        ExprKind::Unary {
            op: UnaryOp::Deref,
            expr: inner,
        } => root_place_ident(inner),
        _ => None,
    }
}

pub(super) fn is_hir_lvalue(expr: &HirExpr) -> bool {
    matches!(
        expr.kind,
        HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::Field { .. }
            | HirExprKind::UnionField { .. }
            | HirExprKind::Index { .. }
            | HirExprKind::Unary {
                op: UnaryOp::Deref,
                ..
            }
    )
}

pub(crate) fn collect_pat_bindings(pat: &Pat, out: &mut BTreeSet<String>) {
    match &pat.kind {
        PatKind::Ident { name, subpat, .. } => {
            out.insert(name.clone());
            if let Some(sp) = subpat {
                collect_pat_bindings(sp, out);
            }
        }
        PatKind::Tuple { elems, .. } => {
            for e in elems {
                collect_pat_bindings(e, out);
            }
        }
        PatKind::TupleStruct(__ts) => {
            let TupleStructPat { elems, .. } = __ts.as_ref();
            for e in elems {
                collect_pat_bindings(e, out);
            }
        }
        PatKind::Struct(__sp) => {
            let StructPat { fields, .. } = __sp.as_ref();
            for fp in fields {
                collect_pat_bindings(&fp.pat, out);
            }
        }
        PatKind::Slice(__sl) => {
            let SlicePat {
                prefix,
                rest,
                suffix,
                ..
            } = __sl.as_ref();
            for p in prefix {
                collect_pat_bindings(p, out);
            }
            if let Some(Some(rname)) = rest {
                out.insert(rname.clone());
            }
            for s in suffix {
                collect_pat_bindings(s, out);
            }
        }
        PatKind::Ref { inner, .. } => collect_pat_bindings(inner, out),
        PatKind::Or(alts) => {
            for a in alts {
                collect_pat_bindings(a, out);
            }
        }
        PatKind::Wildcard
        | PatKind::Lit(_)
        | PatKind::Range { .. }
        | PatKind::Path(..)
        | PatKind::QualifiedPath(_) => {}
    }
}

pub(crate) fn patch_provisional_try_block(block: &mut HirBlock, ret_ty: TypeId, types: &TypeTable) {
    for st in &mut block.stmts {
        match st {
            HirStmt::Let { init: Some(e), .. } => {
                patch_provisional_try_returns(e, ret_ty, types);
            }
            HirStmt::Expr { expr: e, .. } => {
                patch_provisional_try_returns(e, ret_ty, types);
            }
            HirStmt::Let { init: None, .. } | HirStmt::StorageDead { .. } | HirStmt::LetElse(_) => {
            }
        }
    }
    if let Some(t) = &mut block.tail {
        patch_provisional_try_returns(t, ret_ty, types);
    }
}

pub(super) fn patch_provisional_ret_val(v: &mut HirExpr, ret_ty: TypeId, types: &TypeTable) {
    if v.ty == ret_ty {
        return;
    }
    match &mut v.kind {
        HirExprKind::EnumInit(ei) => {
            let HirEnumInit {
                variant_idx,
                discriminant,
                fields,
            } = ei.as_mut();
            if let TypeKind::Enum(ret_et) = types.get(ret_ty) {
                if fields.is_empty()
                    && let Some((ni, nv)) = ret_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, var)| var.name == "None" && var.fields.is_empty())
                {
                    *variant_idx = ni;
                    *discriminant = nv.discriminant;
                    v.ty = ret_ty;
                } else if fields.len() == 1 {
                    let target_vname = match types.get(v.ty) {
                        TypeKind::Enum(orig_et) => orig_et
                            .variants
                            .get(*variant_idx)
                            .map(|ov| ov.name.as_str())
                            .unwrap_or("Err"),
                        _ => "Err",
                    };
                    if let Some((vi, vv)) = ret_et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, var)| var.name == target_vname && var.fields.len() == 1)
                    {
                        *variant_idx = vi;
                        *discriminant = vv.discriminant;
                        v.ty = ret_ty;
                    }
                }
            }
        }
        HirExprKind::Block { block, .. } => {
            if let Some(tail) = &mut block.tail
                && tail.ty == v.ty
            {
                patch_provisional_ret_val(tail, ret_ty, types);
                if tail.ty == ret_ty {
                    block.ty = ret_ty;
                    v.ty = ret_ty;
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn patch_provisional_try_returns(expr: &mut HirExpr, ret_ty: TypeId, types: &TypeTable) {
    match &mut expr.kind {
        HirExprKind::Return { value: Some(v) } => {
            patch_provisional_try_returns(v, ret_ty, types);
            patch_provisional_ret_val(v, ret_ty, types);
        }
        HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
            patch_provisional_try_block(block, ret_ty, types);
        }
        HirExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            patch_provisional_try_returns(cond, ret_ty, types);
            patch_provisional_try_block(then_blk, ret_ty, types);
            if let Some(ee) = else_expr {
                patch_provisional_try_returns(ee, ret_ty, types);
            }
        }
        HirExprKind::Match(m) => {
            patch_provisional_try_returns(&mut m.scrutinee, ret_ty, types);
            for a in &mut m.arms {
                if let Some(g) = &mut a.guard {
                    patch_provisional_try_returns(g, ret_ty, types);
                }
                patch_provisional_try_returns(&mut a.body, ret_ty, types);
            }
        }
        HirExprKind::Break { value: Some(e), .. }
        | HirExprKind::Unary { expr: e, .. }
        | HirExprKind::Cast { expr: e }
        | HirExprKind::UnsizeToDyn { expr: e, .. }
        | HirExprKind::DynUpcast { expr: e, .. }
        | HirExprKind::Transmute(e)
        | HirExprKind::UnionInit { value: e, .. }
        | HirExprKind::ArrayRepeat { value: e, .. }
        | HirExprKind::Field { base: e, .. }
        | HirExprKind::UnionField { base: e, .. }
        | HirExprKind::ArrayToSlice { array_ptr: e, .. }
        | HirExprKind::DropBoxDyn { ptr: e, .. }
        | HirExprKind::SliceLen(e)
        | HirExprKind::SlicePtr(e) => {
            patch_provisional_try_returns(e, ret_ty, types);
        }
        HirExprKind::Await(aw) => {
            patch_provisional_try_returns(&mut aw.into_fut, ret_ty, types);
        }
        HirExprKind::Binary { lhs, rhs, .. }
        | HirExprKind::Assign { lhs, rhs }
        | HirExprKind::CompoundAssign { lhs, rhs, .. }
        | HirExprKind::Index {
            base: lhs,
            index: rhs,
        }
        | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
        | HirExprKind::PtrWrite {
            dst: lhs, val: rhs, ..
        } => {
            patch_provisional_try_returns(lhs, ret_ty, types);
            patch_provisional_try_returns(rhs, ret_ty, types);
        }
        HirExprKind::AssertEq(ae) => {
            patch_provisional_try_returns(&mut ae.lhs, ret_ty, types);
            patch_provisional_try_returns(&mut ae.rhs, ret_ty, types);
        }
        HirExprKind::InlineAsm(asm) => {
            for op in &mut asm.operands {
                match op {
                    HirAsmOperand::In { expr, .. } => {
                        patch_provisional_try_returns(expr, ret_ty, types);
                    }
                    HirAsmOperand::Out { place: Some(p), .. } => {
                        patch_provisional_try_returns(p, ret_ty, types);
                    }
                    HirAsmOperand::Out { place: None, .. } => {}
                    HirAsmOperand::InOut {
                        in_expr, out_place, ..
                    } => {
                        patch_provisional_try_returns(in_expr, ret_ty, types);
                        if let Some(p) = out_place {
                            patch_provisional_try_returns(p, ret_ty, types);
                        }
                    }
                }
            }
            for blk in &mut asm.labels {
                patch_provisional_try_block(blk, ret_ty, types);
            }
        }
        HirExprKind::AtomicOp(ao) => {
            if let Some(p) = &mut ao.ptr {
                patch_provisional_try_returns(p, ret_ty, types);
            }
            if let Some(v) = &mut ao.val {
                patch_provisional_try_returns(v, ret_ty, types);
            }
            if let Some(v2) = &mut ao.val2 {
                patch_provisional_try_returns(v2, ret_ty, types);
            }
        }
        HirExprKind::BuiltinInt { lhs, rhs, .. } | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
            patch_provisional_try_returns(lhs, ret_ty, types);
            if let Some(r) = rhs {
                patch_provisional_try_returns(r, ret_ty, types);
            }
        }
        HirExprKind::Slice {
            base, start, end, ..
        } => {
            patch_provisional_try_returns(base, ret_ty, types);
            if let Some(s) = start {
                patch_provisional_try_returns(s, ret_ty, types);
            }
            if let Some(e) = end {
                patch_provisional_try_returns(e, ret_ty, types);
            }
        }
        HirExprKind::CallDirect { args, .. }
        | HirExprKind::CallExtern { args, .. }
        | HirExprKind::TupleInit(args)
        | HirExprKind::ArrayInit(args) => {
            for a in args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::FormatPrint(fp) => {
            for a in &mut fp.args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::Panic(p) => {
            for a in &mut p.args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::CallIndirect(ci) => {
            patch_provisional_try_returns(&mut ci.callee, ret_ty, types);
            for a in &mut ci.args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::DynMethodCall(dmc) => {
            patch_provisional_try_returns(&mut dmc.receiver, ret_ty, types);
            for a in &mut dmc.args {
                patch_provisional_try_returns(a, ret_ty, types);
            }
        }
        HirExprKind::StructInit { fields } => {
            for (_, f) in fields {
                patch_provisional_try_returns(f, ret_ty, types);
            }
        }
        HirExprKind::EnumInit(ei) => {
            for (_, f) in &mut ei.fields {
                patch_provisional_try_returns(f, ret_ty, types);
            }
        }
        _ => {}
    }
}

pub(crate) fn collect_field_capture_uses(
    expr: &Expr,
    bound: &mut Vec<BTreeSet<String>>,
    whole: &mut BTreeSet<String>,
    fields: &mut BTreeMap<String, Vec<String>>,
) {
    let is_bound = |name: &str, b: &[BTreeSet<String>]| b.iter().any(|s| s.contains(name));
    match &expr.kind {
        ExprKind::Path { segs, args: __pa } => {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            if segs.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && !is_bound(&segs[0], bound)
            {
                whole.insert(segs[0].clone());
            }
        }
        ExprKind::Field { base, field } => {
            if let Some(fname) = field_name_key(field)
                && let ExprKind::Path { segs, args: __pa } = &base.kind
                && segs.len() == 1
                && __pa.parent_ty_args().is_empty()
                && __pa.ty_args().is_empty()
                && !is_bound(&segs[0], bound)
            {
                let entry = fields.entry(segs[0].clone()).or_default();
                if !entry.contains(&fname) {
                    entry.push(fname);
                }
                return;
            }
            collect_field_capture_uses(base, bound, whole, fields);
        }
        ExprKind::Block { block, .. } | ExprKind::Loop { body: block, .. } => {
            collect_block_field_capture_uses(block, bound, whole, fields);
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            bound.push(BTreeSet::new());
            collect_field_capture_uses(cond, bound, whole, fields);
            collect_block_field_capture_uses(then_blk, bound, whole, fields);
            bound.pop();
            if let Some(ee) = else_expr {
                collect_field_capture_uses(ee, bound, whole, fields);
            }
        }
        ExprKind::IfLet(__il) => {
            let IfLetExpr {
                pat,
                scrutinee,
                then_blk,
                else_expr,
            } = __il.as_ref();
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            bound.push(BTreeSet::new());
            collect_pat_bindings(pat, bound.last_mut().unwrap());
            collect_block_field_capture_uses(then_blk, bound, whole, fields);
            bound.pop();
            if let Some(ee) = else_expr {
                collect_field_capture_uses(ee, bound, whole, fields);
            }
        }
        ExprKind::Let { pat, scrutinee } => {
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            if let Some(top) = bound.last_mut() {
                collect_pat_bindings(pat, top);
            }
        }
        ExprKind::While(__wh) => {
            let WhileExpr { cond, body, .. } = __wh.as_ref();
            bound.push(BTreeSet::new());
            collect_field_capture_uses(cond, bound, whole, fields);
            collect_block_field_capture_uses(body, bound, whole, fields);
            bound.pop();
        }
        ExprKind::WhileLet(__wl) => {
            let WhileLetExpr {
                pat,
                scrutinee,
                body,
                ..
            } = __wl.as_ref();
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            bound.push(BTreeSet::new());
            collect_pat_bindings(pat, bound.last_mut().unwrap());
            collect_block_field_capture_uses(body, bound, whole, fields);
            bound.pop();
        }
        ExprKind::For(__fe) => {
            let ForExpr {
                pat, iter, body, ..
            } = __fe.as_ref();
            collect_field_capture_uses(iter, bound, whole, fields);
            bound.push(BTreeSet::new());
            collect_pat_bindings(pat, bound.last_mut().unwrap());
            collect_block_field_capture_uses(body, bound, whole, fields);
            bound.pop();
        }
        ExprKind::Match { scrutinee, arms } => {
            collect_field_capture_uses(scrutinee, bound, whole, fields);
            for arm in arms {
                bound.push(BTreeSet::new());
                collect_pat_bindings(&arm.pat, bound.last_mut().unwrap());
                if let Some(g) = &arm.guard {
                    collect_field_capture_uses(g, bound, whole, fields);
                }
                collect_field_capture_uses(&arm.body, bound, whole, fields);
                bound.pop();
            }
        }
        ExprKind::Break { value: Some(v), .. } | ExprKind::Return { value: Some(v) } => {
            collect_field_capture_uses(v, bound, whole, fields);
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Cast { expr: inner, .. }
        | ExprKind::Try(inner) => {
            collect_field_capture_uses(inner, bound, whole, fields);
        }
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            collect_field_capture_uses(lhs, bound, whole, fields);
            collect_field_capture_uses(rhs, bound, whole, fields);
        }
        ExprKind::Call { callee, args } => {
            collect_field_capture_uses(callee, bound, whole, fields);
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::MethodCall(__mc) => {
            let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
            collect_field_capture_uses(receiver, bound, whole, fields);
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::Index { base, index } => {
            collect_field_capture_uses(base, bound, whole, fields);
            collect_field_capture_uses(index, bound, whole, fields);
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => {
            for e in es {
                collect_field_capture_uses(e, bound, whole, fields);
            }
        }
        ExprKind::ArrayRepeat { value, count } => {
            collect_field_capture_uses(value, bound, whole, fields);
            collect_field_capture_uses(count, bound, whole, fields);
        }
        ExprKind::StructLit(__sl) => {
            let StructLitExpr {
                fields: sfields,
                base,
                ..
            } = __sl.as_ref();
            for (_, fe) in sfields {
                collect_field_capture_uses(fe, bound, whole, fields);
            }
            if let Some(b) = base {
                collect_field_capture_uses(b, bound, whole, fields);
            }
        }
        ExprKind::Range { start, end, .. } => {
            if let Some(s) = start {
                collect_field_capture_uses(s, bound, whole, fields);
            }
            if let Some(e) = end {
                collect_field_capture_uses(e, bound, whole, fields);
            }
        }
        ExprKind::Closure {
            params, body: sub, ..
        } => {
            bound.push(BTreeSet::new());
            for cp in params {
                collect_pat_bindings(&cp.pat, bound.last_mut().unwrap());
            }
            collect_field_capture_uses(sub, bound, whole, fields);
            bound.pop();
        }
        ExprKind::Async(__ae) => {
            let AsyncExpr { body, .. } = __ae.as_ref();
            collect_block_field_capture_uses(body, bound, whole, fields);
        }
        ExprKind::FormatPrint(__fp) => {
            let FormatPrintExpr { args, .. } = __fp.as_ref();
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::Panic(__pe) => {
            let PanicExpr { args, .. } = __pe.as_ref();
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::FormatWrite(__fw) => {
            let FormatWriteExpr { target, args, .. } = __fw.as_ref();
            collect_field_capture_uses(target, bound, whole, fields);
            for a in args {
                collect_field_capture_uses(a, bound, whole, fields);
            }
        }
        ExprKind::AssertEq(__aq) => {
            let AssertEqExpr { lhs, rhs, .. } = __aq.as_ref();
            collect_field_capture_uses(lhs, bound, whole, fields);
            collect_field_capture_uses(rhs, bound, whole, fields);
        }
        _ => {}
    }
}

pub(super) fn collect_block_field_capture_uses(
    block: &Block,
    bound: &mut Vec<BTreeSet<String>>,
    whole: &mut BTreeSet<String>,
    fields: &mut BTreeMap<String, Vec<String>>,
) {
    bound.push(BTreeSet::new());
    for st in &block.stmts {
        match &st.kind {
            StmtKind::Let(__ls) => {
                let LetStmt {
                    pat,
                    init,
                    else_blk,
                    ..
                } = __ls.as_ref();
                if let Some(ie) = init {
                    collect_field_capture_uses(ie, bound, whole, fields);
                }
                if let Some(eb) = else_blk {
                    collect_block_field_capture_uses(eb, bound, whole, fields);
                }
                collect_pat_bindings(pat, bound.last_mut().unwrap());
            }
            StmtKind::Expr { expr, .. } => {
                collect_field_capture_uses(expr, bound, whole, fields);
            }
        }
    }
    if let Some(t) = &block.tail {
        collect_field_capture_uses(t, bound, whole, fields);
    }
    bound.pop();
}
