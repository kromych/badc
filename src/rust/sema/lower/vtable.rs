//! Trait objects: the order of the functions in their vtables, and the vtables.

use super::super::typeck::body::CallBy;
use super::super::typeck::defs::{Def, DefId};
use super::super::typeck::ty::{Arg, Args, DynTy, OwnLifetimes, Pred, Principal, TraitRef, TyKind};
use super::*;
use crate::rust::types::MonoArg;

#[derive(Clone)]
pub(crate) enum Slot {
    /// The method of a trait of the object, whose `Self` is the object.
    Method(TraitRef, u32),
    /// The call operator, with its parameters and its result.
    Call(FnKind, Vec<Ty>, Ty),
}

pub(crate) struct ObjectLayout {
    pub slots: Vec<Slot>,
    /// The supertraits with methods, as objects. Their vtables follow the methods.
    pub supers: Vec<TypeId>,
}

impl Sema {
    pub(crate) fn object_layout(&mut self, object: TypeId) -> Res<Rc<ObjectLayout>> {
        if let Some(l) = self.defs.instances.objects.get(&object) {
            return Ok(Rc::clone(l));
        }
        let ty = self.ty_of(object);
        let TyKind::Dyn(d) = self.tys.kind(ty).clone() else {
            return Err(self.type_error("the type is not a trait object", ty));
        };
        let preds = self.in_instance(|cx| Ok(cx.object_bounds(ty, &d)))?;
        let (mut slots, mut supers) = (Vec::new(), Vec::new());
        // Traits with `fn(&u8)` and with `fn(&'static u8)` are different ones.
        let mut seen: Vec<Exact<TraitRef>> = Vec::new();
        // The others are about the associated types.
        let own = preds.into_iter().filter(|p| p.self_ty(&self.tys) == ty);
        for p in own.collect::<Vec<Pred>>() {
            let t = match p {
                Pred::Trait(t) => t,
                Pred::Fn(f) => {
                    let params = f.params.iter().map(|&p| self.concrete(p));
                    let params = params.collect::<Res<Vec<Ty>>>()?;
                    slots.push(Slot::Call(f.kind, params, self.concrete(f.ret)?));
                    continue;
                }
                Pred::Proj(..) => continue,
            };
            let args = self.concrete_args(&t.args)?;
            let t = TraitRef { args, ..t };
            if seen.contains(&Exact(t.clone())) {
                continue;
            }
            let decl = Rc::clone(&self.traits[t.trait_id.0 as usize].decl);
            for i in 0..decl.items.len() {
                if self.is_dispatchable(t.trait_id, i as u32)? {
                    slots.push(Slot::Method(t.clone(), i as u32));
                }
            }
            if !seen.is_empty() {
                let object = self.tys.mk(TyKind::Dyn(Rc::new(DynTy {
                    principal: Principal::Trait(t.trait_id, t.args[1..].into()),
                    assocs: Vec::new(),
                    autos: Vec::new(),
                    binds: OwnLifetimes::default(),
                })));
                let id = self.type_id_of(object)?;
                if !self.object_layout(id)?.slots.is_empty() {
                    supers.push(id);
                }
            }
            seen.push(Exact(t));
        }
        let layout = Rc::new(ObjectLayout { slots, supers });
        let objects = &mut self.defs.instances.objects;
        objects.insert(object, Rc::clone(&layout));
        Ok(layout)
    }

    /// The vtable of `concrete` as the object type `object`.
    pub(crate) fn vtable_instance(&mut self, concrete: TypeId, object: TypeId) -> Res<VtableId> {
        if let Some(&id) = self.vtable_cache.get(&(concrete, object)) {
            return Ok(id);
        }
        let layout = self.object_layout(object)?;
        let ty = self.ty_of(concrete);
        let mut methods = Vec::with_capacity(layout.slots.len());
        for slot in &layout.slots {
            methods.push(match slot {
                Slot::Method(t, item) => {
                    let mut args = t.args.to_vec();
                    args[0] = Arg::Ty(ty);
                    let args: Args = args.into();
                    let def = self.def_id(Def::Trait(t.trait_id, *item));
                    match self.is_callable(def, &args)? {
                        true => Some(self.slot_value(t.trait_id, *item, &args)?),
                        false => None,
                    }
                }
                Slot::Call(kind, params, ret) => Some(self.call_slot(ty, *kind, params, *ret)?),
            });
        }
        let mut super_vtables = Vec::with_capacity(layout.supers.len());
        for &s in &layout.supers {
            super_vtables.push(Some(self.vtable_instance(concrete, s)?));
        }
        self.demand_parts(concrete, Span::DUMMY)?;
        let id = VtableId(self.vtables.len() as u32);
        self.vtables.push(HirVtable {
            id,
            ty: concrete,
            drop_fn: None,
            methods,
            super_vtables,
        });
        self.vtable_cache.insert((concrete, object), id);
        Ok(id)
    }

    /// Whether the where clause of the method `def` holds for `args`. Otherwise nothing can call
    /// it.
    fn is_callable(&mut self, def: DefId, args: &Args) -> Res<bool> {
        let decl = self.fn_decl(self.def(def));
        if decl.is_none_or(|decl| decl.where_clause.is_empty()) {
            return Ok(true);
        }
        let preds = Rc::clone(&self.def_info(def)?.preds);
        self.can_hold(&preds, args)
    }

    /// The function that calls a value of type `ty` through a pointer to it, or through the
    /// box of a value that the call consumes.
    fn call_slot(&mut self, ty: Ty, kind: FnKind, params: &[Ty], ret: Ty) -> Res<FnId> {
        let consumes = kind == FnKind::FnOnce;
        let key = Exact((ty, consumes));
        if let Some(&id) = self.defs.instances.call_slots.get(&key) {
            return Ok(id);
        }
        let concrete = self.type_id_of(ty)?;
        let first = match (consumes, self.core_box_gid()) {
            (true, Some(gid)) => self.adt_instance(gid, alloc::vec![MonoArg::Type(concrete)])?,
            _ => self.types.intern_ptr(true, concrete),
        };
        let mut types = alloc::vec![first];
        for &p in params {
            types.push(self.type_id_of(p)?);
        }
        let ret = self.type_id_of(ret)?;
        let id = self.shim("call_object", types, ret, |l, mut values| {
            let args = values.split_off(1);
            let callee = l.hir_step(values.remove(0), Step::Deref)?;
            l.call_value(callee, (CallBy::Trait(Family::Plain), kind), args, ret)
        })?;
        let slots = &mut self.defs.instances.call_slots;
        slots.insert(key, id);
        Ok(id)
    }
}
