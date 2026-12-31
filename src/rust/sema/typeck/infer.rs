//! Inference variables and unification.

use alloc::vec::Vec;

use crate::hash::HashMap;

use super::defs::DefId;
use super::ty::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VarKind {
    General,
    /// The type of an integer literal.
    Int,
    Float,
    /// The type of a diverging expression that nothing else determines.
    Diverging,
}

#[derive(Debug, Clone, Copy)]
enum Slot {
    Free(VarKind),
    Bound(Ty),
}

enum Undo {
    Ty(u32, VarKind),
    Const(u32),
    Projected(Ty),
}

/// The `impl Trait` types to which a body gives their meaning, those in the result of its function.
pub(super) struct Hidden {
    pub def: DefId,
    /// The arguments with which the function has its own parameters.
    pub args: Args,
    /// What the types stand for.
    pub types: Vec<Ty>,
    /// The ones that the function returns from a call of itself.
    pub returned: Vec<u32>,
}

/// The variables of one body and what they stand for.
#[derive(Default)]
pub(crate) struct Infer {
    pub(super) hidden: Option<Hidden>,
    vars: Vec<Slot>,
    consts: Vec<Option<Const>>,
    undo: Vec<Undo>,
    /// The types of the projections that were normalized, each with its variables resolved as
    /// they were. What they need is among the obligations since then.
    projected: HashMap<Exact<Ty>, Ty>,
}

/// A variable for a type or for a constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenVar {
    Type(u32),
    Const(u32),
}

#[derive(Clone, Copy)]
pub(crate) struct Snapshot {
    undo: usize,
    vars: usize,
    consts: usize,
}

struct Resolve<'a> {
    infer: &'a Infer,
    /// Whether an open variable stays that equals another one.
    keeps_open: bool,
    memo: Memo,
}

impl Folder for Resolve<'_> {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        let t = self.infer.shallow(table, ty);
        match table.kind(t) {
            TyKind::Var(i) if self.keeps_open && self.infer.is_general(*i) => Some(ty),
            TyKind::Var(_) => Some(t),
            _ if t == ty => None,
            _ => Some(table.fold(t, self)),
        }
    }

    fn konst(&mut self, c: Const) -> Const {
        match self.infer.shallow_const(c) {
            Const::Var(_) if self.keeps_open => c,
            c => c,
        }
    }

    fn flags(&self) -> u8 {
        HAS_VAR
    }

    fn memo(&mut self) -> &mut Memo {
        &mut self.memo
    }
}

/// Where the variables of canonical goals start. They belong to no body.
const CANONICAL: u32 = 1 << 28;

/// Numbers the open variables of a goal in the order in which they occur.
struct Canonical<'a> {
    infer: &'a Infer,
    types: Vec<u32>,
    consts: Vec<u32>,
    memo: Memo,
}

impl Folder for Canonical<'_> {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        let t = self.infer.shallow(table, ty);
        let TyKind::Var(i) = *table.kind(t) else {
            return (t != ty).then(|| table.fold(t, self));
        };
        let kind = match self.infer.vars[i as usize] {
            Slot::Free(VarKind::Int) => 1,
            Slot::Free(VarKind::Float) => 2,
            _ => 0,
        };
        let n = number(&mut self.types, i);
        Some(table.mk(TyKind::Var(CANONICAL + n * 4 + kind)))
    }

    fn konst(&mut self, c: Const) -> Const {
        match self.infer.shallow_const(c) {
            Const::Var(i) => Const::Var(CANONICAL + number(&mut self.consts, i)),
            c => c,
        }
    }

    fn flags(&self) -> u8 {
        HAS_VAR
    }

    fn memo(&mut self) -> &mut Memo {
        &mut self.memo
    }
}

fn number(seen: &mut Vec<u32>, i: u32) -> u32 {
    let n = seen.iter().position(|&s| s == i).unwrap_or_else(|| {
        seen.push(i);
        seen.len() - 1
    });
    n as u32
}

