//! Whether declarations keep the bounds of what they name.
//!
//! An item is declared for all arguments that fulfill its bounds. Its declaration can rely on
//! them, and whatever names the item has to fulfill them.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::generics::GenericTypeKind;
use super::super::{Sema, TraitId};
use super::defs::{AdtKind, Def, DefId, Res, Scope};
use super::lower::Lower;
use super::select::{Cx, Holds};
use super::ty::{AdtId, Arg, HAS_PARAM, Pred, Ty, TyKind};
use crate::rust::ast::{
    Bound, FnParam, GenericParam, ItemKind, TraitItem, TypeExpr, TypePart, WherePredicate,
};
use crate::rust::diag::RustError;
use crate::rust::span::Span;

/// The check of one declaration, in which its own bounds hold.
struct Check<'a> {
    cx: Cx<'a>,
    errors: Vec<RustError>,
}

impl<'a> Check<'a> {
    fn new(sema: &'a mut Sema, preds: &[Pred], mod_id: usize) -> Self {
        let krate = Rc::clone(sema.crate_of(mod_id));
        let mut cx = Cx::new(sema, preds);
        cx.krate = Some(krate);
        let errors = Vec::new();
        Self { cx, errors }
    }

    /// Checks what `f` requires, which the source writes at `span`.
    fn at(&mut self, span: Span, f: impl FnOnce(&mut Cx<'a>) -> Res<()>) {
        let cx = &mut self.cx;
        cx.span = span;
        let result = f(cx).and_then(|()| cx.solve());
        let result = result.and_then(|()| cx.check_sized());
        cx.pending.clear();
        cx.waiting.clear();
        cx.sized.clear();
        self.errors.extend(result.err().map(|e| e.or_at(span)));
    }

    fn ty(&mut self, ty: Ty, span: Span) {
        self.at(span, |cx| cx.well_formed(ty));
    }

    /// The type `ty`, which the source writes as `te`. An error is about the innermost part
    /// of it that has one.
    fn written(&mut self, scope: &Rc<Scope>, ty: Ty, te: &TypeExpr) {
        let first = self.errors.len();
        self.ty(ty, te.span);
        if self.errors.len() == first {
            return;
        }
        let mut parts = Vec::new();
        te.any(&mut |part| {
            if let TypePart::Type(t) = part {
                parts.push(t.clone());
            }
            false
        });
        let is_inside = |a: Span, b: Span| a != b && b.start() <= a.start() && a.end() <= b.end();
        let mut found = self.errors.split_off(first);
        for part in parts {
            if !is_inside(part.span, found[0].span) {
                continue;
            }
            if let Ok(ty) = Lower::new(self.cx.sema, scope).ty(&part) {
                self.ty(ty, part.span);
            }
            if self.errors.len() > first {
                found = self.errors.split_off(first);
            }
        }
        self.errors.append(&mut found);
    }

    fn sized(&mut self, ty: Ty, span: Span) {
        self.at(span, |cx| {
            cx.require_sized(ty);
            Ok(())
        });
    }

    fn holds(&mut self, p: &Pred, span: Span) {
        self.at(span, |cx| {
            let p = cx.normalize_goal(p);
            cx.require(p, 0);
            Ok(())
        });
    }

    /// The parameters and the where clause of a declaration.
    fn generics(&mut self, scope: &Rc<Scope>, params: &[GenericParam], clause: &[WherePredicate]) {
        for p in params {
            if let GenericParam::Type(p) = p {
                let ty = Lower::new(self.cx.sema, scope).param(&p.name, p.span);
                self.bounds(scope, ty, &p.bounds, false);
            }
        }
        for w in clause {
            let ty = Lower::new(self.cx.sema, scope).ty(&w.ty);
            if let Ok(ty) = ty {
                self.written(scope, ty, &w.ty);
            }
            let first = self.errors.len();
            self.bounds(scope, ty, &w.bounds, !w.has_lifetime);
            // One that never holds is an error of the whole predicate.
            for e in &mut self.errors[first..] {
                e.span = w.ty.span.merge(e.span);
            }
        }
    }

    /// The bounds of `ty`. If they `can_be_global`, those without parameters have to hold.
    fn bounds(&mut self, scope: &Rc<Scope>, ty: Res<Ty>, bounds: &[Bound], can_be_global: bool) {
        // The signature has the errors of the bounds themselves.
        let Ok(ty) = ty else { return };
        for b in bounds {
            let span = match b {
                Bound::Trait(b) => b.span,
                Bound::Fn(b) => b.span,
                Bound::Relaxed(_) => continue,
            };
            let mut preds = Vec::new();
            let lowered = Lower::new(self.cx.sema, scope).bounds(ty, [b], &mut preds);
            if lowered.is_err() {
                continue;
            }
            for p in &preds {
                self.at(span, |cx| cx.well_formed_bound(p));
                if can_be_global && !p.has(&self.cx.sema.tys, HAS_PARAM) {
                    self.global_bound(p, span);
                }
            }
        }
    }

    /// A bound without parameters holds for every use of the item or for none.
    fn global_bound(&mut self, p: &Pred, span: Span) {
        let krate = self.cx.krate.clone();
        let mut cx = Cx::new(self.cx.sema, &[]);
        (cx.krate, cx.span) = (krate, span);
        let p = cx.normalize_goal(p);
        if cx.holds(&p, 0) == Holds::No {
            cx.require(p, 0);
            let result = cx.solve();
            self.errors.extend(result.err());
        }
    }
}

impl Cx<'_> {
    /// Requires what the declarations of the items in the bound demand of their arguments.
    fn well_formed_bound(&mut self, p: &Pred) -> Res<()> {
        match p {
            Pred::Trait(tr) => {
                let types = tr.args.iter().filter_map(Arg::ty);
                types.into_iter().try_for_each(|t| self.well_formed(t))?;
                let preds = self.sema.trait_preds(tr.trait_id)?;
                self.require_all(&preds, &tr.args);
                Ok(())
            }
            Pred::Proj(_, ty) => self.well_formed(*ty),
            Pred::Fn(f) => {
                let mut types = f.params.iter().chain([&f.ret]);
                types.try_for_each(|&t| self.well_formed(t))
            }
        }
    }
}

