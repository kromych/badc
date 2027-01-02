//! Lookup of methods and associated items.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::scope::TypeName;
use super::super::scope::hints::nearest;
use super::super::{BlockOwner, Sema, TraitId};
use super::body::*;
use super::coerce::Derefs;
use super::defs::*;
use super::infer::VarKind;
use super::lower::Generic;
use super::select::Holds;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::{Edition, Origin, Span};
use crate::rust::unstable;

/// An associated item that a name can mean.
#[derive(Debug, Clone, PartialEq)]
enum Candidate {
    Impl(usize, u32),
    /// Declared by the trait of a bound of the type, or of an object.
    Bound(TraitRef, u32),
    Trait(TraitId, u32),
}

impl Candidate {
    fn def(&self) -> Def {
        match self {
            Self::Impl(idx, item) => Def::Inherent(*idx, *item),
            Self::Bound(tr, item) => Def::Trait(tr.trait_id, *item),
            Self::Trait(tid, item) => Def::Trait(*tid, *item),
        }
    }
}

/// A method, how the receiver reaches its first parameter, and the type of that.
pub(super) type Method = (Assoc, Adjust, Ty);

/// An item with the arguments of everything that encloses it, and its own.
#[derive(Debug, Clone)]
pub(super) struct Assoc {
    pub def: DefId,
    pub args: Vec<Arg>,
}

/// What the item is looked up for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// A call `x.name()`: the first parameter has the type.
    Method,
    /// A path `Type::name`.
    Path,
}

impl Sema {
    /// The function or constant `name` of the trait itself.
    pub(crate) fn trait_item(&self, tid: TraitId, name: &str) -> Option<u32> {
        let items = &self.traits[tid.0 as usize].decl.items;
        let is_it = |it: &TraitItem| match it {
            TraitItem::Fn(f) => f.name == name,
            TraitItem::Const { name: n, .. } => n == name,
            _ => false,
        };
        items.iter().position(is_it).map(|i| i as u32)
    }

    /// Whether the module or a block that encloses it declares or imports the trait, or the
    /// prelude has it, or the innermost impl around the block is one of the trait. `is_in_impl`
    /// tells that there is an impl in the block. A supertrait is not in scope by itself.
    fn is_trait_in_scope(&self, tid: TraitId, mut mod_id: usize, mut is_in_impl: bool) -> bool {
        let has = |m: usize| self.has_trait(m, tid);
        while !has(mod_id) {
            let m = &self.modules[mod_id];
            let Some(outer) = m.parent.filter(|_| m.is_transparent_scope) else {
                return self.prelude_of(mod_id).is_some_and(has);
            };
            if let BlockOwner::Method { of_trait, .. } = &m.owner {
                let path = of_trait.as_ref().filter(|_| !is_in_impl);
                if path.is_some_and(|path| self.resolve_trait_path(path, outer) == Some(tid)) {
                    return true;
                }
                is_in_impl = true;
            }
            mod_id = outer;
        }
        true
    }
}

/// The first parameter in the type that the bound is about.
pub(super) fn first_param(tys: &TyTable, p: &Pred) -> Option<u32> {
    let mut params = Vec::new();
    tys.params_of(p.self_ty(tys), &mut params);
    params.first().copied()
}

