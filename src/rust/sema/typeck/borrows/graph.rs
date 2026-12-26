//! The points of one body as a graph, and the parts of it in which a value can still be used.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::ops::Range;

/// For each node the ones that it leads to.
#[derive(Debug, Default)]
pub(super) struct Links {
    first: Vec<u32>,
    to: Vec<u32>,
}

impl Links {
    /// `pairs` are edges between nodes below `count`.
    pub fn new(count: usize, pairs: impl Iterator<Item = (u32, u32)> + Clone) -> Self {
        let mut first = alloc::vec![0u32; count + 1];
        let mut total = 0;
        for (from, _) in pairs.clone() {
            first[from as usize + 1] += 1;
            total += 1;
        }
        for i in 0..count {
            first[i + 1] += first[i];
        }
        let mut next = first.clone();
        let mut to = alloc::vec![0u32; total];
        for (from, target) in pairs {
            let at = &mut next[from as usize];
            to[*at as usize] = target;
            *at += 1;
        }
        Self { first, to }
    }

    pub fn of(&self, node: u32) -> &[u32] {
        let node = node as usize;
        &self.to[self.first[node] as usize..self.first[node + 1] as usize]
    }

    /// The numbers of the edges from `node`.
    pub fn edges_of(&self, node: u32) -> Range<usize> {
        let node = node as usize;
        self.first[node] as usize..self.first[node + 1] as usize
    }

    pub fn target(&self, edge: usize) -> u32 {
        self.to[edge]
    }
}

/// The points of a body, counted from its first one.
#[derive(Debug)]
pub(super) struct Graph {
    pub start: u32,
    pub len: u32,
    pub next: Links,
    pub prev: Links,
    /// The points to which a way can lead back.
    pub loops: Points,
}

impl Graph {
    pub fn new(points: &Range<u32>, edges: impl Iterator<Item = (u32, u32)> + Clone) -> Self {
        let (start, len) = (points.start, points.end - points.start);
        let own = edges.filter(move |(a, b)| a.min(b) >= &start && a.max(b) < &points.end);
        let own = own.map(move |(a, b)| (a - start, b - start));
        // Points have the order of the program: a way back passes an edge to an earlier one.
        let back = own.clone().filter(|(from, to)| to <= from);
        let loops = Points::merged(back.map(|(from, to)| (to, from + 1)).collect());
        let next = Links::new(len as usize, own.clone());
        let prev = Links::new(len as usize, own.map(|(a, b)| (b, a)));
        Self {
            start,
            len,
            next,
            prev,
            loops,
        }
    }
}

/// A set of points, as ranges in ascending order that do not touch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Points(Vec<(u32, u32)>);

impl Points {
    pub fn new(points: Vec<u32>) -> Self {
        Self::merged(points.into_iter().map(|p| (p, p + 1)).collect())
    }

    /// The points in one of `sets`.
    pub fn in_any<'s>(sets: impl IntoIterator<Item = &'s Rc<Points>>) -> Self {
        let ranges = sets.into_iter().flat_map(|s| s.0.iter().copied());
        Self::merged(ranges.collect())
    }

    /// `ranges` can touch and have parts in common.
    fn merged(mut ranges: Vec<(u32, u32)>) -> Self {
        ranges.sort_unstable();
        ranges.dedup_by(|next, last| {
            let touches = next.0 <= last.1;
            if touches {
                last.1 = last.1.max(next.1);
            }
            touches
        });
        Self(ranges)
    }

    /// The first of the points around `p` that are all in the set. None if `p` is not.
    pub fn start_of(&self, p: u32) -> Option<u32> {
        let i = self.0.partition_point(|r| r.1 <= p);
        self.0.get(i).filter(|r| r.0 <= p).map(|r| r.0)
    }

    /// The first point of the set that is not before `p`.
    pub fn next_from(&self, p: u32) -> Option<u32> {
        let i = self.0.partition_point(|r| r.1 <= p);
        self.0.get(i).map(|r| r.0.max(p))
    }

    pub fn contains(&self, p: u32) -> bool {
        self.start_of(p).is_some()
    }

    /// The points that are in both sets.
    pub fn both(&self, other: &Self) -> Self {
        let mut out = Vec::new();
        let (mut a, mut b) = (self.0.iter().peekable(), other.0.iter().peekable());
        while let (Some(&&(from, to)), Some(&&(start, end))) = (a.peek(), b.peek()) {
            let (first, last) = (from.max(start), to.min(end));
            if first < last {
                out.push((first, last));
            }
            match to < end {
                true => a.next(),
                false => b.next(),
            };
        }
        Self(out)
    }

    pub fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().flat_map(|r| r.0..r.1)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Marks nodes. Clearing all marks costs nothing.
#[derive(Debug, Default)]
pub(super) struct Marks {
    of: Vec<u32>,
    round: u32,
}

impl Marks {
    pub fn new(count: usize) -> Self {
        Self {
            of: alloc::vec![0; count],
            round: 0,
        }
    }

    pub fn clear(&mut self) {
        self.round += 1;
        if self.round == u32::MAX {
            self.of.iter_mut().for_each(|m| *m = 0);
            self.round = 1;
        }
    }

    /// Marks `node`. The result tells whether it had no mark.
    pub fn mark(&mut self, node: u32) -> bool {
        core::mem::replace(&mut self.of[node as usize], self.round) != self.round
    }

    pub fn has(&self, node: u32) -> bool {
        self.of[node as usize] == self.round
    }
}
