//! Untyped lists. A brace list with no type to take is, as in c3c, a
//! constant of type `untypedlist`: it is indexed and measured at compile
//! time and converts to the aggregate or pointer it initializes.

use alloc::format;
use alloc::vec::Vec;

use super::Analyzer;
use crate::c3::ast::{Expr, FnBody, InitElem, MacroDecl};
use crate::c3::hir::{TypedExpr, TypedExprKind};
use crate::c3::span::Span;
use crate::c3::types::{ConstVal, TypeId, TypeKind};

/// The bounds of `[start..end]` or `[start:len]`, each with its from-end flag.
pub(crate) type SliceBounds<'a> = (Option<&'a Expr>, bool, Option<&'a Expr>, bool, bool);

/// The untyped list `items`.
fn untyped_list(items: Vec<ConstVal>, span: Span) -> TypedExpr {
    TypedExpr {
        kind: TypedExprKind::Const(ConstVal::List(items)),
        ty: TypeId::CT_UNTYPED_LIST,
        span,
    }
}

/// The elements of `e` when it is an untyped list.
pub(crate) fn untyped_list_items(e: &TypedExpr) -> Option<&[ConstVal]> {
    match &e.kind {
        TypedExprKind::Const(ConstVal::List(items)) if e.ty == TypeId::CT_UNTYPED_LIST => {
            Some(items)
        }
        _ => None,
    }
}

impl Analyzer {
    /// A brace list checked with no expected type. Its elements are
    /// constants; one read as bytes keeps the list on the typed path.
    pub(crate) fn check_untyped_list(&mut self, elems: &[InitElem], span: Span) -> TypedExpr {
        if elems.iter().any(|e| e.designator.is_some() || e.is_splat) {
            return self.check_init_list(elems, TypeId::INT, span);
        }
        let mut items = Vec::with_capacity(elems.len());
        for e in elems {
            match self.eval_const_expr(&e.value) {
                Some(v) if self_typed(&v) => items.push(v),
                Some(_) => return self.check_init_list(elems, TypeId::INT, span),
                None => {
                    self.err(
                        e.value.span,
                        "An untyped list can only have constant elements, you can try to type \
                         the list by prefixing the type and possibly enclosing it in parentheses, \
                         e.g. '((int[2]){ a, b })'.",
                    );
                    return self.check_init_list(elems, TypeId::INT, span);
                }
            }
        }
        untyped_list(items, span)
    }

    /// `list[index]`: the index is a compile-time integer within the list.
    pub(crate) fn index_untyped_list(
        &mut self,
        mut items: Vec<ConstVal>,
        index: &Expr,
        from_end: bool,
        span: Span,
    ) -> TypedExpr {
        let Some(raw) = self.eval_const_int(index) else {
            self.err(
                index.span,
                "To subscript an untyped list a compile time integer index is needed.",
            );
            return untyped_list(Vec::new(), span);
        };
        let len = items.len() as i128;
        let i = if from_end { len - raw } else { raw };
        if !(0..len).contains(&i) {
            self.err(
                index.span,
                format!(
                    "An index of '{raw}' is out of range, a value between 0 and {} was expected.",
                    (len - 1).max(0)
                ),
            );
            return untyped_list(Vec::new(), span);
        }
        match items.swap_remove(i as usize) {
            ConstVal::List(sub) => untyped_list(sub, span),
            v => self.materialize_const_val(v, None, None, span),
        }
    }

    /// `list[range]`: the bounds are compile-time integers within the list.
    pub(crate) fn slice_untyped_list(
        &mut self,
        items: Vec<ConstVal>,
        total: usize,
        (start, start_from_end, end, end_from_end, is_len): SliceBounds<'_>,
        span: Span,
    ) -> TypedExpr {
        let errs = self.errors.len();
        let total_i = total as i128;
        self.check_const_slice_bounds(
            total_i,
            start,
            start_from_end,
            end,
            end_from_end,
            is_len,
            span,
        );
        if self.errors.len() > errs {
            return untyped_list(Vec::new(), span);
        }
        let bounds =
            self.eval_const_slice_bounds(total, start, end, is_len, start_from_end, end_from_end);
        match bounds {
            Some((lo, hi)) => untyped_list(items[lo..hi].to_vec(), span),
            None => {
                self.err(span, "You cannot slice 'untypedlist'.");
                untyped_list(Vec::new(), span)
            }
        }
    }

