//! Whether a trait impl has the items that its trait declares, with the same types.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::{Sema, TraitId};
use super::body::RevealOpaque;
use super::defs::{Def, Generics, Param, Res};
use super::lifetimes::LtPred;
use super::select::Cx;
use super::ty::{Arg, Const, Folder, HAS_PARAM, Memo, Ty, TyKind, TyTable};
use crate::rust::ast::{FnDecl, FnParam, GenericParam, GenericParams, Item, ItemKind, TraitItem};
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Const,
    Method,
    Type,
}

impl Kind {
    fn noun(self) -> &'static str {
        match self {
            Kind::Const => "const",
            Kind::Method => "method",
            Kind::Type => "type",
        }
    }
}

fn in_trait(item: &TraitItem) -> (Kind, &str) {
    match item {
        TraitItem::Fn(f) => (Kind::Method, &f.name),
        TraitItem::Type { name, .. } => (Kind::Type, name),
        TraitItem::Const { name, .. } => (Kind::Const, name),
    }
}

fn has_default(item: &TraitItem) -> bool {
    match item {
        TraitItem::Fn(f) => f.body.is_some(),
        TraitItem::Type { default, .. } => default.is_some(),
        TraitItem::Const { default, .. } => default.is_some(),
    }
}

fn in_impl(item: &Item) -> Option<(Kind, &str)> {
    match &item.kind {
        ItemKind::Fn(f) => Some((Kind::Method, &f.name)),
        ItemKind::TypeAlias(a) => Some((Kind::Type, &a.name)),
        ItemKind::Const(c) => Some((Kind::Const, &c.name)),
        _ => None,
    }
}

fn error(span: Span, message: String) -> RustError {
    RustError::new(Phase::Sema, span, message)
}

fn count(n: usize, noun: &str) -> String {
    let plural = if n == 1 { "" } else { "s" };
    format!("{n} {noun}{plural}")
}

/// The place of the parameter `i` in the declaration, or of the result after all of them.
fn type_span(f: &FnDecl, i: usize) -> Span {
    match (f.params.get(i), &f.ret) {
        (Some(FnParam::SelfParam { span, .. } | FnParam::Variadic { span, .. }), _) => *span,
        (Some(FnParam::Typed { ty, .. }), _) => ty.span,
        (None, Some(ret)) if i == f.params.len() => ret.span,
        (None, _) => f.span,
    }
}

/// Looks for the parameters that a method declares, which follow those of its trait.
struct OwnParams {
    of_trait: u32,
    found: bool,
    memo: Memo,
}

impl Folder for OwnParams {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        let TyKind::Param(i, _) = *table.kind(ty) else {
            return None;
        };
        self.found |= i >= self.of_trait;
        Some(ty)
    }

    fn konst(&mut self, c: Const) -> Const {
        self.found |= matches!(c, Const::Param(i, _) if i >= self.of_trait);
        c
    }

    fn flags(&self) -> u8 {
        HAS_PARAM
    }

    fn memo(&mut self) -> &mut Memo {
        &mut self.memo
    }
}

/// An item of an impl whose generic parameters are compared with those that its trait declares.
struct Compared<'a> {
    what: &'a str,
    name: &'a str,
    generics: &'a GenericParams,
    /// The place of the parameters if there are none.
    span: Span,
}

impl Compared<'_> {
    /// Whether the constants that it has for parameters have the types that the trait declares.
    fn check_types(&self, own: &[Param], declared: &[Param], trait_name: &str) -> Res<()> {
        let mut pairs = own.iter().zip(declared);
        let Some(i) = pairs.position(|(p, t)| p.const_ty() != t.const_ty()) else {
            return Ok(());
        };
        let Self { what, name, .. } = self;
        let span = self.generics.get(i).map_or(self.span, GenericParam::span);
        let message = format!(
            "{what} `{name}` has an incompatible generic parameter for trait `{trait_name}`"
        );
        Err(error(span, message))
    }

    /// Whether it has as many parameters for types and for constants as the item of the trait.
    fn check(&self, own: [usize; 2], declared: [usize; 2], trait_name: &str) -> Res<()> {
        let Self { what, name, .. } = self;
        let is_same_count = own.iter().sum::<usize>() == declared.iter().sum();
        for (i, noun) in ["type parameter", "const parameter"]
            .into_iter()
            .enumerate()
        {
            if own[i] == declared[i] {
                continue;
            }
            let span = self.generics.first().map_or(self.span, |g| match g {
                GenericParam::Type(t) => t.span,
                GenericParam::Const(c) => c.span,
            });
            let (n, expected) = (count(own[i], noun), count(declared[i], noun));
            let message = match is_same_count {
                true => format!(
                    "{what} `{name}` has an incompatible generic parameter for trait \
                     `{trait_name}`"
                ),
                false => {
                    format!("{what} `{name}` has {n} but its trait declaration has {expected}")
                }
            };
            return Err(error(span, message));
        }
        Ok(())
    }
}

