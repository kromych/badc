//! Pattern typechecking, binding modes, and compile-time constant pattern lowering.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::const_eval::ConstVal;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PatBindMode {
    Move,
    Ref,
    RefMut,
}

impl PatBindMode {
    fn enter_ref(self, is_mut: bool) -> Self {
        match (self, is_mut) {
            (PatBindMode::Move, true) => PatBindMode::RefMut,
            (PatBindMode::Move, false) => PatBindMode::Ref,
            (PatBindMode::RefMut, true) => PatBindMode::RefMut,
            (_, false) | (PatBindMode::Ref, true) => PatBindMode::Ref,
        }
    }
}

impl<'a> BodyChecker<'a> {
    pub(in crate::rust::sema) fn check_pat(
        &mut self,
        pat: &Pat,
        ty: TypeId,
    ) -> Result<HirPat, RustError> {
        self.check_pat_mode(pat, ty, PatBindMode::Move)
    }

    fn resolve_pat_enum_variant(
        &mut self,
        segs: &[String],
        expected_ty: TypeId,
    ) -> Option<(TypeId, usize)> {
        if let Some(found) =
            self.sema
                .resolve_enum_variant_path_or_assoc(segs, self.mod_id, self.self_ty)
        {
            return Some(found);
        }
        if let Some((gid, v_idx)) = self
            .sema
            .resolve_generic_enum_variant_path(segs, self.mod_id)
            && self
                .sema
                .mono_type_origin
                .get(&expected_ty)
                .is_some_and(|(og, _)| *og == gid)
        {
            return Some((expected_ty, v_idx));
        }
        None
    }

