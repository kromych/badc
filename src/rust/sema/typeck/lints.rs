//! What a body says and does not do: the lints that are errors by default, and the literals of
//! range patterns, which have to fit into their types.

use alloc::format;
use alloc::vec::Vec;

use super::body::*;
use super::defs::*;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::lints::Lint;
use crate::rust::span::Span;
use crate::rust::types::FloatKind;

/// What a later step has to look at, when all types are known.
#[derive(Default)]
pub(super) struct Doubts {
    /// The literals that are too large for some type.
    literals: Vec<Literal>,
    /// The bindings without `ref`, `mut`, and a pattern.
    bindings: Vec<(LocalId, Ty, Span)>,
}

struct Literal {
    size: Size,
    ty: Ty,
    span: Span,
    /// Whether a `-` is in front of it.
    is_negated: bool,
    /// Whether it is an end of a range pattern.
    is_end: bool,
}

enum Size {
    Int(u128),
    /// Infinite in `f32`, and in `f64` as well or not.
    Infinite {
        in_f64: bool,
    },
}

impl Doubts {
    pub fn int(&mut self, value: u128, is_negated: bool, ty: Ty, span: Span) {
        // Each type has the numbers up to that.
        if value > i8::MAX as u128 {
            self.literal(Size::Int(value), is_negated, ty, span);
        }
    }

    pub fn float(&mut self, literal: &FloatLitExpr, ty: Ty, span: Span) {
        if literal.rounded(true).is_infinite() {
            let in_f64 = literal.rounded(false).is_infinite();
            self.literal(Size::Infinite { in_f64 }, false, ty, span);
        }
    }

    fn literal(&mut self, size: Size, is_negated: bool, ty: Ty, span: Span) {
        self.literals.push(Literal {
            size,
            ty,
            span,
            is_negated,
            is_end: false,
        });
    }

    /// The operand of the negation at `span` has been checked.
    pub fn negated(&mut self, operand: &Expr, span: Span) {
        if let ExprKind::IntLit { .. } = operand.kind
            && let Some(last) = self.literals.last_mut()
            && last.span == operand.span
        {
            (last.is_negated, last.span) = (true, span);
        }
    }

    /// The end `e` of a range pattern has been checked.
    pub fn end_of_range(&mut self, e: &Expr) {
        if let Some(last) = self.literals.last_mut()
            && last.span == e.span
        {
            last.is_end = true;
        }
    }

    pub fn binding(&mut self, id: LocalId, matched: Ty, span: Span) {
        self.bindings.push((id, matched, span));
    }
}

impl Checker<'_> {
    pub(super) fn check_doubts(&mut self, locals: &[LocalInfo]) -> Vec<RustError> {
        let doubts = core::mem::take(&mut self.doubts);
        let allowed = self.sema.crate_of(self.mod_id()).allowed_lints;
        let mut errors = Vec::new();
        for literal in doubts.literals {
            if (literal.is_end || !allowed.has(Lint::OverflowingLiterals)) && !self.fits(&literal) {
                let ty = self.resolve(literal.ty);
                let message = format!("literal out of range for `{}`", self.show(ty));
                errors.push(RustError::new(Phase::Sema, literal.span, message));
            }
        }
        if !allowed.has(Lint::BindingsWithVariantName) {
            for (id, ty, span) in doubts.bindings {
                let name = &locals[id.0 as usize].name;
                errors.extend(self.check_name_of_binding(name, ty, span));
            }
        }
        errors
    }

    fn fits(&mut self, literal: &Literal) -> bool {
        let ty = self.resolve(literal.ty);
        match (self.kind(ty), &literal.size) {
            (TyKind::Int(kind), &Size::Int(value)) => {
                let kind = kind.fixed(self.sema.types.word());
                let max = kind.limits().1 as u128;
                value <= max || literal.is_negated && kind.signed() && value == max + 1
            }
            (TyKind::Float(FloatKind::F32), Size::Infinite { .. }) => false,
            (TyKind::Float(_), Size::Infinite { in_f64 }) => !in_f64,
            _ => true,
        }
    }

    /// The error for a binding that has the name of a variant without fields of the enum that it
    /// matches.
    fn check_name_of_binding(&mut self, name: &str, ty: Ty, span: Span) -> Option<RustError> {
        let mut ty = self.resolve(ty);
        while let TyKind::Ref(_, inner) = self.kind(ty) {
            ty = inner;
        }
        let TyKind::Adt(adt, _) = self.kind(ty) else {
            return None;
        };
        let info = self.sema.adt_info(adt).ok()?;
        let is_named =
            |v: &VariantInfo| v.ctor == CtorKind::Unit && self.sema.tys.name(v.name) == name;
        if info.kind != AdtKind::Enum || !info.variants.iter().any(is_named) {
            return None;
        }
        let of = self.sema.name_of(Name::Adt(adt));
        let message = format!(
            "pattern binding `{name}` is named the same as one of the variants of the type `{of}`"
        );
        Some(RustError::new(Phase::Sema, span, message))
    }
}