impl Sema {
    /// What the trait demands of its arguments, except for its supertraits.
    fn trait_preds(&mut self, tid: TraitId) -> Res<Rc<[Pred]>> {
        if let Some(p) = self.defs.trait_preds.get(&tid) {
            return Ok(Rc::clone(p));
        }
        let info = self.trait_info(tid)?;
        let mut preds = self.preds_of(&info.scope)?.to_vec();
        preds.retain(|p| {
            !matches!(p, Pred::Trait(tr) if tr.trait_id == tid
                && matches!(self.tys.kind(tr.self_ty()), TyKind::Param(0, _)))
        });
        let preds: Rc<[Pred]> = preds.into();
        self.defs.trait_preds.insert(tid, Rc::clone(&preds));
        Ok(preds)
    }

    /// Whether a struct can have instances that end in a type without a size.
    pub(in crate::rust::sema) fn has_open_end(&mut self, id: AdtId) -> Res<bool> {
        let AdtId::Generic(gid) = id else {
            return Ok(false);
        };
        if let Some(&known) = self.open_ends.get(&gid) {
            return Ok(known);
        }
        let info = self.adt_info(id)?;
        let last = info.variants.last().and_then(|v| v.fields.last());
        let is_open = match last.filter(|_| info.kind == AdtKind::Struct) {
            Some(last) if self.tys.has(last.ty, HAS_PARAM) => {
                let preds = self.adt_preds(id)?;
                Cx::new(self, &preds).is_unsized(last.ty)
            }
            _ => false,
        };
        self.open_ends.insert(gid, is_open);
        Ok(is_open)
    }

