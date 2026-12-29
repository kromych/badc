//! Closures and `async` blocks: the values that hold what they capture, and their functions.
//! The functions are lowered like all others, when something asks for them.

use super::super::FnSig;
use super::super::async_lower::FutureFns;
use super::super::resolve::inline_of;
use super::super::typeck::body::Nested;
use super::super::typeck::capture::Mode;
use super::super::typeck::defs::ClosureDef;
use super::super::typeck::instance::{Entry, FnSource};
use super::super::typeck::ty::{Arg, TyKind};
use super::*;
use crate::rust::types::MonoArg;

impl Sema {
    pub(in crate::rust::sema) fn closure_def(&self, id: u32) -> Res<Rc<ClosureDef>> {
        match self.defs.closures.get(&id) {
            Some(d) => Ok(Rc::clone(d)),
            None => Err(self.type_error("the closure was not checked", self.tys.error)),
        }
    }

    /// The parameters of the closure or `async` block `id`, and its result or output.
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

    /// The parameters and the result of a call of the closure `id` by `entry`.
    pub(super) fn entry_types(
        &mut self,
        id: u32,
        args: &Args,
        entry: Entry,
    ) -> Res<(Vec<TypeId>, TypeId)> {
        let (params, ret) = self.closure_types(id, args)?;
        let Some(futures) = self.closure_def(id)?.futures else {
            return Ok((params, ret));
        };
        let future = match entry {
            Entry::Once | Entry::Shared => futures.owned,
            _ => futures.lent,
        };
        let future = self.tys.mk(TyKind::Coroutine(future, Rc::clone(args)));
        Ok((params, self.type_id_of(future)?))
    }

    fn closure_parts(&self, ty: Ty) -> Res<(u32, Args)> {
        match self.tys.kind(ty) {
            TyKind::Closure(id, args) | TyKind::Coroutine(id, args) => Ok((*id, Rc::clone(args))),
            _ => Err(self.type_error("the type is not a closure", ty)),
        }
    }

    /// The function `entry` of a closure. It takes the closure and the arguments.
    pub(super) fn closure_fn(&mut self, ty: Ty, entry: Entry) -> Res<FnId> {
        if let Some(&f) = self.defs.instances.closures.get(&Exact((ty, entry))) {
            return Ok(f);
        }
        let (id, args) = self.closure_parts(ty)?;
        let def = self.closure_def(id)?;
        if entry == Entry::Once && def.futures.is_none() {
            return self.closure_once(ty, &def);
        }
        let (own, ret) = self.entry_types(id, &args, entry)?;
        let env = self.type_id_of(ty)?;
        let kind = match entry {
            Entry::Once => FnKind::FnOnce,
            _ => def.kind,
        };
        let mut params = alloc::vec![match kind {
            FnKind::Fn => self.types.intern_ref(false, env),
            FnKind::FnMut => self.types.intern_ref(true, env),
            FnKind::FnOnce => env,
        }];
        params.extend(own);
        let attrs = match &def.source.1 {
            Nested::Closure(c) => &c.attrs[..],
            Nested::Async(_) => &[],
        };
        let sig = FnSig::internal("closure", params, ret).inline(inline_of(attrs));
        let f = self.nested_fn(sig, ty);
        if has_attr(attrs, "rustc_inherit_overflow_checks") {
            self.inherit_overflow_fns.insert(f);
        }
        self.defs.instances.closures.insert(Exact((ty, entry)), f);
        Ok(f)
    }

    /// A function with the body of the closure or the coroutine `ty`.
    fn nested_fn(&mut self, sig: FnSig, ty: Ty) -> FnId {
        let f = FnId(self.fn_sigs.len() as u32);
        self.fn_sigs.push(sig);
        let sources = &mut self.defs.instances.sources;
        sources.insert(f, FnSource::Nested(ty));
        self.request(f);
        f
    }

    /// The function that calls the closure and drops it.
    fn closure_once(&mut self, ty: Ty, def: &ClosureDef) -> Res<FnId> {
        let f = self.closure_fn(ty, Entry::Call)?;
        let env = self.type_id_of(ty)?;
        let sig = &self.fn_sigs[f.0 as usize];
        let (mut params, ret) = (sig.params.clone(), sig.ret);
        params[0] = env;
        let is_mut = def.kind == FnKind::FnMut;
        let once = self.shim("call_once", params, ret, |l, mut args| {
            args[0] = l.addr_of(args[0].clone(), is_mut);
            Ok(hir(
                HirExprKind::CallDirect { callee: f, args },
                ret,
                Span::DUMMY,
            ))
        })?;
        let closures = &mut self.defs.instances.closures;
        closures.insert(Exact((ty, Entry::Once)), once);
        Ok(once)
    }

