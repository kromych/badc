//! Which lifetimes function pointers and object types bind. That is the form of a type.
//!
//! TODO: a lifetime in a projection, as in `for<'a> fn(<S<'a> as Tr>::Of)`, has no place in the
//! type that the projection stands for. Such a type is equal to none that is written otherwise.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::Sema;
use super::defs::{DefId, Res};
use super::lifetimes::Lt;
use super::positions::Part;
use super::ty::*;
use crate::rust::types::BoundAt;

/// Finds the places of the lifetimes of one binder.
struct Search<'l> {
    /// The lifetimes that follow, in the order of the positions.
    lts: core::slice::Iter<'l, Lt>,
    /// The number of a lifetime in the binder, given the number of the binders in between.
    number: &'l dyn Fn(Lt, u32) -> Option<u32>,
    /// The parts that lead to the current type.
    way: Vec<u16>,
    /// The lifetimes of the binder that have a place, in the order of the first ones.
    seen: Vec<u32>,
    found: Vec<BoundAt>,
}

impl Search<'_> {
    /// Looks at `count` lifetimes of the current type, which come after `before` others.
    fn lifetimes(&mut self, before: usize, count: usize, depth: u32) {
        for i in before..before + count {
            let Some(lt) = self.lts.next() else {
                return;
            };
            let Some(number) = (self.number)(*lt, depth) else {
                continue;
            };
            let known = self.seen.iter().position(|n| *n == number);
            let lifetime = known.unwrap_or_else(|| {
                self.seen.push(number);
                self.seen.len() - 1
            });
            let mut way = self.way.clone();
            way.push(i as u16);
            let lifetime = lifetime as u16;
            self.found.push(BoundAt { way, lifetime });
        }
    }

    fn part(&mut self, sema: &mut Sema, number: u16, ty: Ty, depth: u32) -> Res<()> {
        self.way.push(number);
        let (mut inner, mut own, mut next) = (depth, 0, 0);
        for part in sema.parts(ty)? {
            match part {
                Part::Lifetimes(count, _) => {
                    self.lifetimes(own, count, inner);
                    own += count;
                }
                Part::Type(ty, _) | Part::Result(ty) => {
                    self.part(sema, next, ty, inner)?;
                    next += 1;
                }
                Part::Binder => inner += 1,
                Part::EndOfBinder => inner -= 1,
            }
        }
        self.way.pop();
        Ok(())
    }
}

impl Sema {
    /// What a type binds that has `own` lifetimes itself and then the types `parts`, with the
    /// lifetimes `lts`. `number` gives the number of a lifetime in its binder, given how many
    /// other binders are in between.
    fn find_bound(
        &mut self,
        own: usize,
        parts: &[Ty],
        lts: &[Lt],
        number: &dyn Fn(Lt, u32) -> Option<u32>,
    ) -> Res<OwnLifetimes> {
        let mut search = Search {
            lts: lts.iter(),
            number,
            way: Vec::new(),
            seen: Vec::new(),
            found: Vec::new(),
        };
        search.lifetimes(0, own, 0);
        for (i, &ty) in parts.iter().enumerate() {
            search.part(self, i as u16, ty, 0)?;
        }
        let found = search.found;
        Ok(OwnLifetimes((!found.is_empty()).then(|| Rc::from(found))))
    }

    /// The same for a type that the source writes.
    pub(super) fn binds(&mut self, own: usize, parts: &[Ty], lts: &[Lt]) -> Res<OwnLifetimes> {
        if !lts.iter().any(|lt| matches!(lt, Lt::Bound { .. })) {
            return Ok(OwnLifetimes::default());
        }
        self.find_bound(own, parts, lts, &|lt, between| match lt {
            Lt::Bound { depth, index } if depth == between => Some(index),
            _ => None,
        })
    }

    /// The lifetimes that the pointer type of the function `def` binds: those that are no
    /// arguments of the function.
    pub(super) fn binds_of_fn(&mut self, def: DefId) -> Res<OwnLifetimes> {
        let of = self.def_lifetimes(def)?;
        if !of.is_late.contains(&true) {
            return Ok(OwnLifetimes::default());
        }
        let types = || of.inputs.iter().chain([&of.output]);
        let parts: Vec<Ty> = types().map(|t| t.ty).collect();
        let lts: Vec<Lt> = types().flat_map(|t| t.lts.iter().copied()).collect();
        self.find_bound(0, &parts, &lts, &|lt, _| match lt {
            Lt::Param(i) if of.is_late.get(i as usize) == Some(&true) => Some(i),
            _ => None,
        })
    }
}