    /// The errors in the types that the struct, enum, or union `id` declares.
    pub(super) fn check_type_declaration(&mut self, id: AdtId) -> Vec<RustError> {
        let parts = |s: &mut Self| {
            let decl = s.adt_decl(id)?;
            let scope = s.decl_scope(id, &decl)?;
            Ok((s.adt_info(id)?, s.adt_preds(id)?, scope, decl))
        };
        let result: Res<_> = parts(self);
        let Ok((info, preds, scope, decl)) = result else {
            return Vec::new();
        };
        let mut check = Check::new(self, &preds, decl.mod_id);
        if let GenericTypeKind::Adt { where_clause, .. } = &decl.kind {
            check.generics(&scope, &decl.generics, where_clause);
        }
        for (v, declared) in info.variants.iter().zip(decl.variants()) {
            let last = v.fields.len().saturating_sub(1);
            for (i, (f, declared)) in v.fields.iter().zip(declared.fields).enumerate() {
                check.written(&scope, f.ty, declared.ty);
                if info.kind != AdtKind::Struct || i != last {
                    check.sized(f.ty, declared.ty.span);
                }
            }
        }
        check.errors
    }

    /// The errors in the types that the function, constant, or static `id` declares.
    pub(super) fn check_signature(&mut self, id: DefId) -> Vec<RustError> {
        let def = self.def(id);
        let Ok(info) = self.def_info(id) else {
            return Vec::new();
        };
        let decl = self.fn_decl(def).cloned();
        let value = self.value_type(def).cloned();
        let whole = self.item_name(def).1;
        let mut check = Check::new(self, &info.preds, info.scope.mod_id);
        let Some(decl) = decl else {
            if let Some(te) = value {
                check.written(&info.scope, info.sig.ret, &te);
                match def {
                    Def::Static(_) => check.sized(info.sig.ret, whole),
                    Def::Const(_) => check.sized(info.sig.ret, te.span),
                    // The body has the errors of the value of an associated constant.
                    _ => {}
                }
            }
            return check.errors;
        };
        check.generics(&info.scope, &decl.generics, &decl.where_clause);
        for (&ty, p) in info.sig.params.iter().zip(decl.params.iter()) {
            match p {
                FnParam::SelfParam { span, .. } => check.ty(ty, *span),
                FnParam::Typed { ty: te, .. } => check.written(&info.scope, ty, te),
                FnParam::Variadic { .. } => {}
            }
        }
        if let Some(te) = &decl.ret {
            check.written(&info.scope, info.sig.ret, te);
        }
        check.errors
    }

    /// The type that a constant or a static declares.
    fn value_type(&self, def: Def) -> Option<&TypeExpr> {
        fn of_item(kind: &ItemKind) -> Option<&TypeExpr> {
            match kind {
                ItemKind::Const(c) => Some(&c.ty),
                _ => None,
            }
        }
        match def {
            Def::Const(id) => Some(&self.constants.item(id).1.ty),
            Def::Static(id) => Some(&self.constants.static_item(id).1.ty),
            Def::Inherent(i, k) => of_item(&self.generic_impls[i].block.items[k as usize].kind),
            Def::ImplItem(i, k) => of_item(&self.trait_impls[i].block.items[k as usize].kind),
            Def::Trait(t, k) => match &self.traits[t.0 as usize].decl.items[k as usize] {
                TraitItem::Const { ty, .. } => Some(ty),
                _ => None,
            },
            _ => None,
        }
    }

    /// The errors in the header of the inherent impl `idx`.
    pub(super) fn check_inherent_header(&mut self, idx: usize) -> Vec<RustError> {
        let Ok(info) = self.inherent_impl(idx) else {
            return Vec::new();
        };
        let block = Rc::clone(&self.generic_impls[idx].block);
        let mut check = Check::new(self, &info.preds, info.scope.mod_id);
        check.generics(&info.scope, &block.generics, &block.where_clause);
        check.written(&info.scope, info.self_ty, &block.target);
        check.errors
    }

