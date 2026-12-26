//! Compile-time cases, iteration, and updates of mutable compile-time values.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, BinaryOp, ConstVal, Expr, ExprKind, TypeId, TypeKind, UnaryOp};

impl Analyzer {
    pub(crate) fn ct_case_matches(
        &mut self,
        pat: &crate::c3::ast::CasePattern,
        sv: &ConstVal,
        scrut_ty: Option<TypeId>,
    ) -> bool {
        use crate::c3::ast::CasePattern;
        match pat {
            CasePattern::Single(e) => {
                let pv_opt = if let (Some(sty), ExprKind::Ident(vname)) = (scrut_ty, &e.kind)
                    && let Some(ev) = self.lookup_enum_variant_const(sty, vname)
                {
                    Some(ev)
                } else {
                    self.eval_const_expr(e)
                };
                let Some(pv) = pv_opt else {
                    return false;
                };
                if let (ConstVal::Typeid(sub_raw), ConstVal::Typeid(base_raw)) = (sv, &pv) {
                    return self.is_stable_typeid_subtype_of(*sub_raw, *base_raw);
                }
                crate::c3::sema::const_val_eq(&pv, sv)
            }
            CasePattern::Range(lo_e, hi_e) => {
                let (Some(lo), Some(hi)) = (self.eval_const_expr(lo_e), self.eval_const_expr(hi_e))
                else {
                    return false;
                };
                let ge = self
                    .fold_binary(BinaryOp::Ge, sv.clone(), lo, TypeId::BOOL)
                    .is_some_and(|v| crate::c3::sema::const_is_truthy(&v));
                let le = self
                    .fold_binary(BinaryOp::Le, sv.clone(), hi, TypeId::BOOL)
                    .is_some_and(|v| crate::c3::sema::const_is_truthy(&v));
                ge && le
            }
            CasePattern::Type(te) => {
                let tid = self.resolve_type(te);
                let base_raw = self.types.stable_typeid(tid);
                if let ConstVal::Typeid(sub_raw) = sv {
                    return self.is_stable_typeid_subtype_of(*sub_raw, base_raw);
                }
                let stable = ConstVal::Typeid(base_raw);
                crate::c3::sema::const_val_eq(&stable, sv)
            }
        }
    }

    pub(crate) fn ct_case_is_truthy(&mut self, pat: &crate::c3::ast::CasePattern) -> bool {
        use crate::c3::ast::CasePattern;
        match pat {
            CasePattern::Single(e) | CasePattern::Range(e, _) => self
                .eval_const_expr(e)
                .is_some_and(|v| crate::c3::sema::const_is_truthy(&v)),
            CasePattern::Type(_) => true,
        }
    }

