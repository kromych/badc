//! What the source writes for the lifetimes of a value: in the types of variables and casts, and
//! in the paths that name functions, constants, and constructors.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::super::TraitId;
use super::super::super::scope::TypeName;
use super::super::body::*;
use super::super::declared::ImplId;
use super::super::defs::{AdtKind, Def, DefId};
use super::super::flow::Typed;
use super::super::lower::Generic;
use super::super::ty::*;
use super::Borrows;
use super::bounds::{Given, Known};
use super::lives::{Cause, Life, Why};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// The type that a path begins with, `path::<args>`.
#[derive(Clone, Copy)]
pub(in super::super) struct Owner<'p> {
    pub path: &'p [String],
    pub args: &'p GenericArgs,
    pub span: Span,
}

/// What the path of a struct names. Its type and its constructor are two names, which can mean
/// different things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Named {
    Type,
    Ctor,
}

impl Borrows<'_, '_> {
    /// The type that the source writes as `te`, which is `ty` without lifetimes. The check finds
    /// the lifetimes that it leaves out.
    pub(in super::super) fn written(&mut self, te: &TypeExpr, ty: Ty) -> Typed {
        let of = self.written_as(te, ty, false);
        self.everywhere(te.span, |s| s.is_well_formed(of));
        of
    }

    /// The type is one that the source writes, or that of a variable. The parts of a variable can
    /// get their values one by one.
    pub(in super::super) fn is_well_formed(&mut self, of: Typed) {
        if self.is_on {
            let (ty, lives) = (of.ty, self.lives_of(of.lives).to_vec());
            let live = super::lives::Live { ty, lives };
            self.demand_well_formed(&live);
            self.demand_bounds_in(&live);
        }
    }

    /// Demands the bounds of the structs, enums, and unions in the type, and the traits whose
    /// associated types it names.
    pub(super) fn demand_bounds_in(&mut self, live: &super::lives::Live) {
        if live.lives.is_empty() && !self.cx.sema.names_bounds(live.ty) || !self.has_bounds(live.ty)
        {
            return;
        }
        self.demand_own_bounds(live);
        for part in self.parts_of(live) {
            self.demand_bounds_in(&part);
        }
    }

    fn demand_own_bounds(&mut self, live: &super::lives::Live) {
        if let TyKind::Adt(id, args) = self.cx.kind(live.ty) {
            let of = self.cx.sema.adt_lifetimes(id);
            // Whoever has a value of a type in a binder has it for lifetimes that meet the bounds.
            if let Some(of) = self.ok(of)
                && self.is_closed(live)
            {
                let given = self.given_to_adt(id, &args, &live.lives);
                self.demand_all((&of.demands.preds, &[]), &args, &given);
                self.demand_relied_of_drop(id, live, &args);
            }
            return;
        }
        let Some((pred, count)) = self.trait_of_projection(live.ty) else {
            return;
        };
        let lives = live.lives[..count].to_vec();
        self.prove(&Known { pred, lives });
        if let TyKind::Proj(tid, name, args) = self.cx.kind(live.ty) {
            let given = self.given_to_projection(tid, &args, &live.lives);
            for of in [None, Some(name)] {
                let clauses = self.cx.sema.trait_clauses(tid, of);
                if let Some(clauses) = self.ok(clauses) {
                    self.demand_all((clauses.own().0, &[]), &args, &given);
                }
            }
        }
    }

    /// The bound that the type relies on if it is an associated type, and the number of the
    /// positions of the bound, which come first in the type.
    fn trait_of_projection(&mut self, ty: Ty) -> Option<(Pred, usize)> {
        let kind = self.cx.kind(ty);
        let pred = self.cx.bound_of_projection(&kind)?;
        let shape = self.cx.sema.shape_of_pred(&pred);
        let count = self.ok(shape)?.positions.len();
        Some((pred, count))
    }