    /// The bounds of the trait that the trait impl `idx` does not fulfill, and the errors in
    /// the types that it names.
    pub(super) fn check_trait_header(&mut self, idx: usize) -> Vec<RustError> {
        let parts = |s: &mut Self| {
            let info = s.trait_impl(idx).ok()?;
            let tr = info.trait_ref.clone()?;
            let of_trait = s.trait_info(tr.trait_id).ok()?;
            let preds = s.trait_preds(tr.trait_id).ok()?;
            Some((info, tr, of_trait, preds))
        };
        let Some((info, tr, of_trait, preds)) = parts(self) else {
            return Vec::new();
        };
        let block = Rc::clone(&self.trait_impls[idx].block);
        if block.is_negative {
            return Vec::new();
        }
        let mod_id = info.scope.mod_id;
        let mut check = Check::new(self, &info.preds, mod_id);
        check.generics(&info.scope, &block.generics, &block.where_clause);
        check.written(&info.scope, info.self_ty, &block.target);
        for ty in tr.args[1..].iter().filter_map(Arg::ty) {
            check.ty(ty, block.trait_span);
        }
        for p in of_trait.supers.iter().chain(preds.iter()) {
            let p = p.subst(&mut check.cx.sema.tys, &tr.args);
            let is_about_self = p.self_ty(&check.cx.sema.tys) == info.self_ty;
            let span = match is_about_self {
                true => block.target.span,
                false => block.trait_span,
            };
            check.holds(&p, span);
        }
        let mut errors = check.errors;
        for (k, item) in block.items.iter().enumerate() {
            let ItemKind::TypeAlias(a) = &item.kind else {
                continue;
            };
            let id = self.def_id(Def::ImplItem(idx, k as u32));
            let name = self.tys.symbol(&a.name);
            let (Ok(own), Ok(bounds)) = (self.def_info(id), self.assoc_bounds(tr.trait_id, name))
            else {
                continue;
            };
            let Ok(preds) = self.preds_of(&own.scope) else {
                continue;
            };
            let mut args = tr.args.to_vec();
            let identity = own.generics.identity(&mut self.tys);
            args.extend_from_slice(&identity[own.generics.parent..]);
            let mut check = Check::new(self, &preds, mod_id);
            check.written(&own.scope, own.sig.ret, &a.ty);
            for p in bounds.iter() {
                let p = p.subst(&mut check.cx.sema.tys, &args);
                check.holds(&p, a.ty.span);
            }
            errors.append(&mut check.errors);
        }
        errors
    }

    /// The errors in the bounds that the trait `tid` declares.
    pub(super) fn check_trait_declaration(&mut self, tid: TraitId) -> Vec<RustError> {
        let Ok(info) = self.trait_info(tid) else {
            return Vec::new();
        };
        let Ok(preds) = self.preds_of(&info.scope) else {
            return Vec::new();
        };
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let mut check = Check::new(self, &preds, info.scope.mod_id);
        check.generics(&info.scope, &decl.generics, &decl.where_clause);
        let self_ty = Lower::new(check.cx.sema, &info.scope).self_ty(decl.span);
        check.bounds(&info.scope, self_ty, &decl.bounds, false);
        check.errors
    }
}

#[cfg(test)]
mod tests {
    use alloc::rc::Rc;
    use alloc::vec::Vec;

    use crate::rust::sema::{Sema, SemaConfig};
    use crate::rust::{CompileOptions, parse_source};

    #[test]
    fn the_declarations_of_the_bundled_library_keep_their_bounds() {
        let graph = parse_source("fn main() {}", &CompileOptions::default()).unwrap();
        let mut sema = Sema::new(Rc::clone(&graph.sources), SemaConfig::default());
        sema.declare_items(graph).unwrap();
        let errors = sema.check_bounds_of_declarations(|_, _| true);
        let place = |span| sema.sources.place(span).unwrap_or_default();
        let shown = errors.iter().map(|e| (place(e.span), &e.message));
        let shown: Vec<_> = shown.collect();
        assert!(shown.is_empty(), "{shown:#?}");
    }
}