    /// The function with the parameters of a closure without captures.
    pub(super) fn closure_pointer(&mut self, ty: Ty) -> Res<FnId> {
        if let Some(&f) = self
            .defs
            .instances
            .closures
            .get(&Exact((ty, Entry::Pointer)))
        {
            return Ok(f);
        }
        let (id, args) = self.closure_parts(ty)?;
        let kind = self.closure_def(id)?.kind;
        let f = self.closure_fn(ty, Entry::Call)?;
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
        let closures = &mut self.defs.instances.closures;
        closures.insert(Exact((ty, Entry::Pointer)), ptr);
        Ok(ptr)
    }

    /// The functions of the coroutine with the state `state`. That which drops the state gets
    /// its body with that of the other one.
    pub(crate) fn future_fns(&mut self, state: TypeId) -> Res<FutureFns> {
        if let Some(&fns) = self.future_fns.get(&state) {
            return Ok(fns);
        }
        let ty = self.ty_of(state);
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
        let params = alloc::vec![pinned, context];
        let sig = FnSig::internal(&alloc::format!("{name}::poll"), params, ret);
        let poll = self.nested_fn(sig, ty);
        let drop = FnId(self.fn_sigs.len() as u32);
        let sig = FnSig::internal(&alloc::format!("{name}::drop"), alloc::vec![this], TY_UNIT);
        self.fn_sigs.push(sig);
        let fns = FutureFns { poll, drop };
        self.future_fns.insert(state, fns);
        Ok(fns)
    }

    /// Lowers the body of the closure or the coroutine `ty` for the function `f`.
    pub(crate) fn lower_nested(&mut self, f: FnId, ty: Ty) -> Res<HirFn> {
        let (id, args) = self.closure_parts(ty)?;
        let def = self.closure_def(id)?;
        let types = match def.owner {
            Some(owner) => self.body_types(owner)?,
            None => match self.constants.bodies.get(&id) {
                Some(types) => Rc::clone(types),
                None => return Err(self.type_error("the closure was not checked", ty)),
            },
        };
        let span = self.defs.unnamed[id as usize].span;
        let (mod_id, source) = &def.source;
        let ret = match source {
            Nested::Closure(_) => self.fn_sigs[f.0 as usize].ret,
            Nested::Async(_) => self.closure_types(id, &args)?.1,
        };
        let mut l = Lowerer::new(self, *mod_id, ret);
        (l.types, l.args) = (types, args);
        let of = (ty, &*def);
        match source {
            Nested::Closure(c) => l.closure_body(f, of, c, span),
            Nested::Async(a) => l.poll_body(f, of, a, span),
        }
    }
}

