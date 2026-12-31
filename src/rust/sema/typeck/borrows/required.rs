//! The where clauses that a generic associated type has to have, because all functions and other
//! associated types of its trait name it with arguments that meet them (Reference,
//! `items.associated.type.generic-where-clause`).

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::super::{Sema, TraitId};
use super::super::declared::TraitLifetimes;
use super::super::defs::{Def, Res, Scope};
use super::super::implied::Longest;
use super::super::lifetimes::Demands;
use super::super::ty::*;
use super::Borrows;
use super::bounds::Known;
use super::items::Header;
use super::lives::{Life, Live};
use crate::rust::ast::TraitItem;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// A parameter of an associated type, by its number among those of its kind, where those of the
/// trait come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Param {
    Lifetime(usize),
    Type(usize),
}

/// The parameter `longer` outlives the lifetime parameter with the number `shorter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clause {
    longer: Param,
    shorter: usize,
}

/// A generic associated type of a trait.
struct Generic {
    name: Symbol,
    span: Span,
    scope: Rc<Scope>,
    of: Rc<TraitLifetimes>,
    /// Its where clause.
    states: Rc<Demands>,
    /// What all that names it meets.
    required: Vec<Clause>,
}

impl Borrows<'_, '_> {
    /// Adds the arguments with which the type names the associated type `of`.
    fn find_uses(&mut self, live: &Live, of: (TraitId, Symbol), out: &mut Vec<Header>) {
        if let TyKind::Proj(tid, name, args) = self.cx.kind(live.ty)
            && (tid, name) == of
        {
            let given = self.given_to_projection(tid, &args, &live.lives);
            out.push(Header { args, given });
        }
        for part in self.parts_of(live) {
            self.find_uses(&part, of, out);
        }
    }

    /// Whether what is known tells that all in the type outlives `shorter`.
    fn is_known_type(&mut self, live: &Live, shorter: Life) -> bool {
        self.parts_that_outlive(live).iter().all(|part| match part {
            Longest::Lifetime(l) => self.is_known(*l, shorter),
            Longest::Param(p) => self.is_known(self.types[*p as usize], shorter),
            Longest::Alias(_, _, 1..) => false,
            Longest::Alias(ty, lives, 0) => {
                let mut known = self.aliases.iter();
                known.any(|(of, l)| (of.ty, &of.lives, *l) == (*ty, lives, shorter))
            }
        })
    }

    /// The clauses that the arguments `uses` meet, or None if there are none. An argument that is
    /// `'static` says nothing.
    fn met_by(&mut self, uses: &[Header]) -> Option<Vec<Clause>> {
        if uses.is_empty() {
            return None;
        }
        let lifetimes = uses
            .iter()
            .flat_map(|u| u.given.lifetimes.iter().copied().enumerate());
        let lifetimes = lifetimes.filter(|(_, l)| !l.is_bound() && *l != Life::STATIC);
        let lifetimes: Vec<(usize, Life)> = lifetimes.collect();
        let mut out = Vec::new();
        for &(shorter, life) in &lifetimes {
            for use_ in uses {
                for (i, (arg, lives)) in use_.args.iter().zip(&use_.given.args).enumerate() {
                    let Some(ty) = arg.ty() else {
                        continue;
                    };
                    let lives = lives.clone();
                    let longer = Param::Type(i);
                    if self.is_known_type(&Live { ty, lives }, life) {
                        out.push(Clause { longer, shorter });
                    }
                }
            }
            for &(i, other) in lifetimes.iter().filter(|(_, l)| *l != life) {
                if self.is_known(other, life) {
                    let longer = Param::Lifetime(i);
                    out.push(Clause { longer, shorter });
                }
            }
        }
        Some(out)
    }

    /// The types in the bounds `demands` name the associated type `of` with these arguments.
    fn uses_in_bounds(&mut self, demands: &Demands, of: (TraitId, Symbol)) -> Vec<Header> {
        let (args, given) = (Rc::clone(&self.own_args), self.own.clone());
        let mut uses = Vec::new();
        for p in &demands.preds {
            let Known { pred, lives } = self.as_written(p, &args, &given);
            for live in self.types_in(&pred, &lives) {
                self.find_uses(&live, of, &mut uses);
            }
        }
        uses
    }

    /// The parameters of the item keep the clause.
    fn know_clause(&mut self, clause: Clause) {
        let shorter = self.own.lifetimes[clause.shorter];
        match clause.longer {
            Param::Lifetime(i) => self.know(self.own.lifetimes[i], shorter),
            Param::Type(i) => self.know(self.types[i], shorter),
        }
    }

    fn is_known_clause(&self, clause: Clause) -> bool {
        let shorter = self.own.lifetimes[clause.shorter];
        match clause.longer {
            Param::Lifetime(i) => self.is_known(self.own.lifetimes[i], shorter),
            Param::Type(i) => self.is_known(self.types[i], shorter),
        }
    }
}

impl Sema {
    /// The errors of the associated types of the trait `tid` that lack such a clause.
    pub(in super::super) fn missing_clause_errors(&mut self, tid: TraitId) -> Vec<RustError> {
        // Whatever keeps the types from being known is reported elsewhere.
        self.find_missing_clauses(tid).unwrap_or_default()
    }

