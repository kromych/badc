//! Container initializers and their result locations.

use super::super::EvalSite;
use super::super::layout::LayoutReason;
use super::FnAnalyzer;
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

impl<'a> FnAnalyzer<'a> {
    pub(super) fn check_init(
        &mut self,
        ty_expr: Option<ExprId>,
        fields: &[InitField],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        // Handle inferred-length array literal `[_]T{ ... }`.
        if let Some(te) = ty_expr
            && let ExprKind::ArrayType {
                len: None,
                sentinel,
                child,
            } = self.sema.files[self.file.0 as usize]
                .ast
                .expr(te)
                .kind
                .clone()
        {
            let env = self.current_comptime_env();
            let child_ty = self
                .sema
                .eval_type_expr(self.file, self.cid, &env, child)
                .unwrap_or(TypeId::U8);
            let (file, cid) = (self.file, self.cid);
            let sent = sentinel.and_then(|s| self.sema.eval_sentinel(file, cid, &env, s, child_ty));
            let arr_ty = self
                .sema
                .types
                .intern_array(fields.len() as u64, child_ty, sent);
            let mut elems = Vec::with_capacity(fields.len());
            for f in fields {
                if let InitField::Positional(ve) = f {
                    let e = self.check_expr(*ve, Some(child_ty));
                    elems.push(self.coerce_value(*ve, e, child_ty));
                }
            }
            return self.array_init(elems, arr_ty, span);
        }

        let explicit_ty = if let Some(te) = ty_expr {
            let env = self.current_comptime_env();
            self.sema.eval_type_expr(self.file, self.cid, &env, te)
        } else {
            target_ty.map(|t| self.sema.types.init_result_type(t))
        };

        if let Some(ty) = explicit_ty {
            if !self
                .sema
                .ensure_layout_resolved(self.file, span, ty, LayoutReason::Init)
                || !self.sema.ensure_struct_defaults(self.file, span, ty)
            {
                return self.void_expr(span);
            }
            match self.sema.types.get(ty).clone() {
                TypeKind::Struct(s) => {
                    if !self.sema.struct_init_names(self.file, ty, fields) {
                        return self.void_expr(span);
                    }
                    let mut out_fields = Vec::new();
                    let mut missing = Vec::new();
                    let is_named = fields.iter().any(|f| matches!(f, InitField::Named { .. }));
                    for (idx, f) in s.fields.iter().enumerate() {
                        if f.is_comptime {
                            continue;
                        }
                        let expr_opt = if is_named || fields.is_empty() {
                            fields.iter().find_map(|fi| match fi {
                                InitField::Named { name, value, .. } if name == &f.name => {
                                    Some(*value)
                                }
                                _ => None,
                            })
                        } else {
                            fields.get(idx).and_then(|fi| match fi {
                                InitField::Positional(v) => Some(*v),
                                _ => None,
                            })
                        };
                        let val_hir = if let Some(ve) = expr_opt {
                            let h = self.check_expr(ve, Some(f.ty));
                            self.coerce_value(ve, h, f.ty)
                        } else if let Some(ci) = f.comptime_val_idx {
                            let dv = self.sema.comptime_defaults[ci].clone();
                            self.comptime_to_hir(dv, Some(f.ty), span)
                        } else if let Some((dfile, dexpr)) = f.default_expr {
                            let saved_file = self.file;
                            let saved_cid = self.cid;
                            self.file = dfile;
                            if let Some(scid) = s.container_id {
                                self.cid = scid;
                            }
                            let h = self.check_expr(dexpr, Some(f.ty));
                            let h = self.coerce_value(dexpr, h, f.ty);
                            self.file = saved_file;
                            self.cid = saved_cid;
                            h
                        } else {
                            missing.push((idx, f.name.clone()));
                            HirExpr {
                                kind: HirExprKind::Undef,
                                ty: f.ty,
                                span,
                            }
                        };
                        out_fields.push((idx, val_hir));
                    }
                    (self.sema).report_missing_fields(self.file, span, s.is_tuple, &missing);
                    // The initializers run in source order, then the defaults.
                    let source_pos = |name: &str| {
                        fields.iter().position(
                            |fi| matches!(fi, InitField::Named { name: n, .. } if n == name),
                        )
                    };
                    if is_named {
                        out_fields.sort_by_key(|(idx, _)| {
                            source_pos(&s.fields[*idx].name).unwrap_or(usize::MAX)
                        });
                    }
                    let res = HirExpr {
                        kind: HirExprKind::StructInit(out_fields),
                        ty,
                        span,
                    };
                    return if let Some(tt) = target_ty {
                        self.coerce_hir(res, tt)
                    } else {
                        res
                    };
                }
                TypeKind::Union(u) => {
                    let file = self.file;
                    let Some((idx, value)) = self.sema.union_init_field(file, span, ty, fields)
                    else {
                        return self.void_expr(span);
                    };
                    let fty = u.fields[idx].ty;
                    let p = if fty == TypeId::VOID {
                        None
                    } else {
                        let h = self.check_expr(value, Some(fty));
                        Some(Box::new(self.coerce_value(value, h, fty)))
                    };
                    let res = HirExpr {
                        kind: HirExprKind::UnionInit {
                            field_idx: idx,
                            payload: p,
                        },
                        ty,
                        span,
                    };
                    return if let Some(tt) = target_ty {
                        self.coerce_hir(res, tt)
                    } else {
                        res
                    };
                }
                TypeKind::Array(a) => {
                    let mut elems = Vec::with_capacity(fields.len());
                    for f in fields {
                        if let InitField::Positional(ve) = f {
                            let h = self.check_expr(*ve, Some(a.child));
                            elems.push(self.coerce_value(*ve, h, a.child));
                        }
                    }
                    return self.array_init(elems, ty, span);
                }
                TypeKind::Vector(v) => {
                    let mut elems = Vec::with_capacity(fields.len());
                    for f in fields {
                        if let InitField::Positional(ve) = f {
                            let h = self.check_expr(*ve, Some(v.child));
                            elems.push(self.coerce_value(*ve, h, v.child));
                        }
                    }
                    return HirExpr {
                        kind: HirExprKind::VectorInit(elems),
                        ty,
                        span,
                    };
                }
                _ => {}
            }
        }

        self.check_anon_init(fields, &[], span)
    }

