//! Calls: of functions, of methods through objects, and of callable values.

use core::borrow::Borrow;

use super::super::typeck::body::{CallBy, Value, ValueCall};
use super::super::typeck::defs::*;
use super::super::typeck::instance::{Demands, Entry, Resolved};
use super::super::typeck::select::Answer;
use super::super::typeck::ty::{Arg, TraitRef, TyKind};
use super::vtable::Slot;
use super::*;
use crate::rust::call_kind::Abi;
use crate::rust::span::Origin;

impl Sema {
    /// The parameters and the result of a call of a value of type `ty` as [`Lowerer::call_value`]
    /// does it.
    pub(super) fn callable_types(
        &mut self,
        ty: Ty,
        by: CallBy,
        kind: FnKind,
    ) -> Res<(Vec<TypeId>, TypeId)> {
        match self.tys.kind(ty).clone() {
            TyKind::FnDef(def, args) => self.fn_types(def, &args),
            TyKind::Closure(id, args) => {
                let entry = Entry::of(&self.defs.closures[&id], by, kind);
                self.entry_types(id, &args, entry)
            }
            TyKind::Ref(mutable, t) => self.callable_types(t, by, behind(mutable)),
            TyKind::FnPtr(f) => {
                let params = f.params.iter().map(|&p| self.type_id_of(p));
                Ok((params.collect::<Res<_>>()?, self.type_id_of(f.ret)?))
            }
            TyKind::Dyn(_) => {
                let object = self.type_id_of(ty)?;
                let layout = self.object_layout(object)?;
                for s in &layout.slots {
                    if let Slot::Call(_, params, ret) = s {
                        let params = params.iter().map(|&p| self.type_id_of(p));
                        return Ok((params.collect::<Res<_>>()?, self.type_id_of(*ret)?));
                    }
                }
                Err(self.type_error("the object is not callable", ty))
            }
            TyKind::Adt(_, args) => {
                let id = self.type_id_of(ty)?;
                match args.first().and_then(Arg::ty) {
                    Some(t) if self.box_inner_ty(id).is_some() => self.callable_types(t, by, kind),
                    _ => self.implemented_call(ty),
                }
            }
            _ => Err(self.type_error("the type is not callable", ty)),
        }
    }

    /// The signature of a type that implements a function trait itself.
    fn implemented_call(&mut self, ty: Ty) -> Res<(Vec<TypeId>, TypeId)> {
        let (params, ret) = self.in_instance(|cx| {
            let Answer::Yes(c) = cx.callable(ty, None, 0) else {
                return Err(cx.sema.type_error("the type is not callable", ty));
            };
            cx.solve()?;
            let params: Vec<Ty> = c.params.iter().map(|&p| cx.resolve(p)).collect();
            Ok((params, cx.resolve(c.ret)))
        })?;
        let mut id = |t| {
            let t = self.concrete(t)?;
            self.type_id_of(t)
        };
        let params = params.into_iter().map(&mut id).collect::<Res<_>>()?;
        Ok((params, id(ret)?))
    }

    /// The slot of the vtable that calls the object, and the trait of the object.
    fn call_slot_of(&mut self, object: TypeId) -> Res<(usize, FnKind)> {
        let layout = self.object_layout(object)?;
        let mut slots = layout.slots.iter().enumerate();
        let found = slots.find_map(|(i, s)| match s {
            Slot::Call(kind, ..) => Some((i, *kind)),
            _ => None,
        });
        let ty = self.ty_of(object);
        found.ok_or_else(|| self.type_error("the object is not callable", ty))
    }

    /// The function that calls the object in a box of the type `boxed` through a pointer, and
    /// then drops the box.
    fn box_once(&mut self, boxed: TypeId, params: Vec<TypeId>, ret: TypeId) -> Res<FnId> {
        if let Some(&id) = self.defs.instances.boxes_once.get(&boxed) {
            return Ok(id);
        }
        let mut types = alloc::vec![boxed];
        types.extend(params);
        let id = self.shim("call_box", types, ret, |l, mut values| {
            let by = (CallBy::Trait(Family::Plain), FnKind::FnMut);
            l.call_value(values.remove(0), by, values, ret)
        })?;
        self.defs.instances.boxes_once.insert(boxed, id);
        Ok(id)
    }

    pub(super) fn intrinsic_name(&self, def: DefId) -> Option<String> {
        let name = match self.def(def) {
            Def::Free(g) => &self.generic_fns[g.0 as usize].name,
            Def::Inherent(i, k) => match &self.generic_impls[i].block.items[k as usize].kind {
                ItemKind::Fn(f) => &f.name,
                _ => return None,
            },
            _ => return None,
        };
        super::super::resolve::intrinsic_of(self.attrs_of(self.def(def)), name)
    }
}

