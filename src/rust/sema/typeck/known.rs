//! Constants whose values are known before the parameters in their arguments are.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::body::Value;
use super::defs::*;
use super::select::{Answer, Cx, Selection};
use super::ty::*;
use crate::rust::sema::Sema;

impl Sema {
    /// Whether the constant has the same value for all arguments: nothing in it refers to its
    /// parameters, other than constants of which that is true as well.
    fn is_same_for_all(&mut self, def: DefId, seen: &mut Vec<DefId>) -> Res<bool> {
        if seen.contains(&def) {
            // The evaluation reports the cycle.
            return Ok(true);
        }
        seen.push(def);
        let types = self.body_types(def)?;
        let tys = types.exprs.values().chain(types.pats.values());
        let tys = tys.chain(types.offsets.values().map(|(ty, _)| ty));
        let mut tys = tys.chain(types.locals.iter().map(|l| &l.ty));
        let mut callees = types.callees.values().map(|c| &c.args);
        if tys.any(|&ty| self.tys.has(ty, HAS_PARAM))
            || callees.any(|args| self.tys.args_have(args, HAS_PARAM))
        {
            return Ok(false);
        }
        for value in types.values.values() {
            let is_same = match value {
                Value::ConstParam(_) => false,
                Value::Fn(_, args) => !self.tys.args_have(args, HAS_PARAM),
                Value::Const(def, args) if self.tys.args_have(args, HAS_PARAM) => {
                    !matches!(self.def(*def), Def::Trait(..)) && self.is_same_for_all(*def, seen)?
                }
                Value::Const(..) | Value::Local(_) | Value::Static(_) | Value::Unit(..) => true,
            };
            if !is_same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl Cx<'_> {
    /// The constant that `def` is for `args`, if its value is the same for all values of the
    /// parameters in them.
    pub(super) fn known_constant(&mut self, def: DefId, args: &Args) -> Res<Option<(DefId, Args)>> {
        let (def, args) = match self.sema.def(def) {
            Def::Trait(trait_id, item) => {
                let count = self.sema.trait_info(trait_id)?.generics.params.len();
                let (own, rest) = args.split_at(count);
                let tr = TraitRef {
                    trait_id,
                    args: own.into(),
                };
                let Answer::Yes(Selection::Impl(idx)) = self.select(&tr, 0) else {
                    return Ok(None);
                };
                let name = self.sema.trait_item_name(trait_id, item);
                let (Some(found), Some(k)) =
                    (self.match_impl(idx, &tr), self.sema.impl_item(idx, &name))
                else {
                    return Ok(None);
                };
                let found = self.infer.resolve_args(&mut self.sema.tys, &found);
                let args = found.iter().chain(rest).copied().collect();
                (self.sema.def_id(Def::ImplItem(idx, k)), args)
            }
            _ => (def, Rc::clone(args)),
        };
        if self.sema.tys.args_have(&args, HAS_VAR | HAS_LOCAL) {
            return Ok(None);
        }
        let is_known = self.sema.is_same_for_all(def, &mut Vec::new())?;
        Ok(is_known.then_some((def, args)))
    }
}
