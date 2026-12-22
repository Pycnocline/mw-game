//! Power paths in stable link order. Search starts at the load and ends at
//! a supply. Each link has one capacity shared by both directions.

use crate::components::{Components, Graph};
use crate::{GridSpec, LinkKind, Power, Topology, Wait};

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
    graph: Graph<'a>,
    method: Method,
    components: Components,
    // Last saturated tree edge, valid for the current load until flow changes.
    cut: Option<(usize, usize)>,
    // Filled lazily, independently on each tree with one remaining supply.
    shortfall: Vec<Wait>,
    shortfall_valid: Vec<bool>,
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
    /// 查找走过的步数，用来判断这张网对逐请求查找是否太贵。
    pub(crate) spent: u64,
}

impl<'a> Routes<'a> {
    pub(crate) fn new(spec: &'a GridSpec, topo: &Topology, method: Method) -> Self {
        let graph = Graph::new(spec, topo);
        let nodes = graph.adj.len();
        Self {
            spent: 0,
            components: Components::new(&graph.adj),
            cut: None,
            shortfall: Vec::new(),
            shortfall_valid: Vec::new(),
            graph,
            method,
            flow: vec![0; spec.links.len()],
            changed: vec![false; spec.links.len()],
            undo: Vec::new(),
            seen: vec![false; nodes],
            parent: vec![(0, 0); nodes],
            queue: Vec::new(),
        }
    }

    pub(crate) fn finish_batch(&mut self, accepted: bool) {
        self.cut = None;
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
        if self.graph.links[edge].a == from {
            1
        } else {
            -1
        }
    }

    /// Whether a one-way valve blocks a search step from `from` across `edge`. The search
    /// runs from the load to the supply, so power crosses the valve against the step:
    /// stepping out of side `a` would send power from `b` to `a`.
    fn against_valve(&self, edge: usize, from: usize) -> bool {
        let link = &self.graph.links[edge];
        link.kind == LinkKind::Diode && link.a == from
    }

    fn room(&self, edge: usize, from: usize) -> i128 {
        if self.against_valve(edge, from) {
            // Only earlier forward flow can be taken back, and only when reversals are allowed.
            return if self.method == Method::Flow {
                -self.flow[edge]
            } else {
                0
            };
        }
        let taken = if self.method == Method::Flow {
            self.flow[edge] * self.direction(edge, from)
        } else {
            self.flow[edge].abs()
        };
        i128::from(self.graph.links[edge].capacity) - taken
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
                self.spent += head as u64;
                return true;
            }
            for &(edge, other) in &self.graph.adj[n] {
                if self.seen[other]
                    || (respect_capacity && self.room(edge, n) == 0)
                    || (!respect_capacity && self.against_valve(edge, n))
                {
                    continue;
                }
                self.seen[other] = true;
                self.parent[other] = (n, edge);
                self.queue.push(other);
            }
        }
        self.spent += self.queue.len() as u64;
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

    pub(crate) fn root(&self, node: usize) -> usize {
        self.components.root(self.graph.index(node))
    }

    pub(crate) fn consumed(&mut self, root: usize) {
        if let Some(valid) = self.shortfall_valid.get_mut(root) {
            *valid = false;
        }
    }

    // A sole remaining supply smaller than the batch cannot grant it.
    // On a tree, compute the exact failure for every load in one traversal
    // instead of reserving and rolling back the same partial path each time.
    // At equal minima the edge nearest the load wins. An exact delivery of
    // all remaining power leaves SourceShort, even if it fills the last edge.
    pub(crate) fn shortfall(&mut self, load: usize, supply: usize, have: Power) -> Option<Wait> {
        if load == supply {
            return Some(Wait::SourceShort);
        }
        let (load, supply) = (self.graph.index(load), self.graph.index(supply));
        if !self.components.tree(supply) {
            return None;
        }
        let root = self.components.root(supply);
        if self.shortfall_valid.is_empty() {
            self.shortfall_valid.resize(self.graph.adj.len(), false);
            self.shortfall
                .resize(self.graph.adj.len(), Wait::SourceShort);
        }
        if self.shortfall_valid[root] {
            return Some(self.shortfall[load]);
        }
        self.shortfall_valid[root] = true;
        self.shortfall[supply] = Wait::SourceShort;
        let mut stack = vec![(supply, usize::MAX, i128::from(have))];
        while let Some((node, prev, limit)) = stack.pop() {
            for &(edge, next) in &self.graph.adj[node] {
                if next == prev {
                    continue;
                }
                let room = self.room(edge, next);
                self.shortfall[next] = if room <= limit && room < i128::from(have) {
                    Wait::Link(edge)
                } else {
                    self.shortfall[node]
                };
                stack.push((next, node, room.min(limit)));
            }
        }
        Some(self.shortfall[load])
    }

    /// Take up to cap. Every augmentation preserves net draw and delivery at
    /// intermediate nodes, including terminals of earlier accepted batches.
    pub(crate) fn push(&mut self, from: usize, to: usize, cap: Power) -> (Power, Option<usize>) {
        self.spent += 1;
        if from == to {
            self.cut = None;
            return (cap, None);
        }
        let (from, to) = (self.graph.index(from), self.graph.index(to));
        if self.components.root(from) != self.components.root(to) {
            return (0, None);
        }
        let tree = self.components.tree(from);
        if tree {
            if let Some((previous, edge)) = self.cut {
                let link = self.graph.links[edge];
                if previous == from && self.components.crosses(from, to, edge, link.a, link.b) {
                    return (0, Some(edge));
                }
            }
            self.components.path(from, to, &mut self.parent);
        }
        let mut moved = 0;
        while moved < cap {
            if !tree && !self.search(from, to, true) {
                return (moved, self.blocked(from, to));
            }
            let mut amount = i128::from(cap - moved);
            let mut limit = None;
            let mut at = to;
            while at != from {
                self.spent += 1;
                let (prev, edge) = self.parent[at];
                let room = self.room(edge, prev);
                if room <= amount {
                    amount = room;
                    limit = Some(edge);
                }
                at = prev;
            }
            // On a unique path the first saturated edge from the load
            // explains every further supply beyond that cut.
            if tree {
                self.cut = limit.map(|edge| (from, edge));
                if amount == 0 {
                    return (moved, limit);
                }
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
            if (tree || self.method == Method::Greedy) && moved < cap {
                return (moved, limit);
            }
        }
        (moved, None)
    }
}
