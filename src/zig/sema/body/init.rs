//! Container initializers and their result locations.

use super::super::initializer::{InitSteps, Part, PartValue};
use super::super::layout::LayoutReason;
use super::super::{Dest, ElemTarget, EvalSite};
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
                    elems.push(self.coerce_hir(e, child_ty));
                }
            }
            return self.array_init(elems, arr_ty, span);
        }

        let explicit_ty = if let Some(te) = ty_expr {
            let env = self.current_comptime_env();
            self.sema.eval_type_expr(self.file, self.cid, &env, te)
        } else {
            target_ty.map(|t| self.sema.types.opt_eu_base(t))
        };

        if let Some(ty) = explicit_ty {
            match self.initializer_steps(ty, fields, span) {
                Ok(steps) => return self.check_whole_init(ty, &steps, span),
                Err(()) => return self.void_expr(span),
            }
        }

        self.check_anon_init(fields, &[], span)
    }

    /// The steps of the initializer `fields` of the type `ty`, whose layout
    /// and defaults are resolved first.
    pub(super) fn initializer_steps(
        &mut self,
        ty: TypeId,
        fields: &[InitField],
        span: Span,
    ) -> Result<InitSteps, ()> {
        let resolved = (self.sema).ensure_layout_resolved(self.file, span, ty, LayoutReason::Init)
            && self.sema.ensure_struct_defaults(self.file, span, ty);
        match resolved {
            true => self.sema.init_steps(self.file, span, ty, fields),
            false => Err(()),
        }
    }

    /// The value of the initializer `steps` of the type `ty`.
    fn check_whole_init(&mut self, ty: TypeId, steps: &InitSteps, span: Span) -> HirExpr {
        let mut parts = Vec::with_capacity(steps.steps.len());
        for step in &steps.steps {
            let v = match step.value {
                PartValue::Source(v) => {
                    let h = self.check_expr(v, Some(step.ty));
                    self.coerce_hir(h, step.ty)
                }
                PartValue::Default => self.default_part(ty, step.part, span),
                PartValue::Own(given) => {
                    self.check_own_part(ty, step.part, given);
                    continue;
                }
            };
            parts.push((step.part, v));
        }
        self.sema.steps_complete(self.file, span, ty, steps);
        self.whole_init(ty, parts, span)
    }

    /// The value of the type `ty` with the parts `parts`, in the order in which
    /// they are evaluated.
    pub(super) fn whole_init(
        &mut self,
        ty: TypeId,
        parts: Vec<(Part, HirExpr)>,
        span: Span,
    ) -> HirExpr {
        let values = |parts: Vec<(Part, HirExpr)>| parts.into_iter().map(|(_, v)| v);
        let kind = match self.sema.types.get(ty) {
            TypeKind::Array(_) => return self.array_init(values(parts).collect(), ty, span),
            TypeKind::Vector(_) => HirExprKind::VectorInit(values(parts).collect()),
            TypeKind::Union(_) => HirExprKind::UnionInit {
                field_idx: parts.first().map_or(0, |(part, _)| part.index()),
                payload: values(parts)
                    .next()
                    .filter(|v| !matches!(v.kind, HirExprKind::Void))
                    .map(Box::new),
            },
            _ => HirExprKind::StructInit(
                (parts.into_iter())
                    .map(|(part, v)| (part.index(), v))
                    .collect(),
            ),
        };
        HirExpr { kind, ty, span }
    }

    /// Checks the value `given` that an initializer repeats for the `comptime`
    /// field `part` of `ty`.
    pub(super) fn check_own_part(&mut self, ty: TypeId, part: Part, given: Option<ExprId>) {
        let own = match self.sema.types.get(ty) {
            TypeKind::Struct(s) => s.fields[part.index()].comptime_val_idx,
            _ => None,
        };
        if let (Some(ci), Some(v)) = (own, given) {
            let field = self.sema.comptime_defaults[ci].clone();
            let span = self.expr_span(v);
            self.store_comptime_field(AssignOp::Assign, v, field, span);
        }
    }

    /// The default value of the field `part` of the struct `ty`.
    pub(super) fn default_part(&mut self, ty: TypeId, part: Part, span: Span) -> HirExpr {
        let TypeKind::Struct(s) = self.sema.types.get(ty).clone() else {
            return self.void_expr(span);
        };
        let f = &s.fields[part.index()];
        if let Some(ci) = f.comptime_val_idx {
            let v = self.sema.comptime_defaults[ci].clone();
            return self.comptime_to_hir(v, Some(f.ty), span);
        }
        let Some((file, e)) = f.default_expr else {
            return HirExpr {
                kind: HirExprKind::Undef,
                ty: f.ty,
                span,
            };
        };
        let outer = (self.file, self.cid);
        (self.file, self.cid) = (file, s.container_id.unwrap_or(self.cid));
        let h = self.check_expr(e, Some(f.ty));
        let h = self.coerce_hir(h, f.ty);
        (self.file, self.cid) = outer;
        h
    }

    /// The anonymous tuple or struct literal `.{ ... }`, its type built from
    /// its elements, element `i` analyzed for `targets[i]`. A comptime-known
    /// element is a `comptime` field holding its value.
    pub(super) fn check_anon_init(
        &mut self,
        fields: &[InitField],
        targets: &[ElemTarget<Dest>],
        span: Span,
    ) -> HirExpr {
        let run_time = |name, ty| StructFieldInfo {
            name,
            ty,
            is_comptime: false,
            offset: 0,
            bit_offset: 0,
            bit_width: 0,
            align: 0,
            default_expr: None,
            comptime_val_idx: None,
        };
        let mut sfields = Vec::with_capacity(fields.len());
        let mut hir_fields = Vec::with_capacity(fields.len());
        let is_tuple = !fields.iter().any(|f| matches!(f, InitField::Named { .. }));
        for (i, f) in fields.iter().enumerate() {
            let (fname, ve) = match f {
                InitField::Named { name, value, .. } => (name.clone(), *value),
                InitField::Positional(value) => (format!("{i}"), *value),
            };
            if let Some(place) = targets.get(i).and_then(|t| t.place.as_ref()) {
                hir_fields.push((i, self.store_expr(ve, place)));
                sfields.push(run_time(fname, TypeId::VOID));
                continue;
            }
            let et = targets.get(i).and_then(|t| t.ty);
            // A pointer into a `comptime var` is not a comptime field, though
            // its value is comptime-known.
            let into_comptime_var = match self.sema.files[self.file.0 as usize].ast.expr(ve).kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    operand,
                } => self.stores_into_comptime_var(operand),
                _ => false,
            };
            let h = self.check_expr(ve, et);
            let fty = et.unwrap_or(h.ty);
            let h = self.coerce_hir(h, fty);
            if !into_comptime_var && let Some(cv) = self.known_operand(&h) {
                // What an inline call does to give the value stays.
                if matches!(h.kind, HirExprKind::Block(_)) {
                    hir_fields.push((i, self.discard_value(h)));
                }
                let ci = self.sema.comptime_defaults.len();
                let ty = cv.ty;
                self.sema.comptime_defaults.push(cv);
                sfields.push(StructFieldInfo {
                    is_comptime: true,
                    comptime_val_idx: Some(ci),
                    ..run_time(fname, ty)
                });
                continue;
            }
            sfields.push(run_time(fname, fty));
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
            .and_then(|cv| cv.as_bytes(&self.sema.heap, &self.sema.types))
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        self.sema.ensure_fields(uty);
        if let TypeKind::Union(u) = self.sema.types.get(uty).clone()
            && let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname)
        {
            let parts = args.get(2).map(|&a| {
                let h = self.check_expr(a, Some(f.ty));
                (Part::Field(idx), self.coerce_hir(h, f.ty))
            });
            return self.whole_init(uty, parts.into_iter().collect(), span);
        }
        self.void_expr(span)
    }
}