    /// The anonymous tuple or struct literal `.{ ... }`, its type built from
    /// its elements, element `i` analyzed with the result type `elem_tys[i]`.
    /// A comptime-known element is a `comptime` field holding its value.
    pub(super) fn check_anon_init(
        &mut self,
        fields: &[InitField],
        elem_tys: &[Option<TypeId>],
        span: Span,
    ) -> HirExpr {
        let mut sfields = Vec::with_capacity(fields.len());
        let mut hir_fields = Vec::with_capacity(fields.len());
        let is_tuple = !fields.iter().any(|f| matches!(f, InitField::Named { .. }));
        for (i, f) in fields.iter().enumerate() {
            let (fname, ve) = match f {
                InitField::Named { name, value, .. } => (name.clone(), *value),
                InitField::Positional(value) => (format!("{i}"), *value),
            };
            let et = elem_tys.get(i).copied().flatten();
            // A pointer into a `comptime var` is not a comptime field, though
            // its value is comptime-known.
            let into_comptime_var = match self.sema.files[self.file.0 as usize].ast.expr(ve).kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    operand,
                } => self.stores_into_comptime_var(operand),
                _ => false,
            };
            if !into_comptime_var && let Some(cv) = self.try_eval_comptime(ve, et) {
                let ci = self.sema.comptime_defaults.len();
                let ty = cv.ty;
                self.sema.comptime_defaults.push(cv);
                sfields.push(StructFieldInfo {
                    name: fname,
                    ty,
                    is_comptime: true,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: Some(ci),
                });
                continue;
            }
            let h = self.check_expr(ve, et);
            let fty = et.unwrap_or(h.ty);
            let h = self.coerce_value(ve, h, fty);
            sfields.push(StructFieldInfo {
                name: fname,
                ty: fty,
                is_comptime: false,
                offset: 0,
                bit_offset: 0,
                bit_width: 0,
                align: 0,
                default_expr: None,
                comptime_val_idx: None,
            });
            hir_fields.push((i, h));
        }
        let sty = if is_tuple {
            self.sema.intern_tuple(sfields)
        } else {
            let site = EvalSite {
                file: self.file,
                cid: self.cid,
                span,
            };
            self.sema.intern_anon_struct(site, sfields)
        };
        HirExpr {
            kind: HirExprKind::StructInit(hir_fields),
            ty: sty,
            span,
        }
    }

    /// `@unionInit(U, name, payload)`: the union `U` with field `name` holding
    /// `payload`.
    pub(super) fn check_union_init(&mut self, args: &[ExprId], span: Span) -> HirExpr {
        let env = self.current_comptime_env();
        let uty = args
            .first()
            .and_then(|&a| self.sema.eval_type_expr(self.file, self.cid, &env, a))
            .unwrap_or(TypeId::VOID);
        let fname = args
            .get(1)
            .and_then(|&a| {
                self.sema
                    .eval_comptime_expr(self.file, self.cid, &env, a, None)
            })
            .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        self.sema.ensure_fields(uty);
        if let TypeKind::Union(u) = self.sema.types.get(uty).clone()
            && let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname)
        {
            let pv = if f.ty == TypeId::VOID {
                None
            } else {
                args.get(2).map(|&a| {
                    let h = self.check_expr(a, Some(f.ty));
                    Box::new(self.coerce_value(a, h, f.ty))
                })
            };
            return HirExpr {
                kind: HirExprKind::UnionInit {
                    field_idx: idx,
                    payload: pv,
                },
                ty: uty,
                span,
            };
        }
        self.void_expr(span)
    }
}