/// How a call through a reference accesses the callee.
fn behind(mutable: bool) -> FnKind {
    match mutable {
        true => FnKind::FnMut,
        false => FnKind::Fn,
    }
}

impl Lowerer<'_> {
    /// The arguments of an item for this instance.
    pub(super) fn concrete(&mut self, args: &Args) -> Res<Args> {
        self.sema.instance_args(args, &self.args)
    }

    /// The arguments of a call, coerced to the parameters. A variadic function takes more.
    pub(super) fn arguments(
        &mut self,
        es: &[impl Borrow<Expr>],
        params: &[TypeId],
    ) -> Res<Vec<HirExpr>> {
        let mut values = Vec::with_capacity(es.len());
        for (i, e) in es.iter().map(Borrow::borrow).enumerate() {
            values.push(match params.get(i) {
                Some(&p) => self.expr_to(e, p)?,
                None => self.expr(e)?,
            });
        }
        Ok(values)
    }

    pub(super) fn call(&mut self, e: &Expr, callee: &Expr, args: &[Expr]) -> Res<HirExpr> {
        let types = Rc::clone(&self.types);
        if let Some(Value::Fn(def, given)) = types.values.get(&expr_key(callee)) {
            let given = self.concrete(given)?;
            let (params, _) = self.sema.fn_types(*def, &given)?;
            let values = self.arguments(&types.values_of(callee, args), &params)?;
            return self.call_fn(*def, &given, values, e.span);
        }
        let Some(&ValueCall { derefs, by, kind }) = types.calls.get(&expr_key(callee)) else {
            return self.err(e.span, "the callee was not checked");
        };
        let callee = self.derefs(callee, derefs, kind == FnKind::FnMut)?;
        let callee = self.reached(callee)?;
        let ty = self.sema.ty_of(callee.ty);
        let (params, ret) = self.sema.callable_types(ty, by, kind)?;
        let values = self.arguments(args, &params)?;
        let call = self.call_value(callee, (by, kind), values, ret)?;
        Ok(HirExpr {
            span: e.span,
            ..call
        })
    }

    pub(super) fn method_call(&mut self, e: &Expr, m: &MethodCallExpr) -> Res<HirExpr> {
        let types = Rc::clone(&self.types);
        let Some(c) = types.callees.get(&expr_key(e)) else {
            return self.err(e.span, "the method was not checked");
        };
        let given = self.concrete(&c.args)?;
        let (params, _) = self.sema.fn_types(c.def, &given)?;
        let recv = self.receiver(&m.receiver, c.adjust)?;
        let mut values = alloc::vec![self.coerce(recv, params[0])?];
        values.extend(self.arguments(&m.args, &params[1..])?);
        // The location of the caller is that of the method's name.
        let call = self.call_fn(c.def, &given, values, m.span)?;
        self.sema.method_places.insert(e.span, m.span);
        Ok(HirExpr {
            span: e.span,
            ..call
        })
    }

    /// Calls `def` for concrete arguments with values of the types of its parameters.
    pub(super) fn call_fn(
        &mut self,
        def: DefId,
        args: &Args,
        values: Vec<HirExpr>,
        span: Span,
    ) -> Res<HirExpr> {
        let (params, ret) = self.sema.fn_types(def, args)?;
        let kind = match self.sema.resolve_def(def, args)? {
            Resolved::Virtual(tr, item) => {
                return self.virtual_call(&tr, item, values, params, ret, span);
            }
            Resolved::Builtin(tr, item) => HirExprKind::CallDirect {
                callee: self.sema.builtin_fn(&tr, item)?,
                args: values,
            },
            Resolved::Def(mut d, a) => match self.sema.def(d) {
                Def::Extern(callee) => {
                    let mut args = values;
                    if self.sema.extern_fns[callee.0 as usize].is_tracked {
                        args.push(self.caller_location(span));
                    }
                    HirExprKind::CallExtern { callee, args }
                }
                Def::Ctor(_, variant) => {
                    let fields = values.into_iter().enumerate().collect();
                    return self.aggregate(ret, variant, fields, span);
                }
                _ => {
                    let demands = self.demands(d, span);
                    if demands == Demands::Checked {
                        let checks = self.sema.with_checks(d);
                        // The function with the checks calls the intrinsic itself.
                        if self.checked != Some(checks) {
                            d = checks;
                        }
                    }
                    if let Some(name) = self.sema.intrinsic_name(d) {
                        let row = name.strip_suffix(')').and_then(|n| n.split_once('('));
                        let list = name.strip_prefix('[').and_then(|n| n.strip_suffix(']'));
                        if let Some(list) = list {
                            return self.elements(d, list, &a, values, ret, span);
                        }
                        return match row {
                            Some(row) => self.instruction(d, row, &a, values, ret, span),
                            None if name.contains('{') => {
                                self.assembly(d, &name, &a, values, ret, span)
                            }
                            None => self.intrinsic(&name, &a, values, ret, span),
                        };
                    }
                    let callee = self.sema.instance_with(d, &a, demands)?;
                    let mut args = values;
                    if self.sema.is_tracked(callee) {
                        args.push(self.caller_location(span));
                    }
                    HirExprKind::CallDirect { callee, args }
                }
            },
        };
        Ok(hir(kind, ret, span))
    }

    /// Whether a call of `def` at `span` checks what an unsafe function of the library demands.
    /// The library trusts itself.
    fn demands(&self, def: DefId, span: Span) -> Demands {
        let sema = &*self.sema;
        let is_checked = sema.config.overflow_checks
            && has_attr(sema.attrs_of(sema.def(def)), "badc_checked")
            && (self.checked.is_some() || sema.sources.origin(span) != Origin::Library);
        match is_checked {
            true => Demands::Checked,
            false => Demands::Trusted,
        }
    }

    /// The location that a call at `span` passes to a function with `#[track_caller]`.
    fn caller_location(&mut self, span: Span) -> HirExpr {
        hir(HirExprKind::CallerLocation, self.sema.location_ref(), span)
    }

    /// Calls the method of the `core` trait `(module, trait, method)` for these types.
    pub(super) fn call_trait(
        &mut self,
        path: (&str, &str, &str),
        tys: &[TypeId],
        values: Vec<HirExpr>,
    ) -> Res<HirExpr> {
        let span = values.first().map_or(Span::DUMMY, |v| v.span);
        self.call_trait_at(path, tys, values, span)
    }

    /// [`Self::call_trait`] at the place `span`.
    pub(super) fn call_trait_at(
        &mut self,
        path: (&str, &str, &str),
        tys: &[TypeId],
        values: Vec<HirExpr>,
        span: Span,
    ) -> Res<HirExpr> {
        let def = self.sema.core_method(path).map_err(|e| e.or_at(span))?;
        let args = tys.iter().map(|&t| Arg::Ty(self.sema.ty_of(t))).collect();
        self.call_fn(def, &args, values, span)
    }

    /// The function `def` as a value of the function pointer type `ty`.
    pub(super) fn fn_ref(
        &mut self,
        def: DefId,
        args: &Args,
        ty: TypeId,
        span: Span,
    ) -> Res<HirExpr> {
        let kind = match self.sema.def(def) {
            Def::Extern(id) if !self.sema.extern_fns[id.0 as usize].is_tracked => {
                HirExprKind::ExternFnRef(id)
            }
            _ => HirExprKind::FnRef(self.sema.fn_value(def, args)?),
        };
        Ok(hir(kind, ty, span))
    }

    /// Calls the method of an object, whose pointer is the first of `values`.
    fn virtual_call(
        &mut self,
        tr: &TraitRef,
        item: u32,
        mut values: Vec<HirExpr>,
        params: Vec<TypeId>,
        ret_ty: TypeId,
        span: Span,
    ) -> Res<HirExpr> {
        let object = self.sema.type_id_of(tr.self_ty())?;
        let layout = self.sema.object_layout(object)?;
        let is_it = |s: &Slot| matches!(s, Slot::Method(t, i) if t == tr && *i == item);
        let Some(slot) = layout.slots.iter().position(is_it) else {
            let ty = tr.self_ty();
            return Err(self
                .sema
                .type_error("the object does not have the method", ty));
        };
        let method = &self.sema.traits[tr.trait_id.0 as usize].decl.items[item as usize];
        let abi = match method {
            TraitItem::Fn(f) => f.call.abi,
            _ => Abi::RUST,
        };
        let mut args = values.split_off(1);
        let mut params = params[1..].to_vec();
        if self.sema.is_tracked_method(tr.trait_id, item) {
            args.push(self.caller_location(span));
            params.push(self.sema.location_ref());
        }
        let place = (values.remove(0), slot, abi);
        self.object_call(place, args, params, ret_ty)
    }

    /// Calls the function in the slot of the vtable of `receiver`.
    fn object_call(
        &mut self,
        (receiver, slot, abi): (HirExpr, usize, Abi),
        args: Vec<HirExpr>,
        param_tys: Vec<TypeId>,
        ret_ty: TypeId,
    ) -> Res<HirExpr> {
        let span = receiver.span;
        // The function takes the pointer of the receiver without its vtable.
        let self_param_ty = match (
            self.sema.pin_inner_ty(receiver.ty),
            self.sema.core_pin_gid(),
        ) {
            (Some(_), Some(gid)) => {
                let thin = self.reference(true, TY_UNIT);
                let args = alloc::vec![crate::rust::types::MonoArg::Type(thin)];
                self.sema.adt_instance(gid, args)?
            }
            _ => TY_USIZE,
        };
        let kind = HirExprKind::DynMethodCall(Box::new(HirDynMethodCall {
            abi,
            receiver: Box::new(receiver),
            slot,
            args,
            self_param_ty,
            param_tys,
            ret_ty,
        }));
        Ok(hir(kind, ret_ty, span))
    }

    /// Calls the value `callee` by `by`, which accesses it as the trait of `kind` does.
    pub(super) fn call_value(
        &mut self,
        callee: HirExpr,
        (by, kind): (CallBy, FnKind),
        mut args: Vec<HirExpr>,
        ret: TypeId,
    ) -> Res<HirExpr> {
        let span = callee.span;
        let ty = self.sema.ty_of(callee.ty);
        match self.sema.tys.kind(ty).clone() {
            TyKind::FnDef(def, given) => {
                let writes = callee.may_write();
                let call = self.call_fn(def, &given, args, span)?;
                Ok(match writes {
                    true => block(alloc::vec![stmt(callee)], call),
                    false => call,
                })
            }
            TyKind::FnPtr(_) => {
                let callee = Box::new(callee);
                let kind = HirExprKind::CallIndirect(Box::new(HirCallIndirect { callee, args }));
                Ok(hir(kind, ret, span))
            }
            TyKind::Ref(mutable, _) => {
                let target = self.hir_step(callee, Step::Deref)?;
                self.call_value(target, (by, behind(mutable)), args, ret)
            }
            TyKind::Closure(id, _) => {
                let def = &self.sema.defs.closures[&id];
                let (own, entry) = (def.kind, Entry::of(def, by, kind));
                let f = self.sema.closure_fn(ty, entry)?;
                let callee = match entry == Entry::Once || own == FnKind::FnOnce {
                    true => callee,
                    false => self.addr_of(callee, own == FnKind::FnMut),
                };
                args.insert(0, callee);
                Ok(hir(HirExprKind::CallDirect { callee: f, args }, ret, span))
            }
            TyKind::Dyn(_) => {
                let object = callee.ty;
                let callee = self.addr_of(callee, true);
                self.call_object(callee, object, args, ret)
            }
            _ => match self.sema.box_inner_ty(callee.ty) {
                Some(t)
                    if kind == FnKind::FnOnce
                        && matches!(self.sema.types.get(t), TypeKind::DynTrait(_)) =>
                {
                    // An object that can only be called once consumes its box.
                    let (_, own) = self.sema.call_slot_of(t)?;
                    if own == FnKind::FnOnce {
                        return self.call_object(callee, t, args, ret);
                    }
                    let params = args.iter().map(|a| a.ty).collect();
                    let f = self.sema.box_once(callee.ty, params, ret)?;
                    args.insert(0, callee);
                    Ok(hir(HirExprKind::CallDirect { callee: f, args }, ret, span))
                }
                Some(_) => {
                    let target = self.hir_step(callee, Step::Deref)?;
                    self.call_value(target, (by, kind), args, ret)
                }
                None => {
                    let types: Vec<TypeId> = args.iter().map(|a| a.ty).collect();
                    let tuple = self.sema.types.intern_tuple(types);
                    let tys = [callee.ty, tuple];
                    let args = hir(HirExprKind::TupleInit(args), tuple, span);
                    let callee = match kind {
                        FnKind::FnOnce => callee,
                        _ => self.addr_of(callee, kind == FnKind::FnMut),
                    };
                    let method = ("ops", kind.trait_name(), kind.method());
                    self.call_trait(method, &tys, alloc::vec![callee, args])
                }
            },
        }
    }

    fn call_object(
        &mut self,
        receiver: HirExpr,
        object: TypeId,
        args: Vec<HirExpr>,
        ret: TypeId,
    ) -> Res<HirExpr> {
        let (slot, _) = self.sema.call_slot_of(object)?;
        let params = args.iter().map(|a| a.ty).collect();
        self.object_call((receiver, slot, Abi::RUST), args, params, ret)
    }

    /// The struct, union, or variant with these fields.
    pub(super) fn aggregate(
        &mut self,
        ty: TypeId,
        variant: u32,
        mut fields: Vec<(usize, HirExpr)>,
        span: Span,
    ) -> Res<HirExpr> {
        let kind = match self.with_parts(ty, span)? {
            TypeKind::Struct(_) => HirExprKind::StructInit { fields },
            TypeKind::Enum(_) => HirExprKind::EnumInit(Box::new(HirEnumInit {
                variant_idx: variant as usize,
                fields,
            })),
            TypeKind::Union(_) if fields.len() == 1 => {
                HirExprKind::UnionInit(Box::new(fields.remove(0).1))
            }
            _ => return self.err(span, "the type has no such literal"),
        };
        Ok(hir(kind, ty, span))
    }
}
