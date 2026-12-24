//! Trait selection, the normalization of projections, and the obligations of a body.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use hashbrown::HashMap;

use super::super::generics::GenericTypeId;
use super::super::{Sema, TraitId};
use super::defs::*;
use super::infer::{Infer, VarKind, parts};
use super::ty::*;
use crate::rust::ast::FnKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// The nesting of impl bounds beyond which a goal is taken to be undecided.
const MAX_DEPTH: u32 = 48;

/// Stands for `FnOnce` in the projection `<F as FnOnce<Args>>::Output`, which has only `F` as
/// its argument: a type has one signature.
pub(crate) const FN_ONCE: TraitId = TraitId(u32::MAX);

/// The traits with rules of their own.
#[derive(Clone, Default)]
pub(crate) struct Lang {
    pub sized: Option<TraitId>,
    pub copy: Option<TraitId>,
    pub clone: Option<TraitId>,
    pub future: Option<TraitId>,
    pub into_future: Option<TraitId>,
    pub drop: Option<TraitId>,
    auto: Vec<TraitId>,
    boxed: Option<GenericTypeId>,
}

#[derive(Debug, Clone)]
pub(crate) struct Obligation {
    pub pred: Pred,
    pub span: Span,
    pub depth: u32,
    /// The open variables that decide whether another attempt can get further.
    stalled: Vec<u32>,
}

#[derive(Debug, Clone)]
pub(crate) enum Selection {
    /// A bound in scope, a bound of the type itself, or the trait of an object.
    Bound(TraitRef),
    Impl(usize),
    Builtin(Vec<Pred>),
}

pub(crate) enum Answer<T> {
    Yes(T),
    /// More has to be inferred first.
    Maybe,
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Holds {
    No,
    Maybe,
    Yes,
}

pub(crate) enum Projected {
    Ty(Ty),
    /// The projection is a type of its own.
    Rigid,
    Maybe,
    No,
}

#[derive(Debug, Clone)]
pub(crate) struct Callable {
    pub kind: FnKind,
    pub params: Vec<Ty>,
    pub ret: Ty,
}

/// The inference state of one body.
pub(crate) struct Cx<'a> {
    pub sema: &'a mut Sema,
    pub infer: Infer,
    /// The bounds in scope, with those that they imply.
    pub env: Rc<[Pred]>,
    pub pending: Vec<Obligation>,
    pub lang: Lang,
    /// The signatures of the closures and the outputs of the coroutines, by their ids.
    pub closures: HashMap<u32, Callable>,
    pub coroutines: HashMap<u32, Ty>,
    pub span: Span,
    open: Vec<Pred>,
    hit_cycle: bool,
    holds_cache: HashMap<Pred, Holds>,
    bounds_cache: HashMap<Ty, Rc<[Pred]>>,
}

impl Lang {
    fn new(sema: &Sema) -> Self {
        let get = |m: &str, n: &str| sema.core_trait_id(m, n);
        let auto = [
            ("marker", "Send"),
            ("marker", "Sync"),
            ("marker", "Unpin"),
            ("marker", "MetaSized"),
            ("marker", "PointeeSized"),
            ("panic", "UnwindSafe"),
            ("panic", "RefUnwindSafe"),
        ];
        Self {
            sized: get("marker", "Sized"),
            copy: get("marker", "Copy"),
            clone: get("clone", "Clone"),
            future: get("future", "Future"),
            into_future: get("future", "IntoFuture"),
            drop: get("ops", "Drop"),
            auto: auto.iter().filter_map(|(m, n)| get(m, n)).collect(),
            boxed: sema.core_box_gid(),
        }
    }
}

impl<'a> Cx<'a> {
    pub fn new(sema: &'a mut Sema, preds: &[Pred]) -> Self {
        let lang = Lang::new(sema);
        let mut cx = Self {
            sema,
            infer: Infer::default(),
            env: Rc::new([]),
            pending: Vec::new(),
            lang,
            closures: HashMap::new(),
            coroutines: HashMap::new(),
            span: Span::DUMMY,
            open: Vec::new(),
            hit_cycle: false,
            holds_cache: HashMap::new(),
            bounds_cache: HashMap::new(),
        };
        let mut env = preds.to_vec();
        cx.elaborate(&mut env);
        cx.env = env.clone().into();
        for p in &mut env {
            *p = cx.normalize_env_pred(p);
        }
        cx.holds_cache.clear();
        cx.bounds_cache.clear();
        cx.env = env.into();
        cx.pending.clear();
        cx
    }

    fn normalize_env_pred(&mut self, p: &Pred) -> Pred {
        match p {
            Pred::Proj(proj, ty) => {
                let proj = match self.kind(*proj) {
                    TyKind::Proj(t, n, args) => {
                        let args = self.normalize_args(&args);
                        self.sema.tys.mk(TyKind::Proj(t, n, args.into()))
                    }
                    _ => *proj,
                };
                Pred::Proj(proj, self.normalize(*ty))
            }
            _ => self.normalize_pred(p),
        }
    }

