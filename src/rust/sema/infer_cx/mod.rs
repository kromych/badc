//! Hindley-Milner type inference context with transactional union-find,
//! occurs check, generic type-alias expansion, and trait obligation solving.

pub(crate) mod callee;
pub(crate) mod env;
mod lower;
pub(crate) mod queries;
pub(crate) mod solve_body;
mod solve_call;
mod solve_coerce;
pub(crate) mod solve_expr;
mod solve_expr_methods;
pub(in crate::rust::sema) mod solve_expr_stmts;
mod solve_expr_trait_methods;
mod solve_path;
mod solve_place;
pub(crate) mod traits;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::Sema;
use super::generics::{GenericTypeId, MonoArg};
use lower::{Open, ParamDecl};
use traits::{Obligation, TraitPredicate};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct InferTyId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TyVarId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct ConstVarId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VarKind {
    General,
    MaybeUnsized,
    Int,
    Float,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InferConst {
    Concrete(i128),
    Var(ConstVarId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InferArg {
    Type(InferTyId),
    Const(InferConst),
}

/// What the type of a function pointer or of a foreign function states besides its signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FnPtrAbi {
    pub is_c_abi: bool,
    pub is_variadic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InferTy {
    Concrete(TypeId),
    Var(TyVarId),
    Ref {
        mutable: bool,
        inner: InferTyId,
    },
    Ptr {
        mutable: bool,
        inner: InferTyId,
    },
    Slice(InferTyId),
    Array {
        elem: InferTyId,
        len: InferConst,
    },
    Tuple(Vec<InferTyId>),
    Adt {
        gid: GenericTypeId,
        args: Vec<InferArg>,
    },
    FnSig {
        params: Vec<InferTyId>,
        ret: InferTyId,
        /// Set for a function pointer type; the signature of a closure or a function item has
        /// no such type.
        ptr: Option<FnPtrAbi>,
    },
    Opaque {
        bounds: Vec<TraitPredicate>,
        fn_sig: Option<(Vec<InferTyId>, InferTyId)>,
        /// For monomorphized bounded parameters, retains the concrete monomorphized
        /// `TypeId`; `None` for truly opaque RPIT `impl Trait` types.
        underlying: Option<TypeId>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnifyError {
    Mismatch,
    OccursCheck,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct InferSubst {
    pub types: BTreeMap<String, InferTyId>,
    pub consts: BTreeMap<String, InferConst>,
    pub self_trait_id: Option<crate::rust::sema::TraitId>,
    pub self_trait_args: Vec<InferArg>,
    pub decls: Vec<ParamDecl>,
}

#[derive(Debug, Clone)]
enum UndoEntry {
    TyVar {
        id: TyVarId,
        prev_val: Option<InferTyId>,
        prev_kind: VarKind,
    },
    ConstVar {
        id: ConstVarId,
        prev_val: Option<InferConst>,
    },
}

/// A state to return to after obligations may have been solved or reordered.
#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    light: LightSnapshot,
    obligations: Vec<Obligation>,
}

/// A state to return to when obligations were at most added since.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LightSnapshot {
    undo_len: usize,
    obligations_len: usize,
    nodes_len: usize,
    ty_vars_len: usize,
    const_vars_len: usize,
    exprs_len: usize,
    progress_epoch: u64,
}

#[derive(Debug, Clone)]
struct TyVarSlot {
    kind: VarKind,
    val: Option<InferTyId>,
}

pub(crate) struct InferCx {
    nodes: Vec<InferTy>,
    ty_vars: Vec<TyVarSlot>,
    const_vars: Vec<Option<InferConst>>,
    undo_log: Vec<UndoEntry>,
    /// The type of each visited expression, keyed by its address, in visiting order.
    exprs: Vec<usize>,
    expr_tys: BTreeMap<usize, InferTyId>,
    obligations: Vec<Obligation>,
    progress_epoch: u64,
    /// The epoch the obligations were last processed at, or `u64::MAX` if they are to be
    /// processed whatever the epoch.
    last_solved_epoch: u64,
    pub(super) probe_depth: u8,
    open: Vec<Open>,
}

impl InferCx {
    pub(crate) fn new() -> Self {
        Self {
            nodes: Vec::new(),
            ty_vars: Vec::new(),
            const_vars: Vec::new(),
            undo_log: Vec::new(),
            exprs: Vec::new(),
            expr_tys: BTreeMap::new(),
            obligations: Vec::new(),
            progress_epoch: 0,
            last_solved_epoch: u64::MAX,
            probe_depth: 0,
            open: Vec::new(),
        }
    }

    /// The type recorded for the expression at address `key`.
    pub(crate) fn expr_ty(&self, key: usize) -> Option<InferTyId> {
        self.expr_tys.get(&key).copied()
    }

    pub(crate) fn set_expr_ty(&mut self, key: usize, ty: InferTyId) {
        if self.expr_tys.insert(key, ty).is_none() {
            self.exprs.push(key);
        }
    }

    pub(crate) fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub(crate) fn alloc(&mut self, ty: InferTy) -> InferTyId {
        let id = InferTyId(self.nodes.len() as u32);
        self.nodes.push(ty);
        id
    }

    pub(crate) fn concrete(&mut self, ty: TypeId) -> InferTyId {
        self.alloc(InferTy::Concrete(ty))
    }

    pub(crate) fn fresh_var(&mut self, kind: VarKind) -> InferTyId {
        let vid = TyVarId(self.ty_vars.len() as u32);
        self.ty_vars.push(TyVarSlot { kind, val: None });
        self.alloc(InferTy::Var(vid))
    }

    pub(crate) fn fresh_ty_var(&mut self) -> InferTyId {
        self.fresh_var(VarKind::General)
    }

    pub(crate) fn fresh_ty_var_for_param(
        &mut self,
        tp: &TypeGenericParam,
        where_trait_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
    ) -> InferTyId {
        if tp.may_be_unsized(where_trait_bounds) {
            self.fresh_var(VarKind::MaybeUnsized)
        } else {
            self.fresh_ty_var()
        }
    }

    pub(crate) fn fresh_int_var(&mut self) -> InferTyId {
        self.fresh_var(VarKind::Int)
    }

    pub(crate) fn fresh_float_var(&mut self) -> InferTyId {
        self.fresh_var(VarKind::Float)
    }

    pub(crate) fn fresh_const_var(&mut self) -> InferConst {
        let cid = ConstVarId(self.const_vars.len() as u32);
        self.const_vars.push(None);
        InferConst::Var(cid)
    }

    pub(crate) fn register(&mut self, obligation: Obligation) {
        self.obligations.push(obligation);
        self.last_solved_epoch = u64::MAX;
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        Snapshot {
            light: self.snapshot_light(),
            obligations: self.obligations.clone(),
        }
    }

    pub(crate) fn rollback(&mut self, snap: Snapshot) {
        self.rollback_light(snap.light);
        self.obligations = snap.obligations;
    }

    pub(crate) fn snapshot_light(&self) -> LightSnapshot {
        LightSnapshot {
            undo_len: self.undo_log.len(),
            obligations_len: self.obligations.len(),
            nodes_len: self.nodes.len(),
            ty_vars_len: self.ty_vars.len(),
            const_vars_len: self.const_vars.len(),
            exprs_len: self.exprs.len(),
            progress_epoch: self.progress_epoch,
        }
    }

    pub(crate) fn rollback_light(&mut self, snap: LightSnapshot) {
        while self.undo_log.len() > snap.undo_len {
            match self.undo_log.pop().unwrap() {
                UndoEntry::TyVar {
                    id,
                    prev_val,
                    prev_kind,
                } => {
                    let slot = &mut self.ty_vars[id.0 as usize];
                    slot.val = prev_val;
                    slot.kind = prev_kind;
                }
                UndoEntry::ConstVar { id, prev_val } => {
                    self.const_vars[id.0 as usize] = prev_val;
                }
            }
        }
        self.obligations.truncate(snap.obligations_len);
        self.nodes.truncate(snap.nodes_len);
        self.ty_vars.truncate(snap.ty_vars_len);
        self.const_vars.truncate(snap.const_vars_len);
        for key in self.exprs.drain(snap.exprs_len..) {
            self.expr_tys.remove(&key);
        }
        self.progress_epoch = snap.progress_epoch;
        self.last_solved_epoch = u64::MAX;
    }

    pub(crate) fn node(&self, id: InferTyId) -> &InferTy {
        &self.nodes[id.0 as usize]
    }

    pub(crate) fn resolve_shallow(&self, mut id: InferTyId) -> InferTyId {
        for _ in 0..128 {
            if let InferTy::Var(vid) = self.nodes[id.0 as usize]
                && let Some(next) = self.ty_vars[vid.0 as usize].val
            {
                id = next;
                continue;
            }
            break;
        }
        id
    }

    pub(crate) fn resolve_const(&self, mut c: InferConst) -> InferConst {
        for _ in 0..128 {
            match c {
                InferConst::Concrete(v) => return InferConst::Concrete(v),
                InferConst::Var(cid) => match self.const_vars[cid.0 as usize] {
                    Some(next) => c = next,
                    None => return InferConst::Var(cid),
                },
            }
        }
        c
    }

    pub(crate) fn var_kind(&self, vid: TyVarId) -> VarKind {
        self.ty_vars[vid.0 as usize].kind
    }

    fn bind_ty_var(&mut self, vid: TyVarId, target: InferTyId) {
        let slot = &mut self.ty_vars[vid.0 as usize];
        self.undo_log.push(UndoEntry::TyVar {
            id: vid,
            prev_val: slot.val,
            prev_kind: slot.kind,
        });
        slot.val = Some(target);
        self.progress_epoch += 1;
    }

    fn set_ty_var_kind(&mut self, vid: TyVarId, kind: VarKind) {
        let slot = &mut self.ty_vars[vid.0 as usize];
        if slot.kind != kind {
            self.undo_log.push(UndoEntry::TyVar {
                id: vid,
                prev_val: slot.val,
                prev_kind: slot.kind,
            });
            slot.kind = kind;
            self.progress_epoch += 1;
        }
    }

    fn bind_const_var(&mut self, cid: ConstVarId, val: InferConst) {
        let prev = self.const_vars[cid.0 as usize];
        self.undo_log.push(UndoEntry::ConstVar {
            id: cid,
            prev_val: prev,
        });
        self.const_vars[cid.0 as usize] = Some(val);
        self.progress_epoch += 1;
    }

    fn occurs(&self, needle: TyVarId, hay: InferTyId, depth: u32) -> bool {
        if depth > 64 {
            return true;
        }
        let hay = self.resolve_shallow(hay);
        match &self.nodes[hay.0 as usize] {
            InferTy::Concrete(_) => false,
            InferTy::Var(v) => *v == needle,
            InferTy::Ref { inner, .. }
            | InferTy::Ptr { inner, .. }
            | InferTy::Slice(inner)
            | InferTy::Array { elem: inner, .. } => self.occurs(needle, *inner, depth + 1),
            InferTy::Tuple(es) => es.iter().any(|&e| self.occurs(needle, e, depth + 1)),
            InferTy::Adt { args, .. } => args.iter().any(|a| match a {
                InferArg::Type(t) => self.occurs(needle, *t, depth + 1),
                InferArg::Const(_) => false,
            }),
            InferTy::FnSig { params, ret, .. } => {
                params.iter().any(|&p| self.occurs(needle, p, depth + 1))
                    || self.occurs(needle, *ret, depth + 1)
            }
            InferTy::Opaque { bounds, fn_sig, .. } => {
                fn_sig.as_ref().is_some_and(|(ps, r)| {
                    ps.iter().any(|&p| self.occurs(needle, p, depth + 1))
                        || self.occurs(needle, *r, depth + 1)
                }) || bounds.iter().any(|b| {
                    b.args.iter().any(|a| match a {
                        InferArg::Type(t) => self.occurs(needle, *t, depth + 1),
                        InferArg::Const(_) => false,
                    }) || b
                        .assoc_eqs
                        .iter()
                        .any(|(_, t)| self.occurs(needle, *t, depth + 1))
                })
            }
        }
    }

    pub(crate) fn has_unresolved_var(&self, ty: InferTyId) -> bool {
        self.has_unresolved_var_depth(ty, 0)
    }

    fn has_unresolved_var_depth(&self, ty: InferTyId, depth: u32) -> bool {
        if depth > 32 {
            return false;
        }
        let ty = self.resolve_shallow(ty);
        match &self.nodes[ty.0 as usize] {
            InferTy::Concrete(_) => false,
            InferTy::Var(_) => true,
            InferTy::Ref { inner, .. } | InferTy::Ptr { inner, .. } | InferTy::Slice(inner) => {
                self.has_unresolved_var_depth(*inner, depth + 1)
            }
            InferTy::Array { elem, len } => {
                self.has_unresolved_var_depth(*elem, depth + 1)
                    || matches!(self.resolve_const(*len), InferConst::Var(_))
            }
            InferTy::Tuple(es) => es
                .iter()
                .any(|&e| self.has_unresolved_var_depth(e, depth + 1)),
            InferTy::Adt { args, .. } => args.iter().any(|a| match a {
                InferArg::Type(t) => self.has_unresolved_var_depth(*t, depth + 1),
                InferArg::Const(c) => matches!(self.resolve_const(*c), InferConst::Var(_)),
            }),
            InferTy::FnSig { params, ret, .. } => {
                params
                    .iter()
                    .any(|&p| self.has_unresolved_var_depth(p, depth + 1))
                    || self.has_unresolved_var_depth(*ret, depth + 1)
            }
            InferTy::Opaque { fn_sig, bounds, .. } => {
                fn_sig.as_ref().is_some_and(|(ps, r)| {
                    ps.iter()
                        .any(|&p| self.has_unresolved_var_depth(p, depth + 1))
                        || self.has_unresolved_var_depth(*r, depth + 1)
                }) || bounds.iter().any(|b| {
                    b.args.iter().any(|a| match a {
                        InferArg::Type(t) => self.has_unresolved_var_depth(*t, depth + 1),
                        InferArg::Const(c) => matches!(self.resolve_const(*c), InferConst::Var(_)),
                    }) || b
                        .assoc_eqs
                        .iter()
                        .any(|(_, t)| self.has_unresolved_var_depth(*t, depth + 1))
                })
            }
        }
    }

    fn any_open(&self, args: &[InferArg]) -> bool {
        args.iter().any(|a| match a {
            InferArg::Type(t) => self.has_unresolved_var(*t),
            InferArg::Const(c) => matches!(self.resolve_const(*c), InferConst::Var(_)),
        })
    }

    /// Whether the types or arguments of `pred`, associated types included, are open.
    pub(super) fn predicate_has_var(&self, pred: &TraitPredicate) -> bool {
        self.has_unresolved_var(pred.self_ty)
            || self.any_open(&pred.args)
            || pred
                .assoc_eqs
                .iter()
                .any(|(_, t)| self.has_unresolved_var(*t))
    }

    pub(crate) fn obligation_has_var(&self, ob: &Obligation) -> bool {
        match ob {
            Obligation::FnBound {
                self_ty,
                params,
                ret,
                ..
            } => [self_ty, ret]
                .into_iter()
                .chain(params)
                .any(|&t| self.has_unresolved_var(t)),
            Obligation::Trait(pred) => self.predicate_has_var(pred),
            Obligation::Projection {
                target,
                self_ty,
                trait_args,
                ..
            } => {
                self.has_unresolved_var(*target)
                    || self.has_unresolved_var(*self_ty)
                    || self.any_open(trait_args)
            }
            Obligation::GatProjection {
                target,
                self_ty,
                trait_args,
                assoc_args,
                ..
            } => {
                self.has_unresolved_var(*target)
                    || self.has_unresolved_var(*self_ty)
                    || self.any_open(trait_args)
                    || self.any_open(assoc_args)
            }
        }
    }

    pub(crate) fn unify_const(&mut self, a: InferConst, b: InferConst) -> Result<(), UnifyError> {
        match (self.resolve_const(a), self.resolve_const(b)) {
            (InferConst::Concrete(x), InferConst::Concrete(y)) => {
                if x == y {
                    Ok(())
                } else {
                    Err(UnifyError::Mismatch)
                }
            }
            (InferConst::Var(v), InferConst::Concrete(y))
            | (InferConst::Concrete(y), InferConst::Var(v)) => {
                self.bind_const_var(v, InferConst::Concrete(y));
                Ok(())
            }
            (InferConst::Var(va), InferConst::Var(vb)) if va == vb => Ok(()),
            (InferConst::Var(va), InferConst::Var(vb)) => {
                self.bind_const_var(va, InferConst::Var(vb));
                Ok(())
            }
        }
    }

    fn unify_args(
        &mut self,
        sema: &Sema,
        a: &[InferArg],
        b: &[InferArg],
    ) -> Result<(), UnifyError> {
        if a.len() != b.len() {
            return Err(UnifyError::Mismatch);
        }
        for (x, y) in a.iter().zip(b.iter()) {
            match (x, y) {
                (InferArg::Type(tx), InferArg::Type(ty)) => self.unify(sema, *tx, *ty)?,
                (InferArg::Const(cx), InferArg::Const(cy)) => self.unify_const(*cx, *cy)?,
                _ => return Err(UnifyError::Mismatch),
            }
        }
        Ok(())
    }

    fn concrete_fn_sig(&mut self, sema: &Sema, ty: TypeId) -> Option<(Vec<InferTyId>, InferTyId)> {
        if let Some(ci) = sema.closures.get(&ty) {
            let ps = ci.params.iter().map(|&p| self.concrete(p)).collect();
            let r = self.concrete(ci.ret);
            return Some((ps, r));
        }
        match sema.types.get(ty).clone() {
            TypeKind::FnPtr(fp) => {
                let ps = fp.params.iter().map(|&p| self.concrete(p)).collect();
                let r = self.concrete(fp.ret);
                Some((ps, r))
            }
            TypeKind::DynTrait(dt) => dt.fn_sig.map(|(ps, r)| {
                let ips = ps.iter().map(|&p| self.concrete(p)).collect();
                let ir = self.concrete(r);
                (ips, ir)
            }),
            _ => None,
        }
    }

    fn unify_with_callable(
        &mut self,
        sema: &Sema,
        params: Vec<InferTyId>,
        ret: InferTyId,
        callable: TypeId,
    ) -> Result<(), UnifyError> {
        let sig = self.concrete_fn_sig(sema, callable);
        let (known, known_ret) = sig.ok_or(UnifyError::Mismatch)?;
        if params.len() != known.len() {
            return Err(UnifyError::Mismatch);
        }
        for (x, y) in params.into_iter().zip(known) {
            self.unify(sema, x, y)?;
        }
        self.unify(sema, ret, known_ret)
    }

    fn bind_var_to_ty(
        &mut self,
        sema: &Sema,
        vid: TyVarId,
        target: InferTyId,
    ) -> Result<(), UnifyError> {
        let target = self.resolve_shallow(target);
        if let InferTy::Var(other) = self.nodes[target.0 as usize] {
            if vid == other {
                return Ok(());
            }
            let k1 = self.var_kind(vid);
            let k2 = self.var_kind(other);
            match (k1, k2) {
                (VarKind::Int, VarKind::Float) | (VarKind::Float, VarKind::Int) => {
                    return Err(UnifyError::Mismatch);
                }
                (VarKind::Int, VarKind::General | VarKind::MaybeUnsized) => {
                    self.set_ty_var_kind(other, VarKind::Int);
                }
                (VarKind::Float, VarKind::General | VarKind::MaybeUnsized) => {
                    self.set_ty_var_kind(other, VarKind::Float);
                }
                (VarKind::General, VarKind::MaybeUnsized) => {
                    self.set_ty_var_kind(other, VarKind::General);
                }
                _ => {}
            }
            self.bind_ty_var(vid, target);
            return Ok(());
        }
        if self.occurs(vid, target, 0) {
            return Err(UnifyError::OccursCheck);
        }
        match self.var_kind(vid) {
            VarKind::General | VarKind::MaybeUnsized => {
                self.bind_ty_var(vid, target);
                Ok(())
            }
            VarKind::Int => match self.nodes[target.0 as usize] {
                InferTy::Concrete(ty) if sema.types.is_int(ty) || ty == TY_NEVER => {
                    if ty != TY_NEVER {
                        self.bind_ty_var(vid, target);
                    }
                    Ok(())
                }
                _ => Err(UnifyError::Mismatch),
            },
            VarKind::Float => match self.nodes[target.0 as usize] {
                InferTy::Concrete(ty) if sema.types.is_float(ty) || ty == TY_NEVER => {
                    if ty != TY_NEVER {
                        self.bind_ty_var(vid, target);
                    }
                    Ok(())
                }
                _ => Err(UnifyError::Mismatch),
            },
        }
    }

    pub(crate) fn unify(
        &mut self,
        sema: &Sema,
        a: InferTyId,
        b: InferTyId,
    ) -> Result<(), UnifyError> {
        let a = self.resolve_shallow(a);
        let b = self.resolve_shallow(b);
        if a == b {
            return Ok(());
        }
        let na = self.nodes[a.0 as usize].clone();
        let nb = self.nodes[b.0 as usize].clone();

        match (na, nb) {
            (InferTy::Concrete(TY_NEVER), _) | (_, InferTy::Concrete(TY_NEVER)) => Ok(()),
            (InferTy::Var(va), _) => self.bind_var_to_ty(sema, va, b),
            (_, InferTy::Var(vb)) => self.bind_var_to_ty(sema, vb, a),
            (InferTy::Concrete(ta), InferTy::Concrete(tb)) => {
                if ta == tb {
                    Ok(())
                } else {
                    Err(UnifyError::Mismatch)
                }
            }
            (
                InferTy::Ref {
                    mutable: m1,
                    inner: i1,
                },
                InferTy::Ref {
                    mutable: m2,
                    inner: i2,
                },
            ) => {
                if m1 != m2 {
                    return Err(UnifyError::Mismatch);
                }
                self.unify(sema, i1, i2)
            }
            (InferTy::Ref { mutable, inner }, InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::Ref { mutable, inner }) => match *sema.types.get(ct)
            {
                TypeKind::Ref {
                    mutable: cm,
                    inner: ci,
                } if cm == mutable => {
                    let ci_id = self.concrete(ci);
                    self.unify(sema, inner, ci_id)
                }
                _ => Err(UnifyError::Mismatch),
            },
            (
                InferTy::Ptr {
                    mutable: m1,
                    inner: i1,
                },
                InferTy::Ptr {
                    mutable: m2,
                    inner: i2,
                },
            ) => {
                if m1 != m2 {
                    return Err(UnifyError::Mismatch);
                }
                self.unify(sema, i1, i2)
            }
            (InferTy::Ptr { mutable, inner }, InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::Ptr { mutable, inner }) => match *sema.types.get(ct)
            {
                TypeKind::Ptr {
                    mutable: cm,
                    inner: ci,
                } if cm == mutable => {
                    let ci_id = self.concrete(ci);
                    self.unify(sema, inner, ci_id)
                }
                _ => Err(UnifyError::Mismatch),
            },
            (InferTy::Slice(e1), InferTy::Slice(e2)) => self.unify(sema, e1, e2),
            (InferTy::Slice(el), InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::Slice(el)) => match *sema.types.get(ct) {
                TypeKind::Slice(cel) => {
                    let cel_id = self.concrete(cel);
                    self.unify(sema, el, cel_id)
                }
                _ => Err(UnifyError::Mismatch),
            },
            (InferTy::Array { elem: e1, len: l1 }, InferTy::Array { elem: e2, len: l2 }) => {
                self.unify_const(l1, l2)?;
                self.unify(sema, e1, e2)
            }
            (InferTy::Array { elem, len }, InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::Array { elem, len }) => match *sema.types.get(ct) {
                TypeKind::Array {
                    elem: cel,
                    len: clen,
                } => {
                    self.unify_const(len, InferConst::Concrete(i128::from(clen)))?;
                    let cel_id = self.concrete(cel);
                    self.unify(sema, elem, cel_id)
                }
                _ => Err(UnifyError::Mismatch),
            },
            (InferTy::Tuple(e1), InferTy::Tuple(e2)) => {
                if e1.len() != e2.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in e1.into_iter().zip(e2) {
                    self.unify(sema, x, y)?;
                }
                Ok(())
            }
            (InferTy::Tuple(es), InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::Tuple(es)) => {
                if es.is_empty() && ct == TY_UNIT {
                    return Ok(());
                }
                let elems = match sema.types.get(ct) {
                    TypeKind::Tuple(tt) => tt.elems.clone(),
                    _ => return Err(UnifyError::Mismatch),
                };
                if es.len() != elems.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, cy) in es.into_iter().zip(elems) {
                    let cy_id = self.concrete(cy);
                    self.unify(sema, x, cy_id)?;
                }
                Ok(())
            }
            (InferTy::Adt { gid: g1, args: a1 }, InferTy::Adt { gid: g2, args: a2 }) => {
                let cg1 = sema.unwrap_generic_type_alias(g1);
                let cg2 = sema.unwrap_generic_type_alias(g2);
                if cg1 != cg2 {
                    return Err(UnifyError::Mismatch);
                }
                self.unify_args(sema, &a1, &a2)
            }
            (InferTy::Adt { gid, args }, InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::Adt { gid, args }) => {
                let Some((og, margs)) = sema.mono_type_origin.get(&ct).cloned() else {
                    return Err(UnifyError::Mismatch);
                };
                if sema.unwrap_generic_type_alias(gid) != sema.unwrap_generic_type_alias(og) {
                    return Err(UnifyError::Mismatch);
                }
                let concrete_args: Vec<InferArg> = margs
                    .into_iter()
                    .map(|ma| match ma {
                        MonoArg::Type(t) => InferArg::Type(self.concrete(t)),
                        MonoArg::Const(v) => InferArg::Const(InferConst::Concrete(v)),
                    })
                    .collect();
                self.unify_args(sema, &args, &concrete_args)
            }
            (
                InferTy::FnSig {
                    params: p1,
                    ret: r1,
                    ptr: ptr1,
                },
                InferTy::FnSig {
                    params: p2,
                    ret: r2,
                    ptr: ptr2,
                },
            ) => {
                if p1.len() != p2.len() || ptr1.zip(ptr2).is_some_and(|(a, b)| a != b) {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in p1.into_iter().zip(p2) {
                    self.unify(sema, x, y)?;
                }
                self.unify(sema, r1, r2)
            }
            (
                InferTy::FnSig { params, ret, .. },
                InferTy::Opaque {
                    fn_sig: Some((op, or)),
                    ..
                },
            )
            | (
                InferTy::Opaque {
                    fn_sig: Some((op, or)),
                    ..
                },
                InferTy::FnSig { params, ret, .. },
            ) => {
                if params.len() != op.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in params.into_iter().zip(op) {
                    self.unify(sema, x, y)?;
                }
                self.unify(sema, ret, or)
            }
            (
                InferTy::Opaque {
                    fn_sig: Some((p1, r1)),
                    ..
                },
                InferTy::Opaque {
                    fn_sig: Some((p2, r2)),
                    ..
                },
            ) => {
                if p1.len() != p2.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in p1.into_iter().zip(p2) {
                    self.unify(sema, x, y)?;
                }
                self.unify(sema, r1, r2)
            }
            (InferTy::FnSig { params, ret, ptr }, InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::FnSig { params, ret, ptr }) => {
                let differs = |abi: FnPtrAbi| match sema.types.get(ct) {
                    TypeKind::FnPtr(fp) => {
                        (fp.is_c_abi, fp.is_variadic) != (abi.is_c_abi, abi.is_variadic)
                    }
                    _ => false,
                };
                if ptr.is_some_and(differs) {
                    return Err(UnifyError::Mismatch);
                }
                self.unify_with_callable(sema, params, ret, ct)
            }
            (
                InferTy::Opaque {
                    fn_sig: Some((params, ret)),
                    ..
                },
                InferTy::Concrete(ct),
            )
            | (
                InferTy::Concrete(ct),
                InferTy::Opaque {
                    fn_sig: Some((params, ret)),
                    ..
                },
            ) => self.unify_with_callable(sema, params, ret, ct),
            (
                InferTy::Opaque {
                    underlying: Some(u1),
                    ..
                },
                InferTy::Opaque {
                    underlying: Some(u2),
                    ..
                },
            ) if u1 == u2 => Ok(()),
            (
                InferTy::Opaque {
                    underlying: Some(u),
                    ..
                },
                _,
            ) => {
                let uid = self.concrete(u);
                self.unify(sema, uid, b)
            }
            (
                _,
                InferTy::Opaque {
                    underlying: Some(u),
                    ..
                },
            ) => {
                let uid = self.concrete(u);
                self.unify(sema, a, uid)
            }
            (
                InferTy::Opaque {
                    bounds,
                    underlying: None,
                    ..
                },
                InferTy::Concrete(ct),
            )
            | (
                InferTy::Concrete(ct),
                InferTy::Opaque {
                    bounds,
                    underlying: None,
                    ..
                },
            ) if matches!(sema.types.get(ct), TypeKind::DynTrait(_)) => {
                let TypeKind::DynTrait(cdt) = sema.types.get(ct).clone() else {
                    unreachable!()
                };
                for b in bounds {
                    if b.trait_id.0 as usize == cdt.trait_id {
                        for (arg, &targ) in b.args.iter().zip(cdt.type_args.iter()) {
                            if let InferArg::Type(at) = *arg {
                                let ct_id = self.concrete(targ);
                                self.unify(sema, at, ct_id)?;
                            }
                        }
                        for (aname, aty) in &b.assoc_eqs {
                            if let Some(&(_, cty)) =
                                cdt.assoc_bindings.iter().find(|(n, _)| n == aname)
                            {
                                let ct_id = self.concrete(cty);
                                self.unify(sema, *aty, ct_id)?;
                            }
                        }
                    }
                }
                Ok(())
            }
            _ => Err(UnifyError::Mismatch),
        }
    }

    pub(crate) fn collect_unresolved_ty_vars(&self, id: InferTyId, out: &mut BTreeSet<TyVarId>) {
        self.collect_unresolved_ty_vars_depth(id, out, 0);
    }

    fn collect_unresolved_ty_vars_depth(
        &self,
        id: InferTyId,
        out: &mut BTreeSet<TyVarId>,
        depth: u32,
    ) {
        if depth > 32 {
            return;
        }
        let r = self.resolve_shallow(id);
        match self.node(r) {
            InferTy::Var(v) => {
                out.insert(*v);
            }
            InferTy::Concrete(_) => {}
            InferTy::Adt { args, .. } => {
                for a in args {
                    if let InferArg::Type(t) = a {
                        self.collect_unresolved_ty_vars_depth(*t, out, depth + 1);
                    }
                }
            }
            InferTy::Ref { inner, .. }
            | InferTy::Ptr { inner, .. }
            | InferTy::Slice(inner)
            | InferTy::Array { elem: inner, .. } => {
                self.collect_unresolved_ty_vars_depth(*inner, out, depth + 1);
            }
            InferTy::Tuple(es) => {
                for &e in es {
                    self.collect_unresolved_ty_vars_depth(e, out, depth + 1);
                }
            }
            InferTy::FnSig { params, ret, .. } => {
                for &p in params {
                    self.collect_unresolved_ty_vars_depth(p, out, depth + 1);
                }
                self.collect_unresolved_ty_vars_depth(*ret, out, depth + 1);
            }
            InferTy::Opaque { bounds, fn_sig, .. } => {
                for b in bounds {
                    for a in &b.args {
                        if let InferArg::Type(t) = a {
                            self.collect_unresolved_ty_vars_depth(*t, out, depth + 1);
                        }
                    }
                    for (_, t) in &b.assoc_eqs {
                        self.collect_unresolved_ty_vars_depth(*t, out, depth + 1);
                    }
                }
                if let Some((ps, ret)) = fn_sig {
                    for &p in ps {
                        self.collect_unresolved_ty_vars_depth(p, out, depth + 1);
                    }
                    self.collect_unresolved_ty_vars_depth(*ret, out, depth + 1);
                }
            }
        }
    }

    pub(crate) fn apply_scoped_numeric_fallback(
        &mut self,
        sema: &mut Sema,
        escaping: &BTreeSet<TyVarId>,
    ) {
        let n = self.ty_vars.len();
        for i in 0..n {
            let vid = TyVarId(i as u32);
            if self.ty_vars[i].val.is_some() || escaping.contains(&vid) {
                continue;
            }
            let fallback = match self.ty_vars[i].kind {
                VarKind::Int => Some(TY_I32),
                VarKind::Float => Some(TY_F64),
                VarKind::General | VarKind::MaybeUnsized => None,
            };
            let Some(ft) = fallback else {
                continue;
            };
            let mut blocked_by_trait = false;
            for oi in 0..self.obligations.len() {
                let Some((tid, pred_args)) = (match &self.obligations[oi] {
                    Obligation::Trait(pred)
                        if matches!(
                            self.node(self.resolve_shallow(pred.self_ty)),
                            InferTy::Var(v) if *v == vid
                        ) =>
                    {
                        Some((pred.trait_id, pred.args.clone()))
                    }
                    _ => None,
                }) else {
                    continue;
                };
                if pred_args.is_empty() {
                    if !sema.type_implements_trait(ft, tid) {
                        blocked_by_trait = true;
                        break;
                    }
                } else {
                    let concrete_args: Option<Vec<TypeId>> = pred_args
                        .iter()
                        .map(|a| match a {
                            InferArg::Type(t) => self.materialize(sema, *t, Span::DUMMY),
                            InferArg::Const(_) => None,
                        })
                        .collect();
                    let ok = match concrete_args {
                        Some(cargs) => sema.type_implements_trait_with_args(ft, tid, &cargs),
                        None => false,
                    };
                    if !ok {
                        blocked_by_trait = true;
                        break;
                    }
                }
            }
            if !blocked_by_trait {
                let cid = self.concrete(ft);
                self.bind_ty_var(vid, cid);
            }
        }
    }

    pub(crate) fn apply_numeric_fallback(&mut self) {
        let n = self.ty_vars.len();
        for i in 0..n {
            if self.ty_vars[i].val.is_none() {
                let fallback = match self.ty_vars[i].kind {
                    VarKind::Int => Some(TY_I32),
                    VarKind::Float => Some(TY_F64),
                    VarKind::General | VarKind::MaybeUnsized => None,
                };
                if let Some(ft) = fallback {
                    let cid = self.concrete(ft);
                    self.bind_ty_var(TyVarId(i as u32), cid);
                }
            }
        }
    }

    pub(crate) fn materialize(
        &mut self,
        sema: &mut Sema,
        id: InferTyId,
        span: Span,
    ) -> Option<TypeId> {
        self.materialize_depth(sema, id, span, 0, false)
    }

    /// Final materialization after all downstream constraints and worklist obligations have
    /// been solved: allows unconstrained trailing generic parameters with AST defaults
    /// (such as `S = RandomState` on `IndexMap<K, V, S>`) to fall back to their defaults.
    pub(crate) fn materialize_final(
        &mut self,
        sema: &mut Sema,
        id: InferTyId,
        span: Span,
    ) -> Option<TypeId> {
        self.materialize_depth(sema, id, span, 0, true)
    }

    fn materialize_depth(
        &mut self,
        sema: &mut Sema,
        id: InferTyId,
        span: Span,
        depth: u32,
        allow_defaults: bool,
    ) -> Option<TypeId> {
        if depth > 32 {
            return None;
        }
        let id = self.resolve_shallow(id);
        match self.nodes[id.0 as usize].clone() {
            InferTy::Concrete(ct) => Some(ct),
            InferTy::Var(_)
            | InferTy::Opaque {
                underlying: None, ..
            } => None,
            InferTy::Opaque {
                underlying: Some(u),
                ..
            } => Some(u),
            InferTy::Ref { mutable, inner } => {
                let it = self.materialize_depth(sema, inner, span, depth + 1, allow_defaults)?;
                Some(sema.types.intern_ref(mutable, it))
            }
            InferTy::Ptr { mutable, inner } => {
                let it = self.materialize_depth(sema, inner, span, depth + 1, allow_defaults)?;
                Some(sema.types.intern_ptr(mutable, it))
            }
            InferTy::Slice(inner) => {
                let it = self.materialize_depth(sema, inner, span, depth + 1, allow_defaults)?;
                Some(sema.types.intern_slice(it))
            }
            InferTy::Array { elem, len } => {
                let el = self.materialize_depth(sema, elem, span, depth + 1, allow_defaults)?;
                let InferConst::Concrete(v) = self.resolve_const(len) else {
                    return None;
                };
                if v < 0 {
                    return None;
                }
                Some(sema.types.intern_array(el, v as u64))
            }
            InferTy::Tuple(es) => {
                if es.is_empty() {
                    return Some(TY_UNIT);
                }
                let mut concrete_es = Vec::with_capacity(es.len());
                for e in es {
                    concrete_es.push(self.materialize_depth(
                        sema,
                        e,
                        span,
                        depth + 1,
                        allow_defaults,
                    )?);
                }
                Some(sema.types.intern_tuple(concrete_es))
            }
            InferTy::Adt { gid, args } => {
                let tpl = sema.generic_types[gid.0 as usize].clone();
                let mut margs = Vec::with_capacity(tpl.generics.len().max(args.len()));
                let mut subst = InferSubst::default();
                for (idx, gp) in tpl.generics.iter().enumerate() {
                    match gp {
                        GenericParam::Type(tp) => {
                            let ct = match args.get(idx).copied() {
                                Some(InferArg::Type(t)) => {
                                    if let Some(c) = self.materialize_depth(
                                        sema,
                                        t,
                                        span,
                                        depth + 1,
                                        allow_defaults,
                                    ) {
                                        c
                                    } else if allow_defaults
                                        && idx > 0
                                        && matches!(
                                            self.node(self.resolve_shallow(t)),
                                            InferTy::Var(_)
                                        )
                                        && let Some(def_te) = &tp.default
                                    {
                                        let dt = self.lower_type_expr(
                                            sema, def_te, tpl.mod_id, None, &subst,
                                        );
                                        self.materialize_depth(
                                            sema,
                                            dt,
                                            span,
                                            depth + 1,
                                            allow_defaults,
                                        )?
                                    } else {
                                        return None;
                                    }
                                }
                                None => {
                                    let def_te = tp.default.as_ref()?;
                                    let dt = self
                                        .lower_type_expr(sema, def_te, tpl.mod_id, None, &subst);
                                    self.materialize_depth(
                                        sema,
                                        dt,
                                        span,
                                        depth + 1,
                                        allow_defaults,
                                    )?
                                }
                                _ => return None,
                            };
                            if sema.types.is_unsized(ct) {
                                if !tp.may_be_unsized(&[]) {
                                    return None;
                                }
                            }
                            subst.types.insert(tp.name.clone(), self.concrete(ct));
                            margs.push(MonoArg::Type(ct));
                        }
                        GenericParam::Const(cp) => {
                            let v = match args.get(idx).copied() {
                                Some(InferArg::Const(c)) => match self.resolve_const(c) {
                                    InferConst::Concrete(v) => v,
                                    InferConst::Var(_) if allow_defaults && idx > 0 => {
                                        let def_ce = cp.default.as_ref()?;
                                        let dc =
                                            self.lower_const_expr(sema, def_ce, tpl.mod_id, &subst);
                                        match self.resolve_const(dc) {
                                            InferConst::Concrete(v) => v,
                                            InferConst::Var(_) => return None,
                                        }
                                    }
                                    InferConst::Var(_) => return None,
                                },
                                None => {
                                    let def_ce = cp.default.as_ref()?;
                                    let dc =
                                        self.lower_const_expr(sema, def_ce, tpl.mod_id, &subst);
                                    match self.resolve_const(dc) {
                                        InferConst::Concrete(v) => v,
                                        InferConst::Var(_) => return None,
                                    }
                                }
                                _ => return None,
                            };
                            subst
                                .consts
                                .insert(cp.name.clone(), InferConst::Concrete(v));
                            margs.push(MonoArg::Const(v));
                        }
                    }
                }
                sema.instantiate_generic_type_mono(gid, margs, span).ok()
            }
            InferTy::FnSig { params, ret, ptr } => {
                let FnPtrAbi {
                    is_c_abi,
                    is_variadic,
                } = ptr?;
                let mut ps = Vec::with_capacity(params.len());
                for p in params {
                    ps.push(self.materialize_depth(sema, p, span, depth + 1, allow_defaults)?);
                }
                let r = self.materialize_depth(sema, ret, span, depth + 1, allow_defaults)?;
                Some(sema.types.intern_fn_ptr(FnPtrType {
                    params: ps,
                    ret: r,
                    is_c_abi,
                    is_variadic,
                }))
            }
        }
    }

    pub(crate) fn materialize_fn_sig(
        &mut self,
        sema: &mut Sema,
        id: InferTyId,
        span: Span,
    ) -> Option<(Vec<TypeId>, Option<TypeId>)> {
        let id = self.resolve_shallow(id);
        match self.nodes[id.0 as usize].clone() {
            InferTy::FnSig { params, ret, .. }
            | InferTy::Opaque {
                fn_sig: Some((params, ret)),
                ..
            } => {
                let mut ps = Vec::with_capacity(params.len());
                for p in params {
                    ps.push(self.materialize(sema, p, span)?);
                }
                let r = self.materialize(sema, ret, span);
                Some((ps, r))
            }
            InferTy::Concrete(ct) => {
                if let Some(ci) = sema.closures.get(&ct) {
                    Some((ci.params.clone(), Some(ci.ret)))
                } else if let TypeKind::FnPtr(fp) = sema.types.get(ct) {
                    Some((fp.params.clone(), Some(fp.ret)))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn display(&self, sema: &Sema, id: InferTyId) -> String {
        let id = self.resolve_shallow(id);
        match &self.nodes[id.0 as usize] {
            InferTy::Concrete(t) => sema.types.type_name(*t),
            InferTy::Var(v) => match self.var_kind(*v) {
                VarKind::General | VarKind::MaybeUnsized => format!("?T{}", v.0),
                VarKind::Int => format!("?I{}", v.0),
                VarKind::Float => format!("?F{}", v.0),
            },
            InferTy::Ref { mutable, inner } => {
                if *mutable {
                    format!("&mut {}", self.display(sema, *inner))
                } else {
                    format!("&{}", self.display(sema, *inner))
                }
            }
            InferTy::Ptr { mutable, inner } => {
                if *mutable {
                    format!("*mut {}", self.display(sema, *inner))
                } else {
                    format!("*const {}", self.display(sema, *inner))
                }
            }
            InferTy::Slice(el) => format!("[{}]", self.display(sema, *el)),
            InferTy::Array { elem, len } => match self.resolve_const(*len) {
                InferConst::Concrete(n) => format!("[{}; {}]", self.display(sema, *elem), n),
                InferConst::Var(c) => format!("[{}; ?C{}]", self.display(sema, *elem), c.0),
            },
            InferTy::Tuple(es) => {
                let parts: Vec<String> = es.iter().map(|&e| self.display(sema, e)).collect();
                format!("({})", parts.join(", "))
            }
            InferTy::Adt { gid, args } => {
                let name = &sema.generic_types[gid.0 as usize].name;
                let parts: Vec<String> = args
                    .iter()
                    .map(|a| match a {
                        InferArg::Type(t) => self.display(sema, *t),
                        InferArg::Const(c) => match self.resolve_const(*c) {
                            InferConst::Concrete(v) => format!("{v}"),
                            InferConst::Var(cv) => format!("?C{}", cv.0),
                        },
                    })
                    .collect();
                format!("{name}<{}>", parts.join(", "))
            }
            InferTy::FnSig { params, ret, .. } => {
                let ps: Vec<String> = params.iter().map(|&p| self.display(sema, p)).collect();
                format!("fn({}) -> {}", ps.join(", "), self.display(sema, *ret))
            }
            InferTy::Opaque { fn_sig, .. } => {
                if let Some((ps, r)) = fn_sig {
                    let s: Vec<String> = ps.iter().map(|&p| self.display(sema, p)).collect();
                    format!("impl Fn({}) -> {}", s.join(", "), self.display(sema, *r))
                } else {
                    String::from("impl Trait")
                }
            }
        }
    }
}

fn resolve_prim_name(s: &str) -> Option<TypeId> {
    Some(match s {
        "bool" => TY_BOOL,
        "char" => TY_CHAR,
        "i8" => TY_I8,
        "i16" => TY_I16,
        "i32" => TY_I32,
        "i64" => TY_I64,
        "i128" => TY_I128,
        "isize" => TY_ISIZE,
        "u8" => TY_U8,
        "u16" => TY_U16,
        "u32" => TY_U32,
        "u64" => TY_U64,
        "u128" => TY_U128,
        "usize" => TY_USIZE,
        "f32" => TY_F32,
        "f64" => TY_F64,
        "str" => TY_STR,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use alloc::rc::Rc;

    use super::*;
    use crate::rust::span::Span;

    fn dummy_sema() -> Sema {
        Sema::new(Rc::default(), super::super::SemaConfig::default())
    }

    #[test]
    fn occurs_check_rejects_infinite_type() {
        let sema = dummy_sema();
        let mut cx = InferCx::new();
        let v = cx.fresh_ty_var();
        let ref_v = cx.alloc(InferTy::Ref {
            mutable: false,
            inner: v,
        });
        assert_eq!(cx.unify(&sema, v, ref_v), Err(UnifyError::OccursCheck));
        let tup_v = cx.alloc(InferTy::Tuple(alloc::vec![v, v]));
        assert_eq!(cx.unify(&sema, v, tup_v), Err(UnifyError::OccursCheck));
    }

    #[test]
    fn int_and_float_vars_reject_incompatible_types() {
        let sema = dummy_sema();
        let mut cx = InferCx::new();
        let iv = cx.fresh_int_var();
        let fv = cx.fresh_float_var();
        assert_eq!(cx.unify(&sema, iv, fv), Err(UnifyError::Mismatch));
        let f64_ty = cx.concrete(TY_F64);
        assert_eq!(cx.unify(&sema, iv, f64_ty), Err(UnifyError::Mismatch));
        let u32_ty = cx.concrete(TY_U32);
        assert_eq!(cx.unify(&sema, fv, u32_ty), Err(UnifyError::Mismatch));
        assert_eq!(cx.unify(&sema, iv, u32_ty), Ok(()));
        assert_eq!(cx.unify(&sema, fv, f64_ty), Ok(()));
    }

    #[test]
    fn numeric_fallback_defaults_unconstrained_vars() {
        let mut sema = dummy_sema();
        let mut cx = InferCx::new();
        let iv = cx.fresh_int_var();
        let fv = cx.fresh_float_var();
        let gv = cx.fresh_ty_var();
        cx.apply_numeric_fallback();
        assert_eq!(cx.materialize(&mut sema, iv, Span::DUMMY), Some(TY_I32));
        assert_eq!(cx.materialize(&mut sema, fv, Span::DUMMY), Some(TY_F64));
        assert_eq!(cx.materialize(&mut sema, gv, Span::DUMMY), None);
    }

    #[test]
    fn snapshot_and_rollback_undo_bindings() {
        let mut sema = dummy_sema();
        let mut cx = InferCx::new();
        let v = cx.fresh_ty_var();
        let snap = cx.snapshot();
        let u64_ty = cx.concrete(TY_U64);
        assert_eq!(cx.unify(&sema, v, u64_ty), Ok(()));
        assert_eq!(cx.materialize(&mut sema, v, Span::DUMMY), Some(TY_U64));
        cx.rollback(snap);
        assert_eq!(cx.materialize(&mut sema, v, Span::DUMMY), None);
        let bool_ty = cx.concrete(TY_BOOL);
        assert_eq!(cx.unify(&sema, v, bool_ty), Ok(()));
        assert_eq!(cx.materialize(&mut sema, v, Span::DUMMY), Some(TY_BOOL));
    }
}

impl TypeGenericParam {
    /// The trait bounds in the declaration and its where clause, with their arguments.
    pub(crate) fn declared_bounds(&self) -> impl Iterator<Item = (&Vec<String>, &[GenericArg])> {
        let with_args = &self.trait_bound_args;
        let plain = self
            .trait_bounds
            .iter()
            .filter(|p| with_args.iter().all(|(q, _)| q != *p));
        with_args
            .iter()
            .map(|(p, a)| (p, &a[..]))
            .chain(plain.map(|p| (p, &[][..])))
    }

    /// Whether `?Sized` lifts the implicit `Sized` bound, here or in a where clause.
    pub(crate) fn may_be_unsized(
        &self,
        where_bounds: &[(TypeExpr, Vec<String>, Vec<GenericArg>)],
    ) -> bool {
        let lifts = |path: &[String]| path.last().is_some_and(|s| s == "?Sized");
        self.trait_bounds.iter().any(|p| lifts(p))
            || where_bounds
                .iter()
                .any(|(lhs, path, _)| lifts(path) && lhs.as_ident() == Some(&self.name))
    }
}