    /// Whether one of these bounds depends on lifetimes.
    pub(super) fn has_bounds(&mut self, ty: Ty) -> bool {
        if let Some(known) = self.bounded.get(&ty) {
            return *known;
        }
        let depends = |s: &mut Self, pred: &Pred| !s.is_trivial(pred) && !s.is_free(pred);
        let mut found = false;
        if let TyKind::Adt(id, args) = self.cx.kind(ty) {
            let of = self.cx.sema.adt_lifetimes(id);
            if let Some(of) = self.ok(of) {
                found = of.demands.preds.iter().any(|p| {
                    let pred = p.pred.subst(&mut self.cx.sema.tys, &args);
                    depends(self, &pred)
                });
            }
            found = found || self.have_more(&args) && self.cx.sema.destructor_of(id).is_some();
        } else if let Some((pred, _)) = self.trait_of_projection(ty) {
            found = depends(self, &pred);
            if let TyKind::Proj(tid, name, args) = self.cx.kind(ty) {
                for of in [None, Some(name)] {
                    let clauses = self.cx.sema.trait_clauses(tid, of);
                    let clauses = self.ok(clauses);
                    let own = clauses.iter().flat_map(|c| c.own().0);
                    found |= own.into_iter().any(|p| {
                        let pred = p.pred.subst(&mut self.cx.sema.tys, &args);
                        depends(self, &pred)
                    });
                }
            }
        }
        let mut parts = Vec::new();
        super::super::infer::parts(&self.cx.kind(ty), &mut |t| parts.push(t));
        let found = found || parts.into_iter().any(|t| self.has_bounds(t));
        // While other bounds are looked at, that none depends on lifetimes can rest on them.
        if found || self.open_bounds.is_empty() {
            self.bounded.insert(ty, found);
        }
        found
    }

    /// The same without that demand. With `in_expr`, the type begins a path in an expression.
    pub(in super::super) fn written_as(&mut self, te: &TypeExpr, ty: Ty, in_expr: bool) -> Typed {
        if self.count_if_on(ty) == 0 && !(self.is_on && names_associated(te)) {
            return ty.into();
        }
        let scope = Rc::clone(&self.scope);
        let of = self.declared.clone();
        let found = self
            .cx
            .written_lifetimes(&scope, of.as_deref(), te, in_expr);
        let Some((written, errors)) = self.ok(found) else {
            return self.fresh(ty);
        };
        self.errors.extend(errors);
        let shape = self.shape(written.ty);
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let lives = self.filled(&shape, &written.lts, &args, &given);
        let ty_written = written.ty;
        let live = super::lives::Live {
            ty: ty_written,
            lives,
        };
        if self.cx.sema.tys.has(ty_written, HAS_PROJ) {
            self.everywhere(te.span, |s| s.demand_bounds_in(&live));
        }
        self.seen_as(&live, ty)
    }

    /// The lifetime that the source writes as `l`.
    fn written_lifetime(&mut self, l: &Lifetime) -> Life {
        let of = self.declared.clone();
        let (lt, errors) = self.cx.written_lifetime(of.as_deref(), l);
        self.errors.extend(errors);
        let own = self.own.clone();
        self.lives.of_parameter(lt, &own.lifetimes)
    }

    /// The value that the path `e` names, which is no place.
    pub(in super::super) fn named(&mut self, e: &Expr, ty: Ty) -> Typed {
        if !self.is_on || self.count_if_on(ty) == 0 && !self.has_written(e) {
            return ty.into();
        }
        let out = self.out;
        match out.values.get(&expr_key(e)) {
            Some(Value::Const(def, args)) => {
                let of = self.cx.sema.def_lifetimes(*def);
                let Some(of) = self.ok(of) else {
                    return self.fresh(ty);
                };
                let given = self.open_given(of.params.len(), args);
                self.relate_path(e, *def, args, &given);
                self.demand(&of.demands, args, &given);
                self.demand_relied(*def, args, &given);
                let live = self.instance(&of.output, args, &given);
                self.seen_as(&live, ty)
            }
            Some(Value::ConstParam(_)) => self.constant(ty),
            Some(Value::Fn(def, args)) => {
                let of = self.fresh(ty);
                let lives = self.lives_of(of.lives).to_vec();
                if let Some(given) = self.given_to_function(*def, args, &lives) {
                    self.relate_path(e, *def, args, &given);
                }
                of
            }
            Some(Value::Unit(..)) => {
                let of = self.fresh(ty);
                if let ExprKind::Path { segs, args } = &e.kind {
                    let (path, args) = (&segs[..], args.adt_args());
                    let owner = Owner {
                        path,
                        args,
                        span: e.span,
                    };
                    self.relate_adt(owner, Named::Ctor, of);
                }
                self.is_well_formed(of);
                of
            }
            _ => self.fresh(ty),
        }
    }

