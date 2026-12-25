//! Constant values behind references. The value of `&2` or `&[1, 2][i]` becomes a static, so
//! the reference can live as long as the program.

use alloc::boxed::Box;

use super::super::{GlobalId, Sema};
use crate::rust::ast::UnaryOp;
use crate::rust::hir::*;
use crate::rust::types::*;

impl Sema {
    /// `place` with a static instead of the temporary that it is, or that it is a part of, if
    /// the value of the temporary is a constant.
    pub(super) fn promoted(&mut self, place: &HirExpr) -> Option<HirExpr> {
        let kind = match &place.kind {
            HirExprKind::Field {
                base,
                field_idx,
                offset,
                is_packed,
            } => HirExprKind::Field {
                base: Box::new(self.promoted(base)?),
                field_idx: *field_idx,
                offset: *offset,
                is_packed: *is_packed,
            },
            HirExprKind::Index { base, index } if self.is_array(base.ty) => HirExprKind::Index {
                base: Box::new(self.promoted(base)?),
                index: index.clone(),
            },
            _ => HirExprKind::Global(self.promoted_value(place)?),
        };
        Some(HirExpr { kind, ..*place })
    }

    fn is_array(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), TypeKind::Array { .. })
    }

    fn promoted_value(&mut self, e: &HirExpr) -> Option<GlobalId> {
        if self.types.is_unsized(e.ty) || !self.is_fixed(e) {
            return None;
        }
        self.demand_layout(e.ty, e.span).ok()?;
        // An expression that fails does so when the program evaluates it.
        let (bytes, relocs) = self.interpret_shareable(e).ok()??;
        Some(self.promoted_global(e.ty, HirGlobalInit::of(bytes, relocs), e.span))
    }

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
            | K::ConstBytes(_) => true,
            K::SizeOf(ty) | K::AlignOf(ty) => {
                self.async_layouts_finalized || !self.type_contains_async_future(*ty)
            }
            K::Unary {
                op: UnaryOp::AddrOf,
                expr,
            } => self.is_promoted(expr),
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
            | K::UnionInit { value: expr, .. }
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
                self.is_array(base.ty) && self.is_fixed(base) && self.is_fixed(index)
            }
            K::TupleInit(es) | K::ArrayInit(es) => all(es),
            K::StructInit { fields: fs } => fields(fs),
            K::EnumInit(init) => fields(&init.fields),
            K::Block { block, .. } => {
                let tail = block.tail.as_deref().filter(|_| block.stmts.is_empty());
                tail.is_some_and(|e| self.is_fixed(e))
            }
            K::CallDirect { callee, args } => {
                self.fn_sigs[callee.0 as usize].head.is_promotable && all(args)
            }
            _ => false,
        }
    }

    /// Whether `place` is, or is a part of, a static that the compiler made for a value.
    fn is_promoted(&self, place: &HirExpr) -> bool {
        match &place.kind {
            HirExprKind::Global(id) => self.globals[id.0 as usize].is_made,
            HirExprKind::Field { base, .. } => self.is_promoted(base),
            HirExprKind::Index { base, index } => {
                self.is_array(base.ty) && self.is_promoted(base) && self.is_fixed(index)
            }
            _ => false,
        }
    }

    fn is_address(&self, ty: TypeId) -> bool {
        matches!(
            self.types.get(ty),
            TypeKind::Ptr { .. } | TypeKind::FnPtr(_)
        )
    }
}
