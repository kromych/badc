//! Lookup of methods and associated items.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::builtin_methods::BuiltinClass;
use super::super::{FnId, Sema, TraitId};
use super::body::*;
use super::defs::*;
use super::select::Holds;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::types::{FloatKind, IntKind, TypeId};

/// An associated item that a name can mean.
#[derive(Debug, Clone, PartialEq)]
enum Candidate {
    /// Of an impl for a type without parameters.
    Plain(TypeId, FnId),
    PlainConst(TypeId),
    /// A method that the library declares as a function of a `core` module, or that the
    /// compiler implements.
    Fn(Def),
    Impl(usize, u32),
    /// Declared by the trait of a bound of the type, or of an object.
    Bound(TraitRef, u32),
    Trait(TraitId, u32),
}

/// An item with the arguments of everything that encloses it, and its own.
#[derive(Debug, Clone)]
pub(super) struct Assoc {
    pub item: AssocItem,
    pub args: Vec<Arg>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum AssocItem {
    Fn(DefId),
    PlainConst(TypeId),
    ImplConst(usize, u32),
    TraitConst(TraitId, u32),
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
        let has = |m: usize| self.modules[m].traits.values().any(|&t| t == tid);
        while !has(mod_id) {
            let m = &self.modules[mod_id];
            match m.parent {
                Some(p) if m.is_transparent_scope => mod_id = p,
                _ => return self.prelude_mod_id.is_some_and(has),
            }
        }
        true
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
    fn inherent(&mut self, ty: Ty, name: &str, mode: Mode, out: &mut Vec<Candidate>) {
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
            let fits = imp.is_some_and(|i| self.sema.head_of(i.self_ty) == Some(head));
            let tpl = &self.sema.generic_impls[idx];
            let vis = tpl.block.items[item as usize].vis;
            if fits && self.sema.is_vis_accessible(&vis, tpl.mod_id, use_mod) {
                add(Candidate::Impl(idx, item));
            }
        }
        let plain = self.sema.inherent_methods_by_name.get(name).cloned();
        for (of, fid) in plain.unwrap_or_default() {
            let t = self.sema.ty_of(of);
            if self.sema.head_of(t) == Some(head)
                && self.sema.is_inherent_method_visible(fid, use_mod)
            {
                add(Candidate::Plain(of, fid));
            }
        }
        if mode == Mode::Path
            && !self
                .sema
                .tys
                .has(ty, HAS_VAR | HAS_PARAM | HAS_PROJ | HAS_LOCAL | HAS_OPAQUE)
            && let Ok(id) = self.sema.type_id_of(ty)
            && self.sema.get_inherent_const(id, name).is_some()
        {
            add(Candidate::PlainConst(id));
        }
        // The compiler's own methods come first: the library declares some of them as well, by
        // calling them.
        if let Some(class) = builtin_class(&kind)
            && let Some((class, item)) = self.sema.builtin_item(class, name)
        {
            add(Candidate::Fn(Def::Builtin(class, item)));
            return;
        }
        let module = match kind {
            TyKind::Str => "str",
            TyKind::Slice(_) => "slice",
            TyKind::Array(..) => "array",
            _ => "",
        };
        if let Some(m) = self.sema.core_module(module) {
            let scope = &self.sema.modules[m];
            if let Some(&f) = scope.fns.get(name) {
                add(Candidate::Fn(Def::Fn(f)));
            } else if let Some(&f) = scope.generic_fns.get(name) {
                add(Candidate::Fn(Def::Free(f)));
            }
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
            Candidate::Plain(of, fid) => {
                let def = self.sema.def_id(Def::Fn(*fid));
                let of = match mode {
                    Mode::Path => self.sema.ty_of(*of),
                    Mode::Method => of_params(&self.sema.def_info(def).ok()?.sig)?,
                };
                self.unify(of, ty).then(|| Assoc {
                    item: AssocItem::Fn(def),
                    args: Vec::new(),
                })
            }
            Candidate::PlainConst(of) => Some(Assoc {
                item: AssocItem::PlainConst(*of),
                args: Vec::new(),
            }),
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
                // `str::from_utf8` has no parameter of type `str`.
                let is_str = mode == Mode::Path && ty == self.sema.tys.str;
                if !self.unify(of, ty) && !is_str {
                    return None;
                }
                if let Def::Builtin(class, _) = d {
                    self.bind_class(*class, &args)?;
                }
                Some(Assoc {
                    item: AssocItem::Fn(def),
                    args,
                })
            }
            Candidate::Impl(idx, item) => {
                let imp = self.sema.inherent_impl(*idx)?;
                let block = Rc::clone(&self.sema.generic_impls[*idx].block);
                let is_fn = matches!(block.items[*item as usize].kind, ItemKind::Fn(_));
                let (item, generics, of) = if is_fn {
                    let def = self.sema.def_id(Def::Inherent(*idx, *item));
                    let info = self.sema.def_info(def).ok()?;
                    let of = match mode {
                        Mode::Path => imp.self_ty,
                        Mode::Method => of_params(&info.sig)?,
                    };
                    (AssocItem::Fn(def), Rc::clone(&info.generics), of)
                } else {
                    if mode == Mode::Method {
                        return None;
                    }
                    let generics = Rc::clone(&imp.generics);
                    (AssocItem::ImplConst(*idx, *item), generics, imp.self_ty)
                };
                let args = self.fresh_args(&generics);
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
                Some(Assoc { item, args })
            }
            Candidate::Bound(tr, item) => {
                self.trait_candidate(tr.trait_id, *item, Some(tr), ty, mode)
            }
            Candidate::Trait(tid, item) => self.trait_candidate(*tid, *item, None, ty, mode),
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
        let info = self.sema.trait_info(tid).ok()?;
        let own = info.generics.params.len();
        let decl = Rc::clone(&self.sema.traits[tid.0 as usize].decl);
        let is_fn = matches!(decl.items[item as usize], TraitItem::Fn(_));
        let (kind, args, of) = if is_fn {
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
            (AssocItem::Fn(def), args, of)
        } else {
            if mode == Mode::Method {
                return None;
            }
            let args = match bound {
                Some(b) => b.args.to_vec(),
                None => self.fresh_args(&info.generics),
            };
            let of = args[0].ty()?;
            (AssocItem::TraitConst(tid, item), args, of)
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
        Some(Assoc { item: kind, args })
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
                let id = self.sema.types.int_type(k);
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
                    self.err(alloc::format!(
                        "multiple applicable items in scope for `{ty}`"
                    ))
                }
            },
        }
    }

    /// The method that `x.name()` calls for an `x` of type `recv`.
    pub(super) fn find_method(&mut self, recv: Ty, name: &str) -> Res<Option<(Assoc, Adjust, Ty)>> {
        let recv = self.structural(recv)?;
        let mut steps = self.derefs(recv);
        let last = steps[steps.len() - 1];
        let last = self.known(last)?;
        let slice = match self.kind(last) {
            TyKind::Array(elem, _) => Some(self.sema.tys.mk(TyKind::Slice(elem))),
            _ => None,
        };
        steps.extend(slice);
        let mut inherent = Vec::new();
        for &t in &steps {
            self.inherent(t, name, Mode::Method, &mut inherent);
        }
        let extension = self.extension(name);
        for (i, &step) in steps.iter().enumerate() {
            let unsize = slice.is_some() && i == steps.len() - 1;
            let derefs = (i - usize::from(unsize)) as u32;
            let const_ptr = match self.kind(step) {
                TyKind::Ptr(true, t) => Some(self.sema.tys.mk(TyKind::Ptr(false, t))),
                _ => None,
            };
            let shared = self.sema.tys.reference(false, step);
            let mutable = self.sema.tys.reference(true, step);
            let forms = [
                (Autoref::None, (!unsize).then_some(step)),
                (Autoref::Ref(false), Some(shared)),
                (Autoref::Ref(true), Some(mutable)),
                (Autoref::ConstPtr, const_ptr),
            ];
            for (autoref, ty) in forms {
                let Some(ty) = ty else {
                    continue;
                };
                for list in [&inherent, &extension] {
                    if let Some(c) = self.pick(list, ty, Mode::Method)?
                        && let Some(found) = self.try_candidate(&c, ty, Mode::Method)
                    {
                        let adjust = Adjust {
                            derefs,
                            unsize,
                            autoref,
                        };
                        return Ok(Some((found, adjust, ty)));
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
        self.inherent(ty, name, Mode::Path, &mut inherent);
        let extension = self.extension(name);
        for list in [&inherent, &extension] {
            if let Some(c) = self.pick(list, ty, Mode::Path)? {
                return Ok(self.try_candidate(&c, ty, Mode::Path));
            }
        }
        Ok(None)
    }

    /// The item `name` of the trait of `tr`.
    pub(super) fn trait_assoc(&mut self, tr: &TraitRef, name: &str) -> Res<Option<Assoc>> {
        let supers = self.sema.collect_supertraits(tr.trait_id);
        if self.sema.trait_item(tr.trait_id, name).is_none() {
            // The path can name an item of a supertrait.
            let mut found = supers.into_iter();
            let Some(tid) = found.find(|&t| self.sema.trait_item(t, name).is_some()) else {
                return Ok(None);
            };
            let info = self.sema.trait_info(tid)?;
            let mut args = self.fresh_args(&info.generics);
            args[0] = tr.args[0];
            let trait_id = tid;
            let args = args.into();
            return self.trait_assoc(&TraitRef { trait_id, args }, name);
        }
        let ty = tr.self_ty();
        let item = self.sema.trait_item(tr.trait_id, name);
        Ok(item.and_then(|i| self.trait_candidate(tr.trait_id, i, Some(tr), ty, Mode::Path)))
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
        self.require_all(&info.preds, args);
        Ok(())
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