    pub(in crate::c3::sema) fn eval_is_defined(&mut self, expr: &Expr) -> bool {
        if let ExprKind::BuiltinCall {
            name,
            invoked: false,
            ..
        } = &expr.kind
            && !super::is_const_name(name)
        {
            return super::super::builtins::builtin_min_arity(name).is_some();
        }
        if let ExprKind::TypeProp { ty, prop, .. } = &expr.kind
            && prop == "members"
        {
            let err_mark = self.errors.len();
            let tid = self.resolve_type(ty);
            let ok = self.errors.len() == err_mark;
            self.errors.truncate(err_mark);
            if !ok {
                return false;
            }
            let unw = self.types.unwrap_distinct(tid);
            return matches!(
                self.types.get(unw).kind,
                TypeKind::Struct(_) | TypeKind::Bitstruct(_)
            );
        }
        if let ExprKind::Ident(n) = &expr.kind {
            if n.starts_with('$') {
                return self.ct_var_env.contains_key(n) || self.ct_type_env.contains_key(n);
            }
            if n.starts_with('#') {
                // Follow hygienic `#expr` bindings across macro frames; an untyped `InitList`
                // (e.g. `alloc::new(alloc, T, { .a = 1 })`) is defined even without a target type.
                let mut cur_name = n.as_str();
                let mut frame_limit = self.macro_expr_frames.len();
                let mut found_binding = false;
                while frame_limit > 0 {
                    let Some(idx) = (0..frame_limit)
                        .rev()
                        .find(|&i| self.macro_expr_frames[i].contains_key(cur_name))
                    else {
                        break;
                    };
                    let Some(binding) = self.macro_expr_frames[idx][cur_name].as_ref() else {
                        return false;
                    };
                    found_binding = true;
                    let bound_expr = &binding.expr;
                    match &bound_expr.kind {
                        ExprKind::InitList(_) => return true,
                        ExprKind::Ident(next) if next.starts_with('#') => {
                            cur_name = next.as_str();
                            frame_limit = idx;
                        }
                        _ => break,
                    }
                }
                if !found_binding {
                    return false;
                }
                // Otherwise evaluate hygienic `#expr` in caller scope via speculative check below.
            } else {
                if self.macro_unbound_ellipsis_params.contains(n) {
                    return false;
                }
                return self.lookup_scope(n).is_some()
                    || self.find_const_in_scope(n).is_some()
                    || self.lookup_type_in_scope(n).is_some()
                    || self.lookup_fn_in_scope(n).is_some()
                    || self.lookup_global_in_scope(n).is_some()
                    || self.lookup_fault_in_scope(n).is_some()
                    || self.names_visible_macro(expr);
            }
        }
        if matches!(expr.kind, ExprKind::Path { .. }) && self.names_visible_macro(expr) {
            return true;
        }
        // Speculative semantic check with full state rollback so `$defined(...)`
        // cannot poison generic caches, method/operator tables, globals, locals, or CT bindings.
        let ((), ok) = self.with_speculative_probe(|this| {
            if this.scopes.is_empty() {
                this.scopes.push(alloc::collections::BTreeMap::new());
            }
            let prev_defined = this.in_defined_probe;
            this.in_defined_probe = true;
            let _ = this.check_expr(expr, None);
            this.in_defined_probe = prev_defined;
        });
        ok
    }

    /// `expr`, a name or a module path, names a macro the current module
    /// may call.
    fn names_visible_macro(&mut self, expr: &Expr) -> bool {
        let (found, ok) = self.with_speculative_probe(|this| {
            this.resolve_macro_callee(expr, expr.span)
                .is_some_and(|(m, mac)| {
                    m == "__prelude__" || this.is_item_accessible(&m, &mac.name)
                })
        });
        found && ok
    }

    pub(crate) fn eval_ct_iterable(&mut self, expr: &Expr) -> Vec<ConstVal> {
        let mark = self.errors.len();
        if let Some(items) = self.ct_iterable_items(expr) {
            return items;
        }
        if self.errors.len() == mark {
            self.err(
                expr.span,
                "Expected a constant list, array, vector, slice or string.",
            );
        }
        Vec::new()
    }

    pub(in crate::c3::sema) fn const_splat(
        &mut self,
        expr: &Expr,
    ) -> Option<(Option<TypeId>, Vec<ConstVal>)> {
        let (ty, cv) = self.eval_const_typed(expr)?;
        if self.types.unwrap_distinct(ty) == TypeId::STRING
            && let ConstVal::String(bytes) = &cv
        {
            return Some((
                Some(TypeId::CHAR),
                bytes
                    .iter()
                    .map(|&c| ConstVal::Uint(u128::from(c)))
                    .collect(),
            ));
        }
        self.unpack_ct_seq(ty, &cv)
    }

    pub(in crate::c3::sema) fn const_list_items(
        &mut self,
        elems: &[crate::c3::ast::InitElem],
    ) -> Option<Vec<ConstVal>> {
        let mut items = Vec::with_capacity(elems.len());
        for el in elems {
            if el.designator.is_some() {
                return None;
            }
            if el.is_splat {
                let Some((_, values)) = self.const_splat(&el.value) else {
                    self.err(
                        el.span,
                        "Expected a constant sequence to expand in this list.",
                    );
                    return None;
                };
                items.extend(values);
            } else {
                items.push(self.eval_const_expr(&el.value)?);
            }
        }
        Some(items)
    }

