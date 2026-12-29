//! The impls that a type can have of `Drop` and `Copy`. The destructor of a type runs for each of
//! its values, so its impl is one for all of them; and what has a destructor is not `Copy`.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::GenericTypeKind;
use super::declared::{ImplId, ImplLifetimes};
use super::defs::{Head, Res};
use super::lifetimes::{Longer, Lt, LtPred, LtTy, Outlives};
use super::select::{Cx, Holds};
use super::ty::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// What an impl of `Drop` demands and its type does not say.
pub(super) enum Extra<'d> {
    Bound(&'d LtPred),
    Outlives(&'d Outlives),
}

impl Extra<'_> {
    pub fn span(&self) -> Span {
        match self {
            Extra::Bound(p) => p.span,
            Extra::Outlives(o) => o.span,
        }
    }
}

impl Sema {
    /// The errors of the trait impl `i` if it is one of `Drop` or `Copy`, or a derived one of
    /// `Eq`.
    pub(super) fn check_impl_of_language(&mut self, i: usize) -> Vec<RustError> {
        let find = |s: &mut Self| -> Res<Vec<RustError>> {
            let (lang, of) = (s.lang(), s.trait_impls[i].trait_id);
            if s.trait_impls[i].block.is_derived && of == s.core_trait_id("cmp", "Eq") {
                return s.check_derived_eq(i);
            }
            if s.trait_impls[i].block.is_negative || of.is_none() {
                return Ok(Vec::new());
            }
            match of {
                _ if of == lang.drop => s.check_drop(i),
                _ if of == lang.copy => s.check_copy(i),
                _ => Ok(Vec::new()),
            }
        };
        // Whatever keeps the types from being known is reported elsewhere.
        find(self).unwrap_or_default()
    }

    fn check_drop(&mut self, i: usize) -> Res<Vec<RustError>> {
        let info = self.trait_impl(i)?;
        let target = self.trait_impls[i].block.target.span;
        let error = |span: Span, message: String| {
            Ok(alloc::vec![RustError::new(Phase::Sema, span, message)])
        };
        let TyKind::Adt(id, args) = self.tys.kind(info.self_ty).clone() else {
            let message = "the `Drop` trait may only be implemented for local structs, enums, and \
                           unions";
            return error(target, message.into());
        };
        let of = self.impl_lifetimes(ImplId::Trait(i))?;
        if !self.is_for_all(&args, &of)? {
            return error(target, "`Drop` impls cannot be specialized".into());
        }
        let env = self.adt_preds(id)?;
        let env: Vec<Pred> = env.iter().map(|p| p.subst(&mut self.tys, &args)).collect();
        let kind = self.adt_info(id)?.kind.noun();
        let told = self.told_params(&of.demands.preds, &args)?;
        let mut own = info.generics.identity(&mut self.tys);
        for (i, t) in &told {
            own[*i as usize] = Arg::Ty(self.tys.subst(t.ty, &own));
        }
        let message = |what: &str| {
            format!("`Drop` impl requires `{what}` but the {kind} it is implemented for does not")
        };
        let (mut errors, mut rest) = (Vec::new(), Vec::new());
        for p in &of.demands.preds {
            let mut cx = Cx::new(self, &env);
            let text = message(&cx.show_pred(&p.pred));
            let pred = p.pred.subst(&mut cx.sema.tys, &own);
            match cx.holds(&pred, 0) {
                Holds::No => errors.push(RustError::new(Phase::Sema, p.span, text)),
                _ => rest.push((Extra::Bound(p), text)),
            }
        }
        for o in &of.demands.outlives {
            let name = |lt: &Lt| of.name_of(*lt, &self.tys);
            let longer = match &o.longer {
                Longer::Lifetime(l) => name(l),
                Longer::Type(t) => self.show_ty(t.ty),
            };
            let text = message(&format!("{longer}: {}", name(&o.shorter)));
            rest.push((Extra::Outlives(o), text));
        }
        errors.extend(self.lifetimes_beyond((id, &args, &env), (i, &told), &rest)?);
        Ok(errors)
    }

    /// The parameters of an impl with the bounds `preds` that are not among the arguments `args`
    /// of its type, with the associated types that tell them. Each comes after those that its
    /// type has.
    fn told_params(&mut self, preds: &[LtPred], args: &Args) -> Res<Vec<(u32, LtTy)>> {
        let mut known = Vec::new();
        for arg in args.iter() {
            match arg {
                Arg::Ty(t) => self.tys.params_of(*t, &mut known),
                Arg::Const(Const::Param(i, _)) => known.push(*i),
                Arg::Const(_) => {}
            }
        }
        let mut told = Vec::new();
        loop {
            let next = preds.iter().find_map(|p| {
                let Pred::Proj(ty, value) = p.pred else {
                    return None;
                };
                let &TyKind::Param(i, _) = self.tys.kind(value) else {
                    return None;
                };
                let mut needed = Vec::new();
                self.tys.params_of(ty, &mut needed);
                let is_next = !known.contains(&i) && needed.iter().all(|n| known.contains(n));
                is_next.then_some((i, ty, &p.lts))
            });
            let Some((i, ty, lts)) = next else {
                return Ok(told);
            };
            known.push(i);
            let lts = lts[..self.places(ty)?.positions.len()].into();
            told.push((i, LtTy { ty, lts }));
        }
    }