    /// Adds the bounds that the supertraits of `preds` imply.
    fn elaborate(&mut self, preds: &mut Vec<Pred>) {
        let mut seen = 0;
        while seen < preds.len() && preds.len() < 1024 {
            let p = preds[seen].clone();
            seen += 1;
            let Pred::Trait(tr) = p else {
                continue;
            };
            let Ok(info) = self.sema.trait_info(tr.trait_id) else {
                continue;
            };
            for sup in info.supers.iter() {
                let sup = sup.subst(&mut self.sema.tys, &tr.args);
                if !preds.contains(&sup) {
                    preds.push(sup);
                }
            }
        }
    }

    pub fn kind(&self, ty: Ty) -> TyKind {
        self.sema.tys.kind(self.shallow(ty)).clone()
    }

    pub fn shallow(&self, ty: Ty) -> Ty {
        self.infer.shallow(&self.sema.tys, ty)
    }

    pub fn resolve(&mut self, ty: Ty) -> Ty {
        self.infer.resolve(&mut self.sema.tys, ty)
    }

    pub fn fresh(&mut self) -> Ty {
        self.infer.fresh(&mut self.sema.tys)
    }

    pub fn var(&mut self, kind: VarKind) -> Ty {
        self.infer.var(&mut self.sema.tys, kind)
    }

    pub fn is_var(&self, ty: Ty) -> bool {
        matches!(
            self.infer.var_kind(&self.sema.tys, ty),
            Some(VarKind::General | VarKind::Diverging)
        )
    }

    /// One variable per parameter.
    pub fn fresh_args(&mut self, g: &Generics) -> Vec<Arg> {
        g.params
            .iter()
            .map(|p| match p.konst {
                Some(_) => Arg::Const(self.infer.fresh_const()),
                None => Arg::Ty(self.fresh()),
            })
            .collect()
    }

    pub fn show(&mut self, ty: Ty) -> String {
        let ty = self.resolve(ty);
        self.sema.show_ty(ty)
    }

    pub fn show_pred(&mut self, p: &Pred) -> String {
        let p = self.infer.resolve_pred(&mut self.sema.tys, p);
        match &p {
            Pred::Trait(t) => {
                let of = self.sema.show_ty(t.self_ty());
                let tr = self.sema.show_trait(t);
                alloc::format!("{of}: {tr}")
            }
            Pred::Proj(p, t) => {
                alloc::format!("{} == {}", self.sema.show_ty(*p), self.sema.show_ty(*t))
            }
            Pred::Fn(f) => {
                let params = self.sema.tys.tuple(f.params.clone());
                let (of, params) = (self.sema.show_ty(f.callee), self.sema.show_ty(params));
                let ret = self.sema.show_ty(f.ret);
                alloc::format!("{of}: {}{params} -> {ret}", f.kind.trait_name())
            }
        }
    }