    /// The untyped list `items` as a value of `target`.
    pub(crate) fn untyped_list_as(
        &mut self,
        items: Vec<ConstVal>,
        target: TypeId,
        span: Span,
    ) -> TypedExpr {
        if self.takes_list(target) {
            return self.materialize_const_list(items, None, Some(target), span);
        }
        let name = self.types.type_name(target);
        self.err(span, format!("You cannot cast 'untypedlist' to '{name}'."));
        TypedExpr {
            kind: TypedExprKind::Const(ConstVal::Int(0)),
            ty: target,
            span,
        }
    }

    /// The operands of a binary operation: an untyped list takes the other
    /// operand's type, and two untyped lists have no type to compare as.
    pub(crate) fn type_untyped_list_operands(
        &mut self,
        l: TypedExpr,
        r: TypedExpr,
        span: Span,
    ) -> Option<(TypedExpr, TypedExpr)> {
        let (lu, ru) = (
            l.ty == TypeId::CT_UNTYPED_LIST,
            r.ty == TypeId::CT_UNTYPED_LIST,
        );
        if lu && ru {
            self.err(
                span,
                "Both sides are untyped and cannot be compared. Please cast one or both sides \
                 to a type, e.g. (Foo){ 1, 2 } == { 1, 2 }.",
            );
            return None;
        }
        Some(if lu {
            let ty = r.ty;
            (self.coerce_expr(l, ty), r)
        } else if ru {
            let ty = l.ty;
            (l, self.coerce_expr(r, ty))
        } else {
            (l, r)
        })
    }

    fn takes_list(&self, target: TypeId) -> bool {
        let t = self
            .types
            .unwrap_distinct(self.types.unwrap_optional(target));
        self.types.array_info(t).is_some()
            || self.types.vector_info(t).is_some()
            || self.types.slice_elem(t).is_some()
            || self.types.ptr_elem(t).is_some_and(|e| e != TypeId::VOID)
            || matches!(
                self.types.get(t).kind,
                TypeKind::Struct(_) | TypeKind::Bitstruct(_)
            )
    }

    /// A macro expansion of type `untypedlist` folds to its constant value.
    pub(crate) fn fold_untyped_list_macro(
        &mut self,
        mdecl: &MacroDecl,
        expansion: TypedExpr,
        span: Span,
    ) -> TypedExpr {
        if expansion.ty != TypeId::CT_UNTYPED_LIST || untyped_list_items(&expansion).is_some() {
            return expansion;
        }
        if let FnBody::Block(stmts, _) = &mdecl.body
            && let Some(ConstVal::List(items)) = self.eval_ct_stmts(stmts)
            && items.iter().all(self_typed)
        {
            return untyped_list(items, span);
        }
        self.untyped_list_not_constant(span)
    }

    /// The error for a macro call of type `untypedlist` that is not a
    /// constant.
    pub(crate) fn untyped_list_not_constant(&mut self, span: Span) -> TypedExpr {
        self.err(
            span,
            "The macro returns an untyped list, but the macro did not evaluate to a constant. \
             The macro needs to explicitly cast the return value to the expected type.",
        );
        untyped_list(Vec::new(), span)
    }
}

/// A constant whose form gives its type; an aggregate read as bytes does
/// not.
fn self_typed(v: &ConstVal) -> bool {
    match v {
        ConstVal::Bytes(_) => false,
        ConstVal::List(items) => items.iter().all(self_typed),
        _ => true,
    }
}
