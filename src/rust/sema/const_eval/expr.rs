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
                let ty = match suffix {
                    Some(s) => self.int_suffix_to_type(*s),
                    None => expected_ty.filter(|&t| self.types.is_int(t)).unwrap_or({
                        if *value > i64::MAX as u128 {
                            TY_U128
                        } else if *value > u32::MAX as u128 {
                            TY_I64
                        } else if *value > i32::MAX as u128 {
                            TY_U32
                        } else {
                            TY_I32
                        }
                    }),
                };
                Ok((ConstVal::Int(*value as i128), ty))
            }
            ExprKind::FloatLit { value, suffix, raw } => {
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
                let ptr_ty = self.types.intern_ptr(false, TY_I8);
                Ok((ConstVal::CStr(b.clone()), ptr_ty))
            }
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } => {
                // Associated const on a generic type with turbofish, e.g. `ArrayBuf::<i32, 8>::CAP`.
                if !parent_ty_args.is_empty()
                    && segs.len() >= 2
                    && let Some(gid) =
                        self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
                {
                    let tid = self.instantiate_generic_type(
                        gid,
                        parent_ty_args,
                        mod_id,
                        self_ty,
                        expr.span,
                    )?;
                    let last = segs.last().unwrap();
                    if let Some(cv) = self.resolve_generic_impl_const(tid, last) {
                        return Ok(cv);
                    }
                    if let Some(cv) =
                        self.resolve_trait_assoc_const_in_mod(tid, last, expected_ty, mod_id)
                    {
                        return Ok(cv);
                    }
                    if let TypeKind::Enum(e) = self.types.get(tid).clone()
                        && let Some(v_idx) = e.variants.iter().position(|v| v.name == *last)
                    {
                        let v = &e.variants[v_idx];
                        if v.fields.is_empty() {
                            if !e.has_payload {
                                return Ok((ConstVal::Int(v.discriminant), tid));
                            }
                            if !self.is_const_layout_known(tid) {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "type layout not yet resolved",
                                ));
                            }
                            let mut bytes = vec![0u8; e.size as usize];
                            let mut relocs = Vec::new();
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                v_idx,
                                0,
                                &mut bytes,
                                &mut relocs,
                            );
                            return Ok((ConstVal::Aggregate { bytes, relocs }, tid));
                        }
                    }
                }
                // Check const-fn local variables first.
                if segs.len() == 1
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && let Some((lv, lty)) = self.lookup_const_local(&segs[0])
                {
                    if matches!(lv, ConstVal::UntypedNone)
                        && let Some(exp) = expected_ty
                        && let TypeKind::Enum(e) = self.types.get(exp).clone()
                        && let Some(v_idx) = e
                            .variants
                            .iter()
                            .position(|v| v.name == "None" && v.fields.is_empty())
                    {
                        if !e.has_payload {
                            return Ok((ConstVal::Int(e.variants[v_idx].discriminant), exp));
                        }
                        if !self.is_const_layout_known(exp) {
                            return Err(RustError::new(
                                Phase::Sema,
                                expr.span,
                                "type layout not yet resolved",
                            ));
                        }
                        let mut bytes = vec![0u8; e.size as usize];
                        let mut relocs = Vec::new();
                        encode_enum_tag_or_niche(
                            &self.types,
                            &e,
                            v_idx,
                            0,
                            &mut bytes,
                            &mut relocs,
                        );
                        return Ok((ConstVal::Aggregate { bytes, relocs }, exp));
                    }
                    if let Some(exp) = expected_ty {
                        return self.coerce_const_unsized(lv, lty, exp, expr.span);
                    }
                    return Ok((lv, lty));
                }
                // Builtin `size_of::<T>()` / `align_of::<T>()` is handled in Call;
                // here resolve consts, enum unit variants, functions, and statics.
                if let Some((cv, ty)) = self.resolve_const_path(segs, mod_id, self_ty) {
                    return Ok((cv, ty));
                }
                if !self.layouts_resolved
                    && !self.pending_consts.is_empty()
                    && let Some((cv, ty)) = self.try_eval_pending_const_path(segs, mod_id)
                {
                    return Ok((cv, ty));
                }
                if segs.len() >= 2
                    && let Some(ty) =
                        self.resolve_type_path_or_assoc(&segs[..segs.len() - 1], mod_id, self_ty)
                {
                    let last = segs.last().unwrap();
                    if let Some(cv) = self.resolve_generic_impl_const(ty, last) {
                        return Ok(cv);
                    }
                    if segs.len() == 2
                        && let Some(hints) = self
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned()
                    {
                        for (btid, btargs) in hints {
                            if let Some(cv) = self.resolve_trait_assoc_const_with_args(
                                ty,
                                Some(btid),
                                &btargs,
                                last,
                                expected_ty,
                            ) {
                                return Ok(cv);
                            }
                        }
                    }
                    if segs.len() == 3
                        && let Some(hints) = self
                            .subst_stack
                            .last()
                            .and_then(|s| s.trait_bound_args.get(&segs[0]))
                            .cloned()
                    {
                        for (btid, btargs) in hints {
                            let tr = self.traits[btid.0 as usize].clone();
                            let assoc_bounds = tr.decl.items.iter().find_map(|it| match it {
                                TraitItem::Type {
                                    name,
                                    trait_bound_args,
                                    ..
                                } if name == &segs[1] => Some(trait_bound_args.clone()),
                                _ => None,
                            });
                            if let Some(abounds) = assoc_bounds {
                                let mut tr_subst =
                                    self.subst_stack.last().cloned().unwrap_or_default();
                                let mut ti = 0usize;
                                for gp in &tr.decl.generics {
                                    if let GenericParam::Type { name, .. } = gp {
                                        if let Some(&at) = btargs.get(ti) {
                                            tr_subst.types.insert(name.clone(), at);
                                        }
                                        ti += 1;
                                    }
                                }
                                self.push_subst(tr_subst);
                                let mut resolved_assoc_hints = Vec::new();
                                for (abpath, abargs) in &abounds {
                                    if let Some(abtid) = self.resolve_trait_path(abpath, tr.mod_id)
                                    {
                                        let mut rargs = Vec::new();
                                        let mut ok = true;
                                        for ga in abargs {
                                            if let GenericArg::Type(te) = ga {
                                                if let Ok(rt) =
                                                    self.resolve_type(te, tr.mod_id, self_ty)
                                                {
                                                    rargs.push(rt);
                                                } else {
                                                    ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                        if ok {
                                            resolved_assoc_hints.push((abtid, rargs));
                                        }
                                    }
                                }
                                self.pop_subst();
                                for (abtid, abargs) in resolved_assoc_hints {
                                    if let Some(cv) = self.resolve_trait_assoc_const_with_args(
                                        ty,
                                        Some(abtid),
                                        &abargs,
                                        last,
                                        expected_ty,
                                    ) {
                                        return Ok(cv);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(cv) =
                        self.resolve_trait_assoc_const_in_mod(ty, last, expected_ty, mod_id)
                    {
                        return Ok(cv);
                    }
                }
                if parent_ty_args.is_empty()
                    && segs.len() >= 2
                    && let Some(gid) =
                        self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
                {
                    let tid_opt = expected_ty
                        .filter(|exp| {
                            self.mono_type_origin
                                .get(exp)
                                .is_some_and(|(og, _)| *og == gid)
                        })
                        .or_else(|| {
                            self.instantiate_generic_type(gid, &[], mod_id, self_ty, expr.span)
                                .ok()
                        })
                        .or_else(|| {
                            let exp = expected_ty?;
                            let last = segs.last().unwrap();
                            let unwrapped_gid = self.unwrap_generic_type_alias(gid);
                            let imps = self.generic_impls.clone();
                            for imp in &imps {
                                let TypeExprKind::Path {
                                    segs: tsegs,
                                    args: targs,
                                } = &imp.block.target.kind
                                else {
                                    continue;
                                };
                                let Some(igid) = self.resolve_generic_type_path(tsegs, imp.mod_id)
                                else {
                                    continue;
                                };
                                if self.unwrap_generic_type_alias(igid) != unwrapped_gid {
                                    continue;
                                }
                                let Some(cdecl) =
                                    imp.block.items.iter().find_map(|it| match &it.kind {
                                        ItemKind::Const(c) if c.name == *last => Some(c),
                                        _ => None,
                                    })
                                else {
                                    continue;
                                };
                                let mut inf_types = BTreeMap::new();
                                let mut inf_consts = BTreeMap::new();
                                self.unify_type_expr(
                                    &cdecl.ty,
                                    exp,
                                    &imp.block.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp.mod_id,
                                    None,
                                );
                                if inf_types.is_empty() && inf_consts.is_empty() {
                                    continue;
                                }
                                let sub = crate::rust::sema::generics::SubstEnv {
                                    types: inf_types,
                                    consts: inf_consts,
                                    ..crate::rust::sema::generics::SubstEnv::default()
                                };
                                self.push_subst(sub);
                                let resolved = self.instantiate_generic_type(
                                    gid, targs, imp.mod_id, None, expr.span,
                                );
                                self.pop_subst();
                                if let Ok(tid) = resolved {
                                    return Some(tid);
                                }
                            }
                            None
                        });
                    if let Some(tid) = tid_opt {
                        let last = segs.last().unwrap();
                        if let Some(cv) = self.get_inherent_const(tid, last).cloned() {
                            return Ok(cv);
                        }
                        if let Some(cv) = self.resolve_generic_impl_const(tid, last) {
                            return Ok(cv);
                        }
                        if let Some(cv) =
                            self.resolve_trait_assoc_const_in_mod(tid, last, expected_ty, mod_id)
                        {
                            return Ok(cv);
                        }
                    } else {
                        // Unique inherent const on a specialized instantiation of a generic type
                        // (e.g. `DateTime::UNIX_EPOCH` defined on `impl DateTime<Utc>`).
                        let last = segs.last().unwrap();
                        if let Some(cv) = self.lookup_unique_gid_inherent_const(gid, last) {
                            return Ok(cv);
                        }
                    }
                }
                if let Some((enum_ty, v_idx)) =
                    self.resolve_enum_variant_path(segs, mod_id, self_ty)
                {
                    let e = match self.types.get(enum_ty).clone() {
                        TypeKind::Enum(e) => e,
                        _ => unreachable!(),
                    };
                    let v = &e.variants[v_idx];
                    if !v.fields.is_empty() {
                        if v.is_tuple
                            && let Some(exp) = expected_ty
                            && matches!(self.types.get(exp), TypeKind::FnPtr(_))
                            && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                                enum_ty,
                                Some(v_idx),
                                crate::rust::FileId(0),
                                expr.span,
                            )
                            && fp_ty == exp
                        {
                            return Ok((ConstVal::FnRef(fid), exp));
                        }
                        return Err(RustError::new(
                            Phase::Sema,
                            expr.span,
                            format!("enum variant `{}::{}` requires fields", e.name, v.name),
                        ));
                    }
                    if !e.has_payload {
                        return Ok((ConstVal::Int(v.discriminant), enum_ty));
                    }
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
                    return Ok((ConstVal::Aggregate { bytes, relocs }, enum_ty));
                }
                if let Some((gid, gty)) = self.resolve_static_path(segs, mod_id) {
                    if let Some(cv) = self.static_vals.get(&gid).cloned() {
                        let resolved_ty = if gty == TY_UNIT {
                            self.globals.get(gid.0 as usize).map_or(gty, |g| g.ty)
                        } else {
                            gty
                        };
                        return Ok((cv, resolved_ty));
                    }
                    if let Some(ps) = self
                        .pending_statics
                        .iter()
                        .find(|p| p.global_id == gid)
                        .cloned()
                        && !ps.is_extern
                        && let Some(init_expr) = &ps.decl.init
                        && let Ok(ty) = self.resolve_type(&ps.decl.ty, ps.mod_id, None)
                        && let Ok((cv, _)) =
                            self.eval_const_expr(init_expr, Some(ty), ps.mod_id, None)
                    {
                        self.static_vals.insert(gid, cv.clone());
                        if let Some(g) = self.globals.get_mut(gid.0 as usize) {
                            g.ty = ty;
                        }
                        return Ok((cv, ty));
                    }
                }
                // Generic unit struct with explicit turbofish, e.g. `ConstU32::<3>`.
                if !ty_args.is_empty()
                    && let Some(gid) = self.resolve_generic_type_path(segs, mod_id)
                {
                    let tid =
                        self.instantiate_generic_type(gid, ty_args, mod_id, self_ty, expr.span)?;
                    if let TypeKind::Struct(st) = self.types.get(tid)
                        && st.fields.is_empty()
                    {
                        return Ok((
                            ConstVal::Aggregate {
                                bytes: Vec::new(),
                                relocs: Vec::new(),
                            },
                            tid,
                        ));
                    }
                }
                // Unit enum variant or ZST unit struct guided by `expected_ty` (e.g. `None`, `UnsafeEnum::VariantSafe`, `PhantomData`).
                if let Some(exp) = expected_ty
                    && let Some(last) = segs.last()
                {
                    match self.types.get(exp).clone() {
                        TypeKind::Enum(e) => {
                            let enum_matches = segs.len() == 1
                                || segs[segs.len() - 2] == e.name
                                || self.mono_type_origin.get(&exp).is_some_and(|(gid, _)| {
                                    self.generic_types[gid.0 as usize].name == segs[segs.len() - 2]
                                });
                            if enum_matches
                                && let Some(v_idx) = e
                                    .variants
                                    .iter()
                                    .position(|v| v.name == *last && v.fields.is_empty())
                            {
                                if !e.has_payload {
                                    return Ok((
                                        ConstVal::Int(e.variants[v_idx].discriminant),
                                        exp,
                                    ));
                                }
                                if !self.is_const_layout_known(exp) {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        expr.span,
                                        "type layout not yet resolved",
                                    ));
                                }
                                let mut bytes = vec![0u8; e.size as usize];
                                let mut relocs = Vec::new();
                                encode_enum_tag_or_niche(
                                    &self.types,
                                    &e,
                                    v_idx,
                                    0,
                                    &mut bytes,
                                    &mut relocs,
                                );
                                return Ok((ConstVal::Aggregate { bytes, relocs }, exp));
                            }
                        }
                        TypeKind::Struct(s) if s.fields.is_empty() => {
                            let st_matches = *last == s.name
                                || self.mono_type_origin.get(&exp).is_some_and(|(gid, _)| {
                                    self.generic_types[gid.0 as usize].name == *last
                                });
                            if st_matches {
                                return Ok((
                                    ConstVal::Aggregate {
                                        bytes: Vec::new(),
                                        relocs: Vec::new(),
                                    },
                                    exp,
                                ));
                            }
                        }
                        _ => {}
                    }
                }
                // Unannotated `None` inside a `const fn` (e.g. `let mut script = None;`).
                if expected_ty.is_none()
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                    && segs.last().map(String::as_str) == Some("None")
                    && (segs.len() == 1
                        || segs.get(segs.len().wrapping_sub(2)).map(String::as_str)
                            == Some("Option"))
                {
                    return Ok((ConstVal::UntypedNone, TY_UNIT));
                }
                if let Some(tid) = self.resolve_type_path(segs, mod_id, self_ty)
                    && ((self.layouts_resolved
                        && matches!(self.types.get(tid), TypeKind::Struct(s) if s.fields.is_empty()))
                        || (!self.layouts_resolved && self.is_pending_unit_struct(tid)))
                {
                    return Ok((
                        ConstVal::Aggregate {
                            bytes: Vec::new(),
                            relocs: Vec::new(),
                        },
                        tid,
                    ));
                }
                if let Some(gid) = self.resolve_generic_type_path(segs, mod_id)
                    && matches!(
                        &self.generic_types[gid.0 as usize].kind,
                        crate::rust::sema::generics::GenericTypeKind::Struct(sd)
                            if matches!(sd.kind, StructKind::Unit)
                    )
                    && let Ok(tid) =
                        self.instantiate_generic_type(gid, ty_args, mod_id, self_ty, expr.span)
                {
                    return Ok((
                        ConstVal::Aggregate {
                            bytes: Vec::new(),
                            relocs: Vec::new(),
                        },
                        tid,
                    ));
                }
                if segs.last().map(String::as_str) == Some("PhantomData") {
                    let pt = expected_ty.unwrap_or(TY_UNIT);
                    return Ok((
                        ConstVal::Aggregate {
                            bytes: Vec::new(),
                            relocs: Vec::new(),
                        },
                        pt,
                    ));
                }
                if let Some(fid) = self.resolve_fn_path(segs, mod_id, self_ty) {
                    let f = &self.fn_sigs[fid.0 as usize];
                    let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok((ConstVal::FnRef(fid), fp_ty));
                }
                if let Some(eid) = self.resolve_extern_fn_path(segs, mod_id) {
                    let ef = &self.extern_fns[eid.0 as usize];
                    let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                        params: ef.params.clone(),
                        ret: ef.ret,
                        is_c_abi: true,
                        is_variadic: ef.is_variadic,
                    });
                    return Ok((ConstVal::ExternFnRef(eid), fp_ty));
                }
                // Tuple enum variant or tuple struct constructor used as a `fn(...) -> ...` value
                // in const/static context (e.g. `const CREATE: fn(Span) -> AttributeKind = AttributeKind::NonExhaustive;`).
                if let Some(exp) = expected_ty
                    && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
                {
                    if let Some((enum_ty, v_idx)) =
                        self.resolve_enum_variant_path(segs, mod_id, self_ty)
                        && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                            enum_ty,
                            Some(v_idx),
                            crate::rust::FileId(0),
                            expr.span,
                        )
                        && fp_ty == exp
                    {
                        return Ok((ConstVal::FnRef(fid), exp));
                    }
                    if let Some(st_ty) = self.resolve_type_path(segs, mod_id, self_ty)
                        && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                            st_ty,
                            None,
                            crate::rust::FileId(0),
                            expr.span,
                        )
                        && fp_ty == exp
                    {
                        return Ok((ConstVal::FnRef(fid), exp));
                    }
                    if segs.len() >= 2
                        && let Some((egid, v_idx)) =
                            self.resolve_generic_enum_variant_path(segs, mod_id)
                        && let Some(orig_gid) = self.mono_type_origin.get(&fp.ret).map(|(g, _)| *g)
                        && self.unwrap_generic_type_alias(egid) == orig_gid
                        && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                            fp.ret,
                            Some(v_idx),
                            crate::rust::FileId(0),
                            expr.span,
                        )
                        && fp_ty == exp
                    {
                        return Ok((ConstVal::FnRef(fid), exp));
                    }
                    if let Some(sgid) = self.resolve_generic_type_path(segs, mod_id)
                        && let Some(orig_gid) = self.mono_type_origin.get(&fp.ret).map(|(g, _)| *g)
                        && self.unwrap_generic_type_alias(sgid) == orig_gid
                        && let Some((fid, fp_ty)) = self.synthesize_tuple_ctor_fn_id(
                            fp.ret,
                            None,
                            crate::rust::FileId(0),
                            expr.span,
                        )
                        && fp_ty == exp
                    {
                        return Ok((ConstVal::FnRef(fid), exp));
                    }
                }
                // Trait method or associated function passed as a `fn(...) -> ...` value in
                // const/static context (e.g. `static X: Lazy<T> = Lazy::new(Default::default)`).
                if segs.len() >= 2
                    && let Some(exp) = expected_ty
                    && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
                    && let Some(trait_id) = self.resolve_trait_path(&segs[..segs.len() - 1], mod_id)
                {
                    let mname = segs.last().unwrap();
                    let mut cands = Vec::new();
                    if fp.params.is_empty() {
                        cands.push(fp.ret);
                    } else {
                        cands.push(fp.params[0]);
                        if let Some(inner) = self.types.deref_inner(fp.params[0]) {
                            cands.push(inner);
                        }
                        cands.push(fp.ret);
                    }
                    for cand in cands {
                        if let Some((impl_idx, impl_subst, fdecl, fattrs, fn_mod, fn_file)) =
                            self.find_trait_impl_method(cand, mname, Some(trait_id))
                            && fdecl.generics.is_empty()
                        {
                            let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
                            let mut mono_args = Vec::with_capacity(impl_generics.len());
                            for gp in &impl_generics {
                                match gp {
                                    GenericParam::Type { name, .. } => {
                                        if let Some(&tid) = impl_subst.types.get(name) {
                                            mono_args.push(
                                                crate::rust::sema::generics::MonoArg::Type(tid),
                                            );
                                        }
                                    }
                                    GenericParam::Const { name, .. } => {
                                        if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                            mono_args.push(
                                                crate::rust::sema::generics::MonoArg::Const(val),
                                            );
                                        }
                                    }
                                }
                            }
                            let fid = self.instantiate_mono_fn(
                                crate::rust::sema::generics::MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: mname.clone(),
                                },
                                mono_args,
                                fn_mod,
                                fn_file,
                                Some(cand),
                                &fdecl,
                                &fattrs,
                                impl_subst,
                                expr.span,
                            )?;
                            return Ok((ConstVal::FnRef(fid), exp));
                        }
                    }
                }
                // Generic-impl associated function item passed as a `fn(...) -> ...` value in
                // const/static context (e.g. `RawWakerVTable::new(Self::clone_waker, ...)` or
                // `WorkerBuilder::new::<T>`).
                if segs.len() >= 2
                    && let Some(parent_ty) =
                        self.resolve_type_path_or_assoc(&segs[..segs.len() - 1], mod_id, self_ty)
                    && let Some((impl_idx, mut impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                        self.find_generic_impl_method(parent_ty, segs.last().unwrap())
                    && (fdecl.generics.is_empty() || !ty_args.is_empty())
                {
                    let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
                    let mut mono_args =
                        Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
                    for gp in &impl_generics {
                        match gp {
                            GenericParam::Type { name, .. } => {
                                if let Some(&tid) = impl_subst.types.get(name) {
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                                }
                            }
                            GenericParam::Const { name, .. } => {
                                if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                    mono_args
                                        .push(crate::rust::sema::generics::MonoArg::Const(val));
                                }
                            }
                        }
                    }
                    let mut fn_args_ok = true;
                    if !fdecl.generics.is_empty() {
                        let mut ti = 0usize;
                        for gp in &fdecl.generics {
                            match gp {
                                GenericParam::Type { name, default, .. } => {
                                    let resolved = match ty_args.get(ti) {
                                        Some(GenericArg::Type(te)) => {
                                            ti += 1;
                                            self.resolve_type(te, mod_id, self_ty).ok()
                                        }
                                        None => default.as_ref().and_then(|d| {
                                            self.resolve_type(d, imp_mod, Some(parent_ty)).ok()
                                        }),
                                        _ => None,
                                    };
                                    if let Some(tid) = resolved {
                                        impl_subst.types.insert(name.clone(), tid);
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Type(tid));
                                    } else {
                                        fn_args_ok = false;
                                        break;
                                    }
                                }
                                GenericParam::Const {
                                    name, ty, default, ..
                                } => {
                                    let cty = match self.resolve_type(ty, imp_mod, Some(parent_ty))
                                    {
                                        Ok(c) => c,
                                        Err(_) => {
                                            fn_args_ok = false;
                                            break;
                                        }
                                    };
                                    let resolved = match ty_args.get(ti) {
                                        Some(ga @ GenericArg::Const(_)) => {
                                            ti += 1;
                                            self.eval_generic_const_arg(
                                                ga, cty, mod_id, self_ty, expr.span,
                                            )
                                            .ok()
                                        }
                                        None => default.as_ref().and_then(|de| {
                                            self.eval_const_expr(
                                                de,
                                                Some(cty),
                                                imp_mod,
                                                Some(parent_ty),
                                            )
                                            .ok()
                                            .and_then(|(cv, _)| cv.as_i128())
                                        }),
                                        _ => None,
                                    };
                                    if let Some(val) = resolved {
                                        impl_subst.consts.insert(name.clone(), (val, cty));
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Const(val));
                                    } else {
                                        fn_args_ok = false;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if fn_args_ok {
                        let fid = self.instantiate_mono_fn(
                            crate::rust::sema::generics::MonoFnKey::ImplMethod {
                                impl_idx,
                                method_name: segs.last().unwrap().clone(),
                            },
                            mono_args,
                            imp_mod,
                            imp_file,
                            Some(parent_ty),
                            &fdecl,
                            &fattrs,
                            impl_subst,
                            expr.span,
                        )?;
                        let f = &self.fn_sigs[fid.0 as usize];
                        let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                            params: f.params.clone(),
                            ret: f.ret,
                            is_c_abi: f.is_c_abi,
                            is_variadic: false,
                        });
                        return Ok((ConstVal::FnRef(fid), fp_ty));
                    }
                }
                // Trait associated function referenced as a function pointer in const/static
                // context (e.g. `A::relative_path`, `A::url` inside `const fn erase<A: ArtifactId>`).
                if segs.len() >= 2
                    && let Some(parent_ty) =
                        self.resolve_type_path_or_assoc(&segs[..segs.len() - 1], mod_id, self_ty)
                {
                    let mname = segs.last().unwrap();
                    let bound_tids: Vec<(crate::rust::sema::TraitId, Vec<TypeId>)> =
                        if segs.len() == 2 {
                            self.subst_stack
                                .last()
                                .and_then(|s| s.trait_bound_args.get(&segs[0]))
                                .cloned()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        };
                    let found_tm = bound_tids
                        .iter()
                        .find_map(|(btid, bargs)| {
                            self.find_trait_impl_method_with_trait_args(
                                parent_ty,
                                mname,
                                Some(*btid),
                                bargs,
                            )
                        })
                        .or_else(|| self.find_trait_impl_method(parent_ty, mname, None));
                    if let Some((impl_idx, mut impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                        found_tm
                        && (fdecl.generics.is_empty() || !ty_args.is_empty())
                    {
                        let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
                        let mut mono_args =
                            Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
                        for gp in &impl_generics {
                            match gp {
                                GenericParam::Type { name, .. } => {
                                    if let Some(&tid) = impl_subst.types.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Type(tid));
                                    }
                                }
                                GenericParam::Const { name, .. } => {
                                    if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Const(val));
                                    }
                                }
                            }
                        }
                        let mut fn_args_ok = true;
                        if !fdecl.generics.is_empty() {
                            let mut ti = 0usize;
                            for gp in &fdecl.generics {
                                match gp {
                                    GenericParam::Type { name, default, .. } => {
                                        let resolved = match ty_args.get(ti) {
                                            Some(GenericArg::Type(te)) => {
                                                ti += 1;
                                                self.resolve_type(te, mod_id, self_ty).ok()
                                            }
                                            None => default.as_ref().and_then(|d| {
                                                self.resolve_type(d, imp_mod, Some(parent_ty)).ok()
                                            }),
                                            _ => None,
                                        };
                                        if let Some(tid) = resolved {
                                            impl_subst.types.insert(name.clone(), tid);
                                            mono_args.push(
                                                crate::rust::sema::generics::MonoArg::Type(tid),
                                            );
                                        } else {
                                            fn_args_ok = false;
                                            break;
                                        }
                                    }
                                    GenericParam::Const {
                                        name, ty, default, ..
                                    } => {
                                        let Ok(cty) =
                                            self.resolve_type(ty, imp_mod, Some(parent_ty))
                                        else {
                                            fn_args_ok = false;
                                            break;
                                        };
                                        let resolved = match ty_args.get(ti) {
                                            Some(ga @ GenericArg::Const(_)) => {
                                                ti += 1;
                                                self.eval_generic_const_arg(
                                                    ga, cty, mod_id, self_ty, expr.span,
                                                )
                                                .ok()
                                            }
                                            None => default.as_ref().and_then(|de| {
                                                self.eval_const_expr(
                                                    de,
                                                    Some(cty),
                                                    imp_mod,
                                                    Some(parent_ty),
                                                )
                                                .ok()
                                                .and_then(|(cv, _)| cv.as_i128())
                                            }),
                                            _ => None,
                                        };
                                        if let Some(val) = resolved {
                                            impl_subst.consts.insert(name.clone(), (val, cty));
                                            mono_args.push(
                                                crate::rust::sema::generics::MonoArg::Const(val),
                                            );
                                        } else {
                                            fn_args_ok = false;
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        if fn_args_ok {
                            let fid = self.instantiate_mono_fn(
                                crate::rust::sema::generics::MonoFnKey::TraitMethod {
                                    impl_idx,
                                    method_name: mname.clone(),
                                },
                                mono_args,
                                imp_mod,
                                imp_file,
                                Some(parent_ty),
                                &fdecl,
                                &fattrs,
                                impl_subst,
                                expr.span,
                            )?;
                            let f = &self.fn_sigs[fid.0 as usize];
                            let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                                params: f.params.clone(),
                                ret: f.ret,
                                is_c_abi: f.is_c_abi,
                                is_variadic: false,
                            });
                            return Ok((ConstVal::FnRef(fid), fp_ty));
                        }
                    }
                }
                // Generic function item referenced as a function pointer in const/static context
                // (e.g. `__arc_waker_clone::<W>`, `write_field_dyn::<T, R, E>`).
                if let Some(gfid) = self.resolve_generic_fn_path(segs, mod_id) {
                    let tpl = self.generic_fns[gfid.0 as usize].clone();
                    let mut inf_types = alloc::collections::BTreeMap::new();
                    let mut inf_consts = alloc::collections::BTreeMap::new();
                    for (gp, ga) in tpl.decl.generics.iter().zip(ty_args.iter()) {
                        match gp {
                            GenericParam::Type { name, .. } => {
                                if let GenericArg::Type(te) = ga
                                    && matches!(te.kind, TypeExprKind::Infer)
                                {
                                    continue;
                                }
                                if let Ok(tid) =
                                    self.eval_generic_type_arg(ga, mod_id, self_ty, expr.span)
                                {
                                    inf_types.insert(name.clone(), tid);
                                }
                            }
                            GenericParam::Const { name, ty, .. } => {
                                if let Ok(cty) = self.resolve_type(ty, tpl.mod_id, None)
                                    && let Ok(val) = self
                                        .eval_generic_const_arg(ga, cty, mod_id, self_ty, expr.span)
                                {
                                    inf_consts.insert(name.clone(), (val, cty));
                                }
                            }
                        }
                    }
                    if let Some(exp) = expected_ty
                        && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
                    {
                        for (p, &pt) in tpl.decl.params.iter().zip(fp.params.iter()) {
                            if let FnParam::Typed { ty, .. } = p {
                                self.unify_type_expr(
                                    ty,
                                    pt,
                                    &tpl.decl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    tpl.mod_id,
                                    None,
                                );
                            }
                        }
                        if let Some(ret_te) = &tpl.decl.ret {
                            self.unify_type_expr(
                                ret_te,
                                fp.ret,
                                &tpl.decl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                tpl.mod_id,
                                None,
                            );
                        }
                    }
                    let mut fn_subst = crate::rust::sema::generics::SubstEnv::default();
                    let mut mono_args = Vec::with_capacity(tpl.decl.generics.len());
                    let mut all_bound = true;
                    for gp in &tpl.decl.generics {
                        match gp {
                            GenericParam::Type { name, default, .. } => {
                                if let Some(&tid) = inf_types.get(name) {
                                    fn_subst.types.insert(name.clone(), tid);
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                                } else if let Some(dte) = default {
                                    self.push_subst(fn_subst.clone());
                                    let r = self.resolve_type(dte, tpl.mod_id, None);
                                    self.pop_subst();
                                    if let Ok(tid) = r {
                                        fn_subst.types.insert(name.clone(), tid);
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Type(tid));
                                    } else {
                                        all_bound = false;
                                        break;
                                    }
                                } else {
                                    all_bound = false;
                                    break;
                                }
                            }
                            GenericParam::Const { name, .. } => {
                                if let Some(&(val, cty)) = inf_consts.get(name) {
                                    fn_subst.consts.insert(name.clone(), (val, cty));
                                    mono_args
                                        .push(crate::rust::sema::generics::MonoArg::Const(val));
                                } else {
                                    all_bound = false;
                                    break;
                                }
                            }
                        }
                    }
                    if all_bound {
                        self.bind_generic_trait_bound_args(
                            &tpl.decl.generics,
                            tpl.mod_id,
                            None,
                            &mut fn_subst,
                        );
                    }
                    if all_bound
                        && let Ok(fid) = self.instantiate_mono_fn(
                            crate::rust::sema::generics::MonoFnKey::Free(gfid),
                            mono_args,
                            tpl.mod_id,
                            tpl.file,
                            None,
                            &tpl.decl,
                            &tpl.attrs,
                            fn_subst,
                            expr.span,
                        )
                    {
                        let f = &self.fn_sigs[fid.0 as usize];
                        let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                            params: f.params.clone(),
                            ret: f.ret,
                            is_c_abi: f.is_c_abi,
                            is_variadic: false,
                        });
                        return Ok((ConstVal::FnRef(fid), fp_ty));
                    }
                }
                // Associated function on an unspecialized generic type inferred from an
                // expected `fn(...) -> ...` type (e.g. `LazyLock::new(Vec::new)`).
                if segs.len() >= 2
                    && let Some(exp) = expected_ty
                    && let TypeKind::FnPtr(fp) = self.types.get(exp).clone()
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
                    let mut parent_ty = None;
                    for cand in core::iter::once(fp.ret).chain(fp.params.iter().copied()) {
                        let base = self.types.deref_inner(cand).unwrap_or(cand);
                        if self
                            .mono_type_origin
                            .get(&base)
                            .is_some_and(|(og, _)| *og == gid)
                        {
                            parent_ty = Some(base);
                            break;
                        }
                    }
                    if let Some(parent_ty) = parent_ty
                        && let Some((impl_idx, mut impl_subst, fdecl, fattrs, imp_mod, imp_file)) =
                            self.find_generic_impl_method(parent_ty, segs.last().unwrap())
                    {
                        let impl_generics = self.generic_impls[impl_idx].block.generics.clone();
                        let mut mono_args =
                            Vec::with_capacity(impl_generics.len() + fdecl.generics.len());
                        let mut all_ok = true;
                        for gp in &impl_generics {
                            match gp {
                                GenericParam::Type { name, .. } => {
                                    if let Some(&tid) = impl_subst.types.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Type(tid));
                                    } else {
                                        all_ok = false;
                                    }
                                }
                                GenericParam::Const { name, .. } => {
                                    if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Const(val));
                                    } else {
                                        all_ok = false;
                                    }
                                }
                            }
                        }
                        if all_ok && !fdecl.generics.is_empty() {
                            let mut inf_types = impl_subst.types.clone();
                            let mut inf_consts = impl_subst.consts.clone();
                            for (p, &pt) in fdecl.params.iter().zip(fp.params.iter()) {
                                if let FnParam::Typed { ty, .. } = p {
                                    self.unify_type_expr(
                                        ty,
                                        pt,
                                        &fdecl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        imp_mod,
                                        Some(parent_ty),
                                    );
                                }
                            }
                            if let Some(ret_te) = &fdecl.ret {
                                self.unify_type_expr(
                                    ret_te,
                                    fp.ret,
                                    &fdecl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    imp_mod,
                                    Some(parent_ty),
                                );
                            }
                            for gp in &fdecl.generics {
                                match gp {
                                    GenericParam::Type { name, .. } => {
                                        if let Some(&tid) = inf_types.get(name) {
                                            impl_subst.types.insert(name.clone(), tid);
                                            mono_args.push(
                                                crate::rust::sema::generics::MonoArg::Type(tid),
                                            );
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                    GenericParam::Const { name, .. } => {
                                        if let Some(&(val, cty)) = inf_consts.get(name) {
                                            impl_subst.consts.insert(name.clone(), (val, cty));
                                            mono_args.push(
                                                crate::rust::sema::generics::MonoArg::Const(val),
                                            );
                                        } else {
                                            all_ok = false;
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        if all_ok
                            && let Ok(fid) = self.instantiate_mono_fn(
                                crate::rust::sema::generics::MonoFnKey::ImplMethod {
                                    impl_idx,
                                    method_name: segs.last().unwrap().clone(),
                                },
                                mono_args,
                                imp_mod,
                                imp_file,
                                Some(parent_ty),
                                &fdecl,
                                &fattrs,
                                impl_subst,
                                expr.span,
                            )
                        {
                            let f = &self.fn_sigs[fid.0 as usize];
                            let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                                params: f.params.clone(),
                                ret: f.ret,
                                is_c_abi: f.is_c_abi,
                                is_variadic: false,
                            });
                            return Ok((ConstVal::FnRef(fid), fp_ty));
                        }
                    }
                }
                Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    format!("cannot evaluate `{}` in constant context", segs.join("::")),
                ))
            }
            ExprKind::QualifiedPath {
                self_ty: qself,
                trait_path,
                trait_args,
                item,
                ..
            } => {
                let concrete = self.resolve_type(qself, mod_id, self_ty)?;
                let req_trait = trait_path
                    .as_ref()
                    .and_then(|tp| self.resolve_trait_path(tp, mod_id));
                let mut resolved_targs = Vec::new();
                for ga in trait_args {
                    if let GenericArg::Type(te) = ga
                        && let Ok(t) = self.resolve_type(te, mod_id, self_ty)
                    {
                        resolved_targs.push(t);
                    }
                }
                if req_trait.is_none()
                    && resolved_targs.is_empty()
                    && let Some(ty_hints) = self
                        .subst_stack
                        .last()
                        .and_then(|s| s.ty_trait_bound_args.get(&concrete))
                        .cloned()
                {
                    for (btid, bargs) in ty_hints {
                        if let Some(cv) = self.resolve_trait_assoc_const_with_args(
                            concrete,
                            Some(btid),
                            &bargs,
                            item,
                            expected_ty,
                        ) {
                            return Ok(cv);
                        }
                    }
                }
                if let Some(cv) = self.resolve_trait_assoc_const_with_args(
                    concrete,
                    req_trait,
                    &resolved_targs,
                    item,
                    expected_ty,
                ) {
                    return Ok(cv);
                }
                if let Some((impl_idx, impl_subst, fdecl, fattrs, imp_mod, imp_file)) = self
                    .find_trait_impl_method_with_trait_args(
                        concrete,
                        item,
                        req_trait,
                        &resolved_targs,
                    )
                    && fdecl.generics.is_empty()
                {
                    let impl_generics = self.trait_impls[impl_idx].block.generics.clone();
                    let mut mono_args = Vec::with_capacity(impl_generics.len());
                    for gp in &impl_generics {
                        match gp {
                            GenericParam::Type { name, .. } => {
                                if let Some(&tid) = impl_subst.types.get(name) {
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(tid));
                                }
                            }
                            GenericParam::Const { name, .. } => {
                                if let Some(&(val, _)) = impl_subst.consts.get(name) {
                                    mono_args
                                        .push(crate::rust::sema::generics::MonoArg::Const(val));
                                }
                            }
                        }
                    }
                    let fid = self.instantiate_mono_fn(
                        crate::rust::sema::generics::MonoFnKey::TraitMethod {
                            impl_idx,
                            method_name: item.clone(),
                        },
                        mono_args,
                        imp_mod,
                        imp_file,
                        Some(concrete),
                        &fdecl,
                        &fattrs,
                        impl_subst,
                        expr.span,
                    )?;
                    let f = &self.fn_sigs[fid.0 as usize];
                    let fp_ty = self.types.intern_fn_ptr(FnPtrType {
                        params: f.params.clone(),
                        ret: f.ret,
                        is_c_abi: f.is_c_abi,
                        is_variadic: false,
                    });
                    return Ok((ConstVal::FnRef(fid), fp_ty));
                }
                Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    format!(
                        "cannot evaluate qualified path `{}::{item}` in constant context",
                        self.types.type_name(concrete)
                    ),
                ))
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
                // Handle `<[T]>::len(slice_or_arr_ref)` and `<T>::const_fn(args)` in const expressions.
                if let ExprKind::QualifiedPath {
                    self_ty: qself,
                    trait_path: None,
                    item,
                    ty_args: q_ty_args,
                    ..
                } = &callee.kind
                    && let Ok(qt) = self.resolve_type(qself, mod_id, self_ty)
                {
                    if item == "len"
                        && args.len() == 1
                        && matches!(self.types.get(qt), TypeKind::Slice(_))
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
                        let takes_self =
                            matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }));
                        if takes_self && !args.is_empty() {
                            let (rv, rty) =
                                self.eval_const_expr(&args[0], Some(qt), mod_id, self_ty)?;
                            return self.eval_const_fn_call(
                                fid,
                                Some((rv, rty)),
                                &args[1..],
                                mod_id,
                                self_ty,
                                expr.span,
                            );
                        }
                        return self
                            .eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
                    }
                    if let Some((impl_idx, imp_subst, fdecl, _, imp_mod, _)) =
                        self.find_generic_impl_method(qt, item)
                        && fdecl.is_const
                    {
                        let takes_self =
                            matches!(fdecl.params.first(), Some(FnParam::SelfParam { .. }));
                        if takes_self && !args.is_empty() {
                            let (rv, rty) =
                                self.eval_const_expr(&args[0], Some(qt), mod_id, self_ty)?;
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
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && segs.len() >= 2
                    && segs[segs.len() - 2] == "TypeId"
                    && segs.last().map(String::as_str) == Some("of")
                    && ty_args.len() == 1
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
                    let tid =
                        self.eval_generic_type_arg(&ty_args[0], mod_id, self_ty, expr.span)?;
                    return Ok((
                        ConstVal::Aggregate {
                            bytes: u64::from(tid.0).to_le_bytes().to_vec(),
                            relocs: Vec::new(),
                        },
                        type_id_ty,
                    ));
                }
                // Handle `size_of::<T>()`, `align_of::<T>()`, `needs_drop::<T>()`, `variant_count::<T>()`.
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && let Some(last) = segs.last()
                    && (last == "size_of"
                        || last == "align_of"
                        || last == "needs_drop"
                        || last == "variant_count")
                    && ty_args.len() == 1
                    && args.is_empty()
                {
                    let tid =
                        self.eval_generic_type_arg(&ty_args[0], mod_id, self_ty, expr.span)?;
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
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && let Some(last) = segs.last()
                    && (last == "size_of_val" || last == "align_of_val")
                    && ty_args.len() <= 1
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
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ..
                } = &callee.kind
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
                    let (cv, arg_ty) =
                        self.eval_const_expr(&args[0], inner_hint, mod_id, self_ty)?;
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
                                    super::encode_enum_tag_or_niche(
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
                                super::encode_enum_tag_or_niche(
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
                // Handle `core::mem::transmute` in const context.
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && segs.last().is_some_and(|s| s == "transmute")
                    && args.len() == 1
                {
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
                                Some(self.eval_generic_type_arg(
                                    &ty_args[0],
                                    mod_id,
                                    self_ty,
                                    expr.span,
                                )?)
                            },
                            if is_infer(&ty_args[1]) {
                                expected_ty
                            } else {
                                Some(self.eval_generic_type_arg(
                                    &ty_args[1],
                                    mod_id,
                                    self_ty,
                                    expr.span,
                                )?)
                            },
                        ),
                        0 => (None, expected_ty),
                        _ => (None, None),
                    };
                    if let Some(dst) = dst_ty {
                        let (cv, src_ty) =
                            self.eval_const_expr(&args[0], src_hint, mod_id, self_ty)?;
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
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && segs
                        .last()
                        .is_some_and(|s| s == "zeroed" || s == "conjure_zst")
                    && args.is_empty()
                {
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
                if let ExprKind::Path { segs, ty_args, .. } = &callee.kind
                    && let Some(last) = segs.last()
                    && (last == "null" || last == "null_mut")
                    && args.is_empty()
                {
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
                    let (lv, _) =
                        self.eval_const_expr(&args[1], Some(TY_USIZE), mod_id, self_ty)?;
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
                if let ExprKind::Path {
                    segs,
                    parent_ty_args,
                    ty_args,
                } = &callee.kind
                {
                    let _ = parent_ty_args;
                    // `CStr::from_bytes_with_nul_unchecked` / `CStr::from_bytes_with_nul`.
                    if args.len() == 1
                        && matches!(
                            segs.last().map(String::as_str),
                            Some("from_bytes_with_nul_unchecked" | "from_bytes_with_nul")
                        )
                        && (segs.len() == 1
                            || segs.get(segs.len().wrapping_sub(2)).map(String::as_str)
                                == Some("CStr"))
                    {
                        let is_checked =
                            segs.last().map(String::as_str) == Some("from_bytes_with_nul");
                        let u8_slice = self.types.intern_slice(TY_U8);
                        let u8_sref = self.types.intern_ref(false, u8_slice);
                        let (av, aty) =
                            self.eval_const_expr(&args[0], Some(u8_sref), mod_id, self_ty)?;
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
                                        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12],
                                        bytes[13], bytes[14], bytes[15],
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
                                let valid = bytes.last() == Some(&0)
                                    && !bytes[..bytes.len() - 1].contains(&0);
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
                            || segs.get(segs.len().wrapping_sub(2)).map(String::as_str)
                                == Some("str"))
                    {
                        let is_checked = segs.last().map(String::as_str) == Some("from_utf8");
                        let u8_slice = self.types.intern_slice(TY_U8);
                        let u8_sref = self.types.intern_ref(false, u8_slice);
                        let (av, aty) =
                            self.eval_const_expr(&args[0], Some(u8_sref), mod_id, self_ty)?;
                        let extracted = match &av {
                            ConstVal::Bytes(b) => Some(b.clone()),
                            ConstVal::Str(s) => Some(s.as_bytes().to_vec()),
                            ConstVal::Aggregate { bytes, relocs } => {
                                if self.types.is_fat_ptr(aty) && bytes.len() == 16 {
                                    let len = u64::from_le_bytes([
                                        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12],
                                        bytes[13], bytes[14], bytes[15],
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
                                            (start <= rbytes.len())
                                                .then(|| rbytes[start..].to_vec())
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
                                && let Some(&utf8_err_ty) =
                                    self.modules[str_mod].types.get("Utf8Error")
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
                                let (v_idx, payload_cv, payload_ty) =
                                    match core::str::from_utf8(&bytes) {
                                        Ok(s) => {
                                            let vi = e.variants.iter().position(|v| {
                                                v.name == "Ok" && v.fields.len() == 1
                                            });
                                            (vi, ConstVal::Str(String::from(s)), TY_STR_REF)
                                        }
                                        Err(err) => {
                                            let vi = e.variants.iter().position(|v| {
                                                v.name == "Err" && v.fields.len() == 1
                                            });
                                            let esz = self.types.size_of(utf8_err_ty) as usize;
                                            let mut eb = vec![0u8; esz];
                                            let mut er = Vec::new();
                                            if let TypeKind::Struct(st) =
                                                self.types.get(utf8_err_ty).clone()
                                                && let Some(f0) = st.fields.first()
                                            {
                                                let off = f0.offset as usize;
                                                let fsz = self.types.size_of(f0.ty) as usize;
                                                if off + fsz <= eb.len() {
                                                    ConstVal::Int(err.valid_up_to() as i128)
                                                        .encode(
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
                        let (av, _) =
                            self.eval_const_expr(&args[0], Some(arr_ty), mod_id, self_ty)?;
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
                                        self.generic_types[gid.0 as usize].name
                                            == segs[segs.len() - 2]
                                    });
                                if matches
                                    && let Some(vi) =
                                        e.variants.iter().position(|v| v.name == *last)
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
                        encode_enum_tag_or_niche(
                            &self.types,
                            &e,
                            v_idx,
                            0,
                            &mut bytes,
                            &mut relocs,
                        );
                        for (arg, fi) in args.iter().zip(fields.iter()) {
                            let (av, av_ty) =
                                self.eval_const_expr(arg, Some(fi.ty), mod_id, self_ty)?;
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
                            || segs.get(segs.len().wrapping_sub(2)).map(String::as_str)
                                == Some("Option"))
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
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                v_idx,
                                0,
                                &mut bytes,
                                &mut relocs,
                            );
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
                    let resolved_struct_ty =
                        self.resolve_type_path(segs, mod_id, self_ty).or_else(|| {
                            let gid = self.resolve_generic_type_path(segs, mod_id)?;
                            if !ty_args.is_empty()
                                && let Ok(inst) = self.instantiate_generic_type(
                                    gid, ty_args, mod_id, self_ty, expr.span,
                                )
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
                            let (av, av_ty) =
                                self.eval_const_expr(arg, Some(fi.ty), mod_id, self_ty)?;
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
                                        GenericParam::Type { name, .. },
                                        crate::rust::sema::generics::MonoArg::Type(t),
                                    ) => {
                                        inf_types.insert(name.clone(), *t);
                                    }
                                    (
                                        GenericParam::Const { name, ty, .. },
                                        crate::rust::sema::generics::MonoArg::Const(v),
                                    ) => {
                                        let cty =
                                            self.resolve_type(ty, gmod, None).unwrap_or(TY_USIZE);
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
                                GenericParam::Type { name, .. } => {
                                    if let Some(&t) = inf_types.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Type(t));
                                    } else {
                                        ok = false;
                                    }
                                }
                                GenericParam::Const { name, .. } => {
                                    if let Some(&(v, _)) = inf_consts.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Const(v));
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
                            encode_enum_tag_or_niche(
                                &self.types,
                                &e,
                                v_idx,
                                0,
                                &mut bytes,
                                &mut relocs,
                            );
                            let fields = e.variants[v_idx].fields.clone();
                            let payload_off = e.payload_offset;
                            for ((av, av_ty), fi) in eval_args.into_iter().zip(fields.iter()) {
                                let (av, _) =
                                    self.coerce_const_unsized(av, av_ty, fi.ty, expr.span)?;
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
                                GenericParam::Type { name, .. } => {
                                    if let Some(&t) = inf_types.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Type(t));
                                    } else {
                                        ok = false;
                                    }
                                }
                                GenericParam::Const { name, .. } => {
                                    if let Some(&(v, _)) = inf_consts.get(name) {
                                        mono_args
                                            .push(crate::rust::sema::generics::MonoArg::Const(v));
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
                            let (av, _) =
                                self.eval_const_expr(&args[0], Some(int_exp), mod_id, self_ty)?;
                            if let Some(iv) = av.as_i128() {
                                return if is_f32 {
                                    Ok((ConstVal::Float(f32::from_bits(iv as u32) as f64), TY_F32))
                                } else {
                                    Ok((ConstVal::Float(f64::from_bits(iv as u64)), TY_F64))
                                };
                            }
                        } else {
                            let flt_exp = if is_f32 { TY_F32 } else { TY_F64 };
                            let (av, _) =
                                self.eval_const_expr(&args[0], Some(flt_exp), mod_id, self_ty)?;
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
                        return self
                            .eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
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
                            let has_const_m = self.pending_impls[pi].block.items.iter().any(|it| {
                                matches!(&it.kind, ItemKind::Fn(f) if f.is_const && f.name == *mname)
                            });
                            if !has_const_m {
                                continue;
                            }
                            let imp_target = self.pending_impls[pi].block.target.clone();
                            if self.resolve_type(&imp_target, imp_mod, None).ok() == Some(parent_ty)
                                && let Some(fdecl) =
                                    self.pending_impls[pi].block.items.iter().find_map(|it| {
                                        match &it.kind {
                                            ItemKind::Fn(f) if f.is_const && f.name == *mname => {
                                                Some(f.clone())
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
                        && let Some(gid) =
                            self.resolve_generic_type_path(&segs[..segs.len() - 1], mod_id)
                        && let Ok(parent_ty) = self.instantiate_generic_type(
                            gid,
                            parent_ty_args,
                            mod_id,
                            self_ty,
                            expr.span,
                        )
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
                                if let Some(next_gid) = self.resolve_generic_type_path(&asegs, amod)
                                {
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
                            return self
                                .eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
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
                                if self.resolve_type(&imp_target, imp_mod, None).ok()
                                    == Some(parent_ty)
                                    && let Some(fdecl) = self.pending_impls[pi]
                                        .block
                                        .items
                                        .iter()
                                        .find_map(|it| match &it.kind {
                                            ItemKind::Fn(f) if f.is_const && f.name == *last => {
                                                Some(f.clone())
                                            }
                                            _ => None,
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
                            return self
                                .eval_const_fn_call(fid, None, args, mod_id, self_ty, expr.span);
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
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args: expr_ty_args,
                args,
            } => {
                if matches!(
                    method.as_str(),
                    "make_ascii_lowercase" | "make_ascii_uppercase"
                ) && args.is_empty()
                    && let ExprKind::Path { segs, ty_args, .. } = &receiver.kind
                    && segs.len() == 1
                    && ty_args.is_empty()
                {
                    let to_lower = method == "make_ascii_lowercase";
                    let mut target_loc: Option<(usize, String)> = None;
                    for fi in (0..self.const_env.len()).rev() {
                        if let Some((val, _)) = self.const_env[fi].get(&segs[0]) {
                            target_loc = match val {
                                ConstVal::LocalRef { frame, name, .. } => {
                                    Some((*frame, name.clone()))
                                }
                                _ => Some((fi, segs[0].clone())),
                            };
                            break;
                        }
                    }
                    if let Some((fi, vname)) = target_loc
                        && let Some((val, vty)) =
                            self.const_env.get_mut(fi).and_then(|f| f.get_mut(&vname))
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
                                if matches!(
                                    self.types.get(*vty),
                                    TypeKind::Array { elem: TY_U8, .. }
                                ) =>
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
                    && let ExprKind::Path { segs, ty_args, .. } = &receiver.kind
                    && ty_args.is_empty()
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
                        if matches!(method.as_str(), "unwrap" | "expect")
                            && let Some(exp) = expected_ty
                            && let Some(opt_gid) = self.core_option_gid()
                            && let Ok(opt_ty) = self.instantiate_generic_type_mono(
                                opt_gid,
                                vec![crate::rust::sema::generics::MonoArg::Type(exp)],
                                expr.span,
                            )
                            && let Ok(pair) =
                                self.eval_const_expr(receiver, Some(opt_ty), mod_id, self_ty)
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
                            && matches!(
                                method.as_str(),
                                "trim_ascii" | "trim_ascii_start" | "trim_ascii_end"
                            )
                        {
                            let trimmed = match method.as_str() {
                                "trim_ascii_start" => s.trim_ascii_start(),
                                "trim_ascii_end" => s.trim_ascii_end(),
                                _ => s.trim_ascii(),
                            };
                            return Ok((ConstVal::Str(String::from(trimmed)), TY_STR_REF));
                        }
                        if matches!(method.as_str(), "split_at" | "split_at_unchecked")
                            && args.len() == 1
                        {
                            let (mv, _) =
                                self.eval_const_expr(&args[0], Some(TY_USIZE), mod_id, self_ty)?;
                            let mid = mv.as_i128().unwrap_or(-1);
                            if mid < 0
                                || (mid as usize) > s.len()
                                || !s.is_char_boundary(mid as usize)
                            {
                                return Err(RustError::new(
                                    Phase::Sema,
                                    expr.span,
                                    "str split_at index out of bounds in constant",
                                ));
                            }
                            let (l, r) = s.split_at(mid as usize);
                            let tup_ty = self.types.intern_tuple(vec![TY_STR_REF, TY_STR_REF]);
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
                // Builtin `.split_at(mid)` / `.split_at_unchecked(mid)` on slices in const.
                if matches!(method.as_str(), "split_at" | "split_at_unchecked") && args.len() == 1 {
                    let inner_t = match self.types.get(rty).clone() {
                        TypeKind::Ref { inner, .. } => inner,
                        _ => rty,
                    };
                    if let TypeKind::Slice(et) = self.types.get(inner_t).clone() {
                        let (mv, _) =
                            self.eval_const_expr(&args[0], Some(TY_USIZE), mod_id, self_ty)?;
                        let mid = mv.as_i128().unwrap_or(-1);
                        let is_mut =
                            matches!(self.types.get(rty), TypeKind::Ref { mutable: true, .. });
                        let slice_ref_ty = self.types.intern_ref(is_mut, inner_t);
                        let tup_ty = self.types.intern_tuple(vec![slice_ref_ty, slice_ref_ty]);
                        let elem_sz = self.types.size_of(et) as usize;
                        let elem_al = self.types.align_of(et).max(1) as usize;
                        let make_slice_pair =
                            |l_reloc: HirReloc,
                             r_reloc: HirReloc,
                             len: usize,
                             mid: usize|
                             -> Result<(ConstVal, TypeId), RustError> {
                                let mut bytes = vec![0u8; 32];
                                bytes[8..16].copy_from_slice(&(mid as u64).to_le_bytes());
                                bytes[24..32].copy_from_slice(&((len - mid) as u64).to_le_bytes());
                                Ok((
                                    ConstVal::Aggregate {
                                        bytes,
                                        relocs: vec![l_reloc, r_reloc],
                                    },
                                    tup_ty,
                                ))
                            };
                        match &rv {
                            ConstVal::Bytes(b) if et == TY_U8 => {
                                if mid < 0 || (mid as usize) > b.len() {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        expr.span,
                                        "slice split_at index out of bounds in constant",
                                    ));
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
                                return make_slice_pair(l_reloc, r_reloc, b.len(), mid_u);
                            }
                            ConstVal::Aggregate { bytes, relocs } if bytes.len() >= 16 => {
                                let mut lb = [0u8; 8];
                                lb.copy_from_slice(&bytes[8..16]);
                                let len = u64::from_le_bytes(lb) as usize;
                                if mid < 0 || (mid as usize) > len {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        expr.span,
                                        "slice split_at index out of bounds in constant",
                                    ));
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
                                            return make_slice_pair(l_reloc, r_reloc, len, mid_u);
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
                                        return make_slice_pair(l_reloc, r_reloc, len, mid_u);
                                    }
                                    _ => {}
                                }
                            }
                            _ => {}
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
                        TypeKind::Ptr { inner, .. } if matches!(rv, ConstVal::CStr(_)) => {
                            Some(inner)
                        }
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
                        method.as_str(),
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
                        let (off_v, _) =
                            self.eval_const_expr(&args[0], Some(idx_ty), mod_id, self_ty)?;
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
                                    HirReloc::Bytes { addend, .. }
                                    | HirReloc::Global { addend, .. },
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
                                        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12],
                                        bytes[13], bytes[14], bytes[15],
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
                                                rb.get(s..s + len)
                                                    .map(|sl| sl.iter().all(|&c| c <= 0x7f))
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
                        (ConstVal::Aggregate { bytes, .. }, TypeKind::Slice(_))
                            if bytes.len() >= 16 =>
                        {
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
                        let (av, _) =
                            this.eval_const_expr(&args[idx], Some(flt_rty), mod_id, self_ty)?;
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
                    match (method.as_str(), args.len()) {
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
                    && let Some(res) = self.eval_const_int_method(
                        iv, int_rty, method, args, mod_id, self_ty, expr.span,
                    )?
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
                                let recv_e = receiver.as_ref();
                                if let ExprKind::Path { segs, .. } = &recv_e.kind
                                    && segs.len() == 1
                                    && let Some((fidx, ety)) =
                                        sema.const_env.iter().enumerate().rev().find_map(
                                            |(fi, f)| f.get(&segs[0]).map(|(_, t)| (fi, *t)),
                                        )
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
                                    let val = if matches!(sema.types.get(rty), TypeKind::Ref { .. })
                                    {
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
                    let res = self.eval_const_fn_call(
                        fid,
                        Some((pr, prty)),
                        args,
                        mod_id,
                        self_ty,
                        expr.span,
                    );
                    return finish_recv(self, wb, res);
                }
                if let Some((_, mut subst, fdecl, _, imp_mod, _)) =
                    self.find_generic_impl_method(base_ty, method)
                    && fdecl.is_const
                {
                    if !fdecl.generics.is_empty() {
                        for (gp, ga) in fdecl.generics.iter().zip(expr_ty_args.iter()) {
                            match (gp, ga) {
                                (GenericParam::Type { name, .. }, GenericArg::Type(te))
                                    if !matches!(te.kind, TypeExprKind::Infer) =>
                                {
                                    if let Ok(t) = self.resolve_type(te, mod_id, self_ty) {
                                        subst.types.insert(name.clone(), t);
                                    }
                                }
                                (GenericParam::Const { name, ty, .. }, arg) => {
                                    if let Ok(cty) = self.resolve_type(ty, imp_mod, Some(base_ty))
                                        && let Ok(v) = self.eval_generic_const_arg(
                                            arg, cty, mod_id, self_ty, expr.span,
                                        )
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
                    let has_const_m = self.pending_impls[pi].block.items.iter().any(
                        |it| matches!(&it.kind, ItemKind::Fn(f) if f.is_const && f.name == *method),
                    );
                    if !has_const_m {
                        continue;
                    }
                    let imp_target = self.pending_impls[pi].block.target.clone();
                    if self.resolve_type(&imp_target, imp_mod, None).ok() == Some(base_ty)
                        && let Some(fdecl) =
                            self.pending_impls[pi].block.items.iter().find_map(|it| {
                                match &it.kind {
                                    ItemKind::Fn(f) if f.is_const && f.name == *method => {
                                        Some(f.clone())
                                    }
                                    _ => None,
                                }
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
                    if let ExprKind::Path { segs, ty_args, .. } = &base.kind
                        && ty_args.is_empty()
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
                        && let ExprKind::Path { segs, ty_args, .. } = &idx_base.kind
                        && ty_args.is_empty()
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
                        let TypeExprKind::FnPtr {
                            params,
                            ret,
                            abi,
                            is_variadic,
                        } = &ty.kind
                        else {
                            return Ok(None);
                        };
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
                            is_c_abi: abi.as_deref().is_some_and(|a| a != "Rust"),
                            is_variadic: *is_variadic,
                        })))
                    };
                let pre_target_ty = match &ty.kind {
                    TypeExprKind::Infer => expected_ty,
                    TypeExprKind::FnPtr { .. } => resolve_fn_ptr_with_hint(self, expected_ty)?,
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
                        TypeExprKind::FnPtr { .. } => {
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
                    (ConstVal::CStr(b), TypeKind::Ptr { .. }) => ConstVal::CStr(b),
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
                let (cnt_v, _) = self.eval_const_expr(count, Some(TY_USIZE), mod_id, self_ty)?;
                let len = cnt_v.as_i128().unwrap_or(0).max(0) as u64;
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
            ExprKind::StructLit {
                path,
                ty_args,
                fields,
                base,
            } => {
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
                                .struct_field_defaults
                                .get(&(struct_ty, fi.name.clone()))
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
                // Generic named struct literal with inferred type params.
                if let Some(gid) = self.resolve_generic_type_path(path, mod_id)
                    && let crate::rust::sema::generics::GenericTypeKind::Struct(sdecl) =
                        self.generic_types[gid.0 as usize].kind.clone()
                    && let StructKind::Named(nfs) = &sdecl.kind
                {
                    let gmod = self.generic_types[gid.0 as usize].mod_id;
                    let generics = sdecl.generics.clone();
                    let mut inf_types = BTreeMap::new();
                    let mut inf_consts = BTreeMap::new();
                    if let Some(exp) = expected_ty
                        && let Some((og, emargs)) = self.mono_type_origin.get(&exp).cloned()
                        && og == gid
                    {
                        for (gp, ma) in generics.iter().zip(emargs.iter()) {
                            match (gp, ma) {
                                (
                                    GenericParam::Type { name, .. },
                                    crate::rust::sema::generics::MonoArg::Type(t),
                                ) if !self.types.is_unsized(*t) => {
                                    inf_types.insert(name.clone(), *t);
                                }
                                (
                                    GenericParam::Const { name, ty, .. },
                                    crate::rust::sema::generics::MonoArg::Const(v),
                                ) => {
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
                            GenericParam::Type { name, .. } => {
                                if let Some(&t) = inf_types.get(name) {
                                    mono_args.push(crate::rust::sema::generics::MonoArg::Type(t));
                                } else {
                                    ok = false;
                                }
                            }
                            GenericParam::Const { name, .. } => {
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
                        if let Some(rest_expr) = base {
                            let (rcv, _) =
                                self.eval_const_expr(rest_expr, Some(struct_ty), mod_id, self_ty)?;
                            rcv.encode(&self.types, struct_ty, 0, &mut bytes, &mut relocs);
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
                        return Ok((ConstVal::Aggregate { bytes, relocs }, struct_ty));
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
            | ExprKind::IfLet { .. }
            | ExprKind::Match { .. }
            | ExprKind::Loop { .. }
            | ExprKind::While { .. }
            | ExprKind::WhileLet { .. } => {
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
                        params: fn_params,
                        is_variadic: false,
                        ret: None,
                        body: Some(alloc::rc::Rc::new(body_block)),
                        span: expr.span,
                    };
                    self.mono_worklist.push_back(crate::rust::sema::PendingFn {
                        mod_id,
                        file: crate::rust::FileId(0),
                        self_ty,
                        impl_trait_id: None,
                        fn_id: fid,
                        decl,
                        subst: self.subst_stack.last().cloned(),
                        enclosing_generics: Vec::new(),
                    });
                    return Ok((ConstVal::FnRef(fid), fn_ty));
                }
                Err(RustError::new(
                    Phase::Sema,
                    expr.span,
                    "closure requires `fn(...)` pointer type in constant context",
                ))
            }
            ExprKind::Panic { fmt, args } => {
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

    /// On-demand evaluation of a pending module `const` (needed when enum discriminants
    /// reference module consts before the main `resolve_consts` pass runs, e.g. `flate2`).
    fn try_eval_pending_const_path(
        &mut self,
        segs: &[String],
        mod_id: usize,
    ) -> Option<(ConstVal, TypeId)> {
        if segs.is_empty() || self.const_env.len() >= super::MAX_CONST_DEPTH {
            return None;
        }
        let name = segs.last()?.as_str();
        let mut search_mods: Vec<usize> = Vec::new();
        if segs.len() == 1 {
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                search_mods.push(m);
                cur = self.modules[m].parent;
            }
        } else {
            let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
            search_mods.push(target_mod);
            for &sub in self.modules[target_mod].submodules.values() {
                search_mods.push(sub);
            }
        }
        let found = self.pending_consts.iter().find(|pc| {
            pc.self_ty.is_none() && pc.decl.name == name && search_mods.contains(&pc.mod_id)
        })?;
        let pc_mod = found.mod_id;
        let pc_decl = found.decl.clone();
        let cty = self.resolve_type(&pc_decl.ty, pc_mod, None).ok()?;
        self.const_env.push(BTreeMap::new());
        let eval_res = self.eval_const_expr(&pc_decl.init, Some(cty), pc_mod, None);
        self.pop_const_frame();
        let (cv, _) = eval_res.ok()?;
        self.modules[pc_mod]
            .consts
            .insert(pc_decl.name.clone(), (cv.clone(), cty));
        Some((cv, cty))
    }

    fn pending_const_array_len(&mut self, segs: &[String], mod_id: usize) -> Option<u64> {
        if segs.is_empty() || self.pending_consts.is_empty() {
            return None;
        }
        let name = segs.last()?.as_str();
        let mut search_mods: Vec<usize> = Vec::new();
        if segs.len() == 1 {
            let mut cur = Some(mod_id);
            while let Some(m) = cur {
                search_mods.push(m);
                cur = self.modules[m].parent;
            }
        } else {
            let target_mod = self.resolve_module_path(&segs[..segs.len() - 1], mod_id)?;
            search_mods.push(target_mod);
            for &sub in self.modules[target_mod].submodules.values() {
                search_mods.push(sub);
            }
        }
        let found = self.pending_consts.iter().find(|pc| {
            pc.self_ty.is_none() && pc.decl.name == name && search_mods.contains(&pc.mod_id)
        })?;
        let pc_mod = found.mod_id;
        let init = found.decl.init.clone();
        let inner = match &init.kind {
            ExprKind::Unary {
                op: UnaryOp::AddrOf | UnaryOp::AddrOfMut,
                expr,
            } => expr.as_ref(),
            _ => &init,
        };
        match &inner.kind {
            ExprKind::Array(elems) => Some(elems.len() as u64),
            ExprKind::ArrayRepeat { count, .. } => {
                let (v, _) = self
                    .eval_const_expr(count, Some(TY_USIZE), pc_mod, None)
                    .ok()?;
                match v {
                    ConstVal::Int(n) if n >= 0 => Some(n as u64),
                    _ => None,
                }
            }
            ExprKind::StrLit(s) => Some(s.len() as u64),
            ExprKind::ByteStrLit(b) => Some(b.len() as u64),
            _ => None,
        }
    }

    fn resolve_borrowed_const_path(
        &self,
        segs: &[String],
        mod_id: usize,
        self_ty: Option<TypeId>,
    ) -> Option<(&ConstVal, TypeId)> {
        if segs.len() == 1
            && let Some(hit) = self
                .const_env
                .iter()
                .rev()
                .find_map(|f| f.get(&segs[0]).map(|(v, t)| (v, *t)))
        {
            return Some(hit);
        }
        if let Some(hit) = self.resolve_const_path_ref(segs, mod_id, self_ty) {
            return Some(hit);
        }
        let (gid, gty) = self.resolve_static_path(segs, mod_id)?;
        let v = self.static_vals.get(&gid)?;
        Some((v, gty))
    }

    /// Zero-clone projection for `base.f1.f2` and `TABLE[i].f1.f2` on borrowed
    /// local, `const`, or `static` aggregates/arrays/slices, decoding only the
    /// final leaf field instead of allocating and dropping intermediate structs.
    fn try_eval_const_field_borrowed(
        &mut self,
        base: &Expr,
        field: &FieldName,
        mod_id: usize,
        self_ty: Option<TypeId>,
        span: crate::rust::Span,
    ) -> Result<Option<(ConstVal, TypeId)>, RustError> {
        let mut fields: Vec<&FieldName> = alloc::vec![field];
        let mut cur = base;
        while let ExprKind::Field {
            base: inner,
            field: f,
        } = &cur.kind
        {
            fields.push(f);
            cur = inner;
        }
        // Resolve the root `(bytes, relocs, base_off, root_ty)` without cloning.
        let (arr_idx, root_segs): (Option<usize>, &[String]) = match &cur.kind {
            ExprKind::Path { segs, ty_args, .. } if ty_args.is_empty() => (None, segs.as_slice()),
            ExprKind::Index {
                base: arr_expr,
                index,
            } => {
                let ExprKind::Path { segs, ty_args, .. } = &arr_expr.kind else {
                    return Ok(None);
                };
                if !ty_args.is_empty() {
                    return Ok(None);
                }
                let (iv, _) = self.eval_const_expr(index, Some(TY_USIZE), mod_id, self_ty)?;
                let idx = iv.as_i128().unwrap_or(-1);
                if idx < 0 {
                    return Err(RustError::new(
                        Phase::Sema,
                        index.span,
                        "negative index in constant expression",
                    ));
                }
                (Some(idx as usize), segs.as_slice())
            }
            _ => return Ok(None),
        };
        let Some((mut bv_ref, mut bty)) =
            self.resolve_borrowed_const_path(root_segs, mod_id, self_ty)
        else {
            return Ok(None);
        };
        // Follow thin `LocalRef` indirections without cloning.
        let mut depth = 0;
        while let ConstVal::LocalRef { frame, name, .. } = bv_ref {
            if depth >= 8 || self.types.is_fat_ptr(bty) {
                return Ok(None);
            }
            depth += 1;
            let Some((lv, lty)) = self.const_env.get(*frame).and_then(|f| f.get(name)) else {
                return Ok(None);
            };
            bv_ref = lv;
            bty = *lty;
        }
        let (bytes, relocs, mut total_off, mut cur_ty): (&[u8], &[HirReloc], usize, TypeId) =
            if let Some(idx) = arr_idx {
                let inner_ty = match self.types.get(bty) {
                    TypeKind::Ref { inner, .. } => *inner,
                    _ => bty,
                };
                match self.types.get(inner_ty) {
                    TypeKind::Slice(et) => {
                        let et = *et;
                        let ConstVal::Aggregate { bytes, relocs } = bv_ref else {
                            return Ok(None);
                        };
                        if bytes.len() < 16 {
                            return Ok(None);
                        }
                        let mut lb = [0u8; 8];
                        lb.copy_from_slice(&bytes[8..16]);
                        let len = u64::from_le_bytes(lb) as usize;
                        let Some(HirReloc::Bytes {
                            bytes: rb,
                            addend,
                            sub_relocs,
                            ..
                        }) = relocs.first()
                        else {
                            return Ok(None);
                        };
                        let esz = self.types.size_of(et) as usize;
                        let base_off = (*addend).max(0) as usize;
                        let elem_off = base_off + idx * esz;
                        if idx >= len || elem_off + esz > rb.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "slice index out of bounds in constant",
                            ));
                        }
                        (rb.as_slice(), sub_relocs.as_slice(), elem_off, et)
                    }
                    TypeKind::Array { elem, len } => {
                        if matches!(
                            self.types.get(bty),
                            TypeKind::Ref { .. } | TypeKind::Ptr { .. }
                        ) {
                            return Ok(None);
                        }
                        let elem = *elem;
                        let len = *len as usize;
                        let ConstVal::Aggregate { bytes, relocs } = bv_ref else {
                            return Ok(None);
                        };
                        let esz = self.types.size_of(elem) as usize;
                        if idx >= len || (idx + 1) * esz > bytes.len() {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                "array index out of bounds in constant",
                            ));
                        }
                        (bytes.as_slice(), relocs.as_slice(), idx * esz, elem)
                    }
                    _ => return Ok(None),
                }
            } else if let TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } =
                self.types.get(bty)
            {
                let inner = *inner;
                if self.types.is_fat_ptr(bty) {
                    return Ok(None);
                }
                let ConstVal::Aggregate { relocs, .. } = bv_ref else {
                    return Ok(None);
                };
                let Some(HirReloc::Bytes {
                    bytes: rb,
                    addend,
                    sub_relocs,
                    ..
                }) = relocs.first()
                else {
                    return Ok(None);
                };
                (
                    rb.as_slice(),
                    sub_relocs.as_slice(),
                    (*addend).max(0) as usize,
                    inner,
                )
            } else {
                let ConstVal::Aggregate { bytes, relocs } = bv_ref else {
                    return Ok(None);
                };
                (bytes.as_slice(), relocs.as_slice(), 0usize, bty)
            };
        for f in fields.iter().rev() {
            match self.types.get(cur_ty) {
                TypeKind::Struct(st) => {
                    let fi = match f {
                        FieldName::Named(n) => st.fields.iter().find(|fi| fi.name == *n),
                        FieldName::Index(i) => {
                            let s = format!("{i}");
                            st.fields.iter().find(|fi| fi.name == s)
                        }
                    };
                    let Some(fi) = fi else {
                        return Ok(None);
                    };
                    total_off += fi.offset as usize;
                    cur_ty = fi.ty;
                }
                TypeKind::Union(ut) => {
                    let FieldName::Named(n) = f else {
                        return Ok(None);
                    };
                    let Some(fi) = ut.fields.iter().find(|fi| fi.name == *n) else {
                        return Ok(None);
                    };
                    cur_ty = fi.ty;
                }
                TypeKind::Tuple(tt) => {
                    let FieldName::Index(i) = f else {
                        return Ok(None);
                    };
                    let idx = *i as usize;
                    if idx >= tt.elems.len() {
                        return Ok(None);
                    }
                    total_off += tt.offsets[idx] as usize;
                    cur_ty = tt.elems[idx];
                }
                _ => return Ok(None),
            }
        }
        let fv = decode_const_val(&self.types, cur_ty, total_off, bytes, relocs);
        Ok(Some((fv, cur_ty)))
    }
}
