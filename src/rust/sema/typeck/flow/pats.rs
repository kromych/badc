//! What patterns read, borrow, and take of the values that they match.

use alloc::string::String;
use alloc::vec::Vec;

use super::super::body::*;
use super::super::borrows::{self, Owner};
use super::super::capture::{binds_mut, is_copy, positions, taken};
use super::super::defs::{AdtKind, Res};
use super::super::ty::*;
use super::scopes::Kind;
use super::values::{Guard, Until};
use super::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};

/// How the names of a pattern bind what they match.
struct Named {
    by_ref: bool,
    is_mut: bool,
}

impl Builder<'_, '_> {
    /// The variables that `pat` declares. The alternatives of a pattern declare the same ones.
    pub(super) fn variables(&self, pat: &Pat) -> Vec<(LocalId, Span)> {
        let mut out: Vec<(LocalId, Span)> = Vec::new();
        pat.any(&mut |p| {
            if let Some(&id) = self.out.bindings.get(&pat_key(p))
                && !out.iter().any(|(known, _)| *known == id)
            {
                out.push((id, p.span));
            }
            false
        });
        out
    }

    /// Gives the variables of `pat` their values, which are parts of `place`. They live as long
    /// as the innermost block.
    pub(super) fn bind(&mut self, pat: &Pat, place: &Place, span: Span) -> Res<()> {
        let until = Until::EndOf(self.scopes.innermost(Kind::Block));
        self.bind_until(until, pat, place, span)
    }

    pub(super) fn bind_until(
        &mut self,
        until: Until,
        pat: &Pat,
        place: &Place,
        span: Span,
    ) -> Res<()> {
        for (id, _) in self.variables(pat) {
            self.begins(id, until);
        }
        self.pat(pat, place.clone(), None, span)?;
        self.init(pat);
        self.begun.clear();
        Ok(())
    }

    pub(super) fn init(&mut self, pat: &Pat) {
        for (id, span) in self.variables(pat) {
            let has_value = |b: &(LocalId, Operand, Span)| b.0 == id;
            let is_late = matches!(self.guard, Guard::Passed);
            if self.begun.contains(&id) || is_late && !self.bindings.iter().any(has_value) {
                continue;
            }
            let place = self.local(id);
            self.used(place, Access::Init, span);
            self.begun(id);
        }
    }

    /// Follows the pointers that `pat` looks through. The mode is that of the references that
    /// names bind.
    fn look_through(
        &mut self,
        pat: &Pat,
        mut place: Place,
        mut mode: Option<bool>,
        span: Span,
    ) -> (Place, Option<bool>) {
        let count = self.out.pointers.get(&pat_key(pat)).map_or(0, |p| p.len());
        for _ in 0..count {
            if let TyKind::Ref(m, _) = self.cx.kind(place.ty()) {
                mode = Some(m && mode.unwrap_or(true));
                place = self.deref_step(place);
            } else {
                let mutable = binds_mut(pat, mode == Some(true));
                place = self.deref(place, mutable, span);
            }
        }
        (place, mode)
    }