/// Whether some types for the variables of the canonical `pattern` make it `args`.
pub(crate) fn is_instance(tys: &TyTable, args: &[Arg], pattern: &[Arg]) -> bool {
    args.len() == pattern.len()
        && args.iter().zip(pattern).all(|(a, p)| match (a, p) {
            (Arg::Ty(a), Arg::Ty(p)) => ty_is_instance(tys, *a, *p),
            (_, Arg::Const(Const::Var(_))) => true,
            _ => a == p,
        })
}

fn ty_is_instance(tys: &TyTable, ty: Ty, pattern: Ty) -> bool {
    let list = |a: &[Ty], b: &[Ty]| {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| ty_is_instance(tys, *a, *b))
    };
    match (tys.kind(ty), tys.kind(pattern)) {
        _ if ty == pattern => true,
        (_, TyKind::Var(v)) => v % 4 == 0,
        (TyKind::Slice(a), TyKind::Slice(b)) => ty_is_instance(tys, *a, *b),
        (TyKind::Array(a, m), TyKind::Array(b, n)) => {
            (m == n || matches!(n, Const::Var(_))) && ty_is_instance(tys, *a, *b)
        }
        (TyKind::Ptr(m, a), TyKind::Ptr(n, b)) | (TyKind::Ref(m, a), TyKind::Ref(n, b)) => {
            m == n && ty_is_instance(tys, *a, *b)
        }
        (TyKind::Tuple(a), TyKind::Tuple(b)) => list(a, b),
        (TyKind::FnPtr(f), TyKind::FnPtr(g)) => {
            list(&f.params, &g.params) && ty_is_instance(tys, f.ret, g.ret)
        }
        (TyKind::Adt(i, a), TyKind::Adt(j, b)) => i == j && is_instance(tys, a, b),
        (TyKind::Proj(t, n, a), TyKind::Proj(u, m, b)) => {
            (t, n) == (u, m) && is_instance(tys, a, b)
        }
        (TyKind::FnDef(d, a), TyKind::FnDef(e, b)) => d == e && is_instance(tys, a, b),
        (TyKind::Opaque(d, i, a), TyKind::Opaque(e, j, b)) => {
            (d, i) == (e, j) && is_instance(tys, a, b)
        }
        _ => false,
    }
}

impl Infer {
    /// The arguments of a goal, resolved and with the open variables numbered from the same start
    /// for every goal: goals that differ only in their variables become equal.
    pub fn canonical(&self, tys: &mut TyTable, args: &[Arg]) -> Vec<Arg> {
        let mut f = Canonical {
            infer: self,
            types: Vec::new(),
            consts: Vec::new(),
            memo: Memo::default(),
        };
        tys.fold_args(args, &mut f)
    }

    /// The goal with its variables in the order in which they occur.
    pub fn form(&self, tys: &mut TyTable, p: &Pred) -> Option<Pred> {
        Some(match p {
            Pred::Trait(tr) => Pred::Trait(TraitRef {
                trait_id: tr.trait_id,
                args: self.canonical(tys, &tr.args).into(),
            }),
            Pred::Proj(proj, ty) => {
                let args = self.canonical(tys, &[Arg::Ty(*proj), Arg::Ty(*ty)]);
                Pred::Proj(args[0].ty()?, args[1].ty()?)
            }
            Pred::Fn(_) => return None,
        })
    }

    pub fn var(&mut self, tys: &mut TyTable, kind: VarKind) -> Ty {
        self.vars.push(Slot::Free(kind));
        tys.mk(TyKind::Var(self.vars.len() as u32 - 1))
    }

    pub fn fresh(&mut self, tys: &mut TyTable) -> Ty {
        self.var(tys, VarKind::General)
    }

