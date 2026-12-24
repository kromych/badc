//! Core compile-time constant expression evaluation (`Sema::eval_const_expr`).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{
    ConstControl, ConstVal, coerce_const_val, decode_const_val, encode_enum_tag_or_niche,
    eval_int_binop, mask_int,
};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::HirReloc;
use crate::rust::sema::Sema;
use crate::rust::types::*;

mod calls;
mod paths;

impl Sema {
    pub(crate) fn is_const_layout_known(&self, tid: TypeId) -> bool {
        self.is_const_layout_known_depth(tid, 0)
    }

    fn is_const_layout_known_depth(&self, tid: TypeId, depth: usize) -> bool {
        if self.layouts_resolved || depth > 16 {
            return true;
        }
        match self.types.get(tid) {
            TypeKind::Struct(s) => {
                (self.resolved_layouts.contains(&tid) || self.mono_type_origin.contains_key(&tid))
                    && s.fields
                        .iter()
                        .all(|f| self.is_const_layout_known_depth(f.ty, depth + 1))
            }
            TypeKind::Union(u) => {
                (self.resolved_layouts.contains(&tid) || self.mono_type_origin.contains_key(&tid))
                    && u.fields
                        .iter()
                        .all(|f| self.is_const_layout_known_depth(f.ty, depth + 1))
            }
            TypeKind::Enum(e) => {
                (self.resolved_layouts.contains(&tid) || self.mono_type_origin.contains_key(&tid))
                    && e.variants.iter().all(|v| {
                        v.fields
                            .iter()
                            .all(|f| self.is_const_layout_known_depth(f.ty, depth + 1))
                    })
            }
            TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => {
                self.is_const_layout_known_depth(*elem, depth + 1)
            }
            TypeKind::Tuple(t) => t
                .elems
                .iter()
                .all(|&e| self.is_const_layout_known_depth(e, depth + 1)),
            _ => true,
        }
    }

