//! The constants of traits and impls for concrete arguments.

use super::super::const_eval::ConstVal;
use super::super::typeck::body::Value;
use super::super::typeck::defs::Generics;
use super::super::typeck::instance::Provider;
use super::super::typeck::ty::TraitRef;
use super::*;

pub(crate) type Constant = (ConstVal, TypeId);

/// A constant item, and where it is declared.
struct Decl<'d> {
    ty: &'d TypeExpr,
    init: &'d Expr,
    mod_id: usize,
    file: FileId,
}

impl Lowerer<'_> {
    /// The value of the constant that the path or the pattern at `key` names.
    pub(super) fn constant(&mut self, key: Key, span: Span) -> Res<Option<Constant>> {
        let types = Rc::clone(&self.types);
        let found = match types.values.get(&key) {
            Some(Value::Const(cv, ty)) => Ok((cv.clone(), *ty)),
            Some(Value::TraitConst(tr, item)) => {
                let args = self.concrete(&tr.args)?;
                let trait_id = tr.trait_id;
                self.sema.trait_const(&TraitRef { trait_id, args }, *item)
            }
            Some(Value::ImplConst(idx, item, args)) => {
                let args = self.concrete(args)?;
                self.sema.impl_const(*idx, *item, &args)
            }
            _ => return Ok(None),
        };
        found.map(Some).map_err(|e| e.or_at(span))
    }
}

impl Sema {
    /// The constant `item` of the trait of `tr`, whose arguments are concrete.
    pub(crate) fn trait_const(&mut self, tr: &TraitRef, item: u32) -> Res<Constant> {
        let key = (tr.clone(), item);
        if let Some(c) = self.defs.instances.trait_consts.get(&key) {
            return Ok(c.clone());
        }
        let decl = Rc::clone(&self.traits[tr.trait_id.0 as usize].decl);
        let TraitItem::Const {
            name, ty, default, ..
        } = &decl.items[item as usize]
        else {
            return Err(self.type_error("the item is not a constant", tr.self_ty()));
        };
        let mut found = None;
        if let Provider::Impl(idx, args) = self.provider(tr)? {
            let block = Rc::clone(&self.trait_impls[idx].block);
            let (mod_id, file) = (self.trait_impls[idx].mod_id, self.trait_impls[idx].file);
            let is_it = |it: &&Item| matches!(&it.kind, ItemKind::Const(c) if c.name == *name);
            if let (Some(it), Some(info)) = (block.items.iter().find(is_it), self.trait_impl(idx))
                && let ItemKind::Const(c) = &it.kind
            {
                let decl = Decl {
                    ty: &c.ty,
                    init: &c.init,
                    mod_id,
                    file,
                };
                found = Some(self.assoc_const(&decl, &info.generics, &args, tr.self_ty())?);
            }
        }
        let value = match (found, default) {
            (Some(v), _) => v,
            (None, Some(init)) => {
                let t = &self.traits[tr.trait_id.0 as usize];
                let (mod_id, file) = (t.mod_id, t.file);
                let generics = Rc::clone(&self.trait_info(tr.trait_id)?.generics);
                let decl = Decl {
                    ty,
                    init,
                    mod_id,
                    file,
                };
                self.assoc_const(&decl, &generics, &tr.args, tr.self_ty())?
            }
            (None, None) => {
                return Err(self.type_error("the constant has no value for", tr.self_ty()));
            }
        };
        let consts = &mut self.defs.instances.trait_consts;
        consts.insert(key, value.clone());
        Ok(value)
    }

    /// The constant `item` of the inherent impl `idx` for concrete arguments.
    pub(crate) fn impl_const(&mut self, idx: usize, item: u32, args: &Args) -> Res<Constant> {
        let key = (idx, item, Rc::clone(args));
        if let Some(c) = self.defs.instances.impl_consts.get(&key) {
            return Ok(c.clone());
        }
        let t = &self.generic_impls[idx];
        let (block, mod_id, file) = (Rc::clone(&t.block), t.mod_id, t.file);
        let info = self.inherent_impl(idx);
        let (ItemKind::Const(c), Some(info)) = (&block.items[item as usize].kind, info) else {
            return Err(self.type_error("the item is not a constant", self.tys.error));
        };
        let decl = Decl {
            ty: &c.ty,
            init: &c.init,
            mod_id,
            file,
        };
        let self_ty = self.instance_ty(info.self_ty, args)?;
        let value = self.assoc_const(&decl, &info.generics, args, self_ty)?;
        let consts = &mut self.defs.instances.impl_consts;
        consts.insert(key, value.clone());
        Ok(value)
    }

    fn assoc_const(
        &mut self,
        decl: &Decl<'_>,
        generics: &Generics,
        args: &Args,
        self_ty: Ty,
    ) -> Res<Constant> {
        let env = self.subst_env(generics, args)?;
        let self_ty = Some(self.type_id_of(self_ty)?);
        let outer = core::mem::take(&mut self.const_eval_touched_async);
        self.push_subst(env.clone());
        let value = self.resolve_type(decl.ty, decl.mod_id, self_ty);
        let value = value.and_then(|ty| {
            let init = self.eval_const_expr(decl.init, Some(ty), decl.mod_id, self_ty)?;
            Ok((init.0, ty))
        });
        self.pop_subst();
        // The layouts of `async` blocks are not known before their bodies are transformed.
        let is_late = core::mem::replace(&mut self.const_eval_touched_async, outer);
        self.const_eval_touched_async |= is_late;
        let path = &self.files[decl.file.0 as usize].path;
        let (cv, ty) = value.map_err(|e| e.or_in(path))?;
        if !is_late || self.async_layouts_finalized || self.const_eval_depth > 0 {
            return Ok((cv, ty));
        }
        let (init, span) = (decl.init.clone(), decl.init.span);
        let env = Some(env);
        let id = self.register_deferred_async_const(
            None,
            &cv,
            ty,
            init,
            decl.mod_id,
            self_ty,
            env,
            span,
        );
        Ok((ConstVal::DeferredGlobal(id), ty))
    }
}