    fn ct_iterable_items(&mut self, expr: &Expr) -> Option<Vec<ConstVal>> {
        match &expr.kind {
            ExprKind::InitList(elems) if elems.iter().any(|el| el.is_splat) => {
                self.const_list_items(elems)
            }
            ExprKind::InitList(elems) => elems
                .iter()
                .map(|e| self.checked_const(&e.value, None).map(|(_, v)| v))
                .collect(),
            ExprKind::VectorLit(elems) => elems
                .iter()
                .map(|e| self.checked_const(e, None).map(|(_, v)| v))
                .collect(),
            ExprKind::TypeProp { ty, prop, .. } => {
                let tid = self.resolve_type(ty);
                let unw = self.types.unwrap_distinct(tid);
                if prop == "params" {
                    return Some(match &self.types.get(unw).kind {
                        TypeKind::FnPtr { params, .. } => (0..params.len())
                            .map(|i| ConstVal::Member {
                                owner_ty: tid,
                                field_idx: i as u32,
                            })
                            .collect(),
                        _ => return None,
                    });
                }
                if prop == "members" {
                    return Some(match &self.types.get(unw).kind {
                        TypeKind::Struct(sl) => {
                            let count = self
                                .struct_direct_members
                                .get(&unw)
                                .map_or(sl.fields.len(), Vec::len);
                            (0..count)
                                .map(|i| ConstVal::Member {
                                    owner_ty: unw,
                                    field_idx: i as u32,
                                })
                                .collect()
                        }
                        TypeKind::Bitstruct(bl) => (0..bl.fields.len())
                            .map(|i| ConstVal::Member {
                                owner_ty: unw,
                                field_idx: i as u32,
                            })
                            .collect(),
                        TypeKind::Enum(el) => (0..el.assoc_fields.len())
                            .map(|i| ConstVal::Member {
                                owner_ty: unw,
                                field_idx: i as u32,
                            })
                            .collect(),
                        _ => return None,
                    });
                }
                if let TypeKind::Enum(el) = self.types.get(unw).kind.clone() {
                    if prop == "values" {
                        return Some(el.variants.iter().map(|v| ConstVal::Int(v.value)).collect());
                    }
                    if prop == "names" {
                        return Some(
                            el.variants
                                .iter()
                                .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                                .collect(),
                        );
                    }
                }
                None
            }
            _ => match self.eval_const_typed(expr) {
                Some((_, ConstVal::List(items))) => Some(items),
                Some((ty, ConstVal::Bytes(bytes))) => {
                    let elem_ty = self
                        .types
                        .vector_info(ty)
                        .map(|(e, _)| e)
                        .or_else(|| self.types.array_info(ty).map(|(e, _)| e))
                        .or_else(|| self.types.slice_elem(ty))
                        .unwrap_or(TypeId::CHAR);
                    let esz = self.types.size_of(elem_ty).max(1) as usize;
                    let count = bytes.len() / esz;
                    (0..count)
                        .map(|i| self.decode_const_elem(&bytes, i, elem_ty))
                        .collect()
                }
                Some((ty, cv @ ConstVal::GlobalSlice { .. })) => {
                    self.const_elems(&cv, self.types.slice_elem(ty)?)
                }
                Some((_, ConstVal::String(bytes))) => Some(
                    bytes
                        .into_iter()
                        .map(|b| ConstVal::Int(i128::from(b)))
                        .collect(),
                ),
                _ => None,
            },
        }
    }

    /// Check the declared type before materializing an editable aggregate.
    pub(in crate::c3::sema) fn checked_ct_initializer(
        &mut self,
        expr: &Expr,
        ty: TypeId,
    ) -> Option<ConstVal> {
        let converted = self.check_const_input(expr, Some(ty))?;
        let value = self.fold_const(&converted).or_else(|| {
            if let crate::c3::hir::TypedExprKind::CStringLit(bytes) = &converted.kind {
                return Some(ConstVal::String(bytes.clone()));
            }
            if matches!(
                expr.kind,
                ExprKind::InitList(_) | ExprKind::TypedInit { .. } | ExprKind::BytesLit(_)
            ) {
                self.fold_init_or_object(converted)
            } else {
                None
            }
        })?;
        Some(self.editable_const(ty, value))
    }