    /// The same for a path whose value is not called there. If it is a function, its type relies
    /// on the bounds of the function, as a call does. Arguments that are written have to meet
    /// these also where nothing leads.
    pub(in super::super) fn mentioned(&mut self, e: &Expr, ty: Ty) -> Typed {
        let named = self.named(e, ty);
        let out = self.out;
        let Some(Value::Fn(def, args)) = out.values.get(&expr_key(e)).filter(|_| self.is_on) else {
            return named;
        };
        let of = self.cx.sema.def_lifetimes(*def);
        let Some(of) = self.ok(of) else {
            return named;
        };
        if of.demands.is_empty() && !self.have_more(args) {
            return named;
        }
        let lives = self.lives_of(named.lives).to_vec();
        if let Some(given) = self.given_to_function(*def, args, &lives) {
            let demand = |s: &mut Self| {
                s.demand(&of.demands, args, &given);
                s.demand_relied(*def, args, &given);
            };
            match self.has_written(e) {
                true => self.everywhere(e.span, demand),
                false => demand(self),
            }
        }
        named
    }

    /// Whether the path writes arguments, or begins with a type that has them.
    fn has_written(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Path { segs, args } => {
                !args.is_empty() || segs.len() > 1 || segs[0] == "Self"
            }
            _ => true,
        }
    }

    /// Runs `f`, whose demands are about types and not about the values that arrive somewhere.
    pub(super) fn everywhere(&mut self, span: Span, f: impl FnOnce(&mut Self)) {
        let cause = Cause {
            why: Why::Written,
            ..Cause::always(span)
        };
        let outer = core::mem::replace(&mut self.lives.cause, cause);
        f(self);
        self.lives.cause = outer;
    }

    /// Relates the arguments `given` of the function or constant `def` with those that the path
    /// `e` writes for it.
    fn relate_path(&mut self, e: &Expr, def: DefId, args: &Args, given: &Given) {
        self.everywhere(e.span, |s| s.relate_named(e, def, args, given));
    }

    fn relate_named(&mut self, e: &Expr, def: DefId, args: &Args, given: &Given) {
        let kind = self.cx.sema.def(def);
        match &e.kind {
            ExprKind::Path {
                segs,
                args: written,
            } => {
                let (span, own) = (e.span, written.ty_args());
                if let Def::Ctor(adt, _) = kind {
                    let of = self.adt_of(adt, args, given);
                    let (path, args) = (&segs[..], written.adt_args());
                    let owner = Owner { path, args, span };
                    return self.relate_adt(owner, Named::Ctor, of);
                }
                let owner = Owner {
                    path: &segs[..segs.len() - 1],
                    args: written.parent_ty_args(),
                    span,
                };
                match (kind, self.names(owner)) {
                    (Def::Trait(..), Some(TypeName::Trait(id))) => {
                        self.relate_trait(id, args, given, owner.args);
                    }
                    (Def::Inherent(..) | Def::ImplItem(..) | Def::Trait(..), _)
                        if self.has_lifetimes(owner) =>
                    {
                        self.relate_self(kind, args, given, (&owner.as_type(), true));
                    }
                    _ => {}
                }
                self.relate_own((def, args), given, own, true);
            }
            ExprKind::QualifiedPath(q) => self.relate_qualified(q, def, args, given),
            _ => {}
        }
    }

    fn relate_qualified(&mut self, q: &QualifiedPathExpr, def: DefId, args: &Args, given: &Given) {
        let kind = self.cx.sema.def(def);
        // The type itself can be a path in the expression, `<T as Trait>::Name::f`.
        let in_expr = q.trait_path.is_none();
        self.relate_self(kind, args, given, (&q.self_ty, in_expr));
        if let (Def::Trait(id, _), Some(_)) = (kind, &q.trait_path) {
            self.relate_trait(id, args, given, &q.trait_args);
        }
        self.relate_own((def, args), given, &q.ty_args, true);
    }

    /// The pattern `pat` names the constant `def`.
    pub(in super::super) fn constant_in(&mut self, pat: &Pat, (def, args): (DefId, &Args)) {
        let of = self.cx.sema.def_lifetimes(def);
        let Some(of) = self.ok(of) else {
            return;
        };
        let given = self.open_given(of.params.len(), args);
        if let PatKind::QualifiedPath(q) = &pat.kind {
            self.everywhere(pat.span, |s| s.relate_qualified(q, def, args, &given));
        }
        self.demand(&of.demands, args, &given);
    }

    /// The type `adt` with the arguments of its constructor.
    fn adt_of(&mut self, adt: AdtId, args: &Args, given: &Given) -> Typed {
        let ty = self.cx.sema.tys.adt(adt, args.to_vec());
        let lives: Vec<Life> = given.all().collect();
        self.typed(&super::lives::Live { ty, lives })
    }

    /// The item that the path of `owner` names, unless it begins with a type.
    fn names(&mut self, owner: Owner<'_>) -> Option<TypeName> {
        let first = owner.path.first()?;
        let symbol = self.cx.sema.tys.symbol(first);
        let is_param = self.scope.find_param(symbol).is_some();
        if first == "Self" || is_param {
            return None;
        }
        let mod_id = self.scope.mod_id;
        let found = self
            .cx
            .sema
            .meaning::<TypeName>(owner.path, mod_id, owner.span);
        found.ok().flatten()
    }

    /// Whether the path names a type, and not the module of an item.
    fn is_type(&mut self, owner: Owner<'_>) -> bool {
        match owner.path.first() {
            Some(first) if first == "Self" => true,
            _ => matches!(
                self.names(owner),
                Some(TypeName::Adt(_) | TypeName::Alias(_))
            ),
        }
    }

    /// Whether the path of the type tells something about lifetimes.
    fn has_lifetimes(&mut self, owner: Owner<'_>) -> bool {
        match owner.path.first() {
            None => false,
            Some(first) if first == "Self" => true,
            _ => !owner.args.is_absent() || matches!(self.names(owner), Some(TypeName::Alias(_))),
        }
    }

    /// The path of `owner` is that of the struct type `of`, or of a variant of the enum type.
    pub(in super::super) fn relate_adt(&mut self, owner: Owner<'_>, named: Named, of: Typed) {
        self.everywhere(owner.span, |s| {
            if let Some(written) = s.written_adt(owner, named, of.ty) {
                s.is_well_formed(written);
                s.equal_types(of, written);
            }
        });
    }

    /// The type that a pattern with the path of `owner` gives to what it matches, which has the
    /// type `of`. A pattern that `binds_mut` does not match another type.
    pub(in super::super) fn matched_as(
        &mut self,
        owner: Owner<'_>,
        named: Named,
        (of, binds_mut): (Typed, bool),
    ) -> Typed {
        let mut written = None;
        self.everywhere(owner.span, |s| {
            written = s.written_adt(owner, named, of.ty);
            written.into_iter().for_each(|w| s.is_well_formed(w));
        });
        let Some(written) = written.filter(|w| w.ty == of.ty) else {
            return of;
        };
        let from = self.lives_of(of.lives).to_vec();
        let to = self.lives_of(written.lives).to_vec();
        match binds_mut {
            true => self.equate(of.ty, &from, &to),
            false => self.flow(of.ty, &from, &to),
        }
        written
    }

    /// The type that the path of `owner` writes for a value of the type `ty`, if it says anything
    /// about lifetimes.
    fn written_adt(&mut self, owner: Owner<'_>, named: Named, ty: Ty) -> Option<Typed> {
        let TyKind::Adt(id, args) = self.cx.kind(ty) else {
            return None;
        };
        if !self.is_on {
            return None;
        }
        let has_param = self.cx.sema.tys.has(ty, HAS_PARAM);
        if !has_param && self.count(ty) == 0 && !owner.names_associated() {
            return None;
        }
        let info = self.cx.sema.adt_info(id);
        let info = self.ok(info)?;
        let is_enum = info.kind == AdtKind::Enum;
        let count = owner.path.len() - usize::from(is_enum);
        let owner = Owner {
            path: &owner.path[..count],
            ..owner
        };
        let has_type = match named {
            // A variant can be imported from its enum.
            _ if is_enum => self.is_type(owner),
            Named::Ctor => owner.path[0] == "Self",
            Named::Type => true,
        };
        if has_type {
            let has_lifetimes = self.has_lifetimes(owner);
            return has_lifetimes.then(|| self.written_as(&owner.as_type(), ty, true));
        }
        if owner.args.is_absent() {
            return None;
        }
        let written = self.fresh(ty);
        let lives = self.lives_of(written.lives).to_vec();
        let given = self.given_to_adt(id, &args, &lives);
        self.relate_lifetimes(given.lifetimes.iter().copied(), owner.args);
        self.relate_types(&args, &given.args, owner.args);
        Some(written)
    }

    /// The item belongs to the type `te`: to an impl for it, or to a trait that it has.
    fn relate_self(
        &mut self,
        kind: Def,
        args: &Args,
        given: &Given,
        (te, in_expr): (&TypeExpr, bool),
    ) {
        let own = match kind {
            Def::Inherent(i, _) => Some(ImplId::Inherent(i)),
            Def::ImplItem(i, _) => Some(ImplId::Trait(i)),
            Def::Ctor(adt, _) => {
                let of = self.adt_of(adt, args, given);
                let written = self.written_as(te, of.ty, in_expr);
                return self.equal_types(of, written);
            }
            _ => None,
        };
        let of = match own {
            Some(id) => {
                let of = self.cx.sema.impl_lifetimes(id);
                let Some(of) = self.ok(of) else {
                    return;
                };
                let live = self.instance(&of.self_ty, args, given);
                self.typed(&live)
            }
            None => {
                let Some(ty) = args.first().and_then(Arg::ty) else {
                    return;
                };
                let lives = self.keep(&given.args[0]);
                Typed { ty, lives }
            }
        };
        let written = self.written_as(te, of.ty, in_expr);
        self.is_well_formed(written);
        self.equal_types(of, written);
    }

    fn equal_types(&mut self, a: Typed, b: Typed) {
        if a.ty == b.ty {
            let (x, y) = (
                self.lives_of(a.lives).to_vec(),
                self.lives_of(b.lives).to_vec(),
            );
            self.equate(a.ty, &x, &y);
        }
    }

    /// `written` are the arguments of the trait whose item is named.
    fn relate_trait(&mut self, id: TraitId, args: &Args, given: &Given, written: &GenericArgs) {
        let decl = &self.cx.sema.traits[id.0 as usize].decl;
        let own = decl.generics.lifetimes.len();
        self.relate_lifetimes(given.lifetimes[..own].iter().copied(), written);
        self.relate_types(&args[1..], &given.args[1..], written);
    }

    /// `written` are the arguments of the function itself, which is a value or which a method
    /// call names.
    pub(super) fn relate_own(
        &mut self,
        (def, args): (DefId, &Args),
        given: &Given,
        written: &GenericArgs,
        is_value: bool,
    ) {
        if written.is_absent() {
            return;
        }
        let (of, info) = (self.cx.sema.def_lifetimes(def), self.cx.sema.def_info(def));
        let (Some(of), Some(info)) = (self.ok(of), self.ok(info)) else {
            return;
        };
        let own = of.parent..of.params.len();
        let early: Vec<usize> = own.clone().filter(|&i| !of.is_late[i]).collect();
        match written.lifetimes() {
            [first, ..] if early.len() < own.len() => {
                // They have no effect, but names have to be declared.
                written.lifetimes().iter().for_each(|l| {
                    self.written_lifetime(l);
                });
                if is_value && written.lifetimes().len() != early.len() {
                    let message = "cannot specify lifetime arguments explicitly if late bound \
                                   lifetime parameters are present";
                    let error = RustError::new(Phase::Sema, first.span, message);
                    self.errors.push(error);
                }
            }
            // The type check has counted the other arguments.
            [first, ..] if written.lifetimes().len() != early.len() => {
                let kind = self.cx.sema.kind_of_fn(def);
                let of = Generic { kind, name: "" };
                let given = written.lifetimes().len();
                let message = of.wrong_number("lifetime", "", early.len(), given);
                let at = self.cx.sema.sources.name_of_args(first.span);
                self.errors.push(RustError::new(Phase::Sema, at, message));
            }
            _ => {
                let early = early.iter().map(|&i| given.lifetimes[i]);
                let early: Vec<Life> = early.collect();
                self.relate_lifetimes(early.into_iter(), written);
            }
        }
        let first = info.generics.parent;
        self.relate_types(&args[first..], &given.args[first..], written);
    }

    fn relate_lifetimes(&mut self, of: impl Iterator<Item = Life>, written: &GenericArgs) {
        for (life, l) in of.zip(written.lifetimes()) {
            let written = self.written_lifetime(l);
            self.lives.equal(life, written);
        }
    }

    fn relate_types(&mut self, args: &[Arg], lives: &[Vec<Life>], written: &GenericArgs) {
        for ((arg, own), written) in args.iter().zip(lives).zip(written.iter()) {
            if let (Arg::Ty(ty), GenericArg::Type(te)) = (*arg, written) {
                let written = self.written_as(te, ty, false);
                self.is_well_formed(written);
                let written = self.lives_of(written.lives).to_vec();
                self.equate(ty, own, &written);
            }
        }
    }
}

/// Whether the type names an associated type. One without lifetimes can be one of a trait with
/// lifetimes.
fn names_associated(te: &TypeExpr) -> bool {
    te.any(&mut |p| matches!(p, TypePart::Type(t) if t.is_qualified_with_trait()))
}

impl Owner<'_> {
    fn names_associated(&self) -> bool {
        let mut args = self.args.iter();
        args.any(|a| matches!(a, GenericArg::Type(te) if names_associated(te)))
    }

    fn as_type(&self) -> TypeExpr {
        let kind = TypeExprKind::Path {
            segs: self.path.to_vec(),
            args: self.args.clone(),
        };
        TypeExpr {
            kind,
            span: self.span,
        }
    }
}
