//! Inference variables and unification.

use alloc::vec::Vec;

use hashbrown::HashMap;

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
}

/// The variables of one body and what they stand for.
#[derive(Default)]
pub(crate) struct Infer {
    vars: Vec<Slot>,
    consts: Vec<Option<Const>>,
    undo: Vec<Undo>,
}

#[derive(Clone, Copy)]
pub(crate) struct Snapshot {
    undo: usize,
    vars: usize,
    consts: usize,
}

struct Resolve<'a> {
    infer: &'a Infer,
    memo: HashMap<Ty, Ty>,
}

impl Folder for Resolve<'_> {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        let t = self.infer.shallow(table, ty);
        match table.kind(t) {
            TyKind::Var(_) => Some(t),
            _ if t == ty => None,
            _ => Some(table.fold(t, self)),
        }
    }

    fn konst(&mut self, c: Const) -> Const {
        self.infer.shallow_const(c)
    }

    fn flags(&self) -> u8 {
        HAS_VAR
    }

    fn memo(&mut self) -> &mut HashMap<Ty, Ty> {
        &mut self.memo
    }
}

impl Infer {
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
            }
        }
        self.vars.truncate(s.vars);
        self.consts.truncate(s.consts);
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
    pub fn var_kind(&self, tys: &TyTable, ty: Ty) -> Option<VarKind> {
        match *tys.kind(self.shallow(tys, ty)) {
            TyKind::Var(i) => match self.vars[i as usize] {
                Slot::Free(k) => Some(k),
                Slot::Bound(_) => None,
            },
            _ => None,
        }
    }

    pub fn is_bound(&self, var: u32) -> bool {
        matches!(self.vars.get(var as usize), Some(Slot::Bound(_)))
    }

    pub fn is_const_bound(&self, var: u32) -> bool {
        matches!(self.consts.get(var as usize), Some(Some(_)))
    }

    /// `ty` with every variable replaced that has a type.
    pub fn resolve(&self, tys: &mut TyTable, ty: Ty) -> Ty {
        let memo = HashMap::new();
        tys.fold(ty, &mut Resolve { infer: self, memo })
    }

    pub fn resolve_args(&self, tys: &mut TyTable, args: &[Arg]) -> Vec<Arg> {
        let memo = HashMap::new();
        tys.fold_args(args, &mut Resolve { infer: self, memo })
    }

    pub fn resolve_pred(&self, tys: &mut TyTable, p: &Pred) -> Pred {
        let memo = HashMap::new();
        p.fold(tys, &mut Resolve { infer: self, memo })
    }

    /// The open variables of `ty`, which is resolved.
    pub fn open_vars(&self, tys: &TyTable, ty: Ty, out: &mut Vec<u32>) {
        if !tys.has(ty, HAS_VAR) {
            return;
        }
        match tys.kind(ty) {
            TyKind::Var(i) => {
                if !out.contains(i) {
                    out.push(*i);
                }
            }
            kind => parts(kind, &mut |t| self.open_vars(tys, t, out)),
        }
    }

    fn occurs(&self, tys: &TyTable, var: u32, ty: Ty) -> bool {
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
        match (tys.kind(a).clone(), tys.kind(b).clone()) {
            (TyKind::Error, _) | (_, TyKind::Error) => true,
            (TyKind::Var(i), TyKind::Var(j)) => {
                let kind = |s: &Self, i: u32| match s.vars[i as usize] {
                    Slot::Free(k) => k,
                    Slot::Bound(_) => VarKind::General,
                };
                match (kind(self, i), kind(self, j)) {
                    (k @ VarKind::General, _) => self.set(i, k, b),
                    (_, k @ VarKind::General) => self.set(j, k, a),
                    (k @ VarKind::Diverging, _) => self.set(i, k, b),
                    (_, k @ VarKind::Diverging) => self.set(j, k, a),
                    (k, l) if k == l => self.set(i, k, b),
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
                f.is_c_abi == g.is_c_abi
                    && f.is_variadic == g.is_variadic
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
                    && d.assocs.len() == e.assocs.len()
                    && pairs.fold(true, |ok, ((n, t), (m, u))| {
                        ok && n == m && self.unify(tys, *t, *u)
                    })
            }
            _ => false,
        }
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
    let args = |args: &[Arg], f: &mut dyn FnMut(Ty)| args.iter().filter_map(Arg::ty).for_each(f);
    match kind {
        TyKind::Slice(t) | TyKind::Array(t, _) | TyKind::Ptr(_, t) | TyKind::Ref(_, t) => f(*t),
        TyKind::Tuple(ts) => ts.iter().for_each(|t| f(*t)),
        TyKind::FnPtr(p) => {
            p.params.iter().for_each(|t| f(*t));
            f(p.ret);
        }
        TyKind::Adt(_, a)
        | TyKind::Proj(_, _, a)
        | TyKind::FnDef(_, a)
        | TyKind::Opaque(_, _, a) => {
            args(a, f);
        }
        TyKind::Dyn(d) => {
            match &d.principal {
                Principal::Trait(_, a) => args(a, f),
                Principal::Fn(_, params, ret) => {
                    params.iter().for_each(|t| f(*t));
                    f(*ret);
                }
                Principal::None => {}
            }
            d.assocs.iter().for_each(|(_, t)| f(*t));
        }
        _ => {}
    }
}