impl Sema {
    /// The items of the trait impl `idx` that its trait does not have, or else those that are
    /// missing, or else those that differ from the trait's.
    pub(super) fn check_impl_items(&mut self, idx: usize) -> Vec<RustError> {
        let (block, trait_id) = (&self.trait_impls[idx].block, self.trait_impls[idx].trait_id);
        let (block, Some(trait_id)) = (Rc::clone(block), trait_id) else {
            return Vec::new();
        };
        let decl = Rc::clone(&self.traits[trait_id.0 as usize].decl);
        let written = block.trait_path.as_ref();
        let trait_name = written.map_or_else(String::new, |(path, _)| names::path(path));
        let items = block.items.iter().enumerate();
        let items = items.filter_map(|(k, item)| Some((k, item, in_impl(item)?)));
        let mut errors = Vec::new();
        let mut same = Vec::new();
        for (k, item, (kind, name)) in items {
            if block.is_negative {
                let message = "negative impls cannot have any items".into();
                return alloc::vec![error(item.span, message)];
            }
            if let Some(t) = decl.items.iter().position(|t| in_trait(t) == (kind, name)) {
                same.push((k, t));
                continue;
            }
            let is_other = decl.items.iter().any(|t| in_trait(t).1 == name);
            let kind = kind.noun();
            let message = match is_other {
                true => format!(
                    "item `{name}` is an associated {kind}, which doesn't match its trait \
                     `{trait_name}`"
                ),
                false => format!("{kind} `{name}` is not a member of trait `{trait_name}`"),
            };
            errors.push(error(item.span, message));
        }
        if errors.is_empty() && !block.is_negative && !block.is_default {
            let missing = self.missing_items(idx, trait_id);
            if !missing.is_empty() {
                let names = missing.join("`, `");
                let message = format!("not all trait items implemented, missing: `{names}`");
                let mut error = error(block.span, message);
                let items = decl
                    .items
                    .iter()
                    .filter(|t| missing.contains(&in_trait(t).1.into()));
                for item in items.take(3) {
                    let help = format!("`{}` is declared here", in_trait(item).1);
                    error = error.with_note(item.span(), help);
                }
                errors.push(error);
            }
        }
        errors.extend(self.check_replaced(idx));
        if errors.is_empty() {
            for (k, t) in same {
                let compared = self.compare_items((idx, k as u32), (trait_id, t as u32));
                errors.extend(compared.err().map(|e| e.or_at(block.items[k].span)));
            }
        }
        errors
    }

    /// The items without a default that neither the impl nor one that it specializes has.
    fn missing_items(&mut self, idx: usize, trait_id: TraitId) -> Vec<String> {
        let decl = Rc::clone(&self.traits[trait_id.0 as usize].decl);
        let block = Rc::clone(&self.trait_impls[idx].block);
        let header = self.trait_impl(idx).ok().and_then(|i| {
            let tr = i.trait_ref.clone()?;
            Some((tr, Rc::clone(&i.preds)))
        });
        let Some((tr, preds)) = header else {
            return Vec::new();
        };
        let is_unsized = Cx::new(self, &preds).is_never_sized(tr.self_ty());
        let mut missing = Vec::new();
        for (t, item) in decl.items.iter().enumerate() {
            let of_trait = in_trait(item);
            let is_here = block.items.iter().any(|i| in_impl(i) == Some(of_trait));
            if is_here || has_default(item) {
                continue;
            }
            let (_, name) = of_trait;
            // A type without a size needs no methods that are for types with one.
            let def = Def::Trait(trait_id, t as u32);
            if is_unsized && self.needs_sized_self(def) {
                continue;
            }
            if self.inherited(idx, name).is_none() {
                missing.push(name.into());
            }
        }
        missing
    }

