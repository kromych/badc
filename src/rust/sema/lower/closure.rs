//! Closures and `async` blocks: the values that hold what they capture, and their functions.

use super::super::FnSig;
use super::super::async_lower::AsyncFutureInfo;
use super::super::generics::MonoArg;
use super::super::resolve::{has_attr, inline_of};
use super::super::typeck::body::Body;
use super::super::typeck::capture::Mode;
use super::super::typeck::defs::ClosureDef;
use super::super::typeck::ty::{Arg, TyKind};
use super::*;

impl Sema {
    fn closure_def(&self, id: u32) -> Res<Rc<ClosureDef>> {
        match self.defs.closures.get(&id) {
            Some(d) => Ok(Rc::clone(d)),
            None => Err(self.type_error("the closure was not checked", self.tys.error)),
        }
    }

    /// The parameters and the result of the closure or `async` block `id`.
    pub(super) fn closure_types(&mut self, id: u32, args: &Args) -> Res<(Vec<TypeId>, TypeId)> {
        let def = self.closure_def(id)?;
        let mut params = Vec::with_capacity(def.params.len());
        for &p in &def.params {
            let ty = self.instance_ty(p, args)?;
            params.push(self.type_id_of(ty)?);
        }
        let ret = self.instance_ty(def.ret, args)?;
        Ok((params, self.type_id_of(ret)?))
    }

    /// Has the function lowered whose body contains the closure `id`.
    fn request_owner(&mut self, id: u32, args: &Args) -> Res<()> {
        let Some(owner) = self.closure_def(id)?.owner else {
            return Ok(());
        };
        if self
            .body_of(self.def(owner))
            .is_some_and(|(_, b)| matches!(b, Body::Value(_)))
        {
            // The closure exists only because its constant was lowered.
            return Ok(());
        }
        let f = self.fn_instance(owner, args)?;
        if let Some(pf) = self.discarded_pending_fns.remove(&f) {
            self.mono_worklist.push_back(pf);
        }
        Ok(())
    }

    fn closure_parts(&self, ty: Ty) -> Res<(u32, Args)> {
        match self.tys.kind(ty) {
            TyKind::Closure(id, args) | TyKind::Coroutine(id, args) => Ok((*id, Rc::clone(args))),
            _ => Err(self.type_error("the type is not a closure", ty)),
        }
    }

    /// The function of a closure. It takes the closure as its kind says, and the arguments.
    pub(super) fn closure_fn(&mut self, ty: Ty) -> Res<FnId> {
        if let Some(&f) = self.defs.instances.closures.get(&ty) {
            return Ok(f);
        }
        let (id, args) = self.closure_parts(ty)?;
        let (own, ret) = self.closure_types(id, &args)?;
        let env = self.type_id_of(ty)?;
        let mut params = alloc::vec![match self.closure_def(id)?.kind {
            FnKind::Fn => self.types.intern_ref(false, env),
            FnKind::FnMut => self.types.intern_ref(true, env),
            FnKind::FnOnce => env,
        }];
        params.extend(own);
        let f = FnId(self.fn_sigs.len() as u32);
        self.fn_sigs.push(FnSig::internal("closure", params, ret));
        self.defs.instances.closures.insert(ty, f);
        self.request_owner(id, &args)?;
        Ok(f)
    }

    /// The function that calls the closure and drops it.
    pub(super) fn closure_once(&mut self, ty: Ty) -> Res<FnId> {
        if let Some(&f) = self.defs.instances.closures_once.get(&ty) {
            return Ok(f);
        }
        let f = self.closure_fn(ty)?;
        let env = self.type_id_of(ty)?;
        let sig = &self.fn_sigs[f.0 as usize];
        let (mut params, ret) = (sig.params.clone(), sig.ret);
        params[0] = env;
        let is_mut = self.closure_def(self.closure_parts(ty)?.0)?.kind == FnKind::FnMut;
        let once = self.shim("call_once", params, ret, |l, mut args| {
            args[0] = l.addr_of(args[0].clone(), is_mut);
            Ok(hir(
                HirExprKind::CallDirect { callee: f, args },
                ret,
                Span::DUMMY,
            ))
        })?;
        self.defs.instances.closures_once.insert(ty, once);
        Ok(once)
    }

