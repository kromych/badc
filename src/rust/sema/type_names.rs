//! What `type_name` gives: the text of a type with the complete paths of its items.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::generics::GenericTypeKind;
use super::typeck::defs::{Def, DefId, Res, Scope, UnnamedKind};
use super::typeck::instance::FnSource;
use super::typeck::lower::Lower;
use super::typeck::ty::{Arg, Args, Const, DynTy, Principal, Ty, TyKind};
use super::{BlockOwner, FnId, HashMap, Sema, TraitId};
use crate::rust::ast::{AdtBody, GenericParam, GenericParams};
use crate::rust::names;
use crate::rust::types::TypeKind;

/// Where the standard library declares its types and traits, for those that are in another place
/// here. A line has a module of the bundled library, the names in it unless all others are
/// meant, and the module of the standard library.
const LIBRARY_PATHS: &str = include_str!("library_paths.txt");

fn library_path(module: &str, name: &str) -> String {
    let mut found = match module {
        "" => String::from("core"),
        module => format!("core::{module}"),
    };
    for line in LIBRARY_PATHS.lines() {
        let Some((from, to)) = line.split_once(" = ") else {
            continue;
        };
        let mut names = from.split(' ');
        if names.next() != Some(module) {
            continue;
        }
        if names.clone().any(|n| n == name) {
            return format!("{to}::{name}");
        }
        if names.next().is_none() {
            found = to.into();
        }
    }
    format!("{found}::{name}")
}

impl Sema {
    /// The text of the type `ty`, which has no parameters.
    pub(crate) fn complete_name(&mut self, ty: Ty) -> Res<String> {
        let mutable = |is_mut, other| if is_mut { "mut " } else { other };
        Ok(match self.tys.kind(ty).clone() {
            TyKind::Slice(t) => format!("[{}]", self.complete_name(t)?),
            TyKind::Array(t, n) => format!("[{}; {}]", self.complete_name(t)?, length(n)),
            TyKind::Ptr(is_mut, t) => {
                format!("*{}{}", mutable(is_mut, "const "), self.complete_name(t)?)
            }
            TyKind::Ref(is_mut, t) => format!("&{}{}", mutable(is_mut, ""), self.complete_name(t)?),
            TyKind::Tuple(ts) => match ts[..] {
                [only] => format!("({},)", self.complete_name(only)?),
                _ => format!("({})", self.complete_names(&ts)?),
            },
            TyKind::FnPtr(f) => {
                let params = self.complete_names(&f.params)?;
                f.call.show(params, self.result_name(f.ret)?)
            }
            TyKind::Adt(id, args) => {
                let decl = self.adt_decl(id)?;
                let scope = self.decl_scope(id, &decl)?;
                let list = self.arg_names((&decl.generics, &scope), &args, 0, &[])?;
                self.item_path(decl.mod_id, &decl.name) + &list
            }
            TyKind::Dyn(d) => self.object_name(&d)?,
            TyKind::FnDef(def, args) => self.fn_path(def, &args)?,
            TyKind::Closure(mut id, args) | TyKind::Coroutine(mut id, args) => {
                let mut path = match self.defs.unnamed[id as usize].kind {
                    UnnamedKind::AsyncBody { is_owned: true, .. } => "::{{closure}}::{{call_once}}",
                    _ => "::{{closure}}",
                }
                .to_string();
                while let Some(outer) = self.defs.unnamed[id as usize].within {
                    path.insert_str(0, "::{{closure}}");
                    id = outer;
                }
                match self.defs.unnamed[id as usize].owner {
                    Some(owner) => self.fn_path(owner, &args)? + &path,
                    None => path,
                }
            }
            _ => self.show_ty(ty),
        })
    }

    fn complete_names(&mut self, list: &[Ty]) -> Res<String> {
        let names: Res<Vec<String>> = list.iter().map(|&t| self.complete_name(t)).collect();
        Ok(names?.join(", "))
    }

    fn result_name(&mut self, ret: Ty) -> Res<Option<String>> {
        let is_shown = ret != self.tys.unit;
        is_shown.then(|| self.complete_name(ret)).transpose()
    }