impl Lowerer<'_> {
    /// The value of the closure or `async` block `e`, which holds its captures.
    pub(super) fn nested(&mut self, e: &Expr) -> Res<HirExpr> {
        let types = Rc::clone(&self.types);
        let Some(&ty) = types.exprs.get(&expr_key(e)) else {
            return self.err(e.span, "the closure was not checked");
        };
        let ty = self.sema.instance_ty(ty, &self.args)?;
        self.unnamed_value(ty, e.span)
    }

    /// The value of the closure or coroutine type `ty`, which holds its captures. A coroutine
    /// begins with the number of its state.
    fn unnamed_value(&mut self, ty: Ty, span: Span) -> Res<HirExpr> {
        let (id, _) = self.sema.closure_parts(ty)?;
        let def = self.sema.closure_def(id)?;
        let to = self.sema.type_id_of(ty)?;
        let mut fields = Vec::with_capacity(def.captures.len() + 1);
        if let Nested::Async(_) = def.source.1 {
            let number = self.sema.state_number(id)?;
            fields.push(hir(HirExprKind::IntLit(0), number, span));
        }
        for c in def.captures.iter() {
            let mut p = self.variable(c.place.local, span)?;
            for &s in &c.place.steps {
                p = self.step(p, s)?;
            }
            let p = self.reached(p)?;
            fields.push(match c.mode {
                Mode::Value => p,
                mode => self.addr_of(p, mode == Mode::Mut),
            });
        }
        let fields = fields.into_iter().enumerate().collect();
        Ok(hir(HirExprKind::StructInit { fields }, to, span))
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

    /// The function `f` of the closure `c`. Its first parameter is the closure or a reference to
    /// it.
    fn closure_body(
        &mut self,
        f: FnId,
        (ty, def): (Ty, &ClosureDef),
        c: &ClosureExpr,
        span: Span,
    ) -> Res<HirFn> {
        let sig = &self.sema.fn_sigs[f.0 as usize];
        let (first, tys, ret) = (sig.params[0], sig.params[1..].to_vec(), sig.ret);
        let locals = &mut self.frame().locals;
        let env = locals.param(LocalName::temp("env"), first, true, span);
        let mut place = local(env, first, span);
        if first != self.sema.type_id_of(ty)? {
            place = self.hir_step(place, Step::Deref)?;
        }
        let mut fields = Vec::with_capacity(def.captures.len());
        for i in 0..def.captures.len() {
            fields.push(self.hir_step(place.clone(), Step::Field(i as u32))?);
        }
        self.capture_into(def, fields)?;
        let pats: Vec<Option<&Pat>> = c.params.iter().map(|p| Some(&p.pat)).collect();
        let (own, stmts) = self.params(&pats, &tys, span)?;
        let tail = match def.futures {
            // The body of an async closure is that of the future.
            Some(_) => {
                let future = self.sema.ty_of(ret);
                self.unnamed_value(future, c.body.span)?
            }
            None => self.expr_to(&c.body, ret)?,
        };
        let body = HirBlock {
            stmts,
            tail: Some(Box::new(tail)),
            ty: ret,
            span,
        };
        let ids = core::iter::once(env).chain(own).collect();
        let locals = self.frames.pop().map(|f| f.locals).unwrap_or_default();
        Ok(self.sema.hir_fn(f, ids, locals.0, body, span))
    }

    /// The function `f` that polls the coroutine `ty` with the body `a`. The captures are
    /// variables of it that live in the state.
    fn poll_body(
        &mut self,
        f: FnId,
        (ty, def): (Ty, &ClosureDef),
        a: &AsyncExpr,
        span: Span,
    ) -> Res<HirFn> {
        let state = self.sema.type_id_of(ty)?;
        let drop_fn = self.sema.future_fns(state)?.drop;
        let sig = &self.sema.fn_sigs[f.0 as usize];
        let (params, poll) = (sig.params.clone(), sig.ret);
        let Some((ready, pending, _)) = self.sema.poll_enum_info(poll) else {
            return self.err(span, "malformed `core::task::Poll`");
        };
        let captured = self.sema.struct_fields(state, 0)[1..].iter().map(|f| f.ty);
        let captured: Vec<TypeId> = captured.collect();
        let output = self.frame().ret;
        let locals = &mut self.frame().locals;
        let this = locals.param(LocalName::temp("self"), params[0], false, span);
        let cx = locals.param(LocalName::temp("context"), params[1], false, span);
        let mut capture_locals = Vec::with_capacity(captured.len());
        let mut fields = Vec::with_capacity(captured.len());
        for ty in captured {
            let id = self.temp("capture", ty, span);
            capture_locals.push((id, ty));
            fields.push(local(id, ty, span));
        }
        self.capture_into(def, fields)?;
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
            kept: Vec::new(),
            captured: Vec::new(),
            await_points: Vec::new(),
            poll_enum_ty: poll,
            ready_variant_idx: ready,
            pending_variant_idx: pending,
            output_ty: output,
            unresumed: HirBlock::empty(span),
            guards: Vec::new(),
        });
        Ok(hf)
    }

    /// The method of a `core` trait for the type `ty`, and its result type.
    pub(super) fn trait_fn(&mut self, path: (&str, &str, &str), ty: TypeId) -> Res<(FnId, TypeId)> {
        let def = self.sema.core_method(path)?;
        let args: Args = Rc::new([Arg::Ty(self.sema.ty_of(ty))]);
        let ret = self.sema.fn_types(def, &args)?.1;
        Ok((self.sema.fn_value(def, &args)?, ret))
    }
}
