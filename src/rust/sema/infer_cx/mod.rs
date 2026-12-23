//! Hindley-Milner type inference context with transactional union-find,
//! occurs check, generic type-alias expansion, and trait obligation solving.

pub(crate) mod queries;
pub(crate) mod solve_expr;
mod solve_expr_methods;
pub(crate) mod traits;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::Sema;
use super::generics::{GenericTypeId, GenericTypeKind, MonoArg};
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
        /// True only for an explicit function-pointer type `fn(...) -> ...`;
        /// false for anonymous closures and `Fn`/`FnMut`/`FnOnce` signatures,
        /// which must never materialize as `TypeKind::FnPtr`.
        is_fn_ptr: bool,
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
        prev_val: Option<i128>,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    undo_len: usize,
    obligations: Vec<Obligation>,
    nodes_len: usize,
    ty_vars_len: usize,
    const_vars_len: usize,
    progress_epoch: u64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LightSnapshot {
    undo_len: usize,
    obligations_len: usize,
    nodes_len: usize,
    ty_vars_len: usize,
    const_vars_len: usize,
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
    const_vars: Vec<Option<i128>>,
    undo_log: Vec<UndoEntry>,
    pub(crate) obligations: Vec<Obligation>,
    pub(crate) progress_epoch: u64,
    pub(super) last_solved_epoch: u64,
    pub(super) last_solved_ob_len: usize,
}