    fn find_missing_clauses(&mut self, tid: TraitId) -> Res<Vec<RustError>> {
        let decl = Rc::clone(&self.traits[tid.0 as usize].decl);
        let mut types: Vec<Generic> = Vec::new();
        for item in &decl.items {
            if let TraitItem::Type {
                name,
                generics,
                span,
                ..
            } = item
                && !generics.lifetimes.is_empty()
            {
                let name = self.tys.symbol(name);
                types.push(Generic {
                    name,
                    span: *span,
                    scope: self.assoc_scope(tid, name)?.1,
                    of: self.assoc_lifetimes(tid, name)?,
                    states: self.trait_clauses(tid, Some(name))?,
                    required: Vec::new(),
                });
            }
        }
        if types.iter().any(|t| !t.of.errors.is_empty()) {
            return Ok(Vec::new());
        }
        // What one of them has to state can be enough for a clause of another one.
        let mut is_new = !types.is_empty();
        while is_new {
            is_new = false;
            for i in 0..types.len() {
                let of = (tid, types[i].name);
                let mut met = Vec::new();
                for (k, item) in decl.items.iter().enumerate() {
                    match item {
                        TraitItem::Fn(_) => met.extend(self.met_by_function(k as u32, of)?),
                        TraitItem::Type { name, .. } => {
                            let name = self.tys.symbol(name);
                            met.extend(self.met_by_type(name, &types, of)?);
                        }
                        TraitItem::Const { .. } => {}
                    }
                }
                let Some((first, others)) = met.split_first() else {
                    continue;
                };
                let in_all = first
                    .iter()
                    .filter(|c| others.iter().all(|o| o.contains(c)));
                for clause in in_all {
                    if !types[i].required.contains(clause) {
                        types[i].required.push(*clause);
                        is_new = true;
                    }
                }
            }
        }
        let mut errors = Vec::new();
        for t in types.iter().filter(|t| !t.required.is_empty()) {
            let preds = self.preds_of(&t.scope)?;
            let mut missing = 0;
            errors.extend(self.with_item((&t.scope, &preds), t.of.params.len(), |b| {
                let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
                b.assume_demands(&t.states, &args, &given);
                let required = t.required.iter();
                missing = required.filter(|c| !b.is_known_clause(**c)).count();
            }));
            let bounds = match missing {
                0 => continue,
                1 => "bound",
                _ => "bounds",
            };
            let name = self.tys.name(t.name);
            let message = alloc::format!("missing required {bounds} on `{name}`");
            errors.push(RustError::new(Phase::Sema, t.span, message));
        }
        Ok(errors)
    }

    /// The clauses that the function `k` of the trait meets where its signature names the
    /// associated type `of`, once for each part of the signature that has its own bounds.
    fn met_by_function(&mut self, k: u32, of: (TraitId, Symbol)) -> Res<Vec<Vec<Clause>>> {
        let id = self.def_id(Def::Trait(of.0, k));
        let (info, own) = (self.def_info(id)?, self.def_lifetimes(id)?);
        let mut types = own.inputs.iter().chain([&own.output]);
        let names_any = types.any(|t| self.tys.has(t.ty, HAS_PROJ));
        if !names_any && own.opaques.is_empty() || !own.errors.is_empty() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        self.with_item((&info.scope, &info.preds), own.params.len(), |b| {
            let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
            b.assume_demands(&own.demands, &args, &given);
            let mut uses = Vec::new();
            for (i, t) in own.inputs.iter().chain([&own.output]).enumerate() {
                let written = b.written_instance(t, &args, &given);
                if i < own.inputs.len() {
                    b.assume(&written);
                }
                b.find_uses(&written, of, &mut uses);
            }
            out.extend(b.met_by(&uses));
            // An `impl Trait` type is like another associated type.
            for opaque in &own.opaques {
                let uses = b.uses_in_bounds(&opaque.demands, of);
                out.extend(b.met_by(&uses));
            }
        });
        Ok(out)
    }

    /// The same for the bounds of the associated type `name`, which has the clauses that it lacks.
    fn met_by_type(
        &mut self,
        name: Symbol,
        types: &[Generic],
        of: (TraitId, Symbol),
    ) -> Res<Option<Vec<Clause>>> {
        if name == of.1 {
            return Ok(None);
        }
        let own = self.assoc_lifetimes(of.0, name)?;
        if own.demands.preds.is_empty() || !own.errors.is_empty() {
            return Ok(None);
        }
        let (_, scope) = self.assoc_scope(of.0, name)?;
        let states = self.trait_clauses(of.0, Some(name))?;
        let preds = self.preds_of(&scope)?;
        let mut out = None;
        self.with_item((&scope, &preds), own.params.len(), |b| {
            let (args, given) = (Rc::clone(&b.own_args), b.own.clone());
            b.assume_demands(&states, &args, &given);
            let lacks = types.iter().filter(|t| t.name == name);
            lacks
                .flat_map(|t| &t.required)
                .for_each(|c| b.know_clause(*c));
            let uses = b.uses_in_bounds(&own.demands, of);
            out = b.met_by(&uses);
        });
        Ok(out)
    }
}
