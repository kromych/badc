//! Compile-time constant evaluation for the C3 frontend.

mod initializers;
mod iteration;
mod reflection;
mod sequences;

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
                if let Some(ConstVal::Typeid(raw)) =
                    self.with_unevaluated_expr(|this| this.eval_const_expr(expr))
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
            _ => None,
        }
    }

    /// Casts and typed initializers are checked before folding.
    /// An aggregate with addresses retains its backing object when a scalar fold is impossible.
    fn checked_init_value(&mut self, expr: &Expr) -> Option<(TypeId, ConstVal)> {
        let te = self.check_const_input(expr, None)?;
        let v = self.fold_const(&te).or_else(|| {
            let init = match &expr.kind {
                ExprKind::Cast { expr: sub, .. } if matches!(sub.kind, ExprKind::InitList(_)) => {
                    sub
                }
                ExprKind::TypedInit { .. } => expr,
                ExprKind::Cast { expr: sub, .. }
                    if self.types.is_ptr(te.ty) || self.types.is_aggregate(te.ty) =>
                {
                    let (source, value) = self.eval_const_typed(sub)?;
                    return self.cast_const_val_from(Some(source), value, te.ty);
                }
                _ => return None,
            };
            self.eval_const_for_type(init, te.ty)
        })?;
        Some((te.ty, v))
    }

    pub(crate) fn eval_const_expr(&mut self, expr: &Expr) -> Option<ConstVal> {
        match &expr.kind {
            ExprKind::IntLit(..)
            | ExprKind::FloatLit(..)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(..)
            | ExprKind::Binary { .. }
            | ExprKind::Ternary { .. }
            | ExprKind::CtTernary { .. }
            | ExprKind::Cast { .. } => self.eval_const_typed(expr).map(|(_, value)| value),
            ExprKind::StringLit(b) | ExprKind::BytesLit(b) => Some(ConstVal::String(b.clone())),
            ExprKind::Null => Some(ConstVal::Null),
            ExprKind::AttrConst { module, name } => {
                let id = *self.modules.get(module)?.consts.get(name)?;
                self.resolve_const(id).map(|(_, value)| value)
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
            ExprKind::TypedInit { .. } => self.checked_init_value(expr).map(|(_, v)| v),
            ExprKind::Assign { .. } => self.eval_const_assign_expr(expr),
            ExprKind::TypeProp { ty, prop } if TYPE_PROPERTIES.contains(&prop.as_str()) => {
                let tid = self.resolve_type(ty);
                self.eval_type_prop_const(tid, prop)
            }
            ExprKind::TypeAccess { ty, name } => {
                let tid = self.resolve_type(ty);
                self.eval_type_access_const(tid, name)
            }
            ExprKind::TypePropEval { ty, prop_expr } => {
                let tid = self.resolve_type(ty);
                let name = self.eval_const_str_name(prop_expr)?;
                self.eval_type_access_const(tid, &name)
            }
            ExprKind::CtDefined(inner) => Some(ConstVal::Bool(
                inner.iter().all(|e| self.eval_is_defined(e)),
            )),
            ExprKind::CtStringify(inner) => self
                .stringify_hash_param(inner)
                .map(|t| ConstVal::String(t.into_bytes())),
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
                self.checked_const(expr, None).map(|(_, cv)| cv)
            }
            ExprKind::InitList(elems) => self.const_list_items(elems).map(ConstVal::List),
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
            ExprKind::Call { callee, args, .. } => self.eval_const_call_expr(callee, args, expr),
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
        expr: &Expr,
    ) -> Option<ConstVal> {
        let span = expr.span;
        if let ExprKind::Field { base, name } = &callee.kind
            && matches!(name.as_str(), "has_tag" | "get_tag")
            && args.len() == 1
            && let Some(owner) = self.tag_owner_of_expr(base)
        {
            return self.tag_query_const(&owner, name, &args[0].value);
        }
        if let ExprKind::TypeProp { ty, prop } = &callee.kind
            && matches!(prop.as_str(), "has_tag" | "get_tag")
            && args.len() == 1
        {
            let tid = self.resolve_type(ty);
            let owner = self.type_tag_owner(tid);
            return self.tag_query_const(&owner, prop, &args[0].value);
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
            && (matches!(callee.kind, ExprKind::Field { .. })
                || self.resolve_macro_callee(callee, span).is_some())
        {
            let (ty, value) = self.checked_const(expr, None)?;
            self.last_ct_ret_ty = Some(ty);
            return Some(value);
        }
        None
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
            && self.enum_forward_read.get().is_none()
        {
            self.enum_forward_read.set(Some(idx));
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
                    "'$vaarg.len' can only be used inside of a macro with untyped vaargs.",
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
                && matches!(&self.types.get(bty).kind, TypeKind::Enum(el) if !el.is_constset)
            {
                return Some(bv);
            }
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
                } => return self.eval_member_access(base, owner_ty, field_idx, name),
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
                Some((*fty, self.read_bitfield(bv, *fty, *lo, *width)?))
            }
            _ => None,
        }
    }

    pub(super) fn read_bitfield(
        &self,
        bv: &ConstVal,
        fty: TypeId,
        lo: u32,
        width: u32,
    ) -> Option<ConstVal> {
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
            let signed_v = if width > 0 && width < 128 && (field_u & (1u128 << (width - 1))) != 0 {
                (field_u | !mask) as i128
            } else {
                field_u as i128
            };
            ConstVal::Int(signed_v)
        } else {
            ConstVal::Uint(field_u)
        };
        Some(cv)
    }

    pub(crate) fn eval_const_typed(&mut self, expr: &Expr) -> Option<(TypeId, ConstVal)> {
        let (ty, v) = self.eval_const_typed_inner(expr)?;
        Some((ty, self.bytes_as_scalar(v, ty)))
    }

    fn eval_const_typed_inner(&mut self, expr: &Expr) -> Option<(TypeId, ConstVal)> {
        match &expr.kind {
            ExprKind::IntLit(..)
            | ExprKind::FloatLit(..)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(..) => self.checked_const(expr, None),
            ExprKind::AttrConst { module, name } => {
                let id = *self.modules.get(module)?.consts.get(name)?;
                self.resolve_const(id)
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
            ExprKind::Binary { .. } | ExprKind::Ternary { .. } | ExprKind::CtTernary { .. } => {
                self.checked_const(expr, None)
            }
            ExprKind::Unary {
                op: UnaryOp::Pos | UnaryOp::Neg | UnaryOp::BitNot | UnaryOp::LogNot,
                ..
            } => self.checked_const(expr, None),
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
            ExprKind::TypedInit { .. } | ExprKind::Cast { .. } => self.checked_init_value(expr),
            ExprKind::TypeAccess { ty, name } => {
                let tid = self.resolve_type(ty);
                let cv = self.eval_type_access_const(tid, name)?;
                let rty = if matches!(self.types.get(tid).kind, TypeKind::Enum(_))
                    && self.lookup_enum_variant_const(tid, name).is_some()
                {
                    tid
                } else {
                    self.const_default_type(&cv)
                };
                Some((rty, cv))
            }
            ExprKind::TypeProp { ty, prop } if TYPE_PROPERTIES.contains(&prop.as_str()) => {
                let tid = self.resolve_type(ty);
                let cv = self.eval_type_prop_const(tid, prop)?;
                let rty = if prop == "kind" {
                    self.lookup_type_qualified_with_mod("std::core::types", "TypeKind")
                        .map(|(_, t)| t)
                        .unwrap_or(TypeId::INT)
                } else if prop == "values"
                    && let TypeKind::Enum(ref el) = self.types.get(tid).kind
                {
                    self.types.make_array(tid, el.variants.len() as u64)
                } else if matches!(prop.as_str(), "min" | "max" | "inf" | "nan") {
                    match &self.types.get(tid).kind {
                        TypeKind::Enum(e) if !e.is_constset => e.backing,
                        _ => tid,
                    }
                } else if matches!(prop.as_str(), "size" | "alignment" | "len") {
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
        if depth as usize > self.path_aliases {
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

    pub(super) fn eval_const_global_val_eq(&self, lv: &ConstVal, rv: &ConstVal) -> Option<bool> {
        use crate::c3::hir::{GlobalInit, TypedExpr, TypedExprKind};
        fn cmp_texpr(a: &TypedExpr, b: &TypedExpr) -> Option<bool> {
            match (&a.kind, &b.kind) {
                (TypedExprKind::Const(ca), TypedExprKind::Const(cb)) => const_vals_equal(ca, cb),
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

/// The properties `Type::prop` names, as c3c defines them.
pub(crate) const TYPE_PROPERTIES: &[&str] = &[
    "alignment",
    "cname",
    "from_ordinal",
    "generic_args",
    "generic_qname",
    "get_tag",
    "has_equals",
    "has_tag",
    "inf",
    "inner",
    "is_anonymous",
    "is_generic",
    "is_nested",
    "is_ordered",
    "is_substruct",
    "kind",
    "len",
    "lookup_field",
    "max",
    "members",
    "methods",
    "min",
    "name",
    "names",
    "nan",
    "param_struct",
    "params",
    "parent",
    "qname",
    "returns",
    "size",
    "tags",
    "typeid",
    "values",
];

/// `Type.member` or a member of one: a member reference, which takes only
/// the members of its type; reflection properties need `$reflect`.
fn is_member_path(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::TypeAccess { .. } => true,
        ExprKind::Field { base, .. } => is_member_path(base),
        _ => false,
    }
}

/// True for a name the lexer reads as a constant: upper case, digits, and `_`.
pub(crate) fn is_const_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
        && (name.bytes()).all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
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
