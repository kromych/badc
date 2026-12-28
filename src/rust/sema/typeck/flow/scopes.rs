//! The scopes of variables and temporaries (Reference, `destructors.scope`). The second pass
//! needs their ends: what is borrowed there cannot be used later.

use alloc::vec::Vec;

use crate::hash::HashMap;

use super::super::body::LocalId;
use super::super::defs::Res;
use super::control::Dest;
use super::values::Until;
use super::*;
use crate::rust::ast::Block;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Variables, and the temporaries that a `let` extends.
    Block,
    /// The temporaries of a statement, a condition, or the body of a branch.
    Temporaries,
    /// Both, for a condition with patterns and what it decides about.
    Condition,
}

struct Scope {
    kind: Kind,
    /// What ends with it, the first one last.
    slots: Vec<Place>,
    /// The way out from here to a point outside: the first point of it, and how many slots the
    /// scope had.
    ways: HashMap<Point, (usize, Point)>,
}

#[derive(Default)]
pub(super) struct Scopes {
    list: Vec<Scope>,
}

impl Scopes {
    /// The number of open scopes.
    pub fn depth(&self) -> usize {
        self.list.len()
    }

    /// The number of the innermost scope that has what ends with this kind of scopes.
    pub fn innermost(&self, kind: Kind) -> usize {
        let is_it = |s: &Scope| s.kind == kind || s.kind == Kind::Condition;
        self.list.iter().rposition(is_it).unwrap_or(0)
    }
}

impl Builder<'_, '_> {
    pub(super) fn enter(&mut self, kind: Kind) {
        if self.is_on() {
            self.scopes.list.push(Scope {
                kind,
                slots: Vec::new(),
                ways: HashMap::default(),
            });
        }
    }

    /// Adds what ends with the scope of this number.
    pub(super) fn add_slot(&mut self, scope: usize, slot: Place) {
        if let Some(of) = self.scopes.list.get_mut(scope) {
            if slot.steps.is_empty() {
                let order = (scope as u32, of.slots.len() as u32);
                self.borrows.order.insert(slot.root, order);
            }
            of.slots.push(slot);
            // The ways out of the scopes inside go through this one.
            let inside = &mut self.scopes.list[scope + 1..];
            inside.iter_mut().for_each(|s| s.ways.clear());
        }
    }

    /// The variable begins.
    pub(super) fn begins(&mut self, id: LocalId, until: Until) {
        if let (true, Until::EndOf(scope)) = (self.is_on(), until) {
            let slot = self.local(id);
            self.add_slot(scope, slot);
        }
    }

    /// Ends the innermost scope.
    pub(super) fn leave(&mut self) {
        if self.is_on() {
            let depth = self.scopes.depth() - 1;
            self.leave_all(depth);
        }
    }

    /// Ends the scopes from the number `depth` on.
    pub(super) fn leave_all(&mut self, depth: usize) {
        self.leave_here(depth);
        self.scopes.list.truncate(depth);
    }

    /// Ends the scopes from the number `depth` on for this way. They are left on others as well.
    pub(super) fn leave_here(&mut self, depth: usize) {
        for i in (depth..self.scopes.list.len()).rev() {
            for slot in self.scopes.list[i].slots.clone().into_iter().rev() {
                self.end(slot);
            }
        }
    }

    /// How many slots each open scope has.
    pub(super) fn slot_counts(&self) -> Vec<usize> {
        self.scopes.list.iter().map(|s| s.slots.len()).collect()
    }

    /// Ends what the scopes got since they had `counts` slots, and evaluates the block `b`, which
    /// does not end, without that.
    pub(super) fn diverge_without(&mut self, counts: &[usize], b: &Block) -> Res<()> {
        let mut since = Vec::with_capacity(self.scopes.list.len());
        for i in (0..self.scopes.list.len()).rev() {
            let first = counts.get(i).copied().unwrap_or_default();
            let scope = &mut self.scopes.list[i];
            scope.ways.clear();
            let slots = scope.slots.split_off(first);
            slots.iter().rev().for_each(|slot| self.end(slot.clone()));
            since.push(slots);
        }
        let never = Dest::Value(self.cx.sema.tys.never.into());
        self.body(b, never)?;
        for (scope, slots) in self.scopes.list.iter_mut().rev().zip(since) {
            scope.ways.clear();
            scope.slots.extend(slots);
        }
        Ok(())
    }

    /// A coroutine that nothing pins gives a value. Until it goes on, it can be moved with all that
    /// it owns.
    pub(super) fn can_move(&mut self, span: Span) {
        let scopes = self.scopes.list.iter();
        let slots: Vec<Place> = scopes.flat_map(|s| &s.slots).cloned().collect();
        for slot in slots {
            self.event(Event::Relocate(slot), span);
        }
    }

    fn end(&mut self, slot: Place) {
        let span = self.flow.nodes[self.at.0 as usize].span;
        self.event(Event::End(slot), span);
        self.drops_at(self.at);
    }

    /// Leaves the scopes from the number `depth` on and goes on at `to`. All ways out of a scope
    /// to the same place share their points.
    pub(super) fn leave_to(&mut self, depth: usize, to: Point) {
        if !self.is_reached() {
            return self.stop();
        }
        let mut next = to;
        for i in depth..self.scopes.list.len() {
            let scope = &self.scopes.list[i];
            let count = scope.slots.len();
            if count == 0 {
                continue;
            }
            let (known, mut at) = scope.ways.get(&to).copied().unwrap_or((0, next));
            for k in known..count {
                let slot = self.scopes.list[i].slots[k].clone();
                let before = self.point();
                let node = &mut self.flow.nodes[before.0 as usize];
                // The way is made from its end, and all of it is reached from here.
                node.is_reached = true;
                node.event = Event::End(slot);
                self.drops_at(before);
                self.edge(before, at);
                at = before;
            }
            self.scopes.list[i].ways.insert(to, (count, at));
            next = at;
        }
        self.goto(next);
    }
}