    pub fn fresh_const(&mut self) -> Const {
        self.consts.push(None);
        Const::Var(self.consts.len() as u32 - 1)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            undo: self.undo.len(),
            vars: self.vars.len(),
            consts: self.consts.len(),
        }
    }

    pub fn rollback(&mut self, s: Snapshot) {
        for u in self.undo.drain(s.undo..).rev() {
            match u {
                Undo::Ty(i, kind) => self.vars[i as usize] = Slot::Free(kind),
                Undo::Const(i) => self.consts[i as usize] = None,
                Undo::Projected(ty) => _ = self.projected.remove(&Exact(ty)),
            }
        }
        self.vars.truncate(s.vars);
        self.consts.truncate(s.consts);
    }

    /// The type that [`Self::set_projected`] gave the projection `ty`.
    pub fn projected(&self, ty: Ty) -> Option<Ty> {
        self.projected.get(&Exact(ty)).copied()
    }

    pub fn set_projected(&mut self, ty: Ty, to: Ty) {
        self.projected.insert(Exact(ty), to);
        self.undo.push(Undo::Projected(ty));
    }

    pub fn shallow(&self, tys: &TyTable, mut ty: Ty) -> Ty {
        while let TyKind::Var(i) = *tys.kind(ty) {
            match self.vars[i as usize] {
                Slot::Bound(t) => ty = t,
                Slot::Free(_) => break,
            }
        }
        ty
    }

    pub fn shallow_const(&self, mut c: Const) -> Const {
        while let Const::Var(i) = c {
            match self.consts[i as usize] {
                Some(v) => c = v,
                None => break,
            }
        }
        c
    }

    /// The kind of the open variable that `ty` is.
    /// How messages write the open variable `i`.
    pub fn kind_name(&self, i: u32) -> &'static str {
        match self.vars[i as usize] {
            Slot::Free(VarKind::Int) => "{integer}",
            Slot::Free(VarKind::Float) => "{float}",
            _ => "_",
        }
    }

    pub fn var_kind(&self, tys: &TyTable, ty: Ty) -> Option<VarKind> {
        match *tys.kind(self.shallow(tys, ty)) {
            TyKind::Var(i) => match self.vars[i as usize] {
                Slot::Free(k) => Some(k),
                Slot::Bound(_) => None,
            },
            _ => None,
        }
    }

    /// `ty` with every variable replaced that has a type.
    pub fn resolve(&self, tys: &mut TyTable, ty: Ty) -> Ty {
        tys.fold(ty, &mut self.folder(false))
    }

    /// The same, but each open variable stays: bounds can wait for it that do not wait for one
    /// that equals it.
    pub fn resolve_known(&self, tys: &mut TyTable, ty: Ty) -> Ty {
        tys.fold(ty, &mut self.folder(true))
    }

    pub fn resolve_args(&self, tys: &mut TyTable, args: &[Arg]) -> Vec<Arg> {
        tys.fold_args(args, &mut self.folder(false))
    }

    pub fn resolve_pred(&self, tys: &mut TyTable, p: &Pred) -> Pred {
        p.fold(tys, &mut self.folder(false))
    }

    fn folder(&self, keeps_open: bool) -> Resolve<'_> {
        Resolve {
            infer: self,
            keeps_open,
            memo: Memo::default(),
        }
    }

    /// Whether the open variable `i` stands for any type, not only for a number.
    fn is_general(&self, i: u32) -> bool {
        let slot = self.vars[i as usize];
        matches!(slot, Slot::Free(VarKind::General | VarKind::Diverging))
    }

    /// The open variables of `arg`, which is resolved.
    pub fn open_vars(&self, tys: &TyTable, arg: Arg, out: &mut Vec<OpenVar>) {
        let var = match arg {
            Arg::Const(Const::Var(i)) => OpenVar::Const(i),
            Arg::Ty(ty) if tys.has(ty, HAS_VAR) => match tys.kind(ty) {
                TyKind::Var(i) => OpenVar::Type(*i),
                kind => return all_parts(kind, &mut |part| self.open_vars(tys, part, out)),
            },
            _ => return,
        };
        if !out.contains(&var) {
            out.push(var);
        }
    }

    pub fn is_known(&self, var: OpenVar) -> bool {
        match var {
            OpenVar::Type(i) => matches!(self.vars[i as usize], Slot::Bound(_)),
            OpenVar::Const(i) => self.consts[i as usize].is_some(),
        }
    }

    /// Whether `ty` has the open variable `var` in it.
    pub fn occurs(&self, tys: &TyTable, var: u32, ty: Ty) -> bool {
        if !tys.has(ty, HAS_VAR) {
            return false;
        }
        let ty = self.shallow(tys, ty);
        match tys.kind(ty) {
            TyKind::Var(i) => *i == var,
            kind => {
                let mut found = false;
                parts(kind, &mut |t| found = found || self.occurs(tys, var, t));
                found
            }
        }
    }

    fn bind(&mut self, tys: &TyTable, var: u32, kind: VarKind, ty: Ty) -> bool {
        let fits = match kind {
            VarKind::General | VarKind::Diverging => !self.occurs(tys, var, ty),
            VarKind::Int => matches!(tys.kind(ty), TyKind::Int(_)),
            VarKind::Float => matches!(tys.kind(ty), TyKind::Float(_)),
        };
        if fits {
            self.set(var, kind, ty);
        }
        fits
    }

    fn set(&mut self, var: u32, kind: VarKind, ty: Ty) {
        self.undo.push(Undo::Ty(var, kind));
        self.vars[var as usize] = Slot::Bound(ty);
    }

    /// Makes two types equal. Variables may stay bound if it fails.
    pub fn unify(&mut self, tys: &mut TyTable, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.shallow(tys, a), self.shallow(tys, b));
        if a == b {
            return true;
        }
        if self.hidden.is_some()
            && let Some(result) = self.unify_hidden(tys, a, b)
        {
            return result;
        }
        match (tys.kind(a).clone(), tys.kind(b).clone()) {
            (TyKind::Var(i), TyKind::Error) | (TyKind::Error, TyKind::Var(i)) => {
                if let Slot::Free(k @ (VarKind::General | VarKind::Diverging)) =
                    self.vars[i as usize]
                {
                    self.set(i, k, tys.error);
                }
                true
            }
            (TyKind::Error, _) | (_, TyKind::Error) => true,
            (TyKind::Var(i), TyKind::Var(j)) => {
                let kind = |s: &Self, i: u32| match s.vars[i as usize] {
                    Slot::Free(k) => k,
                    Slot::Bound(_) => VarKind::General,
                };
                match (kind(self, i), kind(self, j)) {
                    // The older one stays: more obligations wait for it.
                    (k, l) if k == l && i > j => self.set(i, k, b),
                    (k, l) if k == l => self.set(j, k, a),
                    (k @ VarKind::General, _) => self.set(i, k, b),
                    (_, k @ VarKind::General) => self.set(j, k, a),
                    (k @ VarKind::Diverging, _) => self.set(i, k, b),
                    (_, k @ VarKind::Diverging) => self.set(j, k, a),
                    _ => return false,
                }
                true
            }
            (TyKind::Var(i), _) => match self.vars[i as usize] {
                Slot::Free(k) => self.bind(tys, i, k, b),
                Slot::Bound(_) => false,
            },
            (_, TyKind::Var(_)) => self.unify(tys, b, a),
            (TyKind::Slice(x), TyKind::Slice(y)) => self.unify(tys, x, y),
            (TyKind::Array(x, m), TyKind::Array(y, n)) => {
                self.unify_const(m, n) && self.unify(tys, x, y)
            }
            (TyKind::Ptr(m, x), TyKind::Ptr(n, y)) | (TyKind::Ref(m, x), TyKind::Ref(n, y)) => {
                m == n && self.unify(tys, x, y)
            }
            (TyKind::Tuple(x), TyKind::Tuple(y)) => self.unify_list(tys, &x, &y),
            (TyKind::FnPtr(f), TyKind::FnPtr(g)) => {
                f.call == g.call
                    && self.unify_list(tys, &f.params, &g.params)
                    && self.unify(tys, f.ret, g.ret)
            }
            (TyKind::Adt(x, a), TyKind::Adt(y, b)) => x == y && self.unify_args(tys, &a, &b),
            (TyKind::FnDef(x, a), TyKind::FnDef(y, b)) => x == y && self.unify_args(tys, &a, &b),
            (TyKind::Proj(t, n, a), TyKind::Proj(u, m, b)) => {
                t == u && n == m && self.unify_args(tys, &a, &b)
            }
            (TyKind::Opaque(d, i, a), TyKind::Opaque(e, j, b)) => {
                d == e && i == j && self.unify_args(tys, &a, &b)
            }
            (TyKind::Closure(i, a), TyKind::Closure(j, b))
            | (TyKind::Coroutine(i, a), TyKind::Coroutine(j, b)) => {
                i == j && self.unify_args(tys, &a, &b)
            }
            (TyKind::Dyn(d), TyKind::Dyn(e)) => {
                let principal = match (&d.principal, &e.principal) {
                    (Principal::Trait(t, a), Principal::Trait(u, b)) => {
                        t == u && self.unify_args(tys, a, b)
                    }
                    (Principal::Fn(k, p, r), Principal::Fn(l, q, s)) => {
                        k == l && self.unify_list(tys, p, q) && self.unify(tys, *r, *s)
                    }
                    (Principal::None, Principal::None) => true,
                    _ => false,
                };
                let pairs = d.assocs.iter().zip(&e.assocs);
                principal
                    && d.autos == e.autos
                    && d.assocs.len() == e.assocs.len()
                    && pairs.fold(true, |ok, ((n, t), (m, u))| {
                        ok && n == m && self.unify(tys, *t, *u)
                    })
            }
            _ => false,
        }
    }

    /// What `ty` stands for if it is one of the `impl Trait` types to which the body gives their
    /// meaning. The arguments are then the function's own parameters, or such types that stand for
    /// them.
    fn hidden_type(&self, tys: &TyTable, ty: Ty) -> Option<Ty> {
        self.own_hidden(tys, ty).map(|(_, ty)| ty)
    }

    /// The same with the number of the type.
    fn own_hidden(&self, tys: &TyTable, ty: Ty) -> Option<(u32, Ty)> {
        let hidden = self.hidden.as_ref()?;
        let TyKind::Opaque(def, i, args) = tys.kind(ty) else {
            return None;
        };
        let is_own = |(arg, own): (&Arg, &Arg)| match (arg, own) {
            (Arg::Ty(arg), Arg::Ty(own)) => {
                let arg = self.shallow(tys, *arg);
                let known = || Some(self.shallow(tys, self.hidden_type(tys, arg)?));
                arg == *own || known() == Some(*own)
            }
            _ => arg == own,
        };
        let is_it = *def == hidden.def && args.iter().zip(hidden.args.iter()).all(is_own);
        is_it.then(|| (*i, hidden.types[*i as usize]))
    }

    /// The same if one of the types is an `impl Trait` type to which the body gives its meaning
    /// and the other one is not.
    fn unify_hidden(&mut self, tys: &mut TyTable, a: Ty, b: Ty) -> Option<bool> {
        for (own, other) in [(a, b), (b, a)] {
            let Some((i, var)) = self.own_hidden(tys, own) else {
                continue;
            };
            let known = self.shallow(tys, var);
            if known == other {
                self.hidden.iter_mut().for_each(|h| h.returned.push(i));
                return Some(true);
            }
            // A variable gets the name of the type, not what is behind it.
            let is_open = matches!(tys.kind(other), TyKind::Var(_));
            return (!is_open).then(|| self.unify(tys, known, other));
        }
        None
    }

    pub fn unify_list(&mut self, tys: &mut TyTable, a: &[Ty], b: &[Ty]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| self.unify(tys, *x, *y))
    }

    pub fn unify_args(&mut self, tys: &mut TyTable, a: &[Arg], b: &[Arg]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|(x, y)| match (x, y) {
                (Arg::Ty(x), Arg::Ty(y)) => self.unify(tys, *x, *y),
                (Arg::Const(x), Arg::Const(y)) => self.unify_const(*x, *y),
                _ => false,
            })
    }

    pub fn unify_const(&mut self, a: Const, b: Const) -> bool {
        match (self.shallow_const(a), self.shallow_const(b)) {
            (a, b) if a == b => true,
            (Const::Error, _) | (_, Const::Error) => true,
            (Const::Var(i), c) | (c, Const::Var(i)) => {
                self.undo.push(Undo::Const(i));
                self.consts[i as usize] = Some(c);
                true
            }
            _ => false,
        }
    }

    /// Gives the literals that nothing determines their default types, and unit or `!` to
    /// what only diverging expressions reach.
    pub fn apply_defaults(&mut self, tys: &mut TyTable, diverging: Ty) {
        use crate::rust::types::{FloatKind, IntKind};
        for i in 0..self.vars.len() {
            let Slot::Free(kind) = self.vars[i] else {
                continue;
            };
            let ty = match kind {
                VarKind::General => continue,
                VarKind::Int => tys.mk(TyKind::Int(IntKind::I32)),
                VarKind::Float => tys.mk(TyKind::Float(FloatKind::F64)),
                VarKind::Diverging => diverging,
            };
            self.set(i as u32, kind, ty);
        }
    }
}