impl InferCx {
    pub(crate) fn new() -> Self {
        Self {
            nodes: Vec::new(),
            ty_vars: Vec::new(),
            const_vars: Vec::new(),
            undo_log: Vec::new(),
            obligations: Vec::new(),
            progress_epoch: 0,
            last_solved_epoch: u64::MAX,
            last_solved_ob_len: 0,
        }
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
        let maybe_unsized = tp
            .trait_bounds
            .iter()
            .any(|p| p.len() == 1 && p[0] == "?Sized")
            || where_trait_bounds.iter().any(|(lhs, bpath, _)| {
                bpath.len() == 1
                    && bpath[0] == "?Sized"
                    && matches!(
                        &lhs.kind,
                        TypeExprKind::Path { segs, args }
                            if segs.len() == 1 && args.is_empty() && segs[0] == tp.name
                    )
            });
        if maybe_unsized {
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

    pub(crate) fn snapshot(&self) -> Snapshot {
        Snapshot {
            undo_len: self.undo_log.len(),
            obligations: self.obligations.clone(),
            nodes_len: self.nodes.len(),
            ty_vars_len: self.ty_vars.len(),
            const_vars_len: self.const_vars.len(),
            progress_epoch: self.progress_epoch,
        }
    }

    pub(crate) fn rollback(&mut self, snap: Snapshot) {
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
        self.obligations = snap.obligations;
        self.nodes.truncate(snap.nodes_len);
        self.ty_vars.truncate(snap.ty_vars_len);
        self.const_vars.truncate(snap.const_vars_len);
        self.progress_epoch = snap.progress_epoch;
        self.last_solved_epoch = u64::MAX;
    }

    pub(crate) fn snapshot_light(&self) -> LightSnapshot {
        LightSnapshot {
            undo_len: self.undo_log.len(),
            obligations_len: self.obligations.len(),
            nodes_len: self.nodes.len(),
            ty_vars_len: self.ty_vars.len(),
            const_vars_len: self.const_vars.len(),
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

    pub(crate) fn resolve_const(&self, c: InferConst) -> InferConst {
        match c {
            InferConst::Concrete(v) => InferConst::Concrete(v),
            InferConst::Var(cid) => match self.const_vars[cid.0 as usize] {
                Some(v) => InferConst::Concrete(v),
                None => InferConst::Var(cid),
            },
        }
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

    fn bind_const_var(&mut self, cid: ConstVarId, val: i128) {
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

    pub(crate) fn obligation_has_var(&self, ob: &Obligation) -> bool {
        match ob {
            Obligation::FnBound {
                self_ty,
                params,
                ret,
                ..
            } => {
                self.has_unresolved_var(*self_ty)
                    || params.iter().any(|&p| self.has_unresolved_var(p))
                    || self.has_unresolved_var(*ret)
            }
            Obligation::Trait(pred) => {
                self.has_unresolved_var(pred.self_ty)
                    || pred.args.iter().any(|a| match a {
                        InferArg::Type(t) => self.has_unresolved_var(*t),
                        InferArg::Const(c) => matches!(self.resolve_const(*c), InferConst::Var(_)),
                    })
                    || pred
                        .assoc_eqs
                        .iter()
                        .any(|(_, t)| self.has_unresolved_var(*t))
            }
            Obligation::Projection {
                target,
                self_ty,
                trait_args,
                ..
            } => {
                self.has_unresolved_var(*target)
                    || self.has_unresolved_var(*self_ty)
                    || trait_args.iter().any(|a| match a {
                        InferArg::Type(t) => self.has_unresolved_var(*t),
                        InferArg::Const(c) => matches!(self.resolve_const(*c), InferConst::Var(_)),
                    })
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
                self.bind_const_var(v, y);
                Ok(())
            }
            (InferConst::Var(va), InferConst::Var(vb)) if va == vb => Ok(()),
            (InferConst::Var(_), InferConst::Var(_)) => Ok(()),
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
                    ..
                },
                InferTy::FnSig {
                    params: p2,
                    ret: r2,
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
            (InferTy::FnSig { params, ret, .. }, InferTy::Concrete(ct))
            | (InferTy::Concrete(ct), InferTy::FnSig { params, ret, .. })
            | (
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
            ) => {
                let Some((cp, cr)) = self.concrete_fn_sig(sema, ct) else {
                    return Err(UnifyError::Mismatch);
                };
                if params.len() != cp.len() {
                    return Err(UnifyError::Mismatch);
                }
                for (x, y) in params.into_iter().zip(cp) {
                    self.unify(sema, x, y)?;
                }
                self.unify(sema, ret, cr)
            }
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
            _ => Err(UnifyError::Mismatch),
        }
    }

    pub(crate) fn lower_type_expr(
        &mut self,
        sema: &mut Sema,
        te: &TypeExpr,
        mod_id: usize,
        self_ty: Option<InferTyId>,
        subst: &InferSubst,
    ) -> InferTyId {
        self.lower_type_expr_depth(sema, te, mod_id, self_ty, subst, 0)
    }

    fn lower_type_expr_depth(
        &mut self,
        sema: &mut Sema,
        te: &TypeExpr,
        mod_id: usize,
        self_ty: Option<InferTyId>,
        subst: &InferSubst,
        depth: u32,
    ) -> InferTyId {
        if depth > 24 {
            return self.fresh_ty_var();
        }
        match &te.kind {
            TypeExprKind::Infer => self.fresh_ty_var(),
            TypeExprKind::Never => self.concrete(TY_NEVER),
            TypeExprKind::Tuple(es) => {
                if es.is_empty() {
                    return self.concrete(TY_UNIT);
                }
                let elems: Vec<InferTyId> = es
                    .iter()
                    .map(|e| self.lower_type_expr_depth(sema, e, mod_id, self_ty, subst, depth + 1))
                    .collect();
                self.alloc(InferTy::Tuple(elems))
            }
            TypeExprKind::Ref { mutable, inner } => {
                let it = self.lower_type_expr_depth(sema, inner, mod_id, self_ty, subst, depth + 1);
                self.alloc(InferTy::Ref {
                    mutable: *mutable,
                    inner: it,
                })
            }
            TypeExprKind::Ptr { mutable, inner } => {
                let it = self.lower_type_expr_depth(sema, inner, mod_id, self_ty, subst, depth + 1);
                self.alloc(InferTy::Ptr {
                    mutable: *mutable,
                    inner: it,
                })
            }
            TypeExprKind::Slice(inner) => {
                let it = self.lower_type_expr_depth(sema, inner, mod_id, self_ty, subst, depth + 1);
                self.alloc(InferTy::Slice(it))
            }
            TypeExprKind::Array(elem, len_expr) => {
                let el = self.lower_type_expr_depth(sema, elem, mod_id, self_ty, subst, depth + 1);
                let len = self.lower_const_expr(sema, len_expr, mod_id, subst);
                self.alloc(InferTy::Array { elem: el, len })
            }
            TypeExprKind::FnPtr(__fp) => {
                let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
                let ps: Vec<InferTyId> = params
                    .iter()
                    .map(|p| self.lower_type_expr_depth(sema, p, mod_id, self_ty, subst, depth + 1))
                    .collect();
                let r = match ret.as_deref() {
                    Some(rt) => {
                        self.lower_type_expr_depth(sema, rt, mod_id, self_ty, subst, depth + 1)
                    }
                    None => self.concrete(TY_UNIT),
                };
                self.alloc(InferTy::FnSig {
                    params: ps,
                    ret: r,
                    is_fn_ptr: true,
                })
            }
            TypeExprKind::ImplFn(fb) => {
                let ps: Vec<InferTyId> = fb
                    .params
                    .iter()
                    .map(|p| self.lower_type_expr_depth(sema, p, mod_id, self_ty, subst, depth + 1))
                    .collect();
                let r = match fb.ret.as_deref() {
                    Some(rt) => {
                        self.lower_type_expr_depth(sema, rt, mod_id, self_ty, subst, depth + 1)
                    }
                    None => self.concrete(TY_UNIT),
                };
                self.alloc(InferTy::Opaque {
                    bounds: Vec::new(),
                    fn_sig: Some((ps, r)),
                    underlying: None,
                })
            }
            TypeExprKind::ImplTrait(__it) => {
                let ImplTraitTypeExpr {
                    bounds,
                    bound_args,
                    assoc_bounds,
                } = __it.as_ref();
                let dummy_self = self.fresh_ty_var();
                let mut preds = Vec::new();
                for bp in bounds {
                    let Some(tid) = sema.resolve_trait_path(bp, mod_id) else {
                        continue;
                    };
                    let targs = bound_args
                        .iter()
                        .find(|(p, _)| p == bp)
                        .map(|(_, a)| {
                            a.iter()
                                .map(|ga| match ga {
                                    GenericArg::Type(t) => {
                                        InferArg::Type(self.lower_type_expr_depth(
                                            sema,
                                            t,
                                            mod_id,
                                            self_ty,
                                            subst,
                                            depth + 1,
                                        ))
                                    }
                                    GenericArg::Const(c) => InferArg::Const(
                                        self.lower_const_expr(sema, c, mod_id, subst),
                                    ),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let aeqs = assoc_bounds
                        .iter()
                        .filter(|(p, _, _)| p == bp)
                        .map(|(_, aname, ate)| {
                            let aty = self.lower_type_expr_depth(
                                sema,
                                ate,
                                mod_id,
                                self_ty,
                                subst,
                                depth + 1,
                            );
                            (aname.clone(), aty)
                        })
                        .collect();
                    preds.push(TraitPredicate {
                        self_ty: dummy_self,
                        trait_id: tid,
                        args: targs,
                        assoc_eqs: aeqs,
                    });
                }
                self.alloc(InferTy::Opaque {
                    bounds: preds,
                    fn_sig: None,
                    underlying: None,
                })
            }
            TypeExprKind::Qualified(__qt) => {
                let QualifiedTypeExpr {
                    self_ty: q_self,
                    trait_path,
                    trait_args,
                    assoc,
                    ..
                } = __qt.as_ref();
                let qs =
                    self.lower_type_expr_depth(sema, q_self, mod_id, self_ty, subst, depth + 1);
                let tid = trait_path
                    .as_ref()
                    .and_then(|tp| sema.resolve_trait_path(tp, mod_id));
                let targs: Vec<InferArg> = trait_args
                    .iter()
                    .map(|ga| match ga {
                        GenericArg::Type(t) => InferArg::Type(self.lower_type_expr_depth(
                            sema,
                            t,
                            mod_id,
                            self_ty,
                            subst,
                            depth + 1,
                        )),
                        GenericArg::Const(c) => {
                            InferArg::Const(self.lower_const_expr(sema, c, mod_id, subst))
                        }
                    })
                    .collect();
                let proj_var = self.fresh_ty_var();
                self.obligations.push(Obligation::Projection {
                    target: proj_var,
                    self_ty: qs,
                    trait_id: tid,
                    trait_args: targs,
                    assoc: assoc.clone(),
                });
                proj_var
            }
            TypeExprKind::Path { segs, args } => {
                if segs.len() == 1 && args.is_empty() {
                    let s = segs[0].as_str();
                    if s == "Self"
                        && let Some(st) = self_ty
                    {
                        return st;
                    }
                    if let Some(&sub_t) = subst.types.get(s) {
                        return sub_t;
                    }
                    if let Some(prim) = resolve_prim_name(s) {
                        return self.concrete(prim);
                    }
                }
                if segs.len() == 2
                    && segs[0] == "Self"
                    && args.is_empty()
                    && let Some(st) = self_ty
                {
                    let assoc_name = &segs[1];
                    let (proj_tid, proj_targs) = if let Some(tid) = subst.self_trait_id {
                        let declaring = sema
                            .collect_supertraits(tid)
                            .into_iter()
                            .find(|&stid| {
                                sema.traits[stid.0 as usize].decl.items.iter().any(|it| {
                                    matches!(it, TraitItem::Type { name, .. } if name == assoc_name)
                                })
                            })
                            .unwrap_or(tid);
                        let targs = if declaring == tid {
                            subst.self_trait_args.clone()
                        } else {
                            Vec::new()
                        };
                        (Some(declaring), targs)
                    } else {
                        (None, Vec::new())
                    };
                    let proj_var = self.fresh_ty_var();
                    self.obligations.push(Obligation::Projection {
                        target: proj_var,
                        self_ty: st,
                        trait_id: proj_tid,
                        trait_args: proj_targs,
                        assoc: segs[1].clone(),
                    });
                    return proj_var;
                }
                if segs.len() == 2
                    && args.is_empty()
                    && let Some(&sub_t) = subst.types.get(&segs[0])
                {
                    let proj_var = self.fresh_ty_var();
                    self.obligations.push(Obligation::Projection {
                        target: proj_var,
                        self_ty: sub_t,
                        trait_id: None,
                        trait_args: Vec::new(),
                        assoc: segs[1].clone(),
                    });
                    return proj_var;
                }
                if let Some(gid) = sema.resolve_generic_type_path(segs, mod_id) {
                    let tpl = sema.generic_types[gid.0 as usize].clone();
                    let mut lowered_args = Vec::with_capacity(tpl.generics.len());
                    let mut alias_subst = InferSubst::default();
                    for (idx, gp) in tpl.generics.iter().enumerate() {
                        match gp {
                            GenericParam::Type(__tp) => {
                                let TypeGenericParam { name, default, .. } = __tp.as_ref();
                                let at = if let Some(GenericArg::Type(ate)) = args.get(idx) {
                                    self.lower_type_expr_depth(
                                        sema,
                                        ate,
                                        mod_id,
                                        self_ty,
                                        subst,
                                        depth + 1,
                                    )
                                } else if let Some(def_te) = default {
                                    self.lower_type_expr_depth(
                                        sema,
                                        def_te,
                                        tpl.mod_id,
                                        None,
                                        &alias_subst,
                                        depth + 1,
                                    )
                                } else {
                                    self.fresh_ty_var()
                                };
                                alias_subst.types.insert(name.clone(), at);
                                lowered_args.push(InferArg::Type(at));
                            }
                            GenericParam::Const(__cp) => {
                                let ConstGenericParam { name, default, .. } = __cp.as_ref();
                                let ac = if let Some(ga) = args.get(idx) {
                                    match ga {
                                        GenericArg::Const(ce) => {
                                            self.lower_const_expr(sema, ce, mod_id, subst)
                                        }
                                        GenericArg::Type(TypeExpr {
                                            kind: TypeExprKind::Path { segs: cs, args: ca },
                                            ..
                                        }) if ca.is_empty() => {
                                            if cs.len() == 1
                                                && let Some(&sc) = subst.consts.get(&cs[0])
                                            {
                                                sc
                                            } else if let Some((cv, _)) =
                                                sema.resolve_const_path(cs, mod_id, None)
                                                && let Some(v) = cv.as_i128()
                                            {
                                                InferConst::Concrete(v)
                                            } else {
                                                self.fresh_const_var()
                                            }
                                        }
                                        _ => self.fresh_const_var(),
                                    }
                                } else if let Some(def_ce) = default {
                                    self.lower_const_expr(sema, def_ce, tpl.mod_id, &alias_subst)
                                } else {
                                    self.fresh_const_var()
                                };
                                alias_subst.consts.insert(name.clone(), ac);
                                lowered_args.push(InferArg::Const(ac));
                            }
                        }
                    }
                    if let GenericTypeKind::Alias(ref aliased_te) = tpl.kind {
                        return self.lower_type_expr_depth(
                            sema,
                            aliased_te,
                            tpl.mod_id,
                            None,
                            &alias_subst,
                            depth + 1,
                        );
                    }
                    return self.alloc(InferTy::Adt {
                        gid,
                        args: lowered_args,
                    });
                }
                let concrete_self =
                    self_ty.and_then(|st| match self.nodes[self.resolve_shallow(st).0 as usize] {
                        InferTy::Concrete(ct) => Some(ct),
                        _ => None,
                    });
                if args.is_empty()
                    && let Some(ct) = sema.resolve_type_path(segs, mod_id, concrete_self)
                {
                    return self.concrete(ct);
                }
                if let Ok(ct) = sema.resolve_type(te, mod_id, concrete_self) {
                    return self.concrete(ct);
                }
                self.fresh_ty_var()
            }
            TypeExprKind::DynTrait(dt) => {
                let concrete_self =
                    self_ty.and_then(|st| match self.nodes[self.resolve_shallow(st).0 as usize] {
                        InferTy::Concrete(ct) => Some(ct),
                        _ => None,
                    });
                if let Ok(ct) = sema.resolve_type(te, mod_id, concrete_self) {
                    return self.concrete(ct);
                }
                if let Some(fb) = &dt.fn_bound {
                    let ps: Vec<InferTyId> = fb
                        .params
                        .iter()
                        .map(|p| {
                            self.lower_type_expr_depth(sema, p, mod_id, self_ty, subst, depth + 1)
                        })
                        .collect();
                    let r = match fb.ret.as_deref() {
                        Some(rt) => {
                            self.lower_type_expr_depth(sema, rt, mod_id, self_ty, subst, depth + 1)
                        }
                        None => self.concrete(TY_UNIT),
                    };
                    return self.alloc(InferTy::Opaque {
                        bounds: Vec::new(),
                        fn_sig: Some((ps, r)),
                        underlying: None,
                    });
                }
                self.fresh_ty_var()
            }
        }
    }

    pub(crate) fn lower_const_expr(
        &mut self,
        sema: &mut Sema,
        ce: &Expr,
        mod_id: usize,
        subst: &InferSubst,
    ) -> InferConst {
        if let ExprKind::Path { segs, args: __pa } = &ce.kind
            && segs.len() == 1
            && __pa.parent_ty_args().is_empty()
            && __pa.ty_args().is_empty()
            && let Some(&c) = subst.consts.get(&segs[0])
        {
            return c;
        }
        if let Ok((cv, _)) = sema.eval_const_expr(ce, Some(TY_USIZE), mod_id, None)
            && let Some(v) = cv.as_i128()
        {
            return InferConst::Concrete(v);
        }
        self.fresh_const_var()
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
                                let allows_unsized = tp
                                    .trait_bounds
                                    .iter()
                                    .any(|tb| tb.last().map(String::as_str) == Some("?Sized"));
                                if !allows_unsized {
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
            InferTy::FnSig {
                params,
                ret,
                is_fn_ptr,
            } => {
                if !is_fn_ptr {
                    return None;
                }
                let mut ps = Vec::with_capacity(params.len());
                for p in params {
                    ps.push(self.materialize_depth(sema, p, span, depth + 1, allow_defaults)?);
                }
                let r = self.materialize_depth(sema, ret, span, depth + 1, allow_defaults)?;
                Some(sema.types.intern_fn_ptr(FnPtrType {
                    params: ps,
                    ret: r,
                    is_c_abi: false,
                    is_variadic: false,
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
    use super::*;
    use crate::rust::span::Span;

    fn dummy_sema() -> Sema {
        Sema::new(Vec::new(), super::super::SemaConfig::default())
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