    fn resolve_pat_struct(&mut self, segs: &[String], expected_ty: TypeId) -> Option<TypeId> {
        if let Some(st_ty) = self
            .sema
            .resolve_type_path_or_assoc(segs, self.mod_id, self.self_ty)
        {
            return Some(st_ty);
        }
        if let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id)
            && let eff_gid = self.unwrap_generic_type_alias(gid)
            && self
                .sema
                .mono_type_origin
                .get(&expected_ty)
                .is_some_and(|(og, _)| *og == eff_gid)
        {
            return Some(expected_ty);
        }
        None
    }

    fn check_pat_mode(
        &mut self,
        pat: &Pat,
        ty: TypeId,
        mode: PatBindMode,
    ) -> Result<HirPat, RustError> {
        let span = pat.span;
        // RFC 2005 match ergonomics: when matching `&T` or `&mut T` against a
        // non-ref, non-wildcard, non-bare-binding pattern, peel the reference
        // and update the default binding mode.
        if let TypeKind::Ref { mutable, inner } = self.sema.types.get(ty).clone()
            && !self.sema.types.is_unsized(inner)
        {
            let ty_ref_depth = {
                let mut d = 0usize;
                let mut cur = ty;
                while let TypeKind::Ref { inner: ri, .. } = self.sema.types.get(cur) {
                    d += 1;
                    cur = *ri;
                }
                d
            };
            let ref_depth_of = |types: &TypeTable, mut t: TypeId| -> usize {
                let mut d = 0usize;
                while let TypeKind::Ref { inner: ri, .. } = types.get(t) {
                    d += 1;
                    t = *ri;
                }
                d
            };
            let should_not_peel = match &pat.kind {
                PatKind::Wildcard | PatKind::Ref { .. } | PatKind::Or(_) => true,
                PatKind::Lit(lp) if matches!(lp.as_ref(), LitPat::ByteStr(_) | LitPat::Str(_)) => {
                    ty_ref_depth <= 1
                }
                PatKind::Ident {
                    is_mut: false,
                    by_ref: false,
                    name,
                    subpat: None,
                } => {
                    if let Some((_, cty)) = self.sema.resolve_const_path(
                        core::slice::from_ref(name),
                        self.mod_id,
                        self.self_ty,
                    ) {
                        ty_ref_depth <= ref_depth_of(&self.sema.types, cty)
                    } else {
                        let mut deepest = inner;
                        while let TypeKind::Ref { inner: ri, .. } = self.sema.types.get(deepest) {
                            deepest = *ri;
                        }
                        let is_unit_struct = matches!(
                            self.sema.types.get(deepest),
                            TypeKind::Struct(st) if st.fields.is_empty()
                        ) && self.sema.resolve_type_path(
                            core::slice::from_ref(name),
                            self.mod_id,
                            self.self_ty,
                        ) == Some(deepest);
                        !is_unit_struct
                            && self
                                .resolve_pat_enum_variant(core::slice::from_ref(name), deepest)
                                .is_none()
                    }
                }
                PatKind::Ident { subpat: None, .. } => true,
                PatKind::Path(segs) => {
                    if let Some((_, cty)) = self.resolve_pat_const_path(segs) {
                        ty_ref_depth <= ref_depth_of(&self.sema.types, cty)
                    } else {
                        false
                    }
                }
                PatKind::QualifiedPath(__qp) => {
                    let QualifiedPathPat {
                        self_ty: qself,
                        trait_path,
                        trait_args,
                        item,
                    } = __qp.as_ref();
                    let qexpr = Expr {
                        kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                            self_ty: qself.clone(),
                            trait_path: trait_path.clone(),
                            trait_args: trait_args.clone(),
                            item: item.clone(),
                            ty_args: Vec::new(),
                        })),
                        span,
                    };
                    if let Ok((_, cty)) =
                        self.sema
                            .eval_const_expr(&qexpr, Some(ty), self.mod_id, self.self_ty)
                    {
                        ty_ref_depth <= ref_depth_of(&self.sema.types, cty)
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if !should_not_peel {
                let next_mode = mode.enter_ref(mutable);
                let sub = self.check_pat_mode(pat, inner, next_mode)?;
                return Ok(HirPat {
                    kind: HirPatKind::Deref(Box::new(sub)),
                    ty,
                    span,
                });
            }
        }
        // RFC 3627 / `#![feature(deref_patterns)]`: peel `Box<T>` when matching a
        // structural/literal pattern directly against `Box<T>`.
        if let Some(inner) = self.sema.box_inner_ty(ty)
            && !self.sema.types.is_unsized(inner)
            && matches!(
                &pat.kind,
                PatKind::Struct(_)
                    | PatKind::TupleStruct(_)
                    | PatKind::Tuple { .. }
                    | PatKind::Slice(_)
                    | PatKind::Lit(_)
                    | PatKind::Range { .. }
                    | PatKind::Path(_)
            )
            && !matches!(
                &pat.kind,
                PatKind::Struct(__sp) if { let StructPat { path, .. } = __sp.as_ref(); path.last().map(String::as_str) == Some("Box") })
        {
            let sub = self.check_pat_mode(pat, inner, mode)?;
            return Ok(HirPat {
                kind: HirPatKind::Deref(Box::new(sub)),
                ty,
                span,
            });
        }

        match &pat.kind {
            PatKind::Wildcard => Ok(HirPat {
                kind: HirPatKind::Wildcard,
                ty,
                span,
            }),
            PatKind::Ident {
                is_mut,
                by_ref,
                name,
                subpat,
            } => {
                // If bare identifier without `mut`/`ref`/`@` resolves to a unit enum variant
                // or a constant item, treat it as a pattern match rather than a fresh binding.
                if !is_mut && !by_ref && subpat.is_none() {
                    if let Some((enum_ty, v_idx)) =
                        self.resolve_pat_enum_variant(core::slice::from_ref(name), ty)
                        && enum_ty == ty
                    {
                        let disc = match self.sema.types.get(enum_ty) {
                            TypeKind::Enum(e) => e.variants[v_idx].discriminant,
                            _ => 0,
                        };
                        return Ok(HirPat {
                            kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                variant_idx: v_idx,
                                discriminant: disc,
                                fields: Vec::new(),
                            })),
                            ty,
                            span,
                        });
                    }
                    if matches!(
                        self.sema.types.get(ty),
                        TypeKind::Struct(st) if st.fields.is_empty()
                    ) && self.sema.resolve_type_path(
                        core::slice::from_ref(name),
                        self.mod_id,
                        self.self_ty,
                    ) == Some(ty)
                    {
                        return Ok(HirPat {
                            kind: HirPatKind::Struct { fields: Vec::new() },
                            ty,
                            span,
                        });
                    }
                    if let Some((cv, _)) = self.sema.resolve_const_path(
                        core::slice::from_ref(name),
                        self.mod_id,
                        self.self_ty,
                    ) {
                        return self.sema.const_val_to_pat(&cv, ty, span);
                    }
                }
                let hsub = match subpat {
                    Some(sp) => Some(Box::new(self.check_pat_mode(sp, ty, mode)?)),
                    None => None,
                };
                let eff_by_ref = if *by_ref {
                    true
                } else if *is_mut {
                    false
                } else {
                    mode != PatBindMode::Move
                };
                let eff_ref_mut = if *by_ref {
                    *is_mut
                } else {
                    mode == PatBindMode::RefMut
                };
                let local_ty = if eff_by_ref {
                    self.sema.types.intern_ref(eff_ref_mut, ty)
                } else {
                    ty
                };
                // Inside an OR-pattern (`A(x) | B(x)`), reuse the local slot introduced by
                // an earlier alternative of the same OR-pattern; otherwise allocate a fresh
                // local so `let x = ...; let x = ...;` properly shadows with its new type.
                let lid = if let Some(existing) = self
                    .or_pat_bindings
                    .as_ref()
                    .and_then(|m| m.get(name).copied())
                {
                    let prev_ty = self.locals[existing.0 as usize].ty;
                    if prev_ty != local_ty {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "mismatched types for binding `{name}` in or-pattern: expected `{}`, found `{}`",
                                self.sema.types.type_name(prev_ty),
                                self.sema.types.type_name(local_ty)
                            ),
                        ));
                    }
                    existing
                } else {
                    let id = self.alloc_local(name.clone(), local_ty, *is_mut, false, span);
                    self.bind_local(name.clone(), id);
                    {
                        let base_ty = self.sema.types.deref_inner(local_ty).unwrap_or(local_ty);
                        if !self.sema.types.is_numeric(base_ty)
                            && !matches!(
                                self.sema.types.get(base_ty),
                                TypeKind::Bool
                                    | TypeKind::Char
                                    | TypeKind::Unit
                                    | TypeKind::Str
                                    | TypeKind::Slice(_)
                            )
                            && self.ty_trait_bound_hints.contains_key(&base_ty)
                        {
                            self.type_param_vars.insert(name.clone());
                        }
                    }
                    if let Some(or_map) = &mut self.or_pat_bindings {
                        or_map.insert(name.clone(), id);
                    }
                    id
                };
                Ok(HirPat {
                    kind: HirPatKind::Binding {
                        local: lid,
                        by_ref: eff_by_ref,
                        subpat: hsub,
                    },
                    ty,
                    span,
                })
            }
            PatKind::Lit(lp) => match lp.as_ref() {
                LitPat::Int { neg, value, .. } => {
                    let v = if *neg {
                        (*value as i128).wrapping_neg()
                    } else {
                        *value as i128
                    };
                    Ok(HirPat {
                        kind: HirPatKind::IntLit(v),
                        ty,
                        span,
                    })
                }
                LitPat::Float { neg, value, .. } => {
                    let v = if *neg { -*value } else { *value };
                    Ok(HirPat {
                        kind: HirPatKind::FloatLit(v),
                        ty,
                        span,
                    })
                }
                LitPat::Bool(b) => Ok(HirPat {
                    kind: HirPatKind::BoolLit(*b),
                    ty,
                    span,
                }),
                LitPat::Char(c) => Ok(HirPat {
                    kind: HirPatKind::IntLit(i128::from(*c as u32)),
                    ty,
                    span,
                }),
                LitPat::Byte(b) => Ok(HirPat {
                    kind: HirPatKind::IntLit(i128::from(*b)),
                    ty,
                    span,
                }),
                LitPat::Str(s) => Ok(HirPat {
                    kind: HirPatKind::StrLit(s.clone()),
                    ty,
                    span,
                }),
                LitPat::ByteStr(b) => Ok(HirPat {
                    kind: HirPatKind::ByteStrLit(b.clone()),
                    ty,
                    span,
                }),
            },
            PatKind::Range { lo, hi, inclusive } => {
                if self.sema.types.is_float(ty) {
                    let lo_val = match lo {
                        Some(e) => {
                            let (cv, _) = self.sema.eval_const_expr(
                                e,
                                Some(ty),
                                self.mod_id,
                                self.self_ty,
                            )?;
                            match cv {
                                ConstVal::Float(f) => f,
                                _ => {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        e.span,
                                        "float range bound must be float",
                                    ));
                                }
                            }
                        }
                        None => f64::NEG_INFINITY,
                    };
                    let (hi_val, eff_inc) = match hi {
                        Some(e) => {
                            let (cv, _) = self.sema.eval_const_expr(
                                e,
                                Some(ty),
                                self.mod_id,
                                self.self_ty,
                            )?;
                            let v = match cv {
                                ConstVal::Float(f) => f,
                                _ => {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        e.span,
                                        "float range bound must be float",
                                    ));
                                }
                            };
                            (v, *inclusive)
                        }
                        None => (f64::INFINITY, true),
                    };
                    return Ok(HirPat {
                        kind: HirPatKind::FloatRange {
                            lo: lo_val,
                            hi: hi_val,
                            inclusive: eff_inc,
                        },
                        ty,
                        span,
                    });
                }
                let (min_d, max_d) = match self.sema.types.get(ty) {
                    TypeKind::Int(k) => (k.min_val(), k.max_val_u128() as i128),
                    TypeKind::Char => (0, 0x10_FFFF),
                    _ => {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "range pattern not supported for type `{}`",
                                self.sema.types.type_name(ty)
                            ),
                        ));
                    }
                };
                let lo_val = match lo {
                    Some(e) => {
                        let (cv, _) =
                            self.sema
                                .eval_const_expr(e, Some(ty), self.mod_id, self.self_ty)?;
                        cv.as_i128().ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                e.span,
                                "range bound must be integer or char",
                            )
                        })?
                    }
                    None => min_d,
                };
                let (hi_val, eff_inc) = match hi {
                    Some(e) => {
                        let (cv, _) =
                            self.sema
                                .eval_const_expr(e, Some(ty), self.mod_id, self.self_ty)?;
                        let v = cv.as_i128().ok_or_else(|| {
                            RustError::new(
                                Phase::Sema,
                                e.span,
                                "range bound must be integer or char",
                            )
                        })?;
                        (v, *inclusive)
                    }
                    None => (max_d, true),
                };
                Ok(HirPat {
                    kind: HirPatKind::IntRange(Box::new(HirIntRangePat {
                        lo: lo_val,
                        hi: hi_val,
                        inclusive: eff_inc,
                    })),
                    ty,
                    span,
                })
            }
            PatKind::Path(segs) => {
                if let Some((enum_ty, v_idx)) = self.resolve_pat_enum_variant(segs, ty) {
                    if enum_ty != ty {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "mismatched enum pattern: expected `{}`, found `{}`",
                                self.sema.types.type_name(ty),
                                self.sema.types.type_name(enum_ty)
                            ),
                        ));
                    }
                    let disc = match self.sema.types.get(enum_ty) {
                        TypeKind::Enum(e) => e.variants[v_idx].discriminant,
                        _ => 0,
                    };
                    return Ok(HirPat {
                        kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                            variant_idx: v_idx,
                            discriminant: disc,
                            fields: Vec::new(),
                        })),
                        ty,
                        span,
                    });
                }
                if let Some((cv, _)) = self.resolve_pat_const_path(segs) {
                    return self.sema.const_val_to_pat(&cv, ty, span);
                }
                if let Some(st_ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    && st_ty == ty
                    && matches!(self.sema.types.get(st_ty), TypeKind::Struct(s) if s.fields.is_empty())
                {
                    return Ok(HirPat {
                        kind: HirPatKind::Wildcard,
                        ty,
                        span,
                    });
                }
                Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("unresolved pattern path `{}`", segs.join("::")),
                ))
            }
            PatKind::QualifiedPath(__qp) => {
                let QualifiedPathPat {
                    self_ty: qself,
                    trait_path,
                    trait_args,
                    item,
                } = __qp.as_ref();
                let qexpr = Expr {
                    kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                        self_ty: qself.clone(),
                        trait_path: trait_path.clone(),
                        trait_args: trait_args.clone(),
                        item: item.clone(),
                        ty_args: Vec::new(),
                    })),
                    span,
                };
                if let Ok((cv, _)) =
                    self.sema
                        .eval_const_expr(&qexpr, Some(ty), self.mod_id, self.self_ty)
                {
                    return self.sema.const_val_to_pat(&cv, ty, span);
                }
                // Enum variant via qualified type path `<T as Trait>::Assoc::Variant` or `<EnumTy>::Variant`.
                if trait_path.is_none()
                    && let Ok(enum_ty) = self.sema.resolve_type(qself, self.mod_id, self.self_ty)
                    && enum_ty == ty
                    && let TypeKind::Enum(e) = self.sema.types.get(enum_ty)
                    && let Some(v_idx) = e.variants.iter().position(|v| v.name == *item)
                {
                    let disc = e.variants[v_idx].discriminant;
                    return Ok(HirPat {
                        kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                            variant_idx: v_idx,
                            discriminant: disc,
                            fields: Vec::new(),
                        })),
                        ty,
                        span,
                    });
                }
                Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("unresolved qualified pattern path `::{item}`"),
                ))
            }
            PatKind::TupleStruct(__ts) => {
                let TupleStructPat {
                    path,
                    elems,
                    rest_pos,
                } = __ts.as_ref();
                if let Some((enum_ty, v_idx)) = self.resolve_pat_enum_variant(path, ty)
                    && (enum_ty == ty || self.resolve_pat_struct(path, ty) != Some(ty))
                {
                    if enum_ty != ty {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "mismatched enum variant pattern: expected `{}`, found `{}`",
                                self.sema.types.type_name(ty),
                                self.sema.types.type_name(enum_ty)
                            ),
                        ));
                    }
                    let (disc, vfields) = match self.sema.types.get(enum_ty) {
                        TypeKind::Enum(e) => {
                            let v = &e.variants[v_idx];
                            (v.discriminant, v.fields.clone())
                        }
                        _ => unreachable!(),
                    };
                    let mapped = map_tuple_pats(elems, *rest_pos, vfields.len(), span)?;
                    let mut hfields = Vec::with_capacity(mapped.len());
                    for (idx, p) in mapped {
                        hfields.push((idx, self.check_pat_mode(p, vfields[idx].ty, mode)?));
                    }
                    return Ok(HirPat {
                        kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                            variant_idx: v_idx,
                            discriminant: disc,
                            fields: hfields,
                        })),
                        ty,
                        span,
                    });
                }
                if let Some(st_ty) = self.resolve_pat_struct(path, ty)
                    && st_ty == ty
                    && let TypeKind::Struct(st) = self.sema.types.get(st_ty).clone()
                {
                    let mapped = map_tuple_pats(elems, *rest_pos, st.fields.len(), span)?;
                    let mut hfields = Vec::with_capacity(mapped.len());
                    for (idx, p) in mapped {
                        hfields.push((idx, self.check_pat_mode(p, st.fields[idx].ty, mode)?));
                    }
                    return Ok(HirPat {
                        kind: HirPatKind::Struct { fields: hfields },
                        ty,
                        span,
                    });
                }
                Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("invalid tuple pattern `{}`", path.join("::")),
                ))
            }
            PatKind::Struct(__sp) => {
                let StructPat {
                    path,
                    ty_args: _,
                    fields,
                    rest: _,
                } = __sp.as_ref();
                if let Some((enum_ty, v_idx)) = self.resolve_pat_enum_variant(path, ty)
                    && (enum_ty == ty || self.resolve_pat_struct(path, ty) != Some(ty))
                {
                    if enum_ty != ty {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "mismatched variant pattern: expected `{}`, found `{}`",
                                self.sema.types.type_name(ty),
                                self.sema.types.type_name(enum_ty)
                            ),
                        ));
                    }
                    let (disc, vfields) = match self.sema.types.get(enum_ty) {
                        TypeKind::Enum(e) => {
                            let v = &e.variants[v_idx];
                            (v.discriminant, v.fields.clone())
                        }
                        _ => unreachable!(),
                    };
                    let mut hfields = Vec::with_capacity(fields.len());
                    for fp in fields {
                        let Some((idx, fi)) =
                            vfields.iter().enumerate().find(|(_, f)| f.name == fp.name)
                        else {
                            return Err(RustError::new(
                                Phase::Sema,
                                fp.span,
                                format!("unknown variant field `{}`", fp.name),
                            ));
                        };
                        hfields.push((idx, self.check_pat_mode(&fp.pat, fi.ty, mode)?));
                    }
                    return Ok(HirPat {
                        kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                            variant_idx: v_idx,
                            discriminant: disc,
                            fields: hfields,
                        })),
                        ty,
                        span,
                    });
                }
                if let Some(st_ty) = self.resolve_pat_struct(path, ty)
                    && st_ty == ty
                {
                    match self.sema.types.get(st_ty).clone() {
                        TypeKind::Struct(st) => {
                            let mut hfields = Vec::with_capacity(fields.len());
                            for fp in fields {
                                let Some((idx, fi)) = st
                                    .fields
                                    .iter()
                                    .enumerate()
                                    .find(|(_, f)| f.name == fp.name)
                                else {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        fp.span,
                                        format!("unknown struct field `{}`", fp.name),
                                    ));
                                };
                                hfields.push((idx, self.check_pat_mode(&fp.pat, fi.ty, mode)?));
                            }
                            return Ok(HirPat {
                                kind: HirPatKind::Struct { fields: hfields },
                                ty,
                                span,
                            });
                        }
                        TypeKind::Union(ut) => {
                            let mut hfields = Vec::with_capacity(fields.len());
                            for fp in fields {
                                let Some((idx, fi)) = ut
                                    .fields
                                    .iter()
                                    .enumerate()
                                    .find(|(_, f)| f.name == fp.name)
                                else {
                                    return Err(RustError::new(
                                        Phase::Sema,
                                        fp.span,
                                        format!("unknown union field `{}`", fp.name),
                                    ));
                                };
                                hfields.push((idx, self.check_pat_mode(&fp.pat, fi.ty, mode)?));
                            }
                            return Ok(HirPat {
                                kind: HirPatKind::Struct { fields: hfields },
                                ty,
                                span,
                            });
                        }
                        _ => {}
                    }
                }
                Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("invalid struct pattern `{}`", path.join("::")),
                ))
            }
            PatKind::Tuple { elems, rest_pos } => {
                if ty == TY_UNIT && elems.is_empty() {
                    return Ok(HirPat {
                        kind: HirPatKind::Tuple { elems: Vec::new() },
                        ty,
                        span,
                    });
                }
                let TypeKind::Tuple(tt) = self.sema.types.get(ty).clone() else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "expected `{}`, found tuple pattern",
                            self.sema.types.type_name(ty)
                        ),
                    ));
                };
                let mapped =
                    map_tuple_pats(elems, rest_pos.map(|p| p as usize), tt.elems.len(), span)?;
                let mut helems = Vec::with_capacity(mapped.len());
                for (idx, p) in mapped {
                    helems.push((idx, self.check_pat_mode(p, tt.elems[idx], mode)?));
                }
                Ok(HirPat {
                    kind: HirPatKind::Tuple { elems: helems },
                    ty,
                    span,
                })
            }
            PatKind::Slice(__sl) => {
                let SlicePat {
                    prefix,
                    rest,
                    suffix,
                    ..
                } = __sl.as_ref();
                if let TypeKind::Array { elem, len } = self.sema.types.get(ty).clone() {
                    if rest.is_none() {
                        if prefix.len() as u64 != len {
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "array pattern has {} elements, expected {len}",
                                    prefix.len()
                                ),
                            ));
                        }
                        let mut helems = Vec::with_capacity(prefix.len());
                        for (i, p) in prefix.iter().enumerate() {
                            helems.push((i, self.check_pat_mode(p, elem, mode)?));
                        }
                        return Ok(HirPat {
                            kind: HirPatKind::Array { elems: helems },
                            ty,
                            span,
                        });
                    }
                    let min_len = (prefix.len() + suffix.len()) as u64;
                    if min_len > len {
                        return Err(RustError::new(
                            Phase::Sema,
                            span,
                            format!(
                                "array pattern requires at least {min_len} elements, array has {len}"
                            ),
                        ));
                    }
                    let mut hpre = Vec::with_capacity(prefix.len());
                    for p in prefix {
                        hpre.push(self.check_pat_mode(p, elem, mode)?);
                    }
                    let rest_binding = if let Some(Some(bname)) = rest {
                        let rty = if mode == PatBindMode::Move {
                            self.sema.types.intern_array(elem, len - min_len)
                        } else {
                            let sl = self.sema.types.intern_slice(elem);
                            self.sema.types.intern_ref(mode == PatBindMode::RefMut, sl)
                        };
                        let lid = self.alloc_local(bname.clone(), rty, false, false, span);
                        self.bind_local(bname.clone(), lid);
                        Some(lid)
                    } else {
                        None
                    };
                    let mut hsuf = Vec::with_capacity(suffix.len());
                    for p in suffix {
                        hsuf.push(self.check_pat_mode(p, elem, mode)?);
                    }
                    return Ok(HirPat {
                        kind: HirPatKind::Slice(Box::new(HirSlicePat {
                            prefix: hpre,
                            has_rest: true,
                            rest_binding,
                            suffix: hsuf,
                        })),
                        ty,
                        span,
                    });
                }
                let deref_slice_elem = self
                    .sema
                    .box_inner_ty(ty)
                    .and_then(|bi| match self.sema.types.get(bi) {
                        TypeKind::Slice(e) => Some(*e),
                        _ => None,
                    })
                    .or_else(|| self.sema.vec_elem_ty(ty));
                if let Some(elem) = self
                    .sema
                    .types
                    .fat_ptr_elem(ty)
                    .or_else(|| {
                        if let TypeKind::Slice(e) = self.sema.types.get(ty) {
                            Some(*e)
                        } else {
                            None
                        }
                    })
                    .or(deref_slice_elem)
                {
                    let elem_mode = match self.sema.types.get(ty) {
                        TypeKind::Ref { mutable, .. } => mode.enter_ref(*mutable),
                        _ => mode,
                    };
                    let mut hpre = Vec::with_capacity(prefix.len());
                    for p in prefix {
                        hpre.push(self.check_pat_mode(p, elem, elem_mode)?);
                    }
                    let rest_binding = if let Some(Some(bname)) = rest {
                        let rty = if matches!(self.sema.types.get(ty), TypeKind::Slice(_)) {
                            self.sema.types.intern_ref(mode == PatBindMode::RefMut, ty)
                        } else if deref_slice_elem.is_some() {
                            let sl = self.sema.types.intern_slice(elem);
                            self.sema.types.intern_ref(mode == PatBindMode::RefMut, sl)
                        } else {
                            ty
                        };
                        let lid = self.alloc_local(bname.clone(), rty, false, false, span);
                        self.bind_local(bname.clone(), lid);
                        Some(lid)
                    } else {
                        None
                    };
                    let mut hsuf = Vec::with_capacity(suffix.len());
                    for p in suffix {
                        hsuf.push(self.check_pat_mode(p, elem, elem_mode)?);
                    }
                    return Ok(HirPat {
                        kind: HirPatKind::Slice(Box::new(HirSlicePat {
                            prefix: hpre,
                            has_rest: rest.is_some(),
                            rest_binding,
                            suffix: hsuf,
                        })),
                        ty,
                        span,
                    });
                }
                Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "slice pattern cannot match type `{}`",
                        self.sema.types.type_name(ty)
                    ),
                ))
            }
            PatKind::Ref { inner, .. } => {
                let Some(pointee) = self.sema.types.deref_inner(ty) else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "reference pattern cannot match non-reference type `{}`",
                            self.sema.types.type_name(ty)
                        ),
                    ));
                };
                let hinner = self.check_pat_mode(inner, pointee, PatBindMode::Move)?;
                Ok(HirPat {
                    kind: HirPatKind::Deref(Box::new(hinner)),
                    ty,
                    span,
                })
            }
            PatKind::Or(alts) => {
                let is_outermost = self.or_pat_bindings.is_none();
                if is_outermost {
                    self.or_pat_bindings = Some(BTreeMap::new());
                }
                let mut halts = Vec::with_capacity(alts.len());
                for a in alts {
                    let res = self.check_pat_mode(a, ty, mode);
                    match res {
                        Ok(hp) => halts.push(hp),
                        Err(e) => {
                            if is_outermost {
                                self.or_pat_bindings = None;
                            }
                            return Err(e);
                        }
                    }
                }
                if is_outermost {
                    self.or_pat_bindings = None;
                }
                Ok(HirPat {
                    kind: HirPatKind::Or(halts),
                    ty,
                    span,
                })
            }
        }
    }

    pub(super) fn resolve_pat_const_path(&mut self, segs: &[String]) -> Option<(ConstVal, TypeId)> {
        if let Some(c) = self
            .sema
            .resolve_const_path(segs, self.mod_id, self.self_ty)
        {
            return Some(c);
        }
        if segs.len() >= 2
            && let Some(t) = self.sema.resolve_type_path_or_assoc(
                &segs[..segs.len() - 1],
                self.mod_id,
                self.self_ty,
            )
            && let Some(c) = self.sema.resolve_trait_assoc_const_in_mod(
                t,
                segs.last().unwrap(),
                None,
                self.mod_id,
            )
        {
            return Some(c);
        }
        None
    }

    pub(super) fn maybe_deref_slice_scrutinee(&self, scrutinee: &Expr, hs: HirExpr) -> HirExpr {
        if matches!(
            &scrutinee.kind,
            ExprKind::Index { index, .. } if matches!(index.kind, ExprKind::Range { .. })
        ) && let Some(inner) = self.sema.types.deref_inner(hs.ty)
            && matches!(self.sema.types.get(inner), TypeKind::Slice(_))
        {
            HirExpr {
                kind: HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    expr: Box::new(hs),
                },
                ty: inner,
                span: scrutinee.span,
            }
        } else {
            hs
        }
    }
}

fn map_tuple_pats(
    elems: &[Pat],
    rest_pos: Option<usize>,
    total: usize,
    span: Span,
) -> Result<Vec<(usize, &Pat)>, RustError> {
    match rest_pos {
        None => {
            if elems.len() != total {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("pattern has {} fields, expected {total}", elems.len()),
                ));
            }
            Ok(elems.iter().enumerate().collect())
        }
        Some(rp) => {
            if elems.len() > total {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!(
                        "pattern has {} fields, at most {total} allowed",
                        elems.len()
                    ),
                ));
            }
            let skipped = total - elems.len();
            let mut out = Vec::with_capacity(elems.len());
            for (i, p) in elems.iter().enumerate() {
                let idx = if i < rp { i } else { i + skipped };
                out.push((idx, p));
            }
            Ok(out)
        }
    }
}
