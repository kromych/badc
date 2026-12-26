//! What dropping a value can use of its lifetimes, if the value has fields of associated types:
//! that depends on what these types are for the value at hand.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::dropped::Dropped;
use super::super::lifetimes::Lt;
use super::super::ty::*;
use super::Borrows;
use super::lives::{Life, Live};
use crate::hash::HashMap;

/// With more types than that in one value, all that it has is used.
const MAX_TYPES: usize = 1 << 16;
/// Types that contain each other in associated types can go on for ever, each one deeper.
const MAX_DEPTH: usize = 64;

/// The type of a value that is dropped with another one.
struct Owned {
    ty: Ty,
    is_promised: bool,
    /// For each of its positions those of the owner whose lifetimes can be there.
    from: Vec<Vec<u32>>,
}

struct Node {
    ty: Ty,
    of: Dropped,
    owns: Vec<Owned>,
}

impl Borrows<'_, '_> {
    /// What dropping a value of the type does, if it does anything.
    pub(super) fn positions_of_drop(&mut self, ty: Ty) -> Option<Rc<Dropped>> {
        if !self.drops.contains_key(&ty) {
            self.find_drops(ty);
        }
        self.drops.get(&ty).filter(|d| d.is_needed()).cloned()
    }

    pub fn is_dropped(&mut self, ty: Ty) -> bool {
        self.positions_of_drop(ty).is_some()
    }

    /// Finds the least that agrees with the types of the fields, for the type and those that
    /// its values own.
    fn find_drops(&mut self, ty: Ty) {
        let mut nodes = alloc::vec![self.node_of_drop(ty)];
        let mut numbers: HashMap<Ty, usize> = HashMap::default();
        numbers.insert(ty, 0);
        let mut next = 0;
        while next < nodes.len() {
            for i in 0..nodes[next].owns.len() {
                let ty = nodes[next].owns[i].ty;
                let is_known = self.drops.contains_key(&ty) || numbers.contains_key(&ty);
                if !is_known
                    && nodes.len() < MAX_TYPES
                    && self.cx.sema.is_nested_below(ty, MAX_DEPTH)
                {
                    numbers.insert(ty, nodes.len());
                    nodes.push(self.node_of_drop(ty));
                }
            }
            next += 1;
        }
        let mut is_changed = true;
        while core::mem::take(&mut is_changed) {
            for i in 0..nodes.len() {
                let mut of = nodes[i].of.clone();
                for owned in &nodes[i].owns {
                    let known = self.drops.get(&owned.ty).map(|d| &**d);
                    let known = known.or_else(|| Some(&nodes[*numbers.get(&owned.ty)?].of));
                    of.has_destructor |= !owned.is_promised && known.is_none_or(Dropped::is_needed);
                    for (at, from) in owned.from.iter().enumerate() {
                        if known.is_none_or(|of| of.positions[at]) {
                            from.iter().for_each(|&p| of.positions[p as usize] = true);
                        }
                    }
                }
                if of != nodes[i].of {
                    nodes[i].of = of;
                    is_changed = true;
                }
            }
        }
        for node in nodes {
            self.drops.insert(node.ty, Rc::new(node.of));
        }
    }

    fn node_of_drop(&mut self, ty: Ty) -> Node {
        let of = self.cx.sema.dropped(ty);
        let mut of = self.ok(of).map(|d| Dropped::clone(&d)).unwrap_or_default();
        let assocs = core::mem::take(&mut of.assocs);
        let mut owns = Vec::new();
        if let TyKind::Proj(..) = self.cx.kind(ty) {
            // Nothing tells what it is.
            of.has_destructor = true;
            of.positions.iter_mut().for_each(|used| *used = true);
            return Node { ty, of, owns };
        }
        if assocs.is_empty() {
            return Node { ty, of, owns };
        }
        let trial = self.begin_trial();
        let own: Vec<Life> = of.positions.iter().map(|_| self.lives.open()).collect();
        for a in assocs {
            let lives = a.lts.iter().map(|lt| match *lt {
                Lt::Param(i) => own[i as usize],
                other => self.lives.declared(other),
            });
            let lives = lives.collect();
            let live = self.normalized(Live { ty: a.ty, lives });
            let from = live.lives.iter();
            let from = from.map(|&life| self.sources_of(life, &own, trial.flows));
            owns.push(Owned {
                ty: live.ty,
                is_promised: a.is_promised,
                from: from.collect(),
            });
        }
        self.end_trial(trial);
        Node { ty, of, owns }
    }

    /// The indices of those in `own` that flow into `life`. `first` is the first flow that can
    /// tell it.
    fn sources_of(&self, life: Life, own: &[Life], first: usize) -> Vec<u32> {
        let mut reached = alloc::vec![self.lives.known(life)];
        let mut next = 0;
        while let Some(&at) = reached.get(next) {
            next += 1;
            for f in &self.lives.flows[first..] {
                let longer = self.lives.known(f.longer);
                if self.lives.known(f.shorter) == at && !reached.contains(&longer) {
                    reached.push(longer);
                }
            }
        }
        let own = own.iter().zip(0..);
        own.filter(|(l, _)| reached.contains(l))
            .map(|o| o.1)
            .collect()
    }
}