    fn needs_sized_self(&mut self, def: Def) -> bool {
        let id = self.def_id(def);
        self.def_info(id)
            .is_ok_and(|info| self.asks_for_size(&info.preds))
    }

    /// Whether the item `ours` of an impl has the type of the item `theirs` of its trait.
    fn compare_items(&mut self, ours: (usize, u32), theirs: (TraitId, u32)) -> Res<()> {
        let decl = Rc::clone(&self.traits[theirs.0.0 as usize].decl);
        let block = Rc::clone(&self.trait_impls[ours.0].block);
        match (
            &block.items[ours.1 as usize].kind,
            &decl.items[theirs.1 as usize],
        ) {
            (ItemKind::Fn(f), TraitItem::Fn(of_trait)) => {
                self.compare_fns((ours, f), (theirs, of_trait), &decl.name)
            }
            (ItemKind::Const(c), TraitItem::Const { name, .. }) => {
                let (mut cx, sigs) = self.signatures(ours, theirs)?;
                let [(_, expected), (_, found)] = sigs;
                match cx.unify(expected, found) && cx.solve().is_ok() {
                    true => Ok(()),
                    false => {
                        let message = format!(
                            "implemented const `{name}` has an incompatible type for trait"
                        );
                        Err(error(c.ty.span, message))
                    }
                }
            }
            (ItemKind::TypeAlias(a), TraitItem::Type { name, generics, .. }) => {
                let span = block.items[ours.1 as usize].span;
                let what = "associated type";
                let of = Compared {
                    what,
                    name,
                    generics: &a.generics,
                    span,
                };
                let counts = |g: &GenericParams| {
                    let types = g.iter().filter(|p| matches!(p, GenericParam::Type(_)));
                    let types = types.count();
                    [types, g.len() - types]
                };
                of.check(counts(&a.generics), counts(generics), &decl.name)?;
                if a.generics.lifetimes.len() == generics.lifetimes.len() {
                    let item = self.def_id(Def::ImplItem(ours.0, ours.1));
                    let own = self.def_lifetimes(item)?;
                    let info = self.def_info(item)?;
                    let args = self.args_of_trait(ours, &info.generics)?;
                    let name = self.tys.symbol(name);
                    let (_, scope) = self.assoc_scope(theirs.0, name)?;
                    let of_trait = &scope.generics.params[scope.generics.parent..];
                    let of_impl = &info.generics.params[info.generics.parent..];
                    of.check_types(of_impl, of_trait, &decl.name)?;
                    if let Some(tr) = self.trait_impl(ours.0)?.trait_ref.clone()
                        && let Some(why) = self.exposed_part(info.sig.ret, &tr)
                    {
                        return Err(error(a.ty.span, why));
                    }
                    let declared = self.trait_clauses(theirs.0, Some(name))?;
                    let declared = (declared.own().0, &args[..]);
                    return self.compare_bounds(ours.0, own.demands.own().0, declared);
                }
                let first = a.generics.lifetimes.first();
                let span = first.map_or(span, |l| l.lifetime.span);
                let message = format!(
                    "lifetime parameters or bounds on {what} `{name}` do not match the trait \
                     declaration"
                );
                Err(error(span, message))
            }
            _ => Ok(()),
        }
    }

