//! The impls that a type can have of `Drop` and `Copy`. The destructor of a type runs for each of
//! its values, so its impl is one for all of them; and what has a destructor is not `Copy`.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::Sema;
use super::declared::{ImplId, ImplLifetimes};
use super::defs::{AdtKind, Head, Res};
use super::lifetimes::{Longer, Lt, LtPred, Outlives};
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
    /// The errors of the trait impl `i` if it is one of `Drop` or `Copy`.
    pub(super) fn check_impl_of_language(&mut self, i: usize) -> Vec<RustError> {
        let find = |s: &mut Self| -> Res<Vec<RustError>> {
            let (lang, of) = (s.lang(), s.trait_impls[i].trait_id);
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
        let kind = match self.adt_info(id)?.kind {
            AdtKind::Enum => "enum",
            AdtKind::Union => "union",
            AdtKind::Struct | AdtKind::Foreign => "struct",
        };
        let message = |what: &str| {
            format!("`Drop` impl requires `{what}` but the {kind} it is implemented for does not")
        };
        let (mut errors, mut rest) = (Vec::new(), Vec::new());
        for p in &of.demands.preds {
            let mut cx = Cx::new(self, &env);
            let text = message(&cx.show_pred(&p.pred));
            match cx.holds(&p.pred, 0) {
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
        errors.extend(self.lifetimes_beyond((id, &args, &env), i, &rest)?);
        Ok(errors)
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

    fn check_copy(&mut self, i: usize) -> Res<Vec<RustError>> {
        let (info, lang) = (self.trait_impl(i)?, self.lang());
        let block = Rc::clone(&self.trait_impls[i].block);
        let TyKind::Adt(id, args) = self.tys.kind(info.self_ty).clone() else {
            return Ok(Vec::new());
        };
        // An impl of `derive` has only the place of the attribute.
        let span = match block.span == Span::DUMMY {
            true => block.trait_span,
            false => block.target.span,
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
        for ty in fields {
            let ty = self.tys.subst(ty, &args);
            let mut cx = Cx::new(self, &info.preds);
            let ty = cx.normalize(ty);
            let args: Args = Rc::new([Arg::Ty(ty)]);
            let goal = Pred::Trait(TraitRef { trait_id, args });
            if cx.holds(&goal, 0) == Holds::No {
                return error("the trait `Copy` cannot be implemented for this type");
            }
        }
        self.copies_beyond((id, &args), i, span)
    }
}