    /// A compile-time variable can edit a slice returned by a macro.
    /// Its changes must not affect the constant backing store.
    pub(in crate::c3::sema) fn editable_const(&self, ty: TypeId, cv: ConstVal) -> ConstVal {
        if matches!(cv, ConstVal::GlobalSlice { .. })
            && let Some(elem) = self.types.slice_elem(ty)
            && let Some(items) = self.const_elems(&cv, elem)
        {
            return ConstVal::List(items);
        }
        cv
    }

    pub(in crate::c3::sema) fn update_ct_subscript(
        &mut self,
        lhs: &Expr,
        at: crate::c3::span::Span,
        value: impl FnOnce(&mut Self, Option<TypeId>) -> Option<ConstVal>,
    ) {
        let ExprKind::Index {
            base,
            index,
            from_end,
        } = &lhs.kind
        else {
            return;
        };
        let ExprKind::Ident(name) = &base.kind else {
            return;
        };
        let Some(idx_raw) = self.eval_const_int(index) else {
            self.err(index.span, "The argument must be a constant value.");
            return;
        };
        let elem_ty_opt = self.ct_var_types.get(name).copied().and_then(|t| {
            let u = self.types.unwrap_distinct(t);
            self.types
                .array_info(u)
                .map(|(e, _)| e)
                .or_else(|| self.types.vector_info(u).map(|(e, _)| e))
                .or_else(|| self.types.slice_elem(u))
        });
        let Some(mut cur) = self.ct_var_env.get(name).cloned() else {
            self.err(base.span, "Expected a compile time variable.");
            return;
        };
        let elem_ty = elem_ty_opt.unwrap_or(TypeId::CHAR);
        let esz = self.types.size_of(elem_ty).max(1) as usize;
        let len = match &cur {
            ConstVal::List(items) => items.len(),
            ConstVal::String(bytes) | ConstVal::Bytes(bytes) => bytes.len() / esz,
            _ => {
                self.err(base.span, "Expected an indexable compile time value.");
                return;
            }
        };
        let Some(slot) = self.ct_index(idx_raw, *from_end, len, index.span) else {
            return;
        };
        let mark = self.errors.len();
        let value = value(self, elem_ty_opt);
        let Some(value) = value else {
            if self.errors.len() == mark {
                self.err(at, "The argument must be a constant value.");
            }
            return;
        };
        match &mut cur {
            ConstVal::List(items) => items[slot] = value,
            ConstVal::String(bytes) | ConstVal::Bytes(bytes) => {
                let Some(enc) = self
                    .cast_const_val(value, elem_ty)
                    .and_then(|v| self.serialize_const_bytes(&v, elem_ty))
                    .filter(|enc| enc.len() == esz)
                else {
                    self.err(at, "Expected a constant value of the element type.");
                    return;
                };
                bytes[slot * esz..(slot + 1) * esz].copy_from_slice(&enc);
            }
            _ => unreachable!(),
        }
        self.ct_var_env.insert(name.clone(), cur);
    }

