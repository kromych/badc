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
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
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
            ExprKind::Tuple(_) | ExprKind::Array(_) | ExprKind::StructLit(_) => true,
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
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { path, ty_args, .. } = __sl.as_ref();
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
            ExprKind::Path { segs, args: __pa }
                if segs.as_slice() == ["_"] && __pa.parent_ty_args().is_empty() && __pa.ty_args().is_empty()
        ) {
            let hr = self.check_expr(rhs, None)?;
            let rty = hr.ty;
            return Ok(HirExpr {
                kind: HirExprKind::Block {
                    label_id: None,
                    block: Box::new(HirBlock {
                        stmts: vec![HirStmt::Let {
                            pat: Box::new(HirPat {
                                kind: HirPatKind::Wildcard,
                                ty: rty,
                                span: lhs.span,
                            }),
                            init: Some(Box::new(hr)),
                            span,
                        }],
                        tail: None,
                        ty: TY_UNIT,
                        span,
                    }),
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
            pat: Box::new(HirPat {
                kind: HirPatKind::Binding {
                    local: tmp_lid,
                    by_ref: false,
                    subpat: None,
                },
                ty: tmp_ty,
                span,
            }),
            init: Some(Box::new(hr)),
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
                block: Box::new(HirBlock {
                    stmts,
                    tail: None,
                    ty: TY_UNIT,
                    span,
                }),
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
        if let ExprKind::Path { segs, args: __pa } = &lhs.kind {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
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
                if self.sema.type_needs_drop(elem_ty) {
                    let mut elem_lids = Vec::with_capacity(n);
                    let mut pat_elems = Vec::with_capacity(n);
                    for i in 0..n {
                        let dlid = self.alloc_local(
                            alloc::format!("__destr_elem_{i}"),
                            elem_ty,
                            false,
                            false,
                            span,
                        );
                        elem_lids.push(dlid);
                        pat_elems.push((
                            i,
                            HirPat {
                                kind: HirPatKind::Binding {
                                    local: dlid,
                                    by_ref: false,
                                    subpat: None,
                                },
                                ty: elem_ty,
                                span,
                            },
                        ));
                    }
                    stmts.push(HirStmt::Let {
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Array { elems: pat_elems },
                            ty: val.ty,
                            span,
                        }),
                        init: Some(Box::new(val)),
                        span,
                    });
                    for (i, e) in prefix.iter().enumerate() {
                        let ee = HirExpr {
                            kind: HirExprKind::Local(elem_lids[i]),
                            ty: elem_ty,
                            span: e.span,
                        };
                        self.emit_destructure_assign(e, ee, stmts, e.span)?;
                    }
                    let suf_start = n - suffix.len();
                    for (j, e) in suffix.iter().enumerate() {
                        let idx = suf_start + j;
                        let ee = HirExpr {
                            kind: HirExprKind::Local(elem_lids[idx]),
                            ty: elem_ty,
                            span: e.span,
                        };
                        self.emit_destructure_assign(e, ee, stmts, e.span)?;
                    }
                    return Ok(());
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
            ExprKind::StructLit(__sl) => {
                let StructLitExpr { path, fields, .. } = __sl.as_ref();
                match self.sema.types.get(val.ty).clone() {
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
                            pat: Box::new(HirPat {
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                    variant_idx: v_idx,
                                    discriminant: var.discriminant,
                                    fields: pat_fields,
                                })),
                                ty: val.ty,
                                span: lhs.span,
                            }),
                            init: Some(Box::new(val)),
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
                }
            }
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
                            pat: Box::new(HirPat {
                                kind: HirPatKind::EnumVariant(Box::new(HirEnumVariantPat {
                                    variant_idx: v_idx,
                                    discriminant: var.discriminant,
                                    fields: pat_fields,
                                })),
                                ty: val.ty,
                                span: lhs.span,
                            }),
                            init: Some(Box::new(val)),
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
        self.check_struct_lit_inner(
            path,
            ty_args,
            fields,
            base,
            expected,
            extra_field_hint,
            &[],
            span,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn check_struct_lit_inner(
        &mut self,
        path: &[String],
        ty_args: &[GenericArg],
        fields: &[(String, Expr)],
        base: Option<&Expr>,
        expected: Option<TypeId>,
        extra_field_hint: Option<(&str, TypeId)>,
        seed_ty_args: &[(usize, TypeId)],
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
                                    if let (GenericParam::Type(__tp), GenericArg::Type(ate)) =
                                        (gp, ga)
                                        && let TypeGenericParam { name, .. } = __tp.as_ref()
                                    {
                                        let mentions_alias_param = cur_gens.iter().any(|ag| {
                                            let an = match ag {
                                                GenericParam::Const(__cp) => {
                                                    let ConstGenericParam { name, .. } =
                                                        __cp.as_ref();
                                                    name.as_str()
                                                }
                                                GenericParam::Type(__tp) => {
                                                    let TypeGenericParam { name, .. } =
                                                        __tp.as_ref();
                                                    name.as_str()
                                                }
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
                GenericTypeKind::Struct(StructDecl {
                    kind: StructKind::Tuple(tfs),
                    ..
                }) => tfs
                    .iter()
                    .enumerate()
                    .map(|(i, tf)| FieldDecl {
                        attrs: tf.attrs.clone(),
                        vis: tf.vis,
                        name: i.to_string(),
                        ty: tf.ty.clone(),
                        default: None,
                        span: tf.span,
                    })
                    .collect(),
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
            if let Some((_, nom_e)) = self.nom_parser_ie {
                for df in &decl_fields {
                    if let TypeExprKind::Path { segs, args } = &df.ty.kind
                        && segs.last().map(String::as_str) == Some("PhantomData")
                        && args.len() == 1
                        && let GenericArg::Type(TypeExpr {
                            kind:
                                TypeExprKind::Path {
                                    segs: p_segs,
                                    args: p_args,
                                },
                            ..
                        }) = &args[0]
                        && p_segs.len() == 1
                        && p_args.is_empty()
                        && (df.name == "e" || matches!(p_segs[0].as_str(), "E" | "Error"))
                        && tpl.generics.iter().any(|gp| {
                            matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &p_segs[0] })
                        })
                    {
                        inf_types.entry(p_segs[0].clone()).or_insert(nom_e);
                    }
                }
            }
            for df in &decl_fields {
                if let TypeExprKind::Path { segs, args } = &df.ty.kind
                    && segs.last().map(String::as_str) == Some("PhantomData")
                    && args.len() == 1
                    && let GenericArg::Type(TypeExpr {
                        kind:
                            TypeExprKind::Path {
                                segs: p_segs,
                                args: p_args,
                            },
                        ..
                    }) = &args[0]
                    && p_segs.len() == 1
                    && p_args.is_empty()
                    && !inf_types.contains_key(&p_segs[0])
                    && tpl.generics.iter().any(
                        |gp| matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &p_segs[0] }),
                    )
                    && let Some(sub_ty) = self.sema.lookup_subst_type(&p_segs[0])
                {
                    inf_types.insert(p_segs[0].clone(), sub_ty);
                }
            }
            for &(idx, sty) in seed_ty_args {
                if let Some(GenericParam::Type(__tp)) = tpl.generics.get(idx)
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                {
                    inf_types.entry(name.clone()).or_insert(sty);
                }
            }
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

            let mut struct_bound_subst = SubstEnv::default();
            if !tpl.generics.is_empty() {
                self.sema.bind_generic_trait_bound_args(
                    &tpl.generics,
                    tpl.mod_id,
                    None,
                    &mut struct_bound_subst,
                );
            }
            let struct_base_subst =
                (!struct_bound_subst.trait_bound_args.is_empty()).then_some(&struct_bound_subst);

            let mut checked_fields: BTreeMap<String, HirExpr> = BTreeMap::new();
            for pass_stage in 0u8..3u8 {
                let pass_deferred = pass_stage > 0;
                if pass_stage == 1
                    && !inf_types.is_empty()
                    && tpl.generics.iter().any(|gp| {
                        matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); !inf_types.contains_key(name) })
                    })
                {
                    self.propagate_trait_bound_args(
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                    );
                    // Propagate struct generic params (e.g. `E` in `Delegate<VisitFn, E, Objects>`)
                    // from `impl<VisitFn: FnMut(...) -> Result<Action, E>, E, ...> Trait for Struct<...>`
                    // when `VisitFn` is already bound to a closure/fn-ptr.
                    self.sema.sync_trait_impl_index();
                    let mut cand_imp_blocks: Vec<(usize, alloc::rc::Rc<ImplBlock>)> = Vec::new();
                    for ti in &self.sema.trait_impls {
                        if let TypeExprKind::Path { segs, args } = &ti.block.target.kind
                            && args.len() == tpl.generics.len()
                            && self
                                .sema
                                .resolve_generic_type_path(segs, ti.mod_id)
                                .map(|g| self.sema.unwrap_generic_type_alias(g))
                                == Some(gid)
                        {
                            cand_imp_blocks.push((ti.mod_id, alloc::rc::Rc::clone(&ti.block)));
                        }
                    }
                    for gi in &self.sema.generic_impls {
                        if let TypeExprKind::Path { segs, args } = &gi.block.target.kind
                            && args.len() == tpl.generics.len()
                            && self
                                .sema
                                .resolve_generic_type_path(segs, gi.mod_id)
                                .map(|g| self.sema.unwrap_generic_type_alias(g))
                                == Some(gid)
                        {
                            cand_imp_blocks.push((gi.mod_id, alloc::rc::Rc::clone(&gi.block)));
                        }
                    }
                    for (imp_mod, imp_blk) in cand_imp_blocks {
                        let TypeExprKind::Path { args: targs, .. } = &imp_blk.target.kind else {
                            continue;
                        };
                        let mut imp_inf_t = BTreeMap::new();
                        let mut imp_inf_c = BTreeMap::new();
                        for (gp, ga) in tpl.generics.iter().zip(targs.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(ate)) =
                                (gp, ga) && let TypeGenericParam { name, .. } = __tp.as_ref()
                                && let Some(&ct) = inf_types.get(name)
                            {
                                self.sema.unify_type_expr(
                                    ate,
                                    ct,
                                    &imp_blk.generics,
                                    &mut imp_inf_t,
                                    &mut imp_inf_c,
                                    imp_mod,
                                    None,
                                );
                            }
                        }
                        if imp_inf_t.is_empty() {
                            continue;
                        }
                        let mut fb_pairs: Vec<(String, &TypeExpr)> = Vec::new();
                        for igp in &imp_blk.generics {
                            if let GenericParam::Type(__tp) = igp && let TypeGenericParam {
                                name: iname,
                                fn_bound: Some(fb),
                                ..
                            } = __tp.as_ref()
                                && let Some(ret_te) = fb.ret.as_deref()
                            {
                                fb_pairs.push((iname.clone(), ret_te));
                            }
                        }
                        for (lhs, tp, ta) in &imp_blk.where_trait_bounds {
                            if tp.len() == 1
                                && tp[0] == "__fn_bound"
                                && let TypeExprKind::Path { segs: ls, args: la } = &lhs.kind
                                && ls.len() == 1
                                && la.is_empty()
                                && let Some(GenericArg::Type(TypeExpr {
                                    kind: TypeExprKind::ImplFn(fb),
                                    ..
                                })) = ta.first()
                                && let Some(ret_te) = fb.ret.as_deref()
                            {
                                fb_pairs.push((ls[0].clone(), ret_te));
                            }
                        }
                        for (iname, ret_te) in fb_pairs {
                            if let Some(&bound_fn_ty) = imp_inf_t.get(&iname) {
                                let inner_fn =
                                    self.sema.types.deref_inner(bound_fn_ty).unwrap_or(bound_fn_ty);
                                let fn_ret = self
                                    .sema
                                    .closures
                                    .get(&inner_fn)
                                    .map(|c| c.ret)
                                    .or_else(|| match self.sema.types.get(inner_fn) {
                                        TypeKind::FnPtr(fp) => Some(fp.ret),
                                        TypeKind::DynTrait(dt) => dt.fn_sig.as_ref().map(|(_, r)| *r),
                                        _ => None,
                                    });
                                if let Some(cret) = fn_ret {
                                    let (umod, exp_rt) =
                                        self.expand_type_alias_for_unify(imp_mod, ret_te.clone());
                                    self.sema.unify_type_expr(
                                        &exp_rt,
                                        cret,
                                        &imp_blk.generics,
                                        &mut imp_inf_t,
                                        &mut imp_inf_c,
                                        umod,
                                        None,
                                    );
                                }
                            }
                        }
                        self.propagate_trait_bound_args(
                            &imp_blk.generics,
                            &mut imp_inf_t,
                            &mut imp_inf_c,
                            imp_mod,
                        );
                        if !imp_blk.where_assoc_bounds.is_empty()
                            || !imp_blk.where_trait_bounds.is_empty()
                        {
                            self.propagate_where_bounds(
                                &imp_blk.where_assoc_bounds,
                                &imp_blk.where_trait_bounds,
                                &imp_blk.generics,
                                imp_mod,
                                None,
                                None,
                                &mut imp_inf_t,
                                &mut imp_inf_c,
                                true,
                            );
                        }
                        for (gp, ga) in tpl.generics.iter().zip(targs.iter()) {
                            if let (GenericParam::Type(__tp), GenericArg::Type(ate)) =
                                (gp, ga) && let TypeGenericParam { name, .. } = __tp.as_ref()
                                && !inf_types.contains_key(name)
                                && let Some(resolved) = self.try_resolve_under(
                                    ate,
                                    imp_mod,
                                    None,
                                    None,
                                    &imp_inf_t,
                                    &imp_inf_c,
                                )
                            {
                                inf_types.insert(name.clone(), resolved);
                            }
                        }
                    }
                }
                for (fname, fexpr) in fields {
                    let is_bare_phantom = matches!(
                        &fexpr.kind,
                        ExprKind::Path { segs, args: __pa }
                            if __pa.parent_ty_args().is_empty()
                                && __pa.ty_args().is_empty()
                                && segs.last().map(String::as_str) == Some("PhantomData")
                    );
                    let is_bare_none = super::ast_util::is_bare_none_path(fexpr);
                    let is_concrete_arg_ctor_call = matches!(
                        &fexpr.kind,
                        ExprKind::Call { args, .. }
                            if !args.is_empty()
                                && args.iter().all(|a| {
                                    !is_untyped_num_lit(a)
                                        && !expr_needs_inference_hint(a)
                                        && !super::ast_util::is_bare_none_path(a)
                                        && !matches!(a.kind, ExprKind::Closure { .. })
                                })
                    );
                    let is_deferred = is_untyped_num_lit(fexpr)
                        || (expr_needs_inference_hint(fexpr) && !is_concrete_arg_ctor_call)
                        || matches!(fexpr.kind, ExprKind::Closure { .. })
                        || is_bare_phantom
                        || matches!(
                            &fexpr.kind,
                            ExprKind::StructLit(__sl)
                                if { let StructLitExpr { fields: ifs, .. } = __sl.as_ref(); ifs.iter().any(|(_, ie)| expr_needs_inference_hint(ie)) });
                    let field_stage: u8 = if is_bare_none || is_bare_phantom {
                        2
                    } else if is_deferred {
                        1
                    } else {
                        0
                    };
                    if field_stage != pass_stage {
                        continue;
                    }
                    let _ = pass_deferred;
                    let Some(nf) = decl_fields.iter().find(|f| f.name == *fname) else {
                        return Err(RustError::new(
                            Phase::Sema,
                            fexpr.span,
                            format!("unknown field `{fname}` on `{}`", tpl.name),
                        ));
                    };
                    let mentions_unbound_tp = {
                        fn has_unbound(
                            te: &TypeExpr,
                            gens: &[GenericParam],
                            inf_t: &BTreeMap<String, TypeId>,
                        ) -> bool {
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    (segs.len() == 1
                                        && args.is_empty()
                                        && !inf_t.contains_key(&segs[0])
                                        && gens.iter().any(|gp| {
                                            matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                        }))
                                        || args.iter().any(|ga| match ga {
                                            GenericArg::Type(t) => has_unbound(t, gens, inf_t),
                                            GenericArg::Const(_) => false,
                                        })
                                }
                                TypeExprKind::Ref { inner, .. }
                                | TypeExprKind::Ptr { inner, .. }
                                | TypeExprKind::Slice(inner)
                                | TypeExprKind::Array(inner, _) => has_unbound(inner, gens, inf_t),
                                TypeExprKind::Tuple(es) => {
                                    es.iter().any(|e| has_unbound(e, gens, inf_t))
                                }
                                _ => false,
                            }
                        }
                        has_unbound(&nf.ty, &tpl.generics, &inf_types)
                    };
                    let mut hint = if mentions_unbound_tp {
                        None
                    } else {
                        self.try_resolve_under(
                            &nf.ty,
                            tpl.mod_id,
                            None,
                            struct_base_subst,
                            &inf_types,
                            &inf_consts,
                        )
                    }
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
                    })
                    .or_else(|| {
                        if !mentions_unbound_tp {
                            return None;
                        }
                        let ExprKind::MethodCall(__mc) = &fexpr.kind else {
                            return None;
                        };
                        let MethodCallExpr {
                            receiver: irecv,
                            method: imeth,
                            ty_args: ita,
                            args: iargs,
                        } = __mc.as_ref();
                        if imeth != "into" || !ita.is_empty() || !iargs.is_empty() {
                            return None;
                        }
                        let TypeExprKind::Path {
                            segs: fsegs,
                            args: fargs,
                        } = &nf.ty.kind
                        else {
                            return None;
                        };
                        if fargs.is_empty() {
                            return None;
                        }
                        let fgid = self
                            .sema
                            .resolve_generic_type_path(fsegs, tpl.mod_id)
                            .map(|g| self.sema.unwrap_generic_type_alias(g))?;
                        let rty = self.quick_infer_expr_ty(irecv)?;
                        let from_tid = self.sema.core_trait_id("convert", "From")?;
                        self.sema.sync_trait_impl_index();
                        let cands = self
                            .sema
                            .trait_impls_by_trait_head
                            .get(&(from_tid, crate::rust::sema::ImplTargetHead::Generic(fgid)))
                            .cloned()
                            .unwrap_or_default();
                        for imp_idx in cands {
                            let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                            let blk = alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                            let Some(GenericArg::Type(from_te)) =
                                blk.trait_path.as_ref().and_then(|(_, ta)| ta.first())
                            else {
                                continue;
                            };
                            let mut f_inf_t = BTreeMap::new();
                            let mut f_inf_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                from_te,
                                rty,
                                &blk.generics,
                                &mut f_inf_t,
                                &mut f_inf_c,
                                imp_mod,
                                None,
                            );
                            if let Some(target_ty) = self.try_resolve_under(
                                &blk.target,
                                imp_mod,
                                None,
                                None,
                                &f_inf_t,
                                &f_inf_c,
                            ) && self
                                .sema
                                .mono_type_origin
                                .get(&target_ty)
                                .is_some_and(|(og, _)| *og == fgid)
                            {
                                return Some(target_ty);
                            }
                        }
                        None
                    });
                    if hint.is_none()
                        && matches!(fexpr.kind, ExprKind::Closure { .. })
                        && let Some(field_csig) = self
                            .closure_hint_for_param(
                                &nf.ty,
                                &tpl.generics,
                                tpl.mod_id,
                                None,
                                None,
                                &inf_types,
                                &inf_consts,
                                None,
                            )
                            .or_else(|| {
                                let TypeExprKind::Path {
                                    segs: fsegs,
                                    args: fargs,
                                } = &nf.ty.kind
                                else {
                                    return None;
                                };
                                if fsegs.len() != 1 || !fargs.is_empty() {
                                    return None;
                                }
                                let fp_idx = tpl.generics.iter().position(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &fsegs[0] })
                                })?;
                                let iter_tid = self.sema.core_trait_id("iter", "Iterator")?;
                                self.sema.sync_trait_impl_index();
                                let cands = self
                                    .sema
                                    .trait_impls_by_trait_head
                                    .get(&(iter_tid, crate::rust::sema::ImplTargetHead::Generic(gid)))
                                    .cloned()?;
                                for imp_idx in cands {
                                    let imp_mod = self.sema.trait_impls[imp_idx].mod_id;
                                    let imp_blk =
                                        alloc::rc::Rc::clone(&self.sema.trait_impls[imp_idx].block);
                                    let TypeExprKind::Path {
                                        args: targs,
                                        ..
                                    } = &imp_blk.target.kind
                                    else {
                                        continue;
                                    };
                                    let Some(GenericArg::Type(TypeExpr {
                                        kind:
                                            TypeExprKind::Path {
                                                segs: isegs,
                                                args: iargs,
                                            },
                                        ..
                                    })) = targs.get(fp_idx)
                                    else {
                                        continue;
                                    };
                                    if isegs.len() != 1 || !iargs.is_empty() {
                                        continue;
                                    }
                                    let imp_fname = &isegs[0];
                                    let Some(fb) = imp_blk.generics.iter().find_map(|gp| match gp {
                                        GenericParam::Type(__tp) if let TypeGenericParam {
                                            name,
                                            fn_bound: Some(fb),
                                            ..
                                        } = __tp.as_ref() && name == imp_fname => Some(fb),
                                        _ => None,
                                    }) else {
                                        continue;
                                    };
                                    let mut imp_inf_t = BTreeMap::new();
                                    let mut imp_inf_c = BTreeMap::new();
                                    for (gp, ga) in tpl.generics.iter().zip(targs.iter()) {
                                        if let (
                                            GenericParam::Type(__tp),
                                            GenericArg::Type(ate),
                                        ) = (gp, ga) && let TypeGenericParam { name, .. } = __tp.as_ref()
                                            && let Some(&ct) = inf_types.get(name)
                                        {
                                            self.sema.unify_type_expr(
                                                ate,
                                                ct,
                                                &imp_blk.generics,
                                                &mut imp_inf_t,
                                                &mut imp_inf_c,
                                                imp_mod,
                                                None,
                                            );
                                        }
                                    }
                                    let mut ps = Vec::with_capacity(fb.params.len());
                                    let mut ok = true;
                                    for pte in &fb.params {
                                        if let Some(pt) = self.try_resolve_under(
                                            pte,
                                            imp_mod,
                                            None,
                                            None,
                                            &imp_inf_t,
                                            &imp_inf_c,
                                        ) {
                                            ps.push(pt);
                                        } else {
                                            ok = false;
                                            break;
                                        }
                                    }
                                    if ok {
                                        let ret_opt = fb.ret.as_deref().and_then(|rte| {
                                            self.try_resolve_under(
                                                rte,
                                                imp_mod,
                                                None,
                                                None,
                                                &imp_inf_t,
                                                &imp_inf_c,
                                            )
                                        });
                                        return Some((ps, ret_opt));
                                    }
                                }
                                None
                            })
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
                    if hint.is_none()
                        && pass_deferred
                        && let ExprKind::MethodCall(__mc) = &fexpr.kind
                        && let MethodCallExpr {
                            receiver: into_recv,
                            method: into_m,
                            ty_args: into_ta,
                            args: into_args,
                        } = __mc.as_ref()
                        && into_m == "into"
                        && into_ta.is_empty()
                        && into_args.is_empty()
                        && let Some(rty) = self.quick_infer_expr_ty(into_recv)
                        && let Some(from_tid) = self.sema.core_trait_id("convert", "From")
                    {
                        self.sema.sync_trait_impl_index();
                        let from_impls = self
                            .sema
                            .trait_impls_by_trait
                            .get(&from_tid)
                            .cloned()
                            .unwrap_or_default();
                        let (nf_mod, nf_exp) =
                            self.expand_type_alias_for_unify(tpl.mod_id, nf.ty.clone());
                        let nf_head_gid = match &nf_exp.kind {
                            TypeExprKind::Path { segs, .. } => self
                                .sema
                                .resolve_generic_type_path(segs, nf_mod)
                                .map(|g| self.sema.unwrap_generic_type_alias(g)),
                            _ => None,
                        };
                        for idx in from_impls {
                            let imp_mod = self.sema.trait_impls[idx].mod_id;
                            let block = alloc::rc::Rc::clone(&self.sema.trait_impls[idx].block);
                            let Some((_, ref imp_targs)) = block.trait_path else {
                                continue;
                            };
                            let Some(GenericArg::Type(src_te)) = imp_targs.first() else {
                                continue;
                            };
                            // Skip blanket `impl<T> From<T> for T` unless direct target matches.
                            if let TypeExprKind::Path { segs, args } = &src_te.kind
                                && segs.len() == 1
                                && args.is_empty()
                                && block.generics.iter().any(|gp| {
                                    matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                })
                            {
                                continue;
                            }
                            let (src_mod, src_exp) =
                                self.expand_type_alias_for_unify(imp_mod, src_te.clone());
                            let mut sub_t = BTreeMap::new();
                            let mut sub_c = BTreeMap::new();
                            self.sema.unify_type_expr(
                                &src_exp,
                                rty,
                                &block.generics,
                                &mut sub_t,
                                &mut sub_c,
                                src_mod,
                                None,
                            );
                            let all_bound = block.generics.iter().all(|gp| match gp {
                                GenericParam::Type(__tp) => {
                                    let TypeGenericParam { name, .. } = __tp.as_ref();
                                    sub_t.contains_key(name)
                                }
                                GenericParam::Const(__cp) => {
                                    let ConstGenericParam { name, .. } = __cp.as_ref();
                                    sub_c.contains_key(name)
                                }
                            });
                            if !all_bound {
                                continue;
                            }
                            let saved = core::mem::take(&mut self.sema.subst_stack);
                            self.sema.subst_stack.push(SubstEnv {
                                types: sub_t,
                                consts: sub_c,
                                ..SubstEnv::default()
                            });
                            let src_ok =
                                self.sema.resolve_type(src_te, imp_mod, None).ok() == Some(rty);
                            let tgt_ty = if src_ok {
                                self.sema.resolve_type(&block.target, imp_mod, None).ok()
                            } else {
                                None
                            };
                            self.sema.subst_stack = saved;
                            if let Some(target_ty) = tgt_ty {
                                if let Some(nhg) = nf_head_gid
                                    && self.sema.mono_type_origin.get(&target_ty).map(|&(g, _)| g)
                                        != Some(nhg)
                                {
                                    continue;
                                }
                                let before = inf_types.len() + inf_consts.len();
                                self.sema.unify_type_expr(
                                    &nf_exp,
                                    target_ty,
                                    &tpl.generics,
                                    &mut inf_types,
                                    &mut inf_consts,
                                    nf_mod,
                                    None,
                                );
                                if inf_types.len() + inf_consts.len() > before {
                                    hint = self.try_resolve_under(
                                        &nf.ty,
                                        tpl.mod_id,
                                        None,
                                        struct_base_subst,
                                        &inf_types,
                                        &inf_consts,
                                    );
                                    break;
                                }
                            }
                        }
                    }
                    if hint.is_none() && pass_deferred {
                        let mut def_types = inf_types.clone();
                        let mut def_consts = inf_consts.clone();
                        let mut added_def = false;
                        for gp in &tpl.generics {
                            match gp {
                                GenericParam::Type(__tp)
                                    if let TypeGenericParam {
                                        name,
                                        default: Some(dte),
                                        ..
                                    } = __tp.as_ref()
                                        && !def_types.contains_key(name) =>
                                {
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
                                GenericParam::Const(__cp)
                                    if let ConstGenericParam {
                                        name,
                                        ty: cty_te,
                                        default: Some(dexpr),
                                        ..
                                    } = __cp.as_ref()
                                        && !def_consts.contains_key(name) =>
                                {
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
                                struct_base_subst,
                                &def_types,
                                &def_consts,
                            );
                        }
                    }
                    let hf = if hint.is_none()
                        && mentions_unbound_tp
                        && let ExprKind::MethodCall(__mc) = &fexpr.kind
                        && let MethodCallExpr {
                            receiver: irecv,
                            method: imeth,
                            ty_args: ita,
                            args: iargs,
                        } = __mc.as_ref()
                        && imeth == "collect"
                        && ita.is_empty()
                        && iargs.is_empty()
                        && let TypeExprKind::Path {
                            segs: fsegs,
                            args: fargs,
                        } = &nf.ty.kind
                        && fargs.len() == 1
                        && let GenericArg::Type(elem_te) = &fargs[0]
                        && self
                            .sema
                            .resolve_generic_type_path(fsegs, tpl.mod_id)
                            .is_some()
                    {
                        let hirecv = self.check_expr(irecv, None)?;
                        let iter_tid = self.sema.core_trait_id("iter", "Iterator");
                        if let Some(item_ty) =
                            self.sema.resolve_assoc_type(hirecv.ty, iter_tid, "Item")
                        {
                            let (umod, exp_elem_te) =
                                self.expand_type_alias_for_unify(tpl.mod_id, elem_te.clone());
                            self.sema.unify_type_expr(
                                &exp_elem_te,
                                item_ty,
                                &tpl.generics,
                                &mut inf_types,
                                &mut inf_consts,
                                umod,
                                None,
                            );
                            hint = self.try_resolve_under(
                                &nf.ty,
                                tpl.mod_id,
                                None,
                                struct_base_subst,
                                &inf_types,
                                &inf_consts,
                            );
                        }
                        self.check_method_call_on_hir(
                            hirecv, irecv.span, "collect", ita, iargs, hint, fexpr.span, 0,
                        )?
                    } else if hint.is_none()
                        && let ExprKind::StructLit(__sl) = &fexpr.kind
                        && let StructLitExpr {
                            path: fpath,
                            ty_args: fta,
                            fields: ffields,
                            base: fbase,
                        } = __sl.as_ref()
                        && fta.is_empty()
                        && let TypeExprKind::Path {
                            segs: nf_segs,
                            args: nf_args,
                        } = &nf.ty.kind
                        && !nf_args.is_empty()
                        && let Some(nf_gid) = self
                            .sema
                            .resolve_generic_type_path(nf_segs, tpl.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                        && self
                            .sema
                            .resolve_generic_type_path(fpath, self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == Some(nf_gid)
                    {
                        fn has_unbound_in_tpl(
                            te: &TypeExpr,
                            gens: &[GenericParam],
                            inf_t: &BTreeMap<String, TypeId>,
                        ) -> bool {
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    (segs.len() == 1
                                        && args.is_empty()
                                        && !inf_t.contains_key(&segs[0])
                                        && gens.iter().any(|gp| {
                                            matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                        }))
                                        || args.iter().any(|ga| match ga {
                                            GenericArg::Type(t) => {
                                                has_unbound_in_tpl(t, gens, inf_t)
                                            }
                                            GenericArg::Const(_) => false,
                                        })
                                }
                                TypeExprKind::Ref { inner, .. }
                                | TypeExprKind::Ptr { inner, .. }
                                | TypeExprKind::Slice(inner)
                                | TypeExprKind::Array(inner, _) => {
                                    has_unbound_in_tpl(inner, gens, inf_t)
                                }
                                TypeExprKind::Tuple(es) => {
                                    es.iter().any(|e| has_unbound_in_tpl(e, gens, inf_t))
                                }
                                _ => false,
                            }
                        }
                        let mut nested_seed = Vec::new();
                        for (idx, ga) in nf_args.iter().enumerate() {
                            if let GenericArg::Type(ate) = ga
                                && !has_unbound_in_tpl(ate, &tpl.generics, &inf_types)
                                && let Some(sty) = self.try_resolve_under(
                                    ate,
                                    tpl.mod_id,
                                    None,
                                    struct_base_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            {
                                nested_seed.push((idx, sty));
                            }
                        }
                        if !nested_seed.is_empty() {
                            self.check_struct_lit_inner(
                                fpath,
                                fta,
                                ffields,
                                fbase.as_deref(),
                                None,
                                None,
                                &nested_seed,
                                fexpr.span,
                            )?
                        } else {
                            let prev_csig = self.expected_closure_sig.take();
                            let hres = self.check_expr(fexpr, hint);
                            self.expected_closure_sig = prev_csig;
                            hres?
                        }
                    } else {
                        let prev_csig = self.expected_closure_sig.take();
                        let hres = self.check_expr(fexpr, hint);
                        self.expected_closure_sig = prev_csig;
                        hres?
                    };
                    self.sema.unify_type_expr(
                        &nf.ty,
                        hf.ty,
                        &tpl.generics,
                        &mut inf_types,
                        &mut inf_consts,
                        tpl.mod_id,
                        None,
                    );
                    {
                        let inner_nf = match &nf.ty.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => &nf.ty,
                        };
                        let (nf_mod, inner_nf_exp) =
                            self.expand_type_alias_for_unify(tpl.mod_id, inner_nf.clone());
                        let eff_dyn = match &inner_nf_exp.kind {
                            TypeExprKind::Ref { inner, .. } => inner.as_ref(),
                            _ => &inner_nf_exp,
                        };
                        if let TypeExprKind::DynTrait(__dt) = &eff_dyn.kind
                            && let DynTraitTypeExpr {
                                fn_bound: Some(fb), ..
                            } = __dt.as_ref()
                        {
                            let inner_hf = self.sema.types.deref_inner(hf.ty).unwrap_or(hf.ty);
                            let sig_opt = self
                                .sema
                                .closures
                                .get(&inner_hf)
                                .map(|c| (c.params.clone(), c.ret))
                                .or_else(|| match self.sema.types.get(inner_hf) {
                                    TypeKind::FnPtr(fp) => Some((fp.params.clone(), fp.ret)),
                                    _ => None,
                                });
                            if let Some((cparams, cret)) = sig_opt {
                                for (fbp, &cp) in fb.params.iter().zip(cparams.iter()) {
                                    self.sema.unify_type_expr(
                                        fbp,
                                        cp,
                                        &tpl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        nf_mod,
                                        None,
                                    );
                                }
                                if let Some(fbr) = fb.ret.as_deref() {
                                    self.sema.unify_type_expr(
                                        fbr,
                                        cret,
                                        &tpl.generics,
                                        &mut inf_types,
                                        &mut inf_consts,
                                        nf_mod,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                    let assoc_proj = match &nf.ty.kind {
                        TypeExprKind::Path { segs, args } if segs.len() == 2 && args.is_empty() => {
                            Some((segs[0].as_str(), None, segs[1].as_str()))
                        }
                        TypeExprKind::Qualified(__qt) => {
                            let QualifiedTypeExpr {
                                self_ty: qself,
                                trait_path,
                                assoc,
                                ..
                            } = __qt.as_ref();
                            match &qself.kind {
                                TypeExprKind::Path { segs, args }
                                    if segs.len() == 1 && args.is_empty() =>
                                {
                                    Some((segs[0].as_str(), trait_path.as_deref(), assoc.as_str()))
                                }
                                _ => None,
                            }
                        }
                        _ => None,
                    };
                    if let Some((pname, qtrait, assoc_name)) = assoc_proj
                        && !inf_types.contains_key(pname)
                        && let Some(GenericParam::Type(__tp)) =
                            tpl.generics.iter().find(
                                |gp| matches!(gp, GenericParam::Type(__tp1) if { let TypeGenericParam { name, .. } = __tp1.as_ref(); name == pname }),
                            ) && let TypeGenericParam { trait_bounds, .. } = __tp.as_ref()
                    {
                        let mut cand_tids = Vec::new();
                        if let Some(qt) = qtrait
                            && let Some(rtid) = self.sema.resolve_trait_path(qt, tpl.mod_id)
                        {
                            cand_tids.push(rtid);
                        }
                        for tb in trait_bounds {
                            if let Some(rtid) = self.sema.resolve_trait_path(tb, tpl.mod_id) {
                                cand_tids.push(rtid);
                            }
                        }
                        for rtid in cand_tids {
                            if let Some(inferred_p) =
                                self.reverse_infer_assoc_ty_target(rtid, assoc_name, hf.ty, 0)
                            {
                                inf_types.insert(String::from(pname), inferred_p);
                                break;
                            }
                        }
                    }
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
            for &(idx, sty) in seed_ty_args {
                if let Some(GenericParam::Type(__tp)) = tpl.generics.get(idx)
                    && let TypeGenericParam { name, .. } = __tp.as_ref()
                {
                    inf_types.entry(name.clone()).or_insert(sty);
                }
            }
            let mut struct_bound_subst = SubstEnv::default();
            if !tpl.generics.is_empty() {
                self.sema.bind_generic_trait_bound_args(
                    &tpl.generics,
                    tpl.mod_id,
                    None,
                    &mut struct_bound_subst,
                );
            }
            let struct_base_subst =
                (!struct_bound_subst.trait_bound_args.is_empty()).then_some(&struct_bound_subst);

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
                        .try_resolve_under(
                            nf_ty,
                            tpl.mod_id,
                            None,
                            struct_base_subst,
                            &inf_types,
                            &inf_consts,
                        )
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
                    let hf = if hint.is_none()
                        && let ExprKind::StructLit(__sl) = &fexpr.kind
                        && let StructLitExpr {
                            path: fpath,
                            ty_args: fta,
                            fields: ffields,
                            base: fbase,
                        } = __sl.as_ref()
                        && fta.is_empty()
                        && let TypeExprKind::Path {
                            segs: nf_segs,
                            args: nf_args,
                        } = &nf_ty.kind
                        && !nf_args.is_empty()
                        && let Some(nf_gid) = self
                            .sema
                            .resolve_generic_type_path(nf_segs, tpl.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                        && self
                            .sema
                            .resolve_generic_type_path(fpath, self.mod_id)
                            .map(|g| self.unwrap_generic_type_alias(g))
                            == Some(nf_gid)
                    {
                        fn has_unbound_in_tpl(
                            te: &TypeExpr,
                            gens: &[GenericParam],
                            inf_t: &BTreeMap<String, TypeId>,
                        ) -> bool {
                            match &te.kind {
                                TypeExprKind::Path { segs, args } => {
                                    (segs.len() == 1
                                        && args.is_empty()
                                        && !inf_t.contains_key(&segs[0])
                                        && gens.iter().any(|gp| {
                                            matches!(gp, GenericParam::Type(__tp) if { let TypeGenericParam { name, .. } = __tp.as_ref(); name == &segs[0] })
                                        }))
                                        || args.iter().any(|ga| match ga {
                                            GenericArg::Type(t) => {
                                                has_unbound_in_tpl(t, gens, inf_t)
                                            }
                                            GenericArg::Const(_) => false,
                                        })
                                }
                                TypeExprKind::Ref { inner, .. }
                                | TypeExprKind::Ptr { inner, .. }
                                | TypeExprKind::Slice(inner)
                                | TypeExprKind::Array(inner, _) => {
                                    has_unbound_in_tpl(inner, gens, inf_t)
                                }
                                TypeExprKind::Tuple(es) => {
                                    es.iter().any(|e| has_unbound_in_tpl(e, gens, inf_t))
                                }
                                _ => false,
                            }
                        }
                        let mut nested_seed = Vec::new();
                        for (idx, ga) in nf_args.iter().enumerate() {
                            if let GenericArg::Type(ate) = ga
                                && !has_unbound_in_tpl(ate, &tpl.generics, &inf_types)
                                && let Some(sty) = self.try_resolve_under(
                                    ate,
                                    tpl.mod_id,
                                    None,
                                    struct_base_subst,
                                    &inf_types,
                                    &inf_consts,
                                )
                            {
                                nested_seed.push((idx, sty));
                            }
                        }
                        if !nested_seed.is_empty() {
                            self.check_struct_lit_inner(
                                fpath,
                                fta,
                                ffields,
                                fbase.as_deref(),
                                None,
                                None,
                                &nested_seed,
                                fexpr.span,
                            )?
                        } else {
                            let prev_csig = self.expected_closure_sig.take();
                            let hres = self.check_expr(fexpr, hint);
                            self.expected_closure_sig = prev_csig;
                            hres?
                        }
                    } else {
                        let prev_csig = self.expected_closure_sig.take();
                        let hres = self.check_expr(fexpr, hint);
                        self.expected_closure_sig = prev_csig;
                        hres?
                    };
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
                kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                    variant_idx: v_idx,
                    discriminant: disc,
                    fields: out_fields,
                })),
                ty: enum_ty,
                span,
            });
        }

        if ty_args.is_empty()
            && let Some(ty) = self
                .sema
                .resolve_type_path_or_assoc(path, self.mod_id, self.self_ty)
        {
            return self.check_concrete_struct_or_union_lit(ty, fields, base, span);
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
                                pat: Box::new(HirPat {
                                    kind: HirPatKind::Binding {
                                        local: flid,
                                        by_ref: false,
                                        subpat: None,
                                    },
                                    ty: fi.ty,
                                    span: fsp,
                                }),
                                init: Some(Box::new(coerced)),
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
                        pat: Box::new(HirPat {
                            kind: HirPatKind::Binding {
                                local: blid,
                                by_ref: false,
                                subpat: None,
                            },
                            ty,
                            span: hb.span,
                        }),
                        init: Some(Box::new(hb)),
                        span,
                    });
                }
                if !stmts.is_empty() {
                    return Ok(HirExpr {
                        kind: HirExprKind::Block {
                            label_id: None,
                            block: Box::new(HirBlock {
                                stmts,
                                tail: Some(Box::new(init_expr)),
                                ty,
                                span,
                            }),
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
            kind: HirExprKind::EnumInit(Box::new(HirEnumInit {
                variant_idx: v_idx,
                discriminant: disc,
                fields: out_fields,
            })),
            ty: enum_ty,
            span,
        })
    }
}
