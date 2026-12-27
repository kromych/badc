//! The functions of an instance, and the functions that the compiler makes itself.

use super::super::FnSig;
use super::super::generics::{GenericFnId, GenericTypeId, TraitId};
use super::super::resolve::intrinsic_of;
use super::super::typeck::body::CallBy;
use super::super::typeck::defs::*;
use super::super::typeck::instance::{Demands, FnForm, FnSource, Resolved};
use super::super::typeck::ty::*;
use super::*;
use crate::rust::names;

/// The length to which the names of types are cut in the names of symbols.
const MAX_PREFIX: usize = 160;

impl Sema {
    pub(super) fn core_type(&self, module: &str, name: &str) -> Option<GenericTypeId> {
        match self.core_adt(module, name)? {
            AdtId::Generic(id) => Some(id),
            AdtId::Plain(_) => None,
        }
    }

    /// `core::panic::Location`
    pub(crate) fn location_ty(&mut self) -> Option<TypeId> {
        self.core_plain("panic", "Location")
    }

    /// The type `name` without parameters of the library's module `module`.
    pub(crate) fn core_plain(&mut self, module: &str, name: &str) -> Option<TypeId> {
        let AdtId::Plain(id) = self.core_adt(module, name)? else {
            return None;
        };
        self.demand_parts(id, Span::DUMMY).ok().map(|()| id)
    }

    /// Whether the function has the location of its caller as an additional last parameter.
    pub(crate) fn is_tracked(&self, id: FnId) -> bool {
        self.track_caller_fns.contains(&id)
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
        self.instance_with(def, args, Demands::Trusted)
    }

    pub(super) fn instance_with(&mut self, def: DefId, args: &Args, demands: Demands) -> Res<FnId> {
        let declared = self.def(def);
        let key = Exact((Rc::clone(args), FnForm { def, demands }));
        if let Some(&id) = self.defs.instances.fns.get(&key) {
            return Ok(id);
        }
        for t in args.iter().filter_map(Arg::ty) {
            self.check_nesting(t)?;
        }
        let info = self.def_info(def)?;
        // The layout of the type can depend on a constant that calls the function.
        let self_ty = match info.scope.self_ty {
            Some(t) => {
                let t = self.instance_ty(t, args)?;
                Some(self.name_type(t)?)
            }
            None => None,
        };
        let mut prefix = match self_ty {
            Some(t) => self.types.type_name(t),
            None => self.modules[info.scope.mod_id].path_prefix.clone(),
        };
        while prefix.len() > MAX_PREFIX {
            prefix.pop();
        }
        let Some(decl) = self.fn_decl(declared) else {
            return Err(self.type_error("the item is not a function", self.tys.error));
        };
        let attrs = self.attrs_of(declared);
        let head = self.fn_head(&prefix, decl, attrs)?;
        let is_tracked = has_attr(attrs, "track_caller");
        let inherits_checks = has_attr(attrs, "rustc_inherit_overflow_checks");
        let intrinsic = intrinsic_of(attrs, &head.name);
        let id = FnId(self.fn_sigs.len() as u32);
        if is_tracked || self.is_tracked_by_trait(declared) {
            self.track_caller_fns.insert(id);
        }
        if inherits_checks {
            self.inherit_overflow_fns.insert(id);
        }
        if demands == Demands::Checked {
            // It reports the place of the call.
            self.checked_fns.insert(id);
            self.track_caller_fns.insert(id);
        }
        self.intrinsic_fns.extend(intrinsic.map(|name| (id, name)));
        self.fn_sigs.push(FnSig::new(head, Vec::new(), TY_UNIT));
        // Entered before its types, which can need the function itself.
        self.defs.instances.fns.insert(key, id);
        let sources = &mut self.defs.instances.sources;
        sources.insert(id, FnSource::Item(def, Rc::clone(args)));
        let (mut params, ret) = self.fn_types(def, args)?;
        if self.is_tracked(id) {
            params.push(self.location_ref());
        }
        let sig = &mut self.fn_sigs[id.0 as usize];
        (sig.params, sig.ret) = (params, ret);
        self.request(id);
        Ok(id)
    }

