//! Trait selection, the normalization of projections, and the obligations of a body.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::scope::ValueName;
use super::super::{CrateInfo, Sema, TraitId};
use super::body::RevealOpaque;
use super::defs::*;
use super::infer::{Hidden, Infer, OpenVar, Snapshot, VarKind, all_parts, is_instance, parts};
use super::opaque::Defining;
use super::ty::*;
use crate::rust::ast::{AdtBody, Family, FnKind, GenericParam, TraitDecl};
use crate::rust::call_kind::CallKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::limit::RecursionLimit;
use crate::rust::span::{self, Span};
use crate::rust::types::{BoundLifetimes, IntKind};

/// Stand for the traits in `<F as AsyncFnMut<Args>>::CallRefFuture` and
/// `<F as AsyncFnOnce<Args>>::CallOnceFuture`.
pub(crate) const ASYNC_FN_MUT: TraitId = TraitId(u32::MAX);
pub(crate) const ASYNC_FN_ONCE: TraitId = TraitId(u32::MAX - 1);

/// Whether projections of the trait are the futures that calls give.
pub(super) fn is_async_call(trait_id: TraitId) -> bool {
    matches!(trait_id, ASYNC_FN_MUT | ASYNC_FN_ONCE)
}

/// The traits with rules of their own.
#[derive(Clone)]
pub(crate) struct Lang {
    pub sized: Option<TraitId>,
    pub copy: Option<TraitId>,
    pub clone: Option<TraitId>,
    pub trivial_clone: Option<TraitId>,
    pub future: Option<TraitId>,
    pub into_iterator: Option<TraitId>,
    pub deref: Option<TraitId>,
    pub deref_pure: Option<TraitId>,
    pub receiver: Option<TraitId>,
    pub drop: Option<TraitId>,
    pub unsize: Option<TraitId>,
    pub coerce_unsized: Option<TraitId>,
    pub fn_ptr: Option<TraitId>,
    unpin: Option<TraitId>,
    /// Holds for the types whose values do not change behind a shared reference.
    pub freeze: Option<TraitId>,
    pub sync: Option<TraitId>,
    pub phantom_data: Option<AdtId>,
    pub pin: Option<AdtId>,
    pub manually_drop: Option<AdtId>,
    pub unsafe_cell: Option<AdtId>,
    pub maybe_uninit: Option<AdtId>,
    /// The type of the values of a scalar in a range, with the range as arguments.
    pub ranged: Option<AdtId>,
    pub discriminant_kind: Option<TraitId>,
    pub pointee: Option<TraitId>,
    /// The metadata of pointers to objects.
    pub dyn_metadata: Option<AdtId>,
    /// `Fn`, `FnMut`, and `FnOnce`.
    callable: [(FnKind, Option<TraitId>); 3],
    /// Those for async calls.
    async_callable: [(FnKind, Option<TraitId>); 3],
    /// The traits that hold for every type.
    pub always: Vec<TraitId>,
    pub boxed: Option<GenericTypeId>,
    /// The global allocator.
    global: Option<AdtId>,
    /// The function that needs two types of one size.
    pub transmute: Option<Def>,
}

#[derive(Debug, Clone)]
pub(crate) struct Obligation {
    pub pred: Pred,
    pub span: Span,
    pub depth: u32,
    /// The open variables that decide whether another attempt can get further.
    stalled: Vec<OpenVar>,
    above: Option<Rc<Above>>,
}

/// Whether an impl for `fn(&u8)` counts for the type `fn(&'static u8)`, which is equal to the
/// other one without lifetimes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Binders {
    /// It does. The borrow check finds out that it is not for the type.
    Erased,
    /// It does not. The question is which one of several impls a type has.
    Compared,
}

/// A canonical trait goal whose answer is for exactly these types.
pub(super) type Goal = Exact<(TraitRef, Binders)>;

/// The goals that led to an obligation, the nearest first, each in the form that it had when the
/// work on it began.
#[derive(Debug)]
struct Above {
    form: Pred,
    above: Option<Rc<Above>>,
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

impl<T> Answer<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Answer<U> {
        match self {
            Answer::Yes(t) => Answer::Yes(f(t)),
            Answer::Maybe => Answer::Maybe,
            Answer::No => Answer::No,
        }
    }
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

/// How a value is called.
#[derive(Debug, Clone)]
pub(crate) struct Callable {
    pub kind: FnKind,
    pub params: Vec<Ty>,
    pub ret: Ty,
}

/// How a value is called by the `AsyncFn` traits.
#[derive(Debug, Clone)]
pub(crate) struct AsyncCallable {
    pub kind: FnKind,
    pub params: Vec<Ty>,
    pub output: Ty,
    /// The future of a call by reference, which can borrow from the callee.
    pub lent: Ty,
    /// The future of a call by value.
    pub owned: Ty,
}

/// The types of a closure or a coroutine.
#[derive(Debug, Clone)]
pub(crate) struct ClosureSig {
    pub params: Vec<Ty>,
    /// The result, or the output of the future that is one or that a call gives.
    pub ret: Ty,
    pub futures: Option<Futures>,
    /// What a pointer to the closure binds.
    pub binds: OwnLifetimes,
}

/// What the body knows of the `impl Trait` types that it defines, with the answers that can
/// depend on it.
pub(super) struct Defined {
    hidden: Hidden,
    holds: HashMap<Goal, Holds>,
    projections: HashMap<Exact<Ty>, Ty>,
}

/// The state to which `Cx::undo` returns.
pub(super) struct Mark {
    infer: Snapshot,
    pending: Vec<Obligation>,
    waiting: usize,
    sized: usize,
    pointers: usize,
}

/// The inference state of one body.
pub(crate) struct Cx<'a> {
    pub sema: &'a mut Sema,
    pub infer: Infer,
    /// The bounds in scope, with those that they imply.
    pub env: Rc<[Pred]>,
    /// The bounds without parameters that are not in `env`, as impls fulfill them.
    told: Vec<TraitRef>,
    pub pending: Vec<Obligation>,
    /// Obligations that depend on what a closure of the body captures.
    pub waiting: Vec<Obligation>,
    /// The types that have to be `Sized`, and the places that demand it. That guides no
    /// inference, so it is checked when the types are known.
    pub sized: Vec<(Ty, Span)>,
    /// The closures that become function pointers, and where. They must not capture anything.
    pub pointers: Vec<(u32, Span)>,
    /// The places of the operators `?`, each with what messages call the body that it leaves.
    pub questions: Vec<(Span, &'static str)>,
    pub lang: Rc<Lang>,
    /// The crate whose code is checked. Only the impls of its dependencies count there; for a
    /// type of an instance, all do.
    pub krate: Option<Rc<CrateInfo>>,
    /// The item whose body is checked, and its scope: the bounds there can have lifetimes.
    pub item: Option<(DefId, Rc<Scope>)>,
    /// The crate whose impls are compared with others. An impl that another crate can still add
    /// counts as one that there can be.
    pub coherence_of: Option<usize>,
    pub(super) binders: Binders,
    /// Whether `impl Trait` types are replaced by what they stand for.
    pub reveals: bool,
    pub defining: Vec<Defining>,
    /// The signatures of the closures and coroutines of the body, by their ids. Which traits a
    /// closure implements is not known before the end of the body.
    pub closures: HashMap<u32, ClosureSig>,
    pub span: Span,
    /// The canonical trait goals whose evaluation has started, outermost first.
    open: Vec<Goal>,
    /// The outermost of them that an answer so far depends on.
    pub(super) reached: usize,
    /// Goals for auto traits that hold if goals in `open` do, in the order in which that was
    /// found, each with the number of the outermost one that it needs.
    assumed: Vec<(Goal, usize)>,
    /// The associated types at the end of structs whose types are looked for.
    pub(super) open_tails: Vec<Ty>,
    /// The places of the goals in `assumed`.
    assumed_at: HashMap<Goal, usize>,
    /// The bounds whose arguments are being normalized.
    normalizing: Vec<TraitRef>,
    /// The types for which it is being found out where the lifetimes are that they bind.
    pub(super) placing: Vec<Ty>,
    pub(super) holds_cache: HashMap<Goal, Holds>,
    /// The types of projections that do not depend on the context.
    projections: HashMap<Exact<Ty>, Ty>,
    bounds_cache: HashMap<Exact<Ty>, Rc<[Pred]>>,
    /// Whether object types can have these traits.
    fitting: HashMap<Exact<TraitRef>, Holds>,
    /// The error for something that nests deeper than the crate allows. No answer counts then.
    overflow: Option<RustError>,
    /// The errors of the body so far, if its check goes on after them.
    pub errors: Option<Vec<RustError>>,
    /// The number of trials around the present work, for which a goal that does not hold is an
    /// answer and no error.
    trials: u32,
    /// How deep types are normalized: what a step of a proof normalizes is deeper than the step.
    depth: u32,
}

/// The number of errors after which the check of a body ends.
const MAX_ERRORS: usize = 50;

impl Lang {
    fn new(sema: &Sema) -> Self {
        let get = |m: &str, n: &str| sema.core_trait_id(m, n);
        let pointee = get("ptr", "Pointee");
        let always = [
            get("marker", "MetaSized"),
            get("marker", "PointeeSized"),
            pointee,
        ];
        Self {
            sized: get("marker", "Sized"),
            copy: get("marker", "Copy"),
            clone: get("clone", "Clone"),
            trivial_clone: get("clone", "TrivialClone"),
            future: get("future", "Future"),
            into_iterator: get("iter", "IntoIterator"),
            deref: get("ops", "Deref"),
            deref_pure: get("ops", "DerefPure"),
            receiver: get("ops", "LegacyReceiver"),
            drop: get("ops", "Drop"),
            unsize: get("marker", "Unsize"),
            coerce_unsized: get("ops", "CoerceUnsized"),
            fn_ptr: get("ops", "FnPtr"),
            unpin: get("marker", "Unpin"),
            freeze: get("marker", "Freeze"),
            sync: get("marker", "Sync"),
            phantom_data: sema.core_adt("marker", "PhantomData"),
            pin: sema.core_adt("pin", "Pin"),
            manually_drop: sema.core_adt("mem", "ManuallyDrop"),
            unsafe_cell: sema.core_adt("cell", "UnsafeCell"),
            maybe_uninit: sema.core_adt("mem", "MaybeUninit"),
            ranged: sema.core_adt("$pattern", "Ranged"),
            discriminant_kind: get("marker", "DiscriminantKind"),
            pointee,
            dyn_metadata: sema.core_adt("ptr", "DynMetadata"),
            callable: FnKind::ALL.map(|k| (k, get("ops", k.trait_name()))),
            async_callable: FnKind::ALL.map(|k| (k, get("ops", Family::Async.trait_name(k)))),
            always: always.into_iter().flatten().collect(),
            boxed: sema.core_box_gid(),
            global: sema.core_adt("alloc", "Global"),
            transmute: match sema.library_name("mem", "transmute") {
                Some(ValueName::Fn(def)) => Some(def),
                _ => None,
            },
        }
    }
}

impl Lang {
    /// The trait of what can be called once.
    pub fn fn_once(&self) -> Option<TraitId> {
        let [.., (_, once)] = self.callable;
        once
    }

    /// Which of the function traits `trait_id` is.
    pub fn fn_trait(&self, trait_id: TraitId) -> Option<(Family, FnKind)> {
        let families = [
            (Family::Plain, &self.callable),
            (Family::Async, &self.async_callable),
        ];
        families.into_iter().find_map(|(family, traits)| {
            let found = traits.iter().find(|(_, id)| *id == Some(trait_id));
            found.map(|(kind, _)| (family, *kind))
        })
    }
}

impl<'a> Cx<'a> {
    pub fn new(sema: &'a mut Sema, preds: &[Pred]) -> Self {
        let lang = sema.lang();
        let mut cx = Self {
            sema,
            infer: Infer::default(),
            env: Rc::new([]),
            told: Vec::new(),
            pending: Vec::new(),
            waiting: Vec::new(),
            sized: Vec::new(),
            pointers: Vec::new(),
            questions: Vec::new(),
            lang,
            krate: None,
            item: None,
            coherence_of: None,
            binders: Binders::Erased,
            reveals: false,
            defining: Vec::new(),
            closures: HashMap::default(),
            span: Span::DUMMY,
            open: Vec::new(),
            reached: usize::MAX,
            assumed: Vec::new(),
            open_tails: Vec::new(),
            assumed_at: HashMap::default(),
            normalizing: Vec::new(),
            placing: Vec::new(),
            holds_cache: HashMap::default(),
            projections: HashMap::default(),
            bounds_cache: HashMap::default(),
            fitting: HashMap::default(),
            overflow: None,
            errors: None,
            trials: 0,
            depth: 0,
        };
        let mut env = preds.to_vec();
        if !cx.sema.defs.global_bounds.is_empty() {
            // An impl that fulfills such a bound says more than the bound.
            env.retain(|p| match p {
                Pred::Trait(t) if cx.sema.defs.global_bounds.contains(t) => {
                    let normal = cx.normalize_goal(p);
                    let is_told = cx.holds(&normal, 0) == Holds::Yes;
                    if let (Pred::Trait(t), true) = (normal, is_told) {
                        cx.told.push(t);
                    }
                    !is_told
                }
                _ => true,
            });
        }
        let mut written = env.len();
        cx.elaborate(&mut env);
        // The same goes for the supertraits of a bound.
        env.retain(|p| {
            let is_written = written > 0;
            written = written.saturating_sub(1);
            is_written || !cx.leaves_to_impl(p)
        });
        cx.set_env(env.clone());
        let mut open = Vec::new();
        for (i, p) in env.iter_mut().enumerate() {
            match cx.normal_form(p) {
                Some(normal) => *p = normal,
                None => open.push(i),
            }
        }
        if !open.is_empty() {
            cx.set_env(env.clone());
        }
        // The normal forms of the others can fulfill the bounds of the impls that these need.
        for i in open {
            if let Some(normal) = cx.normal_form(&env[i]) {
                env[i] = normal;
            }
        }
        // And for `I::Item: Copy` where `I::Item` is `u8`.
        cx.set_env(Vec::new());
        env.retain(|p| !cx.leaves_to_impl(p));
        cx.set_env(env);
        cx.pending.clear();
        cx.sized.clear();
        cx
    }

    fn set_env(&mut self, env: Vec<Pred>) {
        self.holds_cache.clear();
        self.projections.clear();
        self.bounds_cache.clear();
        self.fitting.clear();
        self.env = env.into();
    }

