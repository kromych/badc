//! Struct, union, and enum struct-variant literals plus destructuring assignment.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::sema::generics::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::BodyChecker;
use super::ast_util::{expr_needs_inference_hint, is_dotdot_expr, is_untyped_num_lit};

impl<'a> BodyChecker<'a> {
    fn is_ctor_path_expr(&self, expr: &Expr) -> bool {
        let ExprKind::Path { segs, .. } = &expr.kind else {
            return false;
        };
        if let Some(ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
            && matches!(self.sema.types.get(ty), TypeKind::Struct(st) if st.is_tuple)
        {
            return true;
        }
        if let Some(gid) = self.sema.resolve_generic_type_path(segs, self.mod_id) {
            match &self.sema.generic_types[gid.0 as usize].kind {
                GenericTypeKind::Struct(sd) if matches!(sd.kind, StructKind::Tuple(_)) => {
                    return true;
                }
                GenericTypeKind::Alias(_) => return true,
                _ => {}
            }
        }
        if self
            .sema
            .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
            .is_some()
        {
            return true;
        }
        if segs.len() >= 2
            && self
                .sema
                .resolve_generic_enum_variant_path(segs, self.mod_id)
                .is_some()
        {
            return true;
        }
        if segs.len() == 1 {
            let mut cur = Some(self.mod_id);
            while let Some(m) = cur {
                if self.sema.modules[m]
                    .generic_enum_variants
                    .contains_key(&segs[0])
                {
                    return true;
                }
                cur = self.sema.modules[m].parent;
            }
        }
        false
    }

    pub(super) fn is_destructuring_lhs(&self, lhs: &Expr) -> bool {
        if is_dotdot_expr(lhs) {
            return true;
        }
        match &lhs.kind {
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } => {
                if segs.len() == 1
                    && segs[0] == "_"
                    && parent_ty_args.is_empty()
                    && ty_args.is_empty()
                {
                    return true;
                }
                if segs.len() == 1 && self.capturable_var_ty(&segs[0]).is_some() {
                    return false;
                }
                if let Some(ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    && matches!(self.sema.types.get(ty), TypeKind::Struct(st) if st.fields.is_empty())
                {
                    return true;
                }
                if let Some((ety, vidx)) =
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    && let TypeKind::Enum(et) = self.sema.types.get(ety)
                    && et.variants[vidx].fields.is_empty()
                {
                    return true;
                }
                false
            }
            ExprKind::Tuple(_) | ExprKind::Array(_) | ExprKind::StructLit { .. } => true,
            ExprKind::Call { callee, .. } => self.is_ctor_path_expr(callee),
            _ => false,
        }
    }

    fn infer_destructuring_lhs_ty(&mut self, lhs: &Expr) -> Option<TypeId> {
        match &lhs.kind {
            ExprKind::Path { segs, .. } if segs.as_slice() == ["_"] => None,
            ExprKind::Range {
                start: None,
                end: None,
                inclusive: false,
            } => None,
            ExprKind::Tuple(es) => {
                if es.is_empty() {
                    return Some(TY_UNIT);
                }
                if es.iter().any(is_dotdot_expr) {
                    return None;
                }
                let mut tys = Vec::with_capacity(es.len());
                for e in es {
                    tys.push(self.infer_destructuring_lhs_ty(e)?);
                }
                Some(self.sema.types.intern_tuple(tys))
            }
            ExprKind::Array(es) => {
                if es.iter().any(is_dotdot_expr) {
                    return None;
                }
                let et = es.iter().find_map(|e| self.infer_destructuring_lhs_ty(e))?;
                Some(self.sema.types.intern_array(et, es.len() as u64))
            }
            ExprKind::StructLit { path, ty_args, .. } => {
                if !ty_args.is_empty()
                    && let Some(gid) = self.sema.resolve_generic_type_path(path, self.mod_id)
                {
                    self.sema
                        .instantiate_generic_type(gid, ty_args, self.mod_id, self.self_ty, lhs.span)
                        .ok()
                } else {
                    self.sema
                        .resolve_type_path(path, self.mod_id, self.self_ty)
                        .or_else(|| {
                            self.sema
                                .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                                .map(|(et, _)| et)
                        })
                }
            }
            ExprKind::Call { callee, .. } => {
                if let ExprKind::Path { segs, .. } = &callee.kind {
                    self.sema
                        .resolve_type_path(segs, self.mod_id, self.self_ty)
                        .or_else(|| {
                            self.sema
                                .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                                .map(|(et, _)| et)
                        })
                } else {
                    None
                }
            }
            _ => self.quick_infer_expr_ty(lhs),
        }
    }

    pub(super) fn check_destructuring_assign(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // `_ = rhs;` is a wildcard place pattern: if `rhs` is a place expression, it must NOT
        // move or drop the place (matching `let _ = rhs;` in Rust).
        if matches!(
            &lhs.kind,
            ExprKind::Path { segs, parent_ty_args, ty_args }
                if segs.as_slice() == ["_"] && parent_ty_args.is_empty() && ty_args.is_empty()
        ) {
            let hr = self.check_expr(rhs, None)?;
            let rty = hr.ty;
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: HirBlock {
                        stmts: vec![HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::Wildcard,
                                ty: rty,
                                span: lhs.span,
                            },
                            init: Some(hr),
                            span,
                        }],
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    },
                },
                ty: TY_UNIT,
                span,
            });
        }
        // When both sides are matching tuple literals without `..`, propagate
        // per-element expected types so e.g. `(_, a) = (1, 2)` types `2` as `a`'s type.
        let hr = if let (ExprKind::Tuple(ls), ExprKind::Tuple(rs)) = (&lhs.kind, &rhs.kind)
            && ls.len() == rs.len()
            && !ls.iter().any(is_dotdot_expr)
        {
            if rs.is_empty() {
                HirExpr {
                    kind: HirExprKind::Unit,
                    ty: TY_UNIT,
                    span: rhs.span,
                }
            } else {
                let mut h_elems = Vec::with_capacity(rs.len());
                let mut tys = Vec::with_capacity(rs.len());
                for (le, re) in ls.iter().zip(rs.iter()) {
                    let exp = self.infer_destructuring_lhs_ty(le);
                    let he = self.check_expr(re, exp)?;
                    let he = if let Some(et) = exp {
                        self.coerce_expr(he, et)?
                    } else {
                        he
                    };
                    tys.push(he.ty);
                    h_elems.push(he);
                }
                let tty = self.sema.types.intern_tuple(tys);
                HirExpr {
                    kind: HirExprKind::TupleInit(h_elems),
                    ty: tty,
                    span: rhs.span,
                }
            }
        } else {
            let exp = self.infer_destructuring_lhs_ty(lhs);
            let he = self.check_expr(rhs, exp)?;
            if let Some(et) = exp {
                self.coerce_expr(he, et)?
            } else {
                he
            }
        };

        let tmp_ty = hr.ty;
        let tmp_lid = self.alloc_local(String::from("__destr_tmp"), tmp_ty, false, false, span);
        let mut stmts = vec![HirStmt::Let {
            pat: HirPat {
                kind: HirPatKind::Binding {
                    local: tmp_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: tmp_ty,
                span,
            },
            init: Some(hr),
            span,
        }];
        let tmp_expr = HirExpr {
            kind: HirExprKind::Local(tmp_lid),
            ty: tmp_ty,
            span,
        };
        self.emit_destructure_assign(lhs, tmp_expr, &mut stmts, span)?;
        Ok(HirExpr {
            kind: HirExprKind::Block {
                label_id: None,
                block: HirBlock {
                    stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                },
            },
            ty: TY_UNIT,
            span,
        })
    }

    fn emit_destructure_assign(
        &mut self,
        lhs: &Expr,
        val: HirExpr,
        stmts: &mut Vec<HirStmt>,
        span: Span,
    ) -> Result<(), RustError> {
        if is_dotdot_expr(lhs) {
            return Ok(());
        }
        if let ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } = &lhs.kind
        {
            if segs.len() == 1 && segs[0] == "_" && parent_ty_args.is_empty() && ty_args.is_empty()
            {
                return Ok(());
            }
            if !(segs.len() == 1 && self.capturable_var_ty(&segs[0]).is_some()) {
                if let Some(ty) = self.sema.resolve_type_path(segs, self.mod_id, self.self_ty)
                    && matches!(self.sema.types.get(ty), TypeKind::Struct(st) if st.fields.is_empty())
                {
                    let _ = self.coerce_expr(val, ty)?;
                    return Ok(());
                }
                if let Some((ety, vidx)) =
                    self.sema
                        .resolve_enum_variant_path(segs, self.mod_id, self.self_ty)
                    && let TypeKind::Enum(et) = self.sema.types.get(ety)
                    && et.variants[vidx].fields.is_empty()
                {
                    let _ = self.coerce_expr(val, ety)?;
                    return Ok(());
                }
            }
        }
        match &lhs.kind {
            ExprKind::Tuple(elems) => {
                if elems.is_empty() || (elems.len() == 1 && is_dotdot_expr(&elems[0])) {
                    return Ok(());
                }
                let TypeKind::Tuple(tt) = self.sema.types.get(val.ty).clone() else {
                    return Err(RustError::new(
                        Phase::Sema,
                        lhs.span,
                        format!(
                            "cannot destructure `{}` as tuple",
                            self.sema.types.type_name(val.ty)
                        ),
                    ));
                };
                let n = tt.elems.len();
                let dot_pos = elems.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&elems[..p], &elems[p + 1..]),
                    None => (&elems[..], &[][..]),
                };
                if dot_pos.is_none() && elems.len() != n
                    || dot_pos.is_some() && prefix.len() + suffix.len() > n
                {
                    return Err(RustError::new(
                        Phase::Sema,
                        lhs.span,
                        format!("tuple destructuring arity mismatch: expected {n} elements"),
                    ));
                }
                for (i, e) in prefix.iter().enumerate() {
                    let fe = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(val.clone()),
                            field_idx: i,
                            offset: tt.offsets[i],
                            is_packed: false,
                        },
                        ty: tt.elems[i],
                        span: e.span,
                    };
                    self.emit_destructure_assign(e, fe, stmts, e.span)?;
                }
                let suf_start = n - suffix.len();
                for (j, e) in suffix.iter().enumerate() {
                    let idx = suf_start + j;
                    let fe = HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(val.clone()),
                            field_idx: idx,
                            offset: tt.offsets[idx],
                            is_packed: false,
                        },
                        ty: tt.elems[idx],
                        span: e.span,
                    };
                    self.emit_destructure_assign(e, fe, stmts, e.span)?;
                }
                Ok(())
            }
            ExprKind::Array(elems) => {
                let TypeKind::Array { elem: elem_ty, len } = self.sema.types.get(val.ty).clone()
                else {
                    return Err(RustError::new(
                        Phase::Sema,
                        lhs.span,
                        format!(
                            "cannot destructure `{}` as array",
                            self.sema.types.type_name(val.ty)
                        ),
                    ));
                };
                let n = len as usize;
                let dot_pos = elems.iter().position(is_dotdot_expr);
                let (prefix, suffix) = match dot_pos {
                    Some(p) => (&elems[..p], &elems[p + 1..]),
                    None => (&elems[..], &[][..]),
                };
                if dot_pos.is_none() && elems.len() != n
                    || dot_pos.is_some() && prefix.len() + suffix.len() > n
                {
                    return Err(RustError::new(
                        Phase::Sema,
                        lhs.span,
                        format!("array destructuring length mismatch: expected {n}"),
                    ));
                }
                for (i, e) in prefix.iter().enumerate() {
                    let ee = HirExpr {
                        kind: HirExprKind::Index {
                            base: Box::new(val.clone()),
                            index: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(i as i128),
                                ty: TY_USIZE,
                                span: e.span,
                            }),
                        },
                        ty: elem_ty,
                        span: e.span,
                    };
                    self.emit_destructure_assign(e, ee, stmts, e.span)?;
                }
                let suf_start = n - suffix.len();
                for (j, e) in suffix.iter().enumerate() {
                    let idx = suf_start + j;
                    let ee = HirExpr {
                        kind: HirExprKind::Index {
                            base: Box::new(val.clone()),
                            index: Box::new(HirExpr {
                                kind: HirExprKind::IntLit(idx as i128),
                                ty: TY_USIZE,
                                span: e.span,
                            }),
                        },
                        ty: elem_ty,
                        span: e.span,
                    };
                    self.emit_destructure_assign(e, ee, stmts, e.span)?;
                }
                Ok(())
            }
            ExprKind::StructLit { path, fields, .. } => match self.sema.types.get(val.ty).clone() {
                TypeKind::Struct(st) => {
                    for (fname, fexpr) in fields {
                        let Some((fidx, fi)) =
                            st.fields.iter().enumerate().find(|(_, f)| f.name == *fname)
                        else {
                            return Err(RustError::new(
                                Phase::Sema,
                                fexpr.span,
                                format!("no field `{fname}` on struct `{}`", st.name),
                            ));
                        };
                        let fe = HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(val.clone()),
                                field_idx: fidx,
                                offset: fi.offset,
                                is_packed: st.repr.packed.is_some(),
                            },
                            ty: fi.ty,
                            span: fexpr.span,
                        };
                        self.emit_destructure_assign(fexpr, fe, stmts, fexpr.span)?;
                    }
                    Ok(())
                }
                TypeKind::Enum(et) => {
                    let vname = path.last().map(String::as_str).unwrap_or("");
                    let Some((v_idx, var)) = et
                        .variants
                        .iter()
                        .enumerate()
                        .find(|(_, v)| v.name == vname)
                    else {
                        return Err(RustError::new(
                            Phase::Sema,
                            lhs.span,
                            format!("unknown variant `{vname}` on enum `{}`", et.name),
                        ));
                    };
                    let mut pat_fields = Vec::new();
                    let mut pending: Vec<(&Expr, LocalId, TypeId)> = Vec::new();
                    for (fname, fexpr) in fields {
                        let Some((fidx, fi)) = var
                            .fields
                            .iter()
                            .enumerate()
                            .find(|(_, f)| f.name == *fname)
                        else {
                            return Err(RustError::new(
                                Phase::Sema,
                                fexpr.span,
                                format!("unknown field `{fname}` on variant `{vname}`"),
                            ));
                        };
                        let tlid = self.alloc_local(
                            String::from("__destr_vf"),
                            fi.ty,
                            false,
                            false,
                            fexpr.span,
                        );
                        pat_fields.push((
                            fidx,
                            HirPat {
                                kind: HirPatKind::Binding {
                                    local: tlid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: fi.ty,
                                span: fexpr.span,
                            },
                        ));
                        pending.push((fexpr, tlid, fi.ty));
                    }
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::EnumVariant {
                                variant_idx: v_idx,
                                discriminant: var.discriminant,
                                fields: pat_fields,
                            },
                            ty: val.ty,
                            span: lhs.span,
                        },
                        init: Some(val),
                        span: lhs.span,
                    });
                    for (fexpr, tlid, fty) in pending {
                        let fe = HirExpr {
                            kind: HirExprKind::Local(tlid),
                            ty: fty,
                            span: fexpr.span,
                        };
                        self.emit_destructure_assign(fexpr, fe, stmts, fexpr.span)?;
                    }
                    Ok(())
                }
                _ => Err(RustError::new(
                    Phase::Sema,
                    lhs.span,
                    format!(
                        "cannot destructure `{}` as struct",
                        self.sema.types.type_name(val.ty)
                    ),
                )),
            },
            ExprKind::Call { callee, args } if self.is_ctor_path_expr(callee) => {
                match self.sema.types.get(val.ty).clone() {
                    TypeKind::Struct(st) => {
                        let n = st.fields.len();
                        let dot_pos = args.iter().position(is_dotdot_expr);
                        let (prefix, suffix) = match dot_pos {
                            Some(p) => (&args[..p], &args[p + 1..]),
                            None => (&args[..], &[][..]),
                        };
                        if dot_pos.is_none() && args.len() != n
                            || dot_pos.is_some() && prefix.len() + suffix.len() > n
                        {
                            return Err(RustError::new(
                                Phase::Sema,
                                lhs.span,
                                format!("tuple struct `{}` destructuring arity mismatch", st.name),
                            ));
                        }
                        for (i, a) in prefix.iter().enumerate() {
                            let fi = &st.fields[i];
                            let fe = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(val.clone()),
                                    field_idx: i,
                                    offset: fi.offset,
                                    is_packed: st.repr.packed.is_some(),
                                },
                                ty: fi.ty,
                                span: a.span,
                            };
                            self.emit_destructure_assign(a, fe, stmts, a.span)?;
                        }
                        let suf_start = n - suffix.len();
                        for (j, a) in suffix.iter().enumerate() {
                            let idx = suf_start + j;
                            let fi = &st.fields[idx];
                            let fe = HirExpr {
                                kind: HirExprKind::Field {
                                    base: Box::new(val.clone()),
                                    field_idx: idx,
                                    offset: fi.offset,
                                    is_packed: st.repr.packed.is_some(),
                                },
                                ty: fi.ty,
                                span: a.span,
                            };
                            self.emit_destructure_assign(a, fe, stmts, a.span)?;
                        }
                        Ok(())
                    }
                    TypeKind::Enum(et) => {
                        let vname = match &callee.kind {
                            ExprKind::Path { segs, .. } => {
                                segs.last().map(String::as_str).unwrap_or("")
                            }
                            _ => "",
                        };
                        let Some((v_idx, var)) = et
                            .variants
                            .iter()
                            .enumerate()
                            .find(|(_, v)| v.name == vname)
                        else {
                            return Err(RustError::new(
                                Phase::Sema,
                                lhs.span,
                                format!("unknown variant `{vname}` on enum `{}`", et.name),
                            ));
                        };
                        let n = var.fields.len();
                        let dot_pos = args.iter().position(is_dotdot_expr);
                        let (prefix, suffix) = match dot_pos {
                            Some(p) => (&args[..p], &args[p + 1..]),
                            None => (&args[..], &[][..]),
                        };
                        if dot_pos.is_none() && args.len() != n
                            || dot_pos.is_some() && prefix.len() + suffix.len() > n
                        {
                            return Err(RustError::new(
                                Phase::Sema,
                                lhs.span,
                                format!("variant `{vname}` destructuring arity mismatch"),
                            ));
                        }
                        let mut pat_fields = Vec::new();
                        let mut pending: Vec<(&Expr, LocalId, TypeId)> = Vec::new();
                        for (i, a) in prefix.iter().enumerate() {
                            let fty = var.fields[i].ty;
                            let tlid = self.alloc_local(
                                String::from("__destr_ef"),
                                fty,
                                false,
                                false,
                                a.span,
                            );
                            pat_fields.push((
                                i,
                                HirPat {
                                    kind: HirPatKind::Binding {
                                        local: tlid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: fty,
                                    span: a.span,
                                },
                            ));
                            pending.push((a, tlid, fty));
                        }
                        let suf_start = n - suffix.len();
                        for (j, a) in suffix.iter().enumerate() {
                            let idx = suf_start + j;
                            let fty = var.fields[idx].ty;
                            let tlid = self.alloc_local(
                                String::from("__destr_ef"),
                                fty,
                                false,
                                false,
                                a.span,
                            );
                            pat_fields.push((
                                idx,
                                HirPat {
                                    kind: HirPatKind::Binding {
                                        local: tlid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: fty,
                                    span: a.span,
                                },
                            ));
                            pending.push((a, tlid, fty));
                        }
                        stmts.push(HirStmt::Let {
                            pat: HirPat {
                                kind: HirPatKind::EnumVariant {
                                    variant_idx: v_idx,
                                    discriminant: var.discriminant,
                                    fields: pat_fields,
                                },
                                ty: val.ty,
                                span: lhs.span,
                            },
                            init: Some(val),
                            span: lhs.span,
                        });
                        for (a, tlid, fty) in pending {
                            let fe = HirExpr {
                                kind: HirExprKind::Local(tlid),
                                ty: fty,
                                span: a.span,
                            };
                            self.emit_destructure_assign(a, fe, stmts, a.span)?;
                        }
                        Ok(())
                    }
                    _ => Err(RustError::new(
                        Phase::Sema,
                        lhs.span,
                        format!(
                            "cannot destructure `{}` with constructor pattern",
                            self.sema.types.type_name(val.ty)
                        ),
                    )),
                }
            }
            _ => {
                let hl = self.check_mut_place_expr(lhs)?;
                self.check_assign_mutability(&hl, false, span)?;
                let val = self.coerce_expr(val, hl.ty)?;
                stmts.push(HirStmt::Expr {
                    expr: HirExpr {
                        kind: HirExprKind::Assign {
                            lhs: Box::new(hl),
                            rhs: Box::new(val),
                        },
                        ty: TY_UNIT,
                        span,
                    },
                    span,
                });
                Ok(())
            }
        }
    }

    pub(super) fn check_struct_lit(
        &mut self,
        path: &[String],
        ty_args: &[GenericArg],
        fields: &[(String, Expr)],
        base: Option<&Expr>,
        expected: Option<TypeId>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        self.check_struct_lit_with_field_hint(path, ty_args, fields, base, expected, None, span)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn check_struct_lit_with_field_hint(
        &mut self,
        path: &[String],
        ty_args: &[GenericArg],
        fields: &[(String, Expr)],
        base: Option<&Expr>,
        expected: Option<TypeId>,
        extra_field_hint: Option<(&str, TypeId)>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        // 1. Concrete struct or union literal (unless shadowed by a local enum struct variant
        //    whose fields match, e.g. `use ParseState::*; Level { level_start }`).
        if ty_args.is_empty()
            && let Some(ty) = self.sema.resolve_type_path(path, self.mod_id, self.self_ty)
            && matches!(
                self.sema.types.get(ty),
                TypeKind::Struct(_) | TypeKind::Union(_)
            )
        {
            let shadowed_by_variant = path.len() == 1 && !fields.is_empty() && {
                let struct_has_all = match self.sema.types.get(ty) {
                    TypeKind::Struct(st) => fields
                        .iter()
                        .all(|(fnm, _)| st.fields.iter().any(|f| f.name == *fnm)),
                    TypeKind::Union(un) => fields
                        .iter()
                        .all(|(fnm, _)| un.fields.iter().any(|f| f.name == *fnm)),
                    _ => true,
                };
                !struct_has_all
                    && self
                        .sema
                        .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
                        .is_some()
            };
            if !shadowed_by_variant {
                return self.check_concrete_struct_or_union_lit(ty, fields, base, span);
            }
        }

        // 2. Generic struct, union, or type alias literal: `Pair { a: 1, b: 2 }` / `Pair::<i32, f64> { ... }`.
        if let Some(mut gid) = self.sema.resolve_generic_type_path(path, self.mod_id) {
            let mut tpl = self.sema.generic_types[gid.0 as usize].clone();
            let mut inf_types = BTreeMap::new();
            let mut inf_consts = BTreeMap::new();
            if let GenericTypeKind::Alias(alias_te) = &tpl.kind {
                if !ty_args.is_empty() || tpl.generics.is_empty() {
                    let ty = self.sema.instantiate_generic_type(
                        gid,
                        ty_args,
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    return self.check_concrete_struct_or_union_lit(ty, fields, base, span);
                }
                if let Some(exp) = expected {
                    let mut a_types = BTreeMap::new();
                    let mut a_consts = BTreeMap::new();
                    self.sema.unify_type_expr(
                        alias_te,
                        exp,
                        &tpl.generics,
                        &mut a_types,
                        &mut a_consts,
                        tpl.mod_id,
                        self.self_ty,
                    );
                    if let Ok((_, mono_args)) = self.finalize_generic_bindings(
                        &tpl.name,
                        &tpl.generics,
                        &a_types,
                        &a_consts,
                        tpl.mod_id,
                        span,
                    ) && let Ok(ty) = self
                        .sema
                        .instantiate_generic_type_mono(gid, mono_args, span)
                    {
                        return self.check_concrete_struct_or_union_lit(ty, fields, base, span);
                    }
                }
                // Unwrap generic type alias to its underlying generic struct/union,
                // preserving any concrete arguments fixed by the alias definition.
                let mut cur_te = alias_te.clone();
                let mut cur_mod = tpl.mod_id;
                let mut cur_gens = tpl.generics.clone();
                for _ in 0..8 {
                    if let TypeExprKind::Path {
                        segs: target_segs,
                        args: target_args,
                    } = &cur_te.kind
                        && let Some(next_gid) =
                            self.sema.resolve_generic_type_path(target_segs, cur_mod)
                    {
                        let next_tpl = self.sema.generic_types[next_gid.0 as usize].clone();
                        match &next_tpl.kind {
                            GenericTypeKind::Alias(next_alias) => {
                                cur_te = next_alias.clone();
                                cur_mod = next_tpl.mod_id;
                                cur_gens = next_tpl.generics;
                            }
                            _ => {
                                for (gp, ga) in next_tpl.generics.iter().zip(target_args.iter()) {
                                    if let (
                                        GenericParam::Type { name, .. },
                                        GenericArg::Type(ate),
                                    ) = (gp, ga)
                                    {
                                        let mentions_alias_param = cur_gens.iter().any(|ag| {
                                            let an = match ag {
                                                GenericParam::Type { name, .. }
                                                | GenericParam::Const { name, .. } => name.as_str(),
                                            };
                                            super::ast_util::type_expr_mentions_ident(ate, an)
                                        });
                                        if !mentions_alias_param
                                            && let Ok(cty) =
                                                self.sema.resolve_type(ate, cur_mod, self.self_ty)
                                        {
                                            inf_types.insert(name.clone(), cty);
                                        }
                                    }
                                }
                                gid = next_gid;
                                tpl = next_tpl;
                                break;
                            }
                        }
                    } else {
                        break;
                    }
                }
                if matches!(tpl.kind, GenericTypeKind::Alias(_)) {
                    let ty = self.sema.instantiate_generic_type(
                        gid,
                        ty_args,
                        self.mod_id,
                        self.self_ty,
                        span,
                    )?;
                    return self.check_concrete_struct_or_union_lit(ty, fields, base, span);
                }
            }
            let decl_fields: Vec<FieldDecl> = match &tpl.kind {
                GenericTypeKind::Struct(StructDecl {
                    kind: StructKind::Named(nfs),
                    ..
                }) => nfs.clone(),
                GenericTypeKind::Union(ud) => ud.fields.clone(),
                _ => Vec::new(),
            };
            self.bind_explicit_generic_args(
                &tpl.generics,
                ty_args,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                span,
            )?;
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                expected,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
            if let Some((hfield, hty)) = extra_field_hint
                && let Some(nf) = decl_fields.iter().find(|f| f.name == hfield)
            {
                self.sema.unify_type_expr(
                    &nf.ty,
                    hty,
                    &tpl.generics,
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                    None,
                );
            }

            let checked_base = if let Some(bexpr) = base {
                let hb = self.check_expr(bexpr, expected)?;
                self.seed_from_expected_generic(
                    gid,
                    &tpl.generics,
                    Some(hb.ty),
                    &mut inf_types,
                    &mut inf_consts,
                    tpl.mod_id,
                );
                Some((bexpr.span, hb))
            } else {
                None
            };

            let mut checked_fields: BTreeMap<String, HirExpr> = BTreeMap::new();
            for pass_deferred in [false, true] {
                for (fname, fexpr) in fields {
                    let is_deferred = is_untyped_num_lit(fexpr)
                        || expr_needs_inference_hint(fexpr)
                        || matches!(fexpr.kind, ExprKind::Closure { .. });
                    if is_deferred != pass_deferred {
                        continue;
                    }
                    let Some(nf) = decl_fields.iter().find(|f| f.name == *fname) else {
                        return Err(RustError::new(
                            Phase::Sema,
                            fexpr.span,
                            format!("unknown field `{fname}` on `{}`", tpl.name),
                        ));
                    };
                    let mut hint = self
                        .try_resolve_under(&nf.ty, tpl.mod_id, None, None, &inf_types, &inf_consts)
                        .or_else(|| {
                            self.unsized_slice_field_hint(
                                &nf.ty,
                                gid,
                                &tpl.generics,
                                tpl.mod_id,
                                expected,
                                &inf_types,
                                &inf_consts,
                            )
                        });
                    if hint.is_none()
                        && matches!(fexpr.kind, ExprKind::Closure { .. })
                        && let Some(field_csig) = self.closure_hint_for_param(
                            &nf.ty,
                            &tpl.generics,
                            tpl.mod_id,
                            None,
                            None,
                            &inf_types,
                            &inf_consts,
                            None,
                        )
                    {
                        let prev_csig = self.expected_closure_sig.take();
                        self.expected_closure_sig = Some(field_csig);
                        let hres = self.check_expr(fexpr, hint);
                        self.expected_closure_sig = prev_csig;
                        let hf = hres?;
                        self.sema.unify_type_expr(
                            &nf.ty,
                            hf.ty,
                            &tpl.generics,
                            &mut inf_types,
                            &mut inf_consts,
                            tpl.mod_id,
                            None,
                        );
                        checked_fields.insert(fname.clone(), hf);
                        continue;
                    }
                    if hint.is_none() && pass_deferred {
                        let mut def_types = inf_types.clone();
                        let mut def_consts = inf_consts.clone();
                        let mut added_def = false;
                        for gp in &tpl.generics {
                            match gp {
                                GenericParam::Type {
                                    name,
                                    default: Some(dte),
                                    ..
                                } if !def_types.contains_key(name) => {
                                    if let Some(dt) = self.try_resolve_under(
                                        dte,
                                        tpl.mod_id,
                                        None,
                                        None,
                                        &def_types,
                                        &def_consts,
                                    ) {
                                        def_types.insert(name.clone(), dt);
                                        added_def = true;
                                    }
                                }
                                GenericParam::Const {
                                    name,
                                    ty: cty_te,
                                    default: Some(dexpr),
                                    ..
                                } if !def_consts.contains_key(name) => {
                                    if let Some(cty) = self.try_resolve_under(
                                        cty_te,
                                        tpl.mod_id,
                                        None,
                                        None,
                                        &def_types,
                                        &def_consts,
                                    ) && let Ok((cv, _)) = self.sema.eval_const_expr(
                                        dexpr,
                                        Some(cty),
                                        tpl.mod_id,
                                        None,
                                    ) && let Some(v) = cv.as_i128()
                                    {
                                        def_consts.insert(name.clone(), (v, cty));
                                        added_def = true;
                                    }
                                }
                                _ => {}
                            }
                        }
                        if added_def {
                            hint = self.try_resolve_under(
                                &nf.ty,
                                tpl.mod_id,
                                None,
                                None,
                                &def_types,
                                &def_consts,
                            );
                        }
                    }
                    let hf = self.check_expr(fexpr, hint)?;
                    self.sema.unify_type_expr(
                        &nf.ty,
                        hf.ty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                    checked_fields.insert(fname.clone(), hf);
                }
            }

            let (_, mono_args) = self.finalize_generic_bindings(
                &tpl.name,
                &tpl.generics,
                &inf_types,
                &inf_consts,
                tpl.mod_id,
                span,
            )?;
            let ty = self
                .sema
                .instantiate_generic_type_mono(gid, mono_args, span)?;
            let field_order: Vec<String> = fields.iter().map(|(n, _)| n.clone()).collect();
            return self.finish_struct_or_union_lit(
                ty,
                checked_fields,
                &field_order,
                checked_base,
                span,
            );
        }

        // 3. Concrete enum struct-variant literal: `Shape::Rect { w: 3, h: 4 }`.
        if ty_args.is_empty()
            && let Some((enum_ty, v_idx)) =
                self.sema
                    .resolve_enum_variant_path(path, self.mod_id, self.self_ty)
        {
            return self.check_concrete_enum_struct_variant_lit(enum_ty, v_idx, fields, span);
        }

        // 4. Generic enum struct-variant literal: `Msg::Move { x: 1, y: 2 }` / `Msg::<i32>::Move { ... }`.
        if let Some((gid, v_idx)) = self
            .sema
            .resolve_generic_enum_variant_path(path, self.mod_id)
        {
            let tpl = self.sema.generic_types[gid.0 as usize].clone();
            let GenericTypeKind::Enum(ed) = &tpl.kind else {
                unreachable!();
            };
            let variant = &ed.variants[v_idx];
            let vfield_tes: Vec<(String, TypeExpr)> = match &variant.kind {
                StructKind::Named(nfs) => {
                    nfs.iter().map(|f| (f.name.clone(), f.ty.clone())).collect()
                }
                StructKind::Tuple(tfs) => tfs
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (format!("{i}"), f.ty.clone()))
                    .collect(),
                StructKind::Unit => {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("variant `{}` does not have named fields", variant.name),
                    ));
                }
            };
            let mut inf_types = BTreeMap::new();
            let mut inf_consts = BTreeMap::new();
            self.bind_explicit_generic_args(
                &tpl.generics,
                ty_args,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
                span,
            )?;
            self.seed_from_expected_generic(
                gid,
                &tpl.generics,
                expected,
                &mut inf_types,
                &mut inf_consts,
                tpl.mod_id,
            );
            let mut checked_fields: BTreeMap<String, HirExpr> = BTreeMap::new();
            for pass_untyped in [false, true] {
                for (fname, fexpr) in fields {
                    if is_untyped_num_lit(fexpr) != pass_untyped {
                        continue;
                    }
                    let Some((_, nf_ty)) = vfield_tes.iter().find(|(n, _)| n == fname) else {
                        return Err(RustError::new(
                            Phase::Sema,
                            fexpr.span,
                            format!(
                                "unknown field `{fname}` on variant `{}::{}`",
                                tpl.name, variant.name
                            ),
                        ));
                    };
                    let hint = self
                        .try_resolve_under(nf_ty, tpl.mod_id, None, None, &inf_types, &inf_consts)
                        .or_else(|| {
                            self.unsized_slice_field_hint(
                                nf_ty,
                                gid,
                                &tpl.generics,
                                tpl.mod_id,
                                expected,
                                &inf_types,
                                &inf_consts,
                            )
                        });
                    let hf = self.check_expr(fexpr, hint)?;
                    self.sema.unify_type_expr(
                        nf_ty,
                        hf.ty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                    checked_fields.insert(fname.clone(), hf);
                }
            }
            let (_, mono_args) = self.finalize_generic_bindings(
                &tpl.name,
                &tpl.generics,
                &inf_types,
                &inf_consts,
                tpl.mod_id,
                span,
            )?;
            let enum_ty = self
                .sema
                .instantiate_generic_type_mono(gid, mono_args, span)?;
            let (disc, vfields, ename, vname) = match self.sema.types.get(enum_ty) {
                TypeKind::Enum(e) => {
                    let v = &e.variants[v_idx];
                    (
                        v.discriminant,
                        v.fields.clone(),
                        e.name.clone(),
                        v.name.clone(),
                    )
                }
                _ => unreachable!(),
            };
            let mut out_fields = Vec::with_capacity(vfields.len());
            let mut seen = alloc::collections::BTreeSet::new();
            for (fname, _) in fields {
                if let Some((idx, fi)) = vfields.iter().enumerate().find(|(_, f)| f.name == *fname)
                    && let Some(hf) = checked_fields.remove(fname)
                {
                    seen.insert(idx);
                    out_fields.push((idx, self.coerce_expr(hf, fi.ty)?));
                }
            }
            for (idx, fi) in vfields.iter().enumerate() {
                if !seen.contains(&idx) {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("missing field `{}` in variant `{ename}::{vname}`", fi.name),
                    ));
                }
            }
            return Ok(HirExpr {
                kind: HirExprKind::EnumInit {
                    variant_idx: v_idx,
                    discriminant: disc,
                    fields: out_fields,
                },
                ty: enum_ty,
                span,
            });
        }

        Err(RustError::new(
            Phase::Sema,
            span,
            format!("unknown struct or enum variant `{}`", path.join("::")),
        ))
    }

    fn check_concrete_struct_or_union_lit(
        &mut self,
        ty: TypeId,
        fields: &[(String, Expr)],
        base: Option<&Expr>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let checked_base = if let Some(bexpr) = base {
            let hb = self.check_expr(bexpr, Some(ty))?;
            Some((bexpr.span, hb))
        } else {
            None
        };
        let mut checked_fields: BTreeMap<String, HirExpr> = BTreeMap::new();
        match self.sema.types.get(ty).clone() {
            TypeKind::Struct(st) => {
                for (fname, fexpr) in fields {
                    let Some(fi) = st.fields.iter().find(|f| f.name == *fname) else {
                        return Err(RustError::new(
                            Phase::Sema,
                            fexpr.span,
                            format!("unknown field `{fname}` on struct `{}`", st.name),
                        ));
                    };
                    let hf = self.check_expr(fexpr, Some(fi.ty))?;
                    checked_fields.insert(fname.clone(), hf);
                }
            }
            TypeKind::Union(ut) => {
                if fields.len() != 1 {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "union literal must initialize exactly one field",
                    ));
                }
                let (fname, fexpr) = &fields[0];
                let Some(fi) = ut.fields.iter().find(|f| f.name == *fname) else {
                    return Err(RustError::new(
                        Phase::Sema,
                        fexpr.span,
                        format!("unknown field `{fname}` on union `{}`", ut.name),
                    ));
                };
                let hf = self.check_expr(fexpr, Some(fi.ty))?;
                checked_fields.insert(fname.clone(), hf);
            }
            _ => unreachable!(),
        }
        let field_order: Vec<String> = fields.iter().map(|(n, _)| n.clone()).collect();
        self.finish_struct_or_union_lit(ty, checked_fields, &field_order, checked_base, span)
    }

    fn finish_struct_or_union_lit(
        &mut self,
        ty: TypeId,
        mut checked_fields: BTreeMap<String, HirExpr>,
        field_order: &[String],
        checked_base: Option<(Span, HirExpr)>,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        match self.sema.types.get(ty).clone() {
            TypeKind::Struct(st) => {
                enum BaseSource {
                    None,
                    Place(HirExpr),
                    Temp(LocalId, HirExpr),
                }
                fn is_pure_fru_place(e: &HirExpr) -> bool {
                    match &e.kind {
                        HirExprKind::Local(_) | HirExprKind::Global(_) => true,
                        HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
                            is_pure_fru_place(base)
                        }
                        _ => false,
                    }
                }
                let base_source = if let Some((bspan, hb)) = checked_base {
                    let hb = self.coerce_expr(hb, ty)?;
                    if is_pure_fru_place(&hb) {
                        BaseSource::Place(hb)
                    } else {
                        let lid = self.alloc_local(
                            String::from("__struct_base"),
                            ty,
                            false,
                            false,
                            bspan,
                        );
                        BaseSource::Temp(lid, hb)
                    }
                } else {
                    BaseSource::None
                };
                let has_base = !matches!(base_source, BaseSource::None);
                let mut seen = alloc::collections::BTreeSet::new();
                let mut stmts: Vec<HirStmt> = Vec::new();
                let mut out_fields = Vec::with_capacity(st.fields.len());
                for fname in field_order {
                    if let Some((idx, fi)) =
                        st.fields.iter().enumerate().find(|(_, f)| f.name == *fname)
                        && let Some(hf) = checked_fields.remove(fname)
                    {
                        seen.insert(idx);
                        let coerced = self.coerce_expr(hf, fi.ty)?;
                        if has_base {
                            let flid = self.alloc_local(
                                format!("__sf_{idx}"),
                                fi.ty,
                                false,
                                false,
                                coerced.span,
                            );
                            let fsp = coerced.span;
                            stmts.push(HirStmt::Let {
                                pat: HirPat {
                                    kind: HirPatKind::Binding {
                                        local: flid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: fi.ty,
                                    span: fsp,
                                },
                                init: Some(coerced),
                                span: fsp,
                            });
                            out_fields.push((
                                idx,
                                HirExpr {
                                    kind: HirExprKind::Local(flid),
                                    ty: fi.ty,
                                    span: fsp,
                                },
                            ));
                        } else {
                            out_fields.push((idx, coerced));
                        }
                    }
                }
                for (idx, fi) in st.fields.iter().enumerate() {
                    if seen.contains(&idx) {
                        continue;
                    }
                    let base_expr = match &base_source {
                        BaseSource::Place(hb) => hb.clone(),
                        BaseSource::Temp(blid, _) => HirExpr {
                            kind: HirExprKind::Local(*blid),
                            ty,
                            span,
                        },
                        BaseSource::None => {
                            if let Some((def_expr, def_mod)) = self
                                .sema
                                .struct_field_defaults
                                .get(&(ty, fi.name.clone()))
                                .cloned()
                            {
                                let prev_mod = self.mod_id;
                                self.mod_id = def_mod;
                                let val_res = self.check_expr(&def_expr, Some(fi.ty));
                                self.mod_id = prev_mod;
                                let hv = val_res?;
                                let coerced = self.coerce_expr(hv, fi.ty)?;
                                out_fields.push((idx, coerced));
                                continue;
                            }
                            return Err(RustError::new(
                                Phase::Sema,
                                span,
                                format!(
                                    "missing field `{}` in initializer of `{}`",
                                    fi.name, st.name
                                ),
                            ));
                        }
                    };
                    out_fields.push((
                        idx,
                        HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(base_expr),
                                field_idx: idx,
                                offset: fi.offset,
                                is_packed: st.repr.packed.is_some(),
                            },
                            ty: fi.ty,
                            span,
                        },
                    ));
                }
                let init_expr = HirExpr {
                    kind: HirExprKind::StructInit { fields: out_fields },
                    ty,
                    span,
                };
                if let BaseSource::Temp(blid, hb) = base_source {
                    stmts.push(HirStmt::Let {
                        pat: HirPat {
                            kind: HirPatKind::Binding {
                                local: blid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span: hb.span,
                        },
                        init: Some(hb),
                        span,
                    });
                }
                if !stmts.is_empty() {
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: HirBlock {
                                stmts,
                                tail: Some(Box::new(init_expr)),
                                ty,
                                span,
                            },
                        },
                        ty,
                        span,
                    });
                }
                Ok(init_expr)
            }
            TypeKind::Union(ut) => {
                if checked_fields.len() != 1 {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "union literal must initialize exactly one field",
                    ));
                }
                let (fname, hf) = checked_fields.into_iter().next().unwrap();
                let Some((idx, fi)) = ut.fields.iter().enumerate().find(|(_, f)| f.name == fname)
                else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("unknown field `{fname}` on union `{}`", ut.name),
                    ));
                };
                let hf = self.coerce_expr(hf, fi.ty)?;
                Ok(HirExpr {
                    kind: HirExprKind::UnionInit {
                        field_idx: idx,
                        value: Box::new(hf),
                    },
                    ty,
                    span,
                })
            }
            _ => Err(RustError::new(
                Phase::Sema,
                span,
                format!(
                    "`{}` is not a struct or union",
                    self.sema.types.type_name(ty)
                ),
            )),
        }
    }

    fn check_concrete_enum_struct_variant_lit(
        &mut self,
        enum_ty: TypeId,
        v_idx: usize,
        fields: &[(String, Expr)],
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let (disc, vfields, ename, vname) = match self.sema.types.get(enum_ty) {
            TypeKind::Enum(e) => {
                let v = &e.variants[v_idx];
                (
                    v.discriminant,
                    v.fields.clone(),
                    e.name.clone(),
                    v.name.clone(),
                )
            }
            _ => unreachable!(),
        };
        let mut provided: BTreeMap<usize, HirExpr> = BTreeMap::new();
        for (fname, fexpr) in fields {
            let Some((idx, fi)) = vfields.iter().enumerate().find(|(_, f)| f.name == *fname) else {
                return Err(RustError::new(
                    Phase::Sema,
                    fexpr.span,
                    format!("unknown field `{fname}` on variant `{ename}::{vname}`"),
                ));
            };
            let hf = self.check_expr(fexpr, Some(fi.ty))?;
            let hf = self.coerce_expr(hf, fi.ty)?;
            provided.insert(idx, hf);
        }
        let mut out_fields = Vec::with_capacity(vfields.len());
        for (idx, fi) in vfields.iter().enumerate() {
            let Some(hf) = provided.remove(&idx) else {
                return Err(RustError::new(
                    Phase::Sema,
                    span,
                    format!("missing field `{}` in variant `{ename}::{vname}`", fi.name),
                ));
            };
            out_fields.push((idx, hf));
        }
        Ok(HirExpr {
            kind: HirExprKind::EnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: out_fields,
            },
            ty: enum_ty,
            span,
        })
    }
}
