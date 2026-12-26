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
use super::super::ty::*;
use super::Borrows;
use super::bounds::Given;
use super::lives::Life;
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

impl Borrows<'_, '_> {
    /// The type that the source writes as `te`, which is `ty` without lifetimes. The check finds
    /// the lifetimes that it leaves out.
    pub(in super::super) fn written(&mut self, te: &TypeExpr, ty: Ty) -> Typed {
        if self.count_if_on(ty) == 0 {
            return ty.into();
        }
        let scope = Rc::clone(&self.scope);
        let of = self.declared.clone();
        let found = self.cx.written_lifetimes(&scope, of.as_deref(), te);
        let Some((written, errors)) = self.ok(found) else {
            return self.fresh(ty);
        };
        self.errors.extend(errors);
        let shape = self.shape(written.ty);
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let lives = self.filled(&shape, &written.lts, &args, &given);
        self.seen_as(
            &super::lives::Live {
                ty: written.ty,
                lives,
            },
            ty,
        )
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
                    self.relate_adt(owner, of, false);
                }
                of
            }
            _ => self.fresh(ty),
        }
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

    /// Relates the arguments `given` of the function or constant `def` with those that the path
    /// `e` writes for it.
    fn relate_path(&mut self, e: &Expr, def: DefId, args: &Args, given: &Given) {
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
                    return self.relate_adt(Owner { path, args, span }, of, false);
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
                        self.relate_self(kind, args, given, &owner.as_type());
                    }
                    _ => {}
                }
                self.relate_own((def, args), given, own, true);
            }
            ExprKind::QualifiedPath(q) => {
                self.relate_self(kind, args, given, &q.self_ty);
                if let (Def::Trait(id, _), Some(_)) = (kind, &q.trait_path) {
                    self.relate_trait(id, args, given, &q.trait_args);
                }
                self.relate_own((def, args), given, &q.ty_args, true);
            }
            _ => {}
        }
    }

    /// The type `adt` with the arguments of its constructor.
    fn adt_of(&mut self, adt: AdtId, args: &Args, given: &Given) -> Typed {
        let ty = self.cx.sema.tys.adt(adt, args.to_vec());
        let args = given.args.iter().flatten();
        let lives: Vec<Life> = given.lifetimes.iter().chain(args).copied().collect();
        self.typed(&super::lives::Live { ty, lives })
    }

    /// The item that the path of `owner` names, unless it begins with a type.
    fn names(&mut self, owner: Owner<'_>) -> Option<TypeName> {
        let first = owner.path.first()?;
        let symbol = self.cx.sema.tys.symbol(first);
        let is_param = self.scope.generics.params.iter().any(|p| p.name == symbol);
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

    /// Whether the path of the type tells something about lifetimes.
    fn has_lifetimes(&mut self, owner: Owner<'_>) -> bool {
        if !owner.args.is_absent() || owner.path.first().is_some_and(|s| s == "Self") {
            return !owner.path.is_empty();
        }
        matches!(self.names(owner), Some(TypeName::Alias(_)))
    }

    /// The path of `owner` is that of the struct type `of`, or of a variant of the enum type.
    /// With `is_pattern`, a value of the type `of` is matched with one of the written type.
    pub(in super::super) fn relate_adt(&mut self, owner: Owner<'_>, of: Typed, is_pattern: bool) {
        let TyKind::Adt(id, args) = self.cx.kind(of.ty) else {
            return;
        };
        if !self.is_on || of.lives.is_empty() {
            return;
        }
        let info = self.cx.sema.adt_info(id);
        let Some(info) = self.ok(info) else {
            return;
        };
        let count = owner.path.len() - usize::from(info.kind == AdtKind::Enum);
        let owner = Owner {
            path: &owner.path[..count],
            ..owner
        };
        if owner.path.is_empty() {
            // The variant is imported. Its arguments are those of the enum.
            let lives = self.lives_of(of.lives).to_vec();
            let given = self.given_to_adt(id, &args, &lives);
            let lifetimes = given.lifetimes.iter().copied();
            self.relate_lifetimes(lifetimes, owner.args);
            return self.relate_types(&args, &given.args, owner.args);
        }
        if self.has_lifetimes(owner) {
            let written = self.written(&owner.as_type(), of.ty);
            let from = self.lives_of(of.lives).to_vec();
            let to = self.lives_of(written.lives).to_vec();
            match is_pattern {
                true => self.flow(of.ty, &from, &to),
                false => self.equate(of.ty, &from, &to),
            }
        }
    }

    /// The item belongs to the type `te`: to an impl for it, or to a trait that it has.
    fn relate_self(&mut self, kind: Def, args: &Args, given: &Given, te: &TypeExpr) {
        let own = match kind {
            Def::Inherent(i, _) => Some(ImplId::Inherent(i)),
            Def::ImplItem(i, _) => Some(ImplId::Trait(i)),
            Def::Ctor(adt, _) => {
                let of = self.adt_of(adt, args, given);
                let written = self.written(te, of.ty);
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
        let written = self.written(te, of.ty);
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

    /// `written` are the arguments of the function itself.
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
                if is_value && written.lifetimes().len() != early.len() {
                    let message = "cannot specify lifetime arguments explicitly if late bound \
                                   lifetime parameters are present";
                    let error = RustError::new(Phase::Sema, first.span, message);
                    self.errors.push(error);
                }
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
                let written = self.written(te, ty);
                let written = self.lives_of(written.lives).to_vec();
                self.equate(ty, own, &written);
            }
        }
    }
}

impl Owner<'_> {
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