    /// Whether the arguments of the type are different parameters of the impl.
    fn is_for_all(&mut self, args: &Args, of: &ImplLifetimes) -> Res<bool> {
        let all: Vec<u32> = args
            .iter()
            .filter_map(|a| match a {
                Arg::Ty(t) => match self.tys.kind(*t) {
                    TyKind::Param(p, _) => Some(*p),
                    _ => None,
                },
                Arg::Const(Const::Param(p, _)) => Some(*p),
                Arg::Const(_) => None,
            })
            .collect();
        let own = self.places(of.self_ty.ty)?.positions.len();
        let lts = of.self_ty.lts[..own].iter();
        let lifetimes: Vec<Lt> = lts.copied().collect();
        let differ = |i: usize| !all[..i].contains(&all[i]);
        let is_other = |i: usize| {
            matches!(lifetimes[i], Lt::Param(_)) && !lifetimes[..i].contains(&lifetimes[i])
        };
        Ok(all.len() == args.len()
            && (0..all.len()).all(differ)
            && (0..lifetimes.len()).all(is_other))
    }

    /// Each field of a type that derives `Eq` has the trait.
    fn check_derived_eq(&mut self, i: usize) -> Res<Vec<RustError>> {
        let info = self.trait_impl(i)?;
        let TyKind::Adt(id, args) = self.tys.kind(info.self_ty).clone() else {
            return Ok(Vec::new());
        };
        let Some(trait_id) = self.trait_impls[i].trait_id else {
            return Ok(Vec::new());
        };
        let (own, decl) = (self.adt_info(id)?, self.adt_decl(id)?);
        let mut errors = Vec::new();
        for (v, declared) in own.variants.iter().zip(decl.variants()) {
            for (f, written) in v.fields.iter().zip(&declared.fields) {
                let ty = self.tys.subst(f.ty, &args);
                let mut cx = Cx::new(self, &info.preds);
                cx.span = written.ty.span;
                let args: Args = Rc::new([Arg::Ty(ty)]);
                let goal = cx.normalize_goal(&Pred::Trait(TraitRef { trait_id, args }));
                cx.require(goal, 0);
                errors.extend(cx.solve().err());
            }
        }
        Ok(errors)
    }

    fn check_copy(&mut self, i: usize) -> Res<Vec<RustError>> {
        let (info, lang) = (self.trait_impl(i)?, self.lang());
        let block = Rc::clone(&self.trait_impls[i].block);
        let TyKind::Adt(id, args) = self.tys.kind(info.self_ty).clone() else {
            return Ok(Vec::new());
        };
        // An impl of `derive` has only the place of the attribute.
        let span = match (block.span == Span::DUMMY, &self.adt_decl(id)?.kind) {
            (true, GenericTypeKind::Adt { name_span, .. }) => *name_span,
            (true, _) => block.trait_span,
            (false, _) => block.target.span,
        };
        let error = |message: &str| {
            let error = RustError::new(Phase::Sema, span, String::from(message));
            Ok(alloc::vec![error])
        };
        if let Some(drop) = lang.drop
            && !self.impls_for(drop, Some(Head::Adt(id)), false).is_empty()
        {
            return error(
                "the trait `Copy` cannot be implemented for this type; the type has a destructor",
            );
        }
        let Some(trait_id) = lang.copy else {
            return Ok(Vec::new());
        };
        let variants = self.adt_info(id)?;
        let fields = variants.variants.iter().flat_map(|v| &v.fields);
        let fields: Vec<Ty> = fields.map(|f| f.ty).collect();
        let places = match &self.adt_decl(id)?.kind {
            GenericTypeKind::Adt { body, .. } => body.types(),
            GenericTypeKind::Alias { .. } | GenericTypeKind::Foreign => Vec::new(),
        };
        let places = places.into_iter().map(Some).chain(core::iter::repeat(None));
        for (ty, place) in fields.into_iter().zip(places) {
            let ty = self.tys.subst(ty, &args);
            let mut cx = Cx::new(self, &info.preds);
            let ty = cx.normalize(ty);
            let args: Args = Rc::new([Arg::Ty(ty)]);
            let goal = Pred::Trait(TraitRef { trait_id, args });
            if cx.holds(&goal, 0) == Holds::No {
                let of = cx.show(ty);
                let mut errors = error("the trait `Copy` cannot be implemented for this type")?;
                let note = format!("this field has the type `{of}`, which is not `Copy`");
                errors = errors
                    .into_iter()
                    .map(|e| e.with_note(place.unwrap_or_default(), note.clone()))
                    .collect();
                return Ok(errors);
            }
        }
        self.copies_beyond((id, &args), i, span)
    }
}
