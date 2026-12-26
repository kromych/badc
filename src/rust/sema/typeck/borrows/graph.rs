//! The points of one body as a graph, and the parts of it in which a value can still be used.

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
}

impl Graph {
    pub fn new(points: &Range<u32>, edges: impl Iterator<Item = (u32, u32)> + Clone) -> Self {
        let (start, len) = (points.start, points.end - points.start);
        let own = edges.filter(move |(a, b)| a.min(b) >= &start && a.max(b) < &points.end);
        let own = own.map(move |(a, b)| (a - start, b - start));
        let next = Links::new(len as usize, own.clone());
        let prev = Links::new(len as usize, own.map(|(a, b)| (b, a)));
        Self {
            start,
            len,
            next,
            prev,
        }
    }
}

/// A set of points, as ranges in ascending order that do not touch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Points(Vec<(u32, u32)>);

impl Points {
    pub fn new(mut points: Vec<u32>) -> Self {
        points.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for p in points {
            match out.last_mut() {
                Some((_, end)) if *end >= p => *end = (*end).max(p + 1),
                _ => out.push((p, p + 1)),
            }
        }
        Self(out)
    }

    pub fn contains(&self, p: u32) -> bool {
        let i = self.0.partition_point(|r| r.1 <= p);
        self.0.get(i).is_some_and(|r| r.0 <= p)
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
