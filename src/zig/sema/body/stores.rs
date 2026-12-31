//! Assignments: a value goes to its destination whole or part by part, as
//! `AstFile::storing` and the steps of its initializer say.

use super::super::comptime_val::*;
use super::super::eval::SlotDest;
use super::super::initializer::{InitStep, Part, PartValue};
use super::super::{Dest, EvalSite, ResultLoc};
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
                let dest = Dest::Place(dest.clone());
                let h = self.check_expr_kind(e, &ResultLoc::Ptr(dest.clone()));
                Stored::Done(vec![HirStmt::Expr(match h.ty {
                    TypeId::VOID => h,
                    _ => self.store_value(h, &dest),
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
    pub(super) fn store_expr(&mut self, e: ExprId, dest: &Dest) -> HirExpr {
        let span = self.expr_span(e);
        let place = match dest {
            Dest::Place(place) => place,
            Dest::Comptime(d) => return self.store_comptime(d, AssignOp::Assign, e, span),
        };
        match self.check_into(e, place) {
            Stored::Whole(v) => self.store_value(v, dest),
            Stored::Done(stmts) => Self::statements(stmts, span),
        }
    }

    /// The complete value `v` stored to `dest`, as `store_expr`.
    pub(super) fn store_value(&mut self, v: HirExpr, dest: &Dest) -> HirExpr {
        if v.ty == TypeId::NORETURN {
            return v;
        }
        let span = v.span;
        let lhs = match dest {
            Dest::Place(place) => place.clone(),
            Dest::Comptime(d) => {
                let old = self.sema.comptime_value_at(d);
                return self.store_known(d, AssignOp::Assign, old, v, span);
            }
        };
        let rhs = self.coerce_hir(v, lhs.ty);
        Self::statements(vec![HirStmt::Assign { lhs, rhs, span }], span)
    }

    /// The statement `dest op= e` with a `dest` in a comptime variable.
    pub(super) fn assign_comptime(
        &mut self,
        dest: &SlotDest,
        op: AssignOp,
        e: ExprId,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) {
        let effects = self.store_comptime(dest, op, e, span);
        if !matches!(effects.kind, HirExprKind::Void) {
            out.push(HirStmt::Expr(effects));
        }
    }

    /// `dest op= e` in a comptime variable, as an expression of type `void`:
    /// what `e` does at run time besides having a known value.
    fn store_comptime(&mut self, dest: &SlotDest, op: AssignOp, e: ExprId, span: Span) -> HirExpr {
        let site = EvalSite {
            file: self.file,
            cid: self.cid,
            span,
        };
        let slots = self.current_comptime_slots();
        let storing = match op {
            AssignOp::Assign => self.ast().storing(e),
            _ => Storing::Whole,
        };
        let cp = self.sema.begin_speculation();
        let done = (self.sema).exec_comptime_assign(site, slots, dest, op, e);
        // Only the evaluator stores part by part, so its messages stay then.
        let by_parts = matches!(storing, Storing::Parts);
        (self.sema).end_speculation(cp, done || by_parts);
        if done {
            return self.void_expr(span);
        }
        match storing {
            Storing::Parts => {
                if !self.sema.reported_since(cp) {
                    let msg = "unable to evaluate comptime expression";
                    self.sema.err(self.file, span, msg);
                }
                self.void_expr(span)
            }
            Storing::Branches => {
                let dest = Dest::Comptime(dest.clone());
                let h = self.check_expr_kind(e, &ResultLoc::Ptr(dest.clone()));
                match h.ty {
                    TypeId::VOID => h,
                    _ => self.store_value(h, &dest),
                }
            }
            Storing::Whole => {
                let old = self.sema.comptime_value_at(dest);
                let want = self.sema.compound_operand_type(op, dest.ty);
                let reports = self.sema.reports;
                let v = self.check_expr(e, want);
                match self.sema.reports == reports {
                    true => self.store_known(dest, op, old, v, span),
                    false => self.void_expr(span),
                }
            }
        }
    }

    /// `dest op= v`, where `old` is what `dest` held before `v` was analyzed.
    fn store_known(
        &mut self,
        dest: &SlotDest,
        op: AssignOp,
        old: ComptimeVal,
        v: HirExpr,
        span: Span,
    ) -> HirExpr {
        if v.ty == TypeId::NORETURN {
            return v;
        }
        let Some(cv) = self.known_operand(&v) else {
            let msg = "cannot store runtime value in compile time variable";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        };
        (self.sema).store_known((self.file, span), dest, op, old, cv);
        Self::after_operand(v, self.void_expr(span))
    }

    /// The place in a comptime variable that `lhs` names, reported when it is
    /// not known.
    pub(super) fn comptime_dest(&mut self, lhs: ExprId, span: Span) -> Option<SlotDest> {
        let reports = self.sema.reports;
        let (at, slots) = ((self.file, self.cid), self.current_comptime_slots());
        let found = self.sema.comptime_dest(at, slots, lhs);
        if let Err(stop) = found
            && self.sema.reports == reports
        {
            let msg = "unable to evaluate comptime expression";
            self.sema.err_comptime_failed(self.file, span, msg, stop);
        }
        found.ok()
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
