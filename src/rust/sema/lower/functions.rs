//! The functions of an instance, and the functions that the compiler makes itself.

use super::super::generics::{GenericTypeId, MonoArg, MonoFnKey, SubstEnv};
use super::super::resolve::{compute_link_name, has_attr, parse_inline_attrs};
use super::super::typeck::defs::*;
use super::super::typeck::instance::Resolved;
use super::super::typeck::ty::*;
use super::super::{FnSig, extract_origin_file_attr};
use super::*;

/// The length to which the names of types are cut in the names of symbols.
const MAX_PREFIX: usize = 160;

impl FnSig {
    /// The signature of a function that only this program calls.
    pub(crate) fn internal(name: &str, link_name: String) -> Self {
        Self {
            name: String::from(name),
            link_name,
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            self_param: None,
            params: Vec::new(),
            ret: TY_UNIT,
            rpit_sig: None,
            is_rpit: false,
            needs_rpit_body: false,
        }
    }
}

impl Sema {
    pub(super) fn core_type(&self, module: &str, name: &str) -> Option<GenericTypeId> {
        let core = &self.modules[self.core_mod_id?];
        let module = &self.modules[*core.submodules.get(module)?];
        module.generic_types.get(name).copied()
    }

    /// `core::panic::Location`
    pub(crate) fn location_ty(&self) -> Option<TypeId> {
        let core = &self.modules[self.core_mod_id?];
        let module = &self.modules[*core.submodules.get("panic")?];
        module.types.get("Location").copied()
    }

    /// Whether the function has the location of its caller as an additional last parameter.
    pub(crate) fn is_tracked(&self, id: FnId) -> bool {
        crate::rust::next() && self.track_caller_fns.contains(&id)
    }

    /// The type of the parameter that a function with `#[track_caller]` has after its own.
    pub(crate) fn location_ref(&mut self) -> TypeId {
        let ty = self.location_ty().unwrap_or(TY_UNIT);
        self.types.intern_ref(false, ty)
    }

    /// The parameters and the result of `def` for the concrete arguments `args`.
    pub(crate) fn fn_types(&mut self, def: DefId, args: &Args) -> Res<(Vec<TypeId>, TypeId)> {
        let info = self.def_info(def)?;
        let mut params = Vec::with_capacity(info.sig.params.len());
        for &p in &info.sig.params {
            let ty = self.instance_ty(p, args)?;
            params.push(self.type_id_of(ty)?);
        }
        let ret = self.instance_ty(info.sig.ret, args)?;
        Ok((params, self.type_id_of(ret)?))
    }

    /// The function that is `def` for the concrete arguments `args`. Its body is lowered when
    /// the worklist reaches it.
    pub(crate) fn fn_instance(&mut self, def: DefId, args: &Args) -> Res<FnId> {
        let declared = self.def(def);
        if let Def::Fn(id) = declared {
            if core::mem::take(&mut self.fn_sigs[id.0 as usize].is_rpit) {
                let ret = self.fn_types(def, args)?.1;
                self.fn_sigs[id.0 as usize].ret = ret;
            }
            return Ok(id);
        }
        let key = (def, Rc::clone(args));
        if let Some(&id) = self.defs.instances.fns.get(&key) {
            return Ok(id);
        }
        for t in args.iter().filter_map(Arg::ty) {
            self.check_nesting(t)?;
        }
        let Some(mut pf) = self.pending_of(declared) else {
            return Err(self.type_error("the item is not a function", self.tys.error));
        };
        let info = self.def_info(def)?;
        let self_ty = match info.scope.self_ty {
            Some(t) => {
                let t = self.instance_ty(t, args)?;
                Some(self.type_id_of(t)?)
            }
            None => None,
        };
        let mut prefix = match self_ty {
            Some(t) => self.types.type_name(t),
            None => self.modules[pf.mod_id].path_prefix.clone(),
        };
        while prefix.len() > MAX_PREFIX {
            prefix.pop();
        }
        let attrs = self.attrs_of(declared).to_vec();
        let id = FnId(self.fn_sigs.len() as u32);
        let link_name = compute_link_name(&prefix, &pf.decl.name, &attrs, true);
        let link_name = alloc::format!("{link_name}__m{}", id.0);
        let mut sig = FnSig::internal(&pf.decl.name, link_name);
        sig.is_c_abi = info.sig.is_c_abi;
        (sig.is_inline, sig.is_always_inline, sig.is_noinline) = parse_inline_attrs(&attrs);
        sig.is_cold = has_attr(&attrs, "cold");
        self.record_fn_attrs(id, &sig.name, &attrs);
        if self.is_tracked_by_trait(declared) {
            self.track_caller_fns.insert(id);
        }
        self.fn_sigs.push(sig);
        // Entered before its types, which can need the function itself.
        self.defs.instances.fns.insert(key.clone(), id);
        let (mut params, ret) = self.fn_types(def, args)?;
        if self.is_tracked(id) {
            params.push(self.location_ref());
        }
        let sig = &mut self.fn_sigs[id.0 as usize];
        (sig.params, sig.ret) = (params, ret);
        let env = self.subst_env(&info.generics, args)?;
        if pf.decl.is_const {
            let decl = Rc::new(pf.decl.clone());
            self.const_fns.insert(id, (pf.mod_id, self_ty, decl));
            self.const_fn_substs.insert(id, env.clone());
        }
        pf.fn_id = id;
        pf.self_ty = self_ty;
        pf.origin_file = extract_origin_file_attr(&attrs);
        pf.subst = Some(env);
        pf.instance = Some(key);
        self.mono_worklist.push_back(pf);
        Ok(id)
    }

