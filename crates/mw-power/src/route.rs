//! Power paths in stable link order. Search starts at the load and ends at
//! a supply. Each link has one capacity shared by both directions.

use crate::{GridSpec, Power, Topology};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    /// One shortest path per supply. Existing reservations stay fixed.
    Greedy,
    /// Shortest augmenting paths, including reversals of earlier paths.
    Flow,
    /// Try parallel paths, but never reverse a load to charge a store.
    Charging,
}

pub(crate) struct Routes<'a> {
    spec: &'a GridSpec,
    adj: Vec<Vec<(usize, usize)>>,
    method: Method,
    // Signed in search direction (a -> b is positive). A reverse residual
    // can reach twice a u64 link capacity, so use i128 for both operations.
    flow: Vec<i128>,
    // Journal at most one entry per link for a tentative batch.
    changed: Vec<bool>,
    undo: Vec<(usize, i128)>,
    // Reuse search storage and clear only vertices visited last time.
    seen: Vec<bool>,
    parent: Vec<(usize, usize)>,
    queue: Vec<usize>,
}

impl<'a> Routes<'a> {
    pub(crate) fn new(spec: &'a GridSpec, topo: &Topology, method: Method) -> Self {
        let mut adj = vec![Vec::new(); spec.nodes];
        for (i, link) in spec.links.iter().enumerate() {
            if topo.link_usable(link) {
                adj[link.a].push((i, link.b));
                adj[link.b].push((i, link.a));
            }
        }
        Self {
            spec,
            adj,
            method,
            flow: vec![0; spec.links.len()],
            changed: vec![false; spec.links.len()],
            undo: Vec::new(),
            seen: vec![false; spec.nodes],
            parent: vec![(0, 0); spec.nodes],
            queue: Vec::new(),
        }
    }

    pub(crate) fn finish_batch(&mut self, accepted: bool) {
        for (edge, old) in self.undo.drain(..) {
            self.changed[edge] = false;
            if !accepted {
                self.flow[edge] = old;
            }
        }
    }

    pub(crate) fn begin_charging(&mut self) {
        if self.method == Method::Flow {
            self.method = Method::Charging;
        }
    }

    pub(crate) fn usage(self) -> Vec<Power> {
        self.flow
            .into_iter()
            .map(|f| f.unsigned_abs() as Power)
            .collect()
    }

    fn direction(&self, edge: usize, from: usize) -> i128 {
        if self.spec.links[edge].a == from {
            1
        } else {
            -1
        }
    }

    fn room(&self, edge: usize, from: usize) -> i128 {
        let taken = if self.method == Method::Flow {
            self.flow[edge] * self.direction(edge, from)
        } else {
            self.flow[edge].abs()
        };
        i128::from(self.spec.links[edge].capacity) - taken
    }

    fn search(&mut self, from: usize, to: usize, respect_capacity: bool) -> bool {
        for n in self.queue.drain(..) {
            self.seen[n] = false;
        }
        self.queue.push(from);
        self.seen[from] = true;
        let mut head = 0;
        while head < self.queue.len() {
            let n = self.queue[head];
            head += 1;
            if n == to {
                return true;
            }
            for &(edge, other) in &self.adj[n] {
                if self.seen[other] || (respect_capacity && self.room(edge, n) == 0) {
                    continue;
                }
                self.seen[other] = true;
                self.parent[other] = (n, edge);
                self.queue.push(other);
            }
        }
        false
    }

    // Called after a failed search. A physically connected supply can
    // explain its bottleneck even if no power can cross it at this instant.
    fn blocked(&mut self, from: usize, to: usize) -> Option<usize> {
        if !self.search(from, to, false) {
            return None;
        }
        let mut limit = None;
        let mut at = to;
        while at != from {
            let (prev, edge) = self.parent[at];
            if self.room(edge, prev) == 0 {
                limit = Some(edge);
            }
            at = prev;
        }
        limit
    }

    /// Take up to cap. Every augmentation preserves net draw and delivery at
    /// intermediate nodes, including terminals of earlier accepted batches.
    pub(crate) fn push(&mut self, from: usize, to: usize, cap: Power) -> (Power, Option<usize>) {
        let mut moved = 0;
        while moved < cap {
            if !self.search(from, to, true) {
                return (moved, self.blocked(from, to));
            }
            let mut amount = i128::from(cap - moved);
            let mut limit = None;
            let mut at = to;
            while at != from {
                let (prev, edge) = self.parent[at];
                let room = self.room(edge, prev);
                if room <= amount {
                    amount = room;
                    limit = Some(edge);
                }
                at = prev;
            }
            at = to;
            while at != from {
                let (prev, edge) = self.parent[at];
                let old = self.flow[edge];
                if !self.changed[edge] {
                    self.changed[edge] = true;
                    self.undo.push((edge, old));
                }
                self.flow[edge] = if self.method == Method::Flow {
                    old + amount * self.direction(edge, prev)
                } else {
                    old.abs() + amount
                };
                at = prev;
            }
            moved += amount as Power;
            if self.method == Method::Greedy && moved < cap {
                return (moved, limit);
            }
        }
        (moved, None)
    }
}