    /// The parts of `place` that the parts of `pat` match.
    fn parts<'p>(&mut self, pat: &'p Pat, place: &Place) -> Res<Vec<(&'p Pat, Place)>> {
        let mut out = Vec::new();
        match &pat.kind {
            PatKind::TupleStruct(_) | PatKind::Struct(_) => {
                let Some(variant) = self.out.variants.get(&pat_key(pat)).copied() else {
                    return Ok(out);
                };
                if !matches!(self.cx.kind(place.ty()), TyKind::Adt(..)) {
                    return Ok(out);
                }
                let info = self.cx.sema.adt_info(variant.adt)?;
                let fields = &info.variants[variant.index as usize].fields;
                let mut at: Vec<(usize, &Pat)> = Vec::new();
                match &pat.kind {
                    PatKind::TupleStruct(t) => {
                        at.extend(positions(&t.elems, t.rest_pos, fields.len()));
                    }
                    PatKind::Struct(t) => {
                        for f in &t.fields {
                            let name = self.cx.sema.tys.symbol(&f.name);
                            let i = fields.iter().position(|x| x.name == name);
                            at.extend(i.map(|i| (i, &f.pat)));
                        }
                    }
                    _ => {}
                }
                let base = match info.kind {
                    AdtKind::Enum => {
                        let of = place.typed();
                        place.clone().step(Step::Variant(variant.index), of)
                    }
                    _ => place.clone(),
                };
                for (i, p) in at {
                    let mut part = self.field_of(&base, variant.index, i, fields[i].ty);
                    if info.kind == AdtKind::Union {
                        if !p.is_any() {
                            self.needs_unsafe("access to union field", p.span);
                        }
                        if let Some((step, _)) = part.steps.last_mut() {
                            *step = Step::Overlap(i as u32);
                        }
                    }
                    out.push((p, part));
                }
            }
            PatKind::Tuple { elems, rest_pos } => {
                let TyKind::Tuple(ts) = self.cx.kind(place.ty()) else {
                    return Ok(out);
                };
                for (i, p) in positions(elems, rest_pos.map(|r| r as usize), ts.len()) {
                    let to = self.field_type(place.typed(), 0, i as u32, ts[i]);
                    out.push((p, place.clone().step(Step::Field(i as u32), to)));
                }
            }
            PatKind::Slice(s) => {
                let (elem, len) = match self.cx.kind(place.ty()) {
                    TyKind::Slice(t) => (t, None),
                    TyKind::Array(t, Const::Value(n)) => (t, u64::try_from(n).ok()),
                    TyKind::Array(t, _) => (t, None),
                    _ => return Ok(out),
                };
                let to = self.element_of(place.typed(), elem);
                let least = Least((s.prefix.len() + s.suffix.len()) as u32);
                let last = s.suffix.len();
                // The first pass knows no positions in slices: closures capture them whole.
                let is_on = self.is_on();
                let from_start = |i: usize| match len {
                    None if !is_on => Step::Index,
                    _ => Step::Element(i as u64, least),
                };
                let from_end = |i: usize| match len {
                    Some(n) => Step::Element((n + i as u64).wrapping_sub(last as u64), least),
                    None if !is_on => Step::Index,
                    None => Step::FromEnd((last - i) as u32, least),
                };
                let prefix = s.prefix.iter().enumerate();
                let prefix = prefix.map(|(i, p)| (p, from_start(i)));
                let suffix = s.suffix.iter().enumerate();
                for (p, step) in prefix.chain(suffix.map(|(i, p)| (p, from_end(i)))) {
                    out.push((p, place.clone().step(step, to)));
                }
            }
            PatKind::Ref { inner, .. } => {
                let place = self.deref_step(place.clone());
                out.push((inner, place));
            }
            PatKind::Ident {
                subpat: Some(p), ..
            } => out.push((p, place.clone())),
            _ => {}
        }
        Ok(out)
    }

    /// The elements that the name for the rest of `pat` binds. If none of them can move, that
    /// is the whole of `place`.
    fn rest_of(&mut self, pat: &SlicePat, place: &Place) -> Vec<Place> {
        let TyKind::Array(elem, Const::Value(len)) = self.cx.kind(place.ty()) else {
            if !self.is_on() {
                return alloc::vec![place.clone()];
            }
            let rest = Step::Rest {
                from: pat.prefix.len() as u32,
                to_end: pat.suffix.len() as u32,
            };
            return alloc::vec![place.clone().step(rest, place.typed())];
        };
        if !self.is_on() && taken(self.cx, Access::Take, elem) == Access::Read {
            return alloc::vec![place.clone()];
        }
        let (start, end) = (
            pat.prefix.len() as u64,
            len as u64 - pat.suffix.len() as u64,
        );
        let to = match self.is_on() {
            // The variable has an array, which has the lifetimes of an element.
            true => {
                let count = Const::Value((end - start).into());
                let ty = self.cx.sema.tys.mk(TyKind::Array(elem, count));
                Typed {
                    ty,
                    ..place.typed()
                }
            }
            false => self.element_of(place.typed(), elem),
        };
        let others = self.out.named_elements.others(len as u64);
        let named = (start..others.start.min(end)).chain(others.end.max(start)..end);
        let steps = named.map(|i| Step::Element(i, Least(0)));
        let others = (!others.is_empty()).then_some(Step::Elements(others.start, others.end));
        let steps = steps.chain(others);
        steps.map(|step| place.clone().step(step, to)).collect()
    }

    /// Names the constants of `pat`. To compare the value of the type `ty` with one says nothing
    /// about the lifetimes of the two types.
    fn constants(&mut self, pat: &Pat, ty: Ty) {
        let out = self.out;
        self.arise(pat.span);
        match &pat.kind {
            PatKind::Range { lo, hi, .. } => {
                for e in [lo, hi].into_iter().flatten() {
                    self.borrows.named(e, ty);
                }
            }
            _ => {
                if let Some(Value::Const(def, args)) = out.values.get(&pat_key(pat)) {
                    self.borrows.constant_in(pat, (*def, args));
                }
            }
        }
    }

    /// The reads that tell whether `place` matches `pat`.
    pub(super) fn tests(&mut self, pat: &Pat, place: &Place, span: Span) -> Res<()> {
        let steps = place.steps.len();
        let (place, _) = self.look_through(pat, place.clone(), None, span);
        if place.steps.len() > steps {
            self.names_place(&place, span);
        }
        let key = pat_key(pat);
        // What reads the place by itself, by the rules for capturing discriminants and lengths.
        let look = match &pat.kind {
            PatKind::Wildcard
            | PatKind::Rest
            | PatKind::Or(_)
            | PatKind::Tuple { .. }
            | PatKind::Ref { .. } => None,
            PatKind::Ident { .. } if self.out.bindings.contains_key(&key) => None,
            PatKind::Lit(_) | PatKind::Range { .. } => Some(Look::All),
            PatKind::Ident { .. }
            | PatKind::Path(..)
            | PatKind::QualifiedPath(_)
            | PatKind::TupleStruct(_)
            | PatKind::Struct(_) => match self.out.variants.get(&key).copied() {
                Some(v) => {
                    let info = self.cx.sema.adt_info(v.adt)?;
                    let has_others = info.variants.len() > 1 || info.is_open;
                    (info.kind == AdtKind::Enum && has_others).then_some(Look::Here)
                }
                // A constant.
                None => Some(Look::All),
            },
            PatKind::Slice(s) => {
                let is_whole = s.prefix.is_empty() && s.suffix.is_empty() && s.rest.is_some();
                let is_slice = matches!(self.cx.kind(place.ty()), TyKind::Slice(_));
                (is_slice && !is_whole).then_some(Look::Here)
            }
        };
        if self.is_on() && look == Some(Look::All) {
            self.constants(pat, place.ty());
            // The literal is a reference.
            let of = match self.cx.kind(place.ty()) {
                TyKind::Ref(_, inner) => self.cx.kind(inner),
                kind => kind,
            };
            // It calls a method of `PartialEq`.
            if of == TyKind::Str {
                self.not_constant(pat.span, |_| "cannot match on `str`".into());
            }
        }
        if let Some(look) = look {
            self.used(place.clone(), Access::Inspect, span);
            if let Some(examined) = &mut self.examined {
                match examined.iter_mut().find(|(p, _)| p.is_same(&place)) {
                    Some((_, known)) => *known = look.max(*known),
                    None => examined.push((place.clone(), look)),
                }
            }
        }
        if let PatKind::Or(alts) = &pat.kind {
            return alts.iter().try_for_each(|p| self.tests(p, &place, span));
        }
        for (p, part) in self.parts(pat, &place)? {
            // To look behind a reference takes the reference.
            if matches!(pat.kind, PatKind::Ref { .. }) {
                self.names_place(&part, span);
            }
            self.tests(p, &part, span)?;
        }
        Ok(())
    }

    /// The uses of the parts of `place` that the variables of `pat` get. In a `mode`, names
    /// bind references.
    pub(super) fn pat(
        &mut self,
        pat: &Pat,
        place: Place,
        mode: Option<bool>,
        span: Span,
    ) -> Res<()> {
        let (mut place, mode) = self.look_through(pat, place, mode, span);
        self.ascribe(pat, &mut place, mode);
        let variable = self.out.bindings.get(&pat_key(pat)).copied();
        let mut inner = mode;
        let named = match &pat.kind {
            PatKind::Ident { is_mut, by_ref, .. } if variable.is_some() => Some(Named {
                by_ref: *by_ref,
                is_mut: *is_mut,
            }),
            PatKind::Slice(s) => {
                let binding = s.rest.as_ref().and_then(|rest| rest.binding.as_ref());
                binding.map(|b| Named {
                    by_ref: b.by_ref,
                    is_mut: b.is_mut,
                })
            }
            _ => None,
        };
        let binds = named.map(|n| match (n.by_ref, mode) {
            (true, _) => Some(n.is_mut),
            (false, mode) => mode.filter(|_| !n.is_mut),
        });
        if let Some(by) = binds
            && !self.is_on()
        {
            self.meets_names_around(by, place.ty());
        }
        // What the inner pattern of `x @ pattern` copies is read before `x` takes the whole.
        let is_last = matches!(pat.kind, PatKind::Ident { .. });
        if is_last {
            let mark = self.around.len();
            self.around
                .extend(binds.map(|by| (by, place.ty(), pat.span)));
            self.pat_parts(pat, &place, mode, span)?;
            self.around.truncate(mark);
        }
        if let Some(by) = binds {
            let places = match &pat.kind {
                PatKind::Slice(s) => self.rest_of(s, &place),
                _ => alloc::vec![place.clone()],
            };
            for place in places {
                if let (Some(id), None, Guard::Sees(_)) = (variable, by, &self.guard) {
                    self.seen_parts.push((id, place.clone()));
                }
                let value = self.matched(place, by, (pat.span, span));
                if let (Some(id), Some(value)) = (variable, value) {
                    self.bound(id, value, pat.span);
                }
            }
        }
        match &pat.kind {
            PatKind::Ref { .. } => inner = None,
            // The variables are the same ones in all alternatives.
            PatKind::Or(alts) => {
                let start = self.at;
                let mut ends = Vec::with_capacity(alts.len());
                let first = self.begun.len();
                for p in alts {
                    self.at = self.after(start);
                    self.begun.truncate(first);
                    self.pat(p, place.clone(), mode, span)?;
                    if self.is_on() {
                        self.init(p);
                    }
                    ends.push(self.at);
                }
                self.join(&ends);
                if self.is_on() {
                    self.begun.truncate(first);
                    let own = self.variables(pat);
                    self.begun.extend(own.iter().map(|v| v.0));
                }
                return Ok(());
            }
            _ => {}
        }
        match is_last {
            true => Ok(()),
            false => self.pat_parts(pat, &place, inner, span),
        }
    }

    /// A name binds by a reference that is mutable or not, or takes the value of the type `ty`.
    /// The names of the patterns around it bind the same value, so that only copies and shared
    /// references go together.
    fn meets_names_around(&mut self, by: Option<bool>, ty: Ty) {
        if self.around.is_empty() || by.is_none() && is_copy(self.cx, ty) {
            return;
        }
        for (whole, ty, span) in self.around.clone() {
            let message = match (whole, by) {
                (Some(false), Some(false)) => continue,
                (None, _) if is_copy(self.cx, ty) => continue,
                // Nothing moves where nothing leads.
                (None, None) if !self.is_reached() => continue,
                (None, None) => "use of partially moved value",
                (None, Some(_)) => "borrow of moved value",
                (Some(_), None) => "cannot move out of value because it is borrowed",
                (Some(true), Some(true)) => {
                    "cannot borrow value as mutable more than once at a time"
                }
                (Some(true), Some(false)) => {
                    "cannot borrow value as immutable because it is also borrowed as mutable"
                }
                (Some(false), Some(true)) => {
                    "cannot borrow value as mutable because it is also borrowed as immutable"
                }
            };
            if self.flow.errors.iter().all(|e| e.span != span) {
                let error = RustError::new(Phase::Sema, span, message);
                self.flow.errors.push(error);
            }
        }
    }

    /// The path of a pattern can write lifetimes of the type of what it matches. The parts then
    /// have the types that they have there.
    fn ascribe(&mut self, pat: &Pat, place: &mut Place, mode: Option<bool>) {
        let whole: Vec<String>;
        let (named, path, args) = match &pat.kind {
            PatKind::TupleStruct(t) => (borrows::Named::Ctor, &t.path, t.args.adt_args()),
            PatKind::Struct(s) => (borrows::Named::Type, &s.path, s.args.adt_args()),
            PatKind::Path(path, args) => (borrows::Named::Ctor, path, args),
            // `Enum::<'a>::Variant`
            PatKind::QualifiedPath(q) if q.trait_path.is_none() => match &q.self_ty.kind {
                TypeExprKind::Path { segs, args } => {
                    whole = segs.iter().chain([&q.item]).cloned().collect();
                    (borrows::Named::Ctor, &whole, args)
                }
                _ => return,
            },
            _ => return,
        };
        let span = pat.span;
        if self.is_on() && self.out.variants.contains_key(&pat_key(pat)) {
            self.arise(span);
            let owner = Owner { path, args, span };
            let of = (place.typed(), binds_mut(pat, mode == Some(true)));
            let to = self.matched_as(owner, named, of);
            place.see_as(to);
        }
    }

    fn pat_parts(&mut self, pat: &Pat, place: &Place, mode: Option<bool>, span: Span) -> Res<()> {
        for (p, part) in self.parts(pat, place)? {
            self.pat(p, part, mode, span)?;
        }
        Ok(())
    }
}