    pub(super) fn attrs_of(&self, def: Def) -> &[Attr] {
        match def {
            Def::Free(g) => &self.generic_fns[g.0 as usize].attrs,
            Def::Inherent(i, k) => &self.generic_impls[i].block.items[k as usize].attrs,
            Def::ImplMethod(i, k) => &self.trait_impls[i].block.items[k as usize].attrs,
            Def::Trait(t, k) => &self.traits[t.0 as usize].decl.item_attrs[k as usize],
            _ => &[],
        }
    }

    /// `#[track_caller]` on a method of a trait applies to every implementation of it.
    fn is_tracked_by_trait(&self, def: Def) -> bool {
        let Def::ImplMethod(i, k) = def else {
            return false;
        };
        let t = &self.trait_impls[i];
        let (Some(id), ItemKind::Fn(f)) = (t.trait_id, &t.block.items[k as usize].kind) else {
            return false;
        };
        let decl = &self.traits[id.0 as usize].decl;
        let is_it = |it: &TraitItem| matches!(it, TraitItem::Fn(g) if g.name == f.name);
        let item = decl.items.iter().position(is_it);
        item.is_some_and(|k| has_attr(&decl.item_attrs[k], "track_caller"))
    }

    /// The arguments of an instance by the names of its parameters.
    pub(super) fn subst_env(&mut self, generics: &Generics, args: &[Arg]) -> Res<SubstEnv> {
        let mut env = SubstEnv::default();
        for (p, a) in generics.params.iter().zip(args) {
            let name = String::from(self.tys.name(p.name));
            match (a, p.konst) {
                (Arg::Ty(t), _) => {
                    let id = self.type_id_of(*t)?;
                    env.types.insert(name, id);
                }
                (Arg::Const(Const::Value(v)), Some(t)) => {
                    let id = self.type_id_of(t)?;
                    env.consts.insert(name, (*v, id));
                }
                _ => {}
            }
        }
        Ok(env)
    }

    /// The instance that the passes after the checker name by a template and its arguments.
    pub(crate) fn keyed_instance(
        &mut self,
        key: &MonoFnKey,
        args: &[MonoArg],
        self_ty: Option<TypeId>,
    ) -> Res<FnId> {
        let args: Args = self.args_of(args).into();
        let missing = |s: &Self| Err(s.type_error("the function is not declared", s.tys.error));
        let (def, args) = match key {
            MonoFnKey::Free(g) => (Def::Free(*g), args),
            MonoFnKey::ImplMethod {
                impl_idx,
                method_name,
            } => {
                let items = &self.generic_impls[*impl_idx].block.items;
                match fn_named(items, method_name) {
                    Some(k) => (Def::Inherent(*impl_idx, k), args),
                    None => return missing(self),
                }
            }
            MonoFnKey::TraitMethod {
                impl_idx,
                method_name,
            } => {
                let items = &self.trait_impls[*impl_idx].block.items;
                if let Some(k) = fn_named(items, method_name) {
                    (Def::ImplMethod(*impl_idx, k), args)
                } else {
                    let Some(info) = self.trait_impl(*impl_idx) else {
                        return missing(self);
                    };
                    let Some(tr) = &info.trait_ref else {
                        return missing(self);
                    };
                    let Some(k) = self.trait_item(tr.trait_id, method_name) else {
                        return missing(self);
                    };
                    let own = &args[info.generics.params.len()..];
                    let mut all = self.instance_args(&tr.args, &args)?.to_vec();
                    if let Some(t) = self_ty {
                        all[0] = Arg::Ty(self.ty_of(t));
                    }
                    all.extend_from_slice(own);
                    (Def::Trait(tr.trait_id, k), all.into())
                }
            }
        };
        let def = self.def_id(def);
        self.fn_value(def, &args)
    }

    /// The function to which a pointer to `def` points, unless the function is foreign.
    /// To a function with `#[track_caller]` it seems to be called from its own definition.
    pub(crate) fn fn_value(&mut self, def: DefId, args: &Args) -> Res<FnId> {
        let (params, ret) = self.fn_types(def, args)?;
        let mut place = (FileId(0), Span::DUMMY);
        match self.resolve_def(def, args)? {
            Resolved::Def(d, a) => {
                let is_ctor = matches!(self.def(d), Def::Ctor(..));
                if !is_ctor && self.intrinsic_name(d).is_none() {
                    let id = self.fn_instance(d, &a)?;
                    if !self.is_tracked(id) {
                        return Ok(id);
                    }
                    let declared = self.def(d);
                    if let Some(pf) = self.pending_of(declared) {
                        place = (pf.file, pf.decl.span);
                    }
                }
            }
            Resolved::Builtin(tr, item) => return self.builtin_fn(&tr, item),
            Resolved::Virtual(..) => {}
        }
        let key = (def, Rc::clone(args));
        if let Some(&id) = self.defs.instances.fns.get(&key) {
            return Ok(id);
        }
        let id = self.shim_at(place, "call_item", params, ret, |l, values| {
            l.call_fn(def, args, values, place.1)
        })?;
        self.defs.instances.fns.insert(key, id);
        Ok(id)
    }

