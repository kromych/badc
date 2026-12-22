//! Function-call and method-call constant expression evaluation.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::super::{ConstVal, decode_const_val, encode_enum_tag_or_niche, mask_int};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::HirReloc;
use crate::rust::sema::Sema;
use crate::rust::types::*;

impl Sema {
    pub(super) fn eval_const_call_expr(
        &mut self,
        expr: &Expr,
        callee: &Expr,
        args: &[Expr],
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<(ConstVal, TypeId), RustError> {
        // Handle `<[T]>::len(slice_or_arr_ref)` and `<T>::const_fn(args)` in const expressions.
        if let ExprKind::QualifiedPath(__qe) = &callee.kind
            && let QualifiedPathExpr {
                self_ty: qself,
                trait_path: None,
                item,
                ty_args: q_ty_args,
                ..
            } = __qe.as_ref()
            && let Ok(qt) = self.resolve_type(qself, mod_id, self_ty)
        {
            if item == "len" && args.len() == 1 && matches!(self.types.get(qt), TypeKind::Slice(_))
            {
                let (av, aty) = self.eval_const_expr(&args[0], None, mod_id, self_ty)?;
                let inner = self.types.deref_inner(aty).unwrap_or(aty);
                if let TypeKind::Array { len, .. } = self.types.get(inner) {
                    return Ok((ConstVal::Int(*len as i128), TY_USIZE));
                }
                if let ConstVal::Aggregate { bytes, .. } = &av
                    && bytes.len() >= 16
                {
                    let len = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
                    return Ok((ConstVal::Int(len as i128), TY_USIZE));
                }
            }
            if let Some(fid) = self.get_inherent_method(qt, item)
                && let Some((_, _, fdecl)) = self.const_fns.get(&fid).cloned()
            {
                let takes_self = matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }));
                if takes_self && !args.is_empty() {
                    let (rv, rty) = self.eval_const_expr(&args[0], Some(qt), mod_id, self_ty)?;
                    return self.eval_const_fn_call(
                        fid,
                        Some((rv, rty)),
                        &args[1..],
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                }
                return self.eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
            }
            if let Some((impl_idx, imp_subst, fdecl, _, imp_mod, _)) =
                self.find_generic_impl_method(qt, item)
                && fdecl.is_const
            {
                let takes_self = matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }));
                if takes_self && !args.is_empty() {
                    let (rv, rty) = self.eval_const_expr(&args[0], Some(qt), mod_id, self_ty)?;
                    return self.eval_const_fn_decl(
                        imp_mod,
                        Some(qt),
                        &fdecl,
                        Some(imp_subst),
                        Some((rv, rty)),
                        &args[1..],
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                }
                let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
                return self.eval_generic_const_method_call(
                    &impl_generics,
                    imp_subst,
                    qt,
                    imp_mod,
                    &fdecl,
                    q_ty_args,
                    args,
                    expected_ty,
                    mod_id,
                    self_ty,
                    expr.span,
                );
            }
        }
        // Handle `core::any::TypeId::of::<T>()` in const context using the
        // exact same `TypeId(u32)` encoding as runtime `TypeId::of::<T>()`.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && segs[segs.len() - 2] == "TypeId"
            && segs.last().map(String::as_str) == Some("of")
            && __pa.ty_args().len() == 1
            && args.is_empty()
            && let Some(type_id_ty) = self.resolve_type_path(
                &[
                    String::new(),
                    String::from("core"),
                    String::from("any"),
                    String::from("TypeId"),
                ],
                mod_id,
                None,
            )
        {
            let ty_args = __pa.ty_args();
            let tid = self.eval_generic_type_arg(&ty_args[0], mod_id, self_ty, expr.span)?;
            return Ok((
                ConstVal::Aggregate {
                    bytes: u64::from(tid.0).to_le_bytes().to_vec(),
                    relocs: Vec::new(),
                },
                type_id_ty,
            ));
        }
        // Handle `size_of::<T>()`, `align_of::<T>()`, `needs_drop::<T>()`, `variant_count::<T>()`.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && let Some(last) = segs.last()
            && (last == "size_of"
                || last == "align_of"
                || last == "needs_drop"
                || last == "variant_count")
            && __pa.ty_args().len() == 1
            && args.is_empty()
        {
            let ty_args = __pa.ty_args();
            let tid = self.eval_generic_type_arg(&ty_args[0], mod_id, self_ty, expr.span)?;
            if !self.is_const_layout_known(tid) {
                return Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    "type layout not yet resolved in preliminary const evaluation",
                ));
            }
            if last == "needs_drop" {
                return Ok((ConstVal::Bool(self.type_needs_drop(tid)), TY_BOOL));
            }
            if last == "variant_count" {
                let count = match self.types.get(tid) {
                    TypeKind::Enum(e) => e.variants.len() as i128,
                    _ => 0,
                };
                return Ok((ConstVal::Int(count), TY_USIZE));
            }
            if !self.async_layouts_finalized && self.type_contains_async_future(tid) {
                self.const_eval_touched_async = true;
            }
            let val = if last == "size_of" {
                self.types.size_of(tid)
            } else {
                self.types.align_of(tid)
            };
            return Ok((ConstVal::Int(val as i128), TY_USIZE));
        }
        // Handle `size_of_val(val)` and `align_of_val(val)` in const context.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && let Some(last) = segs.last()
            && (last == "size_of_val" || last == "align_of_val")
            && __pa.ty_args().len() <= 1
            && args.len() == 1
        {
            let (val, arg_ty) = self.eval_const_expr(&args[0], None, mod_id, self_ty)?;
            let pointee = self.types.deref_inner(arg_ty).unwrap_or(arg_ty);
            if !self.async_layouts_finalized && self.type_contains_async_future(pointee) {
                self.const_eval_touched_async = true;
            }
            let result = if last == "align_of_val" {
                match self.types.get(pointee) {
                    TypeKind::Str => 1,
                    TypeKind::Slice(elem) => self.types.align_of(*elem).max(1),
                    _ => {
                        if !self.is_const_layout_known(pointee) {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "type layout not yet resolved in preliminary const evaluation",
                            ));
                        }
                        self.types.align_of(pointee)
                    }
                }
            } else {
                match self.types.get(pointee).clone() {
                    TypeKind::Str => match &val {
                        ConstVal::Str(s) => s.len() as u64,
                        ConstVal::Bytes(b) => b.len() as u64,
                        ConstVal::Aggregate { bytes, .. } if bytes.len() >= 16 => {
                            u64::from_le_bytes(bytes[8..16].try_into().unwrap())
                        }
                        _ => 0,
                    },
                    TypeKind::Slice(elem) => {
                        let esz = self.types.size_of(elem);
                        match &val {
                            ConstVal::Bytes(b) => b.len() as u64,
                            ConstVal::Aggregate { bytes, .. } if bytes.len() >= 16 => {
                                u64::from_le_bytes(bytes[8..16].try_into().unwrap()) * esz
                            }
                            _ => 0,
                        }
                    }
                    _ => {
                        if !self.is_const_layout_known(pointee) {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "type layout not yet resolved in preliminary const evaluation",
                            ));
                        }
                        self.types.size_of(pointee)
                    }
                }
            };
            return Ok((ConstVal::Int(result as i128), TY_USIZE));
        }
        // Handle `core::num::NonZero::new(n)` / `NonZeroU*::new(n)` in const context.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.len() >= 2
            && segs.last().map(String::as_str) == Some("new")
            && matches!(
                segs[segs.len() - 2].as_str(),
                "NonZero"
                    | "NonZeroU8"
                    | "NonZeroU16"
                    | "NonZeroU32"
                    | "NonZeroU64"
                    | "NonZeroU128"
                    | "NonZeroUsize"
                    | "NonZeroI8"
                    | "NonZeroI16"
                    | "NonZeroI32"
                    | "NonZeroI64"
                    | "NonZeroI128"
                    | "NonZeroIsize"
            )
            && args.len() == 1
        {
            let parent_ty_args = __pa.parent_ty_args();
            let alias_inner_hint = match segs[segs.len() - 2].as_str() {
                "NonZeroU8" => Some(TY_U8),
                "NonZeroU16" => Some(TY_U16),
                "NonZeroU32" => Some(TY_U32),
                "NonZeroU64" => Some(TY_U64),
                "NonZeroU128" => Some(TY_U128),
                "NonZeroUsize" => Some(TY_USIZE),
                "NonZeroI8" => Some(TY_I8),
                "NonZeroI16" => Some(TY_I16),
                "NonZeroI32" => Some(TY_I32),
                "NonZeroI64" => Some(TY_I64),
                "NonZeroI128" => Some(TY_I128),
                "NonZeroIsize" => Some(TY_ISIZE),
                _ => None,
            };
            let inner_hint = if let Some(ah) = alias_inner_hint {
                Some(ah)
            } else if let Some(ga) = parent_ty_args.first() {
                self.eval_generic_type_arg(ga, mod_id, self_ty, expr.span)
                    .ok()
            } else {
                expected_ty.and_then(|et| {
                    let TypeKind::Enum(en) = self.types.get(et) else {
                        return None;
                    };
                    let some_ty = en
                        .variants
                        .iter()
                        .find(|v| v.name == "Some" && v.fields.len() == 1)?
                        .fields[0]
                        .ty;
                    let TypeKind::Struct(st) = self.types.get(some_ty) else {
                        return None;
                    };
                    st.fields.first().map(|f| f.ty)
                })
            };
            let (cv, arg_ty) = self.eval_const_expr(&args[0], inner_hint, mod_id, self_ty)?;
            if let Some(iv) = cv.as_i128() {
                let opt_ty_opt = expected_ty
                    .filter(|&et| matches!(self.types.get(et), TypeKind::Enum(_)))
                    .or_else(|| {
                        let nz_gid = self.resolve_generic_type_path(
                            &[
                                String::from("core"),
                                String::from("num"),
                                String::from("NonZero"),
                            ],
                            mod_id,
                        )?;
                        let nz_ty = self
                            .instantiate_generic_type_mono(
                                nz_gid,
                                vec![crate::rust::sema::MonoArg::Type(arg_ty)],
                                expr.span,
                            )
                            .ok()?;
                        let opt_gid = self.core_option_gid()?;
                        self.instantiate_generic_type_mono(
                            opt_gid,
                            vec![crate::rust::sema::MonoArg::Type(nz_ty)],
                            expr.span,
                        )
                        .ok()
                    });
                if let Some(opt_ty) = opt_ty_opt
                    && let TypeKind::Enum(en) = self.types.get(opt_ty).clone()
                {
                    let sz = self.types.size_of(opt_ty) as usize;
                    let mut bytes = vec![0u8; sz];
                    let mut relocs = Vec::new();
                    if iv == 0 {
                        if let Some(none_idx) = en
                            .variants
                            .iter()
                            .position(|v| v.name == "None" && v.fields.is_empty())
                        {
                            super::super::encode_enum_tag_or_niche(
                                &self.types,
                                &en,
                                none_idx,
                                0,
                                &mut bytes,
                                &mut relocs,
                            );
                            return Ok((ConstVal::Aggregate { bytes, relocs }, opt_ty));
                        }
                    } else if let Some(some_idx) = en
                        .variants
                        .iter()
                        .position(|v| v.name == "Some" && v.fields.len() == 1)
                    {
                        let f = &en.variants[some_idx].fields[0];
                        let foff = f.offset as usize;
                        let fsz = self.types.size_of(f.ty) as usize;
                        super::super::encode_enum_tag_or_niche(
                            &self.types,
                            &en,
                            some_idx,
                            0,
                            &mut bytes,
                            &mut relocs,
                        );
                        if foff + fsz <= bytes.len() {
                            ConstVal::Int(iv).encode(
                                &self.types,
                                arg_ty,
                                foff,
                                &mut bytes[foff..foff + fsz],
                                &mut relocs,
                            );
                        }
                        return Ok((ConstVal::Aggregate { bytes, relocs }, opt_ty));
                    }
                }
            }
        }
        // Handle `core::hint::black_box` in const context.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.last().is_some_and(|s| s == "black_box")
            && args.len() == 1
        {
            let ty_args = __pa.ty_args();
            let hint = if let Some(ga) = ty_args.first()
                && !matches!(
                    ga,
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Infer,
                        ..
                    })
                ) {
                Some(self.eval_generic_type_arg(ga, mod_id, self_ty, expr.span)?)
            } else {
                expected_ty
            };
            return self.eval_const_expr(&args[0], hint, mod_id, self_ty);
        }
        // Handle `core::mem::transmute` in const context.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs.last().is_some_and(|s| s == "transmute")
            && args.len() == 1
        {
            let ty_args = __pa.ty_args();
            let is_infer = |ga: &GenericArg| {
                matches!(
                    ga,
                    GenericArg::Type(TypeExpr {
                        kind: TypeExprKind::Infer,
                        ..
                    })
                )
            };
            let (src_hint, dst_ty) = match ty_args.len() {
                2 => (
                    if is_infer(&ty_args[0]) {
                        None
                    } else {
                        Some(self.eval_generic_type_arg(&ty_args[0], mod_id, self_ty, expr.span)?)
                    },
                    if is_infer(&ty_args[1]) {
                        expected_ty
                    } else {
                        Some(self.eval_generic_type_arg(&ty_args[1], mod_id, self_ty, expr.span)?)
                    },
                ),
                0 => (None, expected_ty),
                _ => (None, None),
            };
            if let Some(dst) = dst_ty {
                let (cv, src_ty) = self.eval_const_expr(&args[0], src_hint, mod_id, self_ty)?;
                let cv = self.materialize_const_val(cv, src_ty);
                let sz = self.types.size_of(src_ty).max(self.types.size_of(dst)) as usize;
                if sz == 0 {
                    return Ok((ConstVal::Unit, dst));
                }
                let mut buf = vec![0u8; sz];
                let mut relocs = Vec::new();
                cv.encode(&self.types, src_ty, 0, &mut buf, &mut relocs);
                let out = decode_const_val(&self.types, dst, 0, &buf, &relocs);
                return Ok((out, dst));
            }
        }
        // Handle `core::mem::zeroed::<T>()` / `conjure_zst::<T>()` in const context.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && segs
                .last()
                .is_some_and(|s| s == "zeroed" || s == "conjure_zst")
            && args.is_empty()
        {
            let ty_args = __pa.ty_args();
            let tid = if ty_args.len() == 1 {
                self.eval_generic_type_arg(&ty_args[0], mod_id, self_ty, expr.span)?
            } else if let Some(exp) = expected_ty {
                exp
            } else {
                TY_UNIT
            };
            let sz = self.types.size_of(tid) as usize;
            let bytes = vec![0u8; sz];
            let out = decode_const_val(&self.types, tid, 0, &bytes, &[]);
            return Ok((out, tid));
        }
        // Handle `core::ptr::null::<T>()` / `null_mut::<T>()`.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind
            && let Some(last) = segs.last()
            && (last == "null" || last == "null_mut")
            && args.is_empty()
        {
            let ty_args = __pa.ty_args();
            let inner = if ty_args.len() == 1 {
                self.eval_generic_type_arg(&ty_args[0], mod_id, self_ty, expr.span)?
            } else {
                expected_ty
                    .and_then(|e| self.types.deref_inner(e))
                    .unwrap_or(TY_U8)
            };
            let ptr_ty = self.types.intern_ptr(last == "null_mut", inner);
            return Ok((ConstVal::Int(0), ptr_ty));
        }
        // Handle `core::slice::from_raw_parts(_mut)` and `core::ptr::slice_from_raw_parts(_mut)`.
        if let ExprKind::Path { segs, .. } = &callee.kind
            && let Some(last) = segs.last()
            && matches!(
                last.as_str(),
                "from_raw_parts"
                    | "from_raw_parts_mut"
                    | "slice_from_raw_parts"
                    | "slice_from_raw_parts_mut"
            )
            && args.len() == 2
        {
            let (pv, pty) = self.eval_const_expr(&args[0], None, mod_id, self_ty)?;
            let (lv, _) = self.eval_const_expr(&args[1], Some(TY_USIZE), mod_id, self_ty)?;
            let len = lv.as_i128().unwrap_or(0) as u64;
            let elem_ty = self.types.deref_inner(pty).unwrap_or(TY_U8);
            let slice_ty = self.types.intern_slice(elem_ty);
            let is_mut = last.ends_with("_mut");
            let is_raw = last.starts_with("slice_");
            let out_ty = if is_raw {
                self.types.intern_ptr(is_mut, slice_ty)
            } else {
                self.types.intern_ref(is_mut, slice_ty)
            };
            let pv = self.materialize_const_val(pv, pty);
            let al = self.types.align_of(elem_ty).max(1) as usize;
            let mut fat_bytes = vec![0u8; 16];
            fat_bytes[8..16].copy_from_slice(&len.to_le_bytes());
            let mut relocs = Vec::new();
            match pv {
                ConstVal::Bytes(b) | ConstVal::CStr(b) => {
                    relocs.push(HirReloc::Bytes {
                        offset: 0,
                        bytes: Rc::new(b),
                        align: al,
                        addend: 0,
                        mutable: is_mut,
                        sub_relocs: Rc::new(Vec::new()),
                    });
                }
                ConstVal::Str(s) => {
                    relocs.push(HirReloc::Bytes {
                        offset: 0,
                        bytes: Rc::new(s.into_bytes()),
                        align: al,
                        addend: 0,
                        mutable: is_mut,
                        sub_relocs: Rc::new(Vec::new()),
                    });
                }
                ConstVal::GlobalRef(gid) => {
                    relocs.push(HirReloc::Global {
                        offset: 0,
                        target: gid,
                        addend: 0,
                    });
                }
                ConstVal::Int(addr) => {
                    fat_bytes[..8].copy_from_slice(&(addr as u64).to_le_bytes());
                }
                ConstVal::Aggregate {
                    bytes: pb,
                    relocs: pr,
                } => {
                    let n = pb.len().min(8);
                    fat_bytes[..n].copy_from_slice(&pb[..n]);
                    for r in pr {
                        let off = match &r {
                            HirReloc::Global { offset, .. }
                            | HirReloc::Bytes { offset, .. }
                            | HirReloc::Fn { offset, .. }
                            | HirReloc::ExternFn { offset, .. }
                            | HirReloc::Vtable { offset, .. } => *offset,
                        };
                        if off < 8 {
                            relocs.push(r);
                        }
                    }
                }
                _ => {}
            }
            return Ok((
                ConstVal::Aggregate {
                    bytes: fat_bytes,
                    relocs,
                },
                out_ty,
            ));
        }
        // Handle tuple struct / tuple enum variant constant constructors.
        if let ExprKind::Path { segs, args: __pa } = &callee.kind {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
            let _ = parent_ty_args;
            // `CStr::from_bytes_with_nul_unchecked` / `CStr::from_bytes_with_nul`.
            if args.len() == 1
                && matches!(
                    segs.last().map(String::as_str),
                    Some("from_bytes_with_nul_unchecked" | "from_bytes_with_nul")
                )
                && (segs.len() == 1
                    || segs.get(segs.len().wrapping_sub(2)).map(String::as_str) == Some("CStr"))
            {
                let is_checked = segs.last().map(String::as_str) == Some("from_bytes_with_nul");
                let u8_slice = self.types.intern_slice(TY_U8);
                let u8_sref = self.types.intern_ref(false, u8_slice);
                let (av, aty) = self.eval_const_expr(&args[0], Some(u8_sref), mod_id, self_ty)?;
                let extracted = match &av {
                    ConstVal::Bytes(b) => Some(b.clone()),
                    ConstVal::Str(s) => Some(s.as_bytes().to_vec()),
                    ConstVal::CStr(b) => {
                        let mut v = b.clone();
                        v.push(0);
                        Some(v)
                    }
                    ConstVal::Aggregate { bytes, relocs } => {
                        if self.types.is_fat_ptr(aty) && bytes.len() == 16 {
                            let len = u64::from_le_bytes([
                                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
                                bytes[14], bytes[15],
                            ]) as usize;
                            relocs.iter().find_map(|r| match r {
                                HirReloc::Bytes {
                                    offset: 0,
                                    bytes: rbytes,
                                    addend,
                                    ..
                                } => {
                                    let start = (*addend).max(0) as usize;
                                    let end = start.saturating_add(len).min(rbytes.len());
                                    (start <= end).then(|| rbytes[start..end].to_vec())
                                }
                                _ => None,
                            })
                        } else if matches!(
                            self.types.get(aty),
                            TypeKind::Array { elem, .. } if *elem == TY_U8
                        ) {
                            Some(bytes.clone())
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(mut bytes) = extracted {
                    let cstr_ref_ty = self
                        .core_mod_id
                        .and_then(|cm| self.modules[cm].submodules.get("ffi").copied())
                        .and_then(|fm| self.modules[fm].types.get("CStr").copied())
                        .map(|ct| self.types.intern_ref(false, ct))
                        .unwrap_or_else(|| self.types.intern_ptr(false, TY_I8));
                    if !is_checked {
                        if bytes.last() == Some(&0) {
                            bytes.pop();
                        }
                        return Ok((ConstVal::CStr(bytes), cstr_ref_ty));
                    } else if let Some(res_gid) = self.core_result_gid()
                        && let Some(cm) = self.core_mod_id
                        && let Some(&ffi_mod) = self.modules[cm].submodules.get("ffi")
                        && let Some(&err_ty) =
                            self.modules[ffi_mod].types.get("FromBytesWithNulError")
                        && let Ok(res_ty) = self.instantiate_generic_type_mono(
                            res_gid,
                            vec![
                                crate::rust::sema::generics::MonoArg::Type(cstr_ref_ty),
                                crate::rust::sema::generics::MonoArg::Type(err_ty),
                            ],
                            expr.span,
                        )
                        && self.is_const_layout_known(res_ty)
                        && let TypeKind::Enum(e) = self.types.get(res_ty).clone()
                    {
                        let valid =
                            bytes.last() == Some(&0) && !bytes[..bytes.len() - 1].contains(&0);
                        let (v_idx, payload_cv, payload_ty) = if valid {
                            bytes.pop();
                            let vi = e
                                .variants
                                .iter()
                                .position(|v| v.name == "Ok" && v.fields.len() == 1);
                            (vi, ConstVal::CStr(bytes), cstr_ref_ty)
                        } else {
                            let vi = e
                                .variants
                                .iter()
                                .position(|v| v.name == "Err" && v.fields.len() == 1);
                            let err_cv = ConstVal::Aggregate {
                                bytes: vec![0u8; self.types.size_of(err_ty) as usize],
                                relocs: Vec::new(),
                            };
                            (vi, err_cv, err_ty)
                        };
                        if let Some(vi) = v_idx {
                            let fi = &e.variants[vi].fields[0];
                            let mut rbytes = vec![0u8; e.size as usize];
                            let mut rrelocs = Vec::new();
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                vi,
                                0,
                                &mut rbytes,
                                &mut rrelocs,
                            );
                            let off = (e.payload_offset + fi.offset) as usize;
                            let fsz = self.types.size_of(payload_ty) as usize;
                            if off + fsz <= rbytes.len() {
                                payload_cv.encode(
                                    &self.types,
                                    payload_ty,
                                    off,
                                    &mut rbytes[off..off + fsz],
                                    &mut rrelocs,
                                );
                                return Ok((
                                    ConstVal::Aggregate {
                                        bytes: rbytes,
                                        relocs: rrelocs,
                                    },
                                    res_ty,
                                ));
                            }
                        }
                    }
                }
            }
            // Primitive `from_le_bytes` / `from_be_bytes` / `from_ne_bytes`.
            if args.len() == 1
                && matches!(
                    segs.last().map(String::as_str),
                    Some("from_utf8_unchecked" | "from_utf8")
                )
                && (segs.len() == 1
                    || segs.get(segs.len().wrapping_sub(2)).map(String::as_str) == Some("str"))
            {
                let is_checked = segs.last().map(String::as_str) == Some("from_utf8");
                let u8_slice = self.types.intern_slice(TY_U8);
                let u8_sref = self.types.intern_ref(false, u8_slice);
                let (av, aty) = self.eval_const_expr(&args[0], Some(u8_sref), mod_id, self_ty)?;
                let extracted = match &av {
                    ConstVal::Bytes(b) => Some(b.clone()),
                    ConstVal::Str(s) => Some(s.as_bytes().to_vec()),
                    ConstVal::Aggregate { bytes, relocs } => {
                        if self.types.is_fat_ptr(aty) && bytes.len() == 16 {
                            let len = u64::from_le_bytes([
                                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
                                bytes[14], bytes[15],
                            ]) as usize;
                            relocs.iter().find_map(|r| match r {
                                HirReloc::Bytes {
                                    offset: 0,
                                    bytes: rbytes,
                                    addend,
                                    ..
                                } => {
                                    let start = (*addend).max(0) as usize;
                                    let end = start.saturating_add(len).min(rbytes.len());
                                    (start <= end).then(|| rbytes[start..end].to_vec())
                                }
                                _ => None,
                            })
                        } else if matches!(
                            self.types.get(aty),
                            TypeKind::Array { elem, .. } if *elem == TY_U8
                        ) {
                            Some(bytes.clone())
                        } else {
                            relocs.iter().find_map(|r| match r {
                                HirReloc::Bytes {
                                    offset: 0,
                                    bytes: rbytes,
                                    addend,
                                    ..
                                } => {
                                    let start = (*addend).max(0) as usize;
                                    (start <= rbytes.len()).then(|| rbytes[start..].to_vec())
                                }
                                _ => None,
                            })
                        }
                    }
                    _ => None,
                };
                if let Some(bytes) = extracted {
                    if !is_checked {
                        if let Ok(s) = core::str::from_utf8(&bytes) {
                            return Ok((ConstVal::Str(String::from(s)), TY_STR_REF));
                        }
                    } else if let Some(res_gid) = self.core_result_gid()
                        && let Some(cm) = self.core_mod_id
                        && let Some(&str_mod) = self.modules[cm].submodules.get("str")
                        && let Some(&utf8_err_ty) = self.modules[str_mod].types.get("Utf8Error")
                        && let Ok(res_ty) = self.instantiate_generic_type_mono(
                            res_gid,
                            vec![
                                crate::rust::sema::generics::MonoArg::Type(TY_STR_REF),
                                crate::rust::sema::generics::MonoArg::Type(utf8_err_ty),
                            ],
                            expr.span,
                        )
                        && self.is_const_layout_known(res_ty)
                        && let TypeKind::Enum(e) = self.types.get(res_ty).clone()
                    {
                        let (v_idx, payload_cv, payload_ty) = match core::str::from_utf8(&bytes) {
                            Ok(s) => {
                                let vi = e
                                    .variants
                                    .iter()
                                    .position(|v| v.name == "Ok" && v.fields.len() == 1);
                                (vi, ConstVal::Str(String::from(s)), TY_STR_REF)
                            }
                            Err(err) => {
                                let vi = e
                                    .variants
                                    .iter()
                                    .position(|v| v.name == "Err" && v.fields.len() == 1);
                                let esz = self.types.size_of(utf8_err_ty) as usize;
                                let mut eb = vec![0u8; esz];
                                let mut er = Vec::new();
                                if let TypeKind::Struct(st) = self.types.get(utf8_err_ty).clone()
                                    && let Some(f0) = st.fields.first()
                                {
                                    let off = f0.offset as usize;
                                    let fsz = self.types.size_of(f0.ty) as usize;
                                    if off + fsz <= eb.len() {
                                        ConstVal::Int(err.valid_up_to() as i128).encode(
                                            &self.types,
                                            f0.ty,
                                            off,
                                            &mut eb[off..off + fsz],
                                            &mut er,
                                        );
                                    }
                                }
                                (
                                    vi,
                                    ConstVal::Aggregate {
                                        bytes: eb,
                                        relocs: er,
                                    },
                                    utf8_err_ty,
                                )
                            }
                        };
                        if let Some(vi) = v_idx {
                            let fi = &e.variants[vi].fields[0];
                            let mut rbytes = vec![0u8; e.size as usize];
                            let mut rrelocs = Vec::new();
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                vi,
                                0,
                                &mut rbytes,
                                &mut rrelocs,
                            );
                            let off = (e.payload_offset + fi.offset) as usize;
                            let fsz = self.types.size_of(payload_ty) as usize;
                            if off + fsz <= rbytes.len() {
                                payload_cv.encode(
                                    &self.types,
                                    payload_ty,
                                    off,
                                    &mut rbytes[off..off + fsz],
                                    &mut rrelocs,
                                );
                                return Ok((
                                    ConstVal::Aggregate {
                                        bytes: rbytes,
                                        relocs: rrelocs,
                                    },
                                    res_ty,
                                ));
                            }
                        }
                    }
                }
            }
            if segs.len() == 2
                && args.len() == 1
                && matches!(
                    segs[1].as_str(),
                    "from_le_bytes" | "from_be_bytes" | "from_ne_bytes"
                )
                && let Some(int_ty) = self.resolve_type_path(&segs[..1], mod_id, self_ty)
                && let Some(ik) = self.types.int_kind(int_ty)
            {
                let nbytes = self.types.size_of(int_ty) as usize;
                let arr_ty = self.types.intern_array(TY_U8, nbytes as u64);
                let (av, _) = self.eval_const_expr(&args[0], Some(arr_ty), mod_id, self_ty)?;
                if let ConstVal::Aggregate { bytes, .. } = av
                    && bytes.len() >= nbytes
                {
                    let mut buf = bytes[..nbytes].to_vec();
                    if segs[1] == "from_be_bytes" {
                        buf.reverse();
                    }
                    let mut padded = [0u8; 16];
                    padded[..nbytes].copy_from_slice(&buf);
                    let raw = i128::from_le_bytes(padded);
                    let _ = ik;
                    return Ok((ConstVal::Int(mask_int(&self.types, int_ty, raw)), int_ty));
                }
            }
            let resolved_enum_var = self
                .resolve_enum_variant_path(segs, mod_id, self_ty)
                .or_else(|| {
                    let exp = expected_ty?;
                    let last = segs.last()?;
                    if let TypeKind::Enum(e) = self.types.get(exp) {
                        let matches = segs.len() == 1
                            || segs[segs.len() - 2] == e.name
                            || self.mono_type_origin.get(&exp).is_some_and(|(gid, _)| {
                                self.generic_types[gid.0 as usize].name == segs[segs.len() - 2]
                            });
                        if matches && let Some(vi) = e.variants.iter().position(|v| v.name == *last)
                        {
                            return Some((exp, vi));
                        }
                    }
                    None
                });
            if let Some((enum_ty, v_idx)) = resolved_enum_var {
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
                let fields = e.variants[v_idx].fields.clone();
                let payload_off = e.payload_offset;
                if args.len() != fields.len() {
                    return Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        format!(
                            "expected {} variant arguments, found {}",
                            fields.len(),
                            args.len()
                        ),
                    ));
                }
                let mut bytes = vec![0u8; e.size as usize];
                let mut relocs = Vec::new();
                encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
                for (arg, fi) in args.iter().zip(fields.iter()) {
                    let (av, av_ty) = self.eval_const_expr(arg, Some(fi.ty), mod_id, self_ty)?;
                    let (av, _) = self.coerce_const_unsized(av, av_ty, fi.ty, arg.span)?;
                    let off = (payload_off + fi.offset) as usize;
                    let fsz = self.types.size_of(fi.ty) as usize;
                    if off + fsz > bytes.len() {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    av.encode(
                        &self.types,
                        fi.ty,
                        off,
                        &mut bytes[off..off + fsz],
                        &mut relocs,
                    );
                }
                return Ok((ConstVal::Aggregate { bytes, relocs }, enum_ty));
            }
            // Unannotated `Some(x)` inside a `const fn` (e.g. `script = Some(s);`).
            if args.len() == 1
                && parent_ty_args.is_empty()
                && ty_args.is_empty()
                && segs.last().map(String::as_str) == Some("Some")
                && (segs.len() == 1
                    || segs.get(segs.len().wrapping_sub(2)).map(String::as_str) == Some("Option"))
                && let Some(opt_gid) = self.core_option_gid()
            {
                let (av, aty) = self.eval_const_expr(&args[0], None, mod_id, self_ty)?;
                if let Ok(opt_ty) = self.instantiate_generic_type_mono(
                    opt_gid,
                    vec![crate::rust::sema::generics::MonoArg::Type(aty)],
                    expr.span,
                ) && let TypeKind::Enum(e) = self.types.get(opt_ty).clone()
                    && let Some(v_idx) = e
                        .variants
                        .iter()
                        .position(|v| v.name == "Some" && v.fields.len() == 1)
                {
                    if !self.is_const_layout_known(opt_ty) {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    let mut bytes = vec![0u8; e.size as usize];
                    let mut relocs = Vec::new();
                    encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
                    let fi = &e.variants[v_idx].fields[0];
                    let off = (e.payload_offset + fi.offset) as usize;
                    let fsz = self.types.size_of(fi.ty) as usize;
                    av.encode(
                        &self.types,
                        fi.ty,
                        off,
                        &mut bytes[off..off + fsz],
                        &mut relocs,
                    );
                    return Ok((ConstVal::Aggregate { bytes, relocs }, opt_ty));
                }
            }
            let resolved_struct_ty = self.resolve_type_path(segs, mod_id, self_ty).or_else(|| {
                let gid = self.resolve_generic_type_path(segs, mod_id)?;
                if !ty_args.is_empty()
                    && let Ok(inst) =
                        self.instantiate_generic_type(gid, ty_args, mod_id, self_ty, expr.span)
                {
                    return Some(inst);
                }
                if let Some(exp) = expected_ty
                    && self
                        .mono_type_origin
                        .get(&exp)
                        .is_some_and(|(og, _)| *og == gid)
                {
                    return Some(exp);
                }
                if args.is_empty()
                    && let Some(st) = self_ty
                    && self
                        .mono_type_origin
                        .get(&st)
                        .is_some_and(|(og, _)| *og == gid)
                {
                    return Some(st);
                }
                None
            });
            if let Some(struct_ty) = resolved_struct_ty
                && let TypeKind::Struct(s) = self.types.get(struct_ty).clone()
            {
                if args.len() != s.fields.len() {
                    return Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        format!(
                            "expected {} struct arguments, found {}",
                            s.fields.len(),
                            args.len()
                        ),
                    ));
                }
                let mut bytes = vec![0u8; s.size as usize];
                let mut relocs = Vec::new();
                for (arg, fi) in args.iter().zip(s.fields.iter()) {
                    let (av, av_ty) = self.eval_const_expr(arg, Some(fi.ty), mod_id, self_ty)?;
                    let (av, _) = self.coerce_const_unsized(av, av_ty, fi.ty, arg.span)?;
                    let off = fi.offset as usize;
                    let fsz = self.types.size_of(fi.ty) as usize;
                    if off + fsz > bytes.len() {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    av.encode(
                        &self.types,
                        fi.ty,
                        off,
                        &mut bytes[off..off + fsz],
                        &mut relocs,
                    );
                }
                return Ok((ConstVal::Aggregate { bytes, relocs }, struct_ty));
            }
            // Generic enum tuple variant constructor with inferred type/const arguments
            // (e.g. `SmallStrKind::Array(astr)`).
            if let Some((gid, v_idx)) = self.resolve_generic_enum_variant_path(segs, mod_id)
                && let crate::rust::sema::generics::GenericTypeKind::Enum(edecl) =
                    self.generic_types[gid.0 as usize].kind.clone()
                && let Some(var) = edecl.variants.get(v_idx)
                && let StructKind::Tuple(tfs) = &var.kind
                && tfs.len() == args.len()
            {
                let gmod = self.generic_types[gid.0 as usize].mod_id;
                let generics = edecl.generics.clone();
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                if let Some(exp) = expected_ty
                    && let Some((og, omargs)) = self.mono_type_origin.get(&exp).cloned()
                    && og == gid
                {
                    for (gp, ma) in generics.iter().zip(omargs.iter()) {
                        match (gp, ma) {
                            (
                                GenericParam::Type(__tp),
                                crate::rust::sema::generics::MonoArg::Type(t),
                            ) => {
                                let TypeGenericParam { name, .. } = __tp.as_ref();
                                inf_types.insert(name.clone(), *t);
                            }
                            (
                                GenericParam::Const(__cp),
                                crate::rust::sema::generics::MonoArg::Const(v),
                            ) => {
                                let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                                let cty = self.resolve_type(ty, gmod, None).unwrap_or(TY_USIZE);
                                inf_consts.insert(name.clone(), (*v, cty));
                            }
                            _ => {}
                        }
                    }
                }
                let mut eval_args = Vec::with_capacity(args.len());
                for (a, tf) in args.iter().zip(tfs.iter()) {
                    let (av, aty) = self.eval_const_expr(a, None, mod_id, self_ty)?;
                    self.unify_type_expr(
                        &tf.ty,
                        aty,
                        &generics,
                        &mut inf_types,
                        &mut inf_consts,
                        gmod,
                        None,
                    );
                    eval_args.push((av, aty));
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
                    && let Ok(enum_ty) =
                        self.instantiate_generic_type_mono(gid, mono_args, expr.span)
                    && let TypeKind::Enum(e) = self.types.get(enum_ty).clone()
                {
                    if !self.is_const_layout_known(enum_ty) {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "type layout not yet resolved",
                        ));
                    }
                    let mut bytes = vec![0u8; e.size as usize];
                    let mut relocs = Vec::new();
                    encode_enum_tag_or_niche(&self.types, &e, v_idx, 0, &mut bytes, &mut relocs);
                    let fields = e.variants[v_idx].fields.clone();
                    let payload_off = e.payload_offset;
                    for ((av, av_ty), fi) in eval_args.into_iter().zip(fields.iter()) {
                        let (av, _) = self.coerce_const_unsized(av, av_ty, fi.ty, expr.span)?;
                        let off = (payload_off + fi.offset) as usize;
                        let fsz = self.types.size_of(fi.ty) as usize;
                        if off + fsz > bytes.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "type layout not yet resolved",
                            ));
                        }
                        av.encode(
                            &self.types,
                            fi.ty,
                            off,
                            &mut bytes[off..off + fsz],
                            &mut relocs,
                        );
                    }
                    return Ok((ConstVal::Aggregate { bytes, relocs }, enum_ty));
                }
            }
            // Generic tuple struct constructor with inferred type arguments.
            if let Some(gid) = self.resolve_generic_type_path(segs, mod_id)
                && let crate::rust::sema::generics::GenericTypeKind::Struct(sdecl) =
                    self.generic_types[gid.0 as usize].kind.clone()
                && let StructKind::Tuple(tfs) = &sdecl.kind
                && tfs.len() == args.len()
            {
                let gmod = self.generic_types[gid.0 as usize].mod_id;
                let generics = sdecl.generics.clone();
                let mut inf_types = BTreeMap::new();
                let mut inf_consts = BTreeMap::new();
                let mut eval_args = Vec::with_capacity(args.len());
                for (a, tf) in args.iter().zip(tfs.iter()) {
                    let (av, aty) = self.eval_const_expr(a, None, mod_id, self_ty)?;
                    self.unify_type_expr(
                        &tf.ty,
                        aty,
                        &generics,
                        &mut inf_types,
                        &mut inf_consts,
                        gmod,
                        None,
                    );
                    eval_args.push((av, aty));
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
                    && let Ok(struct_ty) =
                        self.instantiate_generic_type_mono(gid, mono_args, expr.span)
                    && let TypeKind::Struct(s) = self.types.get(struct_ty).clone()
                {
                    let mut bytes = vec![0u8; s.size as usize];
                    let mut relocs = Vec::new();
                    for ((av, _), fi) in eval_args.iter().zip(s.fields.iter()) {
                        let off = fi.offset as usize;
                        let fsz = self.types.size_of(fi.ty) as usize;
                        av.encode(
                            &self.types,
                            fi.ty,
                            off,
                            &mut bytes[off..off + fsz],
                            &mut relocs,
                        );
                    }
                    return Ok((ConstVal::Aggregate { bytes, relocs }, struct_ty));
                }
            }
            if segs.len() >= 2
                && args.len() == 1
                && matches!(segs[segs.len() - 2].as_str(), "f32" | "f64")
                && matches!(
                    segs.last().map(String::as_str),
                    Some("from_bits" | "to_bits")
                )
            {
                let is_f32 = segs[segs.len() - 2] == "f32";
                let fn_nm = segs.last().unwrap().as_str();
                if fn_nm == "from_bits" {
                    let int_exp = if is_f32 { TY_U32 } else { TY_U64 };
                    let (av, _) = self.eval_const_expr(&args[0], Some(int_exp), mod_id, self_ty)?;
                    if let Some(iv) = av.as_i128() {
                        return if is_f32 {
                            Ok((ConstVal::Float(f32::from_bits(iv as u32) as f64), TY_F32))
                        } else {
                            Ok((ConstVal::Float(f64::from_bits(iv as u64)), TY_F64))
                        };
                    }
                } else {
                    let flt_exp = if is_f32 { TY_F32 } else { TY_F64 };
                    let (av, _) = self.eval_const_expr(&args[0], Some(flt_exp), mod_id, self_ty)?;
                    if let ConstVal::Float(fv) = av {
                        return if is_f32 {
                            Ok((ConstVal::Int((fv as f32).to_bits() as i128), TY_U32))
                        } else {
                            Ok((ConstVal::Int(fv.to_bits() as i128), TY_U64))
                        };
                    }
                }
            }
            if let Some(fid) = self.resolve_fn_path(segs, mod_id, self_ty)
                && self.const_fns.contains_key(&fid)
            {
                return self.eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
            }
            // Standalone generic `const fn` call such as `identity::<3>()`.
            if let Some(gfid) = self.resolve_generic_fn_path(segs, mod_id)
                && self.generic_fns[gfid.0 as usize].decl.is_const
            {
                let tpl_mod = self.generic_fns[gfid.0 as usize].mod_id;
                let decl = self.generic_fns[gfid.0 as usize].decl.clone();
                return self.eval_generic_const_fn_call(
                    tpl_mod,
                    &decl,
                    ty_args,
                    args,
                    expected_ty,
                    mod_id,
                    self_ty,
                    expr.span,
                );
            }
            // Generic associated `const fn` call on a concrete type such as `TableLayout::new::<T>()`
            // or `Layout::new::<T>()`.
            if segs.len() >= 2
                && let Some(parent_ty) =
                    self.resolve_type_path(&segs[..segs.len() - 1], mod_id, self_ty)
            {
                if let Some((impl_idx, imp_subst, fdecl, _, imp_mod, _)) =
                    self.find_generic_impl_method(parent_ty, segs.last().unwrap())
                    && fdecl.is_const
                {
                    let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
                    return self.eval_generic_const_method_call(
                        &impl_generics,
                        imp_subst,
                        parent_ty,
                        imp_mod,
                        &fdecl,
                        ty_args,
                        args,
                        expected_ty,
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                }
                if let Some((impl_idx, imp_subst, fdecl, _, imp_mod, _)) =
                    self.find_trait_impl_method(parent_ty, segs.last().unwrap(), None)
                    && fdecl.is_const
                {
                    let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
                    return self.eval_generic_const_method_call(
                        &impl_generics,
                        imp_subst,
                        parent_ty,
                        imp_mod,
                        &fdecl,
                        ty_args,
                        args,
                        expected_ty,
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                }
                // Before Pass 4 (`resolve_impl_headers`), concrete inherent `const fn`
                // associated functions (generic or non-generic) still reside in
                // `self.pending_impls` (e.g. `Time::count_positive_digits`, `Nanosecond::per_t`).
                let mname = segs.last().unwrap();
                let mut pending_assoc: Option<(usize, FnDecl)> = None;
                for pi in 0..self.pending_impls.len() {
                    if self.pending_impls[pi].block.trait_path.is_some()
                        || !self.pending_impls[pi].block.generics.is_empty()
                    {
                        continue;
                    }
                    let imp_mod = self.pending_impls[pi].mod_id;
                    let has_const_m = self.pending_impls[pi].block.items.iter().any(
                        |it| matches!(&it.kind, ItemKind::Fn(f) if f.is_const && f.name == *mname),
                    );
                    if !has_const_m {
                        continue;
                    }
                    let imp_target = self.pending_impls[pi].block.target.clone();
                    if self.resolve_type(&imp_target, imp_mod, None).ok() == Some(parent_ty)
                        && let Some(fdecl) =
                            self.pending_impls[pi].block.items.iter().find_map(|it| {
                                match &it.kind {
                                    ItemKind::Fn(f) if f.is_const && f.name == *mname => {
                                        Some(f.as_ref().clone())
                                    }
                                    _ => None,
                                }
                            })
                    {
                        pending_assoc = Some((imp_mod, fdecl));
                        break;
                    }
                }
                if let Some((imp_mod, fdecl)) = pending_assoc {
                    if fdecl.generics.is_empty() {
                        return self.eval_const_fn_decl(
                            imp_mod,
                            Some(parent_ty),
                            &fdecl,
                            None,
                            None,
                            args,
                            mod_id,
                            self_ty,
                            expr.span,
                        );
                    }
                    return self.eval_generic_const_method_call(
                        &[],
                        crate::rust::sema::generics::SubstEnv::default(),
                        parent_ty,
                        imp_mod,
                        &fdecl,
                        ty_args,
                        args,
                        expected_ty,
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                }
            }
            // Generic associated `const fn` call on a turbofished generic type such as
            // `TinyAsciiStr::<8>::try_from_utf8(...)`.
            if segs.len() >= 2
                && !parent_ty_args.is_empty()
                && let Some(gid) = self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
                && let Ok(parent_ty) =
                    self.instantiate_generic_type(gid, parent_ty_args, mod_id, self_ty, expr.span)
                && let Some((impl_idx, imp_subst, fdecl, _, imp_mod, _)) =
                    self.find_generic_impl_method(parent_ty, segs.last().unwrap())
                && fdecl.is_const
            {
                let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
                return self.eval_generic_const_method_call(
                    &impl_generics,
                    imp_subst,
                    parent_ty,
                    imp_mod,
                    &fdecl,
                    ty_args,
                    args,
                    expected_ty,
                    mod_id,
                    self_ty,
                    expr.span,
                );
            }
            // Generic associated `const fn` call such as `Flag::new("A", Flags::A)`
            // or via a generic type alias such as `VarZeroVec16::from_bytes_unchecked(...)`.
            if segs.len() >= 2
                && let Some(mut gid) =
                    self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
            {
                for _ in 0..8 {
                    let tpl = &self.generic_types[gid.0 as usize];
                    if let crate::rust::sema::generics::GenericTypeKind::Alias(TypeExpr {
                        kind: TypeExprKind::Path { segs: asegs, .. },
                        ..
                    }) = &tpl.kind
                    {
                        let amod = tpl.mod_id;
                        let asegs = asegs.clone();
                        if let Some(next_gid) = self.resolve_generic_type_path(&asegs, amod) {
                            gid = next_gid;
                            continue;
                        }
                    }
                    break;
                }
                let last = segs.last().unwrap();
                // Inherent `const fn` on a defaulted generic type (e.g.
                // `impl ObjectIdentifier { pub const fn new_unwrap(...) }` where
                // `struct ObjectIdentifier<const MAX_SIZE: usize = 39>`).
                let default_parent = expected_ty
                    .filter(|exp| {
                        self.mono_type_origin
                            .get(exp)
                            .is_some_and(|(og, _)| *og == gid)
                    })
                    .or_else(|| {
                        self.instantiate_generic_type(gid, &[], mod_id, self_ty, expr.span)
                            .ok()
                    });
                if let Some(parent_ty) = default_parent
                    && let Some(fid) = self.get_inherent_method(parent_ty, last)
                    && self.const_fns.contains_key(&fid)
                {
                    return self.eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
                }
                if let Some(parent_ty) = default_parent
                    && let Some((impl_idx, imp_subst, fdecl, _, imp_mod, _)) =
                        self.find_generic_impl_method(parent_ty, last)
                    && fdecl.is_const
                {
                    let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
                    return self.eval_generic_const_method_call(
                        &impl_generics,
                        imp_subst,
                        parent_ty,
                        imp_mod,
                        &fdecl,
                        ty_args,
                        args,
                        expected_ty,
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                }
                if let Some(parent_ty) = default_parent {
                    let mut pending_assoc: Option<(usize, FnDecl)> = None;
                    for pi in 0..self.pending_impls.len() {
                        if self.pending_impls[pi].block.trait_path.is_some()
                            || !self.pending_impls[pi].block.generics.is_empty()
                        {
                            continue;
                        }
                        let imp_mod = self.pending_impls[pi].mod_id;
                        let has_const_m = self.pending_impls[pi].block.items.iter().any(
                                    |it| {
                                        matches!(&it.kind, ItemKind::Fn(f) if f.is_const && f.name == *last)
                                    },
                                );
                        if !has_const_m {
                            continue;
                        }
                        let imp_target = self.pending_impls[pi].block.target.clone();
                        if self.resolve_type(&imp_target, imp_mod, None).ok() == Some(parent_ty)
                            && let Some(fdecl) =
                                self.pending_impls[pi].block.items.iter().find_map(|it| {
                                    match &it.kind {
                                        ItemKind::Fn(f) if f.is_const && f.name == *last => {
                                            Some(f.as_ref().clone())
                                        }
                                        _ => None,
                                    }
                                })
                        {
                            pending_assoc = Some((imp_mod, fdecl));
                            break;
                        }
                    }
                    if let Some((imp_mod, fdecl)) = pending_assoc {
                        if fdecl.generics.is_empty() {
                            return self.eval_const_fn_decl(
                                imp_mod,
                                Some(parent_ty),
                                &fdecl,
                                None,
                                None,
                                args,
                                mod_id,
                                self_ty,
                                expr.span,
                            );
                        }
                        return self.eval_generic_const_method_call(
                            &[],
                            crate::rust::sema::generics::SubstEnv::default(),
                            parent_ty,
                            imp_mod,
                            &fdecl,
                            ty_args,
                            args,
                            expected_ty,
                            mod_id,
                            self_ty,
                            expr.span,
                        );
                    }
                }
                // Specialized concrete inherent `const fn` on a generic type
                // (e.g. `impl FieldName<0> { pub const fn len(input: &str) -> usize }`).
                let mut uniq_spec_fid: Option<crate::rust::hir::FnId> = None;
                let mut multi_spec = false;
                if let Some(list) = self.inherent_methods_by_name.get(last) {
                    for &(tid, fid) in list {
                        if self.const_fns.contains_key(&fid)
                            && self
                                .mono_type_origin
                                .get(&tid)
                                .is_some_and(|(og, _)| *og == gid)
                        {
                            if uniq_spec_fid.is_some() {
                                multi_spec = true;
                                break;
                            }
                            uniq_spec_fid = Some(fid);
                        }
                    }
                }
                if !multi_spec && let Some(fid) = uniq_spec_fid {
                    return self.eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
                }
                if let Some((_, imp, fdecl, _)) =
                    self.find_generic_impl_for_type_template(gid, last)
                    && fdecl.is_const
                {
                    return self.eval_generic_const_assoc_call(
                        &imp.block.generics,
                        &imp.block.target,
                        imp.mod_id,
                        &fdecl,
                        ty_args,
                        args,
                        expected_ty,
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                }
            }
        }
        let callee_desc = match &callee.kind {
            ExprKind::Path { segs, .. } => format!(" `{}`", segs.join("::")),
            _ => String::new(),
        };
        Err(RustError::new(
            Phase::Sema,
            expr.span,
            format!("function call{callee_desc} is not supported in constant expression"),
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn eval_const_method_call_expr(
        &mut self,
        expr: &Expr,
        receiver: &Expr,
        method: &str,
        expr_ty_args: &[GenericArg],
        args: &[Expr],
        expected_ty: Option<TypeId>,
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Result<(ConstVal, TypeId), RustError> {
        if matches!(method, "make_ascii_lowercase" | "make_ascii_uppercase")
            && args.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && segs.len() == 1
            && __pa.ty_args().is_empty()
        {
            let to_lower = method == "make_ascii_lowercase";
            let mut target_loc: Option<(usize, String)> = None;
            for fi in (0..self.const_env.len()).rev() {
                if let Some((val, _)) = self.const_env[fi].get(&segs[0]) {
                    target_loc = match val {
                        ConstVal::LocalRef { frame, name, .. } => Some((*frame, name.clone())),
                        _ => Some((fi, segs[0].clone())),
                    };
                    break;
                }
            }
            if let Some((fi, vname)) = target_loc
                && let Some((val, vty)) = self.const_env.get_mut(fi).and_then(|f| f.get_mut(&vname))
            {
                let ok = match val {
                    ConstVal::Bytes(b) => {
                        if to_lower {
                            b.make_ascii_lowercase();
                        } else {
                            b.make_ascii_uppercase();
                        }
                        true
                    }
                    ConstVal::Aggregate { bytes, .. }
                        if matches!(self.types.get(*vty), TypeKind::Array { elem: TY_U8, .. }) =>
                    {
                        if to_lower {
                            bytes.make_ascii_lowercase();
                        } else {
                            bytes.make_ascii_uppercase();
                        }
                        true
                    }
                    ConstVal::Int(n) if *vty == TY_U8 => {
                        let mut b = *n as u8;
                        if to_lower {
                            b.make_ascii_lowercase();
                        } else {
                            b.make_ascii_uppercase();
                        }
                        *n = i128::from(b);
                        true
                    }
                    _ => false,
                };
                if ok {
                    return Ok((ConstVal::Unit, TY_UNIT));
                }
            }
        }
        // Zero-clone fast path for `local.len()` / `local.is_empty()` on large
        // const/static slices and arrays (e.g. `while i < forms.len()`).
        if (method == "len" || method == "is_empty")
            && args.is_empty()
            && let ExprKind::Path { segs, args: __pa } = &receiver.kind
            && __pa.ty_args().is_empty()
        {
            let borrowed = self.resolve_borrowed_const_path(segs, mod_id, self_ty);
            if let Some((rv_ref, rty)) = borrowed {
                let inner_t = match self.types.get(rty) {
                    TypeKind::Ref { inner, .. } => *inner,
                    _ => rty,
                };
                let known_len = match (rv_ref, self.types.get(inner_t)) {
                    (ConstVal::Str(s), _) => Some(s.len() as u64),
                    (ConstVal::Bytes(b), _) => Some(b.len() as u64),
                    (_, TypeKind::Array { len, .. }) => Some(*len),
                    (ConstVal::Aggregate { bytes, .. }, TypeKind::Slice(_))
                        if bytes.len() >= 16 =>
                    {
                        let mut lb = [0u8; 8];
                        lb.copy_from_slice(&bytes[8..16]);
                        Some(u64::from_le_bytes(lb))
                    }
                    _ => None,
                };
                if let Some(n) = known_len {
                    return if method == "len" {
                        Ok((ConstVal::Int(n as i128), TY_USIZE))
                    } else {
                        Ok((ConstVal::Bool(n == 0), TY_BOOL))
                    };
                }
            }
            // Unevaluated `const S: &[T] = &[e0, e1, ...];` whose `.len()` is needed
            // during struct layout before element const-fns are collected.
            if let Some(len) = self.pending_const_array_len(segs, mod_id) {
                return if method == "len" {
                    Ok((ConstVal::Int(len as i128), TY_USIZE))
                } else {
                    Ok((ConstVal::Bool(len == 0), TY_BOOL))
                };
            }
        }
        let (rv, rty) = match self.eval_const_expr(receiver, None, mod_id, self_ty) {
            Ok(pair) => pair,
            Err(orig_err) => {
                if matches!(method, "unwrap" | "expect")
                    && let Some(exp) = expected_ty
                    && let Some(opt_gid) = self.core_option_gid()
                    && let Ok(opt_ty) = self.instantiate_generic_type_mono(
                        opt_gid,
                        vec![crate::rust::sema::generics::MonoArg::Type(exp)],
                        expr.span,
                    )
                    && let Ok(pair) = self.eval_const_expr(receiver, Some(opt_ty), mod_id, self_ty)
                {
                    pair
                } else {
                    return Err(orig_err);
                }
            }
        };
        if method == "__is_zero" && args.is_empty() {
            return Ok((ConstVal::Bool(rv.as_i128() == Some(0)), TY_BOOL));
        }
        if matches!(rv, ConstVal::UntypedNone) {
            if args.is_empty() {
                if method == "is_some" {
                    return Ok((ConstVal::Bool(false), TY_BOOL));
                }
                if method == "is_none" {
                    return Ok((ConstVal::Bool(true), TY_BOOL));
                }
            } else if args.len() == 1 {
                if method == "or" || method == "unwrap_or" {
                    return self.eval_const_expr(&args[0], expected_ty, mod_id, self_ty);
                }
                if method == "and" {
                    return Ok((ConstVal::UntypedNone, expected_ty.unwrap_or(TY_UNIT)));
                }
            }
        }
        // Builtin `&str` const methods (`is_empty`, `len`, `as_bytes`).
        if rty == TY_STR_REF || self.types.deref_inner(rty) == Some(TY_STR_REF) {
            let s_val = if rty == TY_STR_REF {
                rv.clone()
            } else {
                self.deref_const_val(&rv, rty)
            };
            if let ConstVal::Str(s) = s_val {
                if method == "is_empty" && args.is_empty() {
                    return Ok((ConstVal::Bool(s.is_empty()), TY_BOOL));
                }
                if method == "len" && args.is_empty() {
                    return Ok((ConstVal::Int(s.len() as i128), TY_USIZE));
                }
                if method == "as_bytes" && args.is_empty() {
                    let slice_ty = self.types.intern_slice(TY_U8);
                    let ref_ty = self.types.intern_ref(false, slice_ty);
                    return Ok((ConstVal::Bytes(s.into_bytes()), ref_ty));
                }
                if args.is_empty()
                    && matches!(method, "trim_ascii" | "trim_ascii_start" | "trim_ascii_end")
                {
                    let trimmed = match method {
                        "trim_ascii_start" => s.trim_ascii_start(),
                        "trim_ascii_end" => s.trim_ascii_end(),
                        _ => s.trim_ascii(),
                    };
                    return Ok((ConstVal::Str(String::from(trimmed)), TY_STR_REF));
                }
                if matches!(
                    method,
                    "split_at" | "split_at_unchecked" | "split_at_checked"
                ) && args.len() == 1
                {
                    let (mv, _) =
                        self.eval_const_expr(&args[0], Some(TY_USIZE), mod_id, self_ty)?;
                    let mid = mv.as_i128().unwrap_or(-1);
                    let in_bounds =
                        mid >= 0 && (mid as usize) <= s.len() && s.is_char_boundary(mid as usize);
                    let tup_ty = self.types.intern_tuple(vec![TY_STR_REF, TY_STR_REF]);
                    if method == "split_at_checked"
                        && let Some(opt_gid) = self.core_option_gid()
                        && let Ok(opt_ty) = self.instantiate_generic_type_mono(
                            opt_gid,
                            vec![crate::rust::sema::generics::MonoArg::Type(tup_ty)],
                            expr.span,
                        )
                        && let TypeKind::Enum(e) = self.types.get(opt_ty).clone()
                        && let Some(none_idx) = e.variants.iter().position(|v| v.name == "None")
                        && let Some(some_idx) = e.variants.iter().position(|v| v.name == "Some")
                    {
                        let mut out_bytes = vec![0u8; e.size as usize];
                        let mut out_relocs = Vec::new();
                        if !in_bounds {
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                none_idx,
                                0,
                                &mut out_bytes,
                                &mut out_relocs,
                            );
                        } else if let Some(sf) = e.variants[some_idx].fields.first() {
                            let (l, r) = s.split_at(mid as usize);
                            let poff = (e.payload_offset + sf.offset) as usize;
                            ConstVal::Str(String::from(l)).encode(
                                &self.types,
                                TY_STR_REF,
                                poff,
                                &mut out_bytes[poff..poff + 16],
                                &mut out_relocs,
                            );
                            ConstVal::Str(String::from(r)).encode(
                                &self.types,
                                TY_STR_REF,
                                poff + 16,
                                &mut out_bytes[poff + 16..poff + 32],
                                &mut out_relocs,
                            );
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                some_idx,
                                0,
                                &mut out_bytes,
                                &mut out_relocs,
                            );
                        }
                        return Ok((
                            ConstVal::Aggregate {
                                bytes: out_bytes,
                                relocs: out_relocs,
                            },
                            opt_ty,
                        ));
                    }
                    if !in_bounds {
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            "str split_at index out of bounds in constant",
                        ));
                    }
                    let (l, r) = s.split_at(mid as usize);
                    let sz = self.types.size_of(tup_ty) as usize;
                    let mut bytes = vec![0u8; sz];
                    let mut relocs = Vec::new();
                    ConstVal::Str(String::from(l)).encode(
                        &self.types,
                        TY_STR_REF,
                        0,
                        &mut bytes[0..16],
                        &mut relocs,
                    );
                    ConstVal::Str(String::from(r)).encode(
                        &self.types,
                        TY_STR_REF,
                        16,
                        &mut bytes[16..32],
                        &mut relocs,
                    );
                    return Ok((ConstVal::Aggregate { bytes, relocs }, tup_ty));
                }
            }
        }
        // Builtin `.split_at(mid)` / `.split_at_unchecked(mid)` / `.split_at_checked(mid)` on slices in const.
        if matches!(
            method,
            "split_at" | "split_at_unchecked" | "split_at_checked" | "split_at_mut_checked"
        ) && args.len() == 1
        {
            let inner_t = match self.types.get(rty).clone() {
                TypeKind::Ref { inner, .. } => inner,
                _ => rty,
            };
            if let TypeKind::Slice(et) = self.types.get(inner_t).clone() {
                let (mv, _) = self.eval_const_expr(&args[0], Some(TY_USIZE), mod_id, self_ty)?;
                let mid = mv.as_i128().unwrap_or(-1);
                let is_mut = method.contains("_mut")
                    || matches!(self.types.get(rty), TypeKind::Ref { mutable: true, .. });
                let is_checked = method.ends_with("_checked");
                let slice_ref_ty = self.types.intern_ref(is_mut, inner_t);
                let tup_ty = self.types.intern_tuple(vec![slice_ref_ty, slice_ref_ty]);
                let elem_sz = self.types.size_of(et) as usize;
                let elem_al = self.types.align_of(et).max(1) as usize;
                let wrap_checked = |this: &mut Self,
                                    pair_opt: Option<(ConstVal, TypeId)>|
                 -> Result<(ConstVal, TypeId), RustError> {
                    if !is_checked {
                        return pair_opt.ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                expr.span,
                                "slice split_at index out of bounds in constant",
                            )
                        });
                    }
                    let opt_gid = this.core_option_gid().ok_or_else(|| {
                        RustError::new(Phase::Sema, expr.span, "Option not found in const")
                    })?;
                    let opt_ty = this.instantiate_generic_type_mono(
                        opt_gid,
                        vec![crate::rust::sema::generics::MonoArg::Type(tup_ty)],
                        expr.span,
                    )?;
                    let TypeKind::Enum(e) = this.types.get(opt_ty).clone() else {
                        return Err(RustError::new(Phase::Sema, expr.span, "Option not enum"));
                    };
                    let none_idx = e
                        .variants
                        .iter()
                        .position(|v| v.name == "None")
                        .unwrap_or(0);
                    let some_idx = e
                        .variants
                        .iter()
                        .position(|v| v.name == "Some")
                        .unwrap_or(1);
                    let mut out_bytes = vec![0u8; e.size as usize];
                    let mut out_relocs = Vec::new();
                    match pair_opt {
                        None => {
                            encode_enum_tag_or_niche(
                                &this.types,
                                &e,
                                none_idx,
                                0,
                                &mut out_bytes,
                                &mut out_relocs,
                            );
                        }
                        Some((pair_cv, _)) => {
                            if let Some(sf) = e.variants[some_idx].fields.first() {
                                let poff = (e.payload_offset + sf.offset) as usize;
                                pair_cv.encode(
                                    &this.types,
                                    tup_ty,
                                    poff,
                                    &mut out_bytes[poff..poff + 32],
                                    &mut out_relocs,
                                );
                                encode_enum_tag_or_niche(
                                    &this.types,
                                    &e,
                                    some_idx,
                                    0,
                                    &mut out_bytes,
                                    &mut out_relocs,
                                );
                            }
                        }
                    }
                    Ok((
                        ConstVal::Aggregate {
                            bytes: out_bytes,
                            relocs: out_relocs,
                        },
                        opt_ty,
                    ))
                };
                let make_slice_pair = |l_reloc: HirReloc,
                                       r_reloc: HirReloc,
                                       len: usize,
                                       mid: usize|
                 -> (ConstVal, TypeId) {
                    let mut bytes = vec![0u8; 32];
                    bytes[8..16].copy_from_slice(&(mid as u64).to_le_bytes());
                    bytes[24..32].copy_from_slice(&((len - mid) as u64).to_le_bytes());
                    (
                        ConstVal::Aggregate {
                            bytes,
                            relocs: vec![l_reloc, r_reloc],
                        },
                        tup_ty,
                    )
                };
                match &rv {
                    ConstVal::Bytes(b) if et == TY_U8 => {
                        if mid < 0 || (mid as usize) > b.len() {
                            return wrap_checked(self, None);
                        }
                        let mid_u = mid as usize;
                        let split_byte = mid_u * elem_sz;
                        let l_reloc = HirReloc::Bytes {
                            offset: 0,
                            bytes: Rc::new(b[..split_byte].to_vec()),
                            align: elem_al,
                            addend: 0,
                            mutable: is_mut,
                            sub_relocs: Rc::new(Vec::new()),
                        };
                        let r_reloc = HirReloc::Bytes {
                            offset: 16,
                            bytes: Rc::new(b[split_byte..].to_vec()),
                            align: elem_al,
                            addend: 0,
                            mutable: is_mut,
                            sub_relocs: Rc::new(Vec::new()),
                        };
                        let pair = make_slice_pair(l_reloc, r_reloc, b.len(), mid_u);
                        return wrap_checked(self, Some(pair));
                    }
                    ConstVal::Aggregate { bytes, relocs } if bytes.len() >= 16 => {
                        let mut lb = [0u8; 8];
                        lb.copy_from_slice(&bytes[8..16]);
                        let len = u64::from_le_bytes(lb) as usize;
                        if mid < 0 || (mid as usize) > len {
                            return wrap_checked(self, None);
                        }
                        let mid_u = mid as usize;
                        let split_byte = mid_u * elem_sz;
                        match relocs.first() {
                            Some(HirReloc::Bytes {
                                bytes: rb,
                                align,
                                addend,
                                sub_relocs,
                                ..
                            }) => {
                                let base = (*addend).max(0) as usize;
                                if base + len * elem_sz <= rb.len() {
                                    let l_reloc = HirReloc::Bytes {
                                        offset: 0,
                                        bytes: Rc::clone(rb),
                                        align: (*align).max(elem_al),
                                        addend: *addend,
                                        mutable: is_mut,
                                        sub_relocs: Rc::clone(sub_relocs),
                                    };
                                    let r_reloc = HirReloc::Bytes {
                                        offset: 16,
                                        bytes: Rc::clone(rb),
                                        align: (*align).max(elem_al),
                                        addend: *addend + split_byte as i64,
                                        mutable: is_mut,
                                        sub_relocs: Rc::clone(sub_relocs),
                                    };
                                    let pair = make_slice_pair(l_reloc, r_reloc, len, mid_u);
                                    return wrap_checked(self, Some(pair));
                                }
                            }
                            Some(HirReloc::Global { target, addend, .. }) => {
                                let l_reloc = HirReloc::Global {
                                    offset: 0,
                                    target: *target,
                                    addend: *addend,
                                };
                                let r_reloc = HirReloc::Global {
                                    offset: 16,
                                    target: *target,
                                    addend: *addend + split_byte as i64,
                                };
                                let pair = make_slice_pair(l_reloc, r_reloc, len, mid_u);
                                return wrap_checked(self, Some(pair));
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
        // Builtin `.split_first()` / `.split_first_mut()` / `.split_last()` / `.split_last_mut()`
        // on slices and arrays in const.
        if matches!(
            method,
            "split_first" | "split_first_mut" | "split_last" | "split_last_mut"
        ) && args.is_empty()
        {
            let inner_t = match self.types.get(rty).clone() {
                TypeKind::Ref { inner, .. } => inner,
                _ => rty,
            };
            let elem_and_arr_len = match self.types.get(inner_t).clone() {
                TypeKind::Slice(et) => Some((et, None)),
                TypeKind::Array { elem, len } => Some((elem, Some(len as usize))),
                _ => None,
            };
            if let Some((et, arr_len_opt)) = elem_and_arr_len
                && let Some(opt_gid) = self.core_option_gid()
            {
                let is_mut = method.ends_with("_mut")
                    || matches!(self.types.get(rty), TypeKind::Ref { mutable: true, .. });
                let is_last = method.starts_with("split_last");
                let slice_ty = self.types.intern_slice(et);
                let elem_ref_ty = self.types.intern_ref(is_mut, et);
                let slice_ref_ty = self.types.intern_ref(is_mut, slice_ty);
                let tup_ty = self.types.intern_tuple(vec![elem_ref_ty, slice_ref_ty]);
                if let Ok(opt_ty) = self.instantiate_generic_type_mono(
                    opt_gid,
                    vec![crate::rust::sema::generics::MonoArg::Type(tup_ty)],
                    expr.span,
                ) && let TypeKind::Enum(e) = self.types.get(opt_ty).clone()
                    && let Some(none_idx) = e.variants.iter().position(|v| v.name == "None")
                    && let Some(some_idx) = e.variants.iter().position(|v| v.name == "Some")
                    && let TypeKind::Tuple(tt) = self.types.get(tup_ty).clone()
                    && tt.offsets.len() == 2
                {
                    let elem_sz = self.types.size_of(et) as usize;
                    let elem_al = self.types.align_of(et).max(1) as usize;
                    let len_and_reloc: Option<(usize, Option<HirReloc>)> = match &rv {
                        ConstVal::Bytes(b) if et == TY_U8 => Some((
                            b.len(),
                            Some(HirReloc::Bytes {
                                offset: 0,
                                bytes: Rc::new(b.clone()),
                                align: elem_al,
                                addend: 0,
                                mutable: is_mut,
                                sub_relocs: Rc::new(Vec::new()),
                            }),
                        )),
                        ConstVal::Aggregate { bytes, relocs } => {
                            if let Some(arr_len) = arr_len_opt {
                                if matches!(self.types.get(rty), TypeKind::Ref { .. }) {
                                    Some((arr_len, relocs.first().cloned()))
                                } else {
                                    Some((
                                        arr_len,
                                        Some(HirReloc::Bytes {
                                            offset: 0,
                                            bytes: Rc::new(bytes.clone()),
                                            align: elem_al,
                                            addend: 0,
                                            mutable: is_mut,
                                            sub_relocs: Rc::new(relocs.clone()),
                                        }),
                                    ))
                                }
                            } else if bytes.len() >= 16 {
                                let mut lb = [0u8; 8];
                                lb.copy_from_slice(&bytes[8..16]);
                                let len = u64::from_le_bytes(lb) as usize;
                                Some((len, relocs.first().cloned()))
                            } else {
                                None
                            }
                        }
                        _ => None,
                    };
                    if let Some((len, base_reloc)) = len_and_reloc {
                        let mut out_bytes = vec![0u8; e.size as usize];
                        let mut out_relocs = Vec::new();
                        if len == 0 {
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                none_idx,
                                0,
                                &mut out_bytes,
                                &mut out_relocs,
                            );
                            return Ok((
                                ConstVal::Aggregate {
                                    bytes: out_bytes,
                                    relocs: out_relocs,
                                },
                                opt_ty,
                            ));
                        }
                        if let Some(reloc) = base_reloc
                            && let Some(some_field) = e.variants[some_idx].fields.first()
                        {
                            let payload_off = (e.payload_offset + some_field.offset) as usize;
                            let e_off = payload_off + tt.offsets[0] as usize;
                            let s_off = payload_off + tt.offsets[1] as usize;
                            let elem_byte_off = if is_last { (len - 1) * elem_sz } else { 0 };
                            let rest_byte_off = if is_last { 0 } else { elem_sz };
                            let rest_len = len - 1;
                            let shifted =
                                |base: &HirReloc, off: usize, delta: usize| -> Option<HirReloc> {
                                    match base {
                                        HirReloc::Bytes {
                                            bytes: rb,
                                            align,
                                            addend,
                                            sub_relocs,
                                            ..
                                        } => Some(HirReloc::Bytes {
                                            offset: off,
                                            bytes: Rc::clone(rb),
                                            align: (*align).max(elem_al),
                                            addend: *addend + delta as i64,
                                            mutable: is_mut,
                                            sub_relocs: Rc::clone(sub_relocs),
                                        }),
                                        HirReloc::Global { target, addend, .. } => {
                                            Some(HirReloc::Global {
                                                offset: off,
                                                target: *target,
                                                addend: *addend + delta as i64,
                                            })
                                        }
                                        _ => None,
                                    }
                                };
                            if s_off + 16 <= out_bytes.len()
                                && let Some(elem_reloc) = shifted(&reloc, e_off, elem_byte_off)
                                && let Some(rest_reloc) = shifted(&reloc, s_off, rest_byte_off)
                            {
                                encode_enum_tag_or_niche(
                                    &self.types,
                                    &e,
                                    some_idx,
                                    0,
                                    &mut out_bytes,
                                    &mut out_relocs,
                                );
                                out_bytes[s_off + 8..s_off + 16]
                                    .copy_from_slice(&(rest_len as u64).to_le_bytes());
                                out_relocs.push(elem_reloc);
                                out_relocs.push(rest_reloc);
                                return Ok((
                                    ConstVal::Aggregate {
                                        bytes: out_bytes,
                                        relocs: out_relocs,
                                    },
                                    opt_ty,
                                ));
                            }
                        }
                    }
                }
            }
        }
        // Builtin `.as_ptr()` / `.as_mut_ptr()` on slices, arrays, `&str`, `&CStr`.
        if (method == "as_ptr" || method == "as_mut_ptr") && args.is_empty() {
            let is_mut = method == "as_mut_ptr";
            let inner_t = match self.types.get(rty).clone() {
                TypeKind::Ref { inner, .. } => inner,
                _ => rty,
            };
            let elem_ty = match self.types.get(inner_t).clone() {
                TypeKind::Array { elem, .. } | TypeKind::Slice(elem) => Some(elem),
                TypeKind::Str => Some(TY_U8),
                TypeKind::Struct(st) if st.name == "CStr" => Some(TY_I8),
                TypeKind::Ptr { inner, .. } if matches!(rv, ConstVal::CStr(_)) => Some(inner),
                _ => None,
            };
            if let Some(el) = elem_ty {
                let ptr_ty = self.types.intern_ptr(is_mut, el);
                let ptr_val = match rv {
                    ConstVal::Str(s) => ConstVal::Bytes(s.into_bytes()),
                    ConstVal::Bytes(b) => ConstVal::Bytes(b),
                    ConstVal::CStr(b) => ConstVal::CStr(b),
                    ConstVal::GlobalRef(g) => ConstVal::GlobalRef(g),
                    ConstVal::Aggregate { bytes, relocs } => {
                        if matches!(self.types.get(rty), TypeKind::Ref { .. }) {
                            let pbytes = if bytes.len() >= 8 {
                                bytes[..8].to_vec()
                            } else {
                                vec![0u8; 8]
                            };
                            let prelocs = relocs
                                .into_iter()
                                .filter(|r| match r {
                                    HirReloc::Global { offset, .. }
                                    | HirReloc::Bytes { offset, .. }
                                    | HirReloc::Fn { offset, .. }
                                    | HirReloc::ExternFn { offset, .. }
                                    | HirReloc::Vtable { offset, .. } => *offset < 8,
                                })
                                .collect();
                            ConstVal::Aggregate {
                                bytes: pbytes,
                                relocs: prelocs,
                            }
                        } else {
                            let al = self.types.align_of(rty).max(1);
                            ConstVal::Aggregate {
                                bytes: vec![0u8; 8],
                                relocs: vec![HirReloc::Bytes {
                                    offset: 0,
                                    bytes: Rc::new(bytes),
                                    align: al as usize,
                                    addend: 0,
                                    mutable: is_mut,
                                    sub_relocs: Rc::new(relocs),
                                }],
                            }
                        }
                    }
                    other => other,
                };
                return Ok((ptr_val, ptr_ty));
            }
        }
        // Builtin `.cast::<U>()` / `.cast_const()` / `.cast_mut()` / pointer arithmetic on raw pointers in const.
        if let TypeKind::Ptr { mutable, inner } = self.types.get(rty).clone() {
            if args.is_empty() {
                if method == "cast_const" {
                    return Ok((rv, self.types.intern_ptr(false, inner)));
                }
                if method == "cast_mut" {
                    return Ok((rv, self.types.intern_ptr(true, inner)));
                }
            }
            if matches!(
                method,
                "add"
                    | "sub"
                    | "offset"
                    | "wrapping_add"
                    | "wrapping_sub"
                    | "wrapping_offset"
                    | "byte_add"
                    | "byte_sub"
                    | "byte_offset"
                    | "wrapping_byte_add"
                    | "wrapping_byte_sub"
                    | "wrapping_byte_offset"
            ) && args.len() == 1
            {
                let is_signed_off = method.ends_with("offset");
                let is_byte = method.contains("byte_");
                let idx_ty = if is_signed_off { TY_ISIZE } else { TY_USIZE };
                let (off_v, _) = self.eval_const_expr(&args[0], Some(idx_ty), mod_id, self_ty)?;
                let n = off_v.as_i128().unwrap_or(0);
                let elem_sz = if is_byte {
                    1i64
                } else {
                    self.types.size_of(inner) as i64
                };
                let delta = if method.ends_with("sub") {
                    -(n as i64).wrapping_mul(elem_sz)
                } else {
                    (n as i64).wrapping_mul(elem_sz)
                };
                let shifted = match rv {
                    ConstVal::Aggregate { bytes, mut relocs } => {
                        if let Some(
                            HirReloc::Bytes { addend, .. } | HirReloc::Global { addend, .. },
                        ) = relocs.first_mut()
                        {
                            *addend = addend.wrapping_add(delta);
                        }
                        ConstVal::Aggregate { bytes, relocs }
                    }
                    ConstVal::Bytes(b) => {
                        let al = self.types.align_of(inner).max(1) as usize;
                        ConstVal::Aggregate {
                            bytes: vec![0u8; 8],
                            relocs: vec![HirReloc::Bytes {
                                offset: 0,
                                bytes: Rc::new(b),
                                align: al,
                                addend: delta,
                                mutable,
                                sub_relocs: Rc::new(Vec::new()),
                            }],
                        }
                    }
                    ConstVal::GlobalRef(gid) => ConstVal::Aggregate {
                        bytes: vec![0u8; 8],
                        relocs: vec![HirReloc::Global {
                            offset: 0,
                            target: gid,
                            addend: delta,
                        }],
                    },
                    ConstVal::Int(addr) => ConstVal::Int(addr.wrapping_add(delta as i128)),
                    other => other,
                };
                return Ok((shifted, rty));
            }
        }
        if let TypeKind::Ptr { mutable, inner } = self.types.get(rty).clone()
            && args.is_empty()
            && method == "cast"
        {
            let target_inner = if let Some(ga) = expr_ty_args.first() {
                self.eval_generic_type_arg(ga, mod_id, self_ty, expr.span)?
            } else if let Some(exp) = expected_ty
                && let Some(ti) = self.types.deref_inner(exp)
            {
                ti
            } else {
                inner
            };
            return Ok((rv, self.types.intern_ptr(mutable, target_inner)));
        }
        // Builtin array / slice `.as_slice()`.
        if method == "as_slice" && args.is_empty() {
            let (is_ref, inner_t) = match self.types.get(rty).clone() {
                TypeKind::Ref { inner, .. } => (true, inner),
                _ => (false, rty),
            };
            if matches!(self.types.get(inner_t), TypeKind::Slice(_)) {
                return Ok((rv, rty));
            }
            if let TypeKind::Array { elem, len } = self.types.get(inner_t).clone() {
                let slice_ty = self.types.intern_slice(elem);
                let res_ty = self.types.intern_ref(false, slice_ty);
                let out_val = match rv {
                    ConstVal::Bytes(b) => ConstVal::Bytes(b),
                    ConstVal::GlobalRef(gid) => {
                        let mut out = vec![0u8; 16];
                        out[8..16].copy_from_slice(&len.to_le_bytes());
                        ConstVal::Aggregate {
                            bytes: out,
                            relocs: vec![HirReloc::Global {
                                offset: 0,
                                target: gid,
                                addend: 0,
                            }],
                        }
                    }
                    ConstVal::Aggregate { bytes, relocs } if is_ref && bytes.len() == 8 => {
                        let mut out = vec![0u8; 16];
                        out[..8].copy_from_slice(&bytes);
                        out[8..16].copy_from_slice(&len.to_le_bytes());
                        ConstVal::Aggregate { bytes: out, relocs }
                    }
                    ConstVal::Aggregate { bytes, relocs } => {
                        let mut out = vec![0u8; 16];
                        out[8..16].copy_from_slice(&len.to_le_bytes());
                        ConstVal::Aggregate {
                            bytes: out,
                            relocs: vec![HirReloc::Bytes {
                                offset: 0,
                                bytes: Rc::new(bytes),
                                align: (self.types.align_of(elem) as usize).max(1),
                                addend: 0,
                                mutable: false,
                                sub_relocs: Rc::new(relocs),
                            }],
                        }
                    }
                    other => other,
                };
                return Ok((out_val, res_ty));
            }
        }
        // Builtin `is_ascii()` on `u8`, `char`, `&str`, `&[u8]`, `[u8; N]`.
        if method == "is_ascii" && args.is_empty() {
            let is_asc = match &rv {
                ConstVal::Int(n) => Some(*n >= 0 && *n <= 0x7f),
                ConstVal::Char(c) => Some(*c <= 0x7f),
                ConstVal::Str(s) => Some(s.is_ascii()),
                ConstVal::Bytes(b) => Some(b.iter().all(|&c| c <= 0x7f)),
                ConstVal::Aggregate { bytes, relocs } => {
                    let inner_t = match self.types.get(rty).clone() {
                        TypeKind::Ref { inner, .. } => inner,
                        _ => rty,
                    };
                    match self.types.get(inner_t).clone() {
                        TypeKind::Array { elem: TY_U8, .. } => {
                            Some(bytes.iter().all(|&c| c <= 0x7f))
                        }
                        TypeKind::Str | TypeKind::Slice(TY_U8) if bytes.len() >= 16 => {
                            let len = u64::from_le_bytes([
                                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13],
                                bytes[14], bytes[15],
                            ]) as usize;
                            if len == 0 {
                                Some(true)
                            } else {
                                relocs.iter().find_map(|r| match r {
                                    HirReloc::Bytes {
                                        offset: 0,
                                        bytes: rb,
                                        addend,
                                        ..
                                    } => {
                                        let s = (*addend).max(0) as usize;
                                        rb.get(s..s + len).map(|sl| sl.iter().all(|&c| c <= 0x7f))
                                    }
                                    _ => None,
                                })
                            }
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(b) = is_asc {
                return Ok((ConstVal::Bool(b), TY_BOOL));
            }
        }
        // Builtin slice / array `.len()` and `.is_empty()`.
        if (method == "len" || method == "is_empty") && args.is_empty() {
            let inner_t = match self.types.get(rty).clone() {
                TypeKind::Ref { inner, .. } => inner,
                _ => rty,
            };
            let mut known_len = match (&rv, self.types.get(inner_t).clone()) {
                (ConstVal::Bytes(b), _) => Some(b.len() as u64),
                (_, TypeKind::Array { len, .. }) => Some(len),
                (ConstVal::Aggregate { bytes, .. }, TypeKind::Slice(_)) if bytes.len() >= 16 => {
                    let mut lb = [0u8; 8];
                    lb.copy_from_slice(&bytes[8..16]);
                    Some(u64::from_le_bytes(lb))
                }
                _ => None,
            };
            if known_len.is_none() {
                let deref_info: Option<(ConstVal, TypeId)> = match &rv {
                    ConstVal::LocalRef { frame, name, .. } => self
                        .const_env
                        .get(*frame)
                        .and_then(|f| f.get(name))
                        .cloned(),
                    ConstVal::GlobalRef(gid) => self.static_vals.get(gid).map(|v| {
                        let gt = self.globals.get(gid.0 as usize).map_or(TY_UNIT, |g| g.ty);
                        (v.clone(), gt)
                    }),
                    _ => None,
                };
                if let Some((lv, lty)) = deref_info {
                    let linner = self.types.deref_inner(lty).unwrap_or(lty);
                    known_len = match (&lv, self.types.get(linner).clone()) {
                        (ConstVal::Bytes(b), _) => Some(b.len() as u64),
                        (ConstVal::Str(s), _) => Some(s.len() as u64),
                        (_, TypeKind::Array { len, .. }) => Some(len),
                        (ConstVal::Aggregate { bytes, .. }, TypeKind::Slice(_))
                            if bytes.len() >= 16 =>
                        {
                            let mut lb = [0u8; 8];
                            lb.copy_from_slice(&bytes[8..16]);
                            Some(u64::from_le_bytes(lb))
                        }
                        _ => None,
                    };
                }
            }
            if let Some(n) = known_len {
                return if method == "len" {
                    Ok((ConstVal::Int(n as i128), TY_USIZE))
                } else {
                    Ok((ConstVal::Bool(n == 0), TY_BOOL))
                };
            }
        }
        // Builtin float primitive const methods (including auto-deref `&f64`).
        let (flt_rv, flt_rty) = match self.types.get(rty) {
            TypeKind::Ref { inner, .. } if self.types.is_float(*inner) => {
                (self.deref_const_val(&rv, rty), *inner)
            }
            _ => (rv.clone(), rty),
        };
        if let ConstVal::Float(fv) = flt_rv
            && self.types.is_float(flt_rty)
        {
            let is_f32 = matches!(self.types.get(flt_rty), TypeKind::Float(FloatKind::F32));
            let eval_f = |this: &mut Self, idx: usize| -> Result<f64, RustError> {
                let (av, _) = this.eval_const_expr(&args[idx], Some(flt_rty), mod_id, self_ty)?;
                match av {
                    ConstVal::Float(v) => Ok(v),
                    ConstVal::Int(v) => Ok(v as f64),
                    _ => Err(RustError::new(
                        Phase::Sema,
                        expr.span,
                        "expected float argument in const method",
                    )),
                }
            };
            match (method, args.len()) {
                ("clamp", 2) => {
                    let lo = eval_f(self, 0)?;
                    let hi = eval_f(self, 1)?;
                    let res = if is_f32 {
                        (fv as f32).clamp(lo as f32, hi as f32) as f64
                    } else {
                        fv.clamp(lo, hi)
                    };
                    return Ok((ConstVal::Float(res), flt_rty));
                }
                ("min", 1) => {
                    let b = eval_f(self, 0)?;
                    let res = if is_f32 {
                        (fv as f32).min(b as f32) as f64
                    } else {
                        fv.min(b)
                    };
                    return Ok((ConstVal::Float(res), flt_rty));
                }
                ("max", 1) => {
                    let b = eval_f(self, 0)?;
                    let res = if is_f32 {
                        (fv as f32).max(b as f32) as f64
                    } else {
                        fv.max(b)
                    };
                    return Ok((ConstVal::Float(res), flt_rty));
                }
                ("abs", 0) => {
                    let res = if is_f32 {
                        (fv as f32).abs() as f64
                    } else {
                        fv.abs()
                    };
                    return Ok((ConstVal::Float(res), flt_rty));
                }
                ("copysign", 1) => {
                    let b = eval_f(self, 0)?;
                    let res = if is_f32 {
                        (fv as f32).copysign(b as f32) as f64
                    } else {
                        fv.copysign(b)
                    };
                    return Ok((ConstVal::Float(res), flt_rty));
                }
                ("to_bits", 0) => {
                    return if is_f32 {
                        Ok((ConstVal::Int((fv as f32).to_bits() as i128), TY_U32))
                    } else {
                        Ok((ConstVal::Int(fv.to_bits() as i128), TY_U64))
                    };
                }
                ("is_nan", 0) => return Ok((ConstVal::Bool(fv.is_nan()), TY_BOOL)),
                ("is_infinite", 0) => {
                    return Ok((ConstVal::Bool(fv.is_infinite()), TY_BOOL));
                }
                ("is_finite", 0) => return Ok((ConstVal::Bool(fv.is_finite()), TY_BOOL)),
                ("is_sign_positive", 0) => {
                    return Ok((ConstVal::Bool(fv.is_sign_positive()), TY_BOOL));
                }
                ("is_sign_negative", 0) => {
                    return Ok((ConstVal::Bool(fv.is_sign_negative()), TY_BOOL));
                }
                _ => {}
            }
        }
        // Builtin integer primitive const methods (including auto-deref `&u8`).
        let (int_rv, int_rty) = match self.types.get(rty) {
            TypeKind::Ref { inner, .. } if self.types.is_int(*inner) => {
                (self.deref_const_val(&rv, rty), *inner)
            }
            _ => (rv.clone(), rty),
        };
        if let ConstVal::Int(iv) = int_rv
            && self.types.is_int(int_rty)
            && let Some(res) =
                self.eval_const_int_method(iv, int_rty, method, args, mod_id, self_ty, expr.span)?
        {
            return Ok(res);
        }
        let base_ty = match self.types.get(rty) {
            TypeKind::Ref { inner, .. } => *inner,
            _ => rty,
        };
        let prepare_recv = |sema: &mut Self,
                            self_param: Option<&FnParam>,
                            rv: ConstVal,
                            rty: TypeId|
         -> (ConstVal, TypeId, Option<(usize, String)>) {
            match self_param {
                Some(FnParam::SelfParam {
                    is_ref: true,
                    is_mut: true,
                    ..
                }) => {
                    if matches!(rv, ConstVal::LocalRef { .. }) {
                        (rv, rty, None)
                    } else {
                        let recv_e = receiver;
                        if let ExprKind::Path { segs, .. } = &recv_e.kind
                            && segs.len() == 1
                            && let Some((fidx, ety)) = sema
                                .const_env
                                .iter()
                                .enumerate()
                                .rev()
                                .find_map(|(fi, f)| f.get(&segs[0]).map(|(_, t)| (fi, *t)))
                            && !matches!(sema.types.get(ety), TypeKind::Ref { .. })
                        {
                            let ref_ty = sema.types.intern_ref(true, ety);
                            (
                                ConstVal::LocalRef {
                                    frame: fidx,
                                    name: segs[0].clone(),
                                    mutable: true,
                                },
                                ref_ty,
                                None,
                            )
                        } else if !sema.const_env.is_empty() {
                            let top_idx = sema.const_env.len() - 1;
                            let scratch = format!("__const_mut_recv_{top_idx}");
                            let val = if matches!(sema.types.get(rty), TypeKind::Ref { .. }) {
                                sema.deref_const_val(&rv, rty)
                            } else {
                                rv
                            };
                            sema.const_env[top_idx].insert(scratch.clone(), (val, base_ty));
                            let ref_ty = sema.types.intern_ref(true, base_ty);
                            (
                                ConstVal::LocalRef {
                                    frame: top_idx,
                                    name: scratch.clone(),
                                    mutable: true,
                                },
                                ref_ty,
                                Some((top_idx, scratch)),
                            )
                        } else {
                            (rv, rty, None)
                        }
                    }
                }
                Some(FnParam::SelfParam { is_ref: false, .. }) => {
                    if matches!(rv, ConstVal::LocalRef { .. })
                        || matches!(sema.types.get(rty), TypeKind::Ref { .. })
                    {
                        (sema.deref_const_val(&rv, rty), base_ty, None)
                    } else {
                        (rv, rty, None)
                    }
                }
                _ => (rv, rty, None),
            }
        };
        let finish_recv = |sema: &mut Self,
                           wb: Option<(usize, String)>,
                           res: Result<(ConstVal, TypeId), RustError>|
         -> Result<(ConstVal, TypeId), RustError> {
            if let Some((fidx, scratch)) = wb
                && let Some((updated_v, updated_ty)) = sema
                    .const_env
                    .get_mut(fidx)
                    .and_then(|f| f.remove(&scratch))
                && res.is_ok()
            {
                sema.write_const_place(receiver, updated_v, updated_ty, mod_id, self_ty)?;
            }
            res
        };
        if let Some(fid) = self
            .get_inherent_method(rty, method)
            .or_else(|| self.get_inherent_method(base_ty, method))
            && self.const_fns.contains_key(&fid)
        {
            let sp = self
                .const_fns
                .get(&fid)
                .and_then(|(_, _, d)| d.params.first())
                .cloned();
            let (pr, prty, wb) = prepare_recv(self, sp.as_ref(), rv, rty);
            let res =
                self.eval_const_fn_call(fid, Some((pr, prty)), args, mod_id, self_ty, expr.span);
            return finish_recv(self, wb, res);
        }
        if let Some((_, mut subst, fdecl, _, imp_mod, _)) =
            self.find_generic_impl_method(base_ty, method)
            && fdecl.is_const
        {
            if !fdecl.generics.is_empty() {
                for (gp, ga) in fdecl.generics.iter().zip(expr_ty_args.iter()) {
                    match (gp, ga) {
                        (GenericParam::Type(__tp), GenericArg::Type(te))
                            if let TypeGenericParam { name, .. } = __tp.as_ref()
                                && !matches!(te.kind, TypeExprKind::Infer) =>
                        {
                            if let Ok(t) = self.resolve_type(te, mod_id, self_ty) {
                                subst.types.insert(name.clone(), t);
                            }
                        }
                        (GenericParam::Const(__cp), arg) => {
                            let ConstGenericParam { name, ty, .. } = __cp.as_ref();
                            if let Ok(cty) = self.resolve_type(ty, imp_mod, Some(base_ty))
                                && let Ok(v) = self
                                    .eval_generic_const_arg(arg, cty, mod_id, self_ty, expr.span)
                            {
                                subst.consts.insert(name.clone(), (v, cty));
                            }
                        }
                        _ => {}
                    }
                }
                if let (Some(exp), Some(ret_te)) = (expected_ty, &fdecl.ret) {
                    let mut inf_t = subst.types.clone();
                    let mut inf_c = subst.consts.clone();
                    self.unify_type_expr(
                        ret_te,
                        exp,
                        &fdecl.generics,
                        &mut inf_t,
                        &mut inf_c,
                        imp_mod,
                        Some(base_ty),
                    );
                    subst.types = inf_t;
                    subst.consts = inf_c;
                }
            }
            let sp = fdecl.params.first().cloned();
            let (pr, prty, wb) = prepare_recv(self, sp.as_ref(), rv, rty);
            let res = self.eval_const_fn_decl(
                imp_mod,
                Some(base_ty),
                &fdecl,
                Some(subst),
                Some((pr, prty)),
                args,
                mod_id,
                self_ty,
                expr.span,
            );
            return finish_recv(self, wb, res);
        }
        // Before Pass 4 (`resolve_impl_headers`), concrete inherent `const fn`
        // methods still reside in `self.pending_impls` (e.g. `jiff`'s `Constant::bound()`).
        let mut pending_match: Option<(usize, FnDecl)> = None;
        for pi in 0..self.pending_impls.len() {
            if self.pending_impls[pi].block.trait_path.is_some()
                || !self.pending_impls[pi].block.generics.is_empty()
            {
                continue;
            }
            let imp_mod = self.pending_impls[pi].mod_id;
            let has_const_m =
                self.pending_impls[pi].block.items.iter().any(
                    |it| matches!(&it.kind, ItemKind::Fn(f) if f.is_const && f.name == *method),
                );
            if !has_const_m {
                continue;
            }
            let imp_target = self.pending_impls[pi].block.target.clone();
            if self.resolve_type(&imp_target, imp_mod, None).ok() == Some(base_ty)
                && let Some(fdecl) =
                    self.pending_impls[pi]
                        .block
                        .items
                        .iter()
                        .find_map(|it| match &it.kind {
                            ItemKind::Fn(f) if f.is_const && f.name == *method => {
                                Some(f.as_ref().clone())
                            }
                            _ => None,
                        })
            {
                pending_match = Some((imp_mod, fdecl));
                break;
            }
        }
        if let Some((imp_mod, fdecl)) = pending_match {
            let sp = fdecl.params.first().cloned();
            let (pr, prty, wb) = prepare_recv(self, sp.as_ref(), rv, rty);
            let res = self.eval_const_fn_decl(
                imp_mod,
                Some(base_ty),
                &fdecl,
                None,
                Some((pr, prty)),
                args,
                mod_id,
                self_ty,
                expr.span,
            );
            return finish_recv(self, wb, res);
        }
        Err(RustError::new(
            Phase::Sema,
            expr.span,
            format!("method `{method}` is not supported in constant expression"),
        ))
    }
}