    /// The function with the parameters of a closure without captures.
    pub(super) fn closure_pointer(&mut self, ty: Ty) -> Res<FnId> {
        if let Some(&f) = self.defs.instances.closure_pointers.get(&ty) {
            return Ok(f);
        }
        let (id, args) = self.closure_parts(ty)?;
        let kind = self.closure_def(id)?.kind;
        let f = self.closure_fn(ty)?;
        let env = self.type_id_of(ty)?;
        let (params, ret) = self.closure_types(id, &args)?;
        let ptr = self.shim("closure_pointer", params, ret, |l, mut args| {
            let fields = Vec::new();
            let env = hir(HirExprKind::StructInit { fields }, env, Span::DUMMY);
            args.insert(
                0,
                match kind {
                    FnKind::FnOnce => env,
                    _ => l.addr_of(env, kind == FnKind::FnMut),
                },
            );
            Ok(hir(
                HirExprKind::CallDirect { callee: f, args },
                ret,
                Span::DUMMY,
            ))
        })?;
        self.defs.instances.closure_pointers.insert(ty, ptr);
        Ok(ptr)
    }

    /// The function that polls the state of an `async` block. The type gets it, and the
    /// function that drops the state, together with its layout.
    pub(super) fn poll_fn(&mut self, ty: Ty) -> Res<FnId> {
        if let Some(&f) = self.defs.instances.closures.get(&ty) {
            return Ok(f);
        }
        let state = self.type_id_of(ty)?;
        let (id, args) = self.closure_parts(ty)?;
        let output = self.closure_types(id, &args)?.1;
        let (Some(pin), Some(poll), Some(context)) = (
            self.core_pin_gid(),
            self.core_poll_gid(),
            self.core_context_ty(),
        ) else {
            return Err(self.type_error("missing the types of `Future::poll`", self.tys.error));
        };
        let this = self.types.intern_ref(true, state);
        let pinned = self.adt_instance(pin, alloc::vec![MonoArg::Type(this)])?;
        let context = self.types.intern_ref(true, context);
        let ret = self.adt_instance(poll, alloc::vec![MonoArg::Type(output)])?;
        let name = self.types.type_name(state);
        let f = FnId(self.fn_sigs.len() as u32);
        let poll_name = alloc::format!("{name}::poll");
        let params = alloc::vec![pinned, context];
        self.fn_sigs.push(FnSig::internal(&poll_name, params, ret));
        let drop_fn = FnId(self.fn_sigs.len() as u32);
        let drop_name = alloc::format!("{name}::drop");
        self.fn_sigs.push(FnSig {
            self_param: Some((true, true)),
            ..FnSig::internal(&drop_name, alloc::vec![this], TY_UNIT)
        });
        self.defs.instances.closures.insert(ty, f);
        self.defs.instances.closures_once.insert(ty, drop_fn);
        let mut locals = Locals::default();
        let p = locals.param(LocalName::of("self"), this, false, Span::DUMMY);
        let body = HirBlock {
            stmts: Vec::new(),
            tail: None,
            ty: TY_UNIT,
            span: Span::DUMMY,
        };
        let dropped = self.hir_fn(drop_fn, alloc::vec![p], locals.0, body, Span::DUMMY);
        self.completed_hir_fns.push(dropped);
        let info = AsyncFutureInfo {
            output_ty: output,
            origin: Span::DUMMY,
        };
        self.async_futures.insert(state, info);
        for (t, name, f) in [
            (self.core_future_trait_id(), "poll", f),
            (self.drop_trait_id(), "drop", drop_fn),
        ] {
            if let Some(t) = t {
                let key = (state, t, String::from(name));
                self.local_trait_impl_methods.insert(key, f);
            }
        }
        self.needs_drop_cache.insert(state, true);
        // What was found for the type before it had these functions.
        self.type_impls_trait_cache.1.retain(|k, _| k.0 != state);
        let caches = &mut self.type_impls_trait_cache_noargs.1;
        caches.retain(|k, _| k.0 != state);
        self.assoc_type_cache.1.retain(|k, _| k.0 != state);
        self.request_owner(id, &args)?;
        Ok(f)
    }
}