impl Checker<'_> {
    /// The candidates that belong to `ty` itself.
    fn inherent(&mut self, ty: Ty, name: &str, out: &mut Vec<Candidate>) {
        let ty = self.resolve(ty);
        let kind = self.kind(ty);
        let mut add = |c: Candidate| {
            if !out.contains(&c) {
                out.push(c);
            }
        };
        if matches!(kind, TyKind::Param(..) | TyKind::Dyn(_)) {
            for p in self.bounds_for(ty) {
                if let Pred::Trait(tr) = p
                    && let Some(i) = self.sema.trait_item(tr.trait_id, name)
                {
                    add(Candidate::Bound(tr, i));
                }
            }
        }
        let Some(head) = self.sema.head_of(ty) else {
            return;
        };
        let use_mod = self.mod_id();
        for (idx, item) in self.sema.inherent_items(head, name) {
            let tpl = &self.sema.generic_impls[idx];
            let vis = tpl.block.items[item as usize].vis;
            if self.sema.is_vis_accessible(vis, tpl.mod_id, use_mod) {
                add(Candidate::Impl(idx, item));
            }
        }
    }

    /// The candidates of the traits in scope.
    fn extension(&mut self, name: &str) -> Vec<Candidate> {
        self.sema.sync_trait_item_indices();
        let mod_id = self.mod_id();
        let own = self.scope.self_trait.as_ref().map(|t| t.trait_id);
        let is_in_impl = self.scope.self_ty.is_some() && !self.scope.self_is_param(&self.sema.tys);
        let traits = self.sema.traits_by_item.get(name).into_iter().flatten();
        traits
            .filter(|&&t| Some(t) == own || self.sema.is_trait_in_scope(t, mod_id, is_in_impl))
            .filter_map(|&t| Some(Candidate::Trait(t, self.sema.trait_item(t, name)?)))
            .collect()
    }

    /// Matches the candidate with `ty`: the type of the receiver, or the owner of the item.
    fn try_candidate(&mut self, c: &Candidate, ty: Ty, mode: Mode) -> Option<Assoc> {
        let of_params = |sig: &Sig| match mode {
            Mode::Method if !sig.has_self => None,
            _ => sig.params.first().copied(),
        };
        match c {
            Candidate::Impl(idx, item) => {
                let imp = self.sema.inherent_impl(*idx).ok()?;
                let def = self.sema.def_id(Def::Inherent(*idx, *item));
                let info = self.sema.def_info(def).ok()?;
                let of = match mode {
                    Mode::Path => imp.self_ty,
                    Mode::Method => of_params(&info.sig)?,
                };
                let args = self.fresh_args(&info.generics);
                let of = self.sema.tys.subst(of, &args);
                let of = self.normalize(of);
                if !self.unify(of, ty) || !self.sized_args(&imp.generics, &args) {
                    return None;
                }
                let preds = imp.preds.iter();
                let preds = preds.map(|p| p.subst(&mut self.sema.tys, &args));
                let preds: Vec<Pred> = preds.collect();
                if !self.probe(|s| s.can_all_hold(preds)) {
                    return None;
                }
                // The bounds of the function do not take part, but its result type has to exist.
                if mode == Mode::Method {
                    let ret = self.sema.tys.subst(info.sig.ret, &args);
                    let ret = self.normalize(ret);
                    if self.lacks_type(ret) {
                        return None;
                    }
                }
                Some(Assoc { def, args })
            }
            Candidate::Bound(tr, item) => {
                self.trait_candidate(tr.trait_id, *item, Some(tr), ty, mode)
            }
            Candidate::Trait(tid, _) if mode == Mode::Method && self.is_later_impl(*tid, ty) => {
                None
            }
            Candidate::Trait(tid, item) => self.trait_candidate(*tid, *item, None, ty, mode),
        }
    }

    /// Whether the method of the trait `tid` for `ty` came with a later edition: in the earlier
    /// ones `x.into_iter()` for an array or a boxed slice means that of the reference to it.
    fn is_later_impl(&self, tid: TraitId, ty: Ty) -> bool {
        if Some(tid) != self.lang.into_iterator {
            return false;
        }
        let first = match self.kind(ty) {
            TyKind::Array(..) => Edition::E2021,
            TyKind::Adt(AdtId::Generic(id), args) if Some(id) == self.lang.boxed => {
                match args[0].ty().map(|t| self.kind(t)) {
                    Some(TyKind::Slice(_)) => Edition::E2024,
                    _ => return false,
                }
            }
            _ => return false,
        };
        self.span.edition() < first
    }

    /// The feature that the crate must turn on to use the function here, and has not. It can use
    /// its own functions.
    fn missing_feature(&self, def: Def) -> Option<Rc<str>> {
        if self.span.allows_unstable() {
            return None;
        }
        let krate = self.krate.as_ref()?;
        let feature = self.sema.fn_decl(def)?.unstable.as_ref()?;
        let owner = self.sema.crate_of(self.sema.module_of_item(def)?);
        (!krate.can_use(feature, owner)).then(|| Rc::clone(feature))
    }

    /// Whether the code at this place can use the function. The macros of the library can use
    /// all that it has.
    pub(super) fn check_feature(&mut self, def: DefId) -> Res<()> {
        match self.missing_feature(self.sema.def(def)) {
            Some(feature) if self.sema.sources.origin(self.span) != Origin::Library => {
                self.err(unstable::use_of(&feature))
            }
            _ => Ok(()),
        }
    }

    /// A destructor runs where its value ends, and nothing else can call it.
    pub(super) fn check_destructor(&mut self, def: DefId) -> Res<()> {
        let of = match self.sema.def(def) {
            Def::Trait(trait_id, _) => Some(trait_id),
            Def::ImplItem(i, _) => self.sema.trait_impls[i].trait_id,
            _ => None,
        };
        match of.is_some() && of == self.lang.drop {
            true => self.err("explicit use of destructor method"),
            false => Ok(()),
        }
    }

    fn trait_candidate(
        &mut self,
        tid: TraitId,
        item: u32,
        bound: Option<&TraitRef>,
        ty: Ty,
        mode: Mode,
    ) -> Option<Assoc> {
        let own = self.sema.trait_info(tid).ok()?.generics.params.len();
        let def = self.sema.def_id(Def::Trait(tid, item));
        let info = self.sema.def_info(def).ok()?;
        let mut args = self.fresh_args(&info.generics);
        if let Some(b) = bound {
            args[..own].copy_from_slice(&b.args);
        }
        let of = match mode {
            Mode::Path => args[0].ty()?,
            Mode::Method => {
                if !info.sig.has_self {
                    return None;
                }
                let first = self.sema.tys.subst(info.sig.params[0], &args);
                self.normalize(first)
            }
        };
        if !self.unify(of, ty) {
            return None;
        }
        if bound.is_none() {
            let goal = Pred::Trait(TraitRef {
                trait_id: tid,
                args: args[..own].into(),
            });
            if self.holds(&goal, 0) == Holds::No {
                return None;
            }
        }
        Some(Assoc { def, args })
    }

    /// The one candidate that applies to `ty`.
    fn pick(&mut self, list: &[Candidate], ty: Ty, mode: Mode) -> Res<Option<Candidate>> {
        let mut found: Vec<&Candidate> = Vec::new();
        for c in list {
            if self.probe(|s| s.try_candidate(c, ty, mode).is_some()) {
                found.push(c);
            }
        }
        let trait_of = |c: &Candidate| match c {
            Candidate::Bound(t, i) => Some((t.trait_id, *i)),
            Candidate::Trait(t, i) => Some((*t, *i)),
            _ => None,
        };
        match found[..] {
            [] => Ok(None),
            [c] => Ok(Some(c.clone())),
            [first, ..] => match trait_of(first) {
                Some((t, i)) if found.iter().all(|c| trait_of(c) == Some((t, i))) => {
                    Ok(Some(Candidate::Trait(t, i)))
                }
                _ => {
                    let ty = self.show(ty);
                    self.err(alloc::format!("multiple applicable items in scope: `{ty}`"))
                }
            },
        }
    }

    /// The method that `x.name()` calls for an `x` of type `recv`. One that needs a feature is
    /// not in the way of others.
    pub(super) fn find_method(&mut self, recv: Ty, name: &str) -> Res<Option<Method>> {
        match self.method_among(recv, name, false)? {
            Some(found) => Ok(Some(found)),
            None => self.method_among(recv, name, true),
        }
    }

    fn method_among(&mut self, recv: Ty, name: &str, all: bool) -> Res<Option<Method>> {
        let recv = self.structural(recv)?;
        self.never_at_end(recv);
        // Methods are those of the bounds of an `impl Trait` type also where it is defined.
        let defined = self.keep_opaque();
        let found = self.method_of(recv, name, all);
        if let Some(defined) = defined {
            self.define(defined);
        }
        found
    }

    /// Gives the type `!` to a receiver that is the value of a diverging expression, or to what
    /// it points to.
    fn never_at_end(&mut self, recv: Ty) {
        if !self.sema.tys.has(recv, HAS_VAR) {
            return;
        }
        // The variables that the steps make are not such ones.
        let diverging = self.probe(|s| {
            let (mut steps, mut last) = (Derefs::new(recv), recv);
            while let Some((_, ty)) = steps.next(s) {
                last = ty;
            }
            let last = s.shallow(last);
            let kind = s.infer.var_kind(&s.sema.tys, last);
            (kind == Some(VarKind::Diverging)).then_some(last)
        });
        if let Some(last) = diverging {
            let never = self.sema.tys.never;
            self.unify(last, never);
        }
    }

    fn method_of(&mut self, recv: Ty, name: &str, all: bool) -> Res<Option<Method>> {
        // What the search requires of the dereferences after the one that has the method does
        // not count.
        let Some((c, adjust)) = self.probe(|s| s.search_method(recv, name, all))? else {
            return Ok(None);
        };
        let ty = self.adjusted(recv, &adjust);
        let found = self.try_candidate(&c, ty, Mode::Method);
        Ok(found.map(|found| (found, adjust, ty)))
    }

    /// The type of the receiver `recv` after `adjust`.
    fn adjusted(&mut self, recv: Ty, adjust: &Adjust) -> Ty {
        let mut steps = Derefs::new(recv);
        let mut ty = recv;
        while let Some((n, t)) = steps.next(self) {
            ty = t;
            if n == adjust.derefs {
                break;
            }
        }
        self.adjusted_place(ty, adjust)
    }

    /// The same for the place that the dereferences lead to, which has the type `ty`.
    fn adjusted_place(&mut self, mut ty: Ty, adjust: &Adjust) -> Ty {
        if adjust.unsize
            && let TyKind::Array(elem, _) = self.kind(ty)
        {
            ty = self.sema.tys.mk(TyKind::Slice(elem));
        }
        match adjust.autoref {
            Autoref::None => ty,
            Autoref::Ref(mutable) => self.sema.tys.reference(mutable, ty),
            Autoref::ConstPtr => match self.kind(ty) {
                TyKind::Ptr(_, t) => self.sema.tys.mk(TyKind::Ptr(false, t)),
                _ => ty,
            },
        }
    }

    /// The types to which a receiver of the type `recv` leads, whether an array is at the end,
    /// and the methods `name` that the types have themselves.
    fn receivers(&mut self, recv: Ty, name: &str) -> Res<(Vec<Ty>, bool, Vec<Candidate>)> {
        let mut derefs = Derefs::new(recv);
        let mut steps = Vec::new();
        while let Some((_, t)) = derefs.next(self) {
            steps.push(self.resolve(t));
        }
        let last = steps[steps.len() - 1];
        let last = self.known(last)?;
        // The target of a raw pointer decides about methods too. The edition 2015 only warns.
        if self.span.edition() > Edition::E2015 {
            let mut target = last;
            while let TyKind::Ptr(_, t) = self.kind(target) {
                target = self.known(t)?;
            }
        }
        let mut inherent = Vec::new();
        for &t in &steps {
            self.inherent(t, name, &mut inherent);
        }
        let array = match self.kind(last) {
            TyKind::Array(elem, _) => Some(elem),
            _ => None,
        };
        if let Some(elem) = array {
            let slice = self.sema.tys.mk(TyKind::Slice(elem));
            self.inherent(slice, name, &mut inherent);
        }
        Ok((steps, array.is_some(), inherent))
    }

    fn search_method(
        &mut self,
        recv: Ty,
        name: &str,
        all: bool,
    ) -> Res<Option<(Candidate, Adjust)>> {
        let extension = self.extension(name);
        self.search_among(recv, name, extension, all)
    }

    /// What could be meant by the method `name`, which `recv` does not have.
    pub(super) fn method_hint(&mut self, recv: Ty, name: &str) -> Option<(Span, String)> {
        let hint = |text: String| Some((Span::DUMMY, text));
        let of_path = self.probe(|s| {
            let (steps, _, inherent) = s.receivers(recv, name).ok()?;
            let mut steps = steps.into_iter();
            steps.find_map(|t| Some((t, s.pick(&inherent, t, Mode::Path).ok()??)))
        });
        if let Some((t, found)) = of_path
            && let Some(f) = self.sema.fn_decl(found.def()).filter(|f| !f.has_self())
        {
            let (span, of) = (f.name_span, self.show(t));
            let text = alloc::format!(
                "`{name}` has no `self` parameter and is called as `{of}::{name}(...)`"
            );
            return Some((span, text));
        }
        if let Some((of, inner)) = self.wrapped(recv)
            && matches!(
                self.probe(|s| s.search_method(inner, name, false)),
                Ok(Some(_))
            )
        {
            return hint(alloc::format!(
                "the value in the `{of}` has this method: `?`, `unwrap()`, or a pattern gets it"
            ));
        }
        self.sema.sync_trait_item_indices();
        let traits = self.sema.traits_by_item.get(name).cloned();
        let traits = traits.into_iter().flatten();
        let all = traits.filter_map(|t| Some(Candidate::Trait(t, self.sema.trait_item(t, name)?)));
        let all: Vec<Candidate> = all.collect();
        let found = self.probe(|s| s.search_among(recv, name, all, false));
        if let Ok(Some((Candidate::Trait(id, _), _))) = found {
            let of = self.sema.traits[id.0 as usize].decl.name.clone();
            let is_it = |to: TypeName| to == TypeName::Trait(id);
            let imports = self.sema.imports_of(&of, self.mod_id(), is_it);
            let (_, path) = imports.first()?;
            return hint(alloc::format!(
                "the trait `{of}`, which has the method, is not in scope: `use {path};`"
            ));
        }
        let all = self
            .sema
            .traits_by_item
            .keys()
            .chain(self.sema.defs.by_item.keys());
        let near = all.filter(|n| nearest(name, [String::from(*n)]).is_some());
        let mut near: Vec<String> = near.cloned().collect();
        near.retain(|n| matches!(self.probe(|s| s.search_method(recv, n, false)), Ok(Some(_))));
        let near = nearest(name, near)?;
        hint(alloc::format!(
            "there is a method with a similar name: `{near}`"
        ))
    }

    fn search_among(
        &mut self,
        recv: Ty,
        name: &str,
        mut extension: Vec<Candidate>,
        all: bool,
    ) -> Res<Option<(Candidate, Adjust)>> {
        let (steps, is_array, mut inherent) = self.probe(|s| s.receivers(recv, name))?;
        if !all {
            inherent.retain(|c| self.missing_feature(c.def()).is_none());
            extension.retain(|c| self.missing_feature(c.def()).is_none());
        }
        // What a dereference tells of an open type says nothing about the types before it.
        let is_open = steps.iter().any(|&t| self.sema.tys.has(t, HAS_VAR));
        let mut derefs = Derefs::new(recv);
        for (i, &t) in steps.iter().enumerate() {
            let t = match is_open {
                true => match derefs.next(self) {
                    Some((_, t)) => t,
                    None => break,
                },
                false => t,
            };
            let adjust = |unsize, autoref| Adjust {
                derefs: i as u32,
                unsize,
                autoref,
            };
            let refs = [Autoref::Ref(false), Autoref::Ref(true)];
            let mut adjusts = alloc::vec![adjust(false, Autoref::None)];
            adjusts.extend(refs.map(|r| adjust(false, r)));
            if matches!(self.kind(t), TyKind::Ptr(true, _)) {
                adjusts.push(adjust(false, Autoref::ConstPtr));
            }
            if is_array && i == steps.len() - 1 {
                adjusts.extend(refs.map(|r| adjust(true, r)));
            }
            for adjust in adjusts {
                let ty = self.adjusted_place(t, &adjust);
                for list in [&inherent, &extension] {
                    if let Some(c) = self.pick(list, ty, Mode::Method)? {
                        return Ok(Some((c, adjust)));
                    }
                }
            }
        }
        Ok(None)
    }

    /// The associated function or constant that `<ty>::name` means.
    pub(super) fn find_assoc(&mut self, ty: Ty, name: &str) -> Res<Option<Assoc>> {
        let ty = self.structural(ty)?;
        let mut inherent = Vec::new();
        self.inherent(ty, name, &mut inherent);
        let extension = self.extension(name);
        for list in [&inherent, &extension] {
            if let Some(c) = self.pick(list, ty, Mode::Path)? {
                return Ok(self.try_candidate(&c, ty, Mode::Path));
            }
        }
        Ok(None)
    }

    /// The item `name` of the trait of `tr`.
    pub(super) fn trait_assoc(&mut self, tr: &TraitRef, name: &str) -> Option<Assoc> {
        let ty = tr.self_ty();
        let item = self.sema.trait_item(tr.trait_id, name);
        item.and_then(|i| self.trait_candidate(tr.trait_id, i, Some(tr), ty, Mode::Path))
    }

    /// Completes the arguments of the function `def`: `args` for what encloses it, `given`
    /// for its own parameters. Its bounds become obligations.
    pub(super) fn complete_args(
        &mut self,
        def: DefId,
        args: &[Arg],
        given: &[GenericArg],
    ) -> Res<()> {
        self.complete(def, args, given, &[])
    }

    /// The same for a function that was found through a type. The library declares the methods
    /// of strings, slices, and arrays as functions of modules, where the parameters of the
    /// receiver are not the method's own.
    pub(super) fn complete_assoc(
        &mut self,
        def: DefId,
        args: &[Arg],
        given: &[GenericArg],
    ) -> Res<()> {
        let mut hidden = Vec::new();
        if let Def::Free(_) = self.sema.def(def)
            && let Some(&receiver) = self.sema.def_info(def)?.sig.params.first()
        {
            self.sema.tys.params_of(receiver, &mut hidden);
        }
        self.complete(def, args, given, &hidden)
    }

    fn complete(
        &mut self,
        def: DefId,
        args: &[Arg],
        given: &[GenericArg],
        hidden: &[u32],
    ) -> Res<()> {
        let info = self.sema.def_info(def)?;
        // The places of the arguments that are written, by their parameters.
        let mut written: Vec<(u32, Span)> = Vec::new();
        if !given.is_empty() {
            let own = info.generics.parent..info.generics.params.len();
            let is_own =
                |i: &usize| !hidden.contains(&(*i as u32)) && !info.generics.params[*i].is_implicit;
            let own: Vec<usize> = own.filter(is_own).collect();
            let kind = match self.sema.def(def) {
                Def::Free(_) if hidden.is_empty() => "function",
                _ if info.sig.has_self => "method",
                _ => "associated function",
            };
            let name = &self.sema.item_name(self.sema.def(def)).0;
            let of = Generic { kind, name };
            if let Some(message) = of.wrong_count(own.len(), own.len(), given.len()) {
                let at = self.sema.sources.name_of_args(given[0].span());
                return Err(RustError::new(Phase::Sema, at, message));
            }
            for (&i, ga) in own.iter().zip(given) {
                written.push((i as u32, ga.span()));
                let arg = self.lower_arg(&info.generics.params[i], ga)?;
                let slot = [args[i]];
                if !self
                    .cx
                    .infer
                    .unify_args(&mut self.cx.sema.tys, &slot, &[arg])
                {
                    return self.err("mismatched generic argument");
                }
            }
        }
        let outer = self.span;
        for p in info.preds.iter() {
            let about = first_param(&self.sema.tys, p);
            let written = written.iter().find(|(i, _)| Some(*i) == about);
            let written = written.map(|&(_, span)| span);
            self.span = written.or_else(|| self.blamed(&info, p)).unwrap_or(outer);
            let p = p.subst(&mut self.cx.sema.tys, args);
            let p = self.normalize_goal(&p);
            self.require(p, 0);
        }
        self.span = outer;
        Ok(())
    }

    /// The place of the only argument of the call whose type in the signature depends on the
    /// parameter of the function that the bound `p` is about.
    fn blamed(&self, info: &DefInfo, p: &Pred) -> Option<Span> {
        let spans = self.call.as_ref()?;
        let about = first_param(&self.sema.tys, p)?;
        let is_own = about as usize >= info.generics.parent;
        let args = info.sig.params.iter().copied().zip(spans.iter().copied());
        is_own.then(|| self.only_about(about, args)).flatten()
    }

    /// The place of the only one of `values` whose type depends on the parameter `about`.
    pub(super) fn only_about(
        &self,
        about: u32,
        values: impl Iterator<Item = (Ty, Span)>,
    ) -> Option<Span> {
        let depends = |&(ty, _): &(Ty, Span)| {
            let mut params = Vec::new();
            self.sema.tys.params_of(ty, &mut params);
            params.contains(&about)
        };
        let mut found = values.filter(depends);
        let (_, span) = found.next()?;
        found.next().is_none().then_some(span)
    }

    pub(super) fn lower_arg(&mut self, p: &Param, ga: &GenericArg) -> Res<Arg> {
        Ok(match (p.const_ty(), ga) {
            (None, GenericArg::Type(te)) => Arg::Ty(self.lower_ty(te)?),
            (Some(ty), ga) => {
                let ty = self.sema.type_id_of(ty)?;
                Arg::Const(self.lower_with(|l| l.const_arg(ga, ty))?)
            }
            (None, GenericArg::Const(_)) => return self.err("expected a type argument"),
        })
    }
}