    /// The function that checks the demands of the intrinsic `def` and then does the same, which
    /// `#[badc_checked = ".."]` names, or `def` itself.
    pub(super) fn with_checks(&mut self, def: DefId) -> DefId {
        if let Some(&known) = self.defs.instances.checking.get(&def) {
            return known;
        }
        let declared = self.def(def);
        let mut attrs = self.attrs_of(declared).iter();
        let named = attrs.find(|a| a.path == ["badc_checked"]);
        let named = named.and_then(|a| a.args.text().map(String::from));
        let is_it = |name: &str| Some(&*names::spelled(name)) == named.as_deref();
        let found = match declared {
            Def::Free(g) => {
                let mod_id = self.generic_fns[g.0 as usize].mod_id;
                let mut fns = self.generic_fns.iter();
                let k = fns.position(|f| f.mod_id == mod_id && is_it(&f.name));
                k.map(|k| Def::Free(GenericFnId(k as u32)))
            }
            Def::Inherent(i, _) => {
                let mut items = self.generic_impls[i].block.items.iter();
                let k = items.position(|item| item.kind.name().is_some_and(is_it));
                k.map(|k| Def::Inherent(i, k as u32))
            }
            _ => None,
        };
        let found = found.map_or(def, |found| self.def_id(found));
        self.defs.instances.checking.insert(def, found);
        found
    }

    pub(crate) fn attrs_of(&self, def: Def) -> &[Attr] {
        match def {
            Def::Free(g) => &self.generic_fns[g.0 as usize].attrs,
            Def::Inherent(i, k) => &self.generic_impls[i].block.items[k as usize].attrs,
            Def::ImplItem(i, k) => &self.trait_impls[i].block.items[k as usize].attrs,
            Def::Trait(t, k) => &self.traits[t.0 as usize].decl.item_attrs[k as usize],
            _ => &[],
        }
    }

    /// Whether the declaration of a trait has `#[track_caller]` for the method `item`.
    pub(super) fn is_tracked_method(&self, of: TraitId, item: u32) -> bool {
        let decl = &self.traits[of.0 as usize].decl;
        has_attr(&decl.item_attrs[item as usize], "track_caller")
    }

