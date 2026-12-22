//! Ordered residual routing on many-source forests. DFS numbers put each
//! subtree in one interval, so the child summaries need no per-node lists.
//! Stores discharge as ordinary ranked supplies, then charge from what is left.
mod charge;
mod dispatch;

use crate::components::{Components, Graph};
use crate::{Grid, Power, TermStatus};

const NONE: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Branch {
    parent: usize,
    root: usize,
    end: usize,
    edge: usize,
    capacity: i128,
}

#[derive(Clone, Copy)]
struct State {
    // Positive in the upward search direction (load towards source).
    flow: i128,
    local: usize,
    best: usize,
}

const EMPTY: State = State {
    flow: 0,
    local: NONE,
    best: NONE,
};

/// A dischargeable terminal, by its index in the grid.
#[derive(Clone, Copy)]
enum Terminal {
    Source(usize),
    Store(usize),
}

pub(super) struct Tree {
    groups: usize,
    index: Vec<usize>,
    branches: Vec<Branch>,
    // Sorted once by priority, sources before stores and then by index,
    // independent of current fuel and charge.
    order: Vec<Terminal>,
}

impl Tree {
    pub(super) fn build(grid: &Grid) -> Option<Self> {
        let spec = grid.spec();
        // 多端口储能的几个口共用限额，分级计划按独立供给处理它们，交给通用求解器。
        if spec.sources.len() < 64
            || spec.links.is_empty()
            || spec.links.len() >= spec.nodes
            || spec.has_shared_stores()
        {
            return None;
        }
        let graph = Graph::new(spec, grid.topology());
        // A summary refresh scans the direct children. Leave wide hubs to
        // the existing dispatcher, which can consume adjacent ranks cheaply.
        if graph.adj.len() != spec.nodes || graph.adj.iter().any(|list| list.len() > 32) {
            return None;
        }
        let nodes = Components::new(&graph.adj).into_forest()?;
        let index: Vec<_> = nodes.iter().map(|v| v.first).collect();
        let mut branches = vec![
            Branch {
                parent: NONE,
                root: NONE,
                end: 0,
                edge: NONE,
                capacity: 0
            };
            nodes.len()
        ];
        for v in nodes {
            let b = &mut branches[v.first];
            b.end = v.end;
            if v.parent != NONE {
                b.parent = index[v.parent];
                b.edge = v.edge;
                b.capacity = spec.links[v.edge].capacity.into();
            }
        }
        // Bound the work of propagation even for a long chain of loads
        // consuming same-node generators one at a time. Compact component
        // IDs keep the per-solve supply lists proportional to tree count.
        let mut depth = vec![0u16; branches.len()];
        let mut groups = 0;
        for (i, b) in branches.iter_mut().enumerate() {
            if b.parent == NONE {
                groups += 1;
            } else {
                depth[i] = depth[b.parent] + 1;
                if depth[i] > 1024 {
                    return None;
                }
            }
            b.root = groups - 1;
        }
        let topo = grid.topology();
        let sources = (0..spec.sources.len())
            .filter(|&i| topo.source_status[i] == TermStatus::Ok)
            .map(Terminal::Source);
        // Retired stores keep their slot but leave the grid.
        let stores = (0..spec.stores.len())
            .filter(|&i| topo.store_status[i] == TermStatus::Ok)
            .map(Terminal::Store);
        let mut order: Vec<_> = sources.chain(stores).collect();
        order.sort_by_key(|&t| match t {
            Terminal::Source(i) => spec.sources[i].priority,
            Terminal::Store(i) => spec.stores[i].priority,
        });
        Some(Self {
            groups,
            index,
            branches,
            order,
        })
    }
}

struct Paths<'a> {
    branches: &'a [Branch],
    state: Vec<State>,
}

impl Paths<'_> {
    // At each reachable ancestor, consider its best descending path.
    // Any down-and-back detour can be dropped on a tree. A saturated
    // upward edge excludes all sources outside the current subtree.
    fn first(&self, mut at: usize, lower_bound: usize) -> usize {
        let mut best = NONE;
        loop {
            let b = &self.branches[at];
            let s = self.state[at];
            best = best.min(s.best);
            if s.flow == b.capacity || best == lower_bound {
                return best;
            }
            at = b.parent;
        }
    }

    fn refresh(&mut self, at: usize) -> bool {
        let mut best = self.state[at].local;
        let mut child = at + 1;
        while child < self.branches[at].end {
            let b = &self.branches[child];
            let s = self.state[child];
            if s.flow > -b.capacity {
                best = best.min(s.best);
            }
            child = b.end;
        }
        std::mem::replace(&mut self.state[at].best, best) != best
    }

    // Find the common ancestor and limiting edge in one pass. At equal
    // limits prefer the first edge from the load, just like Routes::push.
    fn limit(
        &self,
        mut load: usize,
        mut source: usize,
        max: Power,
    ) -> (usize, Power, Option<usize>) {
        let mut room = i128::from(max);
        let mut cut = None;
        while !(load..self.branches[load].end).contains(&source) {
            let b = &self.branches[load];
            let up = b.capacity - self.state[load].flow;
            if up < room {
                room = up;
                cut = Some(b.edge);
            }
            load = b.parent;
        }
        let mut down_limit = room;
        while source != load {
            let b = &self.branches[source];
            let down = b.capacity + self.state[source].flow;
            if down < room && down <= down_limit {
                down_limit = down;
                cut = Some(b.edge);
            }
            source = b.parent;
        }
        (load, down_limit as Power, cut)
    }

    // Signed delta also handles rollback. Propagate a changed minimum
    // only through open child edges. A reversal can reopen a closed edge.
    fn adjust(&mut self, mut at: usize, join: usize, delta: i128, mut dirty: bool) {
        while at != join {
            let b = &self.branches[at];
            let changed = dirty && self.refresh(at);
            let flow = &mut self.state[at].flow;
            let open = *flow > -b.capacity;
            *flow += delta;
            let now = *flow > -b.capacity;
            dirty = open != now || (now && changed);
            at = b.parent;
        }
        while dirty && self.refresh(at) {
            let b = &self.branches[at];
            dirty = self.state[at].flow > -b.capacity;
            at = b.parent;
        }
    }
}
