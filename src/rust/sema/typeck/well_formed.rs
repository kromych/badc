//! Whether declarations keep the bounds of what they name.
//!
//! An item is declared for all arguments that fulfill its bounds. Its declaration can rely on
//! them, and whatever names the item has to fulfill them.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::generics::GenericTypeKind;
use super::super::{Sema, TraitId};
use super::capture::is_copy;
use super::defs::{AdtKind, CtorKind, Def, DefId, ImplInfo, ParamKind, Res, Scope};
use super::infer::{all_parts, parts};
use super::lower::Lower;
use super::select::{Cx, Holds};
use super::ty::{AdtId, Arg, Const, HAS_PARAM, Pred, Ty, TyKind};
use crate::rust::ast::{
    Bound, FnParam, GenericParam, ItemKind, TraitItem, TypeExpr, TypeExprKind, TypePart,
    WherePredicate,
};
use crate::rust::diag::{Phase, RustError};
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

    /// Whether a union can have a field of the type (Reference, `items.union.field-restrictions`).
    fn can_share_memory(&mut self, ty: Ty) -> bool {
        let ty = self.cx.normalize(ty);
        match self.cx.kind(ty) {
            TyKind::Ref(..) | TyKind::Error => true,
            TyKind::Tuple(ts) => ts.iter().all(|&t| self.can_share_memory(t)),
            TyKind::Array(t, _) => self.can_share_memory(t),
            TyKind::Adt(id, _) if Some(id) == self.cx.lang.manually_drop => true,
            _ => is_copy(&mut self.cx, ty),
        }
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
            match p {
                GenericParam::Type(p) => {
                    let ty = Lower::new(self.cx.sema, scope).param(&p.name, p.span);
                    self.bounds(scope, ty, &p.bounds, false);
                }
                GenericParam::Const(p) => self.const_param(scope, &p.ty),
            }
        }
        for w in clause {
            let ty = Lower::new(self.cx.sema, scope).ty(&w.ty);
            if let Ok(ty) = ty {
                self.written(scope, ty, &w.ty);
            }
            let first = self.errors.len();
            self.bounds(scope, ty, &w.bounds, !w.names_lifetime());
            // One that never holds is an error of the whole predicate.
            for e in &mut self.errors[first..] {
                e.span = w.ty.span.merge(e.span);
            }
        }
    }

    /// Only types and traits have defaults for their parameters.
    fn no_defaults(&mut self, params: &[GenericParam]) {
        for p in params {
            let has_default = match p {
                GenericParam::Type(p) => p.default.is_some(),
                GenericParam::Const(p) => p.default.is_some(),
            };
            if has_default {
                let message = "defaults for generic parameters are not allowed here";
                let error = RustError::new(Phase::Sema, p.span(), message);
                self.errors.push(error);
            }
        }
    }

    /// The type of a const parameter (Reference, `items.generics.const.allowed-types`).
    fn const_param(&mut self, scope: &Rc<Scope>, te: &TypeExpr) {
        let Ok(ty) = Lower::new(self.cx.sema, scope).ty(te) else {
            return;
        };
        let kind = self.cx.sema.tys.kind(ty);
        if !matches!(
            kind,
            TyKind::Int(_) | TyKind::Bool | TyKind::Char | TyKind::Error
        ) {
            let ty = self.cx.sema.show_ty(ty);
            let what = "is forbidden as the type of a const generic parameter";
            let message = alloc::format!("`{ty}` {what}");
            self.errors
                .push(RustError::new(Phase::Sema, te.span, message));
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
                Bound::Relaxed(_) | Bound::Outlives(_) | Bound::Captures(_) => continue,
            };
            let mut preds = Vec::new();
            let lowered = Lower::new(self.cx.sema, scope).bounds((ty, &[]), [b], &mut preds);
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
        let mut can_share_memory = true;
        for (v, declared) in info.variants.iter().zip(decl.variants()) {
            let last = v.fields.len().saturating_sub(1);
            if info.kind == AdtKind::Union && v.fields.is_empty() {
                let message = String::from("unions cannot have zero fields");
                let error = RustError::new(Phase::Sema, decl.span, message);
                check.errors.push(error);
            }
            for (i, (f, declared)) in v.fields.iter().zip(declared.fields).enumerate() {
                if v.ctor == CtorKind::Named && v.fields[..i].iter().any(|o| o.name == f.name) {
                    let name = check.cx.sema.tys.name(f.name);
                    let message = alloc::format!("field `{name}` is already declared");
                    let error = RustError::new(Phase::Sema, declared.span, message);
                    check.errors.push(error);
                }
                if info.kind == AdtKind::Union && can_share_memory && !check.can_share_memory(f.ty)
                {
                    can_share_memory = false;
                    let message = "field must implement `Copy` or be wrapped in \
                                   `ManuallyDrop<...>` to be used in a union";
                    let error = RustError::new(Phase::Sema, declared.span, message);
                    check.errors.push(error);
                }
                check.written(&scope, f.ty, declared.ty);
                if info.kind != AdtKind::Struct || i != last {
                    check.sized(f.ty, declared.ty.span);
                }
            }
        }
        let mut errors = check.errors;
        errors.extend(self.check_discriminants(id).err());
        let mut used = Vec::new();
        for i in 0..decl.generics.len() as u32 {
            if self.uses_param(id, i).unwrap_or(true) {
                used.push(i);
            }
        }
        self.constrain(&preds, &mut used);
        for (i, param) in decl.generics.iter().enumerate() {
            let GenericParam::Type(p) = param else {
                continue;
            };
            // An associated type can be known by way of a bound, which its name does not show.
            let has_assoc = |part: TypePart<'_>| match part {
                TypePart::Type(te) => match &te.kind {
                    TypeExprKind::Path { segs, .. } => segs.len() > 1 && segs[0] == p.name,
                    TypeExprKind::Qualified(_) => true,
                    _ => false,
                },
                TypePart::Const(_) | TypePart::Lifetime(_) => false,
            };
            let mut fields = decl.variants().into_iter().flat_map(|v| v.fields);
            if used.contains(&(i as u32)) || fields.any(|f| f.ty.any(&mut |part| has_assoc(part))) {
                continue;
            }
            let is_named = info
                .variants
                .iter()
                .flat_map(|v| &v.fields)
                .any(|f| self.names_param(f.ty, i as u32));
            let how = match is_named {
                true => "only used recursively",
                false => "never used",
            };
            let message = alloc::format!("type parameter `{}` is {how}", p.name);
            errors.push(RustError::new(Phase::Sema, p.span, message));
        }
        errors
    }

    /// Adds to `known` the parameters that the associated types of known ones determine.
    fn constrain(&mut self, preds: &[Pred], known: &mut Vec<u32>) {
        loop {
            let before = known.len();
            for p in preds {
                let (from, to) = match p {
                    Pred::Proj(ty, value) => (alloc::vec![*ty], *value),
                    Pred::Fn(f) => {
                        let from = f.params.iter().chain([&f.callee]);
                        (from.copied().collect(), f.ret)
                    }
                    Pred::Trait(_) => continue,
                };
                let mut needed = Vec::new();
                from.iter()
                    .for_each(|&t| self.tys.params_of(t, &mut needed));
                if needed.iter().all(|i| known.contains(i)) {
                    self.determined_params(to, known);
                }
            }
            if known.len() == before {
                return;
            }
        }
    }

    /// The parameters that the type determines: not those of a projection, which can be the
    /// same type for others.
    fn determined_params(&self, ty: Ty, known: &mut Vec<u32>) {
        let mut inner = Vec::new();
        match self.tys.kind(ty) {
            TyKind::Proj(..) | TyKind::Opaque(..) => return,
            TyKind::Param(i, _) if !known.contains(i) => known.push(*i),
            kind => all_parts(kind, &mut |part| inner.push(part)),
        }
        for part in inner {
            match part {
                Arg::Ty(t) => self.determined_params(t, known),
                Arg::Const(Const::Param(i, _)) if !known.contains(&i) => known.push(i),
                Arg::Const(_) => {}
            }
        }
    }

    /// The errors for the parameters of an impl that neither its type nor its trait determines.
    fn unconstrained_params(&mut self, info: &ImplInfo, params: &[GenericParam]) -> Vec<RustError> {
        let mut known = Vec::new();
        self.determined_params(info.self_ty, &mut known);
        let kinds = info.generics.params.iter().zip(0u32..);
        let allocators = kinds.filter(|(p, _)| p.kind == ParamKind::Allocator);
        known.extend(allocators.map(|(_, i)| i));
        for arg in info.trait_ref.iter().flat_map(|tr| tr.args.iter()) {
            match arg {
                Arg::Ty(t) => self.determined_params(*t, &mut known),
                Arg::Const(Const::Param(i, _)) => known.push(*i),
                Arg::Const(_) => {}
            }
        }
        self.constrain(&info.preds, &mut known);
        let params = params.iter().zip(0u32..);
        let open = params.filter(|(_, i)| !known.contains(i));
        let error = |(p, _): (&GenericParam, u32)| {
            let (kind, name, span) = match p {
                GenericParam::Type(p) => ("type", &p.name, p.span),
                GenericParam::Const(p) => ("const", &p.name, p.span),
            };
            let message = alloc::format!(
                "the {kind} parameter `{name}` is not constrained by the impl trait, self type, \
                 or predicates"
            );
            RustError::new(Phase::Sema, span, message)
        };
        open.map(error).collect()
    }

    fn names_param(&self, ty: Ty, index: u32) -> bool {
        let mut found = Vec::new();
        self.tys.params_of(ty, &mut found);
        found.contains(&index)
    }

    /// Whether the fields of the type `id` depend on its parameter `index`. It is not enough
    /// that an argument of another type names the parameter, if that type does not use it.
    fn uses_param(&mut self, id: AdtId, index: u32) -> Res<bool> {
        loop {
            let before = self.defs.used_params.len();
            let mut seen = Vec::new();
            if self.finds_use(id, index, &mut seen)? {
                return Ok(true);
            }
            // Types that contain each other are looked at until no pass finds another use.
            if self.defs.used_params.len() == before {
                return Ok(false);
            }
        }
    }

    fn finds_use(&mut self, id: AdtId, index: u32, seen: &mut Vec<(AdtId, u32)>) -> Res<bool> {
        let param = (id, index);
        if self.defs.used_params.contains(&param) {
            return Ok(true);
        }
        if seen.contains(&param) {
            return Ok(false);
        }
        seen.push(param);
        let info = self.adt_info(id)?;
        let mut is_used = self.core_adt("marker", "PhantomData") == Some(id);
        for f in info.variants.iter().flat_map(|v| &v.fields) {
            is_used = is_used || self.finds_use_in(f.ty, index, seen)?;
        }
        if is_used {
            self.defs.used_params.insert(param);
        }
        Ok(is_used)
    }

    fn finds_use_in(&mut self, ty: Ty, index: u32, seen: &mut Vec<(AdtId, u32)>) -> Res<bool> {
        if !self.names_param(ty, index) {
            return Ok(false);
        }
        let TyKind::Adt(id, args) = self.tys.kind(ty).clone() else {
            let mut inner = Vec::new();
            parts(self.tys.kind(ty), &mut |t| inner.push(t));
            let is_direct = !inner.iter().any(|&t| self.names_param(t, index));
            for t in inner {
                if self.finds_use_in(t, index, seen)? {
                    return Ok(true);
                }
            }
            return Ok(is_direct);
        };
        for (i, arg) in args.iter().enumerate() {
            let is_used = match arg {
                Arg::Ty(t) => self.finds_use_in(*t, index, seen)?,
                Arg::Const(_) => false,
            };
            if is_used && self.finds_use(id, i as u32, seen)? {
                return Ok(true);
            }
        }
        Ok(false)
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
        check.no_defaults(&decl.generics);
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
    pub(super) fn value_type(&self, def: Def) -> Option<&TypeExpr> {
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
        check.no_defaults(&block.generics);
        check.written(&info.scope, info.self_ty, &block.target);
        let mut errors = check.errors;
        errors.append(&mut self.unconstrained_params(&info, &block.generics));
        errors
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
        check.no_defaults(&block.generics);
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
        errors.append(&mut self.unconstrained_params(&info, &block.generics));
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