    fn compare_fns(
        &mut self,
        (ours, f): ((usize, u32), &FnDecl),
        (theirs, of_trait): ((TraitId, u32), &FnDecl),
        trait_name: &str,
    ) -> Res<()> {
        let name = &f.name;
        match (of_trait.has_self(), f.has_self()) {
            (false, true) => {
                let form = self.self_form(Def::ImplItem(ours.0, ours.1))?;
                let message = format!(
                    "method `{name}` has a `{form}` declaration in the impl, but not in the trait"
                );
                return Err(error(f.span, message));
            }
            (true, false) => {
                let form = self.self_form(Def::Trait(theirs.0, theirs.1))?;
                let message = format!(
                    "method `{name}` has a `{form}` declaration in the trait, but not in the impl"
                );
                return Err(error(f.span, message));
            }
            _ => {}
        }
        let of = Compared {
            what: match f.has_self() {
                true => "method",
                false => "associated function",
            },
            name,
            generics: &f.generics,
            // Without parameters, the place where they would be.
            span: f.name_span.end_of(0),
        };
        let (own, declared) = (
            self.def_id(Def::ImplItem(ours.0, ours.1)),
            self.def_id(Def::Trait(theirs.0, theirs.1)),
        );
        let (own, declared) = (self.def_info(own)?, self.def_info(declared)?);
        let counts = |g: &Generics| {
            let own = &g.params[g.parent..];
            let consts = own.iter().filter(|p| p.const_ty().is_some()).count();
            [own.len() - consts, consts]
        };
        of.check(
            counts(&own.generics),
            counts(&declared.generics),
            trait_name,
        )?;
        let of_impl = &own.generics.params[own.generics.parent..];
        let of_trait = &declared.generics.params[declared.generics.parent..];
        of.check_types(of_impl, of_trait, trait_name)?;
        let is_other = |(p, t): (&Param, &Param)| p.is_implicit != t.is_implicit;
        // Callers can state the arguments of parameters with names only.
        if let Some(i) = of_impl.iter().zip(of_trait).position(is_other) {
            let span = match f.generics.get(i) {
                Some(GenericParam::Type(t)) => t.span,
                _ => f.name_span,
            };
            let message = format!("method `{name}` has incompatible signature for trait");
            return Err(error(span, message));
        }
        let (n, expected) = (own.sig.params.len(), declared.sig.params.len());
        if n != expected {
            let n = count(n, "parameter");
            let message = format!(
                "method `{name}` has {n} but the declaration in trait `{trait_name}::{name}` has \
                 {expected}"
            );
            return Err(error(type_span(f, 0), message));
        }
        let incompatible = |span| {
            error(
                span,
                format!("method `{name}` has an incompatible type for trait"),
            )
        };
        if own.sig.call != declared.sig.call {
            return Err(incompatible(f.span));
        }
        let args = self.args_of_trait(ours, &own.generics)?;
        let item = self.def_id(Def::ImplItem(ours.0, ours.1));
        let like = self.def_id(Def::Trait(theirs.0, theirs.1));
        let (of_item, of_like) = (self.def_lifetimes(item)?, self.def_lifetimes(like)?);
        let declared_bounds = of_like.demands.own().0;
        self.compare_bounds(ours.0, of_item.demands.own().0, (declared_bounds, &args))?;
        let (mut cx, sigs) = self.signatures(ours, theirs)?;
        let [(expected, _), (found, found_ret)] = sigs;
        // An `impl Trait` type in the result is for the impl to choose.
        let hidden: Vec<Ty> = declared.opaques.iter().map(|_| cx.fresh()).collect();
        let mut chosen = RevealOpaque::new(like, hidden);
        let expected_ret = cx.sema.tys.subst(declared.sig.ret, &args);
        let expected_ret = cx.sema.tys.fold(expected_ret, &mut chosen);
        let expected_ret = cx.normalize(expected_ret);
        let params = expected.into_iter().zip(found).enumerate();
        for (i, (expected, found)) in params.chain([(n, (expected_ret, found_ret))]) {
            if !cx.unify(expected, found) || cx.solve().is_err() {
                return Err(incompatible(type_span(f, i)));
            }
        }
        cx.span = type_span(f, n);
        for p in declared.opaques.iter().flat_map(|bounds| bounds.iter()) {
            let p = p.subst(&mut cx.sema.tys, &args);
            let p = p.fold(&mut cx.sema.tys, &mut chosen);
            let p = cx.normalize_goal(&p);
            cx.require(p, 0);
        }
        cx.solve()
    }

    /// The first parameter of a method, as messages have it.
    fn self_form(&mut self, def: Def) -> Res<String> {
        let of_impl = match def {
            Def::ImplItem(idx, _) => Some(self.trait_impl(idx)?.self_ty),
            _ => None,
        };
        let id = self.def_id(def);
        let ty = self.def_info(id)?.sig.params[0];
        let is_self = |ty: Ty| match of_impl {
            Some(own) => ty == own,
            None => matches!(self.tys.kind(ty), TyKind::Param(0, _)),
        };
        Ok(match *self.tys.kind(ty) {
            _ if is_self(ty) => "self".into(),
            TyKind::Ref(true, to) if is_self(to) => "&mut self".into(),
            TyKind::Ref(false, to) if is_self(to) => "&self".into(),
            _ => format!("self: {}", self.show_ty(ty)),
        })
    }