    fn object_name(&mut self, d: &DynTy) -> Res<String> {
        let mut all = Vec::new();
        match &d.principal {
            Principal::Trait(id, args) => {
                // `Self` is no argument of the object type.
                let args: Args = core::iter::once(Arg::Ty(self.tys.unit))
                    .chain(args.iter().copied())
                    .collect();
                let mut assocs = Vec::new();
                for &(name, ty) in &d.assocs {
                    let name = String::from(self.tys.name(name));
                    assocs.push(format!("{name} = {}", self.complete_name(ty)?));
                }
                let path = self.trait_path(*id);
                all.push(path + &self.trait_arg_names(*id, &args, &assocs)?);
            }
            Principal::Fn(kind, params, ret) => {
                let path = library_path("ops", kind.trait_name());
                let params = self.complete_names(params)?;
                let ret = self.result_name(*ret)?;
                let ret = ret.map_or_else(String::new, |ret| format!(" -> {ret}"));
                all.push(format!("{path}({params}){ret}"));
            }
            Principal::None => {}
        }
        all.extend(d.autos.iter().map(|&t| self.trait_path(t)));
        Ok(format!("dyn {}", all.join(" + ")))
    }

    /// The arguments of an item with the parameters of `declared`, which come behind the first
    /// `parents` of `args`. Last ones that are the defaults are left out.
    pub(super) fn shown_args<'a>(
        &mut self,
        (declared, scope): (&GenericParams, &Rc<Scope>),
        args: &'a [Arg],
        parents: usize,
    ) -> Res<&'a [Arg]> {
        let mut shown = declared.params.len().min(args.len() - parents);
        while let Some(last) = shown.checked_sub(1) {
            let mut lower = Lower::new(self, scope);
            let default = match &declared.params[last] {
                GenericParam::Type(p) if let Some(te) = &p.default => {
                    let ty = lower.ty(te)?;
                    // One that depends on parameters can have no value yet.
                    self.instance_ty(ty, args).ok().map(Arg::Ty)
                }
                GenericParam::Const(p) if let Some(e) = &p.default => {
                    let c = lower.const_default(p, e)?;
                    let c: Args = self.tys.subst_args(&[Arg::Const(c)], args);
                    Some(c[0])
                }
                _ => None,
            };
            if default != Some(args[parents + last]) {
                break;
            }
            shown = last;
        }
        Ok(&args[parents..parents + shown])
    }

    /// The names of the `shown_args` and what follows them.
    fn arg_names(
        &mut self,
        (declared, scope): (&GenericParams, &Rc<Scope>),
        args: &[Arg],
        parents: usize,
        more: &[String],
    ) -> Res<String> {
        let shown = self.shown_args((declared, scope), args, parents)?;
        let mut list: Vec<String> = declared.lifetimes.iter().map(|_| "'_".into()).collect();
        for arg in shown {
            list.push(match arg {
                Arg::Ty(t) => self.complete_name(*t)?,
                Arg::Const(c) => length(*c),
            });
        }
        list.extend(more.iter().cloned());
        match list.is_empty() {
            true => Ok(String::new()),
            false => Ok(format!("<{}>", list.join(", "))),
        }
    }

    fn trait_arg_names(&mut self, id: TraitId, args: &[Arg], more: &[String]) -> Res<String> {
        let decl = Rc::clone(&self.traits[id.0 as usize].decl);
        let scope = Rc::clone(&self.trait_info(id)?.scope);
        self.arg_names((&decl.generics, &scope), args, 1, more)
    }

    fn trait_path(&self, id: TraitId) -> String {
        let of = &self.traits[id.0 as usize];
        self.item_path(of.mod_id, &of.decl.name)
    }

    /// Finds the names of the functions if the program can show a backtrace.
    pub(super) fn name_functions(&mut self) -> Res<()> {
        let ids: Vec<FnId> = self.completed_hir_fns.iter().map(|f| f.id).collect();
        if !(self.frames.as_ref()).is_some_and(|frames| ids.contains(&frames.save)) {
            return Ok(());
        }
        let mut known: HashMap<DefId, String> = HashMap::default();
        // The numbers of closures and `async` blocks among those with the same code around them.
        let mut counts: HashMap<(Option<DefId>, Option<u32>), u32> = HashMap::default();
        let closures = self.defs.unnamed.iter().map(|closure| {
            let count = counts.entry((closure.owner, closure.within)).or_default();
            *count += 1;
            *count - 1
        });
        let numbers: Vec<u32> = closures.collect();
        for id in ids {
            let name = match self.defs.instances.sources.get(&id).cloned() {
                Some(FnSource::Item(def, _)) => match known.get(&def) {
                    Some(name) => name.clone(),
                    None => {
                        let name = self.declared_path(def)?;
                        known.insert(def, name.clone());
                        name
                    }
                },
                Some(FnSource::Nested(ty)) => self.closure_path(ty, &numbers)?,
                None => match self.made_path(id) {
                    Some(name) => name,
                    None => continue,
                },
            };
            if let Some(frames) = &mut self.frames {
                frames.names.insert(id, name);
            }
        }
        Ok(())
    }

    /// The path of the function `def` with the parameters of its impl as they are declared.
    fn declared_path(&mut self, def: DefId) -> Res<String> {
        let kind = self.def(def);
        let name = self.item_name(kind).0;
        let name = names::spelled(&name);
        Ok(match kind {
            Def::Inherent(i, _) => {
                let ty = self.inherent_impl(i)?.self_ty;
                format!("<{}>::{name}", self.complete_name(ty)?)
            }
            Def::ImplItem(i, _) => {
                let info = self.trait_impl(i)?;
                let of = match &info.trait_ref {
                    Some(tr) => {
                        let list = self.trait_arg_names(tr.trait_id, &tr.args, &[])?;
                        self.trait_path(tr.trait_id) + &list
                    }
                    None => String::from("_"),
                };
                format!("<{} as {of}>::{name}", self.complete_name(info.self_ty)?)
            }
            Def::Trait(t, _) => format!("{}::{name}", self.trait_path(t)),
            _ => {
                let mod_id = self.def_info(def)?.scope.mod_id;
                self.item_path(mod_id, &name)
            }
        })
    }

    /// The path of a function that the compiler has made. An adapter for a call has none: it is
    /// no call of the source.
    fn made_path(&self, id: FnId) -> Option<String> {
        let sig = &self.fn_sigs[id.0 as usize];
        if sig.head.name != "drop_in_place" {
            return None;
        }
        let TypeKind::Ptr { inner, .. } = self.types.get(sig.params[0]) else {
            return None;
        };
        let of = self.types.type_name(*inner);
        Some(format!("core::ptr::drop_in_place::<{of}>"))
    }

    /// The path of the closure or the `async` block of the type `ty`, as it is declared.
    fn closure_path(&mut self, ty: Ty, numbers: &[u32]) -> Res<String> {
        let (TyKind::Closure(mut id, _) | TyKind::Coroutine(mut id, _)) = *self.tys.kind(ty) else {
            return self.complete_name(ty);
        };
        let segment = |id: u32| format!("::{{closure#{}}}", numbers[id as usize]);
        let mut path = segment(id);
        while let Some(outer) = self.defs.unnamed[id as usize].within {
            path.insert_str(0, &segment(outer));
            id = outer;
        }
        let owner = self.defs.unnamed[id as usize].owner;
        let owner = owner.map(|def| self.declared_path(def)).transpose()?;
        Ok(owner.unwrap_or_default() + &path)
    }

    /// The path of the function `def` with its arguments, or of what else has a body.
    fn fn_path(&mut self, def: DefId, args: &Args) -> Res<String> {
        let own = |s: &mut Self, parents: usize| -> Res<String> {
            let Some(decl) = s.fn_decl(s.def(def)).map(|d| d.generics.clone()) else {
                return Ok(String::new());
            };
            let scope = Rc::clone(&s.def_info(def)?.scope);
            s.arg_names((&decl, &scope), args, parents, &[])
        };
        let kind = self.def(def);
        let name = self.item_name(kind).0;
        Ok(match kind {
            Def::Ctor(adt, variant) => {
                let decl = self.adt_decl(adt)?;
                let ty = self.tys.mk(TyKind::Adt(adt, Rc::clone(args)));
                let mut path = self.complete_name(ty)?;
                if let GenericTypeKind::Adt {
                    body: AdtBody::Enum(variants),
                    ..
                } = &decl.kind
                {
                    path = format!("{path}::{}", variants[variant as usize].name);
                }
                path + "::{{constructor}}"
            }
            Def::Inherent(i, _) => {
                let info = self.inherent_impl(i)?;
                let ty = self.instance_ty(info.self_ty, args)?;
                let own = own(self, info.generics.params.len())?;
                format!("{}::{name}{own}", self.complete_name(ty)?)
            }
            Def::ImplItem(i, _) => {
                let info = self.trait_impl(i)?;
                let ty = self.instance_ty(info.self_ty, args)?;
                let own = own(self, info.generics.params.len())?;
                let of = match &info.trait_ref {
                    Some(tr) => {
                        let list = self.instance_args(&tr.args, args)?;
                        self.trait_path(tr.trait_id)
                            + &self.trait_arg_names(tr.trait_id, &list, &[])?
                    }
                    None => String::from("_"),
                };
                format!("<{} as {of}>::{name}{own}", self.complete_name(ty)?)
            }
            Def::Trait(t, _) => {
                let count = self.trait_info(t)?.generics.params.len();
                let own = own(self, count)?;
                let of = self.trait_path(t) + &self.trait_arg_names(t, args, &[])?;
                let ty = args[0].ty().unwrap_or(self.tys.unit);
                format!("<{} as {of}>::{name}{own}", self.complete_name(ty)?)
            }
            _ => {
                let mod_id = self.def_info(def)?.scope.mod_id;
                self.item_path(mod_id, &name) + &own(self, 0)?
            }
        })
    }

    pub(super) fn item_path(&self, mod_id: usize, name: &str) -> String {
        let name = &*names::spelled(names::written(name));
        if self.is_library(self.crate_of(mod_id)) {
            let module = &self.modules[mod_id];
            match (&module.owner, module.parent) {
                (BlockOwner::Item(f), Some(parent)) => {
                    return format!("{}::{name}", self.item_path(parent, f));
                }
                (BlockOwner::Method { ty, name: f, .. }, Some(parent)) => {
                    return format!("{}::{f}::{name}", self.item_path(parent, ty));
                }
                (BlockOwner::Nothing, Some(parent)) if module.is_transparent_scope => {
                    return self.item_path(parent, name);
                }
                _ => {}
            }
            let module = &module.path_prefix;
            let module = module.strip_prefix("core").unwrap_or(module);
            let module = module.strip_prefix("::").unwrap_or(module);
            let module: Vec<_> = module.split("::").map(names::spelled).collect();
            return library_path(&module.join("::"), name);
        }
        format!("{}::{name}", self.scope_path(mod_id))
    }

    /// The path of the module `mod_id`, or of what has the block that is this scope.
    fn scope_path(&self, mod_id: usize) -> String {
        let module = &self.modules[mod_id];
        let Some(parent) = module.parent else {
            return self.crate_of(mod_id).name.clone();
        };
        let outer = self.scope_path(parent);
        match &module.owner {
            BlockOwner::Item(name) => format!("{outer}::{name}"),
            BlockOwner::Method { ty, of_trait, name } => {
                let ty = format!("{outer}::{ty}");
                match of_trait {
                    None => format!("{ty}::{name}"),
                    Some(path) => {
                        let of = self.resolve_trait_path(path, parent).map(|t| {
                            let declared = &self.traits[t.0 as usize].decl.generics;
                            let lifetimes = declared.lifetimes.iter().map(|_| "'_");
                            let args = lifetimes.chain(declared.params.iter().map(|_| "_"));
                            let args: Vec<&str> = args.collect();
                            match args.is_empty() {
                                true => self.trait_path(t),
                                false => format!("{}<{}>", self.trait_path(t), args.join(", ")),
                            }
                        });
                        format!("<{ty} as {}>::{name}", of.unwrap_or_default())
                    }
                }
            }
            BlockOwner::Nothing if module.is_transparent_scope => outer,
            BlockOwner::Nothing => {
                let own = module.path_prefix.rsplit("::").next().unwrap_or_default();
                format!("{outer}::{own}")
            }
        }
    }
}

fn length(c: Const) -> String {
    match c {
        Const::Value(n) => format!("{n}"),
        _ => String::from("_"),
    }
}
