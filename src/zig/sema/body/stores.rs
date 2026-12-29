//! Assignments: a value goes to its destination whole or part by part, as
//! `AstFile::storing` and the steps of its initializer say.

use super::super::ResultLoc;
use super::super::initializer::{InitStep, Part, PartValue};
use super::FnAnalyzer;
use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

/// A value on the way to its destination.
enum Stored {
    /// Nothing is stored yet: the value may be stored whole.
    Whole(HirExpr),
    /// The statements that store it.
    Done(Vec<HirStmt>),
}

impl<'a> FnAnalyzer<'a> {
    /// `dest = e`, where `dest` is checked.
    pub(super) fn assign(&mut self, dest: HirExpr, e: ExprId, span: Span, out: &mut Vec<HirStmt>) {
        let mut held = Vec::new();
        let place = match self.ast().storing(e) {
            Storing::Whole => dest.clone(),
            Storing::Parts | Storing::Branches => self.hold_place(dest.clone(), &mut held),
        };
        match self.check_into(e, &place) {
            Stored::Whole(rhs) => out.push(HirStmt::Assign {
                lhs: dest,
                rhs,
                span,
            }),
            Stored::Done(stmts) => {
                out.append(&mut held);
                out.extend(stmts);
            }
        }
    }

    fn ast(&self) -> &AstFile {
        &self.sema.files[self.file.0 as usize].ast
    }

    /// `e` on its way to `dest`, a place whose address is computed once.
    fn check_into(&mut self, e: ExprId, dest: &HirExpr) -> Stored {
        match self.ast().storing(e) {
            Storing::Parts => self.check_parts_into(e, dest),
            Storing::Branches => {
                let h = self.check_expr_kind(e, &ResultLoc::Ptr(dest.clone()));
                Stored::Done(vec![HirStmt::Expr(match h.ty {
                    TypeId::VOID => h,
                    _ => self.store_value(h, dest),
                })])
            }
            Storing::Whole => {
                let h = self.check_expr(e, Some(dest.ty));
                Stored::Whole(self.coerce_hir(h, dest.ty))
            }
        }
    }

    /// `e` stored to `dest`, as an expression of type `void`, or `noreturn`
    /// when its evaluation does not end.
    pub(super) fn store_expr(&mut self, e: ExprId, dest: &HirExpr) -> HirExpr {
        let span = self.expr_span(e);
        match self.check_into(e, dest) {
            Stored::Whole(v) => self.store_value(v, dest),
            Stored::Done(stmts) => Self::statements(stmts, span),
        }
    }

    /// The complete value `v` stored to `dest`, as `store_expr`.
    pub(super) fn store_value(&mut self, v: HirExpr, dest: &HirExpr) -> HirExpr {
        if v.ty == TypeId::NORETURN {
            return v;
        }
        let span = v.span;
        let rhs = self.coerce_hir(v, dest.ty);
        let lhs = dest.clone();
        Self::statements(vec![HirStmt::Assign { lhs, rhs, span }], span)
    }