    /// `#[track_caller]` on a method of a trait applies to every implementation of it.
    fn is_tracked_by_trait(&self, def: Def) -> bool {
        let Def::ImplItem(i, k) = def else {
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

    /// The function to which a pointer to `def` points, unless that is a foreign function itself.
    /// To a function with `#[track_caller]` it seems to be called from its own definition.
    pub(crate) fn fn_value(&mut self, def: DefId, args: &Args) -> Res<FnId> {
        let (params, ret) = self.fn_types(def, args)?;
        let mut span = Span::DUMMY;
        match self.resolve_def(def, args)? {
            Resolved::Def(d, a) => {
                let declared = self.def(d);
                let is_own = !matches!(declared, Def::Ctor(..) | Def::Extern(_));
                if is_own && self.intrinsic_name(d).is_none() {
                    let id = self.fn_instance(d, &a)?;
                    if !self.is_tracked(id) {
                        return Ok(id);
                    }
                }
                if let Some(decl) = self.fn_decl(declared) {
                    span = decl.span;
                }
            }
            Resolved::Builtin(tr, item) => return self.builtin_fn(&tr, item),
            Resolved::Virtual(..) => {}
        }
        let key = Exact((Rc::clone(args), def));
        if let Some(&id) = self.defs.instances.pointers.get(&key) {
            return Ok(id);
        }
        let id = self.shim_at(span, "call_item", params, ret, |l, values| {
            l.call_fn(def, args, values, span)
        })?;
        self.defs.instances.pointers.insert(key, id);
        Ok(id)
    }

    /// The function for the method `item` of the trait `of` in a vtable. It gets the location of
    /// the caller if the trait declares that.
    pub(super) fn slot_value(&mut self, of: TraitId, item: u32, args: &Args) -> Res<FnId> {
        let def = self.def_id(Def::Trait(of, item));
        if !self.is_tracked_method(of, item) {
            return self.fn_value(def, args);
        }
        if let Resolved::Def(d, a) = self.resolve_def(def, args)? {
            return self.fn_instance(d, &a);
        }
        let key = Exact((Rc::clone(args), def));
        if let Some(&id) = self.defs.instances.slots.get(&key) {
            return Ok(id);
        }
        let (mut params, ret) = self.fn_types(def, args)?;
        params.push(self.location_ref());
        let id = self.shim("call_method", params, ret, |l, mut values| {
            // The call passes its own parameter on.
            values.pop();
            l.call_fn(def, args, values, Span::DUMMY)
        })?;
        self.track_caller_fns.insert(id);
        self.defs.instances.slots.insert(key, id);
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
        self.shim_at(Span::DUMMY, name, params, ret, make)
    }

    fn shim_at(
        &mut self,
        span: Span,
        name: &str,
        params: Vec<TypeId>,
        ret: TypeId,
        make: impl FnOnce(&mut Lowerer<'_>, Vec<HirExpr>) -> Res<HirExpr>,
    ) -> Res<FnId> {
        let id = FnId(self.fn_sigs.len() as u32);
        let sig = FnSig::internal(name, params.clone(), ret).inline(Inline::Hint);
        self.fn_sigs.push(sig);
        let mut l = Lowerer::new(self, 0, ret);
        let mut ids = Vec::with_capacity(params.len());
        let mut values = Vec::with_capacity(params.len());
        for ty in params {
            let p = l.frame().locals.param(LocalName::temp("p"), ty, true, span);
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
        let f = self.hir_fn(id, ids, locals.0, body, span);
        self.add_made(f);
        Ok(id)
    }

    /// The method `item` of a trait that the compiler implements for the type.
    pub(crate) fn builtin_fn(&mut self, tr: &TraitRef, item: u32) -> Res<FnId> {
        let key = Exact((tr.clone(), item));
        if let Some(&id) = self.defs.instances.builtins.get(&key) {
            return Ok(id);
        }
        let (lang, ty, this) = (self.lang(), tr.self_ty(), Some(tr.trait_id));
        let def = self.def_id(Def::Trait(tr.trait_id, item));
        let (params, ret) = self.fn_types(def, &tr.args)?;
        let id = if this == lang.future {
            let state = self.type_id_of(ty)?;
            self.future_fns(state)?.poll
        } else if this == lang.fn_ptr {
            self.shim("fn_addr", params, ret, |_, mut values| {
                Ok(cast(values.remove(0), ret))
            })?
        } else if this == lang.clone {
            self.shim("clone_parts", params, ret, |l, mut values| {
                l.clone_parts(values.remove(0), ret)
            })?
        } else if let Some((family, kind)) = lang.fn_trait(tr.trait_id) {
            self.shim("call_with_tuple", params, ret, |l, mut values| {
                let (tuple, callee) = (values.remove(1), values.remove(0));
                let callee = match kind {
                    FnKind::FnOnce => callee,
                    _ => l.hir_step(callee, Step::Deref)?,
                };
                let types = match l.kind(tuple.ty) {
                    TypeKind::Tuple(t) => t.elems.clone(),
                    _ => Vec::new(),
                };
                let args = types.iter().enumerate();
                let args = args.map(|(i, &ty)| super::place::field(tuple.clone(), i, ty));
                let args = args.collect();
                l.call_value(callee, (CallBy::Trait(family), kind), args, ret)
            })?
        } else {
            return Err(self.type_error("the method has no implementation for the type", ty));
        };
        self.defs.instances.builtins.insert(key, id);
        Ok(id)
    }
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
