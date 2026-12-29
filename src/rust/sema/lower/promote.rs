//! Constant values behind references. The value of `&2` or `&[1, 2][i]` becomes a static, so
//! the reference can live as long as the program.

use alloc::boxed::Box;

use super::super::{GlobalId, Sema};
use crate::rust::ast::UnaryOp;
use crate::rust::hir::*;
use crate::rust::types::*;

/// Decides about the lowered expressions of a function or a constant.
struct Promoter<'s> {
    sema: &'s Sema,
    /// Whether the expression is in the value of a constant or a static. All of that is
    /// evaluated once, so the calls of functions and references to statics count as well.
    in_constant: bool,
}

impl Sema {
    /// `place` with a static instead of the temporary that it is, or that it is a part of, if
    /// the value of the temporary is a constant.
    pub(super) fn promoted(&mut self, place: &HirExpr, in_constant: bool) -> Option<HirExpr> {
        let kind = match &place.kind {
            HirExprKind::Field { base, field_idx } => HirExprKind::Field {
                base: Box::new(self.promoted(base, in_constant)?),
                field_idx: *field_idx,
            },
            HirExprKind::Index { base, index } if is_array(self, base.ty) => HirExprKind::Index {
                base: Box::new(self.promoted(base, in_constant)?),
                index: index.clone(),
            },
            _ => HirExprKind::Global(self.promoted_value(place, in_constant)?),
        };
        Some(HirExpr { kind, ..*place })
    }

    fn promoted_value(&mut self, e: &HirExpr, in_constant: bool) -> Option<GlobalId> {
        let promoter = Promoter {
            sema: self,
            in_constant,
        };
        if self.types.is_unsized(e.ty) || !promoter.is_fixed(e) {
            return None;
        }
        self.demand_layout(e.ty, e.span).ok()?;
        self.promoted_static(e)
    }
}

fn is_array(sema: &Sema, ty: TypeId) -> bool {
    matches!(sema.types.get(ty), TypeKind::Array { .. })
}

impl Promoter<'_> {
    /// Whether `e` has the same value each time and does nothing else. Of the functions only
    /// those count that the library marks.
    fn is_fixed(&self, e: &HirExpr) -> bool {
        use HirExprKind as K;
        let all = |es: &[HirExpr]| es.iter().all(|e| self.is_fixed(e));
        let fields = |fs: &[(usize, HirExpr)]| fs.iter().all(|(_, e)| self.is_fixed(e));
        match &e.kind {
            K::Unit
            | K::IntLit(_)
            | K::FloatLit(_)
            | K::BoolLit(_)
            | K::CharLit(_)
            | K::StrLit(_)
            | K::ByteStrLit(_)
            | K::FnRef(_)
            | K::ExternFnRef(_)
            | K::Value(_)
            | K::SizeOf(_)
            | K::AlignOf(_) => true,
            K::Unary {
                op: UnaryOp::AddrOf,
                expr,
            } => self.is_promoted(expr) || self.in_constant && self.is_static(expr),
            K::Unary {
                op: UnaryOp::Neg | UnaryOp::Not,
                expr,
            }
            | K::Extended(expr)
            | K::Scope(expr)
            | K::UnsizeToDyn { expr, .. }
            | K::DynUpcast { expr, .. }
            | K::ArrayToSlice {
                array_ptr: expr, ..
            }
            | K::ArrayRepeat { value: expr, .. }
            | K::UnionInit(expr)
            | K::Field { base: expr, .. } => self.is_fixed(expr),
            K::Cast { expr } => {
                let is_exposed = self.is_address(expr.ty) && !self.is_address(e.ty);
                !is_exposed && self.is_fixed(expr)
            }
            K::Binary { op, lhs, rhs } => {
                let is_plain = !op.is_lazy() && !self.is_address(lhs.ty);
                is_plain && self.is_fixed(lhs) && self.is_fixed(rhs)
            }
            K::Index { base, index } => {
                is_array(self.sema, base.ty) && self.is_fixed(base) && self.is_fixed(index)
            }
            K::TupleInit(es) | K::ArrayInit(es) => all(es),
            K::StructInit { fields: fs } => fields(fs),
            K::EnumInit(init) => fields(&init.fields),
            K::Block(b) => self.is_fixed_block(b),
            K::Labeled(l) => self.is_fixed_block(&l.block),
            K::CallDirect { callee, args } => {
                let head = &self.sema.fn_sigs[callee.0 as usize].head;
                (self.in_constant || head.is_promotable) && all(args)
            }
            _ => false,
        }
    }

    fn is_fixed_block(&self, b: &HirBlock) -> bool {
        let tail = b.tail.as_deref().filter(|_| b.stmts.is_empty());
        tail.is_some_and(|e| self.is_fixed(e))
    }

    /// Whether `place` is, or is a part of, a static that the compiler made for a value.
    fn is_promoted(&self, place: &HirExpr) -> bool {
        match &place.kind {
            HirExprKind::Global(id) => self.sema.globals[id.0 as usize].is_made,
            HirExprKind::Field { base, .. } => self.is_promoted(base),
            HirExprKind::Index { base, index } => {
                is_array(self.sema, base.ty) && self.is_promoted(base) && self.is_fixed(index)
            }
            _ => false,
        }
    }

    /// Whether `place` is, or is a part of, a static of the program that exists once.
    fn is_static(&self, place: &HirExpr) -> bool {
        match &place.kind {
            HirExprKind::Global(id) => !self.sema.globals[id.0 as usize].is_thread_local,
            HirExprKind::Field { base, .. } => self.is_static(base),
            _ => false,
        }
    }

    fn is_address(&self, ty: TypeId) -> bool {
        matches!(
            self.sema.types.get(ty),
            TypeKind::Ptr { .. } | TypeKind::FnPtr(_)
        )
    }
}