/// Calls `f` for each type that `kind` contains directly.
pub(crate) fn parts(kind: &TyKind, f: &mut dyn FnMut(Ty)) {
    all_parts(kind, &mut |part| part.ty().into_iter().for_each(&mut *f));
}

/// Calls `f` for each type and each constant that `kind` contains directly.
pub(crate) fn all_parts(kind: &TyKind, f: &mut dyn FnMut(Arg)) {
    match kind {
        TyKind::Slice(t) | TyKind::Ptr(_, t) | TyKind::Ref(_, t) => f(Arg::Ty(*t)),
        TyKind::Array(t, len) => {
            f(Arg::Ty(*t));
            f(Arg::Const(*len));
        }
        TyKind::Tuple(ts) => ts.iter().for_each(|t| f(Arg::Ty(*t))),
        TyKind::FnPtr(p) => {
            p.params.iter().for_each(|t| f(Arg::Ty(*t)));
            f(Arg::Ty(p.ret));
        }
        TyKind::Adt(_, a)
        | TyKind::Proj(_, _, a)
        | TyKind::FnDef(_, a)
        | TyKind::Closure(_, a)
        | TyKind::Coroutine(_, a)
        | TyKind::Opaque(_, _, a) => a.iter().for_each(|a| f(*a)),
        TyKind::Dyn(d) => {
            match &d.principal {
                Principal::Trait(_, a) => a.iter().for_each(|a| f(*a)),
                Principal::Fn(_, params, ret) => {
                    params.iter().for_each(|t| f(Arg::Ty(*t)));
                    f(Arg::Ty(*ret));
                }
                Principal::None => {}
            }
            d.assocs.iter().for_each(|(_, t)| f(Arg::Ty(*t)));
        }
        TyKind::Never
        | TyKind::Bool
        | TyKind::Char
        | TyKind::Int(_)
        | TyKind::Float(_)
        | TyKind::Str
        | TyKind::Param(..)
        | TyKind::Var(_)
        | TyKind::Error => {}
    }
}
