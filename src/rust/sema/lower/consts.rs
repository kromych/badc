//! The values of constants in the functions that use them.

use super::super::constant::Constant;
use super::super::typeck::body::Value;
use super::*;

impl Lowerer<'_> {
    /// The constant that the path or the pattern at `key` names, and its arguments.
    fn named_constant(&mut self, key: Key) -> Res<Option<(DefId, Args)>> {
        let types = Rc::clone(&self.types);
        let Some(Value::Const(def, args)) = types.values.get(&key) else {
            return Ok(None);
        };
        Ok(Some((*def, self.concrete(args)?)))
    }

    /// The value of the constant that the pattern at `key` names.
    pub(super) fn constant(&mut self, key: Key, span: Span) -> Res<Option<Constant>> {
        let Some((def, args)) = self.named_constant(key)? else {
            return Ok(None);
        };
        let value = self.sema.const_value(def, &args);
        value.map(Some).map_err(|e| e.or_at(span))
    }

    /// The same for the path at `key` with the type `ty`. A coroutine can use a constant that
    /// depends on the size of its own state.
    pub(super) fn constant_expr(
        &mut self,
        key: Key,
        ty: TypeId,
        span: Span,
    ) -> Res<Option<HirExpr>> {
        let Some((def, args)) = self.named_constant(key)? else {
            return Ok(None);
        };
        match self.sema.const_value(def, &args) {
            Ok((value, _)) => Ok(Some(self.sema.const_expr(&value, ty, span))),
            Err(_) if self.is_premature() => {
                let value = self.sema.deferred((def, args), ty, span);
                Ok(Some(hir(HirExprKind::Global(value), ty, span)))
            }
            Err(e) => Err(e.or_at(span)),
        }
    }

    /// Whether the last error can be another value after this function. A constant around it has
    /// to wait as well.
    pub(super) fn is_premature(&self) -> bool {
        !self.sema.constants.are_evaluated() && self.sema.is_premature.take()
    }
}