impl Lowerer<'_> {
    /// The type of the closure or `async` block `e`, its id, and its declaration.
    fn nested(&mut self, e: &Expr) -> Res<(Ty, u32, Rc<ClosureDef>)> {
        let types = Rc::clone(&self.types);
        let key = expr_key(e);
        let (Some(&id), Some(&ty)) = (types.nested.get(&key), types.exprs.get(&key)) else {
            return self.err(e.span, "the closure was not checked");
        };
        let ty = self.sema.instance_ty(ty, &self.args)?;
        Ok((ty, id, self.sema.closure_def(id)?))
    }

    /// The captured places or references to them, as the enclosing function reaches them.
    fn captures(&mut self, def: &ClosureDef, span: Span) -> Res<Vec<HirExpr>> {
        let mut out = Vec::with_capacity(def.captures.len());
        for c in def.captures.iter() {
            let mut p = self.variable(c.place.local, span)?;
            for &s in &c.place.steps {
                p = self.step(p, s)?;
            }
            let p = self.reached(p)?;
            out.push(match c.mode {
                Mode::Value => p,
                mode => self.addr_of(p, mode == Mode::Mut),
            });
        }
        Ok(out)
    }

    /// Lets the body of `def` reach what it captures through `fields`.
    fn capture_into(&mut self, def: &ClosureDef, fields: Vec<HirExpr>) -> Res<()> {
        for (c, f) in def.captures.iter().zip(fields) {
            let place = match c.mode {
                Mode::Value => f,
                _ => self.hir_step(f, Step::Deref)?,
            };
            self.frame().outer.push((c.place.clone(), place));
        }
        Ok(())
    }

    pub(super) fn closure(
        &mut self,
        e: &Expr,
        attrs: &[Attr],
        params: &[ClosureParam],
        body: &Expr,
        env_ty: TypeId,
    ) -> Res<HirExpr> {
        let span = e.span;
        let (ty, id, def) = self.nested(e)?;
        let captures = self.captures(&def, span)?;
        let f = self.sema.closure_fn(ty)?;
        let sig = &mut self.sema.fn_sigs[f.0 as usize];
        Rc::make_mut(&mut sig.head).inline = inline_of(attrs);
        let first = sig.params[0];
        if has_attr(attrs, "rustc_inherit_overflow_checks") {
            self.sema.inherit_overflow_fns.insert(f);
        }
        if self.sema.completed_hir_fns.has(f) {
            // The value of a constant is lowered each time that it is evaluated.
        } else if let Some(value) = &self.waiting {
            let closures = &mut self.sema.constants.closures;
            closures.insert(f, Rc::clone(value));
        } else {
            let env = (first, env_ty, &captures[..]);
            let hf = self.closure_body(f, (id, &def), env, params, body, span)?;
            self.sema.completed_hir_fns.push(hf);
        }
        let fields = captures.into_iter().enumerate().collect();
        Ok(hir(HirExprKind::StructInit { fields }, env_ty, span))
    }

    /// The function `f` of a closure that takes its captures as `first`, which is the type
    /// `env_ty` or a reference to it.
    fn closure_body(
        &mut self,
        f: FnId,
        (id, def): (u32, &ClosureDef),
        (first, env_ty, captures): (TypeId, TypeId, &[HirExpr]),
        params: &[ClosureParam],
        body: &Expr,
        span: Span,
    ) -> Res<HirFn> {
        let args = Rc::clone(&self.args);
        let (tys, ret) = self.sema.closure_types(id, &args)?;
        self.frames.push(Frame::new(ret));
        let env = self
            .frame()
            .locals
            .param(LocalName::temp("env"), first, true, span);
        let mut place = local(env, first, span);
        if first != env_ty {
            place = self.hir_step(place, Step::Deref)?;
        }
        let mut fields = Vec::with_capacity(captures.len());
        for i in 0..captures.len() {
            fields.push(self.hir_step(place.clone(), Step::Field(i as u32))?);
        }
        self.capture_into(def, fields)?;
        let pats: Vec<Option<&Pat>> = params.iter().map(|p| Some(&p.pat)).collect();
        let (own, stmts) = self.params(&pats, &tys, span)?;
        let tail = self.expr_to(body, ret)?;
        let body = HirBlock {
            stmts,
            tail: Some(Box::new(tail)),
            ty: ret,
            span,
        };
        let locals = self.frames.pop().map(|f| f.locals).unwrap_or_default();
        let ids = core::iter::once(env).chain(own).collect();
        Ok(self.sema.hir_fn(f, ids, locals.0, body, span))
    }

    pub(super) fn coroutine(&mut self, e: &Expr, a: &AsyncExpr, state: TypeId) -> Res<HirExpr> {
        let span = e.span;
        let (ty, id, def) = self.nested(e)?;
        let captures = self.captures(&def, span)?;
        let f = self.sema.poll_fn(ty)?;
        let args = Rc::clone(&self.args);
        let output = self.sema.closure_types(id, &args)?.1;
        let sig = &self.sema.fn_sigs[f.0 as usize];
        let (params, poll) = (sig.params.clone(), sig.ret);
        let Some((ready, pending, _)) = self.sema.poll_enum_info(poll) else {
            return self.err(span, "malformed `core::task::Poll`");
        };
        let drop_fn = self.sema.defs.instances.closures_once[&ty];
        if self.sema.completed_hir_fns.has(f) {
            return Ok(unresumed(captures, state, span));
        }

        self.frames.push(Frame::new(output));
        let locals = &mut self.frame().locals;
        let this = locals.param(LocalName::temp("self"), params[0], false, span);
        let cx = locals.param(LocalName::temp("context"), params[1], false, span);
        // In the transformed body the captures are variables that live in the state.
        let mut fields = Vec::with_capacity(captures.len());
        for c in &captures {
            let id = self.temp("capture", c.ty, span);
            fields.push(local(id, c.ty, span));
        }
        let capture_locals = (2..).map(LocalId).zip(&captures).map(|(l, c)| (l, c.ty));
        let capture_locals = capture_locals.collect();
        self.capture_into(&def, fields)?;
        let mut body = self.block(&a.body, output)?;
        body.ty = output;
        let locals = self.frames.pop().map(|f| f.locals).unwrap_or_default();
        let ids = alloc::vec![this, cx];
        let mut hf = self.sema.hir_fn(f, ids, locals.0, body, span);
        hf.async_meta = Some(HirAsyncMeta {
            state_ty: state,
            self_local: this,
            cx_local: cx,
            drop_fn,
            capture_locals,
            local_offsets: Vec::new(),
            await_storage_offset: 0,
            await_points: Vec::new(),
            poll_enum_ty: poll,
            ready_variant_idx: ready,
            pending_variant_idx: pending,
            output_ty: output,
            capture_drop_flags: Vec::new(),
            body_drop_flags: Vec::new(),
            unresumed: None,
        });
        self.sema.completed_hir_fns.push(hf);
        Ok(unresumed(captures, state, span))
    }

    /// The method of a `core` trait for the type `ty`, and its result type.
    pub(super) fn trait_fn(&mut self, path: (&str, &str, &str), ty: TypeId) -> Res<(FnId, TypeId)> {
        let def = self.sema.core_method(path)?;
        let args: Args = Rc::new([Arg::Ty(self.sema.ty_of(ty))]);
        let ret = self.sema.fn_types(def, &args)?.1;
        Ok((self.sema.fn_value(def, &args)?, ret))
    }
}

/// A coroutine that has not started: the number of its state, and its captures.
fn unresumed(captures: Vec<HirExpr>, state: TypeId, span: Span) -> HirExpr {
    let number = hir(HirExprKind::IntLit(0), TY_U32, span);
    let fields = core::iter::once(number).chain(captures).enumerate();
    let fields = fields.collect();
    hir(HirExprKind::StructInit { fields }, state, span)
}
