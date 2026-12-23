//! Compile-time constant evaluation for the C3 frontend.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Analyzer;
use super::consts::ConstId;
use crate::c3::ast::{BinaryOp, Expr, ExprKind, UnaryOp};
use crate::c3::hir::{FieldInit, UnionPick};
use crate::c3::types::{ConstVal, TypeId, TypeKind};

/// A place a designator names: its offset, type and bit-field, and the
/// unions the designator passes through.
pub(crate) type DesignatedPlace = (
    u64,
    TypeId,
    Option<crate::c3::types::BitFieldInfo>,
    Vec<UnionPick>,
);

impl Analyzer {
    pub(crate) fn resolve_type_or_expr_type(&mut self, expr: &Expr) -> TypeId {
        match &expr.kind {
            ExprKind::TypeProp { ty, prop } if prop == "typeid" => self.resolve_type(ty),
            ExprKind::CtVaarg(idx_e) => {
                if let Some(idx) = self.eval_const_int(idx_e)
                    && idx >= 0
                    && let Some(frame) = self.macro_va_frames.pop()
                {
                    let saved_mod = core::mem::replace(&mut self.cur_mod, frame.caller_mod.clone());
                    let res = frame
                        .args
                        .get(idx as usize)
                        .cloned()
                        .map(|arg| self.resolve_type_or_expr_type(&arg))
                        .unwrap_or(TypeId::INT);
                    self.cur_mod = saved_mod;
                    self.macro_va_frames.push(frame);
                    return res;
                }
                TypeId::INT
            }
            ExprKind::Ident(name) => {
                if name.starts_with('#')
                    && let Some(binding) = self
                        .macro_expr_frames
                        .iter()
                        .rev()
                        .find_map(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.resolve_type_or_expr_type(&binding.expr)
                    });
                }
                if let Some(&tid) = self
                    .ct_type_env
                    .get(name)
                    .or_else(|| self.generic_type_env.get(name))
                {
                    return tid;
                }
                if let Some(tid) = self.lookup_type_in_scope(name) {
                    return tid;
                }
                self.check_expr_recording_fn_params(expr)
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if segments.len() == 1 && !generic_args.is_empty() {
                    if let Some((owner_mod, item_name)) =
                        self.find_generic_item_in_scope(&segments[0])
                        && let Some(inst) = self.instantiate_generic_item(
                            &owner_mod,
                            &item_name,
                            generic_args,
                            expr.span,
                        )
                        && let Some(tid) = self
                            .modules
                            .get(&inst)
                            .and_then(|m| m.types.get(&item_name))
                            .copied()
                    {
                        return tid;
                    }
                } else if segments.len() >= 2 {
                    let prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if !generic_args.is_empty() {
                        if let Some((owner_mod, item_name)) =
                            self.find_generic_item_qualified(&prefix, leaf)
                            && let Some(inst) = self.instantiate_generic_item(
                                &owner_mod,
                                &item_name,
                                generic_args,
                                expr.span,
                            )
                            && let Some(tid) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.types.get(&item_name))
                                .copied()
                        {
                            return tid;
                        }
                        if let Some(tmpl) = self.find_generic_template(&prefix)
                            && let Some(inst) = self.instantiate_generic_module_for_symbol(
                                &tmpl,
                                Some(leaf),
                                generic_args,
                                expr.span,
                            )
                            && let Some(tid) = self
                                .modules
                                .get(&inst)
                                .and_then(|m| m.types.get(leaf))
                                .copied()
                        {
                            return tid;
                        }
                    }
                    if let Some((_, tid)) = self.lookup_type_qualified_with_mod(&prefix, leaf) {
                        return tid;
                    }
                }
                self.check_expr_recording_fn_params(expr)
            }
            _ => {
                if let Some(ConstVal::Typeid(raw)) = self.eval_const_expr(expr)
                    && let Some(tid) = self.find_type_by_stable_id(raw)
                {
                    return tid;
                }
                self.check_expr_recording_fn_params(expr)
            }
        }
    }

    fn check_expr_recording_fn_params(&mut self, expr: &Expr) -> TypeId {
        let te = self.with_unevaluated_expr(|this| this.check_expr(expr, None));
        if let crate::c3::hir::TypedExprKind::FnRef(fid) = te.kind {
            let pnames: Vec<String> = self.fn_sigs[fid.0 as usize]
                .params
                .iter()
                .map(|p| p.name.clone().unwrap_or_default())
                .collect();
            self.fn_type_param_names.insert(te.ty, pnames);
        }
        te.ty
    }

    pub(crate) fn try_resolve_expr_as_type_id(&mut self, expr: &Expr) -> Option<TypeId> {
        match &expr.kind {
            ExprKind::TypeProp { ty, prop } if prop == "typeid" => Some(self.resolve_type(ty)),
            ExprKind::Ident(name) => {
                if name.starts_with('#')
                    && let Some(binding) = self
                        .macro_expr_frames
                        .iter()
                        .rev()
                        .find_map(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.try_resolve_expr_as_type_id(&binding.expr)
                    });
                }
                if name.starts_with('$')
                    && let Some(ConstVal::Typeid(raw)) = self.ct_var_env.get(name).cloned()
                {
                    return self.find_type_by_stable_id(raw);
                }
                if let Some(&tid) = self
                    .ct_type_env
                    .get(name)
                    .or_else(|| self.generic_type_env.get(name))
                {
                    return Some(tid);
                }
                self.lookup_type_in_scope(name)
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                let err_mark = self.errors.len();
                let res = if segments.len() == 1 && !generic_args.is_empty() {
                    let tid = self.resolve_type_or_expr_type(expr);
                    if self.errors.len() == err_mark {
                        Some(tid)
                    } else {
                        None
                    }
                } else if segments.len() >= 2 {
                    let prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if generic_args.is_empty() {
                        self.lookup_type_qualified_with_mod(&prefix, leaf)
                            .map(|(_, t)| t)
                    } else {
                        let tid = self.resolve_type_or_expr_type(expr);
                        if self.errors.len() == err_mark {
                            Some(tid)
                        } else {
                            None
                        }
                    }
                } else {
                    None
                };
                self.errors.truncate(err_mark);
                res
            }
            _ => None,
        }
    }

    pub(crate) fn resolve_type_member_const(
        &self,
        owner_tid: TypeId,
        field: &str,
    ) -> Option<ConstVal> {
        let base = self.types.ptr_elem(owner_tid).unwrap_or(owner_tid);
        let unw = self.types.unwrap_distinct(base);
        if let Some(dm) = self.struct_direct_members.get(&unw)
            && let Some(idx) = dm.iter().position(|m| m.name == field)
        {
            return Some(ConstVal::Member {
                owner_ty: unw,
                field_idx: idx as u32,
            });
        }
        match &self.types.get(unw).kind {
            TypeKind::Struct(sl) => {
                let flat_idx = sl.fields.iter().position(|f| f.name == field)?;
                Some(ConstVal::Member {
                    owner_ty: unw,
                    field_idx: 0x8000_0000 | (flat_idx as u32),
                })
            }
            TypeKind::Bitstruct(bl) => {
                let idx = bl.fields.iter().position(|f| f.0 == field)?;
                Some(ConstVal::Member {
                    owner_ty: unw,
                    field_idx: idx as u32,
                })
            }
            TypeKind::Enum(el) => {
                let idx = el.assoc_fields.iter().position(|f| f.0 == field)?;
                Some(ConstVal::Member {
                    owner_ty: unw,
                    field_idx: idx as u32,
                })
            }
            _ => None,
        }
    }

    /// The value of a feature expression, which the parser has limited to
    /// feature names, `!`, `&` and `|`; both operands are evaluated.
    pub(crate) fn eval_feature_expr(&mut self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Ident(name) => self.feature_enabled(name, expr.span),
            ExprKind::Unary {
                op: UnaryOp::LogNot,
                expr: sub,
            } => !self.eval_feature_expr(sub),
            ExprKind::Binary {
                op: op @ (BinaryOp::BitAnd | BinaryOp::BitOr),
                lhs,
                rhs,
            } => {
                let (l, r) = (self.eval_feature_expr(lhs), self.eval_feature_expr(rhs));
                if *op == BinaryOp::BitAnd {
                    l && r
                } else {
                    l || r
                }
            }
            _ => false,
        }
    }

    pub(crate) fn eval_const_int(&mut self, expr: &Expr) -> Option<i128> {
        match self.eval_const_expr(expr)? {
            ConstVal::Int(n) => Some(n),
            ConstVal::Uint(n) => Some(n as i128),
            ConstVal::Bool(b) => Some(i128::from(b)),
            _ => None,
        }
    }

    pub(crate) fn eval_const_expr(&mut self, expr: &Expr) -> Option<ConstVal> {
        match &expr.kind {
            ExprKind::IntLit(v, suf) => {
                let is_unsigned = matches!(
                    suf,
                    crate::c3::token::IntSuffix::U8
                        | crate::c3::token::IntSuffix::U16
                        | crate::c3::token::IntSuffix::U32
                        | crate::c3::token::IntSuffix::U64
                        | crate::c3::token::IntSuffix::U128
                        | crate::c3::token::IntSuffix::Unsigned
                        | crate::c3::token::IntSuffix::UnsignedLong
                ) || *v > i128::MAX as u128;
                if is_unsigned {
                    Some(ConstVal::Uint(*v))
                } else {
                    Some(ConstVal::Int(*v as i128))
                }
            }
            ExprKind::FloatLit(v, _) => Some(ConstVal::Float(*v)),
            ExprKind::BoolLit(b) => Some(ConstVal::Bool(*b)),
            ExprKind::CharLit(v, _) => Some(ConstVal::Int(i128::from(*v))),
            ExprKind::StringLit(b) | ExprKind::BytesLit(b) => Some(ConstVal::String(b.clone())),
            ExprKind::Null => Some(ConstVal::Null),
            ExprKind::Ident(name) => {
                if name.starts_with('#')
                    && let Some(binding) = self
                        .macro_expr_frames
                        .iter()
                        .rev()
                        .find_map(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.eval_const_expr(&binding.expr)
                    });
                }
                if !self.in_defined_probe && self.ct_uninit_vars.contains(name) {
                    self.err(
                        expr.span,
                        format!("The compile time variable '{name}' has not been initialized yet."),
                    );
                    return None;
                }
                if !self.in_defined_probe && self.ct_uninit_types.contains(name) {
                    self.err(expr.span, format!("You need to assign a type to '{name}'."));
                    return None;
                }
                if let Some(cv) = self.ct_var_env.get(name) {
                    return Some(cv.clone());
                }
                if let Some(cv) = self.generic_const_env.get(name) {
                    return Some(cv.clone());
                }
                if let Some((super::ScopeBinding::Local(lid), _)) = self.lookup_scope(name)
                    && let Some(cv) = self.local_const_vals.get(&lid)
                {
                    return Some(cv.clone());
                }
                if let Some((_, cv)) = self.lookup_const_in_scope(name) {
                    return Some(cv);
                }
                if let Some(fid) = self.lookup_fault_in_scope(name) {
                    return Some(ConstVal::Fault(fid.0));
                }
                if let Some(&tid) = self
                    .ct_type_env
                    .get(name)
                    .or_else(|| self.generic_type_env.get(name))
                {
                    return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
                }
                if let Some(tid) = self.lookup_type_in_scope(name) {
                    return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
                }
                None
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => self.eval_const_path_expr(segments, generic_args, expr.span),
            ExprKind::TypedInit { ty, elems } => {
                let target = self.resolve_typed_init_target(ty, elems);
                self.eval_const_for_type(expr, target)
            }
            ExprKind::Assign { .. } => self.eval_const_assign_expr(expr),
            ExprKind::TypeProp { ty, prop } => {
                let tid = self.resolve_type(ty);
                self.eval_type_prop_const(tid, prop)
            }
            ExprKind::TypePropEval { ty, prop_expr } => {
                let tid = self.resolve_type(ty);
                let prop = self.eval_const_str_name(prop_expr)?;
                self.eval_type_prop_const(tid, &prop)
            }
            ExprKind::CtSizeof(inner) => {
                let tid = self.resolve_type_or_expr_type(inner);
                Some(ConstVal::Int(i128::from(self.types.size_of(tid))))
            }
            ExprKind::CtAlignof(inner) => {
                let tid = self.resolve_type_or_expr_type(inner);
                Some(ConstVal::Int(i128::from(self.types.align_of(tid))))
            }
            ExprKind::CtDefined(inner) => Some(ConstVal::Bool(
                inner.iter().all(|e| self.eval_is_defined(e)),
            )),
            ExprKind::CtStringify(inner) => self
                .stringify_hash_param(inner)
                .map(|t| ConstVal::String(t.into_bytes())),
            ExprKind::CtNameof(inner) => {
                let text = match &inner.kind {
                    ExprKind::Ident(s) => s.clone(),
                    ExprKind::Path { segments, .. } => segments.join("::"),
                    _ => String::from("<expr>"),
                };
                Some(ConstVal::String(text.into_bytes()))
            }
            ExprKind::CtFeature(feat_e) => Some(ConstVal::Bool(self.eval_feature_expr(feat_e))),
            ExprKind::CtEmbed(path_e) => {
                if let Some(ConstVal::String(bytes)) = self.eval_const_expr(path_e)
                    && let Ok(path) = core::str::from_utf8(&bytes)
                    && let Some(data) = self.embedded_files.get(path)
                {
                    return Some(ConstVal::Bytes(data.clone()));
                }
                None
            }
            ExprKind::CtVacount => {
                let n = self
                    .macro_va_frames
                    .last()
                    .map(|f| f.args.len() as i128)
                    .unwrap_or(0);
                Some(ConstVal::Int(n))
            }
            ExprKind::CtVaarg(idx_e) => {
                let raw_idx = self.eval_const_int(idx_e)?;
                let idx = usize::try_from(raw_idx).ok()?;
                let frame = self.macro_va_frames.pop()?;
                let saved_mod = core::mem::replace(&mut self.cur_mod, frame.caller_mod.clone());
                let res = frame
                    .args
                    .get(idx)
                    .cloned()
                    .and_then(|arg| self.eval_const_expr(&arg));
                self.cur_mod = saved_mod;
                self.macro_va_frames.push(frame);
                res
            }
            ExprKind::Unary { op, expr: sub } => {
                if *op == UnaryOp::AddrOf {
                    return self.eval_const_addr_of_symbol(sub);
                }
                if *op == UnaryOp::TempAddrOf {
                    if !self.in_global_init {
                        return None;
                    }
                    return self.eval_const_typed(expr).map(|(_, cv)| cv);
                }
                if *op == UnaryOp::MaybeDeref {
                    let (src_ty, v) = self.eval_const_typed(sub)?;
                    if matches!(self.types.get(src_ty).kind, TypeKind::Ptr(_)) {
                        if let ConstVal::String(b) | ConstVal::Bytes(b) = v {
                            let elem = self.types.ptr_elem(src_ty).unwrap_or(TypeId::CHAR);
                            return self.decode_const_elem(&b, 0, elem);
                        }
                        return None;
                    }
                    return Some(v);
                }
                if *op == UnaryOp::Deref {
                    let (src_ty, v) = self.eval_const_typed(sub)?;
                    if matches!(v, ConstVal::Null) {
                        self.err(
                            sub.span,
                            "This value is known to be null so you cannot dereference it.",
                        );
                        return None;
                    }
                    if let ConstVal::String(b) | ConstVal::Bytes(b) = v {
                        let elem = self.types.ptr_elem(src_ty).unwrap_or(TypeId::CHAR);
                        return self.decode_const_elem(&b, 0, elem);
                    }
                    return None;
                }
                if matches!(
                    op,
                    UnaryOp::PreInc | UnaryOp::PostInc | UnaryOp::PreDec | UnaryOp::PostDec
                ) && let ExprKind::Ident(ref name) = sub.kind
                    && name.starts_with('$')
                    && let Some(old_v) = self.ct_var_env.get(name).cloned()
                {
                    let delta: i128 = if matches!(op, UnaryOp::PreInc | UnaryOp::PostInc) {
                        1
                    } else {
                        -1
                    };
                    let new_v = match old_v {
                        ConstVal::Int(n) => ConstVal::Int(n.wrapping_add(delta)),
                        ConstVal::Uint(n) => ConstVal::Uint(n.wrapping_add(delta as u128)),
                        _ => return None,
                    };
                    self.ct_var_env.insert(name.clone(), new_v.clone());
                    return Some(if matches!(op, UnaryOp::PostInc | UnaryOp::PostDec) {
                        old_v
                    } else {
                        new_v
                    });
                }
                let v = self.eval_const_expr(sub)?;
                match (op, v) {
                    (UnaryOp::Neg, ConstVal::Int(n)) => Some(ConstVal::Int(n.wrapping_neg())),
                    (UnaryOp::Neg, ConstVal::Uint(n)) => {
                        Some(ConstVal::Int((n as i128).wrapping_neg()))
                    }
                    (UnaryOp::Neg, ConstVal::Float(f)) => Some(ConstVal::Float(-f)),
                    (UnaryOp::Pos, v) => Some(v),
                    (UnaryOp::BitNot, ConstVal::Int(n)) => Some(ConstVal::Int(!n)),
                    (UnaryOp::BitNot, ConstVal::Uint(n)) => Some(ConstVal::Uint(!n)),
                    (UnaryOp::BitNot, ConstVal::Bytes(b)) => {
                        Some(ConstVal::Bytes(b.into_iter().map(|x| !x).collect()))
                    }
                    (UnaryOp::LogNot, v) => Some(ConstVal::Bool(!super::const_is_truthy(&v))),
                    _ => None,
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                // Short-circuit compile-time `&&&` and `|||` without evaluating `rhs`.
                if matches!(op, BinaryOp::CtAnd | BinaryOp::CtOr) {
                    let lv = self.eval_const_expr(lhs)?;
                    let lt = super::const_is_truthy(&lv);
                    if *op == BinaryOp::CtAnd && !lt {
                        return Some(ConstVal::Bool(false));
                    }
                    if *op == BinaryOp::CtOr && lt {
                        return Some(ConstVal::Bool(true));
                    }
                    let rv = self.eval_const_expr(rhs)?;
                    return Some(ConstVal::Bool(super::const_is_truthy(&rv)));
                }
                if *op == BinaryOp::CtConcat {
                    return self.eval_const_ct_concat(lhs, rhs).map(|(_, v)| v);
                }
                let (lty, lv) = self.eval_const_typed(lhs)?;
                let rv = if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
                    && matches!(rhs.kind, ExprKind::InitList(_))
                {
                    self.eval_const_for_type(rhs, lty)?
                } else {
                    self.eval_const_operand_of(lty, rhs)?
                };
                if let Some((_, ptr_cv)) = self.eval_const_ptr_offset(*op, lty, &lv, rhs, &rv) {
                    return Some(ptr_cv);
                }
                if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
                    && let Some(eq) = self.eval_const_global_val_eq(&lv, &rv)
                {
                    let res = if *op == BinaryOp::Eq { eq } else { !eq };
                    return Some(ConstVal::Bool(res));
                }
                eval_const_binop(*op, lv, rv)
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            }
            | ExprKind::CtTernary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cv = self.eval_const_expr(cond)?;
                if super::const_is_truthy(&cv) {
                    self.eval_const_expr(then_expr)
                } else {
                    self.eval_const_expr(else_expr)
                }
            }
            ExprKind::Cast { ty, expr: sub } => {
                let target = if let crate::c3::ast::TypeExprKind::InferredArray(ref ete) = ty.kind {
                    let ety = self.resolve_type(ete);
                    let mut len = self.infer_init_array_len(sub);
                    if len == 0
                        && !matches!(sub.kind, ExprKind::InitList(_))
                        && let Some((sty, _)) = self.eval_const_typed(sub)
                        && let Some((_, n)) = self.types.array_info(sty)
                    {
                        len = n;
                    }
                    let checked = self.check_inferred_seq_len(len, false, ty.span);
                    self.types.make_array(ety, checked)
                } else {
                    self.resolve_type(ty)
                };
                if matches!(sub.kind, ExprKind::InitList(_)) {
                    return self.eval_const_for_type(sub, target);
                }
                let (src_ty, v) = self.eval_const_typed(sub)?;
                if let ConstVal::List(ref items) = v {
                    self.validate_ct_list_cast(items, target, expr.span);
                }
                self.cast_const_val_from(Some(src_ty), v, target)
            }
            ExprKind::InitList(elems) => {
                if elems.iter().any(|el| el.designator.is_some()) {
                    return None;
                }
                let mut vals = Vec::with_capacity(elems.len());
                for el in elems {
                    vals.push(self.eval_const_expr(&el.value)?);
                }
                Some(ConstVal::List(vals))
            }
            ExprKind::Index {
                base,
                index,
                from_end,
            } => {
                let (base_ty, bv) = self.eval_const_typed(base)?;
                let idx = self.eval_const_int(index)?;
                let idx = usize::try_from(idx).ok()?;
                match bv {
                    ConstVal::List(items) => {
                        let i = if *from_end {
                            items.len().checked_sub(idx)?
                        } else {
                            idx
                        };
                        items.get(i).cloned()
                    }
                    ConstVal::String(b) | ConstVal::Bytes(b) => {
                        let elem_ty = self
                            .types
                            .vector_info(base_ty)
                            .map(|(e, _)| e)
                            .or_else(|| self.types.array_info(base_ty).map(|(e, _)| e))
                            .or_else(|| self.types.slice_elem(base_ty))
                            .unwrap_or(TypeId::CHAR);
                        let esz = self.types.size_of(elem_ty).max(1) as usize;
                        let count = b.len() / esz;
                        let i = if *from_end {
                            count.checked_sub(idx)?
                        } else {
                            idx
                        };
                        self.decode_const_elem(&b, i, elem_ty)
                    }
                    _ => None,
                }
            }
            ExprKind::Slice {
                base,
                start,
                end,
                is_len,
                start_from_end,
                end_from_end,
            } => {
                let (base_ty, bv) = self.eval_const_typed(base)?;
                match bv {
                    ConstVal::String(b) | ConstVal::Bytes(b) => {
                        let is_str = matches!(
                            self.types.get(self.types.unwrap_distinct(base_ty)).kind,
                            TypeKind::Slice(e) if e == TypeId::CHAR
                        );
                        let elem_ty = self
                            .types
                            .vector_info(base_ty)
                            .map(|(e, _)| e)
                            .or_else(|| self.types.array_info(base_ty).map(|(e, _)| e))
                            .or_else(|| self.types.slice_elem(base_ty))
                            .unwrap_or(TypeId::CHAR);
                        let esz = self.types.size_of(elem_ty).max(1) as usize;
                        let total = b.len() / esz;
                        let (lo, hi) = self.eval_const_slice_bounds(
                            total,
                            start.as_deref(),
                            end.as_deref(),
                            *is_len,
                            *start_from_end,
                            *end_from_end,
                        )?;
                        let sliced = b[lo * esz..hi * esz].to_vec();
                        if is_str {
                            Some(ConstVal::String(sliced))
                        } else {
                            Some(ConstVal::Bytes(sliced))
                        }
                    }
                    ConstVal::List(items) => {
                        let (lo, hi) = self.eval_const_slice_bounds(
                            items.len(),
                            start.as_deref(),
                            end.as_deref(),
                            *is_len,
                            *start_from_end,
                            *end_from_end,
                        )?;
                        Some(ConstVal::List(items[lo..hi].to_vec()))
                    }
                    ConstVal::Null if !*start_from_end && !*end_from_end => {
                        let lo = match start.as_deref() {
                            None => 0i128,
                            Some(se) => self.eval_const_int(se)?,
                        };
                        if lo != 0 {
                            return None;
                        }
                        let ee = end.as_deref()?;
                        let ev = self.eval_const_int(ee)?;
                        let len = if *is_len {
                            u64::try_from(ev).ok()?
                        } else {
                            u64::try_from(ev.checked_add(1)?).ok()?
                        };
                        Some(ConstVal::GlobalSlice { gid: u32::MAX, len })
                    }
                    _ => None,
                }
            }
            ExprKind::Field { base, name } => match self.fold_const_member_read(expr) {
                Some(read) => read.map(|(_, v)| v),
                None => self.eval_const_field(base, name),
            },
            ExprKind::FieldEval { base, name_expr } => {
                let name = if let Some(s) = self.eval_const_str_name(name_expr) {
                    s
                } else if let Some(ConstVal::Member {
                    owner_ty,
                    field_idx,
                }) = self.eval_const_expr(name_expr)
                    && let Some(ConstVal::String(b)) =
                        self.eval_member_prop(owner_ty, field_idx, "name")
                {
                    String::from_utf8(b).ok()?
                } else {
                    return None;
                };
                self.eval_const_field(base, &name)
            }
            ExprKind::Lambda {
                ret,
                params,
                attrs,
                body,
            } => {
                if ret.is_none() || params.iter().any(|p| p.ty.is_none()) {
                    return None;
                }
                let te = self.check_lambda(ret.as_ref(), params, attrs, body, None, expr.span);
                match te.kind {
                    crate::c3::hir::TypedExprKind::FnRef(fid) => Some(ConstVal::Fn(fid.0)),
                    _ => None,
                }
            }
            ExprKind::BuiltinCall { name, args } => self.eval_builtin_const(name, args, expr.span),
            ExprKind::Call { callee, args, .. } => {
                self.eval_const_call_expr(callee, args, expr.span)
            }
            ExprKind::Lengthof(sub) => {
                if let ExprKind::InitList(elems) = &sub.kind
                    && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                {
                    return Some(ConstVal::Int(elems.len() as i128));
                }
                let ty = self.resolve_type_or_expr_type(sub);
                let (_, len) =
                    (self.types.array_info(ty)).or_else(|| self.types.vector_info(ty))?;
                Some(ConstVal::Int(i128::from(len)))
            }
            _ => None,
        }
    }

    fn eval_const_path_expr(
        &mut self,
        segments: &[String],
        generic_args: &[crate::c3::ast::GenericArg],
        span: crate::c3::span::Span,
    ) -> Option<ConstVal> {
        if !generic_args.is_empty() {
            if segments.len() == 1 {
                let name = &segments[0];
                if let Some((owner_mod, item_name)) = self.find_generic_item_in_scope(name)
                    && let Some(inst) =
                        self.instantiate_generic_item(&owner_mod, &item_name, generic_args, span)
                    && let Some(m) = self.modules.get(&inst)
                {
                    if let Some(&id) = m.consts.get(&item_name) {
                        return self.resolve_const(id).map(|(_, v)| v);
                    }
                    if let Some(&tid) = m.types.get(&item_name) {
                        return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
                    }
                    if let Some(&fid) = m.fns.get(&item_name) {
                        return Some(ConstVal::Fn(fid.0));
                    }
                }
            } else if segments.len() >= 2 {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                if let Some((owner_mod, item_name)) =
                    self.find_generic_item_qualified(&prefix, leaf)
                    && let Some(inst) =
                        self.instantiate_generic_item(&owner_mod, &item_name, generic_args, span)
                    && let Some(m) = self.modules.get(&inst)
                {
                    if let Some(&id) = m.consts.get(&item_name) {
                        return self.resolve_const(id).map(|(_, v)| v);
                    }
                    if let Some(&tid) = m.types.get(&item_name) {
                        return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
                    }
                    if let Some(&fid) = m.fns.get(&item_name) {
                        return Some(ConstVal::Fn(fid.0));
                    }
                }
                if let Some(tmpl) = self.find_generic_template(&prefix)
                    && let Some(inst) = self.instantiate_generic_module_for_symbol(
                        &tmpl,
                        Some(leaf),
                        generic_args,
                        span,
                    )
                    && let Some(m) = self.modules.get(&inst)
                {
                    if let Some(&id) = m.consts.get(leaf) {
                        return self.resolve_const(id).map(|(_, v)| v);
                    }
                    if let Some(&tid) = m.types.get(leaf) {
                        return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
                    }
                    if let Some(&fid) = m.fns.get(leaf) {
                        return Some(ConstVal::Fn(fid.0));
                    }
                }
            }
            return None;
        }
        if segments.len() == 2 && segments[0] == "untypedlist" {
            return self.eval_type_prop_const(TypeId::CT_UNTYPED_LIST, &segments[1]);
        }
        if segments.len() >= 2 {
            let prefix = segments[..segments.len() - 1].join("::");
            let leaf = segments.last().unwrap();
            if let Some((_, cv)) = self.lookup_const_qualified(&prefix, leaf) {
                return Some(cv);
            }
            if let Some(fid) = self.lookup_fault_qualified(&prefix, leaf) {
                return Some(ConstVal::Fault(fid.0));
            }
            if let Some((_, tid)) = self.lookup_type_qualified_with_mod(&prefix, leaf) {
                return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
            }
        }
        None
    }

    pub(crate) fn eval_const_addr_of_symbol(&mut self, sub: &Expr) -> Option<ConstVal> {
        match &sub.kind {
            ExprKind::Ident(name) => {
                if let Some(gid) = self.lookup_global_in_scope(name) {
                    if self
                        .globals
                        .get(gid.0 as usize)
                        .is_some_and(|g| g.is_tlocal)
                    {
                        return None;
                    }
                    return Some(ConstVal::GlobalAddr {
                        gid: gid.0,
                        offset: 0,
                    });
                }
                if let Some(fid) = self.lookup_fn_in_scope(name) {
                    return Some(ConstVal::Fn(fid.0));
                }
                if let Some((_, id)) = self.find_const_in_scope(name) {
                    let gid = self.const_addr_storage(id)?;
                    return Some(ConstVal::GlobalAddr {
                        gid: gid.0,
                        offset: 0,
                    });
                }
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if !generic_args.is_empty() {
                    if let Some(ConstVal::Fn(fid)) =
                        self.eval_const_path_expr(segments, generic_args, sub.span)
                    {
                        return Some(ConstVal::Fn(fid));
                    }
                } else if segments.len() >= 2 {
                    let prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if let Some((_, gid)) = self.lookup_global_qualified_with_mod(&prefix, leaf) {
                        if self
                            .globals
                            .get(gid.0 as usize)
                            .is_some_and(|g| g.is_tlocal)
                        {
                            return None;
                        }
                        return Some(ConstVal::GlobalAddr {
                            gid: gid.0,
                            offset: 0,
                        });
                    }
                    if let Some((_, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                        return Some(ConstVal::Fn(fid.0));
                    }
                    if let Some((_, id)) = self.find_const_qualified(&prefix, leaf) {
                        let gid = self.const_addr_storage(id)?;
                        return Some(ConstVal::GlobalAddr {
                            gid: gid.0,
                            offset: 0,
                        });
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn eval_const_assign_expr(&mut self, expr: &Expr) -> Option<ConstVal> {
        let ExprKind::Assign { lhs, .. } = &expr.kind else {
            return None;
        };
        let target_ct: Option<(String, Option<(Expr, bool)>)> = match &lhs.kind {
            ExprKind::Ident(n) if n.starts_with('$') && self.ct_var_env.contains_key(n) => {
                Some((n.clone(), None))
            }
            ExprKind::Index {
                base,
                index,
                from_end,
            } => {
                if let ExprKind::Ident(n) = &base.kind
                    && n.starts_with('$')
                    && self.ct_var_env.contains_key(n)
                {
                    Some((n.clone(), Some((index.as_ref().clone(), *from_end))))
                } else {
                    None
                }
            }
            _ => None,
        };
        let (name, idx_opt) = target_ct?;
        self.exec_ct_step(expr);
        if let Some((idx_e, from_end)) = idx_opt {
            let synth = Expr {
                kind: ExprKind::Index {
                    base: Box::new(Expr {
                        kind: ExprKind::Ident(name),
                        span: lhs.span,
                    }),
                    index: Box::new(idx_e),
                    from_end,
                },
                span: lhs.span,
            };
            self.eval_const_expr(&synth)
        } else {
            self.ct_var_env.get(&name).cloned()
        }
    }

    fn eval_const_call_expr(
        &mut self,
        callee: &Expr,
        args: &[crate::c3::ast::CallArg],
        span: crate::c3::span::Span,
    ) -> Option<ConstVal> {
        if let ExprKind::Field { base, name } = &callee.kind
            && matches!(name.as_str(), "has_tag" | "tagof" | "get_tag")
            && args.len() == 1
            && let Some(cv) = self.eval_expr_tag_query(base, name, &args[0].value)
        {
            return Some(cv);
        }
        if let ExprKind::TypeProp { ty, prop } = &callee.kind
            && matches!(prop.as_str(), "has_tag" | "tagof" | "get_tag")
            && args.len() == 1
        {
            let tid = self.resolve_type(ty);
            return self.eval_type_tag_query(tid, prop, &args[0].value);
        }
        if let ExprKind::Ident(ref name) = callee.kind
            && name == "$reflect"
            && args.len() == 1
        {
            let err_mark = self.errors.len();
            if let Some(m @ ConstVal::Member { .. }) = self.eval_const_expr(&args[0].value)
                && self.errors.len() == err_mark
            {
                return Some(m);
            }
            self.errors.truncate(err_mark);
            let tid = self.resolve_typeof_preserving_fn(&args[0].value);
            return Some(ConstVal::Typeid(self.types.stable_typeid(tid)));
        }
        if let ExprKind::Ident(ref name) = callee.kind
            && name == "bitcast"
            && args.len() == 2
            && !self
                .modules
                .get(&self.cur_mod)
                .is_some_and(|m| m.macros.contains_key("bitcast"))
        {
            let (src_ty, val) = self.eval_const_typed(&args[0].value)?;
            let target = self.resolve_type_or_expr_type(&args[1].value);
            return self.eval_const_bitcast(Some(src_ty), val, target);
        }
        if args.len() == 1
            && let ExprKind::TypeProp { ty, prop } = &callee.kind
            && prop == "is_generic"
        {
            let tid = self.resolve_type(ty);
            return Some(ConstVal::Bool(
                self.validate_and_eval_is_generic(tid, &args[0].value),
            ));
        }
        if args.len() == 1
            && let Some(enum_ty) = self.resolve_enum_type_prop_callee(callee, "from_ordinal")
            && let Some((arg_ty, arg)) = self.eval_const_typed(&args[0].value)
            && let Some(lanes) = self.const_vector_lanes(arg_ty, &arg)
            && let TypeKind::Enum(ref el) = self.types.get(enum_ty).kind.clone()
        {
            let max_ord = el.variants.len().saturating_sub(1);
            let mut out = Vec::with_capacity(lanes.len());
            for lane in lanes {
                let ord = match lane {
                    ConstVal::Int(v) => v,
                    ConstVal::Uint(u) => i128::try_from(u).unwrap_or(i128::MAX),
                    _ => return None,
                };
                let Some(v) = usize::try_from(ord).ok().and_then(|i| el.variants.get(i)) else {
                    let msg = if ord < 0 {
                        String::from("'from_ordinal' doesn't work on negative numbers.")
                    } else {
                        format!("The ordinal '{ord}' exceeds the max ordinal '{max_ord}'.")
                    };
                    self.err(args[0].span, msg);
                    return None;
                };
                out.push(ConstVal::Int(v.value));
            }
            let vty = self.types.vector_with_elem(arg_ty, enum_ty);
            self.last_ct_ret_ty = vty;
            return Some(match vty {
                Some(vty) => self.const_vector(vty, out),
                None => ConstVal::List(out),
            });
        }
        if args.len() == 1
            && let Some(enum_ty) = self.resolve_enum_type_prop_callee(callee, "from_ordinal")
            && let Some(ord) = self.eval_const_int(&args[0].value)
            && let TypeKind::Enum(ref el) = self.types.get(enum_ty).kind.clone()
        {
            if ord < 0 {
                self.err(
                    args[0].span,
                    "'from_ordinal' doesn't work on negative numbers.",
                );
                return None;
            }
            if let Ok(ord_idx) = usize::try_from(ord)
                && let Some(v) = el.variants.get(ord_idx)
            {
                return Some(ConstVal::Int(v.value));
            }
            let max_ord = el.variants.len().saturating_sub(1);
            self.err(
                args[0].span,
                format!("The ordinal '{ord}' exceeds the max ordinal '{max_ord}'."),
            );
            return None;
        }
        if self.macro_depth < 32
            && let ExprKind::Field { base, name } = &callee.kind
            && let Some(cv) = self.eval_const_method_macro_call(base, name, args)
        {
            return Some(cv);
        }
        if self.macro_depth < 32
            && let Some((mmod, mdecl)) = self.resolve_macro_callee(callee, span)
        {
            return self.eval_ct_macro_call(&mmod, &mdecl, args);
        }
        None
    }

    fn eval_const_method_macro_call(
        &mut self,
        receiver: &Expr,
        method: &str,
        args: &[crate::c3::ast::CallArg],
    ) -> Option<ConstVal> {
        if self.macro_depth >= 32 {
            return None;
        }
        let rty = if let Some(tid) = self.try_resolve_expr_as_type_id(receiver) {
            tid
        } else if let Some((t, _)) = self.eval_const_typed(receiver) {
            t
        } else {
            return None;
        };
        let mut cands = alloc::vec![rty];
        let unw = self.types.unwrap_distinct(rty);
        if unw != rty {
            cands.push(unw);
        }
        for (_, anc) in self.types.inline_ancestors(rty) {
            if !cands.contains(&anc) {
                cands.push(anc);
            }
        }
        if unw != rty {
            for (_, anc) in self.types.inline_ancestors(unw) {
                if !cands.contains(&anc) {
                    cands.push(anc);
                }
            }
        }
        if let TypeKind::Ptr(elem) = self.types.get(rty).kind
            && !cands.contains(&elem)
        {
            cands.push(elem);
        }
        let mut found: Option<(String, crate::c3::ast::MacroDecl)> = None;
        for cand in cands {
            if let Some((mmod, _, mdecl)) = self
                .macro_methods
                .get(&(cand, String::from(method)))
                .cloned()
            {
                found = Some((mmod, mdecl));
                break;
            }
        }
        let (mmod, mdecl) = found?;
        let mut full_args = Vec::with_capacity(args.len() + 1);
        full_args.push(crate::c3::ast::CallArg {
            name: None,
            name_expr: None,
            value: receiver.clone(),
            is_splat: false,
            span: receiver.span,
            text: String::new(),
        });
        full_args.extend_from_slice(args);
        self.eval_ct_macro_call(&mmod, &mdecl, &full_args)
    }

    fn eval_ct_macro_call(
        &mut self,
        mmod: &str,
        mdecl: &crate::c3::ast::MacroDecl,
        args: &[crate::c3::ast::CallArg],
    ) -> Option<ConstVal> {
        let err_mark = self.errors.len();
        let res = self.eval_ct_macro_call_inner(mmod, mdecl, args);
        if res.is_none() {
            self.errors.truncate(err_mark);
        }
        res
    }

    fn eval_ct_macro_call_inner(
        &mut self,
        mmod: &str,
        mdecl: &crate::c3::ast::MacroDecl,
        args: &[crate::c3::ast::CallArg],
    ) -> Option<ConstVal> {
        use crate::c3::ast::{FnBody, MacroParamKind};
        let eff_mmod_owned: String;
        let mmod = if mmod == "__prelude__" {
            eff_mmod_owned = self
                .prelude_macro_origin
                .get(&mdecl.name)
                .cloned()
                .unwrap_or_else(|| String::from(mmod));
            eff_mmod_owned.as_str()
        } else {
            mmod
        };
        let mut new_vars: Vec<(String, Option<TypeId>, ConstVal)> = Vec::new();
        let mut new_types = Vec::new();
        let mut expr_frame: alloc::collections::BTreeMap<String, Option<super::MacroExprBinding>> =
            alloc::collections::BTreeMap::new();
        let caller_scope_depth = self.scopes.len();
        let caller_ret_depth = self.macro_ret_stack.len();
        let caller_owner_depth = self.macro_owner_stack.len();
        let caller_mod = self.cur_mod.clone();
        let is_splat_arg_defined = |this: &Self, a: &crate::c3::ast::CallArg| -> bool {
            if !a.is_splat {
                return true;
            }
            let ExprKind::Ident(ref name) = a.value.kind else {
                return true;
            };
            !this.macro_unbound_ellipsis_params.contains(name)
                && (this.lookup_scope(name).is_some()
                    || this.lookup_global_in_scope(name).is_some()
                    || this.find_const_in_scope(name).is_some()
                    || this.ct_var_env.contains_key(name)
                    || this
                        .macro_expr_frames
                        .iter()
                        .rev()
                        .find_map(|f| f.get(name))
                        .is_some_and(|o| o.is_some())
                    || this.lookup_fn_in_scope(name).is_some())
        };
        let mut param_args: Vec<Option<&crate::c3::ast::CallArg>> =
            alloc::vec![None; mdecl.params.len()];
        let mut vararg_typed_args: Vec<&crate::c3::ast::CallArg> = Vec::new();
        let mut extra_va_args: Vec<&crate::c3::ast::CallArg> = Vec::new();
        let mut pos_pi = 0usize;
        let mut ai = 0usize;
        while ai < args.len() {
            while pos_pi < mdecl.params.len() && param_args[pos_pi].is_some() {
                pos_pi += 1;
            }
            let a = &args[ai];
            if let Some(ref aname) = a.name {
                if let Some((pi, _)) = mdecl.params.iter().enumerate().find(|(_, p)| {
                    p.name == *aname || p.name.strip_prefix(['#', '$', '&']) == Some(aname.as_str())
                }) && is_splat_arg_defined(self, a)
                {
                    param_args[pi] = Some(a);
                }
                ai += 1;
                continue;
            }
            if pos_pi < mdecl.params.len() && mdecl.params[pos_pi].is_vararg_typed {
                while ai < args.len() && args[ai].name.is_none() {
                    if is_splat_arg_defined(self, &args[ai]) {
                        vararg_typed_args.push(&args[ai]);
                    }
                    ai += 1;
                }
                pos_pi += 1;
                continue;
            }
            ai += 1;
            if !is_splat_arg_defined(self, a) {
                continue;
            }
            while pos_pi < mdecl.params.len()
                && (param_args[pos_pi].is_some() || mdecl.params[pos_pi].is_kw_only)
            {
                pos_pi += 1;
            }
            if pos_pi < mdecl.params.len() && !mdecl.params[pos_pi].is_vararg_typed {
                param_args[pos_pi] = Some(a);
                pos_pi += 1;
            } else {
                extra_va_args.push(a);
            }
        }

        let mut new_unbound_ellipsis: alloc::collections::BTreeSet<String> =
            alloc::collections::BTreeSet::new();
        for (pi, mp) in mdecl.params.iter().enumerate() {
            if mp.is_vararg_typed {
                let saved_m = core::mem::replace(&mut self.cur_mod, String::from(mmod));
                let elem_ty = mp
                    .ty
                    .as_ref()
                    .map(|t| self.resolve_type(t))
                    .unwrap_or(TypeId::INT);
                self.cur_mod = saved_m;
                let slice_ty = self.types.make_slice(elem_ty);
                let mut items = Vec::new();
                for va in &vararg_typed_args {
                    if va.is_splat {
                        if let Some(ConstVal::List(sub)) = self.eval_const_expr(&va.value) {
                            items.extend(sub);
                        } else {
                            return None;
                        }
                    } else {
                        items.push(self.eval_const_expr(&va.value)?);
                    }
                }
                new_vars.push((mp.name.clone(), Some(slice_ty), ConstVal::List(items)));
                continue;
            }
            let bound_arg = param_args[pi];
            match mp.kind {
                MacroParamKind::CtType => {
                    let tid = if let Some(a) = bound_arg {
                        self.resolve_type_or_expr_type(&a.value)
                    } else {
                        let def = mp.default.as_ref()?;
                        let saved_m = core::mem::replace(&mut self.cur_mod, String::from(mmod));
                        let t = self.resolve_type_or_expr_type(def);
                        self.cur_mod = saved_m;
                        t
                    };
                    new_types.push((mp.name.clone(), tid));
                }
                MacroParamKind::Expr => {
                    if let Some(a) = bound_arg {
                        expr_frame.insert(
                            mp.name.clone(),
                            Some(super::MacroExprBinding {
                                expr: a.value.clone(),
                                text: a.text.clone(),
                                caller_scope_depth,
                                caller_ret_depth,
                                caller_owner_depth,
                                eval_mod: caller_mod.clone(),
                                snapshot: None,
                            }),
                        );
                    } else if let Some(ref def) = mp.default {
                        expr_frame.insert(
                            mp.name.clone(),
                            Some(super::MacroExprBinding {
                                expr: def.clone(),
                                text: mp.default_text.clone(),
                                caller_scope_depth: 0,
                                caller_ret_depth,
                                caller_owner_depth,
                                eval_mod: String::from(mmod),
                                snapshot: None,
                            }),
                        );
                    } else {
                        expr_frame.insert(mp.name.clone(), None);
                    }
                }
                MacroParamKind::CtValue | MacroParamKind::Normal => {
                    if bound_arg.is_none() && mp.default.is_none() && mp.is_optional_ellipsis {
                        new_unbound_ellipsis.insert(mp.name.clone());
                        continue;
                    }
                    let saved_m = core::mem::replace(&mut self.cur_mod, String::from(mmod));
                    let pty = mp.ty.as_ref().map(|t| self.resolve_type(t));
                    self.cur_mod = saved_m;
                    let (vty, val) = if let Some(a) = bound_arg {
                        if let (Some(pt), ExprKind::Ident(vn)) = (pty, &a.value.kind)
                            && let Some(ev) = self.lookup_enum_variant_const(pt, vn)
                        {
                            (Some(pt), ev)
                        } else if let Some((ety, cv)) = self.eval_const_typed(&a.value) {
                            (pty.or(Some(ety)), cv)
                        } else {
                            (pty, self.eval_const_expr(&a.value)?)
                        }
                    } else {
                        let def = mp.default.as_ref()?;
                        let saved_m = core::mem::replace(&mut self.cur_mod, String::from(mmod));
                        let v = if let (Some(pt), ExprKind::Ident(vn)) = (pty, &def.kind)
                            && let Some(ev) = self.lookup_enum_variant_const(pt, vn)
                        {
                            Some((Some(pt), ev))
                        } else if let Some((ety, cv)) = self.eval_const_typed(def) {
                            Some((pty.or(Some(ety)), cv))
                        } else {
                            self.eval_const_expr(def).map(|cv| (pty, cv))
                        };
                        self.cur_mod = saved_m;
                        v?
                    };
                    new_vars.push((mp.name.clone(), vty, val));
                }
                MacroParamKind::Ref => return None,
            }
        }
        let va_exprs: Vec<Expr> = if mdecl.is_variadic || !extra_va_args.is_empty() {
            let mut out = Vec::new();
            for a in &extra_va_args {
                if a.is_splat {
                    let items = self.eval_ct_iterable(&a.value);
                    for item in items {
                        if let Some(e) = const_val_to_ast_expr(&item, a.span) {
                            out.push(e);
                        }
                    }
                } else {
                    out.push(a.value.clone());
                }
            }
            out
        } else {
            Vec::new()
        };
        if self.macro_depth >= 64 {
            let msg = "Failure evaluating macro, max call depth reached.";
            if self.in_defined_probe {
                self.err(mdecl.span, msg);
            } else {
                self.fatal_err(mdecl.span, msg);
            }
            return None;
        }
        let saved_mod = core::mem::replace(&mut self.cur_mod, String::from(mmod));
        let saved_vars = self.ct_var_env.clone();
        let saved_types = self.ct_type_env.clone();
        let saved_uninit_vars = self.ct_uninit_vars.clone();
        let saved_uninit_types = self.ct_uninit_types.clone();
        let saved_unbound_ellipsis = core::mem::replace(
            &mut self.macro_unbound_ellipsis_params,
            new_unbound_ellipsis,
        );
        let pushed_exprs = !expr_frame.is_empty();
        if pushed_exprs {
            self.macro_expr_frames.push(expr_frame);
        }
        self.macro_depth += 1;
        let saved_var_tys = self.ct_var_types.clone();
        let saved_untyped = self.ct_untyped_vars.clone();
        for (k, vty, v) in new_vars {
            self.ct_uninit_vars.remove(&k);
            if let Some(ty) = vty {
                self.ct_untyped_vars.remove(&k);
                self.ct_var_types.insert(k.clone(), ty);
            } else if matches!(v, ConstVal::List(_)) {
                self.ct_untyped_vars.insert(k.clone());
                self.ct_var_types.remove(&k);
            }
            self.ct_var_env.insert(k, v);
        }
        for (k, t) in new_types {
            self.ct_uninit_types.remove(&k);
            self.ct_type_env.insert(k, t);
        }
        let has_untyped_va = mdecl.is_variadic && !mdecl.params.iter().any(|p| p.is_vararg_typed);
        let pushed_va = if has_untyped_va || !extra_va_args.is_empty() {
            self.macro_va_frames.push(super::MacroVaFrame {
                args: va_exprs,
                caller_scope_depth,
                caller_ret_depth,
                caller_owner_depth,
                caller_mod: saved_mod.clone(),
            });
            true
        } else {
            false
        };
        let err_before_body = self.errors.len();
        let res = match &mdecl.body {
            FnBody::Expr(e) => self.eval_const_expr(e),
            FnBody::Block(stmts, _) => {
                let (r, aborted) = self.eval_ct_stmts_ext(stmts);
                if r.is_none()
                    && !aborted
                    && self.errors.len() == err_before_body
                    && mdecl.ret.as_ref().is_some_and(|rt| {
                        !(matches!(
                            rt.kind,
                            crate::c3::ast::TypeExprKind::Prim(crate::c3::ast::PrimType::Void)
                        ) || matches!(
                            &rt.kind,
                            crate::c3::ast::TypeExprKind::Optional(sub)
                                if matches!(
                                    sub.kind,
                                    crate::c3::ast::TypeExprKind::Prim(
                                        crate::c3::ast::PrimType::Void
                                    )
                                )
                        ))
                    })
                    && stmts_are_pure_ct(stmts)
                {
                    if self.in_defined_probe {
                        self.err(mdecl.span, "Missing return in macro.");
                    } else {
                        self.fatal_err(mdecl.span, "Missing return in macro.");
                    }
                }
                r
            }
        };
        if pushed_va {
            self.macro_va_frames.pop();
        }
        if pushed_exprs {
            self.macro_expr_frames.pop();
        }
        self.macro_depth -= 1;
        self.ct_var_env = saved_vars;
        self.ct_var_types = saved_var_tys;
        self.ct_untyped_vars = saved_untyped;
        self.ct_type_env = saved_types;
        self.ct_uninit_vars = saved_uninit_vars;
        self.ct_uninit_types = saved_uninit_types;
        self.macro_unbound_ellipsis_params = saved_unbound_ellipsis;
        self.cur_mod = saved_mod;
        res
    }

    pub(crate) fn eval_ct_stmts(&mut self, stmts: &[crate::c3::ast::Stmt]) -> Option<ConstVal> {
        self.eval_ct_stmts_ext(stmts).0
    }

    pub(crate) fn eval_ct_stmts_ext(
        &mut self,
        stmts: &[crate::c3::ast::Stmt],
    ) -> (Option<ConstVal>, bool) {
        use crate::c3::ast::StmtKind;
        for s in stmts {
            match &s.kind {
                StmtKind::Return(Some(e)) => {
                    if let Some((rty, cv)) = self.eval_const_typed(e) {
                        self.last_ct_ret_ty = Some(rty);
                        return (Some(cv), false);
                    }
                    return match self.eval_const_expr(e) {
                        Some(cv) => (Some(cv), false),
                        None => (None, true),
                    };
                }
                StmtKind::Return(None) => return (None, false),
                StmtKind::Block(inner) => {
                    let (v, ab) = self.eval_ct_stmts_ext(inner);
                    if v.is_some() || ab {
                        return (v, ab);
                    }
                }
                StmtKind::VarDecl(vd) => {
                    if !self.eval_ct_var_decl(vd) {
                        return (None, true);
                    }
                }
                StmtKind::MultiVarDecl(vds) => {
                    for vd in vds {
                        if !self.eval_ct_var_decl(vd) {
                            return (None, true);
                        }
                    }
                }
                StmtKind::Expr(e) => {
                    if !expr_is_ct_assign_or_step(e) {
                        return (None, true);
                    }
                    self.exec_ct_step(e);
                }
                StmtKind::CtIf {
                    cond,
                    then_stmts,
                    else_stmts,
                } => {
                    let Some(cond_cv) = self.eval_const_expr(cond) else {
                        return (None, true);
                    };
                    let branch = if super::const_is_truthy(&cond_cv) {
                        then_stmts.as_slice()
                    } else {
                        else_stmts.as_slice()
                    };
                    let (v, ab) = self.eval_ct_stmts_ext(branch);
                    if v.is_some() || ab {
                        return (v, ab);
                    }
                }
                StmtKind::CtSwitch {
                    expr,
                    cases,
                    default,
                } => {
                    self.validate_ct_switch(expr.as_ref(), cases, s.span);
                    let mut chosen: Option<&[crate::c3::ast::Stmt]> = None;
                    if let Some(scrut) = expr {
                        let Some((sty, sv)) = self.eval_const_typed(scrut) else {
                            return (None, true);
                        };
                        for (pats, body) in cases {
                            if pats.iter().any(|p| self.ct_case_matches(p, &sv, Some(sty))) {
                                chosen = Some(body);
                                break;
                            }
                        }
                    } else {
                        for (pats, body) in cases {
                            if pats.iter().any(|p| self.ct_case_is_truthy(p)) {
                                chosen = Some(body);
                                break;
                            }
                        }
                    }
                    let (v, ab) = self.eval_ct_stmts_ext(chosen.unwrap_or(default.as_slice()));
                    if v.is_some() || ab {
                        return (v, ab);
                    }
                }
                StmtKind::CtFor {
                    init,
                    cond,
                    step,
                    body,
                } => {
                    if let Some(init_s) = init {
                        let init_list: Vec<&crate::c3::ast::Stmt> = match &init_s.kind {
                            StmtKind::Block(stmts) => stmts.iter().collect(),
                            _ => alloc::vec![init_s.as_ref()],
                        };
                        for s_init in init_list {
                            match &s_init.kind {
                                StmtKind::VarDecl(vd) => {
                                    if !self.eval_ct_var_decl(vd) {
                                        return (None, true);
                                    }
                                }
                                StmtKind::Expr(e) => self.exec_ct_step(e),
                                _ => {}
                            }
                        }
                    }
                    for _ in 0..65536 {
                        if let Some(c) = cond {
                            let Some(cv) = self.eval_const_expr(c) else {
                                return (None, true);
                            };
                            if !super::const_is_truthy(&cv) {
                                break;
                            }
                        }
                        let (v, ab) = self.eval_ct_stmts_ext(body);
                        if v.is_some() || ab {
                            return (v, ab);
                        }
                        if let Some(st) = step {
                            self.exec_ct_step(st);
                        }
                    }
                }
                StmtKind::CtForeach {
                    idx_var,
                    val_var,
                    iterable,
                    body,
                } => {
                    let enum_item_ty = self.ct_foreach_enum_item_ty(iterable);
                    let items = self.eval_ct_iterable(iterable);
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
                        let (v, ab) = self.eval_ct_stmts_ext(body);
                        if v.is_some() || ab {
                            return (v, ab);
                        }
                    }
                }
                StmtKind::If {
                    cond,
                    then_br,
                    else_br,
                    ..
                } => {
                    if let crate::c3::ast::IfCond::Expr(ce) = cond
                        && let Some(cv) = self.eval_const_expr(ce)
                    {
                        if super::const_is_truthy(&cv) {
                            let (v, ab) = self.eval_ct_stmts_ext(core::slice::from_ref(then_br));
                            if v.is_some() || ab {
                                return (v, ab);
                            }
                        } else if let Some(eb) = else_br {
                            let (v, ab) = self.eval_ct_stmts_ext(core::slice::from_ref(eb));
                            if v.is_some() || ab {
                                return (v, ab);
                            }
                        }
                    } else {
                        return (None, true);
                    }
                }
                StmtKind::CtAssert { cond, .. } => {
                    if !self
                        .eval_const_expr(cond)
                        .is_some_and(|v| super::const_is_truthy(&v))
                    {
                        return (None, true);
                    }
                }
                StmtKind::Empty | StmtKind::CtEcho(_) => {}
                _ => return (None, true),
            }
        }
        (None, false)
    }

    fn eval_ct_var_decl(&mut self, vd: &crate::c3::ast::VarDecl) -> bool {
        if (!vd.name.starts_with('$') && !vd.is_const) || vd.is_static || vd.is_tlocal {
            return false;
        }
        if vd.name.starts_with('$')
            && vd
                .name
                .as_bytes()
                .get(1)
                .is_some_and(u8::is_ascii_uppercase)
        {
            if let Some(ref init) = vd.init {
                let tid = self.resolve_type_or_expr_type(init);
                self.ct_uninit_types.remove(&vd.name);
                self.ct_type_env.insert(vd.name.clone(), tid);
            } else {
                self.ct_uninit_types.insert(vd.name.clone());
                self.ct_type_env.remove(&vd.name);
            }
            return true;
        }
        let declared_ty = vd.ty.as_ref().map(|t| self.resolve_type(t));
        if let Some(ref init) = vd.init {
            if let Some(dt) = declared_ty
                && let Some(elem_ty) = self.types.slice_elem(self.types.unwrap_distinct(dt))
                && let ExprKind::InitList(elems) = &init.kind
                && elems
                    .iter()
                    .all(|el| el.designator.is_none() && !el.is_splat)
            {
                if elems.is_empty() {
                    let cv = if elem_ty == TypeId::CHAR {
                        ConstVal::String(Vec::new())
                    } else {
                        ConstVal::List(Vec::new())
                    };
                    self.ct_var_env.insert(vd.name.clone(), cv);
                    self.ct_var_types.insert(vd.name.clone(), dt);
                    self.ct_untyped_vars.remove(&vd.name);
                    return true;
                }
                let mut items = Vec::with_capacity(elems.len());
                let mut ok = true;
                for el in elems {
                    if let Some(cv) = self.eval_const_expr(&el.value) {
                        items.push(self.cast_const_val(cv.clone(), elem_ty).unwrap_or(cv));
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    self.ct_var_env
                        .insert(vd.name.clone(), ConstVal::List(items));
                    self.ct_var_types.insert(vd.name.clone(), dt);
                    self.ct_untyped_vars.remove(&vd.name);
                    return true;
                }
            }
            if let Some(dt) = declared_ty
                && let Some((elem_ty, arr_len)) = self
                    .types
                    .array_info(dt)
                    .or_else(|| self.types.vector_info(dt))
                && let ExprKind::InitList(elems) = &init.kind
                && elems
                    .iter()
                    .all(|el| el.designator.is_none() && !el.is_splat)
                && arr_len <= 65_536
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
                    let u = self.types.underlying_repr(elem_ty);
                    let zero = if self.types.is_slice(u) {
                        ConstVal::String(Vec::new())
                    } else {
                        match self.types.get(u).kind {
                            TypeKind::Bool => ConstVal::Bool(false),
                            TypeKind::Float { .. } => ConstVal::Float(0.0),
                            TypeKind::Int { signed: false, .. } => ConstVal::Uint(0),
                            _ => ConstVal::Int(0),
                        }
                    };
                    items.resize(arr_len as usize, zero);
                    self.ct_var_env
                        .insert(vd.name.clone(), ConstVal::List(items));
                    self.ct_var_types.insert(vd.name.clone(), dt);
                    self.ct_untyped_vars.remove(&vd.name);
                    return true;
                }
            }
            if let Some(dt) = declared_ty
                && let Some(cv) = self.eval_const_for_type(init, dt)
            {
                self.ct_var_env.insert(vd.name.clone(), cv);
                self.ct_var_types.insert(vd.name.clone(), dt);
                self.ct_untyped_vars.remove(&vd.name);
                return true;
            }
            if let Some((eval_ty, cv)) = self.eval_const_typed(init) {
                let final_ty = declared_ty.unwrap_or(eval_ty);
                self.ct_var_env.insert(vd.name.clone(), cv);
                self.ct_var_types.insert(vd.name.clone(), final_ty);
                if declared_ty.is_none() {
                    self.ct_untyped_vars.insert(vd.name.clone());
                } else {
                    self.ct_untyped_vars.remove(&vd.name);
                }
                return true;
            }
            return false;
        }
        let zero = if let Some(tid) = declared_ty {
            let u = self.types.underlying_repr(tid);
            if let Some((elem_ty, arr_len)) = self
                .types
                .array_info(u)
                .or_else(|| self.types.vector_info(u))
            {
                if arr_len > 65_536 {
                    self.err(
                        vd.span,
                        "Compile-time array exceeds maximum compile-time element limit.",
                    );
                    ConstVal::List(Vec::new())
                } else {
                    let eu = self.types.underlying_repr(elem_ty);
                    let ezero = match self.types.get(eu).kind {
                        TypeKind::Bool => ConstVal::Bool(false),
                        TypeKind::Float { .. } => ConstVal::Float(0.0),
                        TypeKind::Int { signed: false, .. } => ConstVal::Uint(0),
                        TypeKind::Ptr(_) | TypeKind::FnPtr { .. } => ConstVal::Null,
                        _ => ConstVal::Int(0),
                    };
                    ConstVal::List(alloc::vec![ezero; arr_len as usize])
                }
            } else if let Some(se) = self.types.slice_elem(u) {
                if se == TypeId::CHAR {
                    ConstVal::String(Vec::new())
                } else {
                    ConstVal::List(Vec::new())
                }
            } else if self.types.is_aggregate(u) && !self.types.is_int128(u) {
                let sz = self.types.size_of(u);
                if sz > 1_048_576 {
                    self.err(
                        vd.span,
                        "Compile-time aggregate exceeds maximum compile-time byte size.",
                    );
                    ConstVal::Bytes(Vec::new())
                } else {
                    ConstVal::Bytes(alloc::vec![0u8; sz as usize])
                }
            } else {
                match self.types.get(u).kind {
                    TypeKind::Bool => ConstVal::Bool(false),
                    TypeKind::Float { .. } => ConstVal::Float(0.0),
                    TypeKind::Int { signed: false, .. } => ConstVal::Uint(0),
                    TypeKind::Ptr(_) | TypeKind::FnPtr { .. } => ConstVal::Null,
                    _ => ConstVal::Int(0),
                }
            }
        } else {
            ConstVal::Int(0)
        };
        self.ct_var_env.insert(vd.name.clone(), zero);
        if let Some(dt) = declared_ty {
            self.ct_var_types.insert(vd.name.clone(), dt);
            self.ct_untyped_vars.remove(&vd.name);
        } else {
            self.ct_var_types.remove(&vd.name);
            self.ct_untyped_vars.insert(vd.name.clone());
        }
        true
    }

    fn eval_const_bitcast(
        &self,
        src_ty: Option<TypeId>,
        val: ConstVal,
        target: TypeId,
    ) -> Option<ConstVal> {
        use crate::c3::float16::{
            FloatKind, bf16_bits_to_f64, f16_bits_to_f64, f64_to_bf16_bits, f64_to_f16_bits,
        };
        let ut = self.types.underlying_repr(target);
        match self.types.get(ut).kind {
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => {
                let bits = match val {
                    ConstVal::Int(n) => n as u16,
                    ConstVal::Uint(n) => n as u16,
                    ConstVal::Float(f) => f64_to_f16_bits(f),
                    ConstVal::Bytes(ref b) if b.len() >= 2 => u16::from_le_bytes([b[0], b[1]]),
                    _ => return None,
                };
                Some(ConstVal::Float(f16_bits_to_f64(bits)))
            }
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => {
                let bits = match val {
                    ConstVal::Int(n) => n as u16,
                    ConstVal::Uint(n) => n as u16,
                    ConstVal::Float(f) => f64_to_bf16_bits(f),
                    ConstVal::Bytes(ref b) if b.len() >= 2 => u16::from_le_bytes([b[0], b[1]]),
                    _ => return None,
                };
                Some(ConstVal::Float(bf16_bits_to_f64(bits)))
            }
            TypeKind::Float { bits: 32, .. } => {
                let bits = match val {
                    ConstVal::Int(n) => n as u32,
                    ConstVal::Uint(n) => n as u32,
                    ConstVal::Float(f) => (f as f32).to_bits(),
                    ConstVal::Bytes(ref b) if b.len() >= 4 => {
                        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
                    }
                    _ => return None,
                };
                Some(ConstVal::Float(f64::from(f32::from_bits(bits))))
            }
            TypeKind::Float { bits: 64, .. } => {
                let bits = match val {
                    ConstVal::Int(n) => n as u64,
                    ConstVal::Uint(n) => n as u64,
                    ConstVal::Float(f) => f.to_bits(),
                    ConstVal::Bytes(ref b) if b.len() >= 8 => {
                        u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
                    }
                    _ => return None,
                };
                Some(ConstVal::Float(f64::from_bits(bits)))
            }
            TypeKind::Int { bits, signed } => {
                let raw: u128 = match val {
                    ConstVal::Int(n) => n as u128,
                    ConstVal::Uint(n) => n,
                    ConstVal::Bool(b) => u128::from(b),
                    ConstVal::Float(f) => match src_ty.and_then(|st| self.types.float_kind(st)) {
                        Some(FloatKind::F16) => u128::from(f64_to_f16_bits(f)),
                        Some(FloatKind::Bf16) => u128::from(f64_to_bf16_bits(f)),
                        Some(FloatKind::F32) => u128::from((f as f32).to_bits()),
                        Some(FloatKind::F64) => u128::from(f.to_bits()),
                        None => {
                            if bits <= 16 {
                                u128::from(f64_to_f16_bits(f))
                            } else if bits <= 32 {
                                u128::from((f as f32).to_bits())
                            } else {
                                u128::from(f.to_bits())
                            }
                        }
                    },
                    ConstVal::Bytes(ref b) => {
                        let mut acc = 0u128;
                        for (i, &byte) in b.iter().take(16).enumerate() {
                            acc |= u128::from(byte) << (i * 8);
                        }
                        acc
                    }
                    _ => return None,
                };
                let masked = if bits == 128 {
                    raw
                } else {
                    raw & ((1u128 << bits) - 1)
                };
                if signed {
                    let sign_bit = 1u128 << (bits - 1);
                    let sv = if (masked & sign_bit) != 0 && bits < 128 {
                        (masked | !((1u128 << bits) - 1)) as i128
                    } else {
                        masked as i128
                    };
                    Some(ConstVal::Int(sv))
                } else {
                    Some(ConstVal::Uint(masked))
                }
            }
            TypeKind::Bool => Some(ConstVal::Bool(super::const_is_truthy(&val))),
            _ => Some(val),
        }
    }

    pub(crate) fn eval_const_str_name(&mut self, expr: &Expr) -> Option<String> {
        match self.eval_const_expr(expr)? {
            ConstVal::String(b) | ConstVal::Bytes(b) => {
                core::str::from_utf8(&b).ok().map(String::from)
            }
            _ => None,
        }
    }

    /// The right operand of a binary operator whose left one has type `ty`: a
    /// bare name is one of `ty`'s enum constants when it names one, also when
    /// it arrives as a macro's `$vaarg[i]` or `#` argument.
    fn eval_const_operand_of(&mut self, ty: TypeId, rhs: &Expr) -> Option<ConstVal> {
        match &rhs.kind {
            ExprKind::Ident(name) => {
                if let Some(ev) = self.lookup_enum_variant_const(ty, name) {
                    return Some(ev);
                }
                if name.starts_with('#')
                    && let Some(binding) = self
                        .macro_expr_frames
                        .iter()
                        .rev()
                        .find_map(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.eval_const_operand_of(ty, &binding.expr)
                    });
                }
            }
            ExprKind::CtVaarg(idx_e) => {
                let idx = usize::try_from(self.eval_const_int(idx_e)?).ok()?;
                let frame = self.macro_va_frames.pop()?;
                let saved_mod = core::mem::replace(&mut self.cur_mod, frame.caller_mod.clone());
                let res = frame
                    .args
                    .get(idx)
                    .cloned()
                    .and_then(|arg| self.eval_const_operand_of(ty, &arg));
                self.cur_mod = saved_mod;
                self.macro_va_frames.push(frame);
                return res;
            }
            _ => {}
        }
        self.eval_const_expr(rhs)
    }

    pub(crate) fn lookup_enum_variant_const(&self, ty: TypeId, name: &str) -> Option<ConstVal> {
        let unw = self.types.unwrap_distinct(ty);
        if let TypeKind::Enum(ref el) = self.types.get(unw).kind {
            for (idx, v) in el.variants.iter().enumerate() {
                if v.name == name {
                    self.note_enum_member_read(unw, idx);
                    return Some(v.const_value.clone().unwrap_or(ConstVal::Int(v.value)));
                }
            }
        }
        None
    }

    /// Notes a read of member `idx` of enum `et` before its checked layout has it.
    pub(crate) fn note_enum_member_read(&self, et: TypeId, idx: usize) {
        if let Some((t, done)) = self.enum_layout_progress
            && t == self.types.unwrap_distinct(et)
            && idx >= done
        {
            self.enum_forward_read.set(true);
        }
    }

    fn eval_const_field(&mut self, base: &Expr, name: &str) -> Option<ConstVal> {
        if let ExprKind::Cast { ty, .. } = &base.kind {
            let err_mark = self.errors.len();
            let cty = self.resolve_type(ty);
            self.errors.truncate(err_mark);
            if matches!(
                self.types.get(self.types.unwrap_distinct(cty)).kind,
                TypeKind::Bitstruct(_)
            ) {
                self.err(
                    base.span,
                    "This expression cannot be evaluated at compile time.",
                );
                return None;
            }
        }
        let resolved_ct_name: Option<String> = if name.starts_with('$') {
            match self.ct_var_env.get(name).cloned() {
                Some(ConstVal::String(b) | ConstVal::Bytes(b)) => {
                    core::str::from_utf8(&b).ok().map(String::from)
                }
                Some(ConstVal::Member {
                    owner_ty,
                    field_idx,
                }) => self
                    .eval_member_prop(owner_ty, field_idx, "name")
                    .and_then(|cv| match cv {
                        ConstVal::String(b) => String::from_utf8(b).ok(),
                        _ => None,
                    }),
                _ => None,
            }
        } else {
            None
        };
        let name = resolved_ct_name.as_deref().unwrap_or(name);
        if matches!(base.kind, ExprKind::CtVasplat(None)) && name == "len" {
            if self.macro_va_frames.is_empty() && !self.in_defined_probe {
                self.err(
                    base.span,
                    "'$vaarg' can only be used inside of a macro with untyped varargs.",
                );
            }
            let n = self
                .macro_va_frames
                .last()
                .map(|f| f.args.len() as u128)
                .unwrap_or(0);
            return Some(ConstVal::Uint(n));
        }
        if let ExprKind::Call { callee, args, .. } = &base.kind
            && let ExprKind::Ident(ref cname) = callee.kind
            && cname == "$reflect"
            && args.len() == 1
        {
            return self.eval_reflect_prop(&args[0].value, name);
        }
        if let Some((bty, bv)) = self.eval_const_typed(base) {
            if name == "ordinal"
                && let Some((_, ords)) = self.const_vector_ordinals(bty, &bv)
            {
                return Some(ords);
            }
            match bv {
                ConstVal::Null if self.types.is_ptr(bty) => {
                    self.err(
                        base.span,
                        "This value is known to be null so you cannot dereference it.",
                    );
                    return None;
                }
                ConstVal::Typeid(raw) => {
                    let tid = self.find_type_by_stable_id(raw)?;
                    return self
                        .eval_type_prop_const(tid, name)
                        .or_else(|| self.resolve_type_member_const(tid, name));
                }
                ConstVal::Member {
                    owner_ty,
                    field_idx,
                } => {
                    if let Some(v) = self.eval_member_prop(owner_ty, field_idx, name) {
                        return Some(v);
                    }
                    if let Some(ConstVal::Typeid(raw)) =
                        self.eval_member_prop(owner_ty, field_idx, "type")
                        && let Some(fty) = self.find_type_by_stable_id(raw)
                    {
                        return self
                            .resolve_type_member_const(fty, name)
                            .or_else(|| self.eval_type_prop_const(fty, name));
                    }
                    return None;
                }
                ConstVal::Fault(fid) if name == "description" => {
                    let q = if fid > 0 {
                        self.faults
                            .get((fid - 1) as usize)
                            .map(|f| f.description())
                            .unwrap_or_else(|| String::from("<fault>"))
                    } else {
                        String::from("<fault>")
                    };
                    return Some(ConstVal::String(q.into_bytes()));
                }
                ConstVal::String(b) if name == "len" => {
                    return Some(ConstVal::Uint(b.len() as u128));
                }
                ConstVal::Bytes(b) if name == "len" => {
                    if let Some((_, len)) = self
                        .types
                        .array_info(bty)
                        .or_else(|| self.types.vector_info(bty))
                    {
                        return Some(ConstVal::Uint(u128::from(len)));
                    }
                    if let Some(elem) = self.types.slice_elem(bty) {
                        let esz = self.types.size_of(elem).max(1) as usize;
                        return Some(ConstVal::Uint((b.len() / esz) as u128));
                    }
                    return Some(ConstVal::Uint(b.len() as u128));
                }
                ConstVal::Bytes(ref b) => {
                    let unw = self.types.unwrap_distinct(bty);
                    let lookup_ty = match &self.types.get(unw).kind {
                        TypeKind::Enum(el) if el.is_inline_backing => el.backing,
                        _ => bty,
                    };
                    if let Some((off, fty, None)) = self.types.lookup_field(lookup_ty, name) {
                        let start = off as usize;
                        let sz = self.types.size_of(fty) as usize;
                        if start + sz <= b.len() {
                            return self.decode_const_elem(&b[start..start + sz], 0, fty);
                        }
                    }
                }
                ConstVal::List(v) if name == "len" => {
                    return Some(ConstVal::Uint(v.len() as u128));
                }

                ConstVal::GlobalSlice { len, .. } if name == "len" => {
                    return Some(ConstVal::Uint(u128::from(len)));
                }
                _ => {}
            }
            if let Some((_, cv)) = self.extract_bitstruct_or_enum_assoc_field(bty, &bv, name) {
                return Some(cv);
            }
        }
        None
    }

    fn extract_bitstruct_or_enum_assoc_field(
        &self,
        bty: TypeId,
        bv: &ConstVal,
        fname: &str,
    ) -> Option<(TypeId, ConstVal)> {
        let unw = self.types.unwrap_distinct(bty);
        match &self.types.get(unw).kind {
            TypeKind::Enum(el) => {
                let ord = match bv {
                    ConstVal::Int(v) => *v,
                    ConstVal::Uint(v) => *v as i128,
                    _ => return None,
                };
                let fidx = el.assoc_fields.iter().position(|(n, _)| n == fname)?;
                let fty = el.assoc_fields[fidx].1;
                let var = el.variants.iter().find(|v| v.value == ord)?;
                let cv = var.assoc_values.get(fidx)?.clone();
                Some((fty, cv))
            }
            TypeKind::Bitstruct(bl) => {
                let (_, fty, lo, width) = bl.fields.iter().find(|(n, ..)| n == fname)?;
                let fty = *fty;
                let lo = *lo;
                let width = *width;
                let (raw_bits, bit_sh): (u128, u32) = match bv {
                    ConstVal::Int(n) => (*n as u128, lo),
                    ConstVal::Uint(n) => (*n, lo),
                    ConstVal::Bytes(b) => {
                        let byte_off = (lo / 8) as usize;
                        let mut acc = 0u128;
                        if byte_off < b.len() {
                            for (i, &byte) in b[byte_off..].iter().take(16).enumerate() {
                                acc |= u128::from(byte) << (i * 8);
                            }
                        }
                        (acc, lo % 8)
                    }
                    _ => return None,
                };
                let mask = if width >= 128 {
                    u128::MAX
                } else if width == 0 {
                    0
                } else {
                    (1u128 << width) - 1
                };
                let shifted = if bit_sh >= 128 { 0 } else { raw_bits >> bit_sh };
                let field_u = shifted & mask;
                let uf = self.types.underlying_repr(fty);
                let cv = if uf == TypeId::BOOL {
                    ConstVal::Bool(field_u != 0)
                } else if self.types.int_info(uf).is_some_and(|(_, signed)| signed) {
                    let signed_v =
                        if width > 0 && width < 128 && (field_u & (1u128 << (width - 1))) != 0 {
                            (field_u | !mask) as i128
                        } else {
                            field_u as i128
                        };
                    ConstVal::Int(signed_v)
                } else {
                    ConstVal::Uint(field_u)
                };
                Some((fty, cv))
            }
            _ => None,
        }
    }

    pub(crate) fn eval_attrs_tag_query(
        &mut self,
        attrs: &[crate::c3::ast::Attribute],
        method_name: &str,
        key_expr: &Expr,
    ) -> Option<ConstVal> {
        let key = self.eval_const_str_name(key_expr)?;
        let expanded = self.expand_attrs(attrs);
        for attr in &expanded {
            if attr.name != "tag" {
                continue;
            }
            let Some(kexpr) = attr.args.first() else {
                continue;
            };
            if self.eval_const_str_name(kexpr).as_deref() == Some(key.as_str()) {
                if method_name == "has_tag" {
                    return Some(ConstVal::Bool(true));
                }
                return attr
                    .args
                    .get(1)
                    .and_then(|v| self.eval_const_expr(v))
                    .or(Some(ConstVal::Bool(true)));
            }
        }
        if method_name == "has_tag" {
            Some(ConstVal::Bool(false))
        } else {
            None
        }
    }

    pub(crate) fn collect_tag_keys(&mut self, attrs: &[crate::c3::ast::Attribute]) -> ConstVal {
        let expanded = self.expand_attrs(attrs);
        let mut keys = Vec::new();
        for attr in &expanded {
            if attr.name == "tag"
                && let Some(kexpr) = attr.args.first()
                && let Some(s) = self.eval_const_str_name(kexpr)
            {
                keys.push(ConstVal::String(s.into_bytes()));
            }
        }
        ConstVal::List(keys)
    }

    pub(crate) fn eval_member_prop(
        &mut self,
        owner_ty: TypeId,
        field_idx: u32,
        prop: &str,
    ) -> Option<ConstVal> {
        let unw = self.types.unwrap_distinct(owner_ty);
        if prop == "default_value" {
            let fid = *self.fn_type_origin.get(&owner_ty)?;
            let sig = self.fn_sigs[fid.0 as usize].clone();
            let ps = sig.params.get(field_idx as usize)?;
            let def = ps.default.as_ref()?;
            let saved = core::mem::replace(&mut self.cur_mod, sig.module);
            let cv = self
                .eval_const_for_type(def, ps.ty)
                .or_else(|| self.eval_const_expr(def));
            self.cur_mod = saved;
            return cv;
        }
        if prop == "tags" {
            if let Some(&fid) = self.fn_type_origin.get(&owner_ty) {
                let attrs = self
                    .param_tags
                    .get(&(fid, field_idx as usize))
                    .cloned()
                    .unwrap_or_default();
                return Some(self.collect_tag_keys(&attrs));
            }
            if (field_idx & 0x8000_0000) == 0
                && let Some(dm) = self
                    .struct_direct_members
                    .get(&unw)
                    .and_then(|v| v.get(field_idx as usize))
            {
                let attrs = dm.tags.clone();
                return Some(self.collect_tag_keys(&attrs));
            }
            let flat = (field_idx & 0x7FFF_FFFF) as usize;
            let attrs = self
                .field_tags
                .get(&(unw, flat))
                .or_else(|| self.field_tags.get(&(owner_ty, flat)))
                .cloned()
                .unwrap_or_default();
            return Some(self.collect_tag_keys(&attrs));
        }
        let (fname, fty, offset, bit_info, is_nested, is_anonymous): (
            String,
            TypeId,
            u64,
            Option<(u32, u32)>,
            bool,
            bool,
        ) = match &self.types.get(unw).kind {
            TypeKind::Struct(sl) => {
                if (field_idx & 0x8000_0000) == 0
                    && let Some(dm) = self
                        .struct_direct_members
                        .get(&unw)
                        .and_then(|v| v.get(field_idx as usize))
                {
                    (
                        dm.name.clone(),
                        dm.ty,
                        dm.offset,
                        None,
                        dm.is_nested,
                        dm.is_anonymous,
                    )
                } else {
                    let flat = (field_idx & 0x7FFF_FFFF) as usize;
                    let f = sl.fields.get(flat)?;
                    let bf = f.bitfield.map(|b| (b.bit_lo, b.bit_width));
                    (f.name.clone(), f.ty, f.offset, bf, false, false)
                }
            }
            TypeKind::Bitstruct(bl) => {
                let (n, t, lo, w) = bl.fields.get(field_idx as usize)?;
                (
                    n.clone(),
                    *t,
                    u64::from(*lo / 8),
                    Some((*lo, *w)),
                    false,
                    false,
                )
            }
            TypeKind::Enum(el) => {
                let (n, t) = el.assoc_fields.get(field_idx as usize)?;
                (n.clone(), *t, 0, None, false, false)
            }
            TypeKind::FnPtr { params, .. } => {
                let pty = *params.get(field_idx as usize)?;
                let pname = if let Some(&fid) = self.fn_type_origin.get(&owner_ty) {
                    self.fn_sigs[fid.0 as usize]
                        .params
                        .get(field_idx as usize)
                        .and_then(|p| p.name.clone())
                        .unwrap_or_default()
                } else {
                    self.fn_type_param_names
                        .get(&owner_ty)
                        .or_else(|| self.fn_type_param_names.get(&unw))
                        .and_then(|v| v.get(field_idx as usize))
                        .cloned()
                        .unwrap_or_default()
                };
                (pname, pty, 0, None, false, false)
            }
            _ => return None,
        };
        match prop {
            "name" | "nameof" => Some(ConstVal::String(fname.into_bytes())),
            "type" | "typeid" => Some(ConstVal::Typeid(self.types.stable_typeid(fty))),
            "offsetof" | "offset" => Some(ConstVal::Uint(u128::from(offset))),
            "bitoffset" => {
                let (lo, _) = bit_info?;
                Some(ConstVal::Int(i128::from(lo)))
            }
            "bitsize" => {
                let (_, w) = bit_info?;
                Some(ConstVal::Int(i128::from(w)))
            }
            "sizeof" | "size" => Some(ConstVal::Uint(u128::from(self.types.size_of(fty)))),
            "alignof" | "alignment" => Some(ConstVal::Uint(u128::from(self.types.align_of(fty)))),
            "kindof" | "kind" => self.eval_type_prop_const(fty, "kind"),
            "is_nested" => Some(ConstVal::Bool(is_nested)),
            "is_anonymous" => Some(ConstVal::Bool(is_anonymous)),
            "members" => self.eval_type_prop_const(fty, "members"),
            _ => None,
        }
    }

    pub(crate) fn eval_field_tag_query(
        &mut self,
        owner_ty: TypeId,
        field_idx: u32,
        method_name: &str,
        key_expr: &Expr,
    ) -> Option<ConstVal> {
        if let Some(&fid) = self.fn_type_origin.get(&owner_ty) {
            let attrs = self
                .param_tags
                .get(&(fid, field_idx as usize))
                .cloned()
                .unwrap_or_default();
            return self.eval_attrs_tag_query(&attrs, method_name, key_expr);
        }
        let unw = self.types.unwrap_distinct(owner_ty);
        if (field_idx & 0x8000_0000) == 0
            && let Some(dm) = self
                .struct_direct_members
                .get(&unw)
                .and_then(|v| v.get(field_idx as usize))
        {
            let attrs = dm.tags.clone();
            return self.eval_attrs_tag_query(&attrs, method_name, key_expr);
        }
        let flat = (field_idx & 0x7FFF_FFFF) as usize;
        let attrs = self
            .field_tags
            .get(&(unw, flat))
            .or_else(|| self.field_tags.get(&(owner_ty, flat)))
            .cloned()
            .unwrap_or_default();
        self.eval_attrs_tag_query(&attrs, method_name, key_expr)
    }

    pub(crate) fn eval_type_tag_query(
        &mut self,
        tid: TypeId,
        method_name: &str,
        key_expr: &Expr,
    ) -> Option<ConstVal> {
        if self.in_top_level_ct_expand {
            self.ct_expand_queried_types.insert(tid);
        }
        let attrs = self
            .type_tags
            .get(&tid)
            .cloned()
            .or_else(|| {
                let fid = self.fn_type_origin.get(&tid)?;
                self.fn_tags.get(fid).cloned()
            })
            .unwrap_or_default();
        // A tag whose value queries its own type's tags has no value.
        if !self.tag_queries.insert(tid) {
            let name = self.types.type_name(tid);
            self.err(key_expr.span, format!("Recursive definition of '{name}'."));
            return None;
        }
        let res = self.eval_attrs_tag_query(&attrs, method_name, key_expr);
        self.tag_queries.remove(&tid);
        res
    }

    pub(crate) fn eval_fn_tag_query(
        &mut self,
        fid: crate::c3::hir::FnId,
        method_name: &str,
        key_expr: &Expr,
    ) -> Option<ConstVal> {
        let attrs = self.fn_tags.get(&fid).cloned().unwrap_or_default();
        self.eval_attrs_tag_query(&attrs, method_name, key_expr)
    }

    pub(crate) fn eval_expr_tag_query(
        &mut self,
        base: &Expr,
        method_name: &str,
        key_expr: &Expr,
    ) -> Option<ConstVal> {
        if let ExprKind::Call { callee, args, .. } = &base.kind
            && let ExprKind::Ident(ref cname) = callee.kind
            && cname == "$reflect"
            && args.len() == 1
        {
            return self.eval_expr_tag_query(&args[0].value, method_name, key_expr);
        }
        if let ExprKind::CtEval(inner) = &base.kind
            && let Some(s) = self.eval_const_str_name(inner)
        {
            let synth = if s.contains("::") {
                Expr {
                    kind: ExprKind::Path {
                        segments: s.split("::").map(String::from).collect(),
                        generic_args: Vec::new(),
                    },
                    span: base.span,
                }
            } else {
                Expr {
                    kind: ExprKind::Ident(s),
                    span: base.span,
                }
            };
            return self.eval_expr_tag_query(&synth, method_name, key_expr);
        }
        let err_mark = self.errors.len();
        let maybe_member = self.eval_const_expr(base);
        self.errors.truncate(err_mark);
        if let Some(ConstVal::Member {
            owner_ty,
            field_idx,
        }) = maybe_member
        {
            return self.eval_field_tag_query(owner_ty, field_idx, method_name, key_expr);
        }
        if let Some(tid) = self.try_resolve_expr_as_type_id(base) {
            return self.eval_type_tag_query(tid, method_name, key_expr);
        }
        if let ExprKind::Ident(n) = &base.kind
            && n.starts_with('#')
            && let Some(binding) = self
                .macro_expr_frames
                .last()
                .and_then(|f| f.get(n))
                .and_then(|o| o.as_ref())
                .cloned()
        {
            return self.with_macro_binding_context(&binding, |this| {
                this.eval_expr_tag_query(&binding.expr, method_name, key_expr)
            });
        }
        match &base.kind {
            ExprKind::Ident(n) => {
                if let Some((super::ScopeBinding::Local(lid), _)) = self.lookup_scope(n) {
                    let attrs = self.local_tags.get(&lid).cloned().unwrap_or_default();
                    return self.eval_attrs_tag_query(&attrs, method_name, key_expr);
                }
                if let Some(gid) = self.lookup_global_in_scope(n) {
                    let attrs = self.global_tags.get(&gid).cloned().unwrap_or_default();
                    return self.eval_attrs_tag_query(&attrs, method_name, key_expr);
                }
                if let Some(fid) = self.lookup_fn_in_scope(n) {
                    return self.eval_fn_tag_query(fid, method_name, key_expr);
                }
                if let Some((mmod, mdecl)) = self.resolve_macro_callee(base, base.span) {
                    let saved = core::mem::replace(&mut self.cur_mod, mmod);
                    let res = self.eval_attrs_tag_query(&mdecl.attrs, method_name, key_expr);
                    self.cur_mod = saved;
                    return res;
                }
                None
            }
            ExprKind::Path { segments, .. } if segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last()?;
                if let Some((_, gid)) = self.lookup_global_qualified_with_mod(&prefix, leaf) {
                    let attrs = self.global_tags.get(&gid).cloned().unwrap_or_default();
                    return self.eval_attrs_tag_query(&attrs, method_name, key_expr);
                }
                if let Some((_, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                    return self.eval_fn_tag_query(fid, method_name, key_expr);
                }
                if let Some((mmod, mdecl)) = self.resolve_macro_callee(base, base.span) {
                    let saved = core::mem::replace(&mut self.cur_mod, mmod);
                    let res = self.eval_attrs_tag_query(&mdecl.attrs, method_name, key_expr);
                    self.cur_mod = saved;
                    return res;
                }
                None
            }
            ExprKind::Lambda { attrs, .. } => {
                self.eval_attrs_tag_query(attrs, method_name, key_expr)
            }
            _ => None,
        }
    }

    pub(crate) fn canonical_type_qname(&self, tid: TypeId) -> String {
        if tid == TypeId::CT_UNTYPED_LIST {
            return String::from("untypedlist");
        }
        let full = self.types.type_name(tid);
        if let Some((mod_part, short)) = full.rsplit_once("::")
            && let Some((origin_mod, _)) = self.generic_inst_origin.get(mod_part)
            && let Some(gargs) = self.generic_inst_args.get(mod_part)
        {
            let mut arg_strs = Vec::with_capacity(gargs.len());
            for (_, ga) in gargs {
                match ga {
                    ConstVal::Typeid(raw) => {
                        let s = self
                            .find_type_by_stable_id(*raw)
                            .map(|gt| self.canonical_type_short_name(gt))
                            .unwrap_or_else(|| String::from("void"));
                        arg_strs.push(s);
                    }
                    ConstVal::Int(n) => arg_strs.push(format!("{n}")),
                    ConstVal::Uint(n) => arg_strs.push(format!("{n}")),
                    ConstVal::Bool(b) => arg_strs.push(format!("{b}")),
                    ConstVal::String(b) => {
                        arg_strs.push(String::from_utf8_lossy(b).into_owned());
                    }
                    _ => arg_strs.push(String::from("?")),
                }
            }
            let (head, tail) = match short.find('.') {
                Some(pos) => (&short[..pos], &short[pos..]),
                None => (short, ""),
            };
            return format!("{origin_mod}::{head}{{{}}}{tail}", arg_strs.join(", "));
        }
        full
    }

    pub(crate) fn canonical_type_short_name(&self, tid: TypeId) -> String {
        let q = self.canonical_type_qname(tid);
        String::from(q.rsplit("::").next().unwrap_or(&q))
    }

    pub(crate) fn canonical_type_cname(&self, tid: TypeId) -> String {
        if let Some(n) = self.type_extern(tid) {
            return n;
        }
        let q = self.canonical_type_qname(tid);
        if let Some(rest) = q.strip_prefix("std::core::builtin::") {
            return String::from(rest);
        }
        q.replace("::", ".")
    }

    pub(crate) fn eval_type_prop_const(&mut self, tid: TypeId, prop: &str) -> Option<ConstVal> {
        if tid == TypeId::CT_UNTYPED_LIST {
            return match prop {
                "kind" | "kindof" => Some(ConstVal::Int(21)),
                "name" | "qname" => Some(ConstVal::String(b"untypedlist".to_vec())),
                _ => None,
            };
        }
        let unw = self.types.unwrap_distinct(tid);
        match prop {
            "sizeof" | "size" => Some(ConstVal::Int(i128::from(self.types.size_of(tid)))),
            "alignof" | "alignment" => Some(ConstVal::Int(i128::from(self.types.align_of(tid)))),
            "typeid" | "type" => Some(ConstVal::Typeid(self.types.stable_typeid(tid))),
            "param_struct" => {
                let stid = self.get_or_build_param_struct_for_type(tid)?;
                Some(ConstVal::Typeid(self.types.stable_typeid(stid)))
            }
            "tags" => {
                let attrs = self
                    .type_tags
                    .get(&tid)
                    .cloned()
                    .or_else(|| {
                        let fid = self.fn_type_origin.get(&tid)?;
                        self.fn_tags.get(fid).cloned()
                    })
                    .unwrap_or_default();
                Some(self.collect_tag_keys(&attrs))
            }
            "params" => match &self.types.get(unw).kind {
                TypeKind::FnPtr { params, .. } => Some(ConstVal::List(
                    (0..params.len())
                        .map(|i| ConstVal::Member {
                            owner_ty: tid,
                            field_idx: i as u32,
                        })
                        .collect(),
                )),
                _ => None,
            },
            "returns" => match &self.types.get(unw).kind {
                TypeKind::FnPtr { ret, .. } => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(*ret)))
                }
                _ => None,
            },
            "parent" | "parentof" => {
                let parent = self.types.direct_inline_parent(tid).unwrap_or(TypeId::VOID);
                Some(ConstVal::Typeid(self.types.stable_typeid(parent)))
            }
            "methods" => {
                let names = self.method_order.get(&tid).cloned().unwrap_or_default();
                Some(ConstVal::List(
                    names
                        .into_iter()
                        .map(|n| ConstVal::String(n.into_bytes()))
                        .collect(),
                ))
            }
            "inner" => match &self.types.get(tid).kind {
                TypeKind::Distinct { inner, .. }
                | TypeKind::Ptr(inner)
                | TypeKind::Slice(inner)
                | TypeKind::Optional(inner)
                | TypeKind::Array { elem: inner, .. }
                | TypeKind::Vector { elem: inner, .. } => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(*inner)))
                }
                TypeKind::Enum(e) => Some(ConstVal::Typeid(self.types.stable_typeid(e.backing))),
                TypeKind::Bitstruct(b) => {
                    Some(ConstVal::Typeid(self.types.stable_typeid(b.backing)))
                }
                _ => None,
            },
            "elements" | "len" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::Uint(e.variants.len() as u128)),
                TypeKind::Array { len, .. } | TypeKind::Vector { len, .. } => {
                    Some(ConstVal::Uint(u128::from(*len)))
                }
                _ => None,
            },
            "values" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::List(
                    e.variants.iter().map(|v| ConstVal::Int(v.value)).collect(),
                )),
                _ => None,
            },
            "members" => match &self.types.get(unw).kind {
                TypeKind::Struct(sl) => {
                    let count = self
                        .struct_direct_members
                        .get(&unw)
                        .map_or(sl.fields.len(), Vec::len);
                    Some(ConstVal::List(
                        (0..count)
                            .map(|i| ConstVal::Member {
                                owner_ty: unw,
                                field_idx: i as u32,
                            })
                            .collect(),
                    ))
                }
                TypeKind::Bitstruct(bl) => Some(ConstVal::List(
                    (0..bl.fields.len())
                        .map(|i| ConstVal::Member {
                            owner_ty: unw,
                            field_idx: i as u32,
                        })
                        .collect(),
                )),
                TypeKind::Enum(el) => Some(ConstVal::List(
                    (0..el.assoc_fields.len())
                        .map(|i| ConstVal::Member {
                            owner_ty: unw,
                            field_idx: i as u32,
                        })
                        .collect(),
                )),
                _ => None,
            },
            "names" => match &self.types.get(unw).kind {
                TypeKind::Enum(e) => Some(ConstVal::List(
                    e.variants
                        .iter()
                        .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                        .collect(),
                )),
                _ => None,
            },
            "inf" => match self.types.get(self.types.underlying_repr(tid)).kind {
                TypeKind::Float { .. } => Some(ConstVal::Float(f64::INFINITY)),
                _ => None,
            },
            "nan" => match self.types.get(self.types.underlying_repr(tid)).kind {
                TypeKind::Float { .. } => Some(ConstVal::Float(f64::NAN)),
                _ => None,
            },
            "qname" => Some(ConstVal::String(
                self.canonical_type_qname(tid).into_bytes(),
            )),
            "name" => Some(ConstVal::String(
                self.canonical_type_short_name(tid).into_bytes(),
            )),
            "cname" => Some(ConstVal::String(
                self.canonical_type_cname(tid).into_bytes(),
            )),
            "is_anonymous" => Some(ConstVal::Bool(self.anon_sub_types.contains(&unw))),
            "is_nested" => Some(ConstVal::Bool(false)),
            "generic_args" => {
                let full = self.types.type_name(tid);
                let (mod_part, _) = full.rsplit_once("::")?;
                let args = self.generic_inst_args.get(mod_part)?;
                Some(ConstVal::List(
                    args.iter().map(|(_, v)| v.clone()).collect(),
                ))
            }
            "generic_qname" => {
                let full = self.types.type_name(tid);
                let (mod_part, short) = full.rsplit_once("::")?;
                let (origin_mod, _) = self.generic_inst_origin.get(mod_part)?;
                let head = short.split('.').next().unwrap_or(short);
                Some(ConstVal::String(
                    format!("{origin_mod}::{head}").into_bytes(),
                ))
            }
            "kind" => Some(ConstVal::Int(self.canonical_type_kind(tid))),
            "is_generic" => Some(ConstVal::Bool(self.type_is_generic_of(tid, None))),
            "is_ordered" => Some(ConstVal::Bool(self.type_is_ordered(tid))),
            "has_equals" => Some(ConstVal::Bool(self.type_has_equals(tid))),
            "min" => self.type_min_val(unw),
            "max" => self.type_max_val(unw),
            _ => {
                if let TypeKind::Enum(e) = &self.types.get(unw).kind {
                    for (idx, v) in e.variants.iter().enumerate() {
                        if v.name == prop {
                            self.note_enum_member_read(unw, idx);
                            return Some(v.const_value.clone().unwrap_or(ConstVal::Int(v.value)));
                        }
                    }
                }
                self.resolve_type_member_const(tid, prop)
            }
        }
    }

    pub(crate) fn type_is_generic_of(&self, tid: TypeId, template_name: Option<&str>) -> bool {
        let full = self.types.type_name(tid);
        let Some((mod_part, short)) = full.rsplit_once("::") else {
            return false;
        };
        if !self.generic_inst_mods.contains(mod_part) {
            return false;
        }
        match template_name {
            None => true,
            Some(want) => short == want,
        }
    }

    pub(crate) fn type_is_ordered(&self, mut tid: TypeId) -> bool {
        for _ in 0..32 {
            match self.types.get(tid).kind {
                TypeKind::Int { .. }
                | TypeKind::Float { .. }
                | TypeKind::Bool
                | TypeKind::Ptr(_)
                | TypeKind::Enum(_)
                | TypeKind::Bitstruct(_)
                | TypeKind::Fault
                | TypeKind::Typeid
                | TypeKind::Any
                | TypeKind::Interface(_)
                | TypeKind::FnPtr { .. }
                | TypeKind::Vector { .. } => return true,
                TypeKind::Struct(_) => {
                    return self
                        .find_operator_matching(tid, super::OperatorKind::Lt, Some(tid), false)
                        .is_some();
                }
                TypeKind::Distinct {
                    inner, is_inline, ..
                } => {
                    if self
                        .find_operator_matching(tid, super::OperatorKind::Lt, Some(tid), false)
                        .is_some()
                    {
                        return true;
                    }
                    if is_inline {
                        tid = inner;
                    } else {
                        return false;
                    }
                }
                TypeKind::Slice(elem) | TypeKind::Array { elem, .. } => {
                    tid = elem;
                }
                _ => return false,
            }
        }
        false
    }

    pub(crate) fn type_has_equals(&self, mut tid: TypeId) -> bool {
        for _ in 0..32 {
            match self.types.get(tid).kind {
                TypeKind::Int { .. }
                | TypeKind::Float { .. }
                | TypeKind::Bool
                | TypeKind::Ptr(_)
                | TypeKind::Enum(_)
                | TypeKind::Bitstruct(_)
                | TypeKind::Fault
                | TypeKind::Typeid
                | TypeKind::Any
                | TypeKind::Interface(_)
                | TypeKind::FnPtr { .. }
                | TypeKind::Vector { .. } => return true,
                TypeKind::Struct(_) => {
                    return self
                        .find_operator_matching(tid, super::OperatorKind::Eq, Some(tid), false)
                        .is_some();
                }
                TypeKind::Distinct {
                    inner, is_inline, ..
                } => {
                    if self
                        .find_operator_matching(tid, super::OperatorKind::Eq, Some(tid), false)
                        .is_some()
                    {
                        return true;
                    }
                    if is_inline {
                        tid = inner;
                    } else {
                        return false;
                    }
                }
                TypeKind::Slice(elem) | TypeKind::Array { elem, .. } => {
                    tid = elem;
                }
                _ => return false,
            }
        }
        false
    }

    pub(crate) fn canonical_type_kind(&self, tid: TypeId) -> i128 {
        if tid == TypeId::CT_UNTYPED_LIST {
            return 21;
        }
        match &self.types.get(tid).kind {
            TypeKind::Void => 0,
            TypeKind::Bool => 1,
            TypeKind::Int { signed: true, .. } => 2,
            TypeKind::Int { signed: false, .. } => 3,
            TypeKind::Float { .. } => 4,
            TypeKind::Typeid => 5,
            TypeKind::Fault => 6,
            TypeKind::Any => 7,
            TypeKind::Enum(e) => {
                if e.is_constset {
                    9
                } else {
                    8
                }
            }
            TypeKind::Struct(s) => {
                if s.is_union {
                    11
                } else {
                    10
                }
            }
            TypeKind::Bitstruct(_) => 12,
            TypeKind::FnPtr { .. } => 13,
            TypeKind::Optional(_) => 14,
            TypeKind::Array { .. } => 15,
            TypeKind::Slice(_) => 16,
            TypeKind::Vector { .. } => 17,
            TypeKind::Distinct { .. } => 18,
            TypeKind::Ptr(_) => 19,
            TypeKind::Interface(_) => 20,
        }
    }

    fn type_min_val(&self, tid: TypeId) -> Option<ConstVal> {
        match self.types.get(self.types.underlying_repr(tid)).kind {
            TypeKind::Int {
                bits,
                signed: false,
            } => {
                let _ = bits;
                Some(ConstVal::Uint(0))
            }
            TypeKind::Int { bits, signed: true } => {
                let min = if bits == 128 {
                    i128::MIN
                } else {
                    -(1i128 << (bits - 1))
                };
                Some(ConstVal::Int(min))
            }
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => Some(ConstVal::Float(-65504.0)),
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => Some(ConstVal::Float(f64::from(f32::from_bits(0xff7f_0000)))),
            TypeKind::Float { bits: 32, .. } => Some(ConstVal::Float(f64::from(f32::MIN))),
            TypeKind::Float { bits: 64, .. } => Some(ConstVal::Float(f64::MIN)),
            _ => None,
        }
    }

    fn type_max_val(&self, tid: TypeId) -> Option<ConstVal> {
        match self.types.get(self.types.underlying_repr(tid)).kind {
            TypeKind::Int {
                bits,
                signed: false,
            } => {
                let max = if bits == 128 {
                    u128::MAX
                } else {
                    (1u128 << bits) - 1
                };
                Some(ConstVal::Uint(max))
            }
            TypeKind::Int { bits, signed: true } => {
                let max = if bits == 128 {
                    i128::MAX
                } else {
                    (1i128 << (bits - 1)) - 1
                };
                Some(ConstVal::Int(max))
            }
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => Some(ConstVal::Float(65504.0)),
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => Some(ConstVal::Float(f64::from(f32::from_bits(0x7f7f_0000)))),
            TypeKind::Float { bits: 32, .. } => Some(ConstVal::Float(f64::from(f32::MAX))),
            TypeKind::Float { bits: 64, .. } => Some(ConstVal::Float(f64::MAX)),
            _ => None,
        }
    }

    fn is_stable_typeid_subtype_of(&self, sub_raw: u64, base_raw: u64) -> bool {
        if sub_raw == base_raw {
            return true;
        }
        let Some(mut cur) = self.find_type_by_stable_id(sub_raw) else {
            return false;
        };
        let Some(base) = self.find_type_by_stable_id(base_raw) else {
            return false;
        };
        for _ in 0..32 {
            if cur == base {
                return true;
            }
            if let Some(parent) = self.types.direct_inline_parent(cur) {
                cur = parent;
            } else {
                break;
            }
        }
        false
    }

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
                super::const_val_eq(&pv, sv)
            }
            CasePattern::Range(lo_e, hi_e) => {
                let (Some(lo), Some(hi)) = (self.eval_const_expr(lo_e), self.eval_const_expr(hi_e))
                else {
                    return false;
                };
                let ge = eval_const_binop(BinaryOp::Ge, sv.clone(), lo)
                    .is_some_and(|v| super::const_is_truthy(&v));
                let le = eval_const_binop(BinaryOp::Le, sv.clone(), hi)
                    .is_some_and(|v| super::const_is_truthy(&v));
                ge && le
            }
            CasePattern::Type(te) => {
                let tid = self.resolve_type(te);
                let base_raw = self.types.stable_typeid(tid);
                if let ConstVal::Typeid(sub_raw) = sv {
                    return self.is_stable_typeid_subtype_of(*sub_raw, base_raw);
                }
                let stable = ConstVal::Typeid(base_raw);
                super::const_val_eq(&stable, sv)
            }
        }
    }

    pub(crate) fn ct_case_is_truthy(&mut self, pat: &crate::c3::ast::CasePattern) -> bool {
        use crate::c3::ast::CasePattern;
        match pat {
            CasePattern::Single(e) | CasePattern::Range(e, _) => self
                .eval_const_expr(e)
                .is_some_and(|v| super::const_is_truthy(&v)),
            CasePattern::Type(_) => true,
        }
    }

    fn eval_is_defined(&mut self, expr: &Expr) -> bool {
        if let ExprKind::TypeProp { ty, prop } = &expr.kind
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
        match &expr.kind {
            ExprKind::InitList(elems) => elems
                .iter()
                .filter_map(|e| self.eval_const_expr(&e.value))
                .collect(),
            ExprKind::VectorLit(elems) => elems
                .iter()
                .filter_map(|e| self.eval_const_expr(e))
                .collect(),
            ExprKind::StringLit(bytes) | ExprKind::BytesLit(bytes) => bytes
                .iter()
                .map(|&b| ConstVal::Int(i128::from(b)))
                .collect(),
            ExprKind::TypeProp { ty, prop } => {
                let tid = self.resolve_type(ty);
                let unw = self.types.unwrap_distinct(tid);
                if prop == "params" {
                    return match &self.types.get(unw).kind {
                        TypeKind::FnPtr { params, .. } => (0..params.len())
                            .map(|i| ConstVal::Member {
                                owner_ty: tid,
                                field_idx: i as u32,
                            })
                            .collect(),
                        _ => Vec::new(),
                    };
                }
                if prop == "members" {
                    return match &self.types.get(unw).kind {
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
                        _ => Vec::new(),
                    };
                }
                if let TypeKind::Enum(el) = self.types.get(unw).kind.clone() {
                    if prop == "values" {
                        return el.variants.iter().map(|v| ConstVal::Int(v.value)).collect();
                    }
                    if prop == "names" {
                        return el
                            .variants
                            .iter()
                            .map(|v| ConstVal::String(v.name.as_bytes().to_vec()))
                            .collect();
                    }
                }
                Vec::new()
            }
            _ => match self.eval_const_typed(expr) {
                Some((_, ConstVal::List(items))) => items,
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
                        .filter_map(|i| self.decode_const_elem(&bytes, i, elem_ty))
                        .collect()
                }
                Some((ty, ConstVal::GlobalSlice { gid, len })) => {
                    let elem_ty = self.types.slice_elem(ty).unwrap_or(TypeId::CHAR);
                    if let Some(Some(crate::c3::hir::GlobalInit::Bytes(bytes))) =
                        self.global_inits.get(gid as usize).cloned()
                    {
                        (0..len as usize)
                            .filter_map(|i| self.decode_const_elem(&bytes, i, elem_ty))
                            .collect()
                    } else {
                        Vec::new()
                    }
                }
                Some((_, ConstVal::String(bytes))) => bytes
                    .into_iter()
                    .map(|b| ConstVal::Int(i128::from(b)))
                    .collect(),
                _ => Vec::new(),
            },
        }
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
                if let ExprKind::Ident(name) = &sub.kind {
                    if matches!(
                        op,
                        UnaryOp::PreInc | UnaryOp::PostInc | UnaryOp::PreDec | UnaryOp::PostDec
                    ) && self.ct_uninit_vars.contains(name)
                    {
                        self.err(
                            expr.span,
                            format!(
                                "The compile time variable '{name}' must be assigned a starting value before it can be modified."
                            ),
                        );
                        return;
                    }
                    if let Some(cur) = self.ct_var_env.get(name).cloned() {
                        let delta: i128 = match op {
                            UnaryOp::PreInc | UnaryOp::PostInc => 1,
                            UnaryOp::PreDec | UnaryOp::PostDec => -1,
                            _ => return,
                        };
                        let next = match cur {
                            ConstVal::Int(n) => ConstVal::Int(n.wrapping_add(delta)),
                            ConstVal::Uint(n) => {
                                ConstVal::Uint((n as i128).wrapping_add(delta) as u128)
                            }
                            _ => return,
                        };
                        self.ct_var_env.insert(name.clone(), next);
                    }
                }
            }
            ExprKind::Assign { op, lhs, rhs } => {
                if *op == AssignOp::Assign
                    && let ExprKind::TypeProp { ty, prop } = &lhs.kind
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
                if let ExprKind::Index {
                    base,
                    index,
                    from_end,
                } = &lhs.kind
                    && let ExprKind::Ident(name) = &base.kind
                    && name.starts_with('$')
                {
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
                    let rv_opt = if let (Some(ety), ExprKind::Ident(vn)) = (elem_ty_opt, &rhs.kind)
                        && let Some(ev) = self.lookup_enum_variant_const(ety, vn)
                    {
                        Some(ev)
                    } else if let Some(ety) = elem_ty_opt
                        && matches!(rhs.kind, ExprKind::InitList(_))
                    {
                        self.eval_const_for_type(rhs, ety)
                    } else {
                        self.eval_const_expr(rhs)
                    };
                    let Some(rv) = rv_opt else {
                        self.err(rhs.span, "The argument must be a constant value.");
                        return;
                    };
                    if let Some(ConstVal::List(mut items)) = self.ct_var_env.get(name).cloned() {
                        let len = items.len() as i128;
                        let idx = if *from_end { len - idx_raw } else { idx_raw };
                        if idx >= 0 && (idx as usize) < items.len() {
                            let slot = idx as usize;
                            if *op == AssignOp::Assign {
                                items[slot] = rv;
                            } else {
                                let bin = assign_op_to_bin(*op);
                                if let Some(nv) = eval_const_binop(bin, items[slot].clone(), rv) {
                                    items[slot] = nv;
                                }
                            }
                            self.ct_var_env.insert(name.clone(), ConstVal::List(items));
                        }
                        return;
                    }
                    if let Some(cur) = self.ct_var_env.get(name).cloned()
                        && matches!(cur, ConstVal::String(_) | ConstVal::Bytes(_))
                    {
                        let is_str = matches!(cur, ConstVal::String(_));
                        let mut bytes = match cur {
                            ConstVal::String(b) | ConstVal::Bytes(b) => b,
                            _ => unreachable!(),
                        };
                        let elem_ty = elem_ty_opt.unwrap_or(TypeId::CHAR);
                        let esz = self.types.size_of(elem_ty).max(1) as usize;
                        let len = (bytes.len() / esz) as i128;
                        let idx = if *from_end { len - idx_raw } else { idx_raw };
                        if idx >= 0 && (idx as usize) < (len as usize) {
                            let slot = idx as usize;
                            let next_val = if *op == AssignOp::Assign {
                                Some(rv)
                            } else if let Some(old_v) =
                                self.decode_const_elem(&bytes, slot, elem_ty)
                            {
                                eval_const_binop(assign_op_to_bin(*op), old_v, rv)
                            } else {
                                None
                            };
                            if let Some(nv) = next_val
                                && let Some(casted) = self.cast_const_val(nv, elem_ty)
                                && let Some(enc) = self.serialize_const_bytes(&casted, elem_ty)
                                && enc.len() == esz
                            {
                                bytes[slot * esz..(slot + 1) * esz].copy_from_slice(&enc);
                                let wrapped = if is_str {
                                    ConstVal::String(bytes)
                                } else {
                                    ConstVal::Bytes(bytes)
                                };
                                self.ct_var_env.insert(name.clone(), wrapped);
                            }
                        }
                        return;
                    }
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
                    let err_before = self.errors.len();
                    let typed_rhs = if *op == AssignOp::Assign
                        && !self.ct_untyped_vars.contains(name)
                        && let Some(&old_ty) = self.ct_var_types.get(name)
                        && matches!(rhs.kind, ExprKind::InitList(_))
                        && let Some(cv) = self.eval_const_for_type(rhs, old_ty)
                    {
                        Some((old_ty, cv))
                    } else {
                        self.eval_const_typed(rhs)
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
                        let nv_opt = if *op == AssignOp::CtConcatEq {
                            self.eval_const_ct_concat_vals(lty, lv, rty, rv)
                        } else {
                            eval_const_binop(assign_op_to_bin(*op), lv, rv).map(|v| (lty, v))
                        };
                        if let Some((new_ty, nv)) = nv_opt {
                            if *op == AssignOp::CtConcatEq
                                && (self.ct_untyped_vars.contains(name)
                                    || !self.types.is_slice(lty))
                            {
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

    pub(crate) fn eval_const_typed(&mut self, expr: &Expr) -> Option<(TypeId, ConstVal)> {
        let (ty, v) = self.eval_const_typed_inner(expr)?;
        Some((ty, self.bytes_as_scalar(v, ty)))
    }

    fn eval_const_typed_inner(&mut self, expr: &Expr) -> Option<(TypeId, ConstVal)> {
        match &expr.kind {
            ExprKind::IntLit(v, suf) => {
                use crate::c3::token::IntSuffix;
                let ty = match suf {
                    IntSuffix::I8 => TypeId::ICHAR,
                    IntSuffix::U8 => TypeId::CHAR,
                    IntSuffix::I16 => TypeId::SHORT,
                    IntSuffix::U16 => TypeId::USHORT,
                    IntSuffix::I32 => TypeId::INT,
                    IntSuffix::U32 => TypeId::UINT,
                    IntSuffix::Unsigned => {
                        if *v <= u32::MAX as u128 {
                            TypeId::UINT
                        } else if *v <= u64::MAX as u128 {
                            TypeId::ULONG
                        } else {
                            TypeId::UINT128
                        }
                    }
                    IntSuffix::I64 => TypeId::LONG,
                    IntSuffix::SignedLong => {
                        if *v <= i64::MAX as u128 {
                            TypeId::LONG
                        } else {
                            TypeId::INT128
                        }
                    }
                    IntSuffix::U64 => TypeId::ULONG,
                    IntSuffix::UnsignedLong => {
                        if *v <= u64::MAX as u128 {
                            TypeId::ULONG
                        } else {
                            TypeId::UINT128
                        }
                    }
                    IntSuffix::I128 => TypeId::INT128,
                    IntSuffix::U128 => TypeId::UINT128,
                    IntSuffix::None => {
                        if *v <= i32::MAX as u128 {
                            TypeId::INT
                        } else if *v <= i64::MAX as u128 {
                            TypeId::LONG
                        } else if *v <= i128::MAX as u128 {
                            TypeId::INT128
                        } else {
                            TypeId::UINT128
                        }
                    }
                    IntSuffix::NonDecimal => {
                        if *v <= i32::MAX as u128 {
                            TypeId::INT
                        } else if *v <= u32::MAX as u128 {
                            TypeId::UINT
                        } else if *v <= i64::MAX as u128 {
                            TypeId::LONG
                        } else if *v <= u64::MAX as u128 {
                            TypeId::ULONG
                        } else if *v <= i128::MAX as u128 {
                            TypeId::INT128
                        } else {
                            TypeId::UINT128
                        }
                    }
                };
                let cv = if self.types.int_info(ty).is_some_and(|(_, s)| !s) {
                    ConstVal::Uint(*v)
                } else {
                    ConstVal::Int(*v as i128)
                };
                Some((ty, cv))
            }
            ExprKind::FloatLit(v, suf) => {
                let ty = match suf {
                    crate::c3::token::FloatSuffix::F32 => TypeId::FLOAT,
                    _ => TypeId::DOUBLE,
                };
                Some((ty, ConstVal::Float(*v)))
            }
            ExprKind::BoolLit(b) => Some((TypeId::BOOL, ConstVal::Bool(*b))),
            ExprKind::CharLit(v, w) => {
                let ty = match w {
                    0 | 1 => TypeId::CHAR,
                    2 => TypeId::USHORT,
                    3 | 4 => TypeId::UINT,
                    _ => TypeId::ULONG,
                };
                Some((ty, ConstVal::Uint(u128::from(*v))))
            }
            ExprKind::Ident(name) => {
                if let Some(cv) = self.ct_var_env.get(name).cloned() {
                    let ty = self
                        .ct_var_types
                        .get(name)
                        .copied()
                        .unwrap_or_else(|| self.const_default_type(&cv));
                    return Some((ty, cv));
                }
                if let Some(cv) = self.generic_const_env.get(name).cloned() {
                    let ty = self
                        .generic_const_types
                        .get(name)
                        .copied()
                        .unwrap_or_else(|| self.const_default_type(&cv));
                    return Some((ty, cv));
                }
                if let Some((ty, cv)) = self.lookup_const_in_scope(name) {
                    return Some((ty, cv));
                }
                if let Some((super::ScopeBinding::Local(lid), _)) = self.lookup_scope(name)
                    && let Some(cv) = self.local_const_vals.get(&lid).cloned()
                {
                    let ty = self.cur_locals[lid.0 as usize].ty;
                    return Some((ty, cv));
                }
                let v = self.eval_const_expr(expr)?;
                Some((self.const_default_type(&v), v))
            }
            ExprKind::Binary {
                op: BinaryOp::CtConcat,
                lhs,
                rhs,
            } => self.eval_const_ct_concat(lhs, rhs),
            ExprKind::Binary {
                op: op @ (BinaryOp::Add | BinaryOp::Sub),
                lhs,
                rhs,
            } => {
                if let Some((lty, lv)) = self.eval_const_typed(lhs)
                    && let Some(rv) = self.eval_const_expr(rhs)
                    && let Some(res) = self.eval_const_ptr_offset(*op, lty, &lv, rhs, &rv)
                {
                    return Some(res);
                }
                let v = self.eval_const_expr(expr)?;
                Some((self.const_default_type(&v), v))
            }
            ExprKind::Unary {
                op: op @ (UnaryOp::Pos | UnaryOp::Neg | UnaryOp::BitNot | UnaryOp::LogNot),
                expr: sub,
            } => {
                if *op == UnaryOp::Neg
                    && let ExprKind::IntLit(
                        v,
                        crate::c3::token::IntSuffix::None | crate::c3::token::IntSuffix::NonDecimal,
                    ) = &sub.kind
                    && *v <= (1u128 << 127)
                {
                    let ty = if *v <= 0x8000_0000 {
                        TypeId::INT
                    } else if *v <= 0x8000_0000_0000_0000 {
                        TypeId::LONG
                    } else {
                        TypeId::INT128
                    };
                    let neg = (*v).wrapping_neg() as i128;
                    return Some((ty, ConstVal::Int(neg)));
                }
                let (sub_ty, sv) = self.eval_const_typed(sub)?;
                if *op == UnaryOp::LogNot {
                    return Some((TypeId::BOOL, ConstVal::Bool(!super::const_is_truthy(&sv))));
                }
                let u = self.types.underlying_repr(sub_ty);
                if let Some((bits, _)) = self.types.int_info(u) {
                    let res_ty = if bits < 32 { TypeId::INT } else { sub_ty };
                    let raw = match op {
                        UnaryOp::Pos => Some(sv),
                        UnaryOp::Neg => match sv {
                            ConstVal::Int(n) => Some(ConstVal::Int(n.wrapping_neg())),
                            ConstVal::Uint(n) => Some(ConstVal::Uint(n.wrapping_neg())),
                            _ => None,
                        },
                        UnaryOp::BitNot => match sv {
                            ConstVal::Int(n) => Some(ConstVal::Int(!n)),
                            ConstVal::Uint(n) => Some(ConstVal::Uint(!n)),
                            _ => None,
                        },
                        _ => None,
                    }?;
                    let masked = self.cast_const_val(raw.clone(), res_ty).unwrap_or(raw);
                    return Some((res_ty, masked));
                }
                let v = self.eval_const_expr(expr)?;
                Some((self.const_default_type(&v), v))
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: sub,
            } => {
                if let Some(cv) = self.eval_const_addr_of_symbol(sub) {
                    let ty = match cv {
                        ConstVal::GlobalAddr { gid, .. } => {
                            let gty = self.globals[gid as usize].ty;
                            self.types.make_ptr(gty)
                        }
                        ConstVal::Fn(fid) => self.wrap_fn_typeof_tid(crate::c3::hir::FnId(fid)),
                        _ => TypeId::VOID_PTR,
                    };
                    return Some((ty, cv));
                }
                let v = self.eval_const_expr(expr)?;
                Some((self.const_default_type(&v), v))
            }
            ExprKind::Path {
                segments,
                generic_args,
            } => {
                if generic_args.is_empty() && segments.len() == 2 && segments[0] == "untypedlist" {
                    let cv = self.eval_type_prop_const(TypeId::CT_UNTYPED_LIST, &segments[1])?;
                    let rty = if segments[1] == "kind" {
                        self.lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                            .map(|(_, t)| t)
                            .unwrap_or(TypeId::INT)
                    } else {
                        self.const_default_type(&cv)
                    };
                    return Some((rty, cv));
                }
                if generic_args.is_empty() && segments.len() >= 2 {
                    let mod_prefix = segments[..segments.len() - 1].join("::");
                    let leaf = segments.last().unwrap();
                    if let Some((ty, cv)) = self.lookup_const_qualified(&mod_prefix, leaf) {
                        return Some((ty, cv));
                    }
                }
                let v = self.eval_const_expr(expr)?;
                Some((self.const_default_type(&v), v))
            }
            ExprKind::Cast { ty, expr: sub } => {
                let target = if let crate::c3::ast::TypeExprKind::InferredArray(ref ete) = ty.kind {
                    let ety = self.resolve_type(ete);
                    let len = self.infer_init_array_len(sub);
                    self.types.make_array(ety, len)
                } else {
                    self.resolve_type(ty)
                };
                if matches!(sub.kind, ExprKind::InitList(_)) {
                    let cv = self.eval_const_for_type(sub, target)?;
                    return Some((target, cv));
                }
                let (src_ty, v) = self.eval_const_typed(sub)?;
                if let ConstVal::List(ref items) = v {
                    self.validate_ct_list_cast(items, target, expr.span);
                }
                let cv = self.cast_const_val_from(Some(src_ty), v, target)?;
                Some((target, cv))
            }
            ExprKind::TypedInit { ty, elems } => {
                let target = self.resolve_typed_init_target(ty, elems);
                let cv = self.eval_const_for_type(expr, target)?;
                Some((target, cv))
            }
            ExprKind::TypeProp { ty, prop } => {
                let tid = self.resolve_type(ty);
                let cv = self.eval_type_prop_const(tid, prop)?;
                let rty = if prop == "kind" {
                    self.lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT)
                } else if matches!(self.types.get(tid).kind, TypeKind::Enum(_))
                    && self.lookup_enum_variant_const(tid, prop).is_some()
                {
                    tid
                } else if prop == "values"
                    && let TypeKind::Enum(ref el) = self.types.get(tid).kind
                {
                    self.types.make_array(tid, el.variants.len() as u64)
                } else if matches!(prop.as_str(), "min" | "max" | "inf" | "nan") {
                    match &self.types.get(tid).kind {
                        TypeKind::Enum(e) if !e.is_constset => e.backing,
                        _ => tid,
                    }
                } else if matches!(
                    prop.as_str(),
                    "sizeof" | "size" | "alignof" | "alignment" | "len" | "elements"
                ) {
                    TypeId::ISZ
                } else {
                    self.const_default_type(&cv)
                };
                Some((rty, cv))
            }
            ExprKind::Field { base, name } => {
                if let Some(read) = self.fold_const_member_read(expr) {
                    return read;
                }
                if name == "ordinal" {
                    let mark = self.errors.len();
                    if let Some((bty, bv)) = self.eval_const_typed(base)
                        && let Some(ords) = self.const_vector_ordinals(bty, &bv)
                    {
                        return Some(ords);
                    }
                    self.errors.truncate(mark);
                }
                if let ExprKind::Cast { ty, .. } = &base.kind {
                    let err_mark = self.errors.len();
                    let cty = self.resolve_type(ty);
                    self.errors.truncate(err_mark);
                    if matches!(
                        self.types.get(self.types.unwrap_distinct(cty)).kind,
                        TypeKind::Bitstruct(_)
                    ) {
                        self.err(
                            base.span,
                            "This expression cannot be evaluated at compile time.",
                        );
                        return None;
                    }
                }
                if name == "kind" {
                    let cv = self.eval_const_field(base, name)?;
                    let tk_ty = self
                        .lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT);
                    return Some((tk_ty, cv));
                }
                if let Some(enum_tid) = match &base.kind {
                    ExprKind::Ident(tname) => self.lookup_type_in_scope(tname),
                    ExprKind::Path { segments, .. } if segments.len() >= 2 => {
                        let prefix = segments[..segments.len() - 1].join("::");
                        self.lookup_type_qualified_with_mod(&prefix, segments.last().unwrap())
                            .map(|(_, t)| t)
                    }
                    _ => None,
                } && matches!(self.types.get(enum_tid).kind, TypeKind::Enum(_))
                    && let Some(cv) = self.lookup_enum_variant_const(enum_tid, name)
                {
                    return Some((enum_tid, cv));
                }
                let resolved_ct_name: Option<String> = if name.starts_with('$') {
                    match self.ct_var_env.get(name).cloned() {
                        Some(ConstVal::String(b) | ConstVal::Bytes(b)) => {
                            core::str::from_utf8(&b).ok().map(String::from)
                        }
                        Some(ConstVal::Member {
                            owner_ty,
                            field_idx,
                        }) => self
                            .eval_member_prop(owner_ty, field_idx, "name")
                            .and_then(|cv| match cv {
                                ConstVal::String(b) => String::from_utf8(b).ok(),
                                _ => None,
                            }),
                        _ => None,
                    }
                } else {
                    None
                };
                let fname = resolved_ct_name.as_deref().unwrap_or(name);
                if let Some((bty, bv)) = self.eval_const_typed(base) {
                    if let ConstVal::Bytes(ref b) = bv {
                        let unw = self.types.unwrap_distinct(bty);
                        let lookup_ty = match &self.types.get(unw).kind {
                            TypeKind::Enum(el) if el.is_inline_backing => el.backing,
                            _ => bty,
                        };
                        if let Some((off, fty, None)) = self.types.lookup_field(lookup_ty, fname) {
                            let start = off as usize;
                            let sz = self.types.size_of(fty) as usize;
                            if start + sz <= b.len()
                                && let Some(cv) =
                                    self.decode_const_elem(&b[start..start + sz], 0, fty)
                            {
                                return Some((fty, cv));
                            }
                        }
                    }
                    if let Some(pair) = self.extract_bitstruct_or_enum_assoc_field(bty, &bv, fname)
                    {
                        return Some(pair);
                    }
                }
                let v = self.eval_const_expr(expr)?;
                Some((self.const_default_type(&v), v))
            }
            ExprKind::Call { callee, .. } => {
                self.last_ct_ret_ty = None;
                let cv = self.eval_const_expr(expr)?;
                let inferred_ret = self.last_ct_ret_ty.take();
                if let Some((mmod, mdecl)) = self.resolve_macro_callee(callee, expr.span)
                    && let Some(ref ret_te) = mdecl.ret
                {
                    let eff_mod = if mmod == "__prelude__" {
                        self.prelude_macro_origin
                            .get(&mdecl.name)
                            .cloned()
                            .unwrap_or(mmod)
                    } else {
                        mmod
                    };
                    let saved = core::mem::replace(&mut self.cur_mod, eff_mod);
                    let rty = self.resolve_type(ret_te);
                    self.cur_mod = saved;
                    return Some((rty, cv));
                }
                let rty = inferred_ret.unwrap_or_else(|| self.const_default_type(&cv));
                Some((rty, cv))
            }
            ExprKind::Slice { base, .. } => {
                let (bty, _) = self.eval_const_typed(base)?;
                let cv = self.eval_const_expr(expr)?;
                let bu = self.types.unwrap_distinct(bty);
                let elem = self
                    .types
                    .array_info(bu)
                    .map(|(e, _)| e)
                    .or_else(|| self.types.vector_info(bu).map(|(e, _)| e))
                    .or_else(|| self.types.slice_elem(bu));
                let rty = elem
                    .map(|e| self.types.make_slice(e))
                    .unwrap_or_else(|| self.const_default_type(&cv));
                Some((rty, cv))
            }
            ExprKind::Index { base, .. } => {
                let (bty, _) = self.eval_const_typed(base)?;
                let cv = self.eval_const_expr(expr)?;
                let bu = self.types.unwrap_distinct(bty);
                let elem = self
                    .types
                    .array_info(bu)
                    .map(|(e, _)| e)
                    .or_else(|| self.types.vector_info(bu).map(|(e, _)| e))
                    .or_else(|| self.types.slice_elem(bu));
                let rty = elem.unwrap_or_else(|| self.const_default_type(&cv));
                Some((rty, cv))
            }
            ExprKind::BuiltinCall { name, args } => {
                let cv = self.eval_builtin_const(name, args, expr.span)?;
                if matches!(name.as_str(), "wstr16" | "wstr32")
                    && let ConstVal::List(ref items) = cv
                {
                    let ety = if name == "wstr16" {
                        TypeId::USHORT
                    } else {
                        TypeId::UINT
                    };
                    return Some((self.types.make_array(ety, items.len() as u64), cv));
                }
                if matches!(
                    name.as_str(),
                    "ceil"
                        | "floor"
                        | "trunc"
                        | "round"
                        | "abs"
                        | "copysign"
                        | "fma"
                        | "min"
                        | "max"
                ) && let Some(first) = args.first()
                    && let Some((aty, _)) = self.eval_const_typed(first)
                {
                    return Some((aty, cv));
                }
                Some((self.const_default_type(&cv), cv))
            }
            ExprKind::Unary {
                op: UnaryOp::TempAddrOf,
                expr: sub,
            } => {
                if !self.in_global_init {
                    return None;
                }
                let (sub_ty, sub_cv) = self.eval_const_typed(sub)?;
                if matches!(
                    self.types.get(self.types.unwrap_distinct(sub_ty)).kind,
                    TypeKind::Any | TypeKind::Interface(_)
                ) {
                    return None;
                }
                let gid = self.alloc_const_val_global(sub_cv, sub_ty, expr.span)?;
                self.globals[gid.0 as usize].is_const = false;
                Some((
                    self.types.make_ptr(sub_ty),
                    ConstVal::GlobalAddr {
                        gid: gid.0,
                        offset: 0,
                    },
                ))
            }
            ExprKind::StringLit(b) => Some((TypeId::STRING, ConstVal::String(b.clone()))),
            ExprKind::BytesLit(b) => {
                let arr_ty = self.types.make_array(TypeId::CHAR, b.len() as u64);
                Some((arr_ty, ConstVal::Bytes(b.clone())))
            }
            _ => {
                let v = self.eval_const_expr(expr)?;
                Some((self.const_default_type(&v), v))
            }
        }
    }

    /// The ordinals of constant enum vector `cv` of type `ty`, typed as a
    /// vector of the enum's backing type.
    fn const_vector_ordinals(&mut self, ty: TypeId, cv: &ConstVal) -> Option<(TypeId, ConstVal)> {
        let (elem, _) = self.types.vector_info(ty)?;
        let TypeKind::Enum(ref el) = self.types.get(self.types.unwrap_distinct(elem)).kind else {
            return None;
        };
        if el.is_constset {
            return None;
        }
        let backing = el.backing;
        let lanes = self.const_vector_lanes(ty, cv)?;
        let vty = self.types.vector_with_elem(ty, backing)?;
        Some((vty, self.const_vector(vty, lanes)))
    }

    /// Constant vector of type `ty` with `lanes`, in the byte form an
    /// initializer list of that type folds to.
    fn const_vector(&self, ty: TypeId, lanes: Vec<ConstVal>) -> ConstVal {
        let list = ConstVal::List(lanes);
        self.serialize_const_bytes(&list, ty)
            .map_or(list, ConstVal::Bytes)
    }

    /// The lanes of constant vector `cv` of type `ty`.
    fn const_vector_lanes(&self, ty: TypeId, cv: &ConstVal) -> Option<Vec<ConstVal>> {
        let (elem, len) = self.types.vector_info(ty)?;
        match cv {
            ConstVal::List(items) => Some(items.clone()),
            ConstVal::Bytes(b) => (0..len as usize)
                .map(|i| self.decode_const_elem(b, i, elem))
                .collect(),
            _ => None,
        }
    }

    pub(crate) fn decode_const_elem(
        &self,
        bytes: &[u8],
        idx: usize,
        elem_ty: TypeId,
    ) -> Option<ConstVal> {
        let ut = self.types.underlying_repr(elem_ty);
        let esz = self.types.size_of(ut) as usize;
        if esz == 0 {
            return Some(ConstVal::Int(0));
        }
        let start = idx.checked_mul(esz)?;
        let slice = bytes.get(start..start.checked_add(esz)?)?;
        match self.types.get(ut).kind {
            TypeKind::Bool => Some(ConstVal::Bool(slice[0] != 0)),
            TypeKind::Int { bits, signed } => {
                let mut raw_bytes = [0u8; 16];
                raw_bytes[..esz.min(16)].copy_from_slice(&slice[..esz.min(16)]);
                let raw = u128::from_le_bytes(raw_bytes);
                if signed {
                    let sign_bit = 1u128 << (bits - 1);
                    let sval = if bits < 128 && (raw & sign_bit) != 0 {
                        (raw | !((1u128 << bits) - 1)) as i128
                    } else {
                        raw as i128
                    };
                    Some(ConstVal::Int(sval))
                } else {
                    Some(ConstVal::Uint(raw))
                }
            }
            TypeKind::Float {
                bits: 16,
                bfloat: false,
            } => {
                let arr: [u8; 2] = slice.try_into().ok()?;
                Some(ConstVal::Float(crate::c3::float16::f16_bits_to_f64(
                    u16::from_le_bytes(arr),
                )))
            }
            TypeKind::Float {
                bits: 16,
                bfloat: true,
            } => {
                let arr: [u8; 2] = slice.try_into().ok()?;
                Some(ConstVal::Float(crate::c3::float16::bf16_bits_to_f64(
                    u16::from_le_bytes(arr),
                )))
            }
            TypeKind::Float { bits: 32, .. } => {
                let arr: [u8; 4] = slice.try_into().ok()?;
                Some(ConstVal::Float(f64::from(f32::from_le_bytes(arr))))
            }
            TypeKind::Float { bits: 64, .. } => {
                let arr: [u8; 8] = slice.try_into().ok()?;
                Some(ConstVal::Float(f64::from_le_bytes(arr)))
            }
            _ => Some(ConstVal::Bytes(slice.to_vec())),
        }
    }

    fn cast_const_val_from(
        &self,
        src_ty: Option<TypeId>,
        v: ConstVal,
        target: TypeId,
    ) -> Option<ConstVal> {
        let ut = self.types.underlying_repr(target);
        if let TypeKind::Vector { elem: to_elem, len } = self.types.get(ut).kind {
            let esz = self.types.size_of(to_elem) as usize;
            let mut out = Vec::with_capacity((len as usize).saturating_mul(esz));
            let to_elem_u = self.types.underlying_repr(to_elem);
            let to_is_int = self.types.is_int(to_elem_u);
            match &v {
                ConstVal::List(items) => {
                    let src_elem = src_ty.and_then(|st| {
                        self.types
                            .vector_info(st)
                            .map(|(e, _)| e)
                            .or_else(|| self.types.array_info(st).map(|(e, _)| e))
                            .or_else(|| self.types.slice_elem(st))
                    });
                    let src_is_bool =
                        src_elem.is_some_and(|e| self.types.is_bool(self.types.underlying_repr(e)));
                    for i in 0..(len as usize) {
                        let item = items.get(i).cloned().unwrap_or(ConstVal::Int(0));
                        let conv =
                            if (src_is_bool || matches!(item, ConstVal::Bool(_))) && to_is_int {
                                let mask = if super::const_is_truthy(&item) {
                                    -1i128
                                } else {
                                    0
                                };
                                self.cast_const_val(ConstVal::Int(mask), to_elem)?
                            } else {
                                self.cast_const_val(item, to_elem)?
                            };
                        out.extend_from_slice(&self.serialize_const_bytes(&conv, to_elem)?);
                    }
                    return Some(ConstVal::Bytes(out));
                }
                ConstVal::Bytes(b) | ConstVal::String(b) => {
                    let src_elem = src_ty
                        .and_then(|st| {
                            self.types
                                .vector_info(st)
                                .map(|(e, _)| e)
                                .or_else(|| self.types.array_info(st).map(|(e, _)| e))
                                .or_else(|| self.types.slice_elem(st))
                        })
                        .unwrap_or(TypeId::CHAR);
                    let src_is_bool = self.types.is_bool(self.types.underlying_repr(src_elem));
                    for i in 0..(len as usize) {
                        let item = self
                            .decode_const_elem(b, i, src_elem)
                            .unwrap_or(ConstVal::Int(0));
                        let conv = if src_is_bool && to_is_int {
                            let mask = if super::const_is_truthy(&item) {
                                -1i128
                            } else {
                                0
                            };
                            self.cast_const_val(ConstVal::Int(mask), to_elem)?
                        } else {
                            self.cast_const_val(item, to_elem)?
                        };
                        out.extend_from_slice(&self.serialize_const_bytes(&conv, to_elem)?);
                    }
                    return Some(ConstVal::Bytes(out));
                }
                _ => {
                    // Scalar broadcast / splat: `(int[<4>])9` or `(MyVec)5`.
                    let elem_cv = self.cast_const_val(v, to_elem)?;
                    let elem_bytes = self.serialize_const_bytes(&elem_cv, to_elem)?;
                    for _ in 0..len {
                        out.extend_from_slice(&elem_bytes);
                    }
                    return Some(ConstVal::Bytes(out));
                }
            }
        }
        if ut == TypeId::BOOL
            && src_ty.is_some_and(|st| self.types.is_slice(self.types.unwrap_distinct(st)))
        {
            let non_empty = match &v {
                ConstVal::Bytes(b) | ConstVal::String(b) => !b.is_empty(),
                ConstVal::List(items) => !items.is_empty(),
                ConstVal::GlobalSlice { len, .. } => *len != 0,
                ConstVal::Null => false,
                _ => super::const_is_truthy(&v),
            };
            return Some(ConstVal::Bool(non_empty));
        }
        self.cast_const_val(v, target)
    }

    /// `v` as a value of the integer, floating or `bool` type `ty`, wrapped
    /// to its width; `None` for another type or value.
    pub(crate) fn scalar_const_of_type(&self, v: &ConstVal, ty: TypeId) -> Option<ConstVal> {
        let ut = self.types.underlying_repr(ty);
        let scalar = matches!(
            self.types.get(ut).kind,
            TypeKind::Int { .. } | TypeKind::Float { .. } | TypeKind::Bool
        );
        let numeric = matches!(
            v,
            ConstVal::Int(_) | ConstVal::Uint(_) | ConstVal::Float(_) | ConstVal::Bool(_)
        );
        if scalar && numeric {
            self.cast_const_val(v.clone(), ty)
        } else {
            None
        }
    }

    fn cast_const_val(&self, v: ConstVal, target: TypeId) -> Option<ConstVal> {
        let ut = self.types.underlying_repr(target);
        match self.types.get(ut).kind {
            TypeKind::Bool => Some(ConstVal::Bool(super::const_is_truthy(&v))),
            TypeKind::Int { bits, signed } => {
                let raw: u128 = match v {
                    ConstVal::Int(n) => n as u128,
                    ConstVal::Uint(n) => n,
                    ConstVal::Float(f) => f as i128 as u128,
                    ConstVal::Bool(b) => u128::from(b),
                    _ => return None,
                };
                let masked = if bits == 128 {
                    raw
                } else {
                    raw & ((1u128 << bits) - 1)
                };
                if signed {
                    let sign_bit = 1u128 << (bits - 1);
                    let signed_val = if (masked & sign_bit) != 0 && bits < 128 {
                        (masked | !((1u128 << bits) - 1)) as i128
                    } else {
                        masked as i128
                    };
                    Some(ConstVal::Int(signed_val))
                } else {
                    Some(ConstVal::Uint(masked))
                }
            }
            TypeKind::Float { bits, bfloat } => {
                use crate::c3::float16::{
                    bf16_bits_to_f64, f16_bits_to_f64, f64_to_bf16_bits, f64_to_f16_bits,
                    u128_to_bf16_bits_exact, u128_to_f16_bits_exact, u128_to_f32_exact,
                    u128_to_f64_exact,
                };
                let f = match (bits, bfloat, v) {
                    (16, false, ConstVal::Int(n)) => {
                        f16_bits_to_f64(u128_to_f16_bits_exact(n.unsigned_abs(), n < 0))
                    }
                    (16, false, ConstVal::Uint(n)) => {
                        f16_bits_to_f64(u128_to_f16_bits_exact(n, false))
                    }
                    (16, false, ConstVal::Float(f)) => f16_bits_to_f64(f64_to_f16_bits(f)),
                    (16, true, ConstVal::Int(n)) => {
                        bf16_bits_to_f64(u128_to_bf16_bits_exact(n.unsigned_abs(), n < 0))
                    }
                    (16, true, ConstVal::Uint(n)) => {
                        bf16_bits_to_f64(u128_to_bf16_bits_exact(n, false))
                    }
                    (16, true, ConstVal::Float(f)) => bf16_bits_to_f64(f64_to_bf16_bits(f)),
                    (32, _, ConstVal::Int(n)) => {
                        f64::from(u128_to_f32_exact(n.unsigned_abs(), n < 0))
                    }
                    (32, _, ConstVal::Uint(n)) => f64::from(u128_to_f32_exact(n, false)),
                    (32, _, ConstVal::Float(f)) => f64::from(f as f32),
                    (_, _, ConstVal::Int(n)) => u128_to_f64_exact(n.unsigned_abs(), n < 0),
                    (_, _, ConstVal::Uint(n)) => u128_to_f64_exact(n, false),
                    (_, _, ConstVal::Float(f)) => f,
                    (_, _, ConstVal::Bool(b)) => {
                        if b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => return None,
                };
                Some(ConstVal::Float(f))
            }
            TypeKind::Array { elem, len } => match v {
                ConstVal::String(b) | ConstVal::Bytes(b)
                    if self.types.size_of(elem) == 1 && b.len() <= len as usize =>
                {
                    let mut out = alloc::vec![0u8; len as usize];
                    out[..b.len()].copy_from_slice(&b);
                    Some(ConstVal::Bytes(out))
                }
                ConstVal::List(items) if items.len() == len as usize => {
                    let esz = self.types.size_of(elem) as usize;
                    let mut out = Vec::with_capacity((len as usize).saturating_mul(esz));
                    let mut all_bytes = true;
                    for item in &items {
                        if let Some(conv) = self.cast_const_val(item.clone(), elem)
                            && let Some(enc) = self.serialize_const_bytes(&conv, elem)
                        {
                            out.extend_from_slice(&enc);
                        } else {
                            all_bytes = false;
                            break;
                        }
                    }
                    if all_bytes {
                        Some(ConstVal::Bytes(out))
                    } else {
                        Some(ConstVal::List(items))
                    }
                }
                _ => Some(v),
            },
            _ => Some(v),
        }
    }

    pub(crate) fn const_default_type(&self, v: &ConstVal) -> TypeId {
        match v {
            ConstVal::Int(n) => {
                if *n >= i128::from(i32::MIN) && *n <= i128::from(i32::MAX) {
                    TypeId::INT
                } else if *n >= i128::from(i64::MIN) && *n <= i128::from(i64::MAX) {
                    TypeId::LONG
                } else {
                    TypeId::INT128
                }
            }
            ConstVal::Uint(n) => {
                if *n <= u128::from(u32::MAX) {
                    TypeId::UINT
                } else if *n <= u128::from(u64::MAX) {
                    TypeId::ULONG
                } else {
                    TypeId::UINT128
                }
            }
            ConstVal::Float(_) => TypeId::DOUBLE,
            ConstVal::Bool(_) => TypeId::BOOL,
            ConstVal::String(_) | ConstVal::Bytes(_) => TypeId::STRING,
            ConstVal::Null => TypeId::VOID_PTR,
            ConstVal::Fault(_) => TypeId::FAULT,
            ConstVal::Typeid(_) => TypeId::TYPEID,
            ConstVal::List(_)
            | ConstVal::GlobalAddr { .. }
            | ConstVal::GlobalSlice { .. }
            | ConstVal::GlobalValue { .. }
            | ConstVal::Fn(_) => TypeId::VOID_PTR,
            ConstVal::Member { .. } => TypeId::INT,
        }
    }

    pub(crate) fn eval_reflect_prop(&mut self, arg: &Expr, prop: &str) -> Option<ConstVal> {
        if let ExprKind::CtEval(inner) = &arg.kind
            && let Some(s) = self.eval_const_str_name(inner)
        {
            let synth = if s.contains("::") {
                Expr {
                    kind: ExprKind::Path {
                        segments: s.split("::").map(String::from).collect(),
                        generic_args: Vec::new(),
                    },
                    span: arg.span,
                }
            } else {
                Expr {
                    kind: ExprKind::Ident(s),
                    span: arg.span,
                }
            };
            return self.eval_reflect_prop(&synth, prop);
        }
        let err_mark = self.errors.len();
        let maybe_member = self.eval_const_expr(arg);
        let member_ok = self.errors.len() == err_mark;
        self.errors.truncate(err_mark);
        if member_ok
            && let Some(ConstVal::Member {
                owner_ty,
                field_idx,
            }) = maybe_member
        {
            if let Some(v) = self.eval_member_prop(owner_ty, field_idx, prop) {
                return Some(v);
            }
            if let Some(ConstVal::Typeid(raw)) = self.eval_member_prop(owner_ty, field_idx, "type")
                && let Some(fty) = self.find_type_by_stable_id(raw)
            {
                return self.eval_type_prop_const(fty, prop);
            }
        }
        if matches!(prop, "name" | "nameof" | "qname" | "cname")
            && let Some(sym_res) = self.eval_reflect_symbol_name(arg, prop)
        {
            return sym_res;
        }
        let field_lookup = match &arg.kind {
            ExprKind::Field { base, name } => {
                let err_mark = self.errors.len();
                let base_ty = self.resolve_type_or_expr_type(base);
                self.errors.truncate(err_mark);
                Some((base_ty, name.as_str()))
            }
            ExprKind::TypeProp { ty, prop: fname } => {
                let err_mark = self.errors.len();
                let base_ty = self.resolve_type(ty);
                self.errors.truncate(err_mark);
                Some((base_ty, fname.as_str()))
            }
            _ => None,
        };
        if let Some((base_ty, name)) = field_lookup {
            let owner = self.types.ptr_elem(base_ty).unwrap_or(base_ty);
            if let Some((offset, fty, _)) = self.types.lookup_field(owner, name) {
                match prop {
                    "offset" => return Some(ConstVal::Uint(u128::from(offset))),
                    "name" | "nameof" => return Some(ConstVal::String(name.as_bytes().to_vec())),
                    "qname" => {
                        let q = format!("{}.{}", self.canonical_type_qname(owner), name);
                        return Some(ConstVal::String(q.into_bytes()));
                    }
                    "size" | "sizeof" => {
                        return Some(ConstVal::Uint(u128::from(self.types.size_of(fty))));
                    }
                    "alignment" | "alignof" => {
                        return Some(ConstVal::Uint(u128::from(self.types.align_of(fty))));
                    }
                    "type" => return Some(ConstVal::Typeid(self.types.stable_typeid(fty))),
                    "is_optional" => return Some(ConstVal::Bool(self.types.is_optional(fty))),
                    _ => return self.eval_type_prop_const(fty, prop),
                }
            }
        }
        match prop {
            "param_struct" => {
                let err_mark = self.errors.len();
                let tid = self.resolve_typeof_preserving_fn(arg);
                self.errors.truncate(err_mark);
                let stid = self.get_or_build_param_struct_for_type(tid)?;
                Some(ConstVal::Typeid(self.types.stable_typeid(stid)))
            }
            "is_const" => {
                let err_mark = self.errors.len();
                let ok = self.eval_const_expr(arg).is_some() && self.errors.len() == err_mark;
                self.errors.truncate(err_mark);
                Some(ConstVal::Bool(ok))
            }
            "is_optional" => {
                let err_mark = self.errors.len();
                let tid = self.resolve_type_or_expr_type(arg);
                self.errors.truncate(err_mark);
                Some(ConstVal::Bool(self.types.is_optional(tid)))
            }
            "qname" | "name" | "cname" => {
                let tid = self.try_resolve_expr_as_type_id(arg)?;
                self.eval_type_prop_const(tid, prop)
            }
            _ => {
                let err_mark = self.errors.len();
                let saved_eg = self.evaluating_global.take();
                let saved_el = self.evaluating_local_init.take();
                let tid = self.resolve_type_or_expr_type(arg);
                self.evaluating_global = saved_eg;
                self.evaluating_local_init = saved_el;
                let tid = if prop == "kind" {
                    tid
                } else {
                    self.types.unwrap_optional(tid)
                };
                if tid == TypeId::VOID
                    && self.try_resolve_expr_as_type_id(arg).is_none()
                    && matches!(prop, "size" | "sizeof" | "alignment" | "alignof")
                {
                    self.errors.truncate(err_mark);
                    return None;
                }
                let res = self.eval_type_prop_const(tid, prop);
                if self.in_defined_probe || res.is_none() {
                    self.errors.truncate(err_mark);
                }
                res
            }
        }
    }

    /// Returns `Some(Some(val))` for matched symbol property, `Some(None)` when the property does
    /// not exist on that symbol kind (e.g. `cname` on a local), or `None` if `arg` is not a symbol.
    fn eval_reflect_symbol_name(&mut self, arg: &Expr, prop: &str) -> Option<Option<ConstVal>> {
        match &arg.kind {
            ExprKind::Ident(name) => {
                if name.starts_with('#')
                    && let Some(binding) = self
                        .macro_expr_frames
                        .iter()
                        .rev()
                        .find_map(|f| f.get(name))
                        .and_then(|o| o.as_ref())
                        .cloned()
                {
                    return self.with_macro_binding_context(&binding, |this| {
                        this.eval_reflect_symbol_name(&binding.expr, prop)
                    });
                }
                if self.ct_type_env.contains_key(name)
                    || self.generic_type_env.contains_key(name)
                    || self.lookup_type_in_scope(name).is_some()
                {
                    return None;
                }
                if let Some((binding, _)) = self.lookup_scope(name) {
                    return match binding {
                        super::ScopeBinding::Local(lid) => {
                            let lname = self.cur_locals[lid.0 as usize].name.clone();
                            match prop {
                                "name" | "nameof" | "qname" => {
                                    Some(Some(ConstVal::String(lname.into_bytes())))
                                }
                                "cname" => Some(None),
                                _ => None,
                            }
                        }
                        super::ScopeBinding::StaticGlobal(gid) => {
                            let g = &self.globals[gid.0 as usize];
                            match prop {
                                "name" | "nameof" | "qname" => {
                                    Some(Some(ConstVal::String(g.name.as_bytes().to_vec())))
                                }
                                "cname" => {
                                    Some(Some(ConstVal::String(g.link_name.as_bytes().to_vec())))
                                }
                                _ => None,
                            }
                        }
                    };
                }
                if let Some((gmod, gid)) = self.lookup_global_in_scope_with_mod(name) {
                    let g = &self.globals[gid.0 as usize];
                    let cname = reflected_cname(&gmod, &g.name, &g.link_name);
                    return match prop {
                        "name" | "nameof" => {
                            Some(Some(ConstVal::String(g.name.as_bytes().to_vec())))
                        }
                        "qname" => Some(Some(ConstVal::String(
                            format!("{gmod}::{}", g.name).into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                if let Some((fmod, fid)) = self.lookup_fn_in_scope_with_mod(name) {
                    let sig = &self.fn_sigs[fid.0 as usize];
                    let short = sig.name.rsplit("::").next().unwrap_or(&sig.name);
                    let cname = reflected_cname(&fmod, short, &sig.link_name);
                    return match prop {
                        "name" | "nameof" => {
                            Some(Some(ConstVal::String(short.as_bytes().to_vec())))
                        }
                        "qname" => Some(Some(ConstVal::String(
                            format!("{fmod}::{short}").into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                None
            }
            ExprKind::Path { segments, .. } if segments.len() >= 2 => {
                let prefix = segments[..segments.len() - 1].join("::");
                let leaf = segments.last().unwrap();
                if self.lookup_type_qualified_with_mod(&prefix, leaf).is_some() {
                    return None;
                }
                if let Some((gmod, gid)) = self.lookup_global_qualified_with_mod(&prefix, leaf) {
                    let g = &self.globals[gid.0 as usize];
                    let cname = reflected_cname(&gmod, &g.name, &g.link_name);
                    return match prop {
                        "name" | "nameof" => {
                            Some(Some(ConstVal::String(g.name.as_bytes().to_vec())))
                        }
                        "qname" => Some(Some(ConstVal::String(
                            format!("{gmod}::{}", g.name).into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                if let Some((fmod, fid)) = self.lookup_fn_qualified_with_mod(&prefix, leaf) {
                    let sig = &self.fn_sigs[fid.0 as usize];
                    let short = sig.name.rsplit("::").next().unwrap_or(&sig.name);
                    let cname = reflected_cname(&fmod, short, &sig.link_name);
                    return match prop {
                        "name" | "nameof" => {
                            Some(Some(ConstVal::String(short.as_bytes().to_vec())))
                        }
                        "qname" => Some(Some(ConstVal::String(
                            format!("{fmod}::{short}").into_bytes(),
                        ))),
                        "cname" => Some(Some(ConstVal::String(cname.into_bytes()))),
                        _ => None,
                    };
                }
                None
            }
            _ => None,
        }
    }

    pub(crate) fn serialize_const_bytes(&self, v: &ConstVal, ty: TypeId) -> Option<Vec<u8>> {
        let ut = self.types.underlying_repr(ty);
        let sz = self.types.size_of(ut) as usize;
        match (self.types.get(ut).kind.clone(), v) {
            (TypeKind::Bool, ConstVal::Bool(b)) => Some(alloc::vec![u8::from(*b)]),
            (TypeKind::Int { .. }, ConstVal::Int(n)) => {
                let le = n.to_le_bytes();
                Some(le[..sz.min(16)].to_vec())
            }
            (TypeKind::Int { .. }, ConstVal::Uint(n)) => {
                let le = n.to_le_bytes();
                Some(le[..sz.min(16)].to_vec())
            }
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: false,
                },
                ConstVal::Float(f),
            ) => Some(
                crate::c3::float16::f64_to_f16_bits(*f)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: false,
                },
                ConstVal::Int(n),
            ) => Some(
                crate::c3::float16::u128_to_f16_bits_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: false,
                },
                ConstVal::Uint(n),
            ) => Some(
                crate::c3::float16::u128_to_f16_bits_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: true,
                },
                ConstVal::Float(f),
            ) => Some(
                crate::c3::float16::f64_to_bf16_bits(*f)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: true,
                },
                ConstVal::Int(n),
            ) => Some(
                crate::c3::float16::u128_to_bf16_bits_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                TypeKind::Float {
                    bits: 16,
                    bfloat: true,
                },
                ConstVal::Uint(n),
            ) => Some(
                crate::c3::float16::u128_to_bf16_bits_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 32, .. }, ConstVal::Float(f)) => {
                Some((*f as f32).to_le_bytes().to_vec())
            }
            (TypeKind::Float { bits: 32, .. }, ConstVal::Int(n)) => Some(
                crate::c3::float16::u128_to_f32_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 32, .. }, ConstVal::Uint(n)) => Some(
                crate::c3::float16::u128_to_f32_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 64, .. }, ConstVal::Float(f)) => {
                Some(f.to_le_bytes().to_vec())
            }
            (TypeKind::Float { bits: 64, .. }, ConstVal::Int(n)) => Some(
                crate::c3::float16::u128_to_f64_exact(n.unsigned_abs(), *n < 0)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (TypeKind::Float { bits: 64, .. }, ConstVal::Uint(n)) => Some(
                crate::c3::float16::u128_to_f64_exact(*n, false)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (_, ConstVal::Null) => Some(alloc::vec![0u8; sz]),
            (TypeKind::Slice(_), ConstVal::GlobalSlice { gid, len }) if *gid == u32::MAX => {
                let psz = self.types.ptr_size() as usize;
                let mut out = alloc::vec![0u8; 2 * psz];
                let len_bytes = len.to_le_bytes();
                out[psz..2 * psz].copy_from_slice(&len_bytes[..psz]);
                Some(out)
            }
            (
                TypeKind::Array { elem, len } | TypeKind::Vector { elem, len },
                ConstVal::List(items),
            ) => {
                let esz = self.types.size_of(elem) as usize;
                let mut out = Vec::with_capacity((len as usize).saturating_mul(esz));
                for i in 0..(len as usize) {
                    let it = items
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| self.zero_const(elem));
                    let conv = self.cast_const_val(it, elem)?;
                    out.extend_from_slice(&self.serialize_const_bytes(&conv, elem)?);
                }
                Some(out)
            }
            (TypeKind::Slice(_), ConstVal::Bytes(_) | ConstVal::String(_)) => None,
            (_, ConstVal::Bytes(b) | ConstVal::String(b)) => {
                let mut out = alloc::vec![0u8; sz];
                let n = b.len().min(sz);
                out[..n].copy_from_slice(&b[..n]);
                Some(out)
            }
            _ => None,
        }
    }

    /// Evaluate a constant expression into packed bytes for an aggregate type
    /// (struct, union, array, vector) or scalar `ConstVal` for enum associated
    /// values and static initializers.
    pub(crate) fn ct_foreach_enum_item_ty(&mut self, iterable: &Expr) -> Option<TypeId> {
        if let ExprKind::TypeProp { ty, prop } = &iterable.kind
            && prop == "values"
        {
            let etid = self.resolve_type(ty);
            if let TypeKind::Enum(ref el) = self.types.get(self.types.unwrap_distinct(etid)).kind
                && (el.is_inline_backing
                    || (!el.is_constset
                        && el
                            .variants
                            .iter()
                            .enumerate()
                            .all(|(i, v)| v.value == i as i128)))
            {
                return Some(etid);
            }
        }
        None
    }

    pub(crate) fn eval_const_for_type(&mut self, expr: &Expr, ty: TypeId) -> Option<ConstVal> {
        let res = if let Some(gmod) = self.generic_inst_mod_of_type(ty) {
            let prev = self.generic_infer_mod.replace(gmod);
            let res = self.eval_const_for_type_inner(expr, ty);
            self.generic_infer_mod = prev;
            res
        } else {
            self.eval_const_for_type_inner(expr, ty)
        };
        res.map(|v| self.bytes_as_scalar(v, ty))
    }

    /// The value of a member or element of type `ty` of an object the
    /// evaluator builds, declined when it has no form a constant of its type
    /// stores, such as an address for an interface or `any`.
    fn eval_member_value(&mut self, e: &Expr, ty: TypeId) -> Option<ConstVal> {
        let v = self.eval_const_for_type(e, ty)?;
        self.holds_form(&v, ty).then_some(v)
    }

    fn eval_const_for_type_inner(&mut self, expr: &Expr, ty: TypeId) -> Option<ConstVal> {
        let ut = self.types.unwrap_distinct(ty);
        if matches!(self.types.get(ut).kind, TypeKind::FnPtr { .. }) {
            if let ExprKind::Ident(name) = &expr.kind
                && name.starts_with('#')
                && let Some(binding) = self
                    .macro_expr_frames
                    .iter()
                    .rev()
                    .find_map(|f| f.get(name))
                    .and_then(|o| o.as_ref())
                    .cloned()
            {
                return self.with_macro_binding_context(&binding, |this| {
                    this.eval_const_for_type(&binding.expr, ty)
                });
            }
            if let ExprKind::Lambda {
                ret,
                params,
                attrs,
                body,
            } = &expr.kind
            {
                let te = self.check_lambda(ret.as_ref(), params, attrs, body, Some(ty), expr.span);
                if let crate::c3::hir::TypedExprKind::FnRef(fid) = te.kind {
                    return Some(ConstVal::Fn(fid.0));
                }
            }
        }
        match &expr.kind {
            ExprKind::Ident(name) if matches!(self.types.get(ut).kind, TypeKind::Enum(_)) => {
                if let Some(ev) = self.lookup_enum_variant_const(ut, name) {
                    return Some(ev);
                }
                self.eval_const_expr(expr)
            }
            ExprKind::Binary { op, lhs, rhs }
                if matches!(self.types.get(ut).kind, TypeKind::Enum(_)) =>
            {
                let l = self.eval_const_for_type_inner(lhs, ty)?;
                let r = self.eval_const_for_type_inner(rhs, ty)?;
                eval_const_binop(*op, l, r)
            }
            ExprKind::Unary { op, expr: sub }
                if matches!(self.types.get(ut).kind, TypeKind::Enum(_)) =>
            {
                let v = self.eval_const_for_type_inner(sub, ty)?;
                match op {
                    UnaryOp::Pos => Some(v),
                    UnaryOp::Neg => match v {
                        ConstVal::Int(n) => Some(ConstVal::Int(n.wrapping_neg())),
                        ConstVal::Uint(n) => Some(ConstVal::Int((n as i128).wrapping_neg())),
                        _ => None,
                    },
                    UnaryOp::BitNot => match v {
                        ConstVal::Int(n) => Some(ConstVal::Int(!n)),
                        ConstVal::Uint(n) => Some(ConstVal::Uint(!n)),
                        _ => None,
                    },
                    UnaryOp::LogNot => Some(ConstVal::Bool(!super::const_is_truthy(&v))),
                    _ => None,
                }
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cv = self.eval_const_expr(cond)?;
                if super::const_is_truthy(&cv) {
                    self.eval_const_for_type_inner(then_expr, ty)
                } else {
                    self.eval_const_for_type_inner(else_expr, ty)
                }
            }
            ExprKind::TypedInit { elems, .. } | ExprKind::InitList(elems) => {
                if let TypeKind::Slice(elem_ty) = self.types.get(ut).kind {
                    let len_u64 = self.infer_init_elems_len(elems);
                    if len_u64 > 65_536 {
                        return None;
                    }
                    let len = len_u64 as usize;
                    let mut items = alloc::vec![ConstVal::Int(0); len];
                    let mut cursor = 0usize;
                    for el in elems {
                        match &el.designator {
                            Some(crate::c3::ast::Designator::Index(ie)) => {
                                let i = self.eval_const_int(ie)?;
                                if i < 0 || (i as u128) >= len as u128 {
                                    return None;
                                }
                                cursor = i as usize;
                                let cv = self.eval_const_for_type(&el.value, elem_ty)?;
                                items[cursor] = cv;
                                cursor += 1;
                            }
                            Some(crate::c3::ast::Designator::IndexRange(lo_e, hi_e)) => {
                                let lo_i = self.eval_const_int(lo_e)?;
                                let hi_i = self.eval_const_int(hi_e)?;
                                if lo_i < 0 || hi_i < lo_i || (hi_i as u128) >= len as u128 {
                                    return None;
                                }
                                let lo = lo_i as usize;
                                let hi = hi_i as usize;
                                let cv = self.eval_const_for_type(&el.value, elem_ty)?;
                                for slot in &mut items[lo..=hi] {
                                    *slot = cv.clone();
                                }
                                cursor = hi + 1;
                            }
                            Some(_) => return None,
                            None => {
                                let cv = self.eval_const_for_type(&el.value, elem_ty)?;
                                if cursor >= items.len() {
                                    return None;
                                }
                                items[cursor] = cv;
                                cursor += 1;
                            }
                        }
                    }
                    return Some(ConstVal::List(items));
                }
                if let Some(bytes) = self.eval_const_init_bytes(elems, ut) {
                    return Some(ConstVal::Bytes(bytes));
                }
                self.eval_const_agg_to_global(elems, ut, expr.span)
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                expr: sub,
            } => {
                if let Some(cv) = self.eval_const_addr_of_symbol(sub) {
                    return Some(cv);
                }
                let pointee = self.types.ptr_elem(ut)?;
                let sub_cv = self.eval_const_for_type(sub, pointee)?;
                let gid = self.alloc_const_val_global(sub_cv, pointee, expr.span)?;
                Some(ConstVal::GlobalAddr {
                    gid: gid.0,
                    offset: 0,
                })
            }
            ExprKind::Unary {
                op: UnaryOp::TempAddrOf,
                expr: sub,
            } => {
                let pointee = self.types.ptr_elem(ut)?;
                if matches!(
                    self.types.get(self.types.unwrap_distinct(pointee)).kind,
                    TypeKind::Any | TypeKind::Interface(_)
                ) {
                    return None;
                }
                if let Some((sub_ty, sub_cv)) = self.eval_const_typed(sub)
                    && matches!(
                        self.types.get(self.types.unwrap_distinct(sub_ty)).kind,
                        TypeKind::Array { .. }
                    )
                    && let Some(gid) = self.alloc_const_val_global(sub_cv, sub_ty, expr.span)
                {
                    self.globals[gid.0 as usize].is_const = false;
                    return Some(ConstVal::GlobalAddr {
                        gid: gid.0,
                        offset: 0,
                    });
                }
                let sub_cv = self.eval_const_for_type(sub, pointee)?;
                let gid = self.alloc_const_val_global(sub_cv, pointee, expr.span)?;
                self.globals[gid.0 as usize].is_const = false;
                Some(ConstVal::GlobalAddr {
                    gid: gid.0,
                    offset: 0,
                })
            }
            ExprKind::VectorLit(elems) => {
                let init_elems: Vec<crate::c3::ast::InitElem> = elems
                    .iter()
                    .map(|e| crate::c3::ast::InitElem {
                        designator: None,
                        is_splat: false,
                        value: e.clone(),
                        span: e.span,
                    })
                    .collect();
                self.eval_const_init_bytes(&init_elems, ut)
                    .map(ConstVal::Bytes)
            }
            _ => {
                if let Some((src_ty, v)) = self.eval_const_typed(expr) {
                    if let Some((off, _)) = self.find_inline_struct_offset(src_ty, ty)
                        && let ConstVal::Bytes(ref b) = v
                    {
                        let sz = self.types.size_of(ty) as usize;
                        let start = off as usize;
                        if start + sz <= b.len() {
                            return self.decode_const_elem(&b[start..start + sz], 0, ty);
                        }
                    }
                    return self.cast_const_val_from(Some(src_ty), v, ty);
                }
                None
            }
        }
    }

    pub(crate) fn alloc_const_slice_backing(
        &mut self,
        items: &[ConstVal],
        elem_ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::GlobalId {
        let arr_ty = self.types.make_array(elem_ty, items.len() as u64);
        let mut packed = Vec::new();
        let mut all_bytes = true;
        for item in items {
            if let Some(b) = self.serialize_const_bytes(item, elem_ty) {
                packed.extend_from_slice(&b);
            } else {
                all_bytes = false;
                break;
            }
        }
        if all_bytes {
            return self
                .alloc_static_const_global(arr_ty, crate::c3::hir::GlobalInit::Bytes(packed));
        }
        let exprs: Vec<crate::c3::hir::TypedExpr> = items
            .iter()
            .cloned()
            .map(|cv| self.const_val_to_init_expr(cv, elem_ty, span))
            .collect();
        self.alloc_static_const_global(
            arr_ty,
            crate::c3::hir::GlobalInit::RuntimeExpr {
                expr: crate::c3::hir::TypedExpr {
                    kind: crate::c3::hir::TypedExprKind::ArrayLit(exprs),
                    ty: arr_ty,
                    span,
                },
                locals: Vec::new(),
            },
        )
    }

    pub(crate) fn const_val_to_init_expr(
        &mut self,
        cv: ConstVal,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::TypedExpr {
        use crate::c3::hir::{TypedExpr, TypedExprKind};
        let kind = match cv {
            ConstVal::String(b) => TypedExprKind::StringLit(b),
            ConstVal::Bytes(b) => TypedExprKind::BytesLit(b),
            ConstVal::Fn(fid) => TypedExprKind::FnRef(crate::c3::hir::FnId(fid)),
            ConstVal::List(items) => self.const_list_init(items, ty, span),
            ConstVal::Member { .. } => self.unconvertible_const(&cv, ty, span),
            other => TypedExprKind::Const(other),
        };
        TypedExpr { kind, ty, span }
    }

    /// The compile-time list `items` as an initializer of type `ty`.
    fn const_list_init(
        &mut self,
        items: Vec<ConstVal>,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::TypedExprKind {
        let ut = self.types.unwrap_distinct(self.types.unwrap_optional(ty));
        let listed = matches!(
            self.types.get(ut).kind,
            TypeKind::Bitstruct(_)
                | TypeKind::Array { .. }
                | TypeKind::Vector { .. }
                | TypeKind::Slice(_)
                | TypeKind::Struct(_)
        );
        if !listed {
            return self.unconvertible_const(&ConstVal::List(items), ty, span);
        }
        self.materialize_const_list(items, Some(ty), Some(ty), span)
            .kind
    }

    /// A compile-time value sema has no initializer form for at `ty`.
    fn unconvertible_const(
        &self,
        cv: &ConstVal,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> crate::c3::hir::TypedExprKind {
        panic!(
            "internal compiler error: a constant {} has no initializer as `{}` at {}",
            cv.form_name(),
            self.types.type_name(ty),
            self.source_position(span)
        )
    }

    pub(crate) fn alloc_const_val_global(
        &mut self,
        cv: ConstVal,
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> Option<crate::c3::hir::GlobalId> {
        if let Some(bytes) = self.serialize_const_bytes(&cv, ty) {
            return Some(
                self.alloc_static_const_global(ty, crate::c3::hir::GlobalInit::Bytes(bytes)),
            );
        }
        if let ConstVal::String(ref bytes) = cv
            && self.types.is_slice(ty)
        {
            return Some(self.alloc_static_const_global(
                ty,
                crate::c3::hir::GlobalInit::StringSlice(bytes.clone()),
            ));
        }
        if let ConstVal::Fn(fid) = cv {
            return Some(self.alloc_static_const_global(
                ty,
                crate::c3::hir::GlobalInit::RuntimeExpr {
                    expr: crate::c3::hir::TypedExpr {
                        kind: crate::c3::hir::TypedExprKind::FnRef(crate::c3::hir::FnId(fid)),
                        ty,
                        span,
                    },
                    locals: Vec::new(),
                },
            ));
        }
        if matches!(
            cv,
            ConstVal::GlobalAddr { .. }
                | ConstVal::GlobalSlice { .. }
                | ConstVal::GlobalValue { .. }
        ) {
            return Some(self.alloc_static_const_global(
                ty,
                crate::c3::hir::GlobalInit::RuntimeExpr {
                    expr: crate::c3::hir::TypedExpr {
                        kind: crate::c3::hir::TypedExprKind::Const(cv),
                        ty,
                        span,
                    },
                    locals: Vec::new(),
                },
            ));
        }
        None
    }

    fn eval_const_agg_to_global(
        &mut self,
        elems: &[crate::c3::ast::InitElem],
        ty: TypeId,
        span: crate::c3::span::Span,
    ) -> Option<ConstVal> {
        use crate::c3::hir::{GlobalInit, TypedExpr, TypedExprKind};
        match self.types.get(ty).kind.clone() {
            TypeKind::Struct(s) => {
                let mut fields = Vec::new();
                let mut pos = 0usize;
                for elem in elems {
                    if elem.is_splat {
                        return None;
                    }
                    if let Some(ref des) = elem.designator {
                        let targets = self.resolve_designator_paths(ty, des);
                        if targets.is_empty() {
                            return None;
                        }
                        for (off, fty, bf_opt, picks) in targets {
                            let cv = self.eval_member_value(&elem.value, fty)?;
                            let fexpr = self.const_val_to_init_expr(cv, fty, span);
                            fields.push(FieldInit {
                                unions: picks.into(),
                                ..FieldInit::new(off, bf_opt, fexpr)
                            });
                        }
                        continue;
                    }
                    let f = s.fields.get(pos)?;
                    pos += 1;
                    let cv = self.eval_member_value(&elem.value, f.ty)?;
                    let fexpr = self.const_val_to_init_expr(cv, f.ty, span);
                    let mut picks = Vec::new();
                    self.union_picks(ty, &f.name, 0, true, &mut picks);
                    fields.push(FieldInit {
                        unions: picks.into(),
                        ..FieldInit::new(f.offset, f.bitfield, fexpr)
                    });
                }
                let gid = self.alloc_static_const_global(
                    ty,
                    GlobalInit::RuntimeExpr {
                        expr: TypedExpr {
                            kind: TypedExprKind::StructLit { fields },
                            ty,
                            span,
                        },
                        locals: Vec::new(),
                    },
                );
                Some(ConstVal::GlobalValue {
                    gid: gid.0,
                    offset: 0,
                    ty,
                })
            }
            TypeKind::Array { elem: elem_ty, len } | TypeKind::Vector { elem: elem_ty, len } => {
                if len > 65_536 {
                    return None;
                }
                let mut vals = alloc::vec![
                    TypedExpr {
                        kind: TypedExprKind::Const(self.zero_const(elem_ty)),
                        ty: elem_ty,
                        span,
                    };
                    len as usize
                ];
                for (pos, el) in elems.iter().enumerate() {
                    if el.is_splat || el.designator.is_some() {
                        return None;
                    }
                    if pos >= vals.len() {
                        return None;
                    }
                    let cv = self.eval_member_value(&el.value, elem_ty)?;
                    vals[pos] = self.const_val_to_init_expr(cv, elem_ty, span);
                }
                let gid = self.alloc_static_const_global(
                    ty,
                    GlobalInit::RuntimeExpr {
                        expr: TypedExpr {
                            kind: TypedExprKind::ArrayLit(vals),
                            ty,
                            span,
                        },
                        locals: Vec::new(),
                    },
                );
                Some(ConstVal::GlobalValue {
                    gid: gid.0,
                    offset: 0,
                    ty,
                })
            }
            _ => None,
        }
    }

    fn eval_const_init_bytes(
        &mut self,
        elems: &[crate::c3::ast::InitElem],
        ty: TypeId,
    ) -> Option<Vec<u8>> {
        if elems.iter().any(|e| e.designator.is_some()) {
            let err_mark = self.errors.len();
            self.validate_init_list_designators(elems, ty);
            if self.errors.len() > err_mark {
                self.errors.truncate(err_mark);
                return None;
            }
        }
        let sz_u64 = self.types.size_of(ty);
        if sz_u64 > 16 * 1024 * 1024 {
            return None;
        }
        let sz = sz_u64 as usize;
        let mut buf = alloc::vec![0u8; sz];
        match self.types.get(ty).kind.clone() {
            TypeKind::Struct(s) => {
                let mut pos = 0usize;
                for elem in elems {
                    if elem.is_splat {
                        if let Some((src_ty, src_cv)) = self.eval_const_typed(&elem.value)
                            && self.types.unwrap_distinct(src_ty) != ty
                            && let Some((sub_off, _)) = self.find_inline_struct_offset(ty, src_ty)
                            && let Some(bytes) = self.serialize_const_bytes(&src_cv, src_ty)
                        {
                            let o = sub_off as usize;
                            if o < buf.len() {
                                let end = (o + bytes.len()).min(buf.len());
                                buf[o..end].copy_from_slice(&bytes[..end - o]);
                                continue;
                            }
                        }
                        let cv = self.eval_const_for_type(&elem.value, ty)?;
                        let bytes = self.serialize_const_bytes(&cv, ty)?;
                        let end = bytes.len().min(buf.len());
                        buf[..end].copy_from_slice(&bytes[..end]);
                        continue;
                    }
                    if let Some(ref des) = elem.designator {
                        let targets = self.resolve_designator_paths(ty, des);
                        if targets.is_empty() {
                            return None;
                        }
                        for (o, fty, bf_opt, _) in targets {
                            let off = o as usize;
                            let cv = self.eval_const_for_type(&elem.value, fty)?;
                            if let Some(bf) = bf_opt {
                                let raw = const_val_to_u128(&cv)?;
                                let bsz = self.types.size_of(bf.backing) as usize;
                                let is_arr = self.types.array_info(bf.backing).is_some();
                                pack_const_bitfield(&mut buf, off, bf, bsz, is_arr, raw);
                            } else {
                                let bytes = self.serialize_const_bytes(&cv, fty)?;
                                if off < buf.len() {
                                    let end = (off + bytes.len()).min(buf.len());
                                    buf[off..end].copy_from_slice(&bytes[..end - off]);
                                }
                            }
                        }
                        continue;
                    }
                    let f = s.fields.get(pos)?;
                    pos += 1;
                    let (off, fty, bf_opt) = (f.offset as usize, f.ty, f.bitfield);
                    let cv = self.eval_const_for_type(&elem.value, fty)?;
                    if let Some(bf) = bf_opt {
                        let raw = const_val_to_u128(&cv)?;
                        let bsz = self.types.size_of(bf.backing) as usize;
                        let is_arr = self.types.array_info(bf.backing).is_some();
                        pack_const_bitfield(&mut buf, off, bf, bsz, is_arr, raw);
                    } else {
                        let bytes = self.serialize_const_bytes(&cv, fty)?;
                        if off < buf.len() {
                            let end = (off + bytes.len()).min(buf.len());
                            buf[off..end].copy_from_slice(&bytes[..end - off]);
                        }
                    }
                }
                Some(buf)
            }
            TypeKind::Bitstruct(b) => {
                let bsz = self.types.size_of(b.backing) as usize;
                let mut pos = 0usize;
                for elem in elems {
                    if elem.is_splat {
                        if let Some((src_ty, src_cv)) = self.eval_const_typed(&elem.value)
                            && self.types.unwrap_distinct(src_ty) != ty
                            && let Some((sub_off, _)) = self.find_inline_struct_offset(ty, src_ty)
                            && let Some(bytes) = self.serialize_const_bytes(&src_cv, src_ty)
                        {
                            let o = sub_off as usize;
                            if o < buf.len() {
                                let end = (o + bytes.len()).min(buf.len());
                                buf[o..end].copy_from_slice(&bytes[..end - o]);
                                continue;
                            }
                        }
                        let cv = self.eval_const_for_type(&elem.value, ty)?;
                        let bytes = self.serialize_const_bytes(&cv, ty)?;
                        let end = bytes.len().min(buf.len());
                        buf[..end].copy_from_slice(&bytes[..end]);
                        continue;
                    }
                    let (fty, lo, width) = match &elem.designator {
                        Some(crate::c3::ast::Designator::Field(name)) => {
                            let (_, ft, lo, w) = b.fields.iter().find(|f| &f.0 == name)?;
                            (*ft, *lo, *w)
                        }
                        Some(crate::c3::ast::Designator::FieldEval(fe)) => {
                            let name = self.eval_const_str_name(fe)?;
                            let (_, ft, lo, w) = b.fields.iter().find(|f| f.0 == name)?;
                            (*ft, *lo, *w)
                        }
                        _ => {
                            let (_, ft, lo, w) = b.fields.get(pos)?;
                            pos += 1;
                            (*ft, *lo, *w)
                        }
                    };
                    let cv = self.eval_const_for_type(&elem.value, fty)?;
                    let raw = const_val_to_u128(&cv)?;
                    let bf = crate::c3::types::BitFieldInfo {
                        backing: b.backing,
                        bit_lo: lo,
                        bit_width: width,
                        is_bigendian: b.is_bigendian,
                    };
                    let is_arr = self.types.array_info(b.backing).is_some();
                    pack_const_bitfield(&mut buf, 0, bf, bsz, is_arr, raw);
                }
                Some(buf)
            }
            TypeKind::Array { elem: ety, len } | TypeKind::Vector { elem: ety, len } => {
                if !elems.is_empty()
                    && len > 0
                    && elems.iter().all(|e| e.designator.is_none() && !e.is_splat)
                    && (elems.len() as u64) != len
                {
                    return None;
                }
                let esz = self.types.size_of(ety) as usize;
                let mut idx = 0usize;
                for item in elems {
                    if let Some(crate::c3::ast::Designator::Nested(_)) = &item.designator
                        && let Some(ref des) = item.designator
                    {
                        let targets = self.resolve_designator_paths(ty, des);
                        if targets.is_empty() {
                            return None;
                        }
                        for (o, fty, bf_opt, _) in targets {
                            let off = o as usize;
                            let cv = self.eval_const_for_type(&item.value, fty)?;
                            if let Some(bf) = bf_opt {
                                let raw = const_val_to_u128(&cv)?;
                                let bsz = self.types.size_of(bf.backing) as usize;
                                let is_arr = self.types.array_info(bf.backing).is_some();
                                pack_const_bitfield(&mut buf, off, bf, bsz, is_arr, raw);
                            } else {
                                let bytes = self.serialize_const_bytes(&cv, fty)?;
                                if off < buf.len() {
                                    let end = (off + bytes.len()).min(buf.len());
                                    buf[off..end].copy_from_slice(&bytes[..end - off]);
                                }
                            }
                        }
                        continue;
                    }
                    if let Some(crate::c3::ast::Designator::IndexRange(lo_e, hi_e)) =
                        &item.designator
                    {
                        let lo_i = self.eval_const_int(lo_e)?;
                        let hi_i = self.eval_const_int(hi_e)?;
                        if lo_i < 0 || hi_i < lo_i || (hi_i as u128) >= u128::from(len) {
                            return None;
                        }
                        let lo = lo_i as usize;
                        let hi = hi_i as usize;
                        let cv = self.eval_const_for_type(&item.value, ety)?;
                        let bytes = self.serialize_const_bytes(&cv, ety)?;
                        for i in lo..=hi {
                            let off = i.checked_mul(esz)?;
                            if off < buf.len() {
                                let end = (off + bytes.len()).min(buf.len());
                                buf[off..end].copy_from_slice(&bytes[..end - off]);
                            }
                        }
                        idx = hi.saturating_add(1);
                        continue;
                    }
                    if let Some(crate::c3::ast::Designator::Index(ie)) = &item.designator {
                        let i = self.eval_const_int(ie)?;
                        if i < 0 || (i as u128) >= u128::from(len) {
                            return None;
                        }
                        idx = i as usize;
                    }
                    if (idx as u64) >= len {
                        return None;
                    }
                    let cv = self.eval_const_for_type(&item.value, ety)?;
                    let bytes = self.serialize_const_bytes(&cv, ety)?;
                    let off = idx.checked_mul(esz)?;
                    if off < buf.len() {
                        let end = (off + bytes.len()).min(buf.len());
                        buf[off..end].copy_from_slice(&bytes[..end - off]);
                    }
                    idx += 1;
                }
                Some(buf)
            }
            _ => None,
        }
    }

    /// Resolve a simple, nested, or range initializer designator (`.a.b`, `.data[0]`,
    /// `.c[0..1]`, `[0..2]`, bitstruct field) to all target `(byte_offset, field_type, bitfield)` entries.
    pub(crate) fn resolve_designator_paths(
        &mut self,
        root_ty: TypeId,
        des: &crate::c3::ast::Designator,
    ) -> Vec<DesignatedPlace> {
        use crate::c3::ast::Designator;
        let parts: &[Designator] = match des {
            Designator::Nested(ps) => ps.as_slice(),
            single => core::slice::from_ref(single),
        };
        let mut states: Vec<DesignatedPlace> =
            alloc::vec![(0u64, self.types.unwrap_distinct(root_ty), None, Vec::new())];
        for part in parts {
            let mut next_states = Vec::new();
            for (cur_off, cur_ty, _, picks) in states {
                let cur_ty = self.types.unwrap_distinct(cur_ty);
                match part {
                    Designator::Field(name) => {
                        if let TypeKind::Bitstruct(ref b) = self.types.get(cur_ty).kind {
                            if let Some((_, fty, lo, w)) = b.fields.iter().find(|f| &f.0 == name) {
                                let bf = crate::c3::types::BitFieldInfo {
                                    backing: b.backing,
                                    bit_lo: *lo,
                                    bit_width: *w,
                                    is_bigendian: b.is_bigendian,
                                };
                                next_states.push((cur_off, *fty, Some(bf), picks.clone()));
                            }
                        } else if let TypeKind::Vector { elem, len } = self.types.get(cur_ty).kind
                            && let Some(lanes) =
                                super::validate_types::parse_vector_init_swizzle(name)
                        {
                            let esz = self.types.size_of(elem);
                            for l in lanes {
                                if u64::from(l) < len {
                                    next_states.push((
                                        cur_off + u64::from(l) * esz,
                                        elem,
                                        None,
                                        picks.clone(),
                                    ));
                                }
                            }
                        } else if let Some((off, fty, bf)) = self.types.lookup_field(cur_ty, name) {
                            let mut picks = picks.clone();
                            if !self.union_picks(cur_ty, name, cur_off, true, &mut picks) {
                                picks.push(UnionPick {
                                    offset: cur_off,
                                    member: None,
                                });
                            }
                            next_states.push((cur_off + off, fty, bf, picks));
                        }
                    }
                    Designator::FieldEval(fe) => {
                        if let Some(name) = self.eval_const_str_name(fe) {
                            if let TypeKind::Bitstruct(ref b) = self.types.get(cur_ty).kind {
                                if let Some((_, fty, lo, w)) = b.fields.iter().find(|f| f.0 == name)
                                {
                                    let bf = crate::c3::types::BitFieldInfo {
                                        backing: b.backing,
                                        bit_lo: *lo,
                                        bit_width: *w,
                                        is_bigendian: b.is_bigendian,
                                    };
                                    next_states.push((cur_off, *fty, Some(bf), picks.clone()));
                                }
                            } else if let Some((off, fty, bf)) =
                                self.types.lookup_field(cur_ty, &name)
                            {
                                let mut picks = picks.clone();
                                if !self.union_picks(cur_ty, &name, cur_off, true, &mut picks) {
                                    picks.push(UnionPick {
                                        offset: cur_off,
                                        member: None,
                                    });
                                }
                                next_states.push((cur_off + off, fty, bf, picks));
                            }
                        }
                    }
                    Designator::Index(ie) => {
                        if let Some(idx) = self.eval_const_int(ie)
                            && idx >= 0
                            && let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
                                self.types.get(cur_ty).kind
                            && (idx as u64) < len
                        {
                            let esz = self.types.size_of(elem);
                            if let Some(byte_off) = (idx as u64).checked_mul(esz)
                                && let Some(next_off) = cur_off.checked_add(byte_off)
                            {
                                next_states.push((next_off, elem, None, picks.clone()));
                            }
                        }
                    }
                    Designator::IndexRange(lo_e, hi_e) => {
                        if let (Some(lo), Some(hi)) =
                            (self.eval_const_int(lo_e), self.eval_const_int(hi_e))
                            && lo >= 0
                            && hi >= lo
                            && let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
                                self.types.get(cur_ty).kind
                            && len > 0
                            && (lo as u64) < len
                        {
                            let esz = self.types.size_of(elem);
                            let last = (hi as u64).min(len - 1);
                            for i in (lo as u64)..=last {
                                if let Some(byte_off) = i.checked_mul(esz)
                                    && let Some(next_off) = cur_off.checked_add(byte_off)
                                {
                                    next_states.push((next_off, elem, None, picks.clone()));
                                }
                                if next_states.len() >= 4096 {
                                    break;
                                }
                            }
                        }
                    }
                    Designator::Nested(_) => {}
                }
            }
            if next_states.is_empty() {
                return Vec::new();
            }
            states = next_states;
        }
        states
    }

    fn eval_const_slice_bounds(
        &mut self,
        total: usize,
        start: Option<&Expr>,
        end: Option<&Expr>,
        is_len: bool,
        start_from_end: bool,
        end_from_end: bool,
    ) -> Option<(usize, usize)> {
        let lo = match start {
            None => 0usize,
            Some(se) => {
                let v = self.eval_const_int(se)?;
                if v < 0 {
                    return None;
                }
                let u = usize::try_from(v).ok()?;
                if start_from_end {
                    total.checked_sub(u)?
                } else {
                    u
                }
            }
        };
        let hi = match end {
            None => total,
            Some(ee) => {
                let v = self.eval_const_int(ee)?;
                if v < 0 {
                    return None;
                }
                let u = usize::try_from(v).ok()?;
                if is_len {
                    lo.checked_add(u)?
                } else if end_from_end {
                    total.checked_sub(u)?.checked_add(1)?
                } else {
                    u.checked_add(1)?
                }
            }
        };
        if lo > total || hi > total || hi < lo {
            return None;
        }
        Some((lo, hi))
    }

    pub(crate) fn lookup_const_in_scope(&mut self, name: &str) -> Option<(TypeId, ConstVal)> {
        self.lookup_const_in_scope_with_mod(name).map(|(_, v)| v)
    }

    pub(crate) fn lookup_const_in_scope_with_mod(
        &mut self,
        name: &str,
    ) -> Option<(String, (TypeId, ConstVal))> {
        let (owner, id) = self.find_const_in_scope(name)?;
        Some((owner, self.resolve_const(id)?))
    }

    /// The constant `name` names in the current scope, resolved or not.
    pub(crate) fn find_const_in_scope(&self, name: &str) -> Option<(String, ConstId)> {
        self.find_const_in_scope_rec(name, 0)
    }

    fn find_const_in_scope_rec(&self, name: &str, depth: u32) -> Option<(String, ConstId)> {
        if depth >= 32 {
            return None;
        }
        let mut fallback: Option<(String, ConstId)> = None;
        let eff_unit = self.eff_unit_idx();
        let allowed = self.allowed_unqualified_symbol_modules();
        if let Some(m) = self.modules.get(&self.cur_mod)
            && !m.local_consts.is_empty()
            && let Some(v) = m.local_consts.get(&(eff_unit, String::from(name)))
        {
            return Some((self.cur_mod.clone(), *v));
        }
        for amod in &allowed {
            let Some(im) = self.modules.get(amod) else {
                continue;
            };
            if let Some(v) = im.consts.get(name) {
                if amod == "__prelude__" || self.is_item_accessible(amod, name) {
                    return Some((amod.clone(), *v));
                }
                if fallback.is_none() {
                    fallback = Some((amod.clone(), *v));
                }
            } else if let Some((alias_path, alias_gargs)) = im.fn_aliases.get(name)
                && alias_gargs.is_empty()
                && (amod == "__prelude__" || self.is_item_accessible(amod, name))
            {
                if alias_path.len() == 1 {
                    if alias_path[0] != name {
                        if let Some(v) = im.consts.get(&alias_path[0]) {
                            return Some((amod.clone(), *v));
                        }
                        if amod == &self.cur_mod
                            && let Some(res) =
                                self.find_const_in_scope_rec(&alias_path[0], depth + 1)
                        {
                            return Some(res);
                        }
                    }
                } else {
                    let p = alias_path[..alias_path.len() - 1].join("::");
                    if let Some(res) =
                        self.find_const_qualified_inner(&p, alias_path.last().unwrap(), false)
                    {
                        return Some(res);
                    }
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_const_qualified(
        &mut self,
        prefix: &str,
        name: &str,
    ) -> Option<(TypeId, ConstVal)> {
        self.lookup_const_qualified_with_mod(prefix, name)
            .map(|(_, v)| v)
    }

    pub(crate) fn lookup_const_qualified_with_mod(
        &mut self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, (TypeId, ConstVal))> {
        let (owner, id) = self.find_const_qualified_inner(prefix, name, true)?;
        Some((owner, self.resolve_const(id)?))
    }

    pub(crate) fn find_const_qualified(
        &self,
        prefix: &str,
        name: &str,
    ) -> Option<(String, ConstId)> {
        self.find_const_qualified_inner(prefix, name, true)
    }

    fn find_const_qualified_inner(
        &self,
        raw_prefix: &str,
        name: &str,
        check_vis: bool,
    ) -> Option<(String, ConstId)> {
        let aliased = if check_vis {
            self.resolve_module_alias_prefix(raw_prefix)
        } else {
            None
        };
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(v) = self
                .modules
                .get(&self.cur_mod)
                .and_then(|m| m.consts.get(name))
        {
            return Some((self.cur_mod.clone(), *v));
        }
        let mut fallback: Option<(String, ConstId)> = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(v) = self.modules.get(imp).and_then(|m| m.consts.get(name))
                    && (!check_vis || self.is_module_visible_from_current_unit(imp, false))
                {
                    if self.is_item_accessible(imp, name) {
                        return Some((imp.clone(), *v));
                    }
                    if fallback.is_none() {
                        fallback = Some((imp.clone(), *v));
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some(v) = self.modules.get(gmod).and_then(|m| m.consts.get(name))
        {
            return Some((String::from(gmod), *v));
        }
        if let Some(v) = self.modules.get(prefix).and_then(|m| m.consts.get(name))
            && (!check_vis || self.is_module_visible_from_current_unit(prefix, false))
        {
            if self.is_item_accessible(prefix, name) {
                return Some((String::from(prefix), *v));
            }
            if fallback.is_none() {
                fallback = Some((String::from(prefix), *v));
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(v) = m.consts.get(name)
                && (!check_vis || self.is_module_visible_from_current_unit(mname, false))
            {
                if self.is_item_accessible(mname, name) {
                    return Some((mname.clone(), *v));
                }
                if fallback.is_none() {
                    fallback = Some((mname.clone(), *v));
                }
            }
        }
        fallback
    }

    pub(crate) fn resolve_typed_init_target(
        &mut self,
        ty: &crate::c3::ast::TypeExpr,
        elems: &[crate::c3::ast::InitElem],
    ) -> TypeId {
        match &ty.kind {
            crate::c3::ast::TypeExprKind::InferredArray(ete) => {
                let ety = self.resolve_type(ete);
                let len = self.infer_init_elems_len(elems);
                self.types.make_array(ety, len)
            }
            crate::c3::ast::TypeExprKind::InferredVector(ete) => {
                let ety = self.resolve_type(ete);
                let len = self.infer_init_elems_len(elems);
                self.types.make_vector(ety, len)
            }
            _ => self.resolve_type(ty),
        }
    }

    pub(crate) fn lookup_fault_in_scope(&self, name: &str) -> Option<crate::c3::hir::FaultId> {
        let mut fallback = None;
        for amod in self.allowed_unqualified_symbol_modules() {
            if let Some(&f) = self.modules.get(&amod).and_then(|im| im.faults.get(name)) {
                if amod == "__prelude__" || self.is_item_accessible(&amod, name) {
                    return Some(f);
                }
                if fallback.is_none() {
                    fallback = Some(f);
                }
            }
        }
        fallback
    }

    pub(crate) fn lookup_fault_qualified(
        &self,
        raw_prefix: &str,
        name: &str,
    ) -> Option<crate::c3::hir::FaultId> {
        let aliased = self.resolve_module_alias_prefix(raw_prefix);
        let prefix = aliased.as_deref().unwrap_or(raw_prefix);
        let suffix = format!("::{prefix}");
        if self.cur_mod_matches_qualified(prefix, &suffix)
            && let Some(&f) = self
                .modules
                .get(&self.cur_mod)
                .and_then(|m| m.faults.get(name))
        {
            return Some(f);
        }
        let mut fallback = None;
        if let Some(cur) = self.modules.get(&self.cur_mod) {
            for imp in &cur.imports {
                if (imp == prefix || imp.ends_with(&suffix))
                    && let Some(&f) = self.modules.get(imp).and_then(|m| m.faults.get(name))
                    && self.is_module_visible_from_current_unit(imp, false)
                {
                    if self.is_item_accessible(imp, name) {
                        return Some(f);
                    }
                    if fallback.is_none() {
                        fallback = Some(f);
                    }
                }
            }
        }
        if let Some(gmod) = self.generic_infer_mod_matching(prefix, &suffix)
            && let Some(&f) = self.modules.get(gmod).and_then(|m| m.faults.get(name))
        {
            return Some(f);
        }
        if let Some(&f) = self.modules.get(prefix).and_then(|m| m.faults.get(name))
            && self.is_module_visible_from_current_unit(prefix, false)
        {
            if self.is_item_accessible(prefix, name) {
                return Some(f);
            }
            if fallback.is_none() {
                fallback = Some(f);
            }
        }
        for (mname, m) in &self.modules {
            if mname.ends_with(&suffix)
                && let Some(&f) = m.faults.get(name)
                && self.is_module_visible_from_current_unit(mname, false)
            {
                if self.is_item_accessible(mname, name) {
                    return Some(f);
                }
                if fallback.is_none() {
                    fallback = Some(f);
                }
            }
        }
        fallback
    }

    pub(crate) fn eval_const_ct_concat(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
    ) -> Option<(TypeId, ConstVal)> {
        if is_reflect_call_ast(rhs) {
            let (lty, _) = self.eval_ct_concat_operand(lhs)?;
            let elem = self
                .types
                .slice_elem(lty)
                .or_else(|| self.types.array_info(lty).map(|(e, _)| e))
                .unwrap_or(lty);
            self.err(
                rhs.span,
                format!(
                    "Cannot cast 'reflection_ref' to '{}'.",
                    short_type_display(&self.types, elem)
                ),
            );
            return None;
        }
        if is_reflect_call_ast(lhs) {
            let (rty, _) = self.eval_ct_concat_operand(rhs)?;
            let elem = self
                .types
                .slice_elem(rty)
                .or_else(|| self.types.array_info(rty).map(|(e, _)| e))
                .unwrap_or(rty);
            self.err(
                lhs.span,
                format!(
                    "Cannot cast 'reflection_ref' to '{}'.",
                    short_type_display(&self.types, elem)
                ),
            );
            return None;
        }
        let (lty, lv) = self.eval_ct_concat_operand(lhs)?;
        let (rty, rv) = self.eval_ct_concat_operand(rhs)?;
        self.eval_const_ct_concat_vals(lty, lv, rty, rv)
    }

    fn eval_ct_concat_operand(&mut self, expr: &Expr) -> Option<(TypeId, ConstVal)> {
        if let ExprKind::TypedInit { ty, elems } = &expr.kind {
            let target = self.resolve_type(ty);
            let ut = self.types.unwrap_distinct(target);
            if let TypeKind::Array { elem, len } = self.types.get(ut).kind
                && elems
                    .iter()
                    .all(|el| el.designator.is_none() && !el.is_splat)
                && (elems.len() as u64) <= len
            {
                let mut items = Vec::with_capacity(len as usize);
                let mut ok = true;
                for el in elems {
                    if let Some(cv) = self
                        .eval_const_for_type(&el.value, elem)
                        .or_else(|| self.eval_const_expr(&el.value))
                    {
                        items.push(cv);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    while (items.len() as u64) < len {
                        items.push(ConstVal::Int(0));
                    }
                    return Some((target, ConstVal::List(items)));
                }
            }
        }
        self.eval_const_typed(expr)
    }

    pub(crate) fn unpack_ct_seq(
        &self,
        ty: TypeId,
        v: &ConstVal,
    ) -> Option<(Option<TypeId>, Vec<ConstVal>)> {
        let unw = self.types.unwrap_distinct(ty);
        if let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
            self.types.get(unw).kind
        {
            match v {
                ConstVal::List(items) => return Some((Some(elem), items.clone())),
                ConstVal::Bytes(b) | ConstVal::String(b) => {
                    let items: Option<Vec<ConstVal>> = (0..len as usize)
                        .map(|i| self.decode_const_elem(b, i, elem))
                        .collect();
                    return items.map(|it| (Some(elem), it));
                }
                _ => {}
            }
        }
        if let TypeKind::Slice(elem) = self.types.get(unw).kind {
            if unw == TypeId::STRING && matches!(v, ConstVal::String(_)) {
                return None;
            }
            match v {
                ConstVal::List(items) => return Some((Some(elem), items.clone())),
                ConstVal::Bytes(b) => {
                    let esz = self.types.size_of(elem).max(1) as usize;
                    let count = b.len() / esz;
                    let items: Option<Vec<ConstVal>> = (0..count)
                        .map(|i| self.decode_const_elem(b, i, elem))
                        .collect();
                    return items.map(|it| (Some(elem), it));
                }
                _ => {}
            }
        }
        if let ConstVal::List(items) = v {
            return Some((None, items.clone()));
        }
        None
    }

    fn const_val_to_byte(v: &ConstVal) -> Option<u8> {
        match v {
            ConstVal::Int(n) => Some(*n as u8),
            ConstVal::Uint(n) => Some(*n as u8),
            _ => None,
        }
    }

    fn eval_const_ct_concat_vals(
        &mut self,
        lty: TypeId,
        lv: ConstVal,
        rty: TypeId,
        rv: ConstVal,
    ) -> Option<(TypeId, ConstVal)> {
        let lu = self.types.unwrap_distinct(lty);
        let ru = self.types.unwrap_distinct(rty);
        // 1. String concatenation (`"hello" +++ " world"`, `"foo" +++ '!'`, `(ZString)"foo" +++ '\0'`).
        let lu_is_char_ptr =
            matches!(self.types.get(lu).kind, TypeKind::Ptr(e) if e == TypeId::CHAR);
        if let ConstVal::String(mut a) = lv.clone()
            && (lu == TypeId::STRING || lu_is_char_ptr)
            && !matches!(self.types.get(ru).kind, TypeKind::Array { elem, .. } if self.types.unwrap_distinct(elem) == TypeId::STRING)
        {
            let res_str_ty = if lu_is_char_ptr { lty } else { TypeId::STRING };
            match &rv {
                ConstVal::String(b) | ConstVal::Bytes(b) => {
                    a.extend_from_slice(b);
                    return Some((res_str_ty, ConstVal::String(a)));
                }
                ConstVal::Int(c) => {
                    a.push(*c as u8);
                    return Some((res_str_ty, ConstVal::String(a)));
                }
                ConstVal::Uint(c) => {
                    a.push(*c as u8);
                    return Some((res_str_ty, ConstVal::String(a)));
                }
                ConstVal::List(items) => {
                    let bytes: Option<Vec<u8>> =
                        items.iter().map(Self::const_val_to_byte).collect();
                    if let Some(bs) = bytes {
                        a.extend_from_slice(&bs);
                        return Some((res_str_ty, ConstVal::String(a)));
                    }
                }
                _ => {}
            }
        }
        if let ConstVal::String(mut b) = rv.clone()
            && ru == TypeId::STRING
            && let Some(c) = Self::const_val_to_byte(&lv)
        {
            b.insert(0, c);
            return Some((TypeId::STRING, ConstVal::String(b)));
        }
        // 2. Raw byte-array concatenation (`x'403322' +++ "baz"`, `x'40334a' +++ 55`, `$bytes +++ $char_slice`).
        let lhs_is_byte_arr = matches!(
            (&lv, &self.types.get(lu).kind),
            (ConstVal::Bytes(_), TypeKind::Array { elem, .. }) if *elem == TypeId::CHAR
        );
        if lhs_is_byte_arr && let ConstVal::Bytes(mut a) = lv.clone() {
            match &rv {
                ConstVal::String(b) | ConstVal::Bytes(b) => {
                    a.extend_from_slice(b);
                    let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                    return Some((arr_ty, ConstVal::Bytes(a)));
                }
                ConstVal::Int(c) => {
                    a.push(*c as u8);
                    let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                    return Some((arr_ty, ConstVal::Bytes(a)));
                }
                ConstVal::Uint(c) => {
                    a.push(*c as u8);
                    let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                    return Some((arr_ty, ConstVal::Bytes(a)));
                }
                ConstVal::List(items) => {
                    let bytes: Option<Vec<u8>> =
                        items.iter().map(Self::const_val_to_byte).collect();
                    if let Some(bs) = bytes {
                        a.extend_from_slice(&bs);
                        let arr_ty = self.types.make_array(TypeId::CHAR, a.len() as u64);
                        return Some((arr_ty, ConstVal::Bytes(a)));
                    }
                }
                _ => {}
            }
        }
        // `(char[2]){1, 2} +++ "foo"` -> `char[5]`.
        if matches!(self.types.get(lu).kind, TypeKind::Array { elem, .. } if elem == TypeId::CHAR)
            && ru == TypeId::STRING
            && let ConstVal::String(ref b) = rv
            && let Some((_, l_items)) = self.unpack_ct_seq(lty, &lv)
        {
            let mut out: Vec<u8> = l_items.iter().filter_map(Self::const_val_to_byte).collect();
            if out.len() == l_items.len() {
                out.extend_from_slice(b);
                let arr_ty = self.types.make_array(TypeId::CHAR, out.len() as u64);
                return Some((arr_ty, ConstVal::Bytes(out)));
            }
        }
        // 3. Array / Slice / UntypedList sequence concatenation.
        let l_seq = self.unpack_ct_seq(lty, &lv);
        let r_seq = self.unpack_ct_seq(rty, &rv);
        // Check if one side is an element of the other side's sequence first (e.g. `(String[1]){"a"} +++ "b"` or `int[3][3] +++ int[3]`).
        let lhs_elem = l_seq.as_ref().and_then(|(e, _)| *e);
        let rhs_elem = r_seq.as_ref().and_then(|(e, _)| *e);
        let (elem_opt, mut out_items, lhs_is_slice) = match (l_seq, r_seq) {
            (Some((Some(le), mut li)), _)
                if self.types.unwrap_distinct(rty) == self.types.unwrap_distinct(le)
                    || (rhs_elem.is_none()
                        && !matches!(rv, ConstVal::List(_))
                        && self.can_implicitly_convert(rty, le)) =>
            {
                let conv = self.cast_const_val(rv, le).unwrap_or(ConstVal::Int(0));
                li.push(conv);
                (Some(le), li, self.types.is_slice(lu))
            }
            (_, Some((Some(re), mut ri)))
                if self.types.unwrap_distinct(lty) == self.types.unwrap_distinct(re)
                    || (lhs_elem.is_none()
                        && !matches!(lv, ConstVal::List(_))
                        && self.can_implicitly_convert(lty, re)) =>
            {
                let conv = self.cast_const_val(lv, re).unwrap_or(ConstVal::Int(0));
                ri.insert(0, conv);
                (Some(re), ri, self.types.is_slice(ru))
            }
            (Some((le, mut li)), Some((re, ri))) => {
                let target_elem = match (le, re) {
                    (Some(a), Some(b)) => {
                        if self.types.unwrap_distinct(a) == self.types.unwrap_distinct(b)
                            || (self.types.size_of(a) == 1
                                && self.types.size_of(b) == 1
                                && self.types.is_int(self.types.underlying_repr(a))
                                && self.types.is_int(self.types.underlying_repr(b)))
                        {
                            Some(a)
                        } else {
                            None
                        }
                    }
                    (Some(a), None)
                        if li.is_empty()
                            || ri.is_empty()
                            || ri
                                .iter()
                                .all(|it| self.cast_const_val(it.clone(), a).is_some()) =>
                    {
                        Some(a)
                    }
                    (None, Some(b))
                        if li.is_empty()
                            || ri.is_empty()
                            || li
                                .iter()
                                .all(|it| self.cast_const_val(it.clone(), b).is_some()) =>
                    {
                        Some(b)
                    }
                    (None, _) | (_, None) => None,
                };
                if let Some(te) = target_elem {
                    let mut converted_r = Vec::with_capacity(ri.len());
                    for item in ri {
                        converted_r.push(self.cast_const_val(item.clone(), te).unwrap_or(item));
                    }
                    li.extend(converted_r);
                    (
                        Some(te),
                        li,
                        self.types.is_slice(lu) || self.types.is_slice(ru),
                    )
                } else {
                    li.extend(ri);
                    (None, li, false)
                }
            }
            (Some((Some(te), mut li)), None) => {
                let item = self.cast_const_val(rv.clone(), te).unwrap_or(rv);
                li.push(item);
                (Some(te), li, self.types.is_slice(lu))
            }
            (None, Some((Some(te), mut ri))) => {
                let item = self.cast_const_val(lv.clone(), te).unwrap_or(lv);
                ri.insert(0, item);
                (Some(te), ri, self.types.is_slice(ru))
            }
            (Some((None, mut li)), None) => {
                li.push(rv);
                (None, li, false)
            }
            (None, Some((None, mut ri))) => {
                ri.insert(0, lv);
                (None, ri, false)
            }
            _ => return None,
        };
        if let Some(elem_ty) = elem_opt {
            if lhs_is_slice {
                let sl_ty = self.types.make_slice(elem_ty);
                return Some((sl_ty, ConstVal::List(out_items)));
            }
            let arr_ty = self.types.make_array(elem_ty, out_items.len() as u64);
            let esz = self.types.size_of(elem_ty) as usize;
            let mut packed = Vec::with_capacity(out_items.len().saturating_mul(esz));
            let mut all_bytes = true;
            for item in &mut out_items {
                if let Some(conv) = self.cast_const_val(item.clone(), elem_ty) {
                    *item = conv;
                }
                if let Some(enc) = self.serialize_const_bytes(item, elem_ty) {
                    packed.extend_from_slice(&enc);
                } else {
                    all_bytes = false;
                }
            }
            if all_bytes {
                return Some((arr_ty, ConstVal::Bytes(packed)));
            }
            return Some((arr_ty, ConstVal::List(out_items)));
        }
        Some((TypeId::VOID_PTR, ConstVal::List(out_items)))
    }
    fn eval_const_global_val_eq(&self, lv: &ConstVal, rv: &ConstVal) -> Option<bool> {
        use crate::c3::hir::{GlobalInit, TypedExpr, TypedExprKind};
        fn cmp_texpr(a: &TypedExpr, b: &TypedExpr) -> Option<bool> {
            match (&a.kind, &b.kind) {
                (TypedExprKind::Const(ca), TypedExprKind::Const(cb)) => match (ca, cb) {
                    (
                        ConstVal::GlobalAddr {
                            gid: g1,
                            offset: o1,
                        },
                        ConstVal::GlobalAddr {
                            gid: g2,
                            offset: o2,
                        },
                    ) => Some(g1 == g2 && o1 == o2),
                    (ConstVal::GlobalAddr { .. }, ConstVal::Null)
                    | (ConstVal::Null, ConstVal::GlobalAddr { .. }) => Some(false),
                    (ConstVal::Null, ConstVal::Null) => Some(true),
                    (ConstVal::Fn(f1), ConstVal::Fn(f2)) => Some(f1 == f2),
                    (ConstVal::Fn(_), ConstVal::Null) | (ConstVal::Null, ConstVal::Fn(_)) => {
                        Some(false)
                    }
                    _ => match eval_const_binop(BinaryOp::Eq, ca.clone(), cb.clone())? {
                        ConstVal::Bool(eq) => Some(eq),
                        _ => None,
                    },
                },
                (TypedExprKind::FnRef(f1), TypedExprKind::FnRef(f2)) => Some(f1 == f2),
                (TypedExprKind::ArrayLit(xs), TypedExprKind::ArrayLit(ys))
                    if xs.len() == ys.len() =>
                {
                    let mut all_eq = true;
                    for (x, y) in xs.iter().zip(ys.iter()) {
                        if !cmp_texpr(x, y)? {
                            all_eq = false;
                        }
                    }
                    Some(all_eq)
                }
                _ => None,
            }
        }
        fn cmp_texpr_zero(e: &TypedExpr) -> Option<bool> {
            match &e.kind {
                TypedExprKind::Const(ConstVal::GlobalAddr { .. } | ConstVal::Fn(_))
                | TypedExprKind::FnRef(_) => Some(false),
                TypedExprKind::Const(ConstVal::Null) => Some(true),
                TypedExprKind::Const(ConstVal::Int(n)) => Some(*n == 0),
                TypedExprKind::Const(ConstVal::Uint(n)) => Some(*n == 0),
                TypedExprKind::ArrayLit(xs) => {
                    let mut all_z = true;
                    for x in xs {
                        if !cmp_texpr_zero(x)? {
                            all_z = false;
                        }
                    }
                    Some(all_z)
                }
                _ => None,
            }
        }
        match (lv, rv) {
            (
                ConstVal::GlobalValue {
                    gid: g1, offset: 0, ..
                },
                ConstVal::GlobalValue {
                    gid: g2, offset: 0, ..
                },
            ) => {
                if g1 == g2 {
                    return Some(true);
                }
                let i1 = self.global_inits.get(*g1 as usize)?.as_ref()?;
                let i2 = self.global_inits.get(*g2 as usize)?.as_ref()?;
                match (i1, i2) {
                    (
                        GlobalInit::RuntimeExpr { expr: e1, .. },
                        GlobalInit::RuntimeExpr { expr: e2, .. },
                    ) => cmp_texpr(e1, e2),
                    (GlobalInit::Bytes(b1), GlobalInit::Bytes(b2)) => Some(b1 == b2),
                    _ => None,
                }
            }
            (
                ConstVal::GlobalValue {
                    gid: g, offset: 0, ..
                },
                ConstVal::Bytes(b),
            )
            | (
                ConstVal::Bytes(b),
                ConstVal::GlobalValue {
                    gid: g, offset: 0, ..
                },
            ) if b.iter().all(|&x| x == 0) => {
                let gi = self.global_inits.get(*g as usize)?.as_ref()?;
                match gi {
                    GlobalInit::RuntimeExpr { expr, .. } => cmp_texpr_zero(expr),
                    GlobalInit::Bytes(gb) => Some(gb == b),
                    _ => None,
                }
            }
            _ => None,
        }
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

fn eval_const_binop(op: BinaryOp, lv: ConstVal, rv: ConstVal) -> Option<ConstVal> {
    if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr) {
        let a = super::const_is_truthy(&lv);
        let b = super::const_is_truthy(&rv);
        return Some(ConstVal::Bool(if op == BinaryOp::LogAnd {
            a && b
        } else {
            a || b
        }));
    }
    if let (ConstVal::Typeid(a), ConstVal::Typeid(b)) = (&lv, &rv) {
        return match op {
            BinaryOp::Eq => Some(ConstVal::Bool(a == b)),
            BinaryOp::Ne => Some(ConstVal::Bool(a != b)),
            _ => None,
        };
    }
    if op == BinaryOp::CtConcat {
        match (lv, rv) {
            (ConstVal::List(mut a), ConstVal::List(b)) => {
                a.extend(b);
                return Some(ConstVal::List(a));
            }
            (ConstVal::List(mut a), other) => {
                a.push(other);
                return Some(ConstVal::List(a));
            }
            (other, ConstVal::List(mut b)) => {
                b.insert(0, other);
                return Some(ConstVal::List(b));
            }
            (ConstVal::String(mut a), ConstVal::String(b)) => {
                a.extend_from_slice(&b);
                return Some(ConstVal::String(a));
            }
            (ConstVal::String(mut a), ConstVal::Int(c)) => {
                a.push(c as u8);
                return Some(ConstVal::String(a));
            }
            (ConstVal::String(mut a), ConstVal::Uint(c)) => {
                a.push(c as u8);
                return Some(ConstVal::String(a));
            }
            (ConstVal::Int(c), ConstVal::String(mut b)) => {
                b.insert(0, c as u8);
                return Some(ConstVal::String(b));
            }
            (ConstVal::Uint(c), ConstVal::String(mut b)) => {
                b.insert(0, c as u8);
                return Some(ConstVal::String(b));
            }
            (ConstVal::Bytes(mut a), ConstVal::Bytes(b)) => {
                a.extend_from_slice(&b);
                return Some(ConstVal::Bytes(a));
            }
            _ => return None,
        }
    }
    if let (ConstVal::Bytes(a), ConstVal::Bytes(b)) = (&lv, &rv)
        && a.len() == b.len()
    {
        match op {
            BinaryOp::BitAnd => {
                return Some(ConstVal::Bytes(
                    a.iter().zip(b.iter()).map(|(&x, &y)| x & y).collect(),
                ));
            }
            BinaryOp::BitOr => {
                return Some(ConstVal::Bytes(
                    a.iter().zip(b.iter()).map(|(&x, &y)| x | y).collect(),
                ));
            }
            BinaryOp::BitXor => {
                return Some(ConstVal::Bytes(
                    a.iter().zip(b.iter()).map(|(&x, &y)| x ^ y).collect(),
                ));
            }
            _ => {}
        }
    }
    if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
        && let Some(eq) = const_vals_equal(&lv, &rv)
    {
        return Some(ConstVal::Bool(if op == BinaryOp::Eq { eq } else { !eq }));
    }
    if matches!(lv, ConstVal::Float(_)) || matches!(rv, ConstVal::Float(_)) {
        let to_f64 = |v: &ConstVal| -> Option<f64> {
            match v {
                ConstVal::Float(f) => Some(*f),
                ConstVal::Int(n) => Some(*n as f64),
                ConstVal::Uint(n) => Some(*n as f64),
                _ => None,
            }
        };
        if let (Some(a), Some(b)) = (to_f64(&lv), to_f64(&rv)) {
            return Some(match op {
                BinaryOp::Add => ConstVal::Float(a + b),
                BinaryOp::Sub => ConstVal::Float(a - b),
                BinaryOp::Mul => ConstVal::Float(a * b),
                BinaryOp::Div => ConstVal::Float(a / b),
                BinaryOp::Mod => ConstVal::Float(a % b),
                BinaryOp::Eq => ConstVal::Bool(a == b),
                BinaryOp::Ne => ConstVal::Bool(a != b),
                BinaryOp::Lt => ConstVal::Bool(a < b),
                BinaryOp::Le => ConstVal::Bool(a <= b),
                BinaryOp::Gt => ConstVal::Bool(a > b),
                BinaryOp::Ge => ConstVal::Bool(a >= b),
                _ => return None,
            });
        }
    }
    // Preserve unsigned 128-bit arithmetic when either operand is `Uint` and neither is negative.
    let use_unsigned = matches!(lv, ConstVal::Uint(_))
        || matches!(rv, ConstVal::Uint(_)) && !matches!(lv, ConstVal::Int(n) if n < 0);
    let non_neg_both =
        !matches!(lv, ConstVal::Int(n) if n < 0) && !matches!(rv, ConstVal::Int(n) if n < 0);
    if use_unsigned && non_neg_both {
        let ua = match lv {
            ConstVal::Uint(n) => n,
            ConstVal::Int(n) => n as u128,
            ConstVal::Bool(b) => u128::from(b),
            _ => return None,
        };
        let ub = match rv {
            ConstVal::Uint(n) => n,
            ConstVal::Int(n) => n as u128,
            ConstVal::Bool(b) => u128::from(b),
            _ => return None,
        };
        return Some(match op {
            BinaryOp::Add => ConstVal::Uint(ua.wrapping_add(ub)),
            BinaryOp::Sub => ConstVal::Uint(ua.wrapping_sub(ub)),
            BinaryOp::Mul => ConstVal::Uint(ua.wrapping_mul(ub)),
            BinaryOp::Div => {
                if ub == 0 {
                    return None;
                }
                ConstVal::Uint(ua / ub)
            }
            BinaryOp::Mod => {
                if ub == 0 {
                    return None;
                }
                ConstVal::Uint(ua % ub)
            }
            BinaryOp::Shl => ConstVal::Uint(ua.wrapping_shl(ub as u32)),
            BinaryOp::Shr => ConstVal::Uint(ua.wrapping_shr(ub as u32)),
            BinaryOp::BitAnd => ConstVal::Uint(ua & ub),
            BinaryOp::BitOr => ConstVal::Uint(ua | ub),
            BinaryOp::BitXor => ConstVal::Uint(ua ^ ub),
            BinaryOp::Eq => ConstVal::Bool(ua == ub),
            BinaryOp::Ne => ConstVal::Bool(ua != ub),
            BinaryOp::Lt => ConstVal::Bool(ua < ub),
            BinaryOp::Le => ConstVal::Bool(ua <= ub),
            BinaryOp::Gt => ConstVal::Bool(ua > ub),
            BinaryOp::Ge => ConstVal::Bool(ua >= ub),
            BinaryOp::CtConcat | BinaryOp::CtAnd | BinaryOp::CtOr => return None,
            BinaryOp::LogAnd | BinaryOp::LogOr => unreachable!(),
        });
    }
    let a = match lv {
        ConstVal::Int(n) => n,
        ConstVal::Uint(n) => n as i128,
        ConstVal::Bool(b) => i128::from(b),
        _ => return None,
    };
    let b = match rv {
        ConstVal::Int(n) => n,
        ConstVal::Uint(n) => n as i128,
        ConstVal::Bool(b) => i128::from(b),
        _ => return None,
    };
    Some(match op {
        BinaryOp::Add => ConstVal::Int(a.wrapping_add(b)),
        BinaryOp::Sub => ConstVal::Int(a.wrapping_sub(b)),
        BinaryOp::Mul => ConstVal::Int(a.wrapping_mul(b)),
        BinaryOp::Div => {
            if b == 0 {
                return None;
            }
            ConstVal::Int(a.wrapping_div(b))
        }
        BinaryOp::Mod => {
            if b == 0 {
                return None;
            }
            ConstVal::Int(a.wrapping_rem(b))
        }
        BinaryOp::Shl => ConstVal::Int(a.wrapping_shl(b as u32)),
        BinaryOp::Shr => ConstVal::Int(a.wrapping_shr(b as u32)),
        BinaryOp::BitAnd => ConstVal::Int(a & b),
        BinaryOp::BitOr => ConstVal::Int(a | b),
        BinaryOp::BitXor => ConstVal::Int(a ^ b),
        BinaryOp::Eq => ConstVal::Bool(a == b),
        BinaryOp::Ne => ConstVal::Bool(a != b),
        BinaryOp::Lt => ConstVal::Bool(a < b),
        BinaryOp::Le => ConstVal::Bool(a <= b),
        BinaryOp::Gt => ConstVal::Bool(a > b),
        BinaryOp::Ge => ConstVal::Bool(a >= b),
        BinaryOp::CtConcat | BinaryOp::CtAnd | BinaryOp::CtOr => return None,
        BinaryOp::LogAnd | BinaryOp::LogOr => unreachable!(),
    })
}

fn const_val_to_u128(cv: &ConstVal) -> Option<u128> {
    match cv {
        ConstVal::Int(n) => Some(*n as u128),
        ConstVal::Uint(n) => Some(*n),
        ConstVal::Bool(b) => Some(u128::from(*b)),
        _ => None,
    }
}

pub(super) fn pack_const_bitfield(
    buf: &mut [u8],
    base_off: usize,
    bf: crate::c3::types::BitFieldInfo,
    total_bytes: usize,
    is_array_backing: bool,
    val: u128,
) {
    if bf.bit_width == 0 || total_bytes == 0 {
        return;
    }
    let lo = bf.bit_lo;
    let width = bf.bit_width.min(128);
    let Some(hi) = lo.checked_add(width) else {
        return;
    };
    let start_byte = (lo / 8) as usize;
    if start_byte >= total_bytes {
        return;
    }
    let end_byte = ((hi - 1) / 8) as usize;
    for logical_byte in start_byte..=end_byte {
        if logical_byte >= total_bytes {
            break;
        }
        let byte_lo = (logical_byte as u32) * 8;
        let seg_lo = lo.max(byte_lo);
        let seg_hi = hi.min(byte_lo + 8);
        let seg_w = seg_hi - seg_lo;
        let in_byte_sh = seg_lo - byte_lo;
        let bits_done = seg_lo - lo;
        let (mem_byte, in_val_sh) = if bf.is_bigendian && is_array_backing {
            (logical_byte, width - bits_done - seg_w)
        } else if bf.is_bigendian {
            (total_bytes - 1 - logical_byte, bits_done)
        } else {
            (logical_byte, bits_done)
        };
        let dst = base_off + mem_byte;
        if dst >= buf.len() {
            continue;
        }
        let seg_mask = ((1u64 << seg_w) - 1) as u8;
        let part = ((val >> in_val_sh) as u8) & seg_mask;
        let clear = !(seg_mask << in_byte_sh);
        buf[dst] = (buf[dst] & clear) | (part << in_byte_sh);
    }
}

impl Analyzer {
    pub(crate) fn validate_ct_list_cast(
        &mut self,
        items: &[ConstVal],
        target: TypeId,
        span: crate::c3::span::Span,
    ) {
        self.validate_ct_list_cast_depth(items, target, span, false);
    }

    fn validate_ct_list_cast_depth(
        &mut self,
        items: &[ConstVal],
        target: TypeId,
        span: crate::c3::span::Span,
        is_nested: bool,
    ) {
        let base = self.types.unwrap_distinct(target);
        if let TypeKind::Array { elem, len } | TypeKind::Vector { elem, len } =
            self.types.get(base).kind
        {
            if !items.is_empty() && (items.len() as u64) != len {
                if is_nested {
                    self.err(
                        span,
                        format!(
                            "This untyped list contained an element of type 'untypedlist' which could not be converted to '{}'.",
                            short_type_display(&self.types, target)
                        ),
                    );
                } else {
                    self.err(
                        span,
                        format!(
                            "This untyped list contained {} element(s), expected {len}.",
                            items.len()
                        ),
                    );
                }
                return;
            }
            for item in items {
                if let ConstVal::List(sub) = item {
                    self.validate_ct_list_cast_depth(sub, elem, span, true);
                }
            }
        }
    }

    fn eval_const_ptr_offset(
        &mut self,
        op: BinaryOp,
        lty: TypeId,
        lv: &ConstVal,
        rhs: &Expr,
        rv: &ConstVal,
    ) -> Option<(TypeId, ConstVal)> {
        if !matches!(op, BinaryOp::Add | BinaryOp::Sub) {
            return None;
        }
        if let ConstVal::GlobalAddr { gid, offset } = *lv
            && let Some(elem) = self.types.ptr_elem(self.types.unwrap_distinct(lty))
            && elem != TypeId::VOID
        {
            let delta_elems: i128 = match rv {
                ConstVal::Int(n) => *n,
                ConstVal::Uint(n) => *n as i128,
                _ => return None,
            };
            let esz = self.types.size_of(elem) as i128;
            let byte_delta = delta_elems.wrapping_mul(esz) as i64;
            let new_off = if op == BinaryOp::Add {
                offset.wrapping_add(byte_delta)
            } else {
                offset.wrapping_sub(byte_delta)
            };
            return Some((
                lty,
                ConstVal::GlobalAddr {
                    gid,
                    offset: new_off,
                },
            ));
        }
        // An address held as an integer (`(long*)8`): pointer +- integer
        // moves by whole elements, and pointer - pointer is the distance in
        // elements, as at run time.
        let as_int = |v: &ConstVal| match v {
            ConstVal::Int(n) => Some(*n),
            ConstVal::Uint(n) => Some(*n as i128),
            _ => None,
        };
        if let Some(elem) = self.types.ptr_elem(self.types.unwrap_distinct(lty))
            && elem != TypeId::VOID
            && let Some(addr) = as_int(lv)
        {
            let esz = self.types.size_of(elem).max(1) as i128;
            let rhs_is_ptr = self.eval_const_typed(rhs).is_some_and(|(rty, _)| {
                self.types
                    .ptr_elem(self.types.unwrap_distinct(rty))
                    .is_some()
            });
            let n = as_int(rv)?;
            if op == BinaryOp::Sub && rhs_is_ptr {
                return Some((TypeId::ISZ, ConstVal::Int(addr.wrapping_sub(n) / esz)));
            }
            let delta = n.wrapping_mul(esz);
            let moved = if op == BinaryOp::Add {
                addr.wrapping_add(delta)
            } else {
                addr.wrapping_sub(delta)
            };
            return Some((lty, ConstVal::Int(moved)));
        }
        if op == BinaryOp::Add {
            let delta_elems: Option<i128> = as_int(lv);
            if let Some(d) = delta_elems
                && let Some((rty, ConstVal::GlobalAddr { gid, offset })) =
                    self.eval_const_typed(rhs)
                && let Some(elem) = self.types.ptr_elem(self.types.unwrap_distinct(rty))
                && elem != TypeId::VOID
            {
                let esz = self.types.size_of(elem) as i128;
                let new_off = offset.wrapping_add(d.wrapping_mul(esz) as i64);
                return Some((
                    rty,
                    ConstVal::GlobalAddr {
                        gid,
                        offset: new_off,
                    },
                ));
            }
        }
        None
    }
}

fn is_reflect_call_ast(expr: &Expr) -> bool {
    matches!(
        &expr.kind,
        ExprKind::Call { callee, args, .. }
            if args.len() == 1 && matches!(&callee.kind, ExprKind::Ident(n) if n == "$reflect")
    )
}

fn stmts_are_pure_ct(stmts: &[crate::c3::ast::Stmt]) -> bool {
    use crate::c3::ast::StmtKind;
    stmts.iter().all(|s| match &s.kind {
        StmtKind::Block(inner) => stmts_are_pure_ct(inner),
        StmtKind::CtIf {
            then_stmts,
            else_stmts,
            ..
        } => stmts_are_pure_ct(then_stmts) && stmts_are_pure_ct(else_stmts),
        StmtKind::CtSwitch { cases, default, .. } => {
            cases.iter().all(|(_, b)| stmts_are_pure_ct(b)) && stmts_are_pure_ct(default)
        }
        StmtKind::CtFor { body, .. } | StmtKind::CtForeach { body, .. } => stmts_are_pure_ct(body),
        StmtKind::CtAssert { .. } | StmtKind::CtEcho(_) => true,
        StmtKind::VarDecl(vd) => vd.name.starts_with('$'),
        StmtKind::Expr(e) => expr_is_ct_assign_or_step(e),
        StmtKind::Return(_) => true,
        _ => false,
    })
}

fn expr_is_ct_assign_or_step(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Assign { lhs, .. } => match &lhs.kind {
            ExprKind::Ident(n) => n.starts_with('$'),
            ExprKind::Index { base, .. } => {
                matches!(&base.kind, ExprKind::Ident(n) if n.starts_with('$'))
            }
            _ => false,
        },
        ExprKind::Unary { expr: sub, .. } => {
            matches!(&sub.kind, ExprKind::Ident(n) if n.starts_with('$'))
        }
        ExprKind::Comma(es) => es.iter().all(expr_is_ct_assign_or_step),
        _ => false,
    }
}

/// The `cname` of declaration `name` of `module` with link name
/// `link`: its external name, or `a.b.name` for one badc names internally.
fn reflected_cname(module: &str, name: &str, link: &str) -> String {
    if link == super::mangle_sym(module, name) || link == "__c3_user_main" {
        format!("{}.{name}", module.replace("::", "."))
    } else {
        String::from(link)
    }
}

pub(crate) fn short_type_display(types: &crate::c3::types::TypeTable, tid: TypeId) -> String {
    let raw = types.type_name(tid);
    if raw.contains('<') || raw.contains('{') {
        return raw;
    }
    match raw.rsplit_once("::") {
        Some((_, tail)) => String::from(tail),
        None => raw,
    }
}

pub(crate) fn const_val_to_ast_expr(cv: &ConstVal, span: crate::c3::span::Span) -> Option<Expr> {
    use crate::c3::ast::{ExprKind, UnaryOp};
    let kind = match cv {
        ConstVal::Int(n) => {
            if *n < 0 {
                ExprKind::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(Expr {
                        kind: ExprKind::IntLit(n.unsigned_abs(), crate::c3::token::IntSuffix::None),
                        span,
                    }),
                }
            } else {
                ExprKind::IntLit(*n as u128, crate::c3::token::IntSuffix::None)
            }
        }
        ConstVal::Uint(n) => ExprKind::IntLit(*n, crate::c3::token::IntSuffix::Unsigned),
        ConstVal::Float(f) => ExprKind::FloatLit(*f, crate::c3::token::FloatSuffix::None),
        ConstVal::Bool(b) => ExprKind::BoolLit(*b),
        ConstVal::String(b) => ExprKind::StringLit(b.clone()),
        ConstVal::Bytes(b) => ExprKind::BytesLit(b.clone()),
        ConstVal::Null => ExprKind::Null,
        _ => return None,
    };
    Some(Expr { kind, span })
}

fn const_vals_equal(lv: &ConstVal, rv: &ConstVal) -> Option<bool> {
    match (lv, rv) {
        (ConstVal::String(a) | ConstVal::Bytes(a), ConstVal::String(b) | ConstVal::Bytes(b)) => {
            Some(a == b)
        }
        (ConstVal::Fault(a), ConstVal::Fault(b)) => Some(a == b),
        (ConstVal::Typeid(a), ConstVal::Typeid(b)) => Some(a == b),
        (ConstVal::Fn(a), ConstVal::Fn(b)) => Some(a == b),
        (
            ConstVal::GlobalAddr {
                gid: g1,
                offset: o1,
            },
            ConstVal::GlobalAddr {
                gid: g2,
                offset: o2,
            },
        ) => Some(g1 == g2 && o1 == o2),
        (ConstVal::Null, ConstVal::Null) => Some(true),
        (
            ConstVal::Null,
            ConstVal::GlobalAddr { .. } | ConstVal::Fn(_) | ConstVal::GlobalSlice { .. },
        )
        | (
            ConstVal::GlobalAddr { .. } | ConstVal::Fn(_) | ConstVal::GlobalSlice { .. },
            ConstVal::Null,
        ) => Some(false),
        (ConstVal::Float(a), ConstVal::Float(b)) => Some(a == b),
        (ConstVal::Int(a), ConstVal::Int(b)) => Some(a == b),
        (ConstVal::Uint(a), ConstVal::Uint(b)) => Some(a == b),
        (ConstVal::Bool(a), ConstVal::Bool(b)) => Some(a == b),
        (ConstVal::Int(a), ConstVal::Uint(b)) if *a >= 0 => Some((*a as u128) == *b),
        (ConstVal::Uint(a), ConstVal::Int(b)) if *b >= 0 => Some(*a == (*b as u128)),
        (ConstVal::List(a), ConstVal::List(b)) => {
            if a.len() != b.len() {
                return Some(false);
            }
            for (x, y) in a.iter().zip(b.iter()) {
                if !const_vals_equal(x, y)? {
                    return Some(false);
                }
            }
            Some(true)
        }
        _ => None,
    }
}
