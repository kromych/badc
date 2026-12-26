//! Check non-null argument contracts after coercion and variadic packing.

use alloc::collections::BTreeMap;

use super::Analyzer;
use crate::c3::ast::BinaryOp;
use crate::c3::hir::{
    Callee, LocalId, TypedExpr, TypedExprKind as E, TypedStmt, TypedStmtKind as S,
};
use crate::c3::types::ConstVal;

/// Only track pointer locals whose address has never escaped. A false
/// entry means the value is unknown. Once removed, even a later plain
/// assignment cannot re-establish a fact because an alias may write it.
#[derive(Default)]
struct Pointers(BTreeMap<LocalId, bool>);

impl Pointers {
    fn statements(&mut self, a: &mut Analyzer, stmts: &[TypedStmt]) {
        for stmt in stmts {
            self.statement(a, stmt);
            if a.stmt_always_exits(stmt, None) {
                break;
            }
        }
    }

    fn statement(&mut self, a: &mut Analyzer, stmt: &TypedStmt) {
        match &stmt.kind {
            S::Block(body) | S::FlatBlock(body) => self.statements(a, body),
            S::VarInit {
                local,
                init,
                zero_init,
            } => {
                let null = init.as_ref().map_or(*zero_init, |e| self.expr(a, e));
                if a.types.is_ptr(a.cur_locals[local.0 as usize].ty) {
                    self.0.insert(*local, null);
                }
            }
            S::Expr(e) | S::Return(Some(e)) | S::Assert { cond: e, .. } => {
                self.expr(a, e);
            }
            S::If { cond, .. } => {
                // A dead arm can legally pass a null pointer. Without a
                // reachability proof, only the condition is unconditional.
                self.expr(a, cond);
                self.0.clear();
            }
            S::Nop => {}
            // Loops, jumps, defers and inline assembly can invalidate facts
            // outside the ordinary sequence of statements.
            _ => self.0.clear(),
        }
    }

    /// Follow C3 evaluation order. The result is true only for a
    /// definitely null pointer at this point in the expression.
    fn expr(&mut self, a: &mut Analyzer, e: &TypedExpr) -> bool {
        match &e.kind {
            E::Const(ConstVal::Null) => return true,
            E::Local(id) => return self.0.get(id) == Some(&true),
            E::Const(_)
            | E::Global(_)
            | E::FnRef(_)
            | E::ExternFnRef(_)
            | E::BytesLit(_)
            | E::CStringLit(_)
            | E::StringLit(_) => {}
            E::Cast { expr, .. } => return self.expr(a, expr) && a.types.is_ptr(e.ty),
            E::AddrOf(place) => {
                if let E::Local(id) = place.kind {
                    self.0.remove(&id);
                } else {
                    self.expr(a, place);
                }
            }
            E::Assign { lhs, rhs } => {
                // Even a subscript on the left runs after the value.
                let null = self.expr(a, rhs);
                self.expr(a, lhs);
                if let E::Local(id) = lhs.kind
                    && let Some(slot) = self.0.get_mut(&id)
                {
                    *slot = null;
                }
                return null;
            }
            E::IncDec { target, .. } => {
                self.expr(a, target);
                if let E::Local(id) = target.kind {
                    self.0.remove(&id);
                }
            }
            E::Call { callee, args } => {
                let id = match callee {
                    Callee::Direct(id) | Callee::Extern(id) => Some(id),
                    Callee::Indirect(target) => {
                        self.expr(a, target);
                        None
                    }
                };
                for (i, arg) in args.iter().enumerate() {
                    if self.expr(a, arg)
                        && let Some(p) = id.and_then(|id| a.fn_sigs[id.0 as usize].params.get(i))
                        && p.nonnull
                        && a.types.is_ptr(p.ty)
                    {
                        a.err(
                            arg.span,
                            "The argument is known to be null, but the parameter must be non-null.",
                        );
                    }
                }
                // Untyped variadics can expose an argument's storage via
                // the implicit any conversion, even without an explicit &.
                if id.is_some_and(|id| {
                    let sig = &a.fn_sigs[id.0 as usize];
                    sig.is_noreturn || sig.params.iter().any(|p| p.is_vararg_untyped)
                }) {
                    self.0.clear();
                }
            }
            E::ArrayLit(args) | E::Builtin { args, .. } => {
                for arg in args {
                    self.expr(a, arg);
                }
            }
            E::StructLit { fields } => {
                for field in fields {
                    self.expr(a, &field.value);
                }
            }
            E::BlockExpr { stmts, value } => {
                self.statements(a, stmts);
                return value.as_ref().is_some_and(|v| self.expr(a, v));
            }
            E::Binary {
                op: BinaryOp::LogAnd | BinaryOp::LogOr,
                lhs,
                ..
            }
            | E::OptionalOr { lhs, .. } => {
                self.expr(a, lhs);
                self.0.clear();
            }
            E::Binary { lhs, rhs, .. }
            | E::Index {
                base: lhs,
                index: rhs,
                ..
            }
            | E::SliceMake { ptr: lhs, len: rhs }
            | E::AnyMake {
                ptr: lhs,
                typeid: rhs,
            } => {
                self.expr(a, lhs);
                self.expr(a, rhs);
            }
            E::Deref(v)
            | E::SlicePtr(v)
            | E::SliceLen(v)
            | E::AnyPtr(v)
            | E::AnyTypeid(v)
            | E::Unary { expr: v, .. }
            | E::Field { base: v, .. }
            | E::Bitcast(v)
            | E::OptionalOk(v)
            | E::OptionalErr(v)
            | E::OptionalVal(v)
            | E::OptionalFault(v)
            | E::Rethrow(v)
            | E::ForceUnwrap(v)
            | E::VectorSplat(v)
            | E::VectorSwizzle { base: v, .. }
            | E::EnumAssoc { expr: v, .. } => {
                self.expr(a, v);
            }
            _ => self.0.clear(),
        }
        false
    }
}

impl Analyzer {
    pub(super) fn check_null_arguments(&mut self, body: &[TypedStmt], params: &[LocalId]) {
        let mut pointers = Pointers::default();
        for &id in params {
            if self.types.is_ptr(self.cur_locals[id.0 as usize].ty) {
                pointers.0.insert(id, false);
            }
        }
        pointers.statements(self, body);
    }
}