    pub fn probe<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let s = self.infer.snapshot();
        let pending = core::mem::take(&mut self.pending);
        let r = f(self);
        self.pending = pending;
        self.infer.rollback(s);
        r
    }

    /// Runs `f` and undoes its bindings and obligations when it gives nothing.
    pub fn attempt<R>(&mut self, f: impl FnOnce(&mut Self) -> Option<R>) -> Option<R> {
        let s = self.infer.snapshot();
        let pending = self.pending.len();
        let r = f(self);
        if r.is_none() {
            self.pending.truncate(pending);
            self.infer.rollback(s);
        }
        r
    }

    pub fn unify(&mut self, a: Ty, b: Ty) -> bool {
        self.attempt(|s| s.infer.unify(&mut s.sema.tys, a, b).then_some(()))
            .is_some()
    }

    pub fn require(&mut self, pred: Pred, depth: u32) {
        self.pending.push(Obligation {
            pred,
            span: self.span,
            depth,
            stalled: Vec::new(),
        });
    }

    /// The bounds that the type itself has: those of the associated type that a projection
    /// names, of an `impl Trait` type, or of the trait of an object.
    pub fn bounds_of(&mut self, ty: Ty) -> Rc<[Pred]> {
        let ty = self.resolve(ty);
        if let Some(b) = self.bounds_cache.get(&ty) {
            return Rc::clone(b);
        }
        let mut out = match self.kind(ty) {
            TyKind::Proj(t, _, _) if t == FN_ONCE => Vec::new(),
            TyKind::Proj(t, n, args) => match self.sema.assoc_bounds(t, n) {
                Ok(b) => b
                    .iter()
                    .map(|p| p.subst(&mut self.sema.tys, &args))
                    .collect(),
                Err(_) => Vec::new(),
            },
            TyKind::Opaque(d, i, args) => match self.sema.def_info(d) {
                Ok(info) => {
                    let b = Rc::clone(&info.opaques[i as usize]);
                    b.iter()
                        .map(|p| p.subst(&mut self.sema.tys, &args))
                        .collect()
                }
                Err(_) => Vec::new(),
            },
            TyKind::Dyn(d) => self.object_bounds(ty, &d),
            _ => return Rc::new([]),
        };
        self.elaborate(&mut out);
        let out: Rc<[Pred]> = out.into();
        if !self.sema.tys.has(ty, HAS_VAR) {
            self.bounds_cache.insert(ty, Rc::clone(&out));
        }
        out
    }

    fn object_bounds(&mut self, ty: Ty, d: &DynTy) -> Vec<Pred> {
        let mut out = Vec::new();
        match &d.principal {
            Principal::Trait(trait_id, args) => {
                let mut all = alloc::vec![Arg::Ty(ty)];
                all.extend(args.iter().copied());
                let tr = TraitRef {
                    trait_id: *trait_id,
                    args: all.into(),
                };
                out.push(Pred::Trait(tr));
                self.elaborate(&mut out);
                let traits = out.clone();
                for &(name, bound) in &d.assocs {
                    let declares =
                        |t: TraitId| self.sema.declares_assoc_type(t, self.sema.tys.name(name));
                    let owner = traits.iter().find_map(|p| match p {
                        Pred::Trait(t) if declares(t.trait_id) => Some(t.clone()),
                        _ => None,
                    });
                    if let Some(t) = owner {
                        let proj = TyKind::Proj(t.trait_id, name, t.args);
                        out.push(Pred::Proj(self.sema.tys.mk(proj), bound));
                    }
                }
            }
            Principal::Fn(kind, params, ret) => out.push(
                FnPred {
                    kind: *kind,
                    callee: ty,
                    params: params.clone(),
                    ret: *ret,
                }
                .into_pred(),
            ),
            Principal::None => {}
        }
        out
    }

    /// The bounds in scope and those of `ty` itself.
    fn bounds_for(&mut self, ty: Ty) -> Vec<Pred> {
        let own = self.bounds_of(ty);
        let ty = self.shallow(ty);
        let env = Rc::clone(&self.env);
        let mut out: Vec<Pred> = Vec::new();
        for p in env.iter() {
            let of = p.self_ty(&self.sema.tys);
            if of == ty || self.sema.tys.has(of, HAS_PROJ) || self.sema.tys.has(ty, HAS_VAR) {
                out.push(p.clone());
            }
        }
        out.extend(own.iter().cloned());
        out
    }

    /// Finds what makes `tr` hold. The variables of `tr` are not bound yet.
    pub fn select(&mut self, tr: &TraitRef, depth: u32) -> Answer<Selection> {
        let self_ty = self.shallow(tr.self_ty());
        if self.lang.auto.contains(&tr.trait_id) || self.is_error(self_ty) {
            return Answer::Yes(Selection::Builtin(Vec::new()));
        }
        if self.is_var(self_ty) {
            return Answer::Maybe;
        }
        let mut found: Vec<TraitRef> = Vec::new();
        for p in self.bounds_for(self_ty) {
            if let Pred::Trait(b) = p
                && b.trait_id == tr.trait_id
                && !found.contains(&b)
                && self.probe(|s| s.unify_trait(&b, tr))
            {
                found.push(b);
            }
        }
        match found.len() {
            0 => {}
            1 => return Answer::Yes(Selection::Bound(found.remove(0))),
            _ => {
                let args = self.infer.resolve_args(&mut self.sema.tys, &tr.args);
                if let Some(b) = found.iter().find(|b| b.args[..] == args[..]) {
                    return Answer::Yes(Selection::Bound(b.clone()));
                }
                return match self.sema.tys.args_have(&args, HAS_VAR) {
                    true => Answer::Maybe,
                    false => Answer::Yes(Selection::Bound(found.remove(0))),
                };
            }
        }
        if let Some(nested) = self.builtin_impl(tr, self_ty) {
            return match nested {
                Some(n) => Answer::Yes(Selection::Builtin(n)),
                None => Answer::No,
            };
        }
        let head = self.sema.head_of(self_ty);
        let literal = self.infer.var_kind(&self.sema.tys, self_ty).is_some();
        let mut candidates = self.sema.impls_for(tr.trait_id, head, literal);
        candidates.retain(|&idx| self.probe(|s| s.match_impl(idx, tr).is_some()));
        if candidates.len() > 1 {
            candidates.retain(|&idx| self.probe(|s| s.impl_holds(idx, tr, depth + 1)) != Holds::No);
        }
        if candidates.len() > 1 {
            let default = |s: &Self, i: usize| s.sema.trait_impls[i].block.is_default;
            if candidates.iter().any(|&i| !default(self, i)) {
                candidates.retain(|&i| !default(self, i));
            }
        }
        match candidates[..] {
            [] => match self.structural_impl(tr, self_ty) {
                Some(n) => Answer::Yes(Selection::Builtin(n)),
                None => Answer::No,
            },
            [idx] => Answer::Yes(Selection::Impl(idx)),
            _ if literal || self.args_open(&tr.args) => Answer::Maybe,
            [idx, ..] => Answer::Yes(Selection::Impl(idx)),
        }
    }

    pub fn is_error(&self, ty: Ty) -> bool {
        self.shallow(ty) == self.sema.tys.error
    }

    fn args_open(&mut self, args: &[Arg]) -> bool {
        let args = self.infer.resolve_args(&mut self.sema.tys, args);
        self.sema.tys.args_have(&args, HAS_VAR)
    }

    fn unify_trait(&mut self, a: &TraitRef, b: &TraitRef) -> bool {
        a.trait_id == b.trait_id && self.infer.unify_args(&mut self.sema.tys, &a.args, &b.args)
    }

    /// The arguments with which the header of the impl is `tr`.
    pub fn match_impl(&mut self, idx: usize, tr: &TraitRef) -> Option<Vec<Arg>> {
        let info = self.sema.trait_impl(idx)?;
        let args = self.fresh_args(&info.generics);
        let header = info.trait_ref.as_ref()?;
        let header = self.sema.tys.subst_args(&header.args, &args);
        let header = self.normalize_args(&header);
        self.infer
            .unify_args(&mut self.sema.tys, &header, &tr.args)
            .then_some(args)
    }

    /// The bounds of the impl for `args`.
    fn impl_bounds(&mut self, idx: usize, args: &[Arg]) -> Vec<Pred> {
        let Some(info) = self.sema.trait_impl(idx) else {
            return Vec::new();
        };
        let preds = info.preds.iter();
        let preds: Vec<Pred> = preds.map(|p| p.subst(&mut self.sema.tys, args)).collect();
        preds.iter().map(|p| self.normalize_goal(p)).collect()
    }

    fn impl_holds(&mut self, idx: usize, tr: &TraitRef, depth: u32) -> Holds {
        match self.match_impl(idx, tr) {
            Some(args) => {
                let mut nested = self.impl_bounds(idx, &args);
                nested.extend(self.pending.drain(..).map(|o| o.pred));
                self.all_hold(nested, depth)
            }
            None => Holds::No,
        }
    }

    /// Decides the goals together: what one of them infers can decide another.
    fn all_hold(&mut self, goals: Vec<Pred>, depth: u32) -> Holds {
        let mut open = goals;
        loop {
            let before = open.len();
            let mut rest = Vec::new();
            for g in open {
                match self.step(&g, depth) {
                    Answer::Yes(nested) => match self.all_hold(nested, depth + 1) {
                        Holds::No => return Holds::No,
                        Holds::Maybe => rest.push(g),
                        Holds::Yes => {}
                    },
                    Answer::Maybe => rest.push(g),
                    Answer::No => return Holds::No,
                }
            }
            if rest.is_empty() {
                return Holds::Yes;
            }
            if rest.len() == before {
                return Holds::Maybe;
            }
            open = rest;
        }
    }

    /// Whether `p` can hold. Binds nothing.
    pub fn holds(&mut self, p: &Pred, depth: u32) -> Holds {
        let p = self.infer.resolve_pred(&mut self.sema.tys, p);
        self.probe(|s| s.all_hold(alloc::vec![p], depth))
    }

    /// One step of the proof of `goal` with its nested goals; binds what follows from it.
    fn step(&mut self, goal: &Pred, depth: u32) -> Answer<Vec<Pred>> {
        if depth > MAX_DEPTH {
            return Answer::Maybe;
        }
        let goal = self.infer.resolve_pred(&mut self.sema.tys, goal);
        let closed = match &goal {
            Pred::Trait(t) => !self.sema.tys.args_have(&t.args, HAS_VAR),
            _ => false,
        };
        if closed {
            match self.holds_cache.get(&goal) {
                Some(Holds::Yes) => return Answer::Yes(Vec::new()),
                Some(Holds::No) => return Answer::No,
                _ => {}
            }
            if self.open.contains(&goal) {
                self.hit_cycle = true;
                return Answer::No;
            }
            // The answer for a closed goal does not depend on where it is asked.
            let outer = core::mem::replace(&mut self.hit_cycle, false);
            self.open.push(goal.clone());
            let holds = self.probe(|s| match s.advance(&goal, depth) {
                Answer::Yes(mut nested) => {
                    nested.extend(s.pending.drain(..).map(|o| o.pred));
                    s.all_hold(nested, depth + 1)
                }
                Answer::Maybe => Holds::Maybe,
                Answer::No => Holds::No,
            });
            self.open.pop();
            if holds == Holds::Yes || (holds == Holds::No && !self.hit_cycle) {
                self.holds_cache.insert(goal, holds);
            }
            self.hit_cycle |= outer;
            return match holds {
                Holds::Yes => Answer::Yes(Vec::new()),
                Holds::Maybe => Answer::Maybe,
                Holds::No => Answer::No,
            };
        }
        let before = self.pending.len();
        let mut answer = self.advance(&goal, depth);
        let added = self.pending.split_off(before);
        if let Answer::Yes(nested) = &mut answer {
            nested.extend(added.into_iter().map(|o| o.pred));
        }
        answer
    }

    /// Selects for `goal` and binds its variables.
    fn advance(&mut self, goal: &Pred, depth: u32) -> Answer<Vec<Pred>> {
        match goal {
            Pred::Trait(tr) => match self.select(tr, depth) {
                Answer::Yes(Selection::Bound(b)) => {
                    let b = Pred::Trait(b);
                    let Pred::Trait(b) = self.normalize_pred(&b) else {
                        return Answer::No;
                    };
                    match self.unify_trait(&b, tr) {
                        true => Answer::Yes(Vec::new()),
                        false => Answer::No,
                    }
                }
                Answer::Yes(Selection::Impl(idx)) => match self.match_impl(idx, tr) {
                    Some(args) => Answer::Yes(self.impl_bounds(idx, &args)),
                    None => Answer::No,
                },
                Answer::Yes(Selection::Builtin(nested)) => Answer::Yes(nested),
                Answer::Maybe => Answer::Maybe,
                Answer::No => Answer::No,
            },
            Pred::Proj(p, ty) => match self.project(*p, depth) {
                Projected::Ty(t) => match self.unify(t, *ty) {
                    true => Answer::Yes(Vec::new()),
                    false => Answer::No,
                },
                Projected::Rigid => match self.unify(*p, *ty) {
                    true => Answer::Yes(Vec::new()),
                    false => Answer::No,
                },
                Projected::Maybe => Answer::Maybe,
                Projected::No => Answer::No,
            },
            Pred::Fn(f) => match self.callable(f.callee, Some(&f.params), depth) {
                Answer::Yes(c) => {
                    let tys = &mut self.sema.tys;
                    let ok = c.kind <= f.kind
                        && self.infer.unify_list(tys, &c.params, &f.params)
                        && self.infer.unify(tys, c.ret, f.ret);
                    match ok {
                        true => Answer::Yes(Vec::new()),
                        false => Answer::No,
                    }
                }
                Answer::Maybe => Answer::Maybe,
                Answer::No => Answer::No,
            },
        }
    }

    /// The signature with which a value of type `ty` can be called. `params` chooses among
    /// several bounds.
    pub fn callable(&mut self, ty: Ty, params: Option<&[Ty]>, depth: u32) -> Answer<Callable> {
        if depth > MAX_DEPTH {
            return Answer::Maybe;
        }
        let ty = self.shallow(ty);
        match self.kind(ty) {
            TyKind::Var(_) => Answer::Maybe,
            TyKind::Closure(id) => match self.closures.get(&id) {
                Some(c) => Answer::Yes(c.clone()),
                None => Answer::Maybe,
            },
            TyKind::FnDef(def, args) => {
                let Ok(info) = self.sema.def_info(def) else {
                    return Answer::No;
                };
                let (params, ret) = self.instantiate_sig(&info.sig, &args);
                Answer::Yes(Callable {
                    kind: FnKind::Fn,
                    params,
                    ret,
                })
            }
            TyKind::FnPtr(f) => Answer::Yes(Callable {
                kind: FnKind::Fn,
                params: f.params.clone(),
                ret: f.ret,
            }),
            TyKind::Ref(mutable, inner) => match self.callable(inner, params, depth + 1) {
                Answer::Yes(c) if c.kind == FnKind::Fn => Answer::Yes(c),
                Answer::Yes(c) if mutable && c.kind == FnKind::FnMut => Answer::Yes(c),
                Answer::Maybe => Answer::Maybe,
                _ => Answer::No,
            },
            TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.lang.boxed => {
                match args[0].ty() {
                    Some(inner) => self.callable(inner, params, depth + 1),
                    None => Answer::No,
                }
            }
            _ => {
                let mut first = None;
                for p in self.bounds_for(ty) {
                    let Pred::Fn(f) = p else {
                        continue;
                    };
                    if f.callee != ty && !self.probe(|s| s.unify(f.callee, ty)) {
                        continue;
                    }
                    let fits = params.is_none_or(|ps| {
                        self.probe(|s| s.infer.unify_list(&mut s.sema.tys, &f.params, ps))
                    });
                    if fits {
                        let c = Callable {
                            kind: f.kind,
                            params: f.params,
                            ret: self.normalize(f.ret),
                        };
                        return Answer::Yes(c);
                    }
                    first.get_or_insert(f);
                }
                Answer::No
            }
        }
    }

    pub fn instantiate_sig(&mut self, sig: &Sig, args: &[Arg]) -> (Vec<Ty>, Ty) {
        let list: Vec<Ty> = sig
            .params
            .iter()
            .map(|&p| self.sema.tys.subst(p, args))
            .collect();
        let ret = self.sema.tys.subst(sig.ret, args);
        let list = list.into_iter().map(|p| self.normalize(p)).collect();
        (list, self.normalize(ret))
    }

    /// The rules for traits of which some impls exist only in the language. `Some(None)`: the
    /// trait does not hold.
    fn builtin_impl(&mut self, tr: &TraitRef, ty: Ty) -> Option<Option<Vec<Pred>>> {
        let id = Some(tr.trait_id);
        if id == self.lang.sized {
            let unsized_ty = matches!(
                self.kind(ty),
                TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(_)
            );
            return Some((!unsized_ty).then(Vec::new));
        }
        let decl = Rc::clone(&self.sema.traits[tr.trait_id.0 as usize].decl);
        if decl.is_auto {
            return Some(Some(Vec::new()));
        }
        if decl.is_alias {
            let info = self.sema.trait_info(tr.trait_id).ok()?;
            let supers = info.supers.iter();
            let supers = supers.map(|p| p.subst(&mut self.sema.tys, &tr.args));
            return Some(Some(supers.collect()));
        }
        if id == self.lang.copy {
            let holds = |b: bool| Some(b.then(Vec::new));
            return match self.kind(ty) {
                TyKind::Adt(..) | TyKind::Param(..) | TyKind::Proj(..) | TyKind::Opaque(..) => None,
                TyKind::Ref(mutable, _) => holds(!mutable),
                TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(_) | TyKind::Coroutine(_) => {
                    holds(false)
                }
                TyKind::Array(t, _) => Some(Some(self.each(tr.trait_id, &[t]))),
                TyKind::Tuple(ts) => Some(Some(self.each(tr.trait_id, &ts))),
                _ => holds(true),
            };
        }
        None
    }

    fn each(&mut self, trait_id: TraitId, ts: &[Ty]) -> Vec<Pred> {
        let of = |t: &Ty| {
            Pred::Trait(TraitRef {
                trait_id,
                args: Rc::new([Arg::Ty(*t)]),
            })
        };
        ts.iter().map(of).collect()
    }

    /// The impls for types that no impl can name.
    fn structural_impl(&mut self, tr: &TraitRef, ty: Ty) -> Option<Vec<Pred>> {
        let id = Some(tr.trait_id);
        match self.kind(ty) {
            TyKind::Closure(_) | TyKind::FnDef(..) | TyKind::FnPtr(_) | TyKind::Never
                if id == self.lang.clone =>
            {
                Some(Vec::new())
            }
            TyKind::Tuple(ts) if id == self.lang.clone => Some(self.each(tr.trait_id, &ts)),
            TyKind::Coroutine(_) if id == self.lang.future => Some(Vec::new()),
            // A function item has the impls of its pointer type.
            TyKind::FnDef(..) => {
                let ptr = self.fn_ptr_of(ty)?;
                let mut args = tr.args.to_vec();
                args[0] = Arg::Ty(ptr);
                Some(alloc::vec![Pred::Trait(TraitRef {
                    trait_id: tr.trait_id,
                    args: args.into(),
                })])
            }
            _ => self.known_impl(tr).then(Vec::new),
        }
    }

    /// The function pointer type of a function item.
    pub fn fn_ptr_of(&mut self, ty: Ty) -> Option<Ty> {
        let TyKind::FnDef(def, args) = self.kind(ty) else {
            return None;
        };
        let info = self.sema.def_info(def).ok()?;
        let (params, ret) = self.instantiate_sig(&info.sig, &args);
        Some(self.sema.tys.mk(TyKind::FnPtr(Rc::new(FnPtrTy {
            params,
            ret,
            is_c_abi: info.sig.is_c_abi,
            is_variadic: info.sig.is_variadic,
        }))))
    }

    /// Whether the type table knows of an impl for concrete types.
    fn known_impl(&mut self, tr: &TraitRef) -> bool {
        let args = self.infer.resolve_args(&mut self.sema.tys, &tr.args);
        let open = HAS_VAR | HAS_PARAM | HAS_PROJ | HAS_LOCAL | HAS_ERROR;
        if self.sema.tys.args_have(&args, open) {
            return false;
        }
        let types: Vec<Ty> = args.iter().filter_map(Arg::ty).collect();
        let mut ids = Vec::with_capacity(types.len());
        for t in types {
            match self.sema.type_id_of(t) {
                Ok(id) => ids.push(id),
                Err(_) => return false,
            }
        }
        self.sema
            .type_implements_trait_with_args(ids[0], tr.trait_id, &ids[1..])
    }

    /// What the projection `proj` stands for.
    pub fn project(&mut self, proj: Ty, depth: u32) -> Projected {
        let TyKind::Proj(trait_id, name, args) = self.kind(proj) else {
            return Projected::Ty(proj);
        };
        let Some(self_ty) = args[0].ty() else {
            return Projected::No;
        };
        if self.is_var(self_ty) || depth > MAX_DEPTH {
            return Projected::Maybe;
        }
        if trait_id == FN_ONCE {
            return match self.callable(self_ty, None, depth + 1) {
                Answer::Yes(c) if self.shallow(c.ret) == self.shallow(proj) => Projected::Rigid,
                Answer::Yes(c) => Projected::Ty(c.ret),
                Answer::Maybe => Projected::Maybe,
                Answer::No => Projected::No,
            };
        }
        let mut found: Vec<(Ty, Ty)> = Vec::new();
        for p in self.bounds_for(self_ty) {
            if let Pred::Proj(q, ty) = p
                && matches!(self.sema.tys.kind(q), TyKind::Proj(t, n, _) if (*t, *n) == (trait_id, name))
                && !found.iter().any(|(_, t)| *t == ty)
                && self.probe(|s| s.unify(q, proj))
            {
                found.push((q, ty));
            }
        }
        if let [(q, ty)] = found[..] {
            self.unify(q, proj);
            return Projected::Ty(self.normalize_at(ty, depth + 1));
        }
        if !found.is_empty() {
            return Projected::Maybe;
        }
        let Ok(info) = self.sema.trait_info(trait_id) else {
            return Projected::No;
        };
        let own = info.generics.params.len();
        let tr = TraitRef {
            trait_id,
            args: args[..own].into(),
        };
        match self.select(&tr, depth + 1) {
            Answer::Yes(Selection::Bound(b)) => {
                self.unify_trait(&b, &tr);
                Projected::Rigid
            }
            Answer::Yes(Selection::Impl(idx)) => {
                let Some(mut impl_args) = self.match_impl(idx, &tr) else {
                    return Projected::No;
                };
                let Some(ty) = self.sema.impl_assoc(idx, name) else {
                    return Projected::No;
                };
                for p in self.impl_bounds(idx, &impl_args) {
                    self.require(p, depth + 1);
                }
                impl_args.extend(args[own..].iter().copied());
                let ty = self.sema.tys.subst(ty, &impl_args);
                Projected::Ty(self.normalize_at(ty, depth + 1))
            }
            Answer::Yes(Selection::Builtin(_)) => match self.kind(self_ty) {
                TyKind::Coroutine(id) if Some(trait_id) == self.lang.future => {
                    match self.coroutines.get(&id) {
                        Some(&t) => Projected::Ty(t),
                        None => Projected::Maybe,
                    }
                }
                _ => self.known_projection(&args, trait_id, name),
            },
            Answer::Maybe => Projected::Maybe,
            Answer::No => Projected::No,
        }
    }

    fn known_projection(&mut self, args: &[Arg], trait_id: TraitId, name: Symbol) -> Projected {
        let args = self.infer.resolve_args(&mut self.sema.tys, args);
        let open = HAS_VAR | HAS_PARAM | HAS_PROJ | HAS_LOCAL;
        if self.sema.tys.args_have(&args, open) {
            return Projected::No;
        }
        let Some(Ok(id)) = args[0].ty().map(|t| self.sema.type_id_of(t)) else {
            return Projected::No;
        };
        let name = String::from(self.sema.tys.name(name));
        match self.sema.resolve_assoc_type(id, Some(trait_id), &name) {
            Some(t) => Projected::Ty(self.sema.ty_of(t)),
            None => Projected::No,
        }
    }

    pub fn normalize(&mut self, ty: Ty) -> Ty {
        self.normalize_at(ty, 0)
    }

    /// `ty` with each projection replaced by its type, by a variable for one that is still
    /// open, or by itself if only an instance decides it.
    fn normalize_at(&mut self, ty: Ty, depth: u32) -> Ty {
        if !self.sema.tys.has(ty, HAS_PROJ) {
            return ty;
        }
        let ty = self.normalize_parts(ty, depth);
        if !matches!(self.sema.tys.kind(ty), TyKind::Proj(..)) {
            return ty;
        }
        match self.project(ty, depth) {
            Projected::Ty(t) => t,
            Projected::Rigid => ty,
            Projected::Maybe => {
                let var = self.fresh();
                self.require(Pred::Proj(ty, var), depth);
                var
            }
            Projected::No => ty,
        }
    }

    fn normalize_parts(&mut self, ty: Ty, depth: u32) -> Ty {
        let kind = self.sema.tys.kind(ty).clone();
        let mut map = HashMap::new();
        parts(&kind, &mut |t| {
            map.entry(t).or_insert(t);
        });
        for (from, to) in &mut map {
            *to = self.normalize_at(*from, depth);
        }
        self.sema.tys.fold_parts(ty, &mut Replace(map))
    }

    pub fn normalize_args(&mut self, args: &[Arg]) -> Vec<Arg> {
        args.iter()
            .map(|a| match a {
                Arg::Ty(t) => Arg::Ty(self.normalize(*t)),
                Arg::Const(_) => *a,
            })
            .collect()
    }

    pub fn normalize_pred(&mut self, p: &Pred) -> Pred {
        match p {
            Pred::Trait(t) => Pred::Trait(TraitRef {
                trait_id: t.trait_id,
                args: self.normalize_args(&t.args).into(),
            }),
            Pred::Proj(p, t) => Pred::Proj(self.normalize(*p), self.normalize(*t)),
            Pred::Fn(f) => FnPred {
                kind: f.kind,
                callee: self.normalize(f.callee),
                params: f.params.iter().map(|&p| self.normalize(p)).collect(),
                ret: self.normalize(f.ret),
            }
            .into_pred(),
        }
    }

    /// As [`Self::normalize_pred`], except that a projection to prove keeps its form.
    pub fn normalize_goal(&mut self, p: &Pred) -> Pred {
        self.normalize_env_pred(p)
    }

    /// Adds the bounds of an item for `args` to the obligations.
    pub fn require_all(&mut self, preds: &[Pred], args: &[Arg]) {
        for p in preds {
            let p = p.subst(&mut self.sema.tys, args);
            let p = self.normalize_goal(&p);
            self.require(p, 0);
        }
    }

    /// Works on the obligations until none gets further.
    pub fn solve(&mut self) -> Res<()> {
        for _ in 0..512 {
            let mut progress = false;
            for o in core::mem::take(&mut self.pending) {
                if !o.stalled.is_empty() && !o.stalled.iter().any(|&v| self.infer.is_bound(v)) {
                    self.pending.push(o);
                    continue;
                }
                let before = self.pending.len();
                let answer = match o.depth > MAX_DEPTH {
                    true => Answer::No,
                    false => self.advance(&o.pred, o.depth),
                };
                match answer {
                    Answer::Yes(nested) => {
                        progress = true;
                        for n in &mut self.pending[before..] {
                            n.depth = n.depth.max(o.depth + 1);
                            n.span = o.span;
                        }
                        self.pending
                            .extend(nested.into_iter().map(|pred| Obligation {
                                pred,
                                span: o.span,
                                depth: o.depth + 1,
                                stalled: Vec::new(),
                            }));
                    }
                    Answer::Maybe => {
                        self.pending.truncate(before);
                        let stalled = self.stalled_on(&o.pred);
                        self.pending.push(Obligation { stalled, ..o });
                    }
                    Answer::No => {
                        let goal = self.show_pred(&o.pred);
                        let msg = alloc::format!("the bound `{goal}` is not satisfied");
                        return Err(RustError::new(Phase::Sema, o.span, msg));
                    }
                }
            }
            if !progress {
                return Ok(());
            }
        }
        let msg = "overflow evaluating the bounds of the body";
        Err(RustError::new(Phase::Sema, self.span, msg))
    }

    fn stalled_on(&mut self, p: &Pred) -> Vec<u32> {
        let p = self.infer.resolve_pred(&mut self.sema.tys, p);
        let mut out = Vec::new();
        let tys = &self.sema.tys;
        let mut add = |t: Ty| self.infer.open_vars(tys, t, &mut out);
        match &p {
            Pred::Trait(t) => t.args.iter().filter_map(Arg::ty).for_each(&mut add),
            Pred::Proj(p, _) => add(*p),
            Pred::Fn(f) => add(f.callee),
        }
        out
    }
}

struct Replace(HashMap<Ty, Ty>);

impl Folder for Replace {
    fn ty(&mut self, _: &mut TyTable, _: Ty) -> Option<Ty> {
        None
    }
    fn flags(&self) -> u8 {
        u8::MAX
    }
    fn memo(&mut self) -> &mut HashMap<Ty, Ty> {
        &mut self.0
    }
}

impl Sema {
    fn show_trait(&self, t: &TraitRef) -> String {
        let name = &self.traits[t.trait_id.0 as usize].decl.name;
        let args: Vec<String> = t.args[1..]
            .iter()
            .filter_map(Arg::ty)
            .map(|t| self.show_ty(t))
            .collect();
        match args.is_empty() {
            true => name.clone(),
            false => alloc::format!("{name}<{}>", args.join(", ")),
        }
    }
}