    /// The normal form of a bound of the item, if the impls that it needs apply without this form.
    fn normal_form(&mut self, p: &Pred) -> Option<Pred> {
        self.pending.clear();
        let normal = self.normalize_env_pred(p);
        let goals: Vec<Pred> = self.pending.drain(..).map(|o| o.pred).collect();
        if goals.is_empty() || self.all_hold(goals, 0) != Holds::No {
            // An impl gives types with the variables for its parameters.
            return Some(self.infer.resolve_pred(&mut self.sema.tys, &normal));
        }
        // Another bound can have the same projection.
        self.infer = Infer::default();
        self.projections.clear();
        None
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
    pub(super) fn elaborate(&mut self, preds: &mut Vec<Pred>) {
        let mut seen = 0;
        while seen < preds.len() && preds.len() < 1024 {
            let p = preds[seen].clone();
            seen += 1;
            let Pred::Trait(tr) = p else {
                continue;
            };
            if Some(tr.trait_id) == self.lang.sized {
                // Its supertraits hold for every type.
                continue;
            }
            let Ok(info) = self.sema.trait_info(tr.trait_id) else {
                continue;
            };
            for sup in info.supers.iter() {
                let sup = sup.subst(&mut self.sema.tys, &tr.args);
                // Two can differ in the lifetimes that a type binds.
                if !preds.iter().any(|p| *p == sup && p.has_forms_of(&sup)) {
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

    /// Whether an impl fulfills the bound, which is about types without parameters and lifetimes.
    /// It is one of `told` then.
    fn leaves_to_impl(&mut self, p: &Pred) -> bool {
        let Pred::Trait(tr) = p else {
            return false;
        };
        let is_plain = |s: &mut Self, ty: Ty| {
            let places = s.sema.places(ty);
            places.is_ok_and(|shape| shape.positions.is_empty())
        };
        let mut types = tr.args.iter().filter_map(Arg::ty);
        let is_told = !p.has(&self.sema.tys, HAS_PARAM | HAS_PROJ | HAS_VAR | HAS_OPAQUE)
            && types.all(|ty| is_plain(self, ty))
            && self.holds(p, 0) == Holds::Yes;
        if is_told {
            self.told.push(tr.clone());
        }
        is_told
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
            .map(|p| match (p.kind, self.lang.global) {
                (ParamKind::Const(_), _) => Arg::Const(self.infer.fresh_const()),
                (ParamKind::Allocator, Some(id)) => Arg::Ty(self.sema.tys.adt(id, Vec::new())),
                _ => Arg::Ty(self.fresh()),
            })
            .collect()
    }

    pub fn show(&mut self, ty: Ty) -> String {
        let ty = self.resolve(ty);
        let (sema, infer) = (&*self.sema, &self.infer);
        sema.tys.show(ty, &|n| match n {
            Name::Var(i) => String::from(infer.kind_name(i)),
            n => sema.name_of(n),
        })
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
                alloc::format!("{of}: {}{params} -> {ret}", f.family.trait_name(f.kind))
            }
        }
    }

    pub fn probe<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let mark = self.mark();
        let r = f(self);
        self.undo(mark);
        r
    }

    /// Starts something that `undo` takes back. It does not see the obligations so far.
    pub(super) fn mark(&mut self) -> Mark {
        self.trials += 1;
        Mark {
            infer: self.infer.snapshot(),
            pending: core::mem::take(&mut self.pending),
            waiting: self.waiting.len(),
            sized: self.sized.len(),
            pointers: self.pointers.len(),
        }
    }

    pub(super) fn undo(&mut self, mark: Mark) {
        self.trials -= 1;
        self.pending = mark.pending;
        self.waiting.truncate(mark.waiting);
        self.sized.truncate(mark.sized);
        self.pointers.truncate(mark.pointers);
        self.infer.rollback(mark.infer);
    }

    /// Runs `f` and undoes its bindings and obligations when it gives nothing.
    pub fn attempt<R>(&mut self, f: impl FnOnce(&mut Self) -> Option<R>) -> Option<R> {
        let s = self.infer.snapshot();
        let (pending, sized) = (self.pending.len(), self.sized.len());
        self.trials += 1;
        let r = f(self);
        self.trials -= 1;
        if r.is_none() {
            self.pending.truncate(pending);
            self.sized.truncate(sized);
            self.infer.rollback(s);
        }
        r
    }

    /// Makes the `impl Trait` types that the body defines types of their own, of which no more is
    /// known than their bounds, until `define` gets the result.
    pub(super) fn keep_opaque(&mut self) -> Option<Defined> {
        // The answers so far can come from what is behind them.
        Some(Defined {
            hidden: self.infer.hidden.take()?,
            holds: core::mem::take(&mut self.holds_cache),
            projections: core::mem::take(&mut self.projections),
        })
    }

    pub(super) fn define(&mut self, defined: Defined) {
        self.infer.hidden = Some(defined.hidden);
        self.holds_cache = defined.holds;
        self.projections = defined.projections;
    }

    pub fn unify(&mut self, a: Ty, b: Ty) -> bool {
        self.attempt(|s| s.infer.unify(&mut s.sema.tys, a, b).then_some(()))
            .is_some()
    }

    pub fn require(&mut self, pred: Pred, depth: u32) {
        self.require_at(pred, self.span, depth);
    }

    fn require_at(&mut self, pred: Pred, span: Span, depth: u32) {
        match &pred {
            Pred::Trait(tr) if Some(tr.trait_id) == self.lang.sized => {
                self.sized.push((tr.self_ty(), span));
            }
            _ => self.pending.push(Obligation {
                pred,
                span,
                depth,
                stalled: Vec::new(),
                above: None,
            }),
        }
    }

    pub fn require_sized(&mut self, ty: Ty) {
        self.sized.push((ty, self.span));
    }

    /// Checks the types that have to be `Sized`, which are known now.
    pub fn check_sized(&mut self) -> Res<()> {
        for (ty, span) in core::mem::take(&mut self.sized) {
            if let Some(ty) = self.unsized_part(ty) {
                let shown = self.show(ty);
                let message = alloc::format!(
                    "the size for values of type `{shown}` cannot be known at compilation time"
                );
                let mut error = RustError::new(Phase::Sema, span, message);
                error.may_follow = self.missing_origin(ty).is_some();
                self.note(error)?;
            }
        }
        Ok(())
    }

    /// The bounds that the type itself has: those of the associated type that a projection
    /// names, of an `impl Trait` type, or of the trait of an object.
    pub fn bounds_of(&mut self, ty: Ty) -> Rc<[Pred]> {
        let ty = self.resolve(ty);
        if let Some(b) = self.bounds_cache.get(&Exact(ty)) {
            return Rc::clone(b);
        }
        let mut out = match self.kind(ty) {
            TyKind::Proj(t, n, args) => {
                let declared = match is_async_call(t) {
                    true => Default::default(),
                    false => self.sema.assoc_bounds(t, n).unwrap_or_default(),
                };
                let declared = declared.iter();
                let mut out: Vec<Pred> = declared
                    .map(|p| p.subst(&mut self.sema.tys, &args))
                    .collect();
                if is_async_call(t) {
                    out.extend(self.sema.sized_bound(ty));
                    out.extend(self.future_bounds(ty, &args));
                } else {
                    let clauses = self.sema.assoc_clauses(t, n).unwrap_or_default();
                    let clauses = clauses.preds.iter();
                    out.extend(clauses.map(|p| p.pred.subst(&mut self.sema.tys, &args)));
                }
                // A bound `Trait<Name: ..>` of the type that has this one can also speak of the
                // associated types of this one.
                let of = args[0].ty().map(|of| self.bounds_of(of));
                let of = of.iter().flat_map(|b| b.iter());
                let tys = &self.sema.tys;
                out.extend(of.filter(|p| tys.is_type_of(p.self_ty(tys), ty)).cloned());
                out
            }
            TyKind::Opaque(d, i, args) => match self.sema.def_info(d) {
                Ok(info) => {
                    let b = Rc::clone(&info.opaques[i as usize]);
                    b.iter()
                        .map(|p| p.subst(&mut self.sema.tys, &args))
                        .collect()
                }
                Err(_) => Vec::new(),
            },
            TyKind::Dyn(d) => {
                let out = self.object_bounds(ty, &d);
                return self.keep_bounds(ty, out);
            }
            _ => return Rc::new([]),
        };
        self.elaborate(&mut out);
        self.keep_bounds(ty, out)
    }

    fn keep_bounds(&mut self, ty: Ty, out: Vec<Pred>) -> Rc<[Pred]> {
        let out: Rc<[Pred]> = out.into();
        if !self.sema.tys.has(ty, HAS_VAR) {
            self.bounds_cache.insert(Exact(ty), Rc::clone(&out));
        }
        out
    }

    /// What holds for the object type `ty`, with what follows from it.
    pub(crate) fn object_bounds(&mut self, ty: Ty, d: &DynTy) -> Vec<Pred> {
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
                        let proj = self.sema.tys.mk(proj);
                        // What a supertrait says of the type can depend on `Self`.
                        out.retain(|p| !matches!(p, Pred::Proj(ty, _) if *ty == proj));
                        out.push(Pred::Proj(proj, bound));
                    }
                }
            }
            Principal::Fn(kind, params, ret) => {
                let callable = FnPred {
                    family: Family::Plain,
                    kind: *kind,
                    callee: ty,
                    params: params.clone(),
                    ret: *ret,
                    binds: d.binds.clone(),
                };
                out.push(callable.into_pred());
                self.elaborate(&mut out);
            }
            Principal::None => {}
        }
        out.extend(d.autos.iter().map(|&trait_id| {
            Pred::Trait(TraitRef {
                trait_id,
                args: Rc::new([Arg::Ty(ty)]),
            })
        }));
        out
    }

    /// What a bound of an `AsyncFn` trait says about the future `ty`, the projection for the
    /// callee and the arguments `args`.
    fn future_bounds(&mut self, ty: Ty, args: &[Arg]) -> Vec<Pred> {
        let (Some(callee), Some(tuple)) = (args[0].ty(), args[1].ty()) else {
            return Vec::new();
        };
        let (Some(trait_id), TyKind::Tuple(params)) = (self.lang.future, self.kind(tuple)) else {
            return Vec::new();
        };
        let Some(c) = self.bound_callable(callee, Family::Async, Some(&params), 0) else {
            return Vec::new();
        };
        let args: Args = Rc::new([Arg::Ty(ty)]);
        let name = self.sema.tys.symbol("Output");
        let output = TyKind::Proj(trait_id, name, Rc::clone(&args));
        let output = self.sema.tys.mk(output);
        alloc::vec![
            Pred::Trait(TraitRef { trait_id, args }),
            Pred::Proj(output, c.ret)
        ]
    }

    /// The bounds in scope and those of `ty` itself.
    pub(super) fn bounds_for(&mut self, ty: Ty) -> Vec<Pred> {
        let mut bounds = self.scope_bounds(ty);
        bounds.extend(self.bounds_of(ty).iter().cloned());
        bounds
    }

    /// The bounds in scope that can be about `ty`.
    fn scope_bounds(&mut self, ty: Ty) -> Vec<Pred> {
        let ty = self.shallow(ty);
        let env = Rc::clone(&self.env);
        let mut out: Vec<Pred> = Vec::new();
        for p in env.iter() {
            let of = p.self_ty(&self.sema.tys);
            if of == ty || self.sema.tys.has(of, HAS_PROJ) || self.sema.tys.has(ty, HAS_VAR) {
                out.push(p.clone());
            }
        }
        out
    }

    /// The bound among `bounds` that makes `tr` hold, if one can.
    pub(super) fn select_bound(
        &mut self,
        bounds: &[Pred],
        tr: &TraitRef,
    ) -> Option<Answer<Selection>> {
        let args = self.infer.resolve_args(&mut self.sema.tys, &tr.args);
        if !self.sema.tys.args_have(&args, HAS_VAR) {
            // The arguments of the others can need this bound to be normalized.
            let is_same = |b: &&TraitRef| b.trait_id == tr.trait_id && b.args[..] == args[..];
            let mut traits = bounds.iter().filter_map(|p| match p {
                Pred::Trait(b) => Some(b),
                _ => None,
            });
            if let Some(b) = traits.find(is_same) {
                return Some(Answer::Yes(Selection::Bound(b.clone())));
            }
        }
        // Bounds are equal if they are after the normalization of their arguments.
        let mut found: Vec<TraitRef> = Vec::new();
        for p in bounds {
            let Pred::Trait(b) = p else { continue };
            if b.trait_id != tr.trait_id {
                continue;
            }
            let args = self.probe(|s| {
                let args = s.normalized_bound(b);
                let fits = s.infer.unify_args(&mut s.sema.tys, &args, &tr.args);
                fits.then_some(args)
            });
            let Some(args) = args else { continue };
            let mut b = b.clone();
            if !self.sema.tys.args_have(&args, HAS_VAR) {
                b.args = args.into();
            }
            if !found.contains(&b) {
                found.push(b);
            }
        }
        let args = self.infer.resolve_args(&mut self.sema.tys, &tr.args);
        let exact = found.iter().position(|b| b.args[..] == args[..]);
        match exact {
            None if found.is_empty() => None,
            None if found.len() > 1 && self.sema.tys.args_have(&args, HAS_VAR) => {
                Some(Answer::Maybe)
            }
            at => Some(Answer::Yes(Selection::Bound(
                found.swap_remove(at.unwrap_or(0)),
            ))),
        }
    }

    /// Runs `f`, which is a step of a proof at `depth`.
    fn at_depth<R>(&mut self, depth: u32, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = core::mem::replace(&mut self.depth, depth + 1);
        let found = f(self);
        self.depth = outer;
        found
    }

    /// Finds what makes `tr` hold. The variables of `tr` are not bound yet.
    pub fn select(&mut self, tr: &TraitRef, depth: u32) -> Answer<Selection> {
        self.at_depth(depth, |s| s.find_selection(tr, depth))
    }

    fn find_selection(&mut self, tr: &TraitRef, depth: u32) -> Answer<Selection> {
        let self_ty = self.shallow(tr.self_ty());
        if self.lang.always.contains(&tr.trait_id) || self.is_error(self_ty) {
            return Answer::Yes(Selection::Builtin(Vec::new()));
        }
        if Some(tr.trait_id) == self.lang.sized {
            return match self.is_unsized(self_ty) {
                true => Answer::No,
                false => Answer::Yes(Selection::Builtin(Vec::new())),
            };
        }
        if self.is_var(self_ty) {
            return Answer::Maybe;
        }
        if let Some(root) = self.coherence_of
            && self.lang.fn_trait(tr.trait_id).is_none()
        {
            let args = self.infer.resolve_args(&mut self.sema.tys, &tr.args);
            let trait_id = tr.trait_id;
            let args = self.normalize_args(&args).into();
            let tr = TraitRef { trait_id, args };
            if !self.sema.is_knowable(root, &tr) {
                return self.is_ruled_out(&tr, depth);
            }
        }
        // Those in scope come before those that the type itself has.
        let scope = self.scope_bounds(self_ty);
        if let Some(answer) = self.select_bound(&scope, tr) {
            // A bound without parameters can be meant as well.
            let is_open = self.args_open(&tr.args)
                && (0..self.told.len()).any(|i| {
                    let told = self.told[i].clone();
                    self.probe(|s| s.unify_trait(&told, tr))
                });
            return if is_open { Answer::Maybe } else { answer };
        }
        let own = self.bounds_of(self_ty);
        if let Some(answer) = self.select_bound(&own, tr) {
            let Answer::Yes(Selection::Bound(b)) = &answer else {
                return answer;
            };
            if self.is_open_beside_impl(tr, depth) {
                return Answer::Maybe;
            }
            return match self.object_fits(b, depth) {
                Holds::Yes => answer,
                Holds::Maybe => Answer::Maybe,
                Holds::No => Answer::No,
            };
        }
        if let Some((Family::Plain, kind)) = self.lang.fn_trait(tr.trait_id)
            && let Some(answer) = self.select_callable(tr, kind, depth)
        {
            return answer;
        }
        if let Some(nested) = self.builtin_impl(tr, self_ty) {
            return match nested {
                Some(n) => Answer::Yes(Selection::Builtin(n)),
                None => Answer::No,
            };
        }
        if self.is_auto(tr) {
            return self.auto_impl(tr, self_ty);
        }
        let head = self.sema.head_of(self_ty);
        let literal = self.infer.var_kind(&self.sema.tys, self_ty).is_some();
        let mut candidates = self.sema.impls_for(tr.trait_id, head, literal);
        if head.is_none() && self.is_fn_ptr(self_ty) {
            candidates.extend(self.sema.impls_for(tr.trait_id, Some(Head::FnPtr), false));
            candidates.sort_unstable();
            candidates.dedup();
        }
        candidates.retain(|&idx| {
            !self.sema.trait_impls[idx].block.is_default
                && self.reaches_impl(idx)
                && self.probe(|s| s.match_impl(idx, tr).is_some())
        });
        // Of impls for `fn(A)` and `fn(&A)`, one is for the type.
        let is_strict = self.binders == Binders::Compared;
        if (candidates.len() > 1 || is_strict) && self.has_binder(&tr.args) {
            let fitting = candidates.iter().copied();
            let fitting = fitting.filter(|&idx| self.probe(|s| s.is_impl_for(idx, tr)));
            let fitting: Vec<usize> = fitting.collect();
            if !fitting.is_empty() || is_strict {
                candidates = fitting;
            }
        }
        if candidates.len() > 1 {
            candidates.retain(|&idx| self.probe(|s| s.impl_holds(idx, tr, depth + 1)) != Holds::No);
        }
        if candidates.len() > 1 && !is_strict && !self.args_open(&tr.args) {
            // So can the bounds of an impl be for one of these types.
            let outer = core::mem::replace(&mut self.binders, Binders::Compared);
            let fitting = candidates.iter().copied();
            let fitting = fitting
                .filter(|&idx| self.probe(|s| s.impl_holds(idx, tr, depth + 1)) != Holds::No);
            let fitting: Vec<usize> = fitting.collect();
            self.binders = outer;
            if !fitting.is_empty() {
                candidates = fitting;
            }
        }
        match candidates[..] {
            [] => self.structural_impl(tr, self_ty),
            [idx] => Answer::Yes(Selection::Impl(idx)),
            _ if literal || self.args_open(&tr.args) => Answer::Maybe,
            [first, ..] => {
                let idx = self.most_special(&candidates).unwrap_or(first);
                Answer::Yes(Selection::Impl(idx))
            }
        }
    }

    /// Whether one of the types can bind lifetimes, by what is known of them.
    fn has_binder(&mut self, args: &[Arg]) -> bool {
        let args = self.infer.resolve_args(&mut self.sema.tys, args);
        self.sema.tys.args_have(&args, HAS_BINDER)
    }

    /// Whether an object type can have the trait of `tr`: no impl is there that has shown it. Any
    /// other type can.
    fn object_fits(&mut self, tr: &TraitRef, depth: u32) -> Holds {
        // The check of the generic code has answered it for instances.
        let TyKind::Dyn(d) = self.kind(tr.self_ty()) else {
            return Holds::Yes;
        };
        if self.reveals {
            return Holds::Yes;
        }
        let tr = TraitRef {
            trait_id: tr.trait_id,
            args: self.infer.resolve_args(&mut self.sema.tys, &tr.args).into(),
        };
        // To find that out takes the bounds of the type itself.
        let known = self.fitting.get(&Exact(tr.clone())).copied();
        if let Some(holds) = known {
            return holds;
        }
        self.fitting.insert(Exact(tr.clone()), Holds::Yes);
        let holds = match self.contradicts_itself(&d) {
            true => Holds::No,
            false => self.probe(|s| s.meets_bounds_of(&d, &tr, depth)),
        };
        if self.sema.tys.args_have(&tr.args, HAS_VAR) {
            self.fitting.remove(&Exact(tr));
        } else if holds != Holds::Yes {
            self.fitting.insert(Exact(tr), holds);
            // Other answers can come from it.
            self.holds_cache.clear();
            self.projections.clear();
        }
        holds
    }

    /// Whether the associated types that the object type `d` states, or `tr` and its supertraits,
    /// meet what these traits say about them, and are those of the impls that are for the object
    /// type as well.
    fn meets_bounds_of(&mut self, d: &DynTy, tr: &TraitRef, depth: u32) -> Holds {
        let object = tr.self_ty();
        let mut all = alloc::vec![Pred::Trait(tr.clone())];
        self.elaborate(&mut all);
        let is_own = |s: &Self, p: &Pred| p.self_ty(&s.sema.tys) == object;
        let said = all.iter().filter_map(|p| match p {
            Pred::Proj(proj, _) => match self.sema.tys.kind(*proj) {
                TyKind::Proj(_, name, _) => Some(*name),
                _ => None,
            },
            _ => None,
        });
        let mut names: Vec<Symbol> = d.assocs.iter().map(|&(name, _)| name).chain(said).collect();
        names.sort_unstable();
        names.dedup();
        let mut goals: Vec<Pred> = Vec::new();
        for p in all {
            let tr = match &p {
                Pred::Trait(tr) if is_own(self, &p) => tr,
                Pred::Trait(_) | Pred::Proj(..) => {
                    goals.push(p);
                    continue;
                }
                Pred::Fn(_) => continue,
            };
            for &name in &names {
                let text = self.sema.tys.name(name);
                if !self.sema.declares_assoc_type(tr.trait_id, text) {
                    continue;
                }
                let bounds = self.sema.assoc_bounds(tr.trait_id, name);
                let clauses = self.sema.assoc_clauses(tr.trait_id, name);
                let clauses = clauses.iter().flat_map(|c| &c.preds).map(|p| &p.pred);
                let bounds = bounds.iter().flat_map(|b| b.iter()).chain(clauses);
                goals.extend(bounds.map(|p| p.subst(&mut self.sema.tys, &tr.args)));
                match self.is_type_of_impls((tr.trait_id, name, &tr.args), depth) {
                    Holds::Yes => {}
                    other => return other,
                }
            }
        }
        let goals = goals.iter().map(|p| self.normalize_goal(p)).collect();
        self.all_hold(goals, depth + 1)
    }

    /// Whether no type can be behind the object type `d`, because its traits state two types for
    /// one projection of some types.
    fn contradicts_itself(&mut self, d: &DynTy) -> bool {
        self.probe(|s| {
            // `Self` in what a trait says is the type of the value.
            let hidden = s.fresh();
            let stated = s.object_bounds(hidden, d).into_iter();
            let mut said = Vec::new();
            if let Principal::Trait(trait_id, args) = &d.principal {
                let args = [Arg::Ty(hidden)].into_iter().chain(args.iter().copied());
                let (trait_id, args) = (*trait_id, args.collect());
                said.push(Pred::Trait(TraitRef { trait_id, args }));
                s.elaborate(&mut said);
            }
            let types = stated.chain(said).filter_map(|p| match p {
                Pred::Proj(proj, ty) => Some((proj, ty)),
                _ => None,
            });
            let types: Vec<(Ty, Ty)> = types.collect();
            let mut pairs = types.iter().enumerate();
            pairs.any(|(i, a)| types[..i].iter().any(|b| s.can_contradict(a, b)))
        })
    }

    /// Whether two projections, each with the type that is stated for it, are one for some types
    /// in the place of the parameters, but not their types. No impl can be there for these.
    fn can_contradict(&mut self, a: &(Ty, Ty), b: &(Ty, Ty)) -> bool {
        let (TyKind::Proj(ta, na, of_a), TyKind::Proj(tb, nb, of_b)) =
            (self.kind(a.0), self.kind(b.0))
        else {
            return false;
        };
        if (ta, na) != (tb, nb) {
            return false;
        }
        self.probe(|s| {
            let mut params = Vec::new();
            for ty in [a.0, a.1, b.0, b.1] {
                s.params_in(ty, &mut params);
            }
            let params = params.into_iter().map(|p| (p, s.fresh())).collect();
            let mut open = Replace::of(params);
            let of_a: Vec<Arg> = s.sema.tys.fold_args(&of_a, &mut open);
            let of_b: Vec<Arg> = s.sema.tys.fold_args(&of_b, &mut open);
            let [first, second] = [a.1, b.1].map(|ty| s.sema.tys.fold(ty, &mut open));
            let (of_a, of_b) = (s.normalize_args(&of_a), s.normalize_args(&of_b));
            let (first, second) = (s.normalize(first), s.normalize(second));
            s.infer.unify_args(&mut s.sema.tys, &of_a, &of_b) && !s.unify(first, second)
        })
    }

    /// Adds the type parameters in `ty` that `out` does not have.
    fn params_in(&self, ty: Ty, out: &mut Vec<Ty>) {
        if !self.sema.tys.has(ty, HAS_PARAM) {
            return;
        }
        let kind = self.sema.tys.kind(ty);
        if matches!(kind, TyKind::Param(..)) {
            if !out.contains(&ty) {
                out.push(ty);
            }
            return;
        }
        for (part, _) in Replace::parts_of(kind).types {
            self.params_in(part, out);
        }
    }

    /// Whether `tr` is of an object type and has open arguments that an impl for the type can meet
    /// as well as the type's own trait. Neither comes first, so nothing tells what they are.
    fn is_open_beside_impl(&mut self, tr: &TraitRef, depth: u32) -> bool {
        matches!(self.kind(tr.self_ty()), TyKind::Dyn(_))
            && self.args_open(&tr.args)
            && !self.impls_beside_object(tr, depth).is_empty()
    }

    /// The impls for the type of `tr`, an object type, whose bounds do not rule them out.
    pub(super) fn impls_beside_object(&mut self, tr: &TraitRef, depth: u32) -> Vec<usize> {
        let head = self.sema.head_of(tr.self_ty());
        let mut found = self.sema.impls_for(tr.trait_id, head, false);
        found.retain(|&idx| {
            !self.sema.trait_impls[idx].block.has_defaults()
                && self.reaches_impl(idx)
                && self.probe(|s| s.impl_holds(idx, tr, depth + 1)) != Holds::No
        });
        found
    }

    /// Whether every impl for the object type of a projection gives this the type that the object
    /// type states.
    fn is_type_of_impls(
        &mut self,
        (trait_id, name, args): (TraitId, Symbol, &Args),
        depth: u32,
    ) -> Holds {
        let count = self
            .sema
            .trait_info(trait_id)
            .map_or(0, |i| i.generics.params.len());
        let args: Args = args[..count.min(args.len())].into();
        let tr = TraitRef { trait_id, args };
        let impls = self.impls_beside_object(&tr, depth);
        if impls.is_empty() {
            return Holds::Yes;
        }
        let proj = TyKind::Proj(trait_id, name, Rc::clone(&tr.args));
        let proj = self.sema.tys.mk(proj);
        let ty = self.normalize_at(proj, depth + 1);
        for idx in impls {
            let holds = self.probe(|s| {
                let (Some(own), Some(given)) =
                    (s.match_impl(idx, &tr), s.sema.impl_assoc(idx, name))
                else {
                    return Holds::Yes;
                };
                let given = s.sema.tys.subst(given, &own);
                let given = s.normalize_at(given, depth + 1);
                let is_open = s.args_open(&tr.args);
                match (s.unify(given, ty), is_open) {
                    (true, _) => Holds::Yes,
                    (false, true) => Holds::Maybe,
                    (false, false) => Holds::No,
                }
            });
            if holds != Holds::Yes {
                return holds;
            }
        }
        Holds::Yes
    }

    /// The answer for a trait of which another crate can add impls. It cannot if one of the
    /// supertraits does not hold.
    fn is_ruled_out(&mut self, tr: &TraitRef, depth: u32) -> Answer<Selection> {
        let supers = self.sema.trait_info(tr.trait_id).map(|t| t.supers.clone());
        for p in supers.iter().flat_map(|s| s.iter()) {
            let p = p.subst(&mut self.sema.tys, &tr.args);
            let p = self.normalize_goal(&p);
            if self.holds(&p, depth + 1) == Holds::No {
                return Answer::No;
            }
        }
        Answer::Maybe
    }

    /// The same for a function trait, unless the impls for the type decide it.
    fn select_callable(
        &mut self,
        tr: &TraitRef,
        kind: FnKind,
        depth: u32,
    ) -> Option<Answer<Selection>> {
        let params = self.kind(tr.args[1].ty()?);
        let known = match &params {
            TyKind::Tuple(params) => Some(&params[..]),
            _ => None,
        };
        Some(
            match self.callable_without_impl(tr.self_ty(), known, depth)? {
                Answer::Yes(c) if c.kind <= kind => match params {
                    TyKind::Tuple(params) => {
                        let pred = FnPred {
                            family: Family::Plain,
                            kind,
                            callee: tr.self_ty(),
                            params: params.to_vec(),
                            ret: c.ret,
                            binds: OwnLifetimes::default(),
                        };
                        Answer::Yes(Selection::Builtin(alloc::vec![pred.into_pred()]))
                    }
                    TyKind::Var(_) => Answer::Maybe,
                    _ => Answer::No,
                },
                Answer::Maybe => Answer::Maybe,
                _ => Answer::No,
            },
        )
    }

    /// Whether a bound says that the type is one of function pointers.
    fn is_fn_ptr(&self, ty: Ty) -> bool {
        let fn_ptr = self.lang.fn_ptr;
        self.env.iter().any(|p| {
            matches!(p, Pred::Trait(t)
                if Some(t.trait_id) == fn_ptr && t.self_ty() == ty)
        })
    }

    fn is_auto(&self, tr: &TraitRef) -> bool {
        self.sema.traits[tr.trait_id.0 as usize].decl.is_auto
    }

    /// An auto trait holds as the impls for the type say, and without any if it holds for every
    /// part of the type.
    fn auto_impl(&mut self, tr: &TraitRef, ty: Ty) -> Answer<Selection> {
        let head = self.sema.head_of(ty);
        let mut impls = self.sema.impls_for(tr.trait_id, head, false);
        impls.retain(|&idx| self.reaches_impl(idx));
        if !impls.is_empty() {
            impls.retain(|&idx| self.probe(|s| s.match_impl(idx, tr).is_some()));
            return match impls[..] {
                [idx] if !self.sema.trait_impls[idx].block.is_negative => {
                    Answer::Yes(Selection::Impl(idx))
                }
                [_, _, ..] if self.args_open(&tr.args) => Answer::Maybe,
                _ => Answer::No,
            };
        }
        let parts = match self.kind(ty) {
            TyKind::Param(..) | TyKind::Proj(..) | TyKind::Dyn(_) => return Answer::No,
            TyKind::Ref(_, t) | TyKind::Ptr(_, t) | TyKind::Array(t, _) | TyKind::Slice(t) => {
                alloc::vec![t]
            }
            TyKind::Tuple(ts) => ts.to_vec(),
            TyKind::Adt(id, args) if Some(id) == self.lang.phantom_data => {
                args.iter().filter_map(Arg::ty).collect()
            }
            TyKind::Adt(id, args) => match self.sema.adt_info(id) {
                Ok(info) => {
                    let fields = info.variants.iter().flat_map(|v| &v.fields);
                    let types: Vec<Ty> = fields.map(|f| f.ty).collect();
                    let types = types.into_iter().map(|t| {
                        let t = self.sema.tys.subst(t, &args);
                        self.normalize(t)
                    });
                    types.collect()
                }
                Err(_) => Vec::new(),
            },
            TyKind::Closure(id, args) | TyKind::Coroutine(id, args) => {
                if self.closures.contains_key(&id) {
                    return Answer::Maybe;
                }
                let mut parts = self.captured(id, &args);
                if let TyKind::Coroutine(..) = self.kind(ty) {
                    let Some(held) = self.sema.held_by(id) else {
                        return Answer::Maybe;
                    };
                    for &t in held.iter() {
                        let t = self.sema.tys.subst(t, &args);
                        parts.push(self.normalize(t));
                    }
                }
                parts
            }
            TyKind::Opaque(def, i, args) => match self.sema.opaque_ty(def, i, &args) {
                Ok(t) => alloc::vec![self.normalize(t)],
                // Any impl can choose the type, and the bounds do not say it.
                Err(_) if matches!(self.sema.def(def), Def::Trait(..)) => return Answer::No,
                // The declaration of the function depends on the answer.
                Err(_) => Vec::new(),
            },
            _ => Vec::new(),
        };
        Answer::Yes(Selection::Builtin(self.each(tr.trait_id, &parts)))
    }

    /// Whether the crate that is checked reaches the one with the impl `idx`.
    fn reaches_impl(&self, idx: usize) -> bool {
        let of = self.sema.trait_impls[idx].krate;
        let krate = self.krate.as_ref();
        krate.is_none_or(|k| k.dependencies.contains(&of))
    }

    pub(super) fn unsatisfied(&mut self, tr: &TraitRef) -> RustError {
        let (goal, is_held) = self.unmet_part(Pred::Trait(tr.clone()));
        self.unmet(&goal, is_held, self.span)
    }

    /// The error if `p` is a bound at `span` for a closure that only implements a less general
    /// trait.
    fn unmet_kind(&mut self, p: &Pred, span: Span) -> Option<RustError> {
        let Pred::Fn(f) = p else {
            return None;
        };
        let mut callee = self.shallow(f.callee);
        while let TyKind::Ref(_, t) = self.kind(callee) {
            callee = self.shallow(t);
        }
        let TyKind::Closure(id, _) = self.kind(callee) else {
            return None;
        };
        let c = self.sema.defs.closures.get(&id)?;
        let wanted = f.family.trait_name(f.kind);
        let (at, message) = if c.kind > f.kind {
            let has = f.family.trait_name(c.kind);
            let message = alloc::format!(
                "expected a closure that implements the `{wanted}` trait, but this closure only \
                 implements `{has}`"
            );
            (self.sema.defs.unnamed[id as usize].span, message)
        } else if f.family == Family::Plain && c.is_lending && f.kind < FnKind::FnOnce {
            let message = alloc::format!(
                "async closure does not implement `{wanted}` because it captures state from its \
                 environment"
            );
            (span, message)
        } else {
            return None;
        };
        Some(RustError::new(Phase::Sema, at, message))
    }

    /// The error if `p` is what the operator `?` at `span` asks of the body that it leaves.
    fn unmet_question(&mut self, p: &Pred, span: Span) -> Option<RustError> {
        let (_, body) = *self.questions.iter().find(|q| q.0 == span)?;
        let Pred::Trait(tr) = self.infer.resolve_pred(&mut self.sema.tys, p) else {
            return None;
        };
        let (target, from) = (tr.self_ty(), tr.args.get(1)?.ty()?);
        let core = |s: &Self, module, name| s.sema.core_trait_id(module, name);
        if Some(tr.trait_id) == core(self, "convert", "From") {
            let (target, from) = (self.show(target), self.show(from));
            let message = alloc::format!("`?` couldn't convert the error to `{target}`");
            let help = alloc::format!("the trait `From<{from}>` is not implemented for `{target}`");
            let error = RustError::new(Phase::Sema, span, message);
            return Some(error.with_note(Span::DUMMY, help));
        }
        if Some(tr.trait_id) != core(self, "ops", "FromResidual") {
            return None;
        }
        let is_one = |s: &Self, ty: Ty, module, name| {
            let id = s.sema.core_adt(module, name);
            matches!(s.kind(ty), TyKind::Adt(of, _) if Some(of) == id)
        };
        let kind = |s: &Self, ty: Ty| match () {
            _ if is_one(s, ty, "result", "Result") => "Result",
            _ if is_one(s, ty, "option", "Option") => "Option",
            _ => "",
        };
        let only = "the `?` operator can only be used";
        let (message, help) = match (kind(self, target), kind(self, from)) {
            ("Result", "Option") => (
                alloc::format!(
                    "{only} on `Result`s, not `Option`s, in {body} that returns `Result`"
                ),
                String::from("`.ok_or(...)?` makes an error of `None`"),
            ),
            ("Option", "Result") => (
                alloc::format!(
                    "{only} on `Option`s, not `Result`s, in {body} that returns `Option`"
                ),
                String::from("`.ok()?` makes `None` of each error"),
            ),
            _ => {
                let message = alloc::format!(
                    "{only} in {body} that returns `Result` or `Option` (or another type that \
                     implements `FromResidual`)"
                );
                let unit = self.sema.tys.unit;
                let other = match target == unit && body == "a function" {
                    true => ", and could return `Result<(), Box<dyn std::error::Error>>`",
                    false => "",
                };
                let target = self.show(target);
                (
                    message,
                    alloc::format!("this one returns `{target}`{other}"),
                )
            }
        };
        let error = RustError::new(Phase::Sema, span, message);
        Some(error.with_note(Span::DUMMY, help))
    }

    /// What makes `tr` hold: an attribute at the declaration of the type, or a bound at that of
    /// the type parameter.
    fn missing_impl(&mut self, tr: &TraitRef) -> Option<(Span, String)> {
        let name = self.sema.traits[tr.trait_id.0 as usize].decl.name.clone();
        let ty = tr.self_ty();
        let shown = self.show(ty);
        match self.kind(ty) {
            TyKind::Param(..) => {
                let is_own = tr.args.len() > 1 && tr.args[1..].iter().all(|a| a.ty() == Some(ty));
                let is_operator = self.sema.core_trait_id("ops", &name) == Some(tr.trait_id);
                let bound = match (is_own, is_operator) {
                    (true, true) => alloc::format!("std::ops::{name}<Output = {shown}>"),
                    (true, false) => name,
                    _ => self.sema.show_trait(tr),
                };
                let help =
                    alloc::format!("consider restricting the type parameter: `{shown}: {bound}`");
                Some((Span::DUMMY, help))
            }
            TyKind::Adt(id, _) => {
                // Each with those that it needs.
                let of: [&[(&str, &str)]; 9] = [
                    &[("clone", "Clone")],
                    &[("cmp", "PartialEq")],
                    &[("cmp", "PartialEq"), ("cmp", "Eq")],
                    &[("cmp", "PartialEq"), ("cmp", "PartialOrd")],
                    &[
                        ("cmp", "PartialEq"),
                        ("cmp", "Eq"),
                        ("cmp", "PartialOrd"),
                        ("cmp", "Ord"),
                    ],
                    &[("default", "Default")],
                    &[("fmt", "Debug")],
                    &[("hash", "Hash")],
                    &[("clone", "Clone"), ("marker", "Copy")],
                ];
                let id_of = |s: &Self, (module, name)| s.sema.core_trait_id(module, name);
                let is_it = |of: &&[_]| id_of(self, of[of.len() - 1]) == Some(tr.trait_id);
                let needed = of.into_iter().find(is_it)?;
                let decl = self.sema.adt_decl(id).ok()?;
                if self.sema.sources.origin(decl.span) == span::Origin::Library {
                    return None;
                }
                let mut missing = Vec::new();
                for &(module, name) in needed {
                    let trait_id = id_of(self, (module, name))?;
                    let args = (0..self.sema.traits[trait_id.0 as usize].decl.generics.len() + 1)
                        .map(|_| Arg::Ty(ty))
                        .collect();
                    if self.holds(&Pred::Trait(TraitRef { trait_id, args }), 0) == Holds::No {
                        missing.push(name);
                    }
                }
                let missing = missing.join(", ");
                let help =
                    alloc::format!("consider annotating `{shown}` with `#[derive({missing})]`");
                Some((decl.span, help))
            }
            _ => None,
        }
    }

    /// The error for a bound at `span` that does not hold.
    pub fn unmet(&mut self, p: &Pred, is_held: bool, span: Span) -> RustError {
        let error = |message: String| RustError::new(Phase::Sema, span, message);
        let p = self.infer.resolve_pred(&mut self.sema.tys, p);
        let tr = match &p {
            Pred::Trait(tr) => tr.clone(),
            Pred::Proj(of, _) => {
                if let Some(needed) = self.missing_origin(*of) {
                    return self.unmet(&needed, is_held, span);
                }
                let goal = self.show_pred(&p);
                return error(alloc::format!("type mismatch resolving `{goal}`"));
            }
            Pred::Fn(f) => {
                let params: Vec<String> = f.params.iter().map(|&p| self.sema.show_ty(p)).collect();
                let (params, of) = (params.join(", "), self.sema.show_ty(f.callee));
                let kind = f.family.trait_name(f.kind);
                let message =
                    alloc::format!("expected an `{kind}({params})` closure, found `{of}`");
                return error(message);
            }
        };
        let decl = Rc::clone(&self.sema.traits[tr.trait_id.0 as usize].decl);
        let message = match (&decl.message, is_held) {
            (None, _) => {
                let goal = self.show_pred(&Pred::Trait(tr.clone()));
                alloc::format!("the trait bound `{goal}` is not satisfied")
            }
            (Some(message), false) => self.about(message, &decl, &tr),
            (Some(message), true) => {
                let message = message.replace("`{Self}`", "future");
                self.about(&(message + ": it holds `{Self}`"), &decl, &tr)
            }
        };
        let mut error = error(message);
        error.may_follow = tr
            .args
            .iter()
            .any(|a| a.ty().is_some_and(|t| self.missing_origin(t).is_some()));
        for note in &decl.notes {
            error = error.with_note(Span::DUMMY, self.about(note, &decl, &tr));
        }
        let is_number = |s: &Self, ty: Ty| match s.kind(ty) {
            TyKind::Int(_) | TyKind::Float(_) => true,
            TyKind::Var(_) => s.infer.var_kind(&s.sema.tys, ty).is_some(),
            _ => false,
        };
        if let [l, r] = tr.args[..]
            && let (Some(l), Some(r)) = (l.ty(), r.ty())
            && self.sema.core_trait_id("ops", &decl.name) == Some(tr.trait_id)
            && is_number(self, l)
            && is_number(self, r)
        {
            let help = "`as` converts one of the numbers to the type of the other";
            error = error.with_note(Span::DUMMY, help);
        }
        match self.missing_impl(&tr) {
            Some((span, help)) => error.with_note(span, help),
            None => error,
        }
    }

    /// Whether the present work is a trial, whose errors the program does not see.
    pub fn is_trial(&self) -> bool {
        self.trials > 0
    }

    /// Whether `ty` is a type that `.await` takes and that programs do not name.
    pub fn is_future(&mut self, ty: Ty) -> bool {
        let ty = self.shallow(ty);
        if !matches!(self.kind(ty), TyKind::Coroutine(..) | TyKind::Opaque(..)) {
            return false;
        }
        let args = Rc::new([Arg::Ty(ty)]);
        let id = self.sema.core_trait_id("future", "Future");
        id.is_some_and(|trait_id| {
            self.holds(&Pred::Trait(TraitRef { trait_id, args }), 0) == Holds::Yes
        })
    }

    /// The bound that does not hold, if `ty` names an associated type of a type that does not
    /// have the trait. The innermost one comes first.
    fn missing_origin(&mut self, ty: Ty) -> Option<Pred> {
        let kind = self.kind(ty);
        let mut inner = Vec::new();
        parts(&kind, &mut |t| inner.push(t));
        let missing = inner.into_iter().find_map(|t| self.missing_origin(t));
        missing.or_else(|| {
            let of = self.bound_of_projection(&kind)?;
            (self.holds(&of, 0) == Holds::No).then_some(of)
        })
    }

    /// The bound that a type relies on if it is an associated type. The futures of async closures
    /// have none: they come from calls, which were checked.
    pub(super) fn bound_of_projection(&self, kind: &TyKind) -> Option<Pred> {
        let TyKind::Proj(trait_id, _, args) = kind else {
            return None;
        };
        if is_async_call(*trait_id) {
            return None;
        }
        let of_trait = self.sema.traits[trait_id.0 as usize].decl.generics.len() + 1;
        let (trait_id, args) = (*trait_id, args[..of_trait].into());
        Some(Pred::Trait(TraitRef { trait_id, args }))
    }

    /// The `text` of the attribute `on_unimplemented` at the trait `decl`, about `tr`.
    fn about(&mut self, text: &str, decl: &TraitDecl, tr: &TraitRef) -> String {
        let mut text = text
            .replace("{this}", &decl.name)
            .replace("{this:resolved}", &self.sema.show_trait(tr))
            .replace("{Self}", &self.show(tr.self_ty()));
        for (param, arg) in decl.generics.iter().zip(&tr.args[1..]) {
            if let (GenericParam::Type(p), Some(t)) = (param, arg.ty()) {
                let name = alloc::format!("{{{}}}", p.name);
                text = text.replace(&name, &self.show(t));
            }
        }
        text.replace("{{", "{").replace("}}", "}")
    }

    /// The innermost goal that `goal` needs and that does not hold. If that is an auto trait of a
    /// future, it is about what the innermost one holds, and the second result is true.
    pub fn unmet_part(&mut self, mut goal: Pred) -> (Pred, bool) {
        let mut held = None;
        let limit = self.limit();
        for _ in (0..).take_while(|&depth| limit.allows(depth)) {
            let Pred::Trait(tr) = &goal else {
                break;
            };
            let mut parts = match self.select(tr, 0) {
                Answer::Yes(Selection::Builtin(parts)) => parts,
                Answer::Yes(Selection::Impl(idx)) => match self.match_impl(idx, tr) {
                    Some(args) => self.impl_bounds(idx, &args),
                    None => break,
                },
                Answer::No => self.bounds_of_only_impl(tr),
                _ => break,
            };
            // Another part can tell which type has to be `Sized`.
            let sized = self.lang.sized;
            parts.sort_by_key(|p| matches!(p, Pred::Trait(t) if Some(t.trait_id) == sized));
            let mut unmet = None;
            for p in parts {
                if self.holds(&p, 0) == Holds::No {
                    unmet = Some(self.infer.resolve_pred(&mut self.sema.tys, &p));
                    break;
                }
                // It can tell types that the others are about.
                if !matches!(p, Pred::Trait(_)) {
                    self.advance_all(&p, 0);
                }
            }
            let Some(part) = unmet else {
                break;
            };
            let of_future = matches!(self.kind(tr.self_ty()), TyKind::Coroutine(..));
            goal = part;
            if of_future {
                held = Some(goal.clone());
            }
        }
        match held {
            Some(goal) => (goal, true),
            None => (goal, false),
        }
    }

    /// The bounds of the impl that `tr` needs, although one of them does not hold.
    fn bounds_of_only_impl(&mut self, tr: &TraitRef) -> Vec<Pred> {
        let head = self.sema.head_of(self.shallow(tr.self_ty()));
        let mut impls = self.sema.impls_for(tr.trait_id, head, false);
        impls.retain(|&idx| self.probe(|s| s.match_header(idx, tr).is_some()));
        match impls[..] {
            [idx] => {
                let args = self.match_header(idx, tr);
                args.map_or_else(Vec::new, |args| self.impl_bounds(idx, &args))
            }
            _ => Vec::new(),
        }
    }

    pub fn is_error(&self, ty: Ty) -> bool {
        self.shallow(ty) == self.sema.tys.error
    }

    fn args_open(&mut self, args: &[Arg]) -> bool {
        let args = self.infer.resolve_args(&mut self.sema.tys, args);
        self.sema.tys.args_have(&args, HAS_VAR)
    }

    /// The arguments of a bound, of which all but the type itself can be projections. If one of
    /// these projections depends on the bound itself, the bound has there the form that is written.
    fn normalized_bound(&mut self, b: &TraitRef) -> Vec<Arg> {
        let is_normal = !self.sema.tys.args_have(&b.args[1..], HAS_PROJ | HAS_OPAQUE);
        if is_normal || self.normalizing.contains(b) {
            return b.args.to_vec();
        }
        self.normalizing.push(b.clone());
        let mut args = alloc::vec![b.args[0]];
        args.extend(self.normalize_args(&b.args[1..]));
        self.normalizing.pop();
        args
    }

    /// Whether the projection `of_bound`, which a bound is about, is `proj`.
    fn is_projection_of(&mut self, of_bound: Ty, proj: Ty) -> bool {
        let mut of_bound = of_bound;
        if let TyKind::Proj(trait_id, name, args) = self.kind(of_bound)
            && self.sema.tys.args_have(&args[1..], HAS_PROJ | HAS_OPAQUE)
        {
            let args = self.normalized_bound(&TraitRef { trait_id, args });
            of_bound = self.sema.tys.mk(TyKind::Proj(trait_id, name, args.into()));
        }
        self.unify(of_bound, proj)
    }

    pub(super) fn unify_trait(&mut self, a: &TraitRef, b: &TraitRef) -> bool {
        a.trait_id == b.trait_id && self.infer.unify_args(&mut self.sema.tys, &a.args, &b.args)
    }

    /// The arguments with which the header of the impl is `tr`, if they can have the sizes it needs.
    pub fn match_impl(&mut self, idx: usize, tr: &TraitRef) -> Option<Vec<Arg>> {
        let args = self.match_header(idx, tr)?;
        let info = self.sema.trait_impl(idx).ok()?;
        self.sized_args(&info.generics, &args).then_some(args)
    }

    fn match_header(&mut self, idx: usize, tr: &TraitRef) -> Option<Vec<Arg>> {
        let info = self.sema.trait_impl(idx).ok()?;
        let args = self.fresh_args(&info.generics);
        let header = info.trait_ref.as_ref()?;
        let header: Args = self.sema.tys.subst_args(&header.args, &args);
        let header = self.normalize_args(&header);
        let fits = self.infer.unify_args(&mut self.sema.tys, &header, &tr.args);
        fits.then_some(args)
    }

    /// Whether the impl is for types that bind the same lifetimes as those of `tr`.
    pub(super) fn is_impl_for(&mut self, idx: usize, tr: &TraitRef) -> bool {
        let Some(args) = self.match_impl(idx, tr) else {
            return false;
        };
        let info = self.sema.trait_impl(idx).ok();
        let Some(header) = info.and_then(|info| info.trait_ref.clone()) else {
            return false;
        };
        let header: Args = self.sema.tys.subst_args(&header.args, &args);
        // An associated type in it can be known by now.
        let header = self.normalize_args(&header);
        let fits = self.infer.unify_args(&mut self.sema.tys, &header, &tr.args);
        let mut resolved = |args: &[Arg]| -> Args {
            let args = self.infer.resolve_args(&mut self.sema.tys, args);
            args.into()
        };
        let (header, goal) = (resolved(&header), resolved(&tr.args));
        fits && self.can_be_exact(&header, &goal)
    }

    /// Whether equal arguments can bind the same lifetimes.
    pub(super) fn can_be_exact(&self, a: &Args, b: &Args) -> bool {
        let lost = |args: &Args| {
            let mut types = args.iter().filter_map(Arg::ty);
            types.any(|t| self.has_lost_binder(t))
        };
        a.has_forms_of(b) || lost(a) || lost(b)
    }

    /// Whether nothing tells yet where some lifetime is that a binder in the type binds.
    fn has_lost_binder(&self, ty: Ty) -> bool {
        if !self.sema.tys.has(ty, HAS_BINDER) {
            return false;
        }
        let kind = self.sema.tys.kind(ty);
        let parts = || Replace::parts_of(kind).types;
        matches!(kind.binds(), BoundLifetimes::Lost(_))
            || parts().iter().any(|(part, _)| self.has_lost_binder(*part))
    }

    /// Whether no parameter that must be `Sized` stands for an unsized type.
    pub fn sized_args(&mut self, generics: &Generics, args: &[Arg]) -> bool {
        let params = generics.params.iter().zip(args);
        let mut sized = params.filter(|(p, _)| p.is_sized);
        sized.all(|(_, a)| a.ty().is_none_or(|t| !self.is_unsized(t)))
    }

    /// The bounds of the impl for `args`.
    pub(super) fn impl_bounds(&mut self, idx: usize, args: &[Arg]) -> Vec<Pred> {
        let Ok(info) = self.sema.trait_impl(idx) else {
            return Vec::new();
        };
        let preds = info.preds.iter();
        let preds: Vec<Pred> = preds.map(|p| p.subst(&mut self.sema.tys, args)).collect();
        preds.iter().map(|p| self.normalize_goal(p)).collect()
    }

    pub(super) fn fresh_trait_ref(&mut self, trait_id: TraitId) -> TraitRef {
        let info = self.sema.trait_info(trait_id);
        let args = info.map(|i| self.fresh_args(&i.generics));
        TraitRef {
            trait_id,
            args: args.unwrap_or_default().into(),
        }
    }

    /// Whether the bounds, which are not normalized, can hold together.
    pub(super) fn can_all_hold(&mut self, bounds: Vec<Pred>) -> bool {
        let goals = bounds.iter().map(|p| self.normalize_goal(p)).collect();
        self.all_hold(goals, 0) != Holds::No
    }

    /// Whether the bounds of all `impls`, each with its arguments, can hold together.
    pub(super) fn impls_hold(&mut self, impls: &[(usize, Vec<Arg>)]) -> Holds {
        let mut goals = Vec::new();
        for (idx, args) in impls {
            goals.extend(self.impl_bounds(*idx, args));
        }
        goals.extend(self.pending.drain(..).map(|o| o.pred));
        self.all_hold(goals, 0)
    }

    pub(super) fn impl_holds(&mut self, idx: usize, tr: &TraitRef, depth: u32) -> Holds {
        self.at_depth(depth, |s| match s.match_impl(idx, tr) {
            Some(args) => {
                let mut nested = s.impl_bounds(idx, &args);
                nested.extend(s.pending.drain(..).map(|o| o.pred));
                s.all_hold(nested, depth)
            }
            None => Holds::No,
        })
    }

    /// Decides the goals together. The types of projections bind variables, which can decide
    /// other goals. A goal that is decided is replaced by its nested goals.
    pub(super) fn all_hold(&mut self, goals: Vec<Pred>, depth: u32) -> Holds {
        let mut sized = Vec::new();
        let found = self.all_but_sizes_hold(goals, &mut sized, depth);
        match sized.into_iter().any(|t| self.is_unsized(t)) {
            true => Holds::No,
            false => found,
        }
    }

    /// The same, but the types that have to be `Sized` and that a goal can still tell go to `sized`.
    fn all_but_sizes_hold(&mut self, goals: Vec<Pred>, sized: &mut Vec<Ty>, depth: u32) -> Holds {
        let mut open: Vec<(Pred, u32)> = goals.into_iter().map(|g| (g, depth)).collect();
        loop {
            let mut progress = false;
            let mut rest = Vec::new();
            for (goal, depth) in open {
                if self.is_too_deep(&goal, depth) {
                    return Holds::Maybe;
                }
                if let Pred::Trait(tr) = &goal {
                    let ty = tr.self_ty();
                    if Some(tr.trait_id) == self.lang.sized && self.sema.tys.has(ty, HAS_VAR) {
                        sized.push(ty);
                        continue;
                    }
                    match self.trait_holds(tr, depth) {
                        Holds::No => return Holds::No,
                        Holds::Maybe => rest.push((goal, depth)),
                        Holds::Yes => {}
                    }
                    continue;
                }
                match self.advance_all(&goal, depth) {
                    Answer::Yes(nested) => {
                        progress = true;
                        rest.extend(nested.into_iter().map(|n| (n, depth + 1)));
                    }
                    Answer::Maybe => rest.push((goal, depth)),
                    Answer::No => return Holds::No,
                }
            }
            if rest.is_empty() {
                return Holds::Yes;
            }
            if !progress {
                return Holds::Maybe;
            }
            open = rest;
        }
    }

    /// Works on those of `goals` that tell types until none gets further, and requires the rest.
    fn settle(&mut self, mut goals: Vec<Pred>, depth: u32) {
        let mut progress = true;
        while core::mem::take(&mut progress) {
            for goal in core::mem::take(&mut goals) {
                let answer = match goal {
                    Pred::Trait(_) => Answer::Maybe,
                    _ => self.advance_all(&goal, depth),
                };
                match answer {
                    Answer::Yes(nested) => {
                        progress = true;
                        goals.extend(nested);
                    }
                    Answer::Maybe | Answer::No => goals.push(goal),
                }
            }
        }
        goals.into_iter().for_each(|p| self.require(p, depth));
    }

    /// Whether `p` can hold. Binds nothing.
    pub fn holds(&mut self, p: &Pred, depth: u32) -> Holds {
        match p {
            Pred::Trait(tr) => self.trait_holds(tr, depth),
            _ => self.probe(|s| s.all_hold(alloc::vec![p.clone()], depth)),
        }
    }

    /// Whether `tr` can hold. A goal that needs itself does not hold; one that needs a goal of
    /// its own form for other variables is undecided.
    fn trait_holds(&mut self, tr: &TraitRef, depth: u32) -> Holds {
        if Some(tr.trait_id) == self.lang.sized {
            return match self.is_unsized(tr.self_ty()) {
                true => Holds::No,
                false => Holds::Yes,
            };
        }
        let of = TraitRef {
            trait_id: tr.trait_id,
            args: self.infer.canonical(&mut self.sema.tys, &tr.args).into(),
        };
        let goal = Exact((of, self.binders));
        if let Some(h) = self.holds_cache.get(&goal) {
            return *h;
        }
        if let Some(&i) = self.assumed_at.get(&goal)
            && let first = self.assumed[i].1
            && self.are_auto(first)
        {
            self.reached = self.reached.min(first);
            return Holds::Yes;
        }
        let tys = &self.sema.tys;
        let Exact((of, _)) = &goal;
        let is_open = tys.args_have(&of.args, HAS_VAR);
        let same = |prev: &Goal| match is_open {
            true => {
                let Exact((prev, _)) = prev;
                prev.trait_id == of.trait_id && is_instance(tys, &of.args, &prev.args)
            }
            false => *prev == goal,
        };
        if let Some(at) = self.open.iter().rposition(same) {
            self.reached = self.reached.min(at);
            return match is_open {
                true => Holds::Maybe,
                false if self.are_auto(at) => Holds::Yes,
                false => Holds::No,
            };
        }
        let at = self.open.len();
        if self.is_too_deep(&Pred::Trait(tr.clone()), depth.max(at as u32)) {
            self.reached = 0;
            return Holds::Maybe;
        }
        let outer = core::mem::replace(&mut self.reached, usize::MAX);
        let has_closure = self.sema.tys.args_have(&of.args, HAS_LOCAL);
        let can_change = has_closure && !self.closures.is_empty();
        self.open.push(goal.clone());
        let first = self.assumed.len();
        let holds = self.probe(|s| match s.advance_all(&Pred::Trait(tr.clone()), depth) {
            Answer::Yes(nested) => s.all_hold(nested, depth + 1),
            Answer::Maybe => Holds::Maybe,
            Answer::No => Holds::No,
        });
        self.open.pop();
        let is_known = self.reached >= at;
        self.settle_assumed(first, at, holds);
        if is_known {
            // Nothing outside this goal took part in the answer.
            self.reached = usize::MAX;
            // What is undecided without variables waits for something outside of the goal.
            let is_waiting = holds == Holds::Maybe && !is_open && self.coherence_of.is_none();
            if !can_change && !is_waiting {
                self.holds_cache.insert(goal, holds);
            }
        } else if holds == Holds::Yes && !is_open && self.is_auto(tr) {
            self.assumed_at.insert(goal.clone(), self.assumed.len());
            self.assumed.push((goal, self.reached));
        }
        self.reached = self.reached.min(outer);
        holds
    }

    /// Whether the goals in `open` from the number `first` on are for auto traits.
    fn are_auto(&self, first: usize) -> bool {
        let mut goals = self.open[first..].iter();
        goals.all(|Exact((tr, _))| self.is_auto(tr))
    }

    /// The goal with the number `at` is evaluated, during which the assumed ones from `first` on
    /// were found. If it holds, they do for the same reason. Else nothing is known of them.
    fn settle_assumed(&mut self, first: usize, at: usize, holds: Holds) {
        if holds == Holds::Yes && self.reached < at {
            for (_, of) in &mut self.assumed[first..] {
                *of = (*of).min(self.reached);
            }
            return;
        }
        for (goal, _) in self.assumed.split_off(first) {
            self.assumed_at.remove(&goal);
            let Exact((of, _)) = &goal;
            let has_closure = self.sema.tys.args_have(&of.args, HAS_LOCAL);
            if holds == Holds::Yes && !(has_closure && !self.closures.is_empty()) {
                self.holds_cache.insert(goal, Holds::Yes);
            }
        }
    }

    /// [`Self::advance`] with the obligations that it adds among the nested goals.
    fn advance_all(&mut self, goal: &Pred, depth: u32) -> Answer<Vec<Pred>> {
        let before = self.pending.len();
        let mut answer = self.advance(goal, depth);
        let added = self.pending.split_off(before);
        if let Answer::Yes(nested) = &mut answer {
            nested.extend(added.into_iter().map(|o| o.pred));
        }
        answer
    }

    /// Whether `tr` is `Unsize`, or `CoerceUnsized` for a reference or a raw pointer.
    pub(super) fn is_unsizing(&self, tr: &TraitRef) -> bool {
        let id = Some(tr.trait_id);
        id == self.lang.unsize
            || id == self.lang.coerce_unsized
                && matches!(self.kind(tr.self_ty()), TyKind::Ref(..) | TyKind::Ptr(..))
    }

    /// Selects for `goal` and binds its variables.
    pub(super) fn advance(&mut self, goal: &Pred, depth: u32) -> Answer<Vec<Pred>> {
        self.at_depth(depth, |s| s.take_step(goal, depth))
    }

    fn take_step(&mut self, goal: &Pred, depth: u32) -> Answer<Vec<Pred>> {
        match goal {
            Pred::Trait(tr) if self.is_unsizing(tr) => {
                let (Some(from), Some(to)) = (tr.args[0].ty(), tr.args[1].ty()) else {
                    return Answer::No;
                };
                if self.is_var(from) || self.is_var(to) {
                    return Answer::Maybe;
                }
                let holds = match Some(tr.trait_id) == self.lang.unsize {
                    true => self.unsize(from, to),
                    false => self.coerce_unsized(from, to),
                };
                match holds {
                    true => Answer::Yes(Vec::new()),
                    false => Answer::No,
                }
            }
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
                // The goal stays, but can tell what is open in it.
                Answer::Maybe => match self.learn_from_object(tr, depth) {
                    true => Answer::Yes(alloc::vec![goal.clone()]),
                    false => Answer::Maybe,
                },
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
            Pred::Fn(f) => {
                let found = match f.family {
                    Family::Plain => self.callable(f.callee, Some(&f.params), depth),
                    Family::Async => {
                        let found = self.async_callable(f.callee, Some(&f.params), depth);
                        found.map(|c| Callable {
                            kind: c.kind,
                            params: c.params,
                            ret: c.output,
                        })
                    }
                };
                match found {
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
                }
            }
        }
    }

    /// Binds variables of `tr`, which an object type meets only by the one bound of its own that
    /// fits. Returns whether there were any.
    fn learn_from_object(&mut self, tr: &TraitRef, depth: u32) -> bool {
        let object = tr.self_ty();
        if !matches!(self.kind(object), TyKind::Dyn(_)) || self.is_open_beside_impl(tr, depth) {
            return false;
        }
        let bounds = self.bounds_of(object);
        let Some(Answer::Yes(Selection::Bound(b))) = self.select_bound(&bounds, tr) else {
            return false;
        };
        let known = |s: &mut Self| {
            let ours = s.infer.resolve_args(&mut s.sema.tys, &tr.args);
            let bound = s.infer.resolve_args(&mut s.sema.tys, &b.args);
            (ours, bound)
        };
        let before = known(self);
        self.unify_trait(&b, tr) && known(self) != before
    }

    /// How code here calls a function with this signature: as an unsafe one if it does not enable
    /// all features of the function (Reference,
    /// `attributes.codegen.target_feature.safety-restrictions`).
    pub fn call_kind(&mut self, sig: &Sig) -> CallKind {
        let mut call = sig.call;
        if !sig.features.is_empty() {
            let around = self.item.as_ref().map(|(def, _)| *def);
            let around = around.and_then(|def| self.sema.def_info(def).ok());
            call.is_unsafe |= !around.is_some_and(|f| f.sig.features.include(&sig.features));
        }
        call
    }

    /// How a function or a function pointer of the type `ty` is called, and its signature.
    pub fn function(&mut self, ty: Ty) -> Option<(CallKind, Callable)> {
        let (call, (params, ret)) = match self.kind(ty) {
            TyKind::FnDef(def, args) => {
                let info = self.sema.def_info(def).ok()?;
                (
                    self.call_kind(&info.sig),
                    self.instantiate_sig(&info.sig, &args),
                )
            }
            TyKind::FnPtr(f) => (f.call, (f.params.clone(), f.ret)),
            _ => return None,
        };
        let kind = FnKind::Fn;
        Some((call, Callable { kind, params, ret }))
    }

    /// The signature that the function traits give `ty`. `params` chooses among several bounds.
    pub fn callable(&mut self, ty: Ty, params: Option<&[Ty]>, depth: u32) -> Answer<Callable> {
        match self.callable_without_impl(ty, params, depth) {
            Some(answer) => answer,
            None if matches!(self.kind(ty), TyKind::Adt(..)) => self.callable_impl(ty, depth),
            None => Answer::No,
        }
    }

    /// The same for the types of which the language or a bound tells it.
    fn callable_without_impl(
        &mut self,
        ty: Ty,
        params: Option<&[Ty]>,
        depth: u32,
    ) -> Option<Answer<Callable>> {
        let ty = self.shallow(ty);
        if self.is_call_too_deep(ty, depth) {
            return Some(Answer::Maybe);
        }
        Some(match self.kind(ty) {
            TyKind::Var(_) => Answer::Maybe,
            TyKind::Closure(id, args) => match self.closure_callable(id, &args) {
                Some(c) => Answer::Yes(c),
                None => Answer::Maybe,
            },
            // Even where the features are on (Reference,
            // `attributes.codegen.target_feature.fn-traits`).
            TyKind::FnDef(def, _)
                if self
                    .sema
                    .def_info(def)
                    .is_ok_and(|f| !f.sig.features.is_empty()) =>
            {
                Answer::No
            }
            TyKind::FnDef(..) | TyKind::FnPtr(_) => match self.function(ty) {
                // A call gives a value, so its type has a size.
                Some((call, sig)) if call.has_fn_traits() && !self.is_unsized(sig.ret) => {
                    Answer::Yes(sig)
                }
                _ => Answer::No,
            },
            TyKind::Ref(mutable, inner) => match self.callable(inner, params, depth + 1) {
                Answer::Yes(c) => match c.kind.behind(mutable) {
                    Some(kind) => Answer::Yes(Callable { kind, ..c }),
                    None => Answer::No,
                },
                other => other,
            },
            TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.lang.boxed => {
                match args[0].ty() {
                    Some(inner) => self.callable(inner, params, depth + 1),
                    None => Answer::No,
                }
            }
            _ => Answer::Yes(self.bound_callable(ty, Family::Plain, params, depth)?),
        })
    }

    /// The signature that a bound of `ty` gives for the traits of `family`.
    fn bound_callable(
        &mut self,
        ty: Ty,
        family: Family,
        params: Option<&[Ty]>,
        depth: u32,
    ) -> Option<Callable> {
        for p in self.bounds_for(ty) {
            let Pred::Fn(f) = p else {
                continue;
            };
            if f.family != family || f.callee != ty && !self.probe(|s| s.unify(f.callee, ty)) {
                continue;
            }
            let normal = |&p| self.normalize_at(p, depth + 1);
            let own: Vec<Ty> = f.params.iter().map(normal).collect();
            let fits = |ps: &[Ty]| self.probe(|s| s.infer.unify_list(&mut s.sema.tys, &own, ps));
            if params.is_none_or(fits) {
                return Some(Callable {
                    kind: f.kind,
                    ret: self.normalize_at(f.ret, depth + 1),
                    params: own,
                });
            }
        }
        None
    }

    /// The signature that the `AsyncFn` traits give `ty`. They hold for async closures, and for
    /// functions and other closures whose result is a future.
    pub fn async_callable(
        &mut self,
        ty: Ty,
        params: Option<&[Ty]>,
        depth: u32,
    ) -> Answer<AsyncCallable> {
        let ty = self.shallow(ty);
        if self.is_call_too_deep(ty, depth) {
            return Answer::Maybe;
        }
        match self.kind(ty) {
            TyKind::Var(_) => return Answer::Maybe,
            TyKind::Closure(id, args) => {
                if let Some(c) = self.async_closure(id, &args) {
                    return Answer::Yes(c);
                }
            }
            TyKind::Ref(mutable, inner) => {
                return match self.async_callable(inner, params, depth + 1) {
                    Answer::Yes(c) => match c.kind.behind(mutable) {
                        Some(kind) => Answer::Yes(AsyncCallable {
                            kind,
                            owned: c.lent,
                            ..c
                        }),
                        None => Answer::No,
                    },
                    other => other,
                };
            }
            TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.lang.boxed => {
                return match args[0].ty() {
                    Some(inner) => self.async_callable(inner, params, depth + 1),
                    None => Answer::No,
                };
            }
            _ => {}
        }
        if let Some(c) = self.bound_callable(ty, Family::Async, params, depth) {
            let tuple = self.sema.tys.tuple(c.params.clone());
            let args: Args = Rc::new([Arg::Ty(ty), Arg::Ty(tuple)]);
            let mut future = |trait_id, name: &str| {
                let name = self.sema.tys.symbol(name);
                let proj = TyKind::Proj(trait_id, name, Rc::clone(&args));
                self.sema.tys.mk(proj)
            };
            return Answer::Yes(AsyncCallable {
                lent: future(ASYNC_FN_MUT, "CallRefFuture"),
                owned: future(ASYNC_FN_ONCE, "CallOnceFuture"),
                kind: c.kind,
                params: c.params,
                output: c.ret,
            });
        }
        if !matches!(
            self.kind(ty),
            TyKind::FnDef(..) | TyKind::FnPtr(_) | TyKind::Closure(..)
        ) {
            return Answer::No;
        }
        let c = match self.callable(ty, params, depth) {
            Answer::Yes(c) => c,
            Answer::Maybe => return Answer::Maybe,
            Answer::No => return Answer::No,
        };
        let Some(trait_id) = self.lang.future else {
            return Answer::No;
        };
        let args: Args = Rc::new([Arg::Ty(c.ret)]);
        let goal = TraitRef {
            trait_id,
            args: Rc::clone(&args),
        };
        if self.holds(&Pred::Trait(goal), depth + 1) == Holds::No {
            return Answer::No;
        }
        let name = self.sema.tys.symbol("Output");
        let output = self.sema.tys.mk(TyKind::Proj(trait_id, name, args));
        Answer::Yes(AsyncCallable {
            kind: c.kind,
            params: c.params,
            output: self.normalize_at(output, depth + 1),
            lent: c.ret,
            owned: c.ret,
        })
    }

    /// The signature of a type with an impl of a function trait.
    fn callable_impl(&mut self, ty: Ty, depth: u32) -> Answer<Callable> {
        let lang = Rc::clone(&self.lang);
        let [.., (_, once)] = lang.callable;
        for (kind, trait_id) in lang.callable {
            let (Some(trait_id), Some(once)) = (trait_id, once) else {
                return Answer::No;
            };
            let args: Args = [Arg::Ty(ty), Arg::Ty(self.fresh())].into();
            let goal = TraitRef { trait_id, args };
            let idx = match self.select(&goal, depth + 1) {
                Answer::Yes(Selection::Impl(idx)) => idx,
                Answer::Maybe => return Answer::Maybe,
                _ => continue,
            };
            let Some(impl_args) = self.match_impl(idx, &goal) else {
                continue;
            };
            for p in self.impl_bounds(idx, &impl_args) {
                self.require(p, depth + 1);
            }
            let params = goal.args[1].ty().map(|t| self.shallow(t));
            let Some(TyKind::Tuple(params)) = params.map(|t| self.kind(t)) else {
                continue;
            };
            let output = self.sema.tys.symbol("Output");
            let ret = TyKind::Proj(once, output, goal.args);
            let ret = self.sema.tys.mk(ret);
            return Answer::Yes(Callable {
                kind,
                params: params.to_vec(),
                ret: self.normalize_at(ret, depth + 1),
            });
        }
        Answer::No
    }

    /// The most general trait of `family` that the closure implements. Before the end of the
    /// body that makes the closure, it can be each of them.
    fn closure_kind(&self, id: u32, family: Family) -> FnKind {
        match self.sema.defs.closures.get(&id) {
            Some(c) if family == Family::Plain && c.is_lending => FnKind::FnOnce,
            Some(c) => c.kind,
            None => FnKind::Fn,
        }
    }

    fn closure_callable(&mut self, id: u32, args: &Args) -> Option<Callable> {
        let c = self.closure_sig(id, args)?;
        Some(Callable {
            kind: self.closure_kind(id, Family::Plain),
            params: c.params,
            ret: match c.futures {
                Some(f) => self
                    .sema
                    .tys
                    .mk(TyKind::Coroutine(f.owned, Rc::clone(args))),
                None => c.ret,
            },
        })
    }

    /// How the closure is called if it is an async one.
    pub fn async_closure(&mut self, id: u32, args: &Args) -> Option<AsyncCallable> {
        let c = self.closure_sig(id, args)?;
        let f = c.futures?;
        let mut future = |id| self.sema.tys.mk(TyKind::Coroutine(id, Rc::clone(args)));
        Some(AsyncCallable {
            lent: future(f.lent),
            owned: future(f.owned),
            kind: self.closure_kind(id, Family::Async),
            params: c.params,
            output: c.ret,
        })
    }

    /// Whether the callee is a closure of this body, or a pointer to one.
    fn is_open_closure(&self, callee: Ty) -> bool {
        match self.kind(self.shallow(callee)) {
            TyKind::Closure(id, _) => self.closures.contains_key(&id),
            TyKind::Ref(_, t) => self.is_open_closure(t),
            TyKind::Adt(AdtId::Generic(g), args) if Some(g) == self.lang.boxed => {
                args[0].ty().is_some_and(|t| self.is_open_closure(t))
            }
            _ => false,
        }
    }

    /// The signature of a closure of this body, or of one that is checked already.
    pub fn closure_sig(&mut self, id: u32, args: &[Arg]) -> Option<ClosureSig> {
        if let Some(c) = self.closures.get(&id) {
            return Some(c.clone());
        }
        let c = Rc::clone(self.sema.defs.closures.get(&id)?);
        let mut subst = |t: Ty| {
            let t = self.sema.tys.subst(t, args);
            self.normalize(t)
        };
        Some(ClosureSig {
            params: c.params.iter().map(|&p| subst(p)).collect(),
            ret: subst(c.ret),
            futures: c.futures,
            // Only the body with the closure makes a pointer that has no type yet.
            binds: OwnLifetimes::default(),
        })
    }

    /// The types that a checked closure captures.
    fn captured(&mut self, id: u32, args: &[Arg]) -> Vec<Ty> {
        let Some(c) = self.sema.defs.closures.get(&id).cloned() else {
            return Vec::new();
        };
        let types = c.captures.iter().map(|c| c.field_ty(&mut self.sema.tys));
        let types: Vec<Ty> = types.collect();
        let subst = |t: Ty| {
            let t = self.sema.tys.subst(t, args);
            self.normalize(t)
        };
        types.into_iter().map(subst).collect()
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
        if id == self.lang.discriminant_kind {
            return Some(Some(Vec::new()));
        }
        if id == self.lang.unpin && matches!(self.kind(ty), TyKind::Coroutine(..)) {
            return Some(None);
        }
        if id == self.lang.fn_ptr {
            return match self.kind(ty) {
                TyKind::Param(..) | TyKind::Proj(..) | TyKind::Opaque(..) => None,
                kind => Some(matches!(kind, TyKind::FnPtr(_)).then(Vec::new)),
            };
        }
        if self.sema.traits[tr.trait_id.0 as usize].decl.is_alias {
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
                TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(_) | TyKind::Coroutine(..) => {
                    holds(false)
                }
                // See `structural_impl`.
                TyKind::Closure(id, _) if self.closures.contains_key(&id) => None,
                TyKind::Closure(id, args) => {
                    let captured = self.captured(id, &args);
                    Some(Some(self.each(tr.trait_id, &captured)))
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
    fn structural_impl(&mut self, tr: &TraitRef, ty: Ty) -> Answer<Selection> {
        let id = Some(tr.trait_id);
        let clones = id == self.lang.clone || id == self.lang.trivial_clone;
        let nested = match self.kind(ty) {
            // The end of the body tells what the closure captures.
            TyKind::Closure(i, _)
                if (clones || id == self.lang.copy) && self.closures.contains_key(&i) =>
            {
                return Answer::Maybe;
            }
            TyKind::Closure(i, args) if clones => {
                let captured = self.captured(i, &args);
                self.each(tr.trait_id, &captured)
            }
            TyKind::FnDef(..) | TyKind::FnPtr(_) | TyKind::Never if clones => Vec::new(),
            TyKind::Tuple(ts) if clones => self.each(tr.trait_id, &ts),
            TyKind::Coroutine(..) if id == self.lang.future => Vec::new(),
            _ => return Answer::No,
        };
        Answer::Yes(Selection::Builtin(nested))
    }

    /// The function pointer type of a function item.
    pub fn fn_ptr_of(&mut self, ty: Ty) -> Option<Ty> {
        let TyKind::FnDef(def, args) = self.kind(ty) else {
            return None;
        };
        let info = self.sema.def_info(def).ok()?;
        let binds = self.sema.binds_of_fn(def).ok()?;
        let call = self.call_kind(&info.sig);
        let pointer = self.sema.tys.mk(TyKind::FnPtr(Rc::new(FnPtrTy {
            params: info.sig.params.clone(),
            ret: info.sig.ret,
            call,
            binds,
        })));
        let pointer = self.sema.tys.subst(pointer, &args);
        Some(self.normalize(pointer))
    }

    /// The type that an impl gives the `impl Trait` type `i` in the signature of a method of its
    /// trait.
    fn trait_opaque(&mut self, def: DefId, i: u32, args: &Args, depth: u32) -> Projected {
        let Def::Trait(trait_id, item) = self.sema.def(def) else {
            return Projected::Rigid;
        };
        let Ok(info) = self.sema.trait_info(trait_id) else {
            return Projected::No;
        };
        let own = info.generics.params.len();
        let tr = TraitRef {
            trait_id,
            args: args[..own].into(),
        };
        if self.is_var(tr.self_ty()) || self.is_too_deep(&Pred::Trait(tr.clone()), depth) {
            return Projected::Maybe;
        }
        let idx = match self.select(&tr, depth + 1) {
            Answer::Yes(Selection::Impl(idx)) => idx,
            Answer::Maybe => return Projected::Maybe,
            _ => return Projected::Rigid,
        };
        let name = self.sema.trait_item_name(trait_id, item);
        // Without a method in the impl, the one of the trait keeps its type to itself.
        let Some(given) = self.sema.impl_item(idx, &name) else {
            return Projected::Rigid;
        };
        let Some(mut impl_args) = self.match_impl(idx, &tr) else {
            return Projected::No;
        };
        for p in self.impl_bounds(idx, &impl_args) {
            self.require(p, depth + 1);
        }
        impl_args.extend(args[own..].iter().copied());
        let given = self.sema.def_id(Def::ImplItem(idx, given));
        let (declared, given) = (self.sema.def_info(def), self.sema.def_info(given));
        let (Ok(declared), Ok(given)) = (declared, given) else {
            return Projected::No;
        };
        let vars: Vec<Ty> = declared.opaques.iter().map(|_| self.fresh()).collect();
        let ret = self.sema.tys.subst(declared.sig.ret, args);
        let mut reveal = RevealOpaque::new(def, vars.clone());
        let ret = self.sema.tys.fold(ret, &mut reveal);
        let given = self.sema.tys.subst(given.sig.ret, &impl_args);
        let (ret, given) = (
            self.normalize_at(ret, depth + 1),
            self.normalize_at(given, depth + 1),
        );
        match self.unify(ret, given) {
            true => Projected::Ty(self.shallow(vars[i as usize])),
            false => Projected::No,
        }
    }

    /// What the projection `proj` stands for.
    pub fn project(&mut self, proj: Ty, depth: u32) -> Projected {
        self.at_depth(depth, |s| s.find_projection(proj, depth))
    }

    fn find_projection(&mut self, proj: Ty, depth: u32) -> Projected {
        let (trait_id, name, args) = match self.kind(proj) {
            TyKind::Proj(trait_id, name, args) => (trait_id, name, args),
            TyKind::Opaque(def, i, args) => return self.trait_opaque(def, i, &args, depth),
            _ => return Projected::Ty(proj),
        };
        if self.sema.tys.has(proj, HAS_ERROR) {
            return Projected::Ty(self.sema.tys.error);
        }
        let Some(self_ty) = args[0].ty() else {
            return Projected::No;
        };
        if self.is_var(self_ty) || self.is_type_too_deep(proj, depth) {
            return Projected::Maybe;
        }
        let is_async = is_async_call(trait_id);
        let result = if is_async || Some(trait_id) == self.lang.fn_once() {
            let params = args.get(1).and_then(Arg::ty).map(|t| self.kind(t));
            let params = match &params {
                Some(TyKind::Tuple(ts)) => Some(&ts[..]),
                _ => None,
            };
            if is_async {
                let found = self.async_callable(self_ty, params, depth + 1);
                Some(found.map(|c| match trait_id {
                    ASYNC_FN_MUT => c.lent,
                    _ => c.owned,
                }))
            } else {
                let found = self.callable_without_impl(self_ty, params, depth + 1);
                found.map(|found| found.map(|c| c.ret))
            }
        } else {
            None
        };
        if let Some(result) = result {
            return match result {
                Answer::Yes(t) if self.shallow(t) == self.shallow(proj) => Projected::Rigid,
                Answer::Yes(t) => Projected::Ty(t),
                Answer::Maybe => Projected::Maybe,
                Answer::No => Projected::No,
            };
        }
        let Ok(info) = self.sema.trait_info(trait_id) else {
            return Projected::No;
        };
        let count = info.generics.params.len();
        let given = self.infer.resolve_args(&mut self.sema.tys, &args[count..]);
        let (scope, own) = (self.scope_bounds(self_ty), self.bounds_of(self_ty));
        for (is_own, bounds) in [(false, &scope[..]), (true, &own[..])] {
            let mut found: Vec<(Ty, Ty)> = Vec::new();
            for p in bounds {
                let &Pred::Proj(q, ty) = p else { continue };
                let is_named = matches!(self.sema.tys.kind(q), TyKind::Proj(t, n, _) if (*t, *n) == (trait_id, name));
                if !is_named || found.contains(&(q, ty)) {
                    continue;
                }
                let matched = self.probe(|s| {
                    let fits = s.is_projection_of(q, proj);
                    fits.then(|| s.infer.resolve_args(&mut s.sema.tys, &given))
                });
                match matched {
                    Some(own) if own == given => found.push((q, ty)),
                    // The bound does not decide the arguments of the associated type itself.
                    Some(_) => return Projected::Maybe,
                    None => {}
                }
            }
            // Without variables all of them are for the projection. No type has it if they differ.
            let is_open = found.len() > 1 && self.args_open(&args);
            match found[..] {
                [] => {}
                [(q, ty), ..] if !is_open => {
                    self.is_projection_of(q, proj);
                    let args = args[..count].into();
                    let tr = TraitRef { trait_id, args };
                    if is_own && self.object_fits(&tr, depth) == Holds::No {
                        // That is the error.
                        self.require(Pred::Trait(tr), depth + 1);
                    }
                    return Projected::Ty(self.normalize_at(ty, depth + 1));
                }
                _ => return Projected::Maybe,
            }
        }
        let tr = TraitRef {
            trait_id,
            args: args[..count].into(),
        };
        match self.select(&tr, depth + 1) {
            Answer::Yes(Selection::Bound(b)) => {
                self.unify_trait(&b, &tr);
                Projected::Rigid
            }
            Answer::Yes(Selection::Impl(idx)) => {
                let Some(impl_args) = self.match_impl(idx, &tr) else {
                    return Projected::No;
                };
                let Some(owner) = self.assoc_owner((idx, impl_args), name, &tr) else {
                    return Projected::Rigid;
                };
                let (idx, mut impl_args) = owner;
                let Some(ty) = self.sema.impl_assoc(idx, name) else {
                    return Projected::No;
                };
                let bounds = self.impl_bounds(idx, &impl_args);
                impl_args.extend(args[count..].iter().copied());
                let ty = self.sema.tys.subst(ty, &impl_args);
                let ty = self.resolve(ty);
                if self.sema.tys.has(ty, HAS_VAR) {
                    // The bounds can tell the parameters that the header leaves open.
                    self.settle(bounds, depth + 1);
                } else {
                    bounds.into_iter().for_each(|p| self.require(p, depth + 1));
                }
                Projected::Ty(self.normalize_at(ty, depth + 1))
            }
            Answer::Yes(Selection::Builtin(_)) if Some(trait_id) == self.lang.pointee => {
                self.metadata_ty(self_ty)
            }
            Answer::Yes(Selection::Builtin(_)) if Some(trait_id) == self.lang.discriminant_kind => {
                self.discriminant_ty(self_ty)
            }
            Answer::Yes(Selection::Builtin(_)) => match self.kind(self_ty) {
                TyKind::Coroutine(id, args) if Some(trait_id) == self.lang.future => {
                    match self.closure_sig(id, &args) {
                        Some(c) => Projected::Ty(c.ret),
                        None => Projected::Maybe,
                    }
                }
                TyKind::FnDef(..) => match self.fn_ptr_of(self_ty) {
                    Some(ptr) => {
                        let mut args = args.to_vec();
                        args[0] = Arg::Ty(ptr);
                        let proj = TyKind::Proj(trait_id, name, args.into());
                        let proj = self.sema.tys.mk(proj);
                        self.project(proj, depth + 1)
                    }
                    None => Projected::No,
                },
                _ => Projected::No,
            },
            Answer::Maybe => Projected::Maybe,
            Answer::No => Projected::No,
        }
    }

    /// The type of the discriminants of `ty`.
    fn discriminant_ty(&mut self, ty: Ty) -> Projected {
        let kind = match self.kind(ty) {
            TyKind::Param(..) | TyKind::Proj(..) | TyKind::Opaque(..) => return Projected::Rigid,
            TyKind::Adt(id, _) => match self.sema.adt_decl(id) {
                Ok(decl)
                    if matches!(
                        decl.kind,
                        GenericTypeKind::Adt {
                            body: AdtBody::Enum(_),
                            ..
                        }
                    ) =>
                {
                    decl.repr.int_tag.unwrap_or(IntKind::Isize)
                }
                _ => IntKind::U8,
            },
            TyKind::Coroutine(..) => IntKind::U32,
            _ => IntKind::U8,
        };
        Projected::Ty(self.sema.tys.int(kind))
    }

    pub fn normalize(&mut self, ty: Ty) -> Ty {
        self.normalize_at(ty, self.depth)
    }

    fn is_defining(&self, alias: DefId) -> bool {
        self.defining.iter().any(|d| d.alias == alias)
    }

    /// The variable for the `impl Trait` type `i` of an alias that the body defines.
    fn defined_type(&mut self, alias: DefId, i: u32, args: Args) -> Ty {
        let found = self.defining.iter_mut().find(|d| d.alias == alias);
        found.map_or(self.sema.tys.error, |d| {
            d.args.get_or_insert(args);
            d.types[i as usize]
        })
    }

    /// `ty` with each projection replaced by its type, by a variable for one that is still
    /// open, or by itself if only an instance decides it.
    fn normalize_at(&mut self, ty: Ty, depth: u32) -> Ty {
        if !self.sema.tys.has(ty, HAS_PROJ | HAS_OPAQUE) {
            return ty;
        }
        let ty = self.normalize_parts(ty, depth);
        match self.sema.tys.kind(ty).clone() {
            TyKind::Proj(..) => {}
            TyKind::Opaque(def, i, args) if self.is_defining(def) => {
                return self.defined_type(def, i, args);
            }
            TyKind::Opaque(def, i, args) if self.reveals => {
                if self.is_type_too_deep(ty, depth) {
                    return ty;
                }
                return match self.sema.opaque_ty(def, i, &args) {
                    Ok(t) => self.normalize_at(t, depth + 1),
                    Err(_) => ty,
                };
            }
            TyKind::Opaque(def, ..) if matches!(self.sema.def(def), Def::Trait(..)) => {}
            _ => return ty,
        }
        let key = self.resolve(ty);
        if let Some(&to) = self.projections.get(&Exact(key)) {
            return to;
        }
        if let Some(t) = self.infer.projected(key) {
            return self.shallow(t);
        }
        let before = (self.pending.len(), self.sized.len());
        let to = match self.project(ty, depth) {
            Projected::Ty(t) => t,
            Projected::Rigid | Projected::No => return ty,
            Projected::Maybe => {
                let var = self.fresh();
                self.require(Pred::Proj(ty, var), depth);
                var
            }
        };
        let known = self.resolve(to);
        if self.is_settled(key, known, before, depth) {
            self.projections.insert(Exact(key), known);
            return known;
        }
        self.infer.set_projected(key, to);
        to
    }

    /// Whether the projection `from` is the type `to` in every context: neither has variables,
    /// and the obligations from the given numbers on, which are those of the impl, hold. They are
    /// done then.
    fn is_settled(&mut self, from: Ty, to: Ty, first: (usize, usize), depth: u32) -> bool {
        let tys = &self.sema.tys;
        // The captures of the closures in the body that is checked are not known yet.
        let can_change = match self.closures.is_empty() {
            true => HAS_VAR,
            false => HAS_VAR | HAS_LOCAL,
        };
        if tys.has(from, can_change) || tys.has(to, can_change) || self.overflow.is_some() {
            return false;
        }
        let outer = core::mem::replace(&mut self.reached, usize::MAX);
        let goals = self.pending[first.0..].iter().map(|o| o.pred.clone());
        let goals: Vec<Pred> = goals.collect();
        let sized: Vec<Ty> = self.sized[first.1..].iter().map(|(t, _)| *t).collect();
        let hold = sized.iter().all(|&t| !self.is_unsized(t))
            && goals.iter().all(|p| self.holds(p, depth + 1) == Holds::Yes);
        // An answer can rely on a goal that is being evaluated.
        let is_settled = hold && self.reached == usize::MAX;
        self.reached = self.reached.min(outer);
        if is_settled {
            self.pending.truncate(first.0);
            self.sized.truncate(first.1);
        }
        is_settled
    }

    /// Whether the normalized type has a projection that no impl and no bound gives a type.
    pub(super) fn lacks_type(&mut self, ty: Ty) -> bool {
        if !self.sema.tys.has(ty, HAS_PROJ) {
            return false;
        }
        let kind = self.kind(ty);
        if matches!(kind, TyKind::Proj(..)) && matches!(self.project(ty, 0), Projected::No) {
            return true;
        }
        let parts = Replace::parts_of(&kind).types;
        parts.iter().any(|(t, _)| self.lacks_type(*t))
    }

    fn normalize_parts(&mut self, ty: Ty, depth: u32) -> Ty {
        let kind = self.sema.tys.kind(ty).clone();
        let mut replace = Replace::parts_of(&kind);
        for (from, to) in replace.types.iter_mut() {
            *to = self.normalize_at(*from, depth);
        }
        for (from, to) in replace.consts.iter_mut() {
            *to = self.normalize_const(*from);
        }
        let to = self.sema.tys.fold_parts(ty, &mut replace);
        self.with_places(ty, to)
    }

    /// `c` with the value of an expression. [`Sema::check_type_constants`] reports its error.
    fn normalize_const(&mut self, c: Const) -> Const {
        self.sema.evaluated(c).unwrap_or(Const::Error)
    }

    pub fn normalize_args(&mut self, args: &[Arg]) -> Vec<Arg> {
        args.iter()
            .map(|a| match a {
                Arg::Ty(t) => Arg::Ty(self.normalize(*t)),
                Arg::Const(c) => Arg::Const(self.normalize_const(*c)),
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
            Pred::Fn(f) => {
                let callee = self.normalize(f.callee);
                let params = f.params.iter().map(|&p| self.normalize(p)).collect();
                let ret = self.normalize(f.ret);
                f.with(&self.sema.tys, callee, params, ret)
            }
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

    /// Requires what the declarations of the types in `ty` demand of their arguments.
    pub fn well_formed(&mut self, ty: Ty) -> Res<()> {
        let kind = self.kind(ty);
        match &kind {
            TyKind::Adt(id, args) if !args.is_empty() => {
                let preds = self.sema.adt_preds(*id)?;
                self.require_all(&preds, args);
            }
            TyKind::Array(t, _) | TyKind::Slice(t) => self.require_sized(*t),
            TyKind::Proj(trait_id, name, args) if !is_async_call(*trait_id) => {
                let count = self.sema.trait_info(*trait_id)?.generics.params.len();
                let tr = TraitRef {
                    trait_id: *trait_id,
                    args: args[..count].into(),
                };
                let goal = self.normalize_goal(&Pred::Trait(tr));
                self.require(goal, 0);
                // What the trait demands of its parameters can tell which types they are.
                for of in [None, Some(*name)] {
                    let clauses = self.sema.trait_clauses(*trait_id, of)?;
                    let preds = clauses.own().0.iter().map(|p| p.pred.clone());
                    self.require_all(&preds.collect::<Vec<Pred>>(), args);
                }
            }
            TyKind::Tuple(ts) => {
                let all_but_last = ts.iter().rev().skip(1);
                all_but_last.for_each(|&t| self.require_sized(t));
            }
            TyKind::Dyn(d) => {
                if let Some(message) = self.sema.object_error(d)? {
                    return Err(RustError::new(Phase::Sema, self.span, message));
                }
            }
            _ => {}
        }
        let mut inner = Vec::new();
        parts(&kind, &mut |t| inner.push(t));
        inner.into_iter().try_for_each(|t| self.well_formed(t))
    }

    pub fn cannot_decide(&mut self, o: &Obligation) -> RustError {
        let goal = self.show_pred(&o.pred);
        let message = alloc::format!("type annotations needed: cannot satisfy `{goal}`");
        RustError::new(Phase::Sema, o.span, message)
    }

    /// An error for the first of the goals that nothing decides although their types are known.
    pub fn undecided(&mut self) -> Option<RustError> {
        let open = core::mem::take(&mut self.waiting);
        open.first().map(|o| self.cannot_decide(o))
    }

    /// Works on the obligations until none gets further. In the body that is checked, one that
    /// does not hold is an error of the code that needs it, and the code that asks goes on.
    pub fn meet_goals(&mut self) -> Res<()> {
        while let Err(error) = self.solve() {
            self.note(error)?;
        }
        Ok(())
    }

    /// Notes an error after which the check of the body goes on. It is the answer for a trial, and
    /// for a check that ends with its first error. A call and what is written in it can need the
    /// same. One that only follows from another error is left out.
    pub fn note(&mut self, error: RustError) -> Res<()> {
        self.no_overflow()?;
        match &mut self.errors {
            Some(errors) if self.trials == 0 && errors.len() < MAX_ERRORS => {
                let is_same =
                    |e: &RustError| e.message == error.message && e.span.overlaps(error.span);
                if error.is_consequence {
                    self.sema.left_out.get_or_insert(error);
                } else if !errors.iter().any(is_same) {
                    errors.push(error);
                }
                Ok(())
            }
            _ => Err(error),
        }
    }

    /// Works on the obligations until none gets further, or until one does not hold.
    pub fn solve(&mut self) -> Res<()> {
        for _ in 0..512 {
            let mut progress = false;
            // What a goal needs comes before the goals after it, so that endless nesting reaches
            // the recursion limit first.
            let mut open = core::mem::take(&mut self.pending);
            open.reverse();
            while let Some(o) = open.pop() {
                self.no_overflow()?;
                if !o.stalled.is_empty() && !o.stalled.iter().any(|&v| self.infer.is_known(v)) {
                    self.pending.push(o);
                    continue;
                }
                let before = self.pending.len();
                let outer = core::mem::replace(&mut self.span, o.span);
                let pred = self.infer.resolve_pred(&mut self.sema.tys, &o.pred);
                let (answer, form) = self.work_on(&pred, &o);
                self.span = outer;
                self.no_overflow()?;
                match answer {
                    Answer::Yes(nested) => {
                        progress = true;
                        if let Pred::Fn(f) = &o.pred
                            && self.is_open_closure(f.callee)
                        {
                            // What the closure does with its captures decides.
                            self.waiting.push(o.clone());
                        }
                        for pred in nested {
                            self.require_at(pred, o.span, o.depth + 1);
                        }
                        let above = match form {
                            Some(form) => Some(Rc::new(Above {
                                form,
                                above: o.above,
                            })),
                            None => o.above,
                        };
                        for n in self.pending.drain(before..).rev() {
                            open.push(Obligation {
                                depth: n.depth.max(o.depth + 1),
                                span: o.span,
                                above: above.clone(),
                                ..n
                            });
                        }
                    }
                    Answer::Maybe => {
                        self.pending.truncate(before);
                        let stalled = self.stalled_on(&pred);
                        match pred.has(&self.sema.tys, HAS_VAR) {
                            true => self.pending.push(Obligation { stalled, ..o }),
                            false => self.waiting.push(o),
                        }
                    }
                    Answer::No => {
                        // The other goals can still tell types.
                        self.pending.extend(open.into_iter().rev());
                        let (pred, is_held) = self.unmet_part(pred);
                        if let Some(e) = self.unmet_kind(&pred, o.span) {
                            return Err(e);
                        }
                        if let Some(e) = self.unmet_question(&pred, o.span) {
                            return Err(e);
                        }
                        return Err(self.unmet(&pred, is_held, o.span));
                    }
                }
            }
            if !progress {
                return Ok(());
            }
        }
        let msg = "overflow evaluating the bounds of the body";
        let error = RustError::new(Phase::Sema, self.span, msg);
        self.overflow = Some(error.clone());
        Err(error)
    }

    /// Takes a step with the goal `p` of `o`. The result has the form of the goal if that has
    /// variables.
    fn work_on(&mut self, p: &Pred, o: &Obligation) -> (Answer<Vec<Pred>>, Option<Pred>) {
        if self.is_too_deep(p, o.depth) {
            return (Answer::Maybe, None);
        }
        if p.has(&self.sema.tys, HAS_ERROR) {
            // The types that it would tell are erroneous as well.
            let error = self.sema.tys.error;
            match p {
                Pred::Trait(_) => {}
                Pred::Proj(_, ty) => {
                    self.unify(*ty, error);
                }
                Pred::Fn(f) => {
                    self.unify(f.ret, error);
                }
            }
            return (Answer::Yes(Vec::new()), None);
        }
        // The signature of a closure of this body can have variables.
        let is_open = p.has(&self.sema.tys, HAS_VAR | HAS_LOCAL);
        if let Pred::Trait(tr) = p
            && (!is_open || self.is_auto(tr))
        {
            let answer = match self.trait_holds(tr, 0) {
                Holds::Yes => Answer::Yes(Vec::new()),
                Holds::Maybe => Answer::Maybe,
                Holds::No => Answer::No,
            };
            return (answer, None);
        }
        let form = is_open
            .then(|| self.infer.form(&mut self.sema.tys, p))
            .flatten();
        // A goal that needs one of its own form for other variables needs another for these, and
        // so on, unless something else tells which types they are.
        let mut above = o.above.as_deref();
        while let Some(a) = above {
            if form.as_ref() == Some(&a.form) {
                return (Answer::Maybe, None);
            }
            above = a.above.as_deref();
        }
        (self.advance(p, o.depth), form)
    }

    /// The limit of the crate whose code is checked.
    pub(super) fn limit(&self) -> RecursionLimit {
        let krate = self.krate.as_ref();
        krate.map_or_else(|| self.sema.limit(), |krate| krate.limit)
    }

    /// The error of what nests too deep, which explains all that follow.
    pub(super) fn no_overflow(&self) -> Res<()> {
        self.overflow.clone().map_or(Ok(()), Err)
    }

    /// Whether there are already as many steps as the crate allows. No answer counts after that.
    pub(super) fn exceeds(&mut self, depth: usize, text: impl FnOnce(&mut Self) -> String) -> bool {
        if self.overflow.is_none() && !self.limit().allows(depth) {
            let e = RustError::new(Phase::Sema, self.span, text(self));
            self.sema.more_errors.push(e.clone());
            self.overflow = Some(e);
            // Other instances can need as many more.
            self.sema.nests_too_deep |= self.reveals;
        }
        self.overflow.is_some()
    }

    pub(super) fn is_too_deep(&mut self, goal: &Pred, depth: u32) -> bool {
        self.exceeds(depth as usize + 1, |s| {
            let goal = s.show_pred(goal);
            alloc::format!("overflow evaluating the requirement `{goal}`")
        })
    }

    fn is_type_too_deep(&mut self, ty: Ty, depth: u32) -> bool {
        self.exceeds(depth as usize + 1, |s| {
            let ty = s.sema.show_ty(ty);
            alloc::format!("overflow normalizing the type `{ty}`")
        })
    }

    fn is_call_too_deep(&mut self, callee: Ty, depth: u32) -> bool {
        self.exceeds(depth as usize + 1, |s| {
            let callee = s.sema.show_ty(callee);
            alloc::format!("overflow evaluating whether `{callee}` can be called")
        })
    }

    fn stalled_on(&self, p: &Pred) -> Vec<OpenVar> {
        let mut out = Vec::new();
        let tys = &self.sema.tys;
        let mut add = |arg: Arg| self.infer.open_vars(tys, arg, &mut out);
        match p {
            Pred::Trait(t) => t.args.iter().copied().for_each(add),
            Pred::Proj(p, _) => add(Arg::Ty(*p)),
            Pred::Fn(f) => add(Arg::Ty(f.callee)),
        }
        out
    }
}

/// Replaces the types and constants of which a type consists.
pub(super) struct Replace {
    pub types: Vec<(Ty, Ty)>,
    pub consts: Vec<(Const, Const)>,
    memo: Memo,
}

impl Replace {
    fn of(types: Vec<(Ty, Ty)>) -> Self {
        Self {
            types,
            consts: Vec::new(),
            memo: Memo::default(),
        }
    }

    /// Each part of `kind`, as its own replacement.
    pub fn parts_of(kind: &TyKind) -> Self {
        let mut out = Self::of(Vec::new());
        all_parts(kind, &mut |part| match part {
            Arg::Ty(t) if !out.types.iter().any(|(from, _)| from.is(t)) => out.types.push((t, t)),
            Arg::Const(c) if out.consts.iter().all(|(from, _)| *from != c) => {
                out.consts.push((c, c));
            }
            _ => {}
        });
        out
    }
}

impl Folder for Replace {
    fn ty(&mut self, _: &mut TyTable, ty: Ty) -> Option<Ty> {
        let found = self.types.iter().find(|(from, _)| from.is(ty));
        found.map(|(_, to)| *to)
    }
    fn konst(&mut self, c: Const) -> Const {
        let found = self.consts.iter().find(|(from, _)| *from == c);
        found.map_or(c, |(_, to)| *to)
    }
    fn flags(&self) -> u8 {
        u8::MAX
    }
    fn memo(&mut self) -> &mut Memo {
        &mut self.memo
    }
}

impl Sema {
    /// Whether the bounds, which are about types without parameters, hold everywhere.
    pub(crate) fn all_hold(&mut self, preds: &[Pred]) -> bool {
        let mut cx = Cx::new(self, &[]);
        preds.iter().all(|p| {
            let goal = cx.normalize_goal(p);
            cx.holds(&goal, 0) != Holds::No
        })
    }
    /// The traits with rules of their own, once the library is declared.
    pub(crate) fn lang(&mut self) -> Rc<Lang> {
        if let Some(l) = &self.defs.lang {
            return Rc::clone(l);
        }
        let lang = Rc::new(Lang::new(self));
        if lang.sized.is_some() {
            self.defs.lang = Some(Rc::clone(&lang));
        }
        lang
    }

    pub(crate) fn show_trait(&self, t: &TraitRef) -> String {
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

impl Sema {
    /// Whether an instance of the function `def` takes values of the types `params` and returns
    /// one of the type `ret`.
    pub(crate) fn has_instance(&mut self, def: DefId, params: &[Ty], ret: Ty) -> Res<bool> {
        let info = self.def_info(def)?;
        let mut cx = Cx::new(self, &[]);
        let args = cx.fresh_args(&info.generics);
        let own = info.sig.params.iter().chain([&info.sig.ret]);
        let others = params.iter().chain([&ret]);
        let is_like = info.sig.params.len() == params.len()
            && own.zip(others).all(|(&own, &other)| {
                let own = cx.sema.tys.subst(own, &args);
                let own = cx.normalize(own);
                cx.unify(own, other)
            });
        let bounds = info.preds.iter();
        let bounds = bounds.map(|p| p.subst(&mut cx.sema.tys, &args)).collect();
        Ok(is_like && cx.can_all_hold(bounds))
    }
}