    /// A function without source, whose result `make` computes from the parameters.
    pub(super) fn shim(
        &mut self,
        name: &str,
        params: Vec<TypeId>,
        ret: TypeId,
        make: impl FnOnce(&mut Lowerer<'_>, Vec<HirExpr>) -> Res<HirExpr>,
    ) -> Res<FnId> {
        self.shim_at((FileId(0), Span::DUMMY), name, params, ret, make)
    }

    fn shim_at(
        &mut self,
        (file, span): (FileId, Span),
        name: &str,
        params: Vec<TypeId>,
        ret: TypeId,
        make: impl FnOnce(&mut Lowerer<'_>, Vec<HirExpr>) -> Res<HirExpr>,
    ) -> Res<FnId> {
        let id = FnId(self.fn_sigs.len() as u32);
        let mut sig = FnSig::internal(name, alloc::format!("__rs_{name}_{}", id.0));
        (sig.params, sig.ret) = (params.clone(), ret);
        sig.is_inline = true;
        self.fn_sigs.push(sig);
        let mut l = Lowerer::new(self, (file, 0), ret);
        let mut ids = Vec::with_capacity(params.len());
        let mut values = Vec::with_capacity(params.len());
        for (i, ty) in params.into_iter().enumerate() {
            let name = alloc::format!("__p{i}");
            let p = l.frame().locals.param(&name, ty, true, span);
            ids.push(p);
            values.push(local(p, ty, span));
        }
        let tail = make(&mut l, values)?;
        let tail = l.coerce(tail, ret)?;
        let locals = l.frames.pop().map(|f| f.locals).unwrap_or_default();
        let body = HirBlock {
            stmts: Vec::new(),
            ty: tail.ty,
            tail: Some(Box::new(tail)),
            span,
        };
        let f = self.hir_fn(id, ids, locals, body, (file, span));
        self.completed_hir_fns.push(f);
        Ok(id)
    }

    /// The method `item` of a trait that the compiler implements for the type.
    pub(crate) fn builtin_fn(&mut self, tr: &TraitRef, item: u32) -> Res<FnId> {
        let key = (tr.clone(), item);
        if let Some(&id) = self.defs.instances.builtins.get(&key) {
            return Ok(id);
        }
        let (lang, ty, this) = (self.lang(), tr.self_ty(), Some(tr.trait_id));
        let def = self.def_id(Def::Trait(tr.trait_id, item));
        let (params, ret) = self.fn_types(def, &tr.args)?;
        let id = if this == lang.future {
            self.poll_fn(ty)?
        } else if this == lang.fn_ptr {
            self.shim("fn_addr", params, ret, |_, mut values| {
                Ok(cast(values.remove(0), ret))
            })?
        } else if this == lang.clone {
            self.shim("clone_parts", params, ret, |l, mut values| {
                l.clone_parts(values.remove(0), ret)
            })?
        } else {
            return Err(self.type_error("the method has no implementation for the type", ty));
        };
        self.defs.instances.builtins.insert(key, id);
        Ok(id)
    }
}

fn fn_named(items: &[Item], name: &str) -> Option<u32> {
    let is_it = |it: &Item| matches!(&it.kind, ItemKind::Fn(f) if f.name == name);
    items.iter().position(is_it).map(|k| k as u32)
}

impl Lowerer<'_> {
    /// The clone of the value of type `ty` that `source` refers to, part by part.
    fn clone_parts(&mut self, source: HirExpr, ty: TypeId) -> Res<HirExpr> {
        let span = source.span;
        let source = self.hir_step(source, Step::Deref)?;
        let parts = match self.kind(ty) {
            TypeKind::Tuple(t) => t.elems.len(),
            TypeKind::Struct(s) => s.fields.len(),
            _ => return Ok(source),
        };
        let mut values = Vec::with_capacity(parts);
        for i in 0..parts {
            let part = self.hir_step(source.clone(), Step::Field(i as u32))?;
            let ty = part.ty;
            let part = self.addr_of(part, false);
            values.push(self.call_trait(("clone", "Clone", "clone"), &[ty], alloc::vec![part])?);
        }
        let kind = match self.kind(ty) {
            TypeKind::Tuple(_) => HirExprKind::TupleInit(values),
            _ => HirExprKind::StructInit {
                fields: values.into_iter().enumerate().collect(),
            },
        };
        Ok(hir(kind, ty, span))
    }
}