    fn statements(mut stmts: Vec<HirStmt>, span: Span) -> HirExpr {
        if let [HirStmt::Expr(_)] = stmts.as_slice()
            && let Some(HirStmt::Expr(h)) = stmts.pop()
        {
            return h;
        }
        let ty = match stmts.last() {
            Some(HirStmt::Expr(h)) if h.ty == TypeId::NORETURN => TypeId::NORETURN,
            _ => TypeId::VOID,
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: None,
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The initializer `e`, a `.{ ... }`, on its way to `dest`.
    fn check_parts_into(&mut self, e: ExprId, dest: &HirExpr) -> Stored {
        let span = self.ast().expr(e).diagnostic_span();
        let ExprKind::Init { fields, .. } = self.ast().expr(e).kind.clone() else {
            return Stored::Done(Vec::new());
        };
        let ty = self.sema.types.opt_eu_base(dest.ty);
        let steps = match self.initializer_steps(ty, &fields, span) {
            Err(()) => return Stored::Done(Vec::new()),
            Ok(steps) => steps,
        };
        let mut out = Vec::new();
        let place = self.activate(dest.clone(), &steps.steps, span, &mut out);
        let mut parts = Vec::with_capacity(steps.steps.len());
        for step in &steps.steps {
            let at = self.part_place(&place, step, span);
            let value = match step.value {
                PartValue::Source(v) => self.check_into(v, &at),
                PartValue::Default => Stored::Whole(self.default_part(ty, step.part, span)),
                PartValue::Own(given) => {
                    self.check_own_part(ty, step.part, given);
                    continue;
                }
            };
            parts.push((step.part, at, value));
        }
        self.sema.steps_complete(self.file, span, ty, &steps);
        let whole = |(_, _, v): &(Part, HirExpr, Stored)| match v {
            Stored::Whole(v) => !self.overlap(v, dest),
            Stored::Done(_) => false,
        };
        if parts.iter().all(whole) {
            let parts = parts.into_iter().filter_map(|(part, _, v)| match v {
                Stored::Whole(v) => Some((part, v)),
                Stored::Done(_) => None,
            });
            let h = self.whole_init(ty, parts.collect(), span);
            return Stored::Whole(self.coerce_hir(h, dest.ty));
        }
        for (_, lhs, v) in parts {
            match v {
                Stored::Whole(rhs) => {
                    let span = rhs.span;
                    out.push(HirStmt::Assign { lhs, rhs, span });
                }
                Stored::Done(stmts) => out.extend(stmts),
            }
        }
        if let Some(end) = self.array_sentinel(ty, span) {
            let TypeKind::Array(a) = self.sema.types.get(ty) else {
                return Stored::Done(out);
            };
            let (len, elem) = (a.len as usize, a.child);
            out.push(HirStmt::Assign {
                lhs: self.elem_place(&place, len, elem, span),
                rhs: *end,
                span,
            });
        }
        Stored::Done(out)
    }

    fn overlap(&self, v: &HirExpr, dest: &HirExpr) -> bool {
        let overlap = Overlap {
            types: &self.sema.types,
            private: &|l| !self.locals[l.0 as usize].is_var,
        };
        overlap.depends(v, dest)
    }

    /// The place under the optionals and error unions of `dest` that the steps
    /// of an initializer fill, all of them made to hold it.
    fn activate(
        &mut self,
        dest: HirExpr,
        steps: &[InitStep],
        span: Span,
        out: &mut Vec<HirStmt>,
    ) -> HirExpr {
        let mut place = dest;
        loop {
            let (ty, optional) = match self.sema.types.get(place.ty) {
                TypeKind::Optional(c) => (*c, true),
                TypeKind::ErrorUnion { payload, .. } => (*payload, false),
                TypeKind::Union(_) => {
                    if let [step] = steps {
                        out.push(HirStmt::Activate {
                            holder: place.clone(),
                            member: Member::Field(step.part.index()),
                            span,
                        });
                    }
                    return place;
                }
                _ => return place,
            };
            out.push(HirStmt::Activate {
                holder: place.clone(),
                member: Member::Payload,
                span,
            });
            let base = Box::new(place);
            let kind = match optional {
                true => HirExprKind::OptionalUnwrap {
                    base,
                    checked: false,
                },
                false => HirExprKind::ErrorUnionPayload(base),
            };
            place = HirExpr { kind, ty, span };
        }
    }

    fn part_place(&mut self, base: &HirExpr, step: &InitStep, span: Span) -> HirExpr {
        let held = Box::new(base.clone());
        let kind = match (step.part, self.sema.types.get(base.ty)) {
            (Part::Elem(i), _) => return self.elem_place(base, i, step.ty, span),
            (Part::Field(field_idx), TypeKind::Union(_)) => HirExprKind::UnionPayload {
                base: held,
                field_idx,
                checked: false,
            },
            (Part::Field(field_idx), _) => HirExprKind::Field {
                base: held,
                field_idx,
            },
        };
        HirExpr {
            kind,
            ty: step.ty,
            span,
        }
    }

    fn elem_place(&mut self, base: &HirExpr, i: usize, elem: TypeId, span: Span) -> HirExpr {
        let index = HirExpr {
            kind: HirExprKind::Int(i as i128),
            ty: TypeId::USIZE,
            span,
        };
        self.elem_hir(base.clone(), index, elem, span)
    }
}