    fn is_untyped_int_const_expr(&self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::IntLit { suffix: None, .. } => true,
            ExprKind::Unary { expr: inner, .. } => self.is_untyped_int_const_expr(inner),
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinOpKind::Shl | BinOpKind::Shr => self.is_untyped_int_const_expr(lhs),
                BinOpKind::Add
                | BinOpKind::Sub
                | BinOpKind::Mul
                | BinOpKind::Div
                | BinOpKind::Rem
                | BinOpKind::BitAnd
                | BinOpKind::BitOr
                | BinOpKind::BitXor => {
                    self.is_untyped_int_const_expr(lhs) && self.is_untyped_int_const_expr(rhs)
                }
                _ => false,
            },
            _ => false,
        }
    }

    pub(crate) fn eval_const_expr(
        &mut self,
        expr: &Expr,
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<(ConstVal, TypeId), RustError> {
        self.const_eval_depth += 1;
        let res = self.eval_const_expr_inner(expr, expected_ty, mod_id, self_ty);
        self.const_eval_depth -= 1;
        res
    }

    fn eval_const_expr_inner(
        &mut self,
        expr: &Expr,
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<(ConstVal, TypeId), RustError> {
        match &expr.kind {
            ExprKind::IntLit { value, suffix } => {
                let value = value.get();
                let ty = match suffix {
                    Some(s) => self.int_suffix_to_type(*s),
                    None => expected_ty.filter(|&t| self.types.is_int(t)).unwrap_or({
                        if value > i64::MAX as u128 {
                            TY_U128
                        } else if value > u32::MAX as u128 {
                            TY_I64
                        } else if value > i32::MAX as u128 {
                            TY_U32
                        } else {
                            TY_I32
                        }
                    }),
                };
                Ok((ConstVal::Int(value as i128), ty))
            }
            ExprKind::FloatLit(__fl) => {
                let FloatLitExpr { value, suffix, raw } = __fl.as_ref();
                let ty = match suffix {
                    Some(crate::rust::token::FloatSuffix::F32) => TY_F32,
                    Some(crate::rust::token::FloatSuffix::F64) => TY_F64,
                    None => expected_ty
                        .filter(|&t| self.types.is_float(t))
                        .unwrap_or(TY_F64),
                };
                let fval = if ty == TY_F32 && !raw.is_empty() {
                    raw.parse::<f32>().map(f64::from).unwrap_or(*value)
                } else {
                    *value
                };
                Ok((ConstVal::Float(fval), ty))
            }
            ExprKind::BoolLit(b) => Ok((ConstVal::Bool(*b), TY_BOOL)),
            ExprKind::CharLit(c) => Ok((ConstVal::Char(*c as u32), TY_CHAR)),
            ExprKind::ByteLit(b) => Ok((ConstVal::Int(i128::from(*b)), TY_U8)),
            ExprKind::StrLit(s) => Ok((ConstVal::Str(s.clone()), TY_STR_REF)),
            ExprKind::ByteStrLit(b) => {
                let arr_ty = self.types.intern_array(TY_U8, b.len() as u64);
                let ref_ty = self.types.intern_ref(false, arr_ty);
                if let Some(exp) = expected_ty
                    && self.types.is_fat_ptr(exp)
                {
                    return Ok((ConstVal::Bytes(b.clone()), exp));
                }
                Ok((ConstVal::Bytes(b.clone()), ref_ty))
            }
            ExprKind::CStrLit(b) => {
                let bytes = [b.as_slice(), &[0]].concat();
                Ok((ConstVal::Bytes(bytes), self.c_str_ref_ty(expr.span)?))
            }
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
                self.eval_const_path_expr(
                    expr,
                    segs,
                    parent_ty_args,
                    ty_args,
                    expected_ty,
                    mod_id,
                    self_ty,
                )
            }
            ExprKind::QualifiedPath(__qe) => {
                let QualifiedPathExpr {
                    self_ty: qself,
                    trait_path,
                    trait_args,
                    item,
                    ..
                } = __qe.as_ref();
                self.eval_const_qualified_path_expr(
                    expr,
                    qself,
                    trait_path,
                    trait_args,
                    item,
                    expected_ty,
                    mod_id,
                    self_ty,
                )
            }
            ExprKind::OffsetOf { ty, fields } => {
                if !self.async_layouts_finalized
                    && let Ok(tid) = self.resolve_type(ty, mod_id, self_ty)
                    && self.type_contains_async_future(tid)
                {
                    self.const_eval_touched_async = true;
                }
                let off = self.compute_offset_of(ty, fields, mod_id, self_ty, expr.span)?;
                Ok((ConstVal::Int(off as i128), TY_USIZE))
            }
            ExprKind::Call { callee, args } => {
                self.eval_const_call_expr(expr, callee, args, expected_ty, mod_id, self_ty)
            }
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args: expr_ty_args,
                    args,
                    ..
                } = __mc.as_ref();
                self.eval_const_method_call_expr(
                    expr,
                    receiver,
                    method,
                    expr_ty_args,
                    args,
                    expected_ty,
                    mod_id,
                    self_ty,
                )
            }
            ExprKind::Index { base, index } => {
                let (iv, _) = self.eval_const_expr(index, Some(TY_USIZE), mod_id, self_ty)?;
                let idx = iv.as_i128().unwrap_or(-1);
                if idx < 0 {
                    return Err(RustError::new(
                        Phase::Sema,
                        index.span,
                        "negative index in constant expression",
                    ));
                }
                let idx = idx as usize;
                // Zero-clone fast path when indexing a local, const, or static slice/array directly.
                let borrowed_base: Option<(&ConstVal, TypeId)> =
                    if let ExprKind::Path { segs, args: __pa } = &base.kind
                        && __pa.ty_args().is_empty()
                    {
                        self.resolve_borrowed_const_path(segs, mod_id, self_ty)
                    } else {
                        None
                    };
                if let Some((bv_ref, bty)) = borrowed_base {
                    let inner_ty = match self.types.get(bty) {
                        TypeKind::Ref { inner, .. } => *inner,
                        _ => bty,
                    };
                    match self.types.get(inner_ty) {
                        TypeKind::Slice(et) => {
                            let et = *et;
                            match bv_ref {
                                ConstVal::Bytes(b) if et == TY_U8 => {
                                    if idx >= b.len() {
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            expr.span,
                                            "slice index out of bounds in constant",
                                        ));
                                    }
                                    return Ok((ConstVal::Int(i128::from(b[idx])), TY_U8));
                                }
                                ConstVal::Aggregate { bytes, relocs } if bytes.len() >= 16 => {
                                    let mut lb = [0u8; 8];
                                    lb.copy_from_slice(&bytes[8..16]);
                                    let len = u64::from_le_bytes(lb) as usize;
                                    if let Some(HirReloc::Bytes {
                                        bytes: rb,
                                        addend,
                                        sub_relocs,
                                        ..
                                    }) = relocs.first()
                                    {
                                        let esz = self.types.size_of(et) as usize;
                                        let base_off = (*addend).max(0) as usize;
                                        let elem_off = base_off + idx * esz;
                                        if idx >= len || elem_off + esz > rb.len() {
                                            return Err(RustError::new(
                                                Phase::Sema,
                                                expr.span,
                                                "slice index out of bounds in constant",
                                            ));
                                        }
                                        let v = decode_const_val(
                                            &self.types,
                                            et,
                                            elem_off,
                                            rb,
                                            sub_relocs,
                                        );
                                        return Ok((v, et));
                                    }
                                }
                                _ => {}
                            }
                        }
                        TypeKind::Array { elem, len }
                            if !matches!(
                                self.types.get(bty),
                                TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                            ) =>
                        {
                            let elem = *elem;
                            let len = *len as usize;
                            match bv_ref {
                                ConstVal::Bytes(b) if elem == TY_U8 => {
                                    if idx >= b.len() {
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            expr.span,
                                            "array index out of bounds in constant",
                                        ));
                                    }
                                    return Ok((ConstVal::Int(i128::from(b[idx])), TY_U8));
                                }
                                ConstVal::Aggregate { bytes, relocs } => {
                                    let esz = self.types.size_of(elem) as usize;
                                    if idx >= len || (idx + 1) * esz > bytes.len() {
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            expr.span,
                                            "array index out of bounds in constant",
                                        ));
                                    }
                                    let v = decode_const_val(
                                        &self.types,
                                        elem,
                                        idx * esz,
                                        bytes,
                                        relocs,
                                    );
                                    return Ok((v, elem));
                                }
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                }
                let (bv, bty) = self.eval_const_expr(base, None, mod_id, self_ty)?;
                let inner_ty = match self.types.get(bty).clone() {
                    TypeKind::Ref { inner, .. } => inner,
                    _ => bty,
                };
                match self.types.get(inner_ty).clone() {
                    TypeKind::Slice(et) => match &bv {
                        ConstVal::Bytes(b) if et == TY_U8 => {
                            if idx >= b.len() {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "slice index out of bounds in constant",
                                ));
                            }
                            Ok((ConstVal::Int(i128::from(b[idx])), TY_U8))
                        }
                        ConstVal::Aggregate { bytes, relocs } if bytes.len() >= 16 => {
                            let mut lb = [0u8; 8];
                            lb.copy_from_slice(&bytes[8..16]);
                            let len = u64::from_le_bytes(lb) as usize;
                            let esz = self.types.size_of(et) as usize;
                            match relocs.first() {
                                Some(HirReloc::Bytes {
                                    bytes: rb,
                                    addend,
                                    sub_relocs,
                                    ..
                                }) => {
                                    let base_off = (*addend).max(0) as usize;
                                    let elem_off = base_off + idx * esz;
                                    if idx >= len || elem_off + esz > rb.len() {
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            expr.span,
                                            "slice index out of bounds in constant",
                                        ));
                                    }
                                    let val =
                                        decode_const_val(&self.types, et, elem_off, rb, sub_relocs);
                                    Ok((val, et))
                                }
                                Some(HirReloc::Global {
                                    target: global,
                                    addend,
                                    ..
                                }) => {
                                    let Some(sv) = self.static_vals.get(global).cloned() else {
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            expr.span,
                                            "cannot index uninitialized static slice in constant",
                                        ));
                                    };
                                    let Some(g) = self.globals.get(global.0 as usize) else {
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            expr.span,
                                            "cannot index unknown static slice in constant",
                                        ));
                                    };
                                    let sz = self.types.size_of(g.ty) as usize;
                                    let mut buf = vec![0u8; sz.max(1)];
                                    let mut sub_relocs = Vec::new();
                                    sv.encode(&self.types, g.ty, 0, &mut buf, &mut sub_relocs);
                                    let base_off = (*addend).max(0) as usize;
                                    let elem_off = base_off + idx * esz;
                                    if idx >= len || elem_off + esz > buf.len() {
                                        return Err(RustError::new(
                                            Phase::Sema,
                                            expr.span,
                                            "slice index out of bounds in constant",
                                        ));
                                    }
                                    let val = decode_const_val(
                                        &self.types,
                                        et,
                                        elem_off,
                                        &buf,
                                        &sub_relocs,
                                    );
                                    Ok((val, et))
                                }
                                _ => Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "cannot index empty slice in constant",
                                )),
                            }
                        }
                        ConstVal::LocalRef { frame, name, .. } => {
                            let Some((lv, lty)) = self
                                .const_env
                                .get(*frame)
                                .and_then(|f| f.get(name))
                                .cloned()
                            else {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "cannot index missing local slice in constant",
                                ));
                            };
                            let linner = self.types.deref_inner(lty).unwrap_or(lty);
                            if let TypeKind::Array { elem, len } = self.types.get(linner).clone()
                                && let ConstVal::Aggregate { bytes, relocs } = lv
                            {
                                let esz = self.types.size_of(elem) as usize;
                                if idx >= len as usize || (idx + 1) * esz > bytes.len() {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        expr.span,
                                        "slice index out of bounds in constant",
                                    ));
                                }
                                let val =
                                    decode_const_val(&self.types, elem, idx * esz, &bytes, &relocs);
                                return Ok((val, elem));
                            }
                            if let ConstVal::Bytes(b) = lv
                                && et == TY_U8
                            {
                                if idx >= b.len() {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        expr.span,
                                        "slice index out of bounds in constant",
                                    ));
                                }
                                return Ok((ConstVal::Int(i128::from(b[idx])), TY_U8));
                            }
                            Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "cannot index non-slice value in constant",
                            ))
                        }
                        _ => Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "cannot index non-slice value in constant",
                        )),
                    },
                    TypeKind::Array { elem, len } => {
                        if let ConstVal::Bytes(b) = &bv
                            && elem == TY_U8
                        {
                            if idx >= b.len() {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "array index out of bounds in constant",
                                ));
                            }
                            return Ok((ConstVal::Int(i128::from(b[idx])), TY_U8));
                        }
                        let deref_bv = if matches!(
                            self.types.get(bty),
                            TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                        ) {
                            self.deref_const_val(&bv, bty)
                        } else {
                            bv.clone()
                        };
                        match deref_bv {
                            ConstVal::Aggregate { bytes, relocs } => {
                                let esz = self.types.size_of(elem) as usize;
                                if idx >= len as usize || (idx + 1) * esz > bytes.len() {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        expr.span,
                                        "array index out of bounds in constant",
                                    ));
                                }
                                let val =
                                    decode_const_val(&self.types, elem, idx * esz, &bytes, &relocs);
                                Ok((val, elem))
                            }
                            _ => Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "cannot index scalar in constant",
                            )),
                        }
                    }
                    _ => Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "cannot index non-array/slice type in constant",
                    )),
                }
            }
            ExprKind::Field { base, field } => {
                if let Some(res) =
                    self.try_eval_const_field_borrowed(base, field, mod_id, self_ty, expr.span)?
                {
                    return Ok(res);
                }
                let (mut bv, mut bty) = self.eval_const_expr(base, None, mod_id, self_ty)?;
                while let TypeKind::Ref { mutable, inner } = self.types.get(bty).clone() {
                    if self.types.is_fat_ptr(bty) {
                        if let TypeKind::Struct(st) = self.types.get(inner).clone() {
                            let fname = match field {
                                FieldName::Named(n) => n.clone(),
                                FieldName::Index(i) => format!("{i}"),
                            };
                            if let Some(fi) = st.fields.iter().find(|f| f.name == fname)
                                && fi.offset == 0
                                && matches!(
                                    self.types.get(fi.ty),
                                    TypeKind::Slice(_) | TypeKind::Str
                                )
                            {
                                return Ok((bv, self.types.intern_ref(mutable, fi.ty)));
                            }
                        }
                        break;
                    }
                    bv = self.deref_const_val(&bv, bty);
                    bty = inner;
                }
                let target_ty = bty;
                let (off, fty) = match self.types.get(target_ty) {
                    TypeKind::Struct(st) => {
                        let fname = match field {
                            FieldName::Named(n) => n.clone(),
                            FieldName::Index(i) => format!("{i}"),
                        };
                        let fi = st.fields.iter().find(|f| f.name == fname).ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                expr.span,
                                format!("unknown field `{fname}` in constant"),
                            )
                        })?;
                        (fi.offset as usize, fi.ty)
                    }
                    TypeKind::Union(ut) => {
                        let FieldName::Named(n) = field else {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "union fields must be accessed by name",
                            ));
                        };
                        let fi = ut.fields.iter().find(|f| f.name == *n).ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                expr.span,
                                format!("unknown union field `{n}` in constant"),
                            )
                        })?;
                        (0usize, fi.ty)
                    }
                    TypeKind::Tuple(tt) => {
                        let FieldName::Index(i) = field else {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "tuple field must be an integer index",
                            ));
                        };
                        let idx = *i as usize;
                        if idx >= tt.elems.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "tuple index out of bounds in constant",
                            ));
                        }
                        (tt.offsets[idx] as usize, tt.elems[idx])
                    }
                    _ => {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "field access on non-aggregate in constant",
                        ));
                    }
                };
                match bv {
                    ConstVal::Aggregate { bytes, relocs } => {
                        let fv = decode_const_val(&self.types, fty, off, &bytes, &relocs);
                        Ok((fv, fty))
                    }
                    _ => Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "cannot extract field from scalar constant",
                    )),
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                if matches!(
                    op,
                    UnaryOp::AddrOf
                        | UnaryOp::AddrOfMut
                        | UnaryOp::RawAddrOfConst
                        | UnaryOp::RawAddrOfMut
                ) {
                    let is_mut = matches!(op, UnaryOp::AddrOfMut | UnaryOp::RawAddrOfMut);
                    let is_raw = matches!(op, UnaryOp::RawAddrOfConst | UnaryOp::RawAddrOfMut);
                    // Reborrow `&*ptr` / `&mut *ptr` preserves thin and fat pointers directly.
                    if let ExprKind::Unary {
                        op: UnaryOp::Deref,
                        expr: ptr_inner,
                    } = &inner.kind
                    {
                        let (pv, pty) = self.eval_const_expr(ptr_inner, None, mod_id, self_ty)?;
                        if let Some(pointee) = self.types.deref_inner(pty) {
                            let rty = if is_raw {
                                self.types.intern_ptr(is_mut, pointee)
                            } else {
                                self.types.intern_ref(is_mut, pointee)
                            };
                            return Ok((pv, rty));
                        }
                    }
                    if let ExprKind::Path { segs, .. } = &inner.kind
                        && segs.len() == 1
                        && let Some((fidx, vty)) = self
                            .const_env
                            .iter()
                            .enumerate()
                            .rev()
                            .find_map(|(fi, frame)| frame.get(&segs[0]).map(|(_, t)| (fi, *t)))
                    {
                        let rty = self.types.intern_ref(is_mut, vty);
                        return Ok((
                            ConstVal::LocalRef {
                                frame: fidx,
                                name: segs[0].clone(),
                                mutable: is_mut,
                            },
                            rty,
                        ));
                    }
                    if let ExprKind::Path { segs, .. } = &inner.kind
                        && let Some((gid, gty)) = self.resolve_static_path(segs, mod_id)
                    {
                        if let Some(exp) = expected_ty
                            && let Some(dyn_ty) = self.types.deref_inner(exp)
                            && matches!(self.types.get(dyn_ty), TypeKind::DynTrait(_))
                            && !self.types.is_unsized(gty)
                        {
                            let vtable = self.get_or_create_vtable(gty, dyn_ty, expr.span)?;
                            return Ok((
                                ConstVal::Aggregate {
                                    bytes: vec![0u8; 16],
                                    relocs: vec![
                                        HirReloc::Global {
                                            offset: 0,
                                            target: gid,
                                            addend: 0,
                                        },
                                        HirReloc::Vtable {
                                            offset: 8,
                                            target: vtable,
                                        },
                                    ],
                                },
                                exp,
                            ));
                        }
                        if let Some(exp) = expected_ty
                            && self.types.is_fat_ptr(exp)
                            && let TypeKind::Array { len, .. } = self.types.get(gty).clone()
                        {
                            let mut fat_bytes = vec![0u8; 16];
                            fat_bytes[8..16].copy_from_slice(&len.to_le_bytes());
                            return Ok((
                                ConstVal::Aggregate {
                                    bytes: fat_bytes,
                                    relocs: vec![HirReloc::Global {
                                        offset: 0,
                                        target: gid,
                                        addend: 0,
                                    }],
                                },
                                exp,
                            ));
                        }
                        let rty = if is_raw {
                            self.types.intern_ptr(is_mut, gty)
                        } else {
                            self.types.intern_ref(is_mut, gty)
                        };
                        return Ok((ConstVal::GlobalRef(gid), rty));
                    }
                    // Zero-copy `&slice[i]` fast path: share the underlying
                    // immutable backing `Rc` with an adjusted addend instead of
                    // decoding and re-encoding the element on every iteration.
                    if !is_mut
                        && expected_ty.is_none_or(|et| !self.types.is_fat_ptr(et))
                        && let ExprKind::Index {
                            base: idx_base,
                            index: idx_expr,
                        } = &inner.kind
                        && let ExprKind::Path { segs, args: __pa } = &idx_base.kind
                        && __pa.ty_args().is_empty()
                    {
                        let (iv, _) =
                            self.eval_const_expr(idx_expr, Some(TY_USIZE), mod_id, self_ty)?;
                        let idx_i = iv.as_i128().unwrap_or(-1);
                        if idx_i < 0 {
                            return Err(RustError::new(
                                Phase::Sema,
                                idx_expr.span,
                                "negative index in constant expression",
                            ));
                        }
                        let idx = idx_i as usize;
                        if let Some((bv_ref, bty)) =
                            self.resolve_borrowed_const_path(segs, mod_id, self_ty)
                        {
                            let inner_ty = match self.types.get(bty) {
                                TypeKind::Ref { inner, .. } => *inner,
                                _ => bty,
                            };
                            if let TypeKind::Slice(et) = self.types.get(inner_ty)
                                && let et = *et
                                && let ConstVal::Aggregate { bytes, relocs } = bv_ref
                                && bytes.len() >= 16
                                && let Some(HirReloc::Bytes {
                                    bytes: rb,
                                    align,
                                    addend,
                                    mutable: false,
                                    sub_relocs,
                                    ..
                                }) = relocs.first()
                            {
                                let mut lb = [0u8; 8];
                                lb.copy_from_slice(&bytes[8..16]);
                                let len = u64::from_le_bytes(lb) as usize;
                                let esz = self.types.size_of(et) as usize;
                                let base_off = (*addend).max(0) as usize;
                                let elem_off = base_off + idx * esz;
                                if idx >= len || elem_off + esz > rb.len() {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        inner.span,
                                        "slice index out of bounds in constant",
                                    ));
                                }
                                let rb_shared = Rc::clone(rb);
                                let sub_shared = Rc::clone(sub_relocs);
                                let al = *align;
                                let rty = if is_raw {
                                    self.types.intern_ptr(false, et)
                                } else {
                                    self.types.intern_ref(false, et)
                                };
                                return Ok((
                                    ConstVal::Aggregate {
                                        bytes: vec![0u8; 8],
                                        relocs: vec![HirReloc::Bytes {
                                            offset: 0,
                                            bytes: rb_shared,
                                            align: al,
                                            addend: elem_off as i64,
                                            mutable: false,
                                            sub_relocs: sub_shared,
                                        }],
                                    },
                                    rty,
                                ));
                            }
                        }
                    }
                    let inner_exp = expected_ty.and_then(|et| match self.types.get(et) {
                        TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => Some(*inner),
                        _ => None,
                    });
                    let (cv, ity) = self.eval_const_expr(inner, inner_exp, mod_id, self_ty)?;
                    let cv = self.materialize_const_val(cv, ity);
                    let sz = self.types.size_of(ity) as usize;
                    let mut al = self.types.align_of(ity).max(1) as usize;
                    if let ExprKind::Field { base, field } = &inner.kind
                        && let Ok((_, bty)) = self.eval_const_expr(base, None, mod_id, self_ty)
                    {
                        let bal = self.types.align_of(bty).max(1) as usize;
                        if bal > al
                            && let TypeKind::Struct(st) = self.types.get(bty)
                            && let Some(fi) = match field {
                                FieldName::Named(n) => st.fields.iter().find(|f| f.name == *n),
                                FieldName::Index(i) => st.fields.get(*i as usize),
                            }
                            && (fi.offset as usize).is_multiple_of(bal)
                        {
                            al = bal;
                        }
                    }
                    let mut buf = vec![0u8; sz.max(1)];
                    let mut sub_relocs = Vec::new();
                    cv.encode(&self.types, ity, 0, &mut buf, &mut sub_relocs);
                    if sub_relocs.len() > 16 {
                        sub_relocs.sort_by_key(super::hir_reloc_offset);
                    }
                    let buf = Rc::new(buf);
                    let sub_relocs = Rc::new(sub_relocs);
                    // Unsized `dyn Trait` coercion in const context: `&T` -> `&dyn Trait` (16-byte fat ptr).
                    if let Some(exp) = expected_ty
                        && let Some(dyn_ty) = self.types.deref_inner(exp)
                        && matches!(self.types.get(dyn_ty), TypeKind::DynTrait(_))
                        && !self.types.is_unsized(ity)
                    {
                        let vtable = self.get_or_create_vtable(ity, dyn_ty, expr.span)?;
                        let fat_bytes = vec![0u8; 16];
                        let relocs = vec![
                            HirReloc::Bytes {
                                offset: 0,
                                bytes: buf,
                                align: al,
                                addend: 0,
                                mutable: is_mut,
                                sub_relocs,
                            },
                            HirReloc::Vtable {
                                offset: 8,
                                target: vtable,
                            },
                        ];
                        return Ok((
                            ConstVal::Aggregate {
                                bytes: fat_bytes,
                                relocs,
                            },
                            exp,
                        ));
                    }
                    // Unsized slice or custom-DST struct coercion in const context:
                    // `&[T; N]` -> `&[T]` or `&AlignAs<[u8; N], u32>` -> `&AlignAs<[u8], u32>`.
                    let unsized_tail_len = if expected_ty.is_some_and(|e| self.types.is_fat_ptr(e))
                    {
                        let mut cur = ity;
                        let mut found_len = None;
                        for _ in 0..8 {
                            match self.types.get(cur) {
                                TypeKind::Array { len, .. } => {
                                    found_len = Some(*len);
                                    break;
                                }
                                TypeKind::Struct(st) => {
                                    if let Some(lf) = st.fields.last() {
                                        cur = lf.ty;
                                        continue;
                                    }
                                    break;
                                }
                                _ => break,
                            }
                        }
                        found_len
                    } else {
                        None
                    };
                    if let Some(exp) = expected_ty
                        && let Some(len) = unsized_tail_len
                    {
                        let mut fat_bytes = vec![0u8; 16];
                        fat_bytes[8..16].copy_from_slice(&len.to_le_bytes());
                        let relocs = vec![HirReloc::Bytes {
                            offset: 0,
                            bytes: buf,
                            align: al,
                            addend: 0,
                            mutable: is_mut,
                            sub_relocs,
                        }];
                        return Ok((
                            ConstVal::Aggregate {
                                bytes: fat_bytes,
                                relocs,
                            },
                            exp,
                        ));
                    }
                    let rty = if is_raw {
                        self.types.intern_ptr(is_mut, ity)
                    } else {
                        self.types.intern_ref(is_mut, ity)
                    };
                    let ptr_bytes = vec![0u8; 8];
                    let relocs = vec![HirReloc::Bytes {
                        offset: 0,
                        bytes: buf,
                        align: al,
                        addend: 0,
                        mutable: is_mut,
                        sub_relocs,
                    }];
                    return Ok((
                        ConstVal::Aggregate {
                            bytes: ptr_bytes,
                            relocs,
                        },
                        rty,
                    ));
                }
                if *op == UnaryOp::Deref {
                    let (cv, ty) = self.eval_const_expr(inner, None, mod_id, self_ty)?;
                    if let Some(pointee) = self.types.deref_inner(ty) {
                        if !self.is_const_layout_known(pointee) {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "type layout not yet resolved",
                            ));
                        }
                        return Ok((self.deref_const_val(&cv, ty), pointee));
                    }
                    // `&self` / `&mut self` and match-ergonomics ref bindings in `const fn`
                    // are stored by value in the const-eval frame.
                    return Ok((cv, ty));
                }
                let (cv, ty) = self.eval_const_expr(inner, expected_ty, mod_id, self_ty)?;
                match (op, cv) {
                    (UnaryOp::Neg, ConstVal::Int(v)) => Ok((ConstVal::Int(v.wrapping_neg()), ty)),
                    (UnaryOp::Neg, ConstVal::Float(f)) => Ok((ConstVal::Float(-f), ty)),
                    (UnaryOp::Not, ConstVal::Bool(b)) => Ok((ConstVal::Bool(!b), TY_BOOL)),
                    (UnaryOp::Not, ConstVal::Int(v)) => {
                        let masked = mask_int(&self.types, ty, !v);
                        Ok((ConstVal::Int(masked), ty))
                    }
                    _ => Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "invalid unary operator in constant expression",
                    )),
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let is_cmp = matches!(
                    op,
                    BinOpKind::Eq
                        | BinOpKind::Ne
                        | BinOpKind::Lt
                        | BinOpKind::Le
                        | BinOpKind::Gt
                        | BinOpKind::Ge
                );
                let exp = if is_cmp || matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
                    None
                } else {
                    expected_ty
                };
                let (lv, lty) = self.eval_const_expr(lhs, exp, mod_id, self_ty)?;
                // Short-circuit `&&` and `||` before evaluating `rhs`!
                if matches!(op, BinOpKind::LogAnd)
                    && let ConstVal::Bool(false) = lv
                {
                    return Ok((ConstVal::Bool(false), TY_BOOL));
                }
                if matches!(op, BinOpKind::LogOr)
                    && let ConstVal::Bool(true) = lv
                {
                    return Ok((ConstVal::Bool(true), TY_BOOL));
                }
                let r_exp = if matches!(op, BinOpKind::Shl | BinOpKind::Shr)
                    || (exp.is_none() && lty == TY_I32 && self.is_untyped_int_const_expr(lhs))
                {
                    None
                } else {
                    Some(lty)
                };
                let (rv, rty) = self.eval_const_expr(rhs, r_exp, mod_id, self_ty)?;
                match (lv, rv) {
                    (ConstVal::Int(a), ConstVal::Int(b)) => {
                        let eff_ty = if *op == BinOpKind::Shl
                            && exp.is_none()
                            && lty == TY_I32
                            && self.is_untyped_int_const_expr(lhs)
                            && a >= 0
                            && (31..128).contains(&b)
                        {
                            TY_U128
                        } else if !matches!(op, BinOpKind::Shl | BinOpKind::Shr)
                            && exp.is_none()
                            && lty == TY_I32
                            && self.is_untyped_int_const_expr(lhs)
                            && rty != TY_I32
                            && self.types.is_int(rty)
                        {
                            rty
                        } else {
                            lty
                        };
                        let signed = self.types.is_signed_int(eff_ty);
                        let res = eval_int_binop(
                            *op,
                            mask_int(&self.types, eff_ty, a),
                            b,
                            signed,
                            &self.types,
                            eff_ty,
                            expr.span,
                        )?;
                        Ok(res)
                    }
                    (ConstVal::Float(a), ConstVal::Float(b)) => {
                        let res = match op {
                            BinOpKind::Add => (ConstVal::Float(a + b), lty),
                            BinOpKind::Sub => (ConstVal::Float(a - b), lty),
                            BinOpKind::Mul => (ConstVal::Float(a * b), lty),
                            BinOpKind::Div => (ConstVal::Float(a / b), lty),
                            BinOpKind::Rem => (ConstVal::Float(a % b), lty),
                            BinOpKind::Eq => (ConstVal::Bool(a == b), TY_BOOL),
                            BinOpKind::Ne => (ConstVal::Bool(a != b), TY_BOOL),
                            BinOpKind::Lt => (ConstVal::Bool(a < b), TY_BOOL),
                            BinOpKind::Le => (ConstVal::Bool(a <= b), TY_BOOL),
                            BinOpKind::Gt => (ConstVal::Bool(a > b), TY_BOOL),
                            BinOpKind::Ge => (ConstVal::Bool(a >= b), TY_BOOL),
                            _ => {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "unsupported float constant operation",
                                ));
                            }
                        };
                        Ok(res)
                    }
                    (ConstVal::Bool(a), ConstVal::Bool(b)) => {
                        let bval = match op {
                            BinOpKind::LogAnd | BinOpKind::BitAnd => a && b,
                            BinOpKind::LogOr | BinOpKind::BitOr => a || b,
                            BinOpKind::BitXor => a ^ b,
                            BinOpKind::Eq => a == b,
                            BinOpKind::Ne => a != b,
                            _ => {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "unsupported bool constant operation",
                                ));
                            }
                        };
                        Ok((ConstVal::Bool(bval), TY_BOOL))
                    }
                    (ConstVal::Char(a), ConstVal::Char(b)) => {
                        let bval = match op {
                            BinOpKind::Eq => a == b,
                            BinOpKind::Ne => a != b,
                            BinOpKind::Lt => a < b,
                            BinOpKind::Le => a <= b,
                            BinOpKind::Gt => a > b,
                            BinOpKind::Ge => a >= b,
                            _ => {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "unsupported char constant operation",
                                ));
                            }
                        };
                        Ok((ConstVal::Bool(bval), TY_BOOL))
                    }
                    _ => Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "type mismatch in constant binary expression",
                    )),
                }
            }
            ExprKind::Cast { expr: inner, ty } => {
                let resolve_fn_ptr_with_hint =
                    |sema: &mut Self, hint: Option<TypeId>| -> Result<Option<TypeId>, RustError> {
                        let TypeExprKind::FnPtr(__fp) = &ty.kind else {
                            return Ok(None);
                        };
                        let FnPtrTypeExpr {
                            params,
                            ret,
                            abi,
                            is_variadic,
                        } = __fp.as_ref();
                        let hint_fp = hint.and_then(|t| match sema.types.get(t) {
                            TypeKind::FnPtr(fp) if fp.params.len() == params.len() => {
                                Some(fp.clone())
                            }
                            _ => None,
                        });
                        let mut ptys = Vec::with_capacity(params.len());
                        for (idx, p) in params.iter().enumerate() {
                            if matches!(p.kind, TypeExprKind::Infer) {
                                if let Some(ht) = hint_fp.as_ref().and_then(|fp| fp.params.get(idx))
                                {
                                    ptys.push(*ht);
                                } else {
                                    return Ok(None);
                                }
                            } else {
                                ptys.push(sema.resolve_type(p, mod_id, self_ty)?);
                            }
                        }
                        let rty = match ret {
                            Some(r) if matches!(r.kind, TypeExprKind::Infer) => {
                                if let Some(fp) = &hint_fp {
                                    fp.ret
                                } else {
                                    return Ok(None);
                                }
                            }
                            Some(r) => sema.resolve_type(r, mod_id, self_ty)?,
                            None => TY_UNIT,
                        };
                        Ok(Some(sema.types.intern_fn_ptr(FnPtrType {
                            params: ptys,
                            ret: rty,
                            is_c_abi: is_c_abi(abi.as_deref()),
                            is_variadic: *is_variadic,
                        })))
                    };
                let pre_target_ty = match &ty.kind {
                    TypeExprKind::Infer => expected_ty,
                    TypeExprKind::FnPtr(_) => resolve_fn_ptr_with_hint(self, expected_ty)?,
                    _ => None,
                };
                let inner_exp = pre_target_ty.filter(|&t| {
                    matches!(self.types.get(t), TypeKind::FnPtr(_))
                        && matches!(inner.kind, ExprKind::Closure { .. } | ExprKind::Path { .. })
                });
                let (cv, src_ty) = self.eval_const_expr(inner, inner_exp, mod_id, self_ty)?;
                let target_ty = if let Some(pt) = pre_target_ty {
                    pt
                } else {
                    match &ty.kind {
                        TypeExprKind::Infer => expected_ty.unwrap_or(src_ty),
                        TypeExprKind::FnPtr(_) => {
                            if let Some(ft) =
                                resolve_fn_ptr_with_hint(self, expected_ty.or(Some(src_ty)))?
                            {
                                ft
                            } else {
                                self.resolve_type(ty, mod_id, self_ty)?
                            }
                        }
                        TypeExprKind::Ptr { mutable, inner: pi }
                            if matches!(pi.kind, TypeExprKind::Infer)
                                || matches!(
                                    &pi.kind,
                                    TypeExprKind::Slice(el)
                                        if matches!(el.kind, TypeExprKind::Infer)
                                ) =>
                        {
                            let pointee = expected_ty
                                .and_then(|t| self.types.deref_inner(t))
                                .or_else(|| self.types.deref_inner(src_ty))
                                .unwrap_or(src_ty);
                            self.types.intern_ptr(*mutable, pointee)
                        }
                        TypeExprKind::Ref { mutable, inner: ri }
                            if matches!(ri.kind, TypeExprKind::Infer)
                                || matches!(
                                    &ri.kind,
                                    TypeExprKind::Slice(el)
                                        if matches!(el.kind, TypeExprKind::Infer)
                                ) =>
                        {
                            let pointee = expected_ty
                                .and_then(|t| self.types.deref_inner(t))
                                .or_else(|| self.types.deref_inner(src_ty))
                                .unwrap_or(src_ty);
                            self.types.intern_ref(*mutable, pointee)
                        }
                        _ => self.resolve_type(ty, mod_id, self_ty)?,
                    }
                };
                let out = match (cv, self.types.get(target_ty)) {
                    (_, TypeKind::Int(_))
                        if matches!(
                            self.types.get(src_ty),
                            TypeKind::Enum(et) if !et.has_payload && et.variants.len() == 1
                        ) =>
                    {
                        let disc = match self.types.get(src_ty) {
                            TypeKind::Enum(et) => et.variants[0].discriminant,
                            _ => unreachable!(),
                        };
                        ConstVal::Int(mask_int(&self.types, target_ty, disc))
                    }
                    (ConstVal::Int(v), TypeKind::Int(_)) => {
                        ConstVal::Int(mask_int(&self.types, target_ty, v))
                    }
                    (ConstVal::Int(v), TypeKind::Float(fk)) => {
                        let f = if self.types.is_signed_int(src_ty) {
                            if *fk == FloatKind::F32 {
                                f64::from(v as f32)
                            } else {
                                v as f64
                            }
                        } else if *fk == FloatKind::F32 {
                            f64::from((v as u128) as f32)
                        } else {
                            (v as u128) as f64
                        };
                        ConstVal::Float(f)
                    }
                    (ConstVal::Int(v), TypeKind::Ptr { .. }) => ConstVal::Int(v),
                    (ConstVal::Int(v), TypeKind::Char) => ConstVal::Char(v as u32),
                    (ConstVal::Float(f), TypeKind::Int(_)) => {
                        let iv = if self.types.is_signed_int(target_ty) {
                            f as i128
                        } else {
                            (f as u128) as i128
                        };
                        ConstVal::Int(mask_int(&self.types, target_ty, iv))
                    }
                    (ConstVal::Float(f), TypeKind::Float(fk)) => {
                        ConstVal::Float(if *fk == FloatKind::F32 {
                            f64::from(f as f32)
                        } else {
                            f
                        })
                    }
                    (ConstVal::Bool(b), TypeKind::Int(_)) => ConstVal::Int(i128::from(b)),
                    (ConstVal::Char(c), TypeKind::Int(_)) => ConstVal::Int(i128::from(c)),
                    (ConstVal::Aggregate { ref bytes, .. }, TypeKind::Int(_))
                        if matches!(self.types.get(src_ty), TypeKind::Enum(_)) =>
                    {
                        let tag_ty = match self.types.get(src_ty) {
                            TypeKind::Enum(et) => et.tag_ty,
                            _ => unreachable!(),
                        };
                        let tsz = (self.types.size_of(tag_ty) as usize).min(bytes.len());
                        let mut raw: u128 = 0;
                        for (i, &b) in bytes.iter().take(tsz).enumerate() {
                            raw |= u128::from(b) << (i * 8);
                        }
                        let disc = if self.types.is_signed_int(tag_ty) && tsz > 0 && tsz < 16 {
                            let shift = 128 - tsz * 8;
                            ((raw as i128) << shift) >> shift
                        } else {
                            raw as i128
                        };
                        ConstVal::Int(mask_int(&self.types, target_ty, disc))
                    }
                    (ConstVal::Bytes(b), TypeKind::Ptr { .. }) => ConstVal::Bytes(b),
                    (other, _) => other,
                };
                Ok((out, target_ty))
            }
            ExprKind::Tuple(elems) => {
                if elems.is_empty() {
                    return Ok((ConstVal::Unit, TY_UNIT));
                }
                let exp_elems: Option<Vec<TypeId>> =
                    expected_ty.and_then(|t| match self.types.get(t) {
                        TypeKind::Tuple(tt) if tt.elems.len() == elems.len() => {
                            Some(tt.elems.clone())
                        }
                        _ => None,
                    });
                let mut vals = Vec::with_capacity(elems.len());
                let mut tys = Vec::with_capacity(elems.len());
                for (i, e) in elems.iter().enumerate() {
                    let et = exp_elems.as_ref().map(|v| v[i]);
                    let (cv, t) = self.eval_const_expr(e, et, mod_id, self_ty)?;
                    let (cv, eff_t) = match et {
                        Some(exp) => coerce_const_val(&self.types, cv, t, exp),
                        None => (cv, t),
                    };
                    vals.push(cv);
                    tys.push(eff_t);
                }
                let tup_ty = self.types.intern_tuple(tys);
                let (size, offsets, etys) = match self.types.get(tup_ty) {
                    TypeKind::Tuple(tt) => (tt.size as usize, tt.offsets.clone(), tt.elems.clone()),
                    _ => (0, Vec::new(), Vec::new()),
                };
                let mut bytes = vec![0u8; size];
                let mut relocs = Vec::new();
                for ((cv, &off), &et) in vals.iter().zip(offsets.iter()).zip(etys.iter()) {
                    let o = off as usize;
                    let esz = self.types.size_of(et) as usize;
                    cv.encode(&self.types, et, o, &mut bytes[o..o + esz], &mut relocs);
                }
                Ok((ConstVal::Aggregate { bytes, relocs }, tup_ty))
            }
            ExprKind::Array(elems) => {
                let exp_elem = expected_ty.and_then(|t| {
                    let inner = self.types.deref_inner(t).unwrap_or(t);
                    match self.types.get(inner) {
                        TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(*elem),
                        _ => None,
                    }
                });
                if elems.is_empty() {
                    let et = exp_elem.unwrap_or(TY_UNIT);
                    let arr_ty = self.types.intern_array(et, 0);
                    return Ok((
                        ConstVal::Aggregate {
                            bytes: Vec::new(),
                            relocs: Vec::new(),
                        },
                        arr_ty,
                    ));
                }
                let (first_v, first_ty) =
                    self.eval_const_expr(&elems[0], exp_elem, mod_id, self_ty)?;
                let (first_v, mut ety) = match exp_elem {
                    Some(exp) => coerce_const_val(&self.types, first_v, first_ty, exp),
                    None => (first_v, first_ty),
                };
                let mut pairs = vec![(first_v, ety)];
                for e in &elems[1..] {
                    let (cv, t) = self.eval_const_expr(e, Some(ety), mod_id, self_ty)?;
                    let (cv, eff_t) = match exp_elem {
                        Some(exp) => coerce_const_val(&self.types, cv, t, exp),
                        None => (cv, t),
                    };
                    if exp_elem.is_none()
                        && ety == TY_I32
                        && matches!(pairs[0].0, ConstVal::Int(_))
                        && eff_t != TY_I32
                        && self.types.is_int(eff_t)
                    {
                        ety = eff_t;
                    }
                    pairs.push((cv, eff_t));
                }
                let arr_ty = self.types.intern_array(ety, pairs.len() as u64);
                let esz = self.types.size_of(ety) as usize;
                let mut bytes = vec![0u8; esz * pairs.len()];
                let mut relocs = Vec::new();
                for (i, (cv, ct)) in pairs.into_iter().enumerate() {
                    let (cv, _) = coerce_const_val(&self.types, cv, ct, ety);
                    let o = i * esz;
                    cv.encode(&self.types, ety, o, &mut bytes[o..o + esz], &mut relocs);
                }
                Ok((ConstVal::Aggregate { bytes, relocs }, arr_ty))
            }
            ExprKind::ArrayRepeat { value, count } => {
                let exp_elem = expected_ty.and_then(|t| match self.types.get(t) {
                    TypeKind::Array { elem, .. } => Some(*elem),
                    _ => None,
                });
                let (cv, raw_ety) = self.eval_const_expr(value, exp_elem, mod_id, self_ty)?;
                let (cv, ety) = match exp_elem {
                    Some(exp) => coerce_const_val(&self.types, cv, raw_ety, exp),
                    None => (cv, raw_ety),
                };
                let len = if matches!(
                    &count.kind,
                    ExprKind::Path { segs, args: __pa } if segs.len() == 1
                        && segs[0] == "_"
                        && __pa.parent_ty_args().is_empty()
                        && __pa.ty_args().is_empty()
                ) && let Some(et) = expected_ty
                    && let TypeKind::Array { len, .. } = *self.types.get(et)
                {
                    len
                } else {
                    let (cnt_v, _) =
                        self.eval_const_expr(count, Some(TY_USIZE), mod_id, self_ty)?;
                    cnt_v.as_i128().unwrap_or(0).max(0) as u64
                };
                let arr_ty = self.types.intern_array(ety, len);
                let esz = self.types.size_of(ety) as usize;
                if esz == 0 {
                    return Ok((
                        ConstVal::Aggregate {
                            bytes: Vec::new(),
                            relocs: Vec::new(),
                        },
                        arr_ty,
                    ));
                }
                let total = esz.saturating_mul(len as usize);
                let mut bytes = vec![0u8; total];
                let mut relocs = Vec::new();
                for i in 0..(len as usize) {
                    let o = i * esz;
                    cv.encode(&self.types, ety, o, &mut bytes[o..o + esz], &mut relocs);
                }
                Ok((ConstVal::Aggregate { bytes, relocs }, arr_ty))
            }
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path,
                    ty_args,
                    fields,
                    base,
                } = __sl.as_ref();
                // Prefer an enum variant struct literal when it matches `expected_ty` or is
                // directly imported in `mod_id` (shadowing a parent-module struct of the same name).
                if let Some((enum_ty, v_idx)) =
                    self.resolve_enum_variant_path(path, mod_id, self_ty)
                    && (expected_ty == Some(enum_ty)
                        || (path.len() == 1
                            && self.modules[mod_id].enum_variants.contains_key(&path[0])
                            && !self.modules[mod_id].types.contains_key(&path[0])))
                {
                    if !self.is_const_layout_known(enum_ty) {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    let e = match self.types.get(enum_ty).clone() {
                        TypeKind::Enum(e) => e,
                        _ => unreachable!(),
                    };
                    let vfields = e.variants[v_idx].fields.clone();
                    let payload_off = e.payload_offset;
                    let mut bytes = vec![0u8; e.size as usize];
                    let mut relocs = Vec::new();
                    encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
                    for (fname, fexpr) in fields {
                        let Some(fi) = vfields.iter().find(|f| f.name == *fname) else {
                            return Err(RustError::new(
                                Phase::Sema,
                                fexpr.span,
                                format!("unknown variant field `{fname}`"),
                            ));
                        };
                        let (cv, cv_ty) =
                            self.eval_const_expr(fexpr, Some(fi.ty), mod_id, self_ty)?;
                        let (cv, _) = self.coerce_const_unsized(cv, cv_ty, fi.ty, fexpr.span)?;
                        let off = (payload_off + fi.offset) as usize;
                        let fsz = self.types.size_of(fi.ty) as usize;
                        cv.encode(
                            &self.types,
                            fi.ty,
                            off,
                            &mut bytes[off..off + fsz],
                            &mut relocs,
                        );
                    }
                    return Ok((ConstVal::Aggregate { bytes, relocs }, enum_ty));
                }
                let resolved_ty = self.resolve_type_path(path, mod_id, self_ty).or_else(|| {
                    let gid = self.resolve_generic_type_path(path, mod_id)?;
                    if let Some(exp) = expected_ty
                        && !self.types.is_unsized(exp)
                        && self
                            .mono_type_origin
                            .get(&exp)
                            .is_some_and(|(og, _)| *og == gid)
                    {
                        return Some(exp);
                    }
                    if let Some(st) = self_ty
                        && self
                            .mono_type_origin
                            .get(&st)
                            .is_some_and(|(og, _)| *og == gid)
                    {
                        return Some(st);
                    }
                    None
                });
                if let Some(union_ty) = resolved_ty
                    && let TypeKind::Union(u) = self.types.get(union_ty).clone()
                {
                    let mut bytes = vec![0u8; u.size as usize];
                    let mut relocs = Vec::new();
                    for (fname, fexpr) in fields {
                        let Some(fi) = u.fields.iter().find(|f| f.name == *fname) else {
                            return Err(RustError::new(
                                Phase::Sema,
                                fexpr.span,
                                format!("unknown field `{fname}` on union `{}`", u.name),
                            ));
                        };
                        let (cv, _) = self.eval_const_expr(fexpr, Some(fi.ty), mod_id, self_ty)?;
                        let fsz = self.types.size_of(fi.ty) as usize;
                        cv.encode(&self.types, fi.ty, 0, &mut bytes[..fsz], &mut relocs);
                    }
                    return Ok((ConstVal::Aggregate { bytes, relocs }, union_ty));
                }
                if let Some(struct_ty) = resolved_ty
                    && let TypeKind::Struct(s) = self.types.get(struct_ty).clone()
                {
                    if !self.layouts_resolved && !self.resolved_layouts.contains(&struct_ty) {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    let mut bytes = vec![0u8; s.size as usize];
                    let mut relocs = Vec::new();
                    if let Some(rest_expr) = base {
                        let (rcv, _) =
                            self.eval_const_expr(rest_expr, Some(struct_ty), mod_id, self_ty)?;
                        rcv.encode(&self.types, struct_ty, 0, &mut bytes, &mut relocs);
                    }
                    for (fname, fexpr) in fields {
                        let Some(fi) = s.fields.iter().find(|f| f.name == *fname) else {
                            return Err(RustError::new(
                                Phase::Sema,
                                fexpr.span,
                                format!("unknown field `{fname}` on `{}`", s.name),
                            ));
                        };
                        let (cv, cv_ty) =
                            self.eval_const_expr(fexpr, Some(fi.ty), mod_id, self_ty)?;
                        let (cv, _) = self.coerce_const_unsized(cv, cv_ty, fi.ty, fexpr.span)?;
                        let off = fi.offset as usize;
                        let fsz = self.types.size_of(fi.ty) as usize;
                        if off + fsz > bytes.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                fexpr.span,
                                "type layout not yet resolved",
                            ));
                        }
                        if base.is_some() {
                            relocs.retain(|r| {
                                let roff = match r {
                                    HirReloc::Global { offset, .. }
                                    | HirReloc::Bytes { offset, .. }
                                    | HirReloc::Fn { offset, .. }
                                    | HirReloc::ExternFn { offset, .. }
                                    | HirReloc::Vtable { offset, .. } => *offset,
                                };
                                !(roff >= off && roff < off + fsz)
                            });
                            bytes[off..off + fsz].fill(0);
                        }
                        cv.encode(
                            &self.types,
                            fi.ty,
                            off,
                            &mut bytes[off..off + fsz],
                            &mut relocs,
                        );
                    }
                    if base.is_none() {
                        for fi in &s.fields {
                            if fields.iter().any(|(fn_, _)| fn_ == &fi.name) {
                                continue;
                            }
                            if let Some((def_expr, def_mod)) = self
                                .field_defaults
                                .get(&(struct_ty, 0, fi.name.clone()))
                                .cloned()
                            {
                                let (cv, cv_ty) = self.eval_const_expr(
                                    &def_expr,
                                    Some(fi.ty),
                                    def_mod,
                                    Some(struct_ty),
                                )?;
                                let (cv, _) =
                                    self.coerce_const_unsized(cv, cv_ty, fi.ty, def_expr.span)?;
                                let off = fi.offset as usize;
                                let fsz = self.types.size_of(fi.ty) as usize;
                                if off + fsz <= bytes.len() {
                                    cv.encode(
                                        &self.types,
                                        fi.ty,
                                        off,
                                        &mut bytes[off..off + fsz],
                                        &mut relocs,
                                    );
                                }
                            }
                        }
                    }
                    return Ok((ConstVal::Aggregate { bytes, relocs }, struct_ty));
                }
                // Generic named struct or union literal with inferred type params.
                if let Some(gid) = self.resolve_generic_type_path(path, mod_id)
                    && let Some((generics, nfs)) =
                        match self.generic_types[gid.0 as usize].kind.clone() {
                            crate::rust::sema::generics::GenericTypeKind::Struct(sdecl) => {
                                if let StructKind::Named(nfs) = sdecl.kind {
                                    Some((sdecl.generics, nfs))
                                } else {
                                    None
                                }
                            }
                            crate::rust::sema::generics::GenericTypeKind::Union(udecl) => {
                                Some((udecl.generics, udecl.fields))
                            }
                            _ => None,
                        }
                {
                    let gmod = self.generic_types[gid.0 as usize].mod_id;
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    if let Some(exp) = expected_ty
                        && let Some((og, emargs)) = self.mono_type_origin.get(&exp).cloned()
                        && og == gid
                    {
                        for (gp, ma) in generics.iter().zip(emargs.iter()) {
                            match (gp, ma) {
                                (
                                    GenericParam::Type(__tp),
                                    crate::rust::sema::generics::MonoArg::Type(t),
                                ) if let TypeGenericParam { name, .. } = __tp.as_ref()
                                    && !self.types.is_unsized(*t) =>
                                {
                                    inf_types.insert(name.clone(), *t);
                                }
                                (
                                    GenericParam::Const(__cp),
                                    crate::rust::sema::generics::MonoArg::Const(v),
                                ) => {
                                    let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                                    if let Ok(cty) = self.resolve_type(ty, gmod, None) {
                                        inf_consts.insert(name.clone(), (*v, cty));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    let mut eval_fields = Vec::with_capacity(fields.len());
                    for (fname, fexpr) in fields {
                        let fexp = nfs.iter().find(|f| f.name == *fname).and_then(|nf| {
                            let partial = crate::rust::sema::generics::SubstEnv {
                                types: inf_types.clone(),
                                consts: inf_consts.clone(),
                                ..Default::default()
                            };
                            self.push_subst(partial);
                            let r = self.resolve_type(&nf.ty, gmod, None).ok();
                            self.pop_subst();
                            r.filter(|&t| !self.types.is_unsized(t))
                        });
                        let (fv, fty) = self.eval_const_expr(fexpr, fexp, mod_id, self_ty)?;
                        if let Some(nf) = nfs.iter().find(|f| f.name == *fname) {
                            self.unify_type_expr(
                                &nf.ty,
                                fty,
                                &generics,
                                &mut inf_types,
                                &mut inf_consts,
                                gmod,
                                None,
                            );
                        }
                        eval_fields.push((fname.clone(), fv));
                    }
                    let mut mono_args = Vec::with_capacity(generics.len());
                    let mut ok = true;
                    for gp in &generics {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                if let Some(&t) = inf_types.get(name) {
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(t));
                                } else {
                                    ok = false;
                                }
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, .. } = __cp.as_ref();
                                if let Some(&(v, _)) = inf_consts.get(name) {
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Const(v));
                                } else {
                                    ok = false;
                                }
                            }
                        }
                    }
                    if ok
                        && let Ok(agg_ty) =
                            self.instantiate_generic_type_mono(gid, mono_args, expr.span)
                    {
                        match self.types.get(agg_ty).clone() {
                            TypeKind::Struct(s) => {
                                let mut bytes = vec![0u8; s.size as usize];
                                let mut relocs = Vec::new();
                                if let Some(rest_expr) = base {
                                    let (rcv, _) = self.eval_const_expr(
                                        rest_expr,
                                        Some(agg_ty),
                                        mod_id,
                                        self_ty,
                                    )?;
                                    rcv.encode(&self.types, agg_ty, 0, &mut bytes, &mut relocs);
                                }
                                for (fname, fv) in eval_fields {
                                    if let Some(fi) = s.fields.iter().find(|f| f.name == fname) {
                                        let off = fi.offset as usize;
                                        let fsz = self.types.size_of(fi.ty) as usize;
                                        if base.is_some() {
                                            relocs.retain(|r| {
                                                let roff = match r {
                                                    HirReloc::Global { offset, .. }
                                                    | HirReloc::Bytes { offset, .. }
                                                    | HirReloc::Fn { offset, .. }
                                                    | HirReloc::ExternFn { offset, .. }
                                                    | HirReloc::Vtable { offset, .. } => *offset,
                                                };
                                                !(roff >= off && roff < off + fsz)
                                            });
                                            bytes[off..off + fsz].fill(0);
                                        }
                                        fv.encode(
                                            &self.types,
                                            fi.ty,
                                            off,
                                            &mut bytes[off..off + fsz],
                                            &mut relocs,
                                        );
                                    }
                                }
                                return Ok((ConstVal::Aggregate { bytes, relocs }, agg_ty));
                            }
                            TypeKind::Union(u) => {
                                let mut bytes = vec![0u8; u.size as usize];
                                let mut relocs = Vec::new();
                                for (fname, fv) in eval_fields {
                                    if let Some(fi) = u.fields.iter().find(|f| f.name == fname) {
                                        let fsz = self.types.size_of(fi.ty) as usize;
                                        if fsz <= bytes.len() {
                                            fv.encode(
                                                &self.types,
                                                fi.ty,
                                                0,
                                                &mut bytes[..fsz],
                                                &mut relocs,
                                            );
                                        }
                                    }
                                }
                                return Ok((ConstVal::Aggregate { bytes, relocs }, agg_ty));
                            }
                            _ => {}
                        }
                    }
                }
                let enum_variant_match = self
                    .resolve_enum_variant_path(path, mod_id, self_ty)
                    .or_else(|| {
                        let (egid, v_idx) = self.resolve_generic_enum_variant_path(path, mod_id)?;
                        let ety = expected_ty
                            .filter(|exp| {
                                self.mono_type_origin
                                    .get(exp)
                                    .is_some_and(|(og, _)| *og == egid)
                            })
                            .or_else(|| {
                                self.instantiate_generic_type(
                                    egid, ty_args, mod_id, self_ty, expr.span,
                                )
                                .ok()
                            })?;
                        Some((ety, v_idx))
                    });
                if let Some((enum_ty, v_idx)) = enum_variant_match {
                    if !self.is_const_layout_known(enum_ty) {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    let e = match self.types.get(enum_ty).clone() {
                        TypeKind::Enum(e) => e,
                        _ => unreachable!(),
                    };
                    let vfields = e.variants[v_idx].fields.clone();
                    let payload_off = e.payload_offset;
                    let mut bytes = vec![0u8; e.size as usize];
                    let mut relocs = Vec::new();
                    encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
                    for (fname, fexpr) in fields {
                        let Some(fi) = vfields.iter().find(|f| f.name == *fname) else {
                            return Err(RustError::new(
                                Phase::Sema,
                                fexpr.span,
                                format!("unknown variant field `{fname}`"),
                            ));
                        };
                        let (cv, cv_ty) =
                            self.eval_const_expr(fexpr, Some(fi.ty), mod_id, self_ty)?;
                        let (cv, _) = self.coerce_const_unsized(cv, cv_ty, fi.ty, fexpr.span)?;
                        let off = (payload_off + fi.offset) as usize;
                        let fsz = self.types.size_of(fi.ty) as usize;
                        cv.encode(
                            &self.types,
                            fi.ty,
                            off,
                            &mut bytes[off..off + fsz],
                            &mut relocs,
                        );
                    }
                    return Ok((ConstVal::Aggregate { bytes, relocs }, enum_ty));
                }
                Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    format!(
                        "unknown struct or variant `{}` in constant",
                        path.join("::")
                    ),
                ))
            }
            ExprKind::Block { .. }
            | ExprKind::ConstBlock(_)
            | ExprKind::If { .. }
            | ExprKind::IfLet(_)
            | ExprKind::Match { .. }
            | ExprKind::Loop { .. }
            | ExprKind::While(_)
            | ExprKind::WhileLet(_) => {
                let mut steps = 0usize;
                let pushed = self.const_env.is_empty();
                if pushed {
                    self.const_env.push(BTreeMap::new());
                }
                let res = self.eval_const_stmt_expr(expr, expected_ty, mod_id, self_ty, &mut steps);
                let out = match res {
                    Ok(
                        ConstControl::Value(v, t)
                        | ConstControl::Return(v, t)
                        | ConstControl::Break(_, v, t),
                    ) => {
                        let mat = if pushed {
                            self.materialize_const_val(v, t)
                        } else {
                            v
                        };
                        Ok((mat, t))
                    }
                    Ok(ConstControl::Continue(_)) => Ok((ConstVal::Unit, TY_UNIT)),
                    Err(e) => Err(e),
                };
                if pushed {
                    self.pop_const_frame();
                }
                out
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let Some(core_mod) = self.core_mod_id else {
                    return Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "range constant requires core library",
                    ));
                };
                let Some(&ops_mod) = self.modules[core_mod].submodules.get("ops") else {
                    return Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "missing `core::ops` for range constant",
                    ));
                };
                let exp_idx = expected_ty.and_then(|et| {
                    self.mono_type_origin.get(&et).and_then(|(_, args)| {
                        args.first().and_then(|a| match a {
                            crate::rust::sema::generics::MonoArg::Type(t) => Some(*t),
                            _ => None,
                        })
                    })
                });
                match (start.as_deref(), end.as_deref(), *inclusive) {
                    (None, None, false) => {
                        let rf_ty =
                            *self.modules[ops_mod]
                                .types
                                .get("RangeFull")
                                .ok_or_else(|| {
                                    RustError::new(Phase::Sema, expr.span, "missing RangeFull")
                                })?;
                        Ok((
                            ConstVal::Aggregate {
                                bytes: Vec::new(),
                                relocs: Vec::new(),
                            },
                            rf_ty,
                        ))
                    }
                    (Some(s), Some(e), inc) => {
                        let (sv, sty) = self.eval_const_expr(s, exp_idx, mod_id, self_ty)?;
                        let (ev, _) = self.eval_const_expr(e, Some(sty), mod_id, self_ty)?;
                        let gname = if inc { "RangeInclusive" } else { "Range" };
                        let gid =
                            *self.modules[ops_mod]
                                .generic_types
                                .get(gname)
                                .ok_or_else(|| {
                                    RustError::new(Phase::Sema, expr.span, "missing Range type")
                                })?;
                        let rty = self.instantiate_generic_type_mono(
                            gid,
                            vec![crate::rust::sema::generics::MonoArg::Type(sty)],
                            expr.span,
                        )?;
                        let TypeKind::Struct(st) = self.types.get(rty).clone() else {
                            unreachable!();
                        };
                        let mut bytes = vec![0u8; st.size as usize];
                        let mut relocs = Vec::new();
                        let ssz = self.types.size_of(sty) as usize;
                        let o0 = st.fields[0].offset as usize;
                        let o1 = st.fields[1].offset as usize;
                        sv.encode(&self.types, sty, o0, &mut bytes[o0..o0 + ssz], &mut relocs);
                        ev.encode(&self.types, sty, o1, &mut bytes[o1..o1 + ssz], &mut relocs);
                        Ok((ConstVal::Aggregate { bytes, relocs }, rty))
                    }
                    (Some(s), None, false) => {
                        let (sv, sty) = self.eval_const_expr(s, exp_idx, mod_id, self_ty)?;
                        let gid = *self.modules[ops_mod]
                            .generic_types
                            .get("RangeFrom")
                            .ok_or_else(|| {
                                RustError::new(Phase::Sema, expr.span, "missing RangeFrom")
                            })?;
                        let rty = self.instantiate_generic_type_mono(
                            gid,
                            vec![crate::rust::sema::generics::MonoArg::Type(sty)],
                            expr.span,
                        )?;
                        let TypeKind::Struct(st) = self.types.get(rty).clone() else {
                            unreachable!();
                        };
                        let mut bytes = vec![0u8; st.size as usize];
                        let mut relocs = Vec::new();
                        let ssz = self.types.size_of(sty) as usize;
                        sv.encode(&self.types, sty, 0, &mut bytes[..ssz], &mut relocs);
                        Ok((ConstVal::Aggregate { bytes, relocs }, rty))
                    }
                    (None, Some(e), inc) => {
                        let (ev, ety) = self.eval_const_expr(e, exp_idx, mod_id, self_ty)?;
                        let gname = if inc { "RangeToInclusive" } else { "RangeTo" };
                        let gid =
                            *self.modules[ops_mod]
                                .generic_types
                                .get(gname)
                                .ok_or_else(|| {
                                    RustError::new(Phase::Sema, expr.span, "missing RangeTo")
                                })?;
                        let rty = self.instantiate_generic_type_mono(
                            gid,
                            vec![crate::rust::sema::generics::MonoArg::Type(ety)],
                            expr.span,
                        )?;
                        let TypeKind::Struct(st) = self.types.get(rty).clone() else {
                            unreachable!();
                        };
                        let mut bytes = vec![0u8; st.size as usize];
                        let mut relocs = Vec::new();
                        let ssz = self.types.size_of(ety) as usize;
                        ev.encode(&self.types, ety, 0, &mut bytes[..ssz], &mut relocs);
                        Ok((ConstVal::Aggregate { bytes, relocs }, rty))
                    }
                    _ => Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "invalid range expression in constant",
                    )),
                }
            }
            ExprKind::Let { pat, scrutinee } => {
                let (sv, sty) = self.eval_const_expr(scrutinee, None, mod_id, self_ty)?;
                let mut bindings: Vec<(String, ConstVal, TypeId)> = Vec::new();
                let matched =
                    self.match_const_pat(pat, &sv, sty, mod_id, self_ty, &mut bindings)?;
                if matched && let Some(frame) = self.const_env.last_mut() {
                    for (n, v, t) in bindings {
                        frame.insert(n, (v, t));
                    }
                }
                Ok((ConstVal::Bool(matched), TY_BOOL))
            }
            ExprKind::Closure {
                params: cparams,
                body: cbody,
                ..
            } => {
                let target_fn = expected_ty.and_then(|exp| match self.types.get(exp).clone() {
                    TypeKind::FnPtr(fp) if fp.params.len() == cparams.len() => {
                        Some((exp, fp.params, fp.ret, fp.is_c_abi))
                    }
                    TypeKind::DynTrait(dt) => dt.fn_sig.and_then(|(params, ret)| {
                        if params.len() == cparams.len() {
                            let fn_ty = self.types.intern_fn_ptr(FnPtrType {
                                params: params.clone(),
                                ret,
                                is_c_abi: false,
                                is_variadic: false,
                            });
                            Some((fn_ty, params, ret, false))
                        } else {
                            None
                        }
                    }),
                    _ => None,
                });
                if let Some((fn_ty, params, ret, is_c_abi)) = target_fn {
                    let fid = crate::rust::hir::FnId(self.fn_sigs.len() as u32);
                    let name = format!("__const_closure_{}", fid.0);
                    let link_name = if self.modules[mod_id].path_prefix.is_empty() {
                        format!("__rs_{name}")
                    } else {
                        format!(
                            "__rs_{}_{name}",
                            self.modules[mod_id].path_prefix.replace("::", "_")
                        )
                    };
                    self.fn_sigs.push(crate::rust::sema::FnSig {
                        name: name.clone(),
                        link_name,
                        is_exported: false,
                        is_c_abi,
                        is_inline: false,
                        is_always_inline: false,
                        is_noinline: false,
                        is_cold: false,
                        self_param: None,
                        params,
                        ret,
                        rpit_sig: None,
                        is_rpit: false,
                        needs_rpit_body: false,
                    });
                    let fn_params: Vec<FnParam> = cparams
                        .iter()
                        .map(|cp| FnParam::Typed {
                            pat: cp.pat.clone(),
                            ty: TypeExpr {
                                kind: TypeExprKind::Infer,
                                span: cp.span,
                            },
                            span: cp.span,
                        })
                        .collect();
                    let body_block = Block {
                        stmts: Vec::new(),
                        tail: Some(cbody.clone()),
                        items: None,
                        span: cbody.span,
                    };
                    let decl = FnDecl {
                        name,
                        generics: Vec::new(),
                        where_assoc_bounds: Vec::new(),
                        where_trait_bounds: Vec::new(),
                        is_unsafe: false,
                        is_const: false,
                        abi: None,
                        params: fn_params.into(),
                        is_variadic: false,
                        ret: None,
                        body: Some(alloc::rc::Rc::new(body_block)),
                        span: expr.span,
                    };
                    self.mono_worklist.push_back(crate::rust::sema::PendingFn {
                        mod_id,
                        file: crate::rust::FileId(0),
                        origin_file: None,
                        self_ty,
                        impl_trait_id: None,
                        fn_id: fid,
                        decl,
                        subst: self.subst_stack.last().cloned(),
                        enclosing_generics: Vec::new(),
                        instance: None,
                    });
                    return Ok((ConstVal::FnRef(fid), fn_ty));
                }
                Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    "closure requires `fn(...)` pointer type in constant context",
                ))
            }
            ExprKind::Panic(__pe) => {
                let PanicExpr { fmt, args } = __pe.as_ref();
                let mut msg = String::from(fmt.as_deref().unwrap_or(""));
                if !args.is_empty() && msg.contains("{}") {
                    for a in args {
                        let rendered = match self.eval_const_expr(a, None, mod_id, self_ty) {
                            Ok((ConstVal::Str(s), _)) => s,
                            Ok((ConstVal::Int(n), _)) => alloc::format!("{n}"),
                            Ok((ConstVal::Bool(b), _)) => alloc::format!("{b}"),
                            Ok((ConstVal::Char(c), _)) => {
                                alloc::format!("{}", char::from_u32(c).unwrap_or('?'))
                            }
                            _ => String::from("{}"),
                        };
                        if let Some(pos) = msg.find("{}") {
                            msg.replace_range(pos..pos + 2, &rendered);
                        }
                    }
                }
                Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    alloc::format!("const panic: {msg}"),
                ))
            }
            _ => Err(RustError::new(
                Phase::Sema,
                expr.span,
                "expression is not a compile-time constant",
            )),
        }
    }

    /// Coerce a constant reference/pointer from concrete `&T` / `&[T; N]` to fat `&dyn Trait` / `&[T]`.
    pub(super) fn coerce_const_unsized(
        &mut self,
        cv: ConstVal,
        src_ty: TypeId,
        dst_ty: TypeId,
        span: crate::rust::span::Span,
    ) -> Result<(ConstVal, TypeId), RustError> {
        if src_ty == dst_ty {
            return Ok((cv, src_ty));
        }
        let (Some(src_in), Some(dst_in)) = (
            self.types.deref_inner(src_ty),
            self.types.deref_inner(dst_ty),
        ) else {
            return Ok((cv, src_ty));
        };
        if matches!(self.types.get(dst_in), TypeKind::DynTrait(_)) && !self.types.is_unsized(src_in)
        {
            let vtable = self.get_or_create_vtable(src_in, dst_in, span)?;
            let mat = self.materialize_const_val(cv, src_ty);
            let mut bytes = vec![0u8; 16];
            let mut relocs = Vec::new();
            mat.encode(&self.types, src_ty, 0, &mut bytes[0..8], &mut relocs);
            relocs.push(HirReloc::Vtable {
                offset: 8,
                target: vtable,
            });
            return Ok((ConstVal::Aggregate { bytes, relocs }, dst_ty));
        }
        if matches!(self.types.get(dst_in), TypeKind::Slice(_))
            && let TypeKind::Array { len, .. } = self.types.get(src_in).clone()
        {
            let mat = self.materialize_const_val(cv, src_ty);
            let mut bytes = vec![0u8; 16];
            let mut relocs = Vec::new();
            mat.encode(&self.types, src_ty, 0, &mut bytes[0..8], &mut relocs);
            bytes[8..16].copy_from_slice(&len.to_le_bytes());
            return Ok((ConstVal::Aggregate { bytes, relocs }, dst_ty));
        }
        Ok((cv, src_ty))
    }
}
