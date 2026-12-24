//! The values of constants in the functions that use them.

use super::super::const_eval::ConstVal;
use super::super::constant::Constant;
use super::super::typeck::body::Value;
use super::*;

impl Lowerer<'_> {
    /// The value of the constant that the path or the pattern at `key` names.
    pub(super) fn constant(&mut self, key: Key, span: Span) -> Res<Option<Constant>> {
        let types = Rc::clone(&self.types);
        let Some(Value::Const(def, args)) = types.values.get(&key) else {
            return Ok(None);
        };
        let args = self.concrete(args)?;
        let outer = core::mem::take(&mut self.sema.const_eval_touched_async);
        let value = self.sema.const_value(*def, &args);
        // The layouts of `async` blocks are not known before their bodies are transformed.
        let is_late = core::mem::replace(&mut self.sema.const_eval_touched_async, outer);
        self.sema.const_eval_touched_async |= is_late;
        let (value, ty) = value.map_err(|e| e.or_at(span))?;
        let is_final = !is_late || self.sema.async_layouts_finalized;
        if is_final || self.sema.constants.are_evaluated() {
            return Ok(Some((value, ty)));
        }
        let id = self.sema.defer_constant((*def, args), &value, ty, span);
        Ok(Some((ConstVal::DeferredGlobal(id), ty)))
    }
}