    pub(crate) fn exec_ct_step(&mut self, expr: &Expr) {
        use crate::c3::ast::AssignOp;
        match &expr.kind {
            ExprKind::Comma(exprs) => {
                for e in exprs {
                    self.exec_ct_step(e);
                }
            }
            ExprKind::Unary { op, expr: sub } => {
                let delta = match op {
                    UnaryOp::PreInc | UnaryOp::PostInc => 1,
                    UnaryOp::PreDec | UnaryOp::PostDec => -1,
                    _ => return,
                };
                if let ExprKind::Ident(name) = &sub.kind
                    && self.ct_uninit_vars.contains(name)
                {
                    self.err(
                        expr.span,
                        format!(
                            "The compile time variable '{name}' must be assigned a starting value before it can be modified."
                        ),
                    );
                    return;
                }
                if self
                    .try_check_ct_inc_dec(sub, delta, false, None, expr.span)
                    .is_none()
                {
                    self.err(expr.span, "Expected a compile time integer or enum.");
                }
            }
            ExprKind::Assign { op, lhs, rhs } => {
                if *op == AssignOp::Assign
                    && let ExprKind::TypeProp { ty, prop, .. } = &lhs.kind
                    && prop == "typeid"
                    && let crate::c3::ast::TypeExprKind::Named { path, generic_args } = &ty.kind
                    && generic_args.is_empty()
                    && path.len() == 1
                    && path[0].starts_with('$')
                {
                    let tid = self.resolve_type_or_expr_type(rhs);
                    self.ct_uninit_types.remove(&path[0]);
                    self.ct_type_env.insert(path[0].clone(), tid);
                    return;
                }
                if *op == AssignOp::Assign
                    && let ExprKind::Ident(name) = &lhs.kind
                    && name.starts_with('$')
                    && name.as_bytes().get(1).is_some_and(u8::is_ascii_uppercase)
                {
                    let tid = self.resolve_type_or_expr_type(rhs);
                    self.ct_uninit_types.remove(name);
                    self.ct_type_env.insert(name.clone(), tid);
                    return;
                }
                if let ExprKind::Index { base, .. } = &lhs.kind
                    && matches!(&base.kind, ExprKind::Ident(name) if name.starts_with('$'))
                {
                    self.update_ct_subscript(lhs, rhs.span, |this, elem_ty_opt| {
                        if *op != AssignOp::Assign {
                            this.ct_binary_value(
                                assign_op_to_bin(*op),
                                lhs,
                                rhs,
                                rhs.span,
                                elem_ty_opt,
                            )
                            .map(|(_, cv)| cv)
                        } else if let Some(ty) = elem_ty_opt {
                            this.checked_const(rhs, Some(ty)).map(|(_, cv)| cv)
                        } else {
                            this.eval_const_expr(rhs)
                        }
                    });
                    return;
                }
                if let ExprKind::Ident(name) = &lhs.kind
                    && name.starts_with('$')
                {
                    if *op != AssignOp::Assign && self.ct_uninit_vars.contains(name) {
                        self.err(
                            lhs.span,
                            format!("The compile time variable '{name}' is not yet initialized."),
                        );
                        return;
                    }
                    if !matches!(op, AssignOp::Assign | AssignOp::CtConcatEq) {
                        if self.ct_var_env.contains_key(name) {
                            self.ct_update(name, assign_op_to_bin(*op), lhs, rhs, rhs.span);
                        }
                        return;
                    }
                    let err_before = self.errors.len();
                    let typed_rhs = if *op == AssignOp::Assign
                        && !self.ct_untyped_vars.contains(name)
                        && let Some(&old_ty) = self.ct_var_types.get(name)
                        && matches!(rhs.kind, ExprKind::InitList(_))
                        && let Some(cv) = self.checked_ct_initializer(rhs, old_ty)
                    {
                        Some((old_ty, cv))
                    } else if matches!(
                        rhs.kind,
                        ExprKind::TypedInit { .. }
                            | ExprKind::Slice { .. }
                            | ExprKind::Ident(_)
                            | ExprKind::Field { .. }
                            | ExprKind::Index { .. }
                            | ExprKind::TypeProp { .. }
                            | ExprKind::InitList(_)
                            | ExprKind::Binary {
                                op: BinaryOp::CtConcat,
                                ..
                            }
                    ) {
                        self.eval_const_typed(rhs)
                    } else {
                        self.checked_const(rhs, None)
                    };
                    let Some((rty, rv)) = typed_rhs else {
                        if self.errors.len() == err_before {
                            self.err(
                                rhs.span,
                                "You can only assign constants to a compile time variable.",
                            );
                        }
                        return;
                    };
                    let rv = self.editable_const(rty, rv);
                    if *op == AssignOp::Assign {
                        self.ct_uninit_vars.remove(name);
                        if let ConstVal::List(ref items) = rv
                            && !self.ct_untyped_vars.contains(name)
                            && let Some(&old_ty) = self.ct_var_types.get(name)
                            && let Some((elem_ty, _)) = self.types.array_info(old_ty)
                        {
                            let new_ty = self.types.make_array(elem_ty, items.len() as u64);
                            self.ct_var_types.insert(name.clone(), new_ty);
                        } else if let ConstVal::Bytes(ref bytes) = rv
                            && !self.ct_untyped_vars.contains(name)
                            && let Some(&old_ty) = self.ct_var_types.get(name)
                            && let Some((elem_ty, _)) = self.types.array_info(old_ty)
                        {
                            let esz = self.types.size_of(elem_ty).max(1);
                            let new_ty = self.types.make_array(elem_ty, bytes.len() as u64 / esz);
                            self.ct_var_types.insert(name.clone(), new_ty);
                        } else if self.ct_untyped_vars.contains(name)
                            || !self.ct_var_types.contains_key(name)
                        {
                            self.ct_var_types.insert(name.clone(), rty);
                        }
                        self.ct_var_env.insert(name.clone(), rv);
                    } else if let Some(lv) = self.ct_var_env.get(name).cloned() {
                        let lty = self
                            .ct_var_types
                            .get(name)
                            .copied()
                            .unwrap_or_else(|| self.const_default_type(&lv));
                        if let Some((new_ty, nv)) = self.eval_const_ct_concat_vals(lty, lv, rty, rv)
                        {
                            if self.ct_untyped_vars.contains(name) || !self.types.is_slice(lty) {
                                self.ct_var_types.insert(name.clone(), new_ty);
                            }
                            self.ct_var_env.insert(name.clone(), nv);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// A compile-time compound assignment keeps the binary result's type.
    fn ct_update(
        &mut self,
        name: &str,
        op: BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        span: crate::c3::span::Span,
    ) {
        if let Some(&ty) = self.ct_var_types.get(name)
            && let TypeKind::Distinct { inner, .. } = self.types.get(ty).kind
            && self.types.is_int(inner)
            && let Some(left) = self.ct_var_env.get(name).cloned()
            && let Some((_, right)) = self.checked_const(rhs, None)
            && let Some(value) = self.fold_binary(op, left, right, inner)
        {
            self.ct_var_env.insert(String::from(name), value);
            return;
        }
        let mark = self.errors.len();
        match self.ct_binary_value(op, lhs, rhs, span, None) {
            Some((ty, v)) => {
                self.ct_var_types.insert(String::from(name), ty);
                self.ct_var_env.insert(String::from(name), v);
            }
            None if self.errors.len() == mark => {
                self.err(
                    span,
                    "You can only assign constants to a compile time variable.",
                );
            }
            None => {}
        }
    }

    fn ct_binary_value(
        &mut self,
        op: BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        span: crate::c3::span::Span,
        expected: Option<TypeId>,
    ) -> Option<(TypeId, ConstVal)> {
        let bin = Expr {
            kind: ExprKind::Binary {
                op,
                lhs: alloc::boxed::Box::new(lhs.clone()),
                rhs: alloc::boxed::Box::new(rhs.clone()),
            },
            span,
        };
        self.checked_const(&bin, expected)
    }
}

fn assign_op_to_bin(op: crate::c3::ast::AssignOp) -> BinaryOp {
    use crate::c3::ast::AssignOp;
    match op {
        AssignOp::AddAssign => BinaryOp::Add,
        AssignOp::SubAssign => BinaryOp::Sub,
        AssignOp::MulAssign => BinaryOp::Mul,
        AssignOp::DivAssign => BinaryOp::Div,
        AssignOp::ModAssign => BinaryOp::Mod,
        AssignOp::ShlAssign => BinaryOp::Shl,
        AssignOp::ShrAssign => BinaryOp::Shr,
        AssignOp::BitAndAssign => BinaryOp::BitAnd,
        AssignOp::BitOrAssign => BinaryOp::BitOr,
        AssignOp::BitXorAssign => BinaryOp::BitXor,
        AssignOp::CtConcatEq => BinaryOp::CtConcat,
        AssignOp::Assign => unreachable!(),
    }
}