    /// The bounds `own` of an item of the impl have to follow from those of the impl and from
    /// `declared`, which the trait has for the same item: whoever uses that knows no others.
    /// `args` are the arguments of the trait's item.
    fn compare_bounds(
        &mut self,
        idx: usize,
        own: &[LtPred],
        (declared, args): (&[LtPred], &[Arg]),
    ) -> Res<()> {
        if own.is_empty() {
            return Ok(());
        }
        let mut known = self.trait_impl(idx)?.preds.to_vec();
        let declared = declared.iter();
        known.extend(declared.map(|p| p.pred.subst(&mut self.tys, args)));
        let mut cx = Cx::new(self, &known);
        for p in own {
            cx.span = p.span;
            let goal = cx.normalize_goal(&p.pred);
            cx.require(goal, 0);
            if cx.solve().is_err() {
                let message = String::from("impl has stricter requirements than trait");
                return Err(error(p.span, message));
            }
        }
        Ok(())
    }

    /// The arguments of the trait's item in the parameters `own` of the impl's item.
    fn args_of_trait(&mut self, ours: (usize, u32), own: &Generics) -> Res<Vec<Arg>> {
        let header = self.trait_impl(ours.0)?.trait_ref.clone();
        let mut args = header.map_or_else(Vec::new, |tr| tr.args.to_vec());
        let identity = own.identity(&mut self.tys);
        args.extend_from_slice(&identity[own.parent..]);
        Ok(args)
    }

    /// The parameters and the results that the trait and the impl declare, in the parameters of
    /// the impl's item.
    #[allow(clippy::type_complexity)]
    fn signatures(
        &mut self,
        ours: (usize, u32),
        theirs: (TraitId, u32),
    ) -> Res<(Cx<'_>, [(Vec<Ty>, Ty); 2])> {
        let own = self.def_id(Def::ImplItem(ours.0, ours.1));
        let declared = self.def_id(Def::Trait(theirs.0, theirs.1));
        let (own, declared) = (self.def_info(own)?, self.def_info(declared)?);
        let args = self.args_of_trait(ours, &own.generics)?;
        let identity = own.generics.identity(&mut self.tys);
        let of_trait = args.len() - (identity.len() - own.generics.parent);
        // The bounds of the trait's method on its own parameters hold in the impl as well.
        let mut preds = own.preds.to_vec();
        for p in declared.preds.iter() {
            let (of_trait, memo) = (of_trait as u32, Memo::default());
            let mut own = OwnParams {
                of_trait,
                found: false,
                memo,
            };
            p.fold(&mut self.tys, &mut own);
            if own.found {
                preds.push(p.subst(&mut self.tys, &args));
            }
        }
        let mut cx = Cx::new(self, &preds);
        let expected = cx.instantiate_sig(&declared.sig, &args);
        let found = cx.instantiate_sig(&own.sig, &identity);
        Ok((cx, [expected, found]))
    }
}

#[cfg(test)]
mod tests {
    use alloc::rc::Rc;
    use alloc::vec::Vec;

    use crate::rust::sema::{Sema, SemaConfig};
    use crate::rust::{CompileOptions, parse_source};

    #[test]
    fn the_impls_of_the_bundled_library_have_the_items_of_their_traits() {
        let graph = parse_source("fn main() {}", &CompileOptions::default()).unwrap();
        let mut sema = Sema::new(Rc::clone(&graph.sources), SemaConfig::default());
        sema.declare_items(graph).unwrap();
        let impls = 0..sema.trait_impls.len();
        let errors: Vec<_> = impls.flat_map(|i| sema.check_impl_items(i)).collect();
        let errors: Vec<_> = errors.iter().map(|e| e.render(&sema.sources)).collect();
        assert!(errors.is_empty(), "{} errors: {errors:#?}", errors.len());
    }
}
