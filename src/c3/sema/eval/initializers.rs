//! Constant object images, backing storage, and designated initializers.

use alloc::vec::Vec;

use super::{
    Analyzer, ConstVal, DesignatedPlace, Expr, ExprKind, FieldInit, TypeId, TypeKind, UnaryOp,
    UnionPick, pack_const_bitfield,
};

impl Analyzer {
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
            ExprKind::Binary { .. } | ExprKind::Unary { .. }
                if matches!(self.types.get(ut).kind, TypeKind::Enum(_)) =>
            {
                self.checked_const(expr, Some(ty)).map(|(_, cv)| cv)
            }
            ExprKind::Ternary { .. } | ExprKind::CtTernary { .. } => {
                self.checked_const(expr, Some(ty)).map(|(_, cv)| cv)
            }
            ExprKind::TypedInit { elems, .. } | ExprKind::InitList(elems) => {
                if let TypeKind::Slice(elem_ty) = self.types.get(ut).kind {
                    if elems.iter().any(|el| el.is_splat) {
                        return self.checked_const(expr, Some(ty)).map(|(_, cv)| cv);
                    }
                    let len_u64 = self.infer_init_elems_len(elems)?;
                    if len_u64 > 65_536 {
                        return None;
                    }
                    let len = len_u64 as usize;
                    let mut items = alloc::vec![self.ct_zero_elem(elem_ty); len];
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
        if !self.require_layout(root_ty) {
            return Vec::new();
        }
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
                                crate::c3::sema::validate_types::parse_vector_init_swizzle(name)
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

    pub(crate) fn eval_const_slice_bounds(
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
}

fn const_val_to_u128(cv: &ConstVal) -> Option<u128> {
    match cv {
        ConstVal::Int(n) => Some(*n as u128),
        ConstVal::Uint(n) => Some(*n),
        ConstVal::Bool(b) => Some(u128::from(*b)),
        _ => None,
    }
}
