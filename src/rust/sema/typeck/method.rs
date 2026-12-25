//! Lookup of methods and associated items.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::builtin_methods::BuiltinClass;
use super::super::scope::ValueName;
use super::super::{Sema, TraitId};
use super::body::*;
use super::coerce::Derefs;
use super::defs::*;
use super::select::Holds;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::span::{Edition, Origin, Span};
use crate::rust::types::{FloatKind, IntKind, int_type};

/// An associated item that a name can mean.
#[derive(Debug, Clone, PartialEq)]
enum Candidate {
    /// A method that the library declares as a function of a `core` module, or that the
    /// compiler implements.
    Fn(Def),
    Impl(usize, u32),
    /// Declared by the trait of a bound of the type, or of an object.
    Bound(TraitRef, u32),
    Trait(TraitId, u32),
}

impl Candidate {
    fn def(&self) -> Def {
        match self {
            Self::Fn(def) => *def,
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
    /// prelude has it. A supertrait is not in scope by itself.
    fn is_trait_in_scope(&self, tid: TraitId, mut mod_id: usize) -> bool {
        let has = |m: usize| self.has_trait(m, tid);
        while !has(mod_id) {
            let m = &self.modules[mod_id];
            match m.parent {
                Some(p) if m.is_transparent_scope => mod_id = p,
                _ => return self.prelude_mod_id.is_some_and(has),
            }
        }
        true
    }

    /// The method `name` of strings, slices, or arrays. The library declares it as a public
    /// function of a module, whose first parameter is the receiver.
    // TODO: declare them in impls when the old type checker is gone.
    fn library_method(&self, kind: &TyKind, name: &str) -> Option<Def> {
        let module = match kind {
            TyKind::Str => "str",
            TyKind::Slice(_) => "slice",
            TyKind::Array(..) => "array",
            _ => return None,
        };
        let def = match self.public_library_name(module, name)? {
            ValueName::Fn(def @ Def::Free(_)) => def,
            _ => return None,
        };
        let mut first = self.fn_decl(def)?.params.first().and_then(|p| match p {
            FnParam::Typed { ty, .. } => Some(ty),
            FnParam::SelfParam { .. } => None,
        })?;
        while let TypeExprKind::Ref { inner, .. } = &first.kind {
            first = inner;
        }
        let is_receiver = match (kind, &first.kind) {
            (TyKind::Slice(_), TypeExprKind::Slice(_)) => true,
            (TyKind::Array(..), TypeExprKind::Array(..)) => true,
            (TyKind::Str, _) => first.as_ident() == Some("str"),
            _ => false,
        };
        is_receiver.then_some(def)
    }

    pub(crate) fn core_module(&self, name: &str) -> Option<usize> {
        self.modules[self.core_mod_id?]
            .submodules
            .get(name)
            .copied()
    }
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
        for (idx, item) in self.sema.inherent_items(name) {
            let imp = self.sema.inherent_impl(idx);
            let fits = imp.is_ok_and(|i| self.sema.head_of(i.self_ty) == Some(head));
            let tpl = &self.sema.generic_impls[idx];
            let vis = tpl.block.items[item as usize].vis;
            if fits && self.sema.is_vis_accessible(&vis, tpl.mod_id, use_mod) {
                add(Candidate::Impl(idx, item));
            }
        }
        // The compiler's own methods come first: the library declares some of them as well, by
        // calling them.
        if let Some(class) = builtin_class(&kind)
            && let Some((class, item)) = self.sema.builtin_item(class, name)
        {
            add(Candidate::Fn(Def::Builtin(class, item)));
            return;
        }
        if let Some(def) = self.sema.library_method(&kind, name) {
            add(Candidate::Fn(def));
        }
    }

    /// The candidates of the traits in scope.
    fn extension(&mut self, name: &str) -> Vec<Candidate> {
        self.sema.sync_trait_item_indices();
        let mod_id = self.mod_id();
        let own = self.scope.self_trait.as_ref().map(|t| t.trait_id);
        let traits = self.sema.traits_by_item.get(name).into_iter().flatten();
        traits
            .filter(|&&t| Some(t) == own || self.sema.is_trait_in_scope(t, mod_id))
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
            Candidate::Fn(d) => {
                let def = self.sema.def_id(*d);
                let info = self.sema.def_info(def).ok()?;
                let args = self.fresh_args(&info.generics);
                let of = match (mode, d) {
                    (Mode::Method, _) if !info.sig.has_self && matches!(d, Def::Builtin(..)) => {
                        return None;
                    }
                    (Mode::Path, Def::Builtin(..)) => args[0].ty()?,
                    _ => {
                        let first = self.sema.tys.subst(*info.sig.params.first()?, &args);
                        match mode {
                            Mode::Path => self.receiver_target(first),
                            Mode::Method => first,
                        }
                    }
                };
                if !self.unify(of, ty) {
                    return None;
                }
                if let Def::Builtin(class, _) = d {
                    self.bind_class(*class, &args)?;
                }
                Some(Assoc { def, args })
            }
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
                for p in imp.preds.iter() {
                    let p = p.subst(&mut self.sema.tys, &args);
                    let p = self.normalize_goal(&p);
                    if self.holds(&p, 0) == Holds::No {
                        return None;
                    }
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
        // The end of the call is where its method is written.
        let end = self.span.end;
        let name = Span {
            start: end.saturating_sub(1),
            end,
        };
        self.sema.sources.edition(name) < first
    }

    /// The feature that the crate must turn on to use the function, and has not. It can use
    /// its own functions.
    fn missing_feature(&self, def: Def) -> Option<Rc<str>> {
        let krate = self.krate.as_ref()?;
        let feature = self.sema.fn_decl(def)?.unstable.as_ref()?;
        let declared = self.sema.crate_of(self.sema.module_of_fn(def)?);
        let is_own = declared.is_some_and(|declared| Rc::ptr_eq(&declared, krate));
        (!is_own && !krate.features.contains(&**feature)).then(|| Rc::clone(feature))
    }

    /// Whether the code at this place can use the function. The macros of the library can use
    /// all that it has.
    pub(super) fn check_feature(&mut self, def: DefId) -> Res<()> {
        match self.missing_feature(self.sema.def(def)) {
            Some(feature) if self.sema.sources.origin(self.span) != Origin::Library => self.err(
                alloc::format!("use of unstable library feature `{feature}`"),
            ),
            _ => Ok(()),
        }
    }

    /// The type under the references and boxes of a receiver.
    fn receiver_target(&self, mut ty: Ty) -> Ty {
        loop {
            ty = match self.kind(ty) {
                TyKind::Ref(_, t) => t,
                TyKind::Adt(AdtId::Generic(id), args) if Some(id) == self.lang.boxed => {
                    match args.first() {
                        Some(Arg::Ty(t)) => *t,
                        _ => return ty,
                    }
                }
                _ => return ty,
            };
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

    /// Binds the parameters of a class of primitive types after `Self`, which is known.
    fn bind_class(&mut self, class: BuiltinClass, args: &[Arg]) -> Option<()> {
        let kind = self.kind(args[0].ty()?);
        let is_class = |c: BuiltinClass| {
            c == class || (c, class) == (BuiltinClass::MutPtr, BuiltinClass::ConstPtr)
        };
        if !builtin_class(&kind).is_some_and(is_class) {
            return None;
        }
        let value = match kind {
            TyKind::Int(k) => {
                let id = int_type(k);
                Arg::Const(Const::Value(self.sema.types.size_of(id).into()))
            }
            TyKind::Float(FloatKind::F32) => Arg::Ty(self.sema.tys.int(IntKind::U32)),
            TyKind::Float(_) => Arg::Ty(self.sema.tys.int(IntKind::U64)),
            TyKind::Ptr(_, t) | TyKind::Slice(t) => Arg::Ty(t),
            _ => return Some(()),
        };
        let given = [*args.get(1)?];
        self.cx
            .infer
            .unify_args(&mut self.cx.sema.tys, &given, &[value])
            .then_some(())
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

    fn search_method(
        &mut self,
        recv: Ty,
        name: &str,
        all: bool,
    ) -> Res<Option<(Candidate, Adjust)>> {
        let mut derefs = Derefs::new(recv);
        let mut steps = Vec::new();
        while let Some((_, t)) = derefs.next(self) {
            steps.push(t);
        }
        let last = steps[steps.len() - 1];
        let last = self.known(last)?;
        // The target of a raw pointer decides about methods too. The edition 2015 only warns.
        if self.sema.sources.edition(self.span) > Edition::E2015 {
            let mut target = last;
            while let TyKind::Ptr(_, t) = self.kind(target) {
                target = self.known(t)?;
            }
        }
        let is_array = matches!(self.kind(last), TyKind::Array(..));
        let mut adjusts = Vec::new();
        for (i, &t) in steps.iter().enumerate() {
            let adjust = |unsize, autoref| Adjust {
                derefs: i as u32,
                unsize,
                autoref,
            };
            let refs = [Autoref::Ref(false), Autoref::Ref(true)];
            adjusts.push(adjust(false, Autoref::None));
            adjusts.extend(refs.map(|r| adjust(false, r)));
            if matches!(self.kind(t), TyKind::Ptr(true, _)) {
                adjusts.push(adjust(false, Autoref::ConstPtr));
            }
            if is_array && i == steps.len() - 1 {
                adjusts.extend(refs.map(|r| adjust(true, r)));
            }
        }
        let mut inherent = Vec::new();
        for &t in &steps {
            self.inherent(t, name, &mut inherent);
        }
        if let TyKind::Array(elem, _) = self.kind(last) {
            let slice = self.sema.tys.mk(TyKind::Slice(elem));
            self.inherent(slice, name, &mut inherent);
        }
        let mut extension = self.extension(name);
        if !all {
            inherent.retain(|c| self.missing_feature(c.def()).is_none());
            extension.retain(|c| self.missing_feature(c.def()).is_none());
        }
        for adjust in adjusts {
            let ty = self.adjusted_place(steps[adjust.derefs as usize], &adjust);
            for list in [&inherent, &extension] {
                if let Some(c) = self.pick(list, ty, Mode::Method)? {
                    return Ok(Some((c, adjust)));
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
        if !given.is_empty() {
            let own = info.generics.parent..info.generics.params.len();
            let own: Vec<usize> = own.filter(|i| !hidden.contains(&(*i as u32))).collect();
            if given.len() > own.len() {
                return self.err("too many generic arguments");
            }
            for (&i, ga) in own.iter().zip(given) {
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
            self.span = self.blamed(&info, p).unwrap_or(outer);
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
        let tys = &self.sema.tys;
        let mut about = Vec::new();
        tys.params_of(p.self_ty(tys), &mut about);
        let about = about
            .first()
            .filter(|&&p| p as usize >= info.generics.parent);
        let depends = |ty: &Ty| {
            let mut params = Vec::new();
            tys.params_of(*ty, &mut params);
            about.is_some_and(|p| params.contains(p))
        };
        let mut found = info.sig.params.iter().zip(spans);
        let mut found = found.by_ref().filter(|(t, _)| depends(t));
        let (_, span) = found.next()?;
        found.next().is_none().then_some(*span)
    }

    pub(super) fn lower_arg(&mut self, p: &Param, ga: &GenericArg) -> Res<Arg> {
        Ok(match (p.konst, ga) {
            (None, GenericArg::Type(te)) => Arg::Ty(self.lower_ty(te)?),
            (Some(ty), ga) => {
                let ty = self.sema.type_id_of(ty)?;
                Arg::Const(self.lower_with(|l| l.const_arg(ga, ty))?)
            }
            (None, GenericArg::Const(_)) => return self.err("expected a type argument"),
        })
    }
}

fn builtin_class(kind: &TyKind) -> Option<BuiltinClass> {
    Some(match kind {
        TyKind::Int(_) => BuiltinClass::Int,
        TyKind::Float(_) => BuiltinClass::Float,
        TyKind::Ptr(true, _) => BuiltinClass::MutPtr,
        TyKind::Ptr(false, _) => BuiltinClass::ConstPtr,
        TyKind::Slice(_) => BuiltinClass::Slice,
        TyKind::Str => BuiltinClass::Str,
        _ => return None,
    })
}
