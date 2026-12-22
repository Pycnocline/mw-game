//! Ordered residual routing on many-source forests. DFS numbers put each
//! subtree in one interval, so the child summaries need no per-node lists.
//! Stores discharge as ordinary ranked supplies, then charge from what is left.
mod charge;
mod compact;
mod direct;
mod dispatch;
mod grants;

use crate::components::{Components, Graph};
use crate::{Grid, LoadReq, Power, TermStatus};
use compact::{Branch, Compact, Wire};
pub(super) use grants::Grants;

/// 深树上两种算法各有坏情况：分级计划每笔申请要沿父链走几遍，通用求解在
/// 缆段大量卡住时会对每个负载试遍所有供给。一般情况通用求解更快，所以先
/// 让它在这个工作量内试，超了再换分级计划；两者结果逐字段相同。
const DEEP: u32 = 1024;
const BUDGET: u64 = 2_000_000;
const BUDGET_PER_ITEM: u64 = 4;

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct State {
    // Positive in the upward search direction (load towards source).
    flow: i64,
    local: u32,
    best: u32,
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
    /// Grid node to depth-first number.
    index: Vec<u32>,
    wires: Vec<Wire>,
    /// Nodes that hold a terminal or have asked for power on this layout.
    pinned: Vec<bool>,
    compact: Compact,
    // Sorted once by priority, sources before stores and then by index,
    // independent of current fuel and charge.
    order: Vec<Terminal>,
    /// 树深超过 `DEEP`。
    deep: bool,
    /// 超过一次预算后直接走分级计划，直到拓扑变化重建计划。只影响快慢。
    gave_up: bool,
}

impl Tree {
    pub(super) fn build(grid: &Grid) -> Option<Self> {
        let spec = grid.spec();
        if spec.sources.len() < 64
            || spec.links.is_empty()
            || spec.links.len() >= spec.nodes
            || u32::try_from(spec.nodes).is_err()
            || u32::try_from(spec.sources.len() + spec.stores.len()).is_err()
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
        let index: Vec<_> = nodes.iter().map(|v| v.first as u32).collect();
        let mut wires = vec![
            Wire {
                parent: NONE,
                end: 0,
                edge: NONE,
                children: 0,
                capacity: 0
            };
            nodes.len()
        ];
        for v in nodes {
            let w = &mut wires[v.first];
            w.end = v.end as u32;
            if v.parent != usize::MAX {
                w.parent = index[v.parent];
                w.edge = v.edge as u32;
                w.capacity = spec.links[v.edge].capacity;
            }
        }
        let mut depth = vec![0u32; wires.len()];
        for i in 0..wires.len() {
            let parent = wires[i].parent as usize;
            if wires[i].parent != NONE {
                wires[parent].children += 1;
                depth[i] = depth[parent] + 1;
            }
        }
        let deep = depth.iter().any(|&d| d > DEEP);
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
        let mut pinned = vec![false; wires.len()];
        for &terminal in &order {
            let port = match terminal {
                Terminal::Source(i) => spec.sources[i].port,
                Terminal::Store(i) => spec.stores[i].port,
            };
            pinned[index[port.node] as usize] = true;
        }
        Some(Self {
            index,
            wires,
            pinned,
            compact: Compact::default(),
            order,
            deep,
            gave_up: false,
        })
    }

    /// Give every requesting node its own place in the folded tree. Machines
    /// ask from the same nodes over and over, so this soon stops changing.
    /// Returns whether the folded numbering changed.
    pub(super) fn fold(&mut self, loads: &[LoadReq], links: usize) -> bool {
        let mut stale = self.compact.index.is_empty();
        for load in loads {
            let Some(&at) = self.index.get(load.port.node) else {
                continue;
            };
            if !std::mem::replace(&mut self.pinned[at as usize], true) {
                stale |= self.compact.index.get(at as usize) == Some(&NONE);
            }
        }
        if stale {
            self.compact = Compact::new(&self.wires, &self.pinned, links);
        }
        stale
    }

    pub(super) fn is_deep(&self) -> bool {
        self.deep
    }

    /// Where a grid node sits in the folded tree. Only for pinned nodes.
    fn place(&self, node: usize) -> usize {
        self.compact.index[self.index[node] as usize] as usize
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
    fn first(&self, mut at: usize, lower_bound: u32) -> u32 {
        let mut best = NONE;
        loop {
            let b = &self.branches[at];
            let s = self.state[at];
            best = best.min(s.best);
            if s.flow == b.capacity || best == lower_bound {
                return best;
            }
            at = b.parent as usize;
        }
    }

    fn refresh(&mut self, at: usize) -> bool {
        let mut best = self.state[at].local;
        let mut child = at + 1;
        let end = self.branches[at].end as usize;
        while child < end {
            let b = &self.branches[child];
            let s = self.state[child];
            if s.flow > -b.capacity {
                best = best.min(s.best);
            }
            child = b.end as usize;
        }
        std::mem::replace(&mut self.state[at].best, best) != best
    }

    // Find the common ancestor and limiting edge in one pass. At equal
    // limits prefer the first edge from the load, just like Routes::push.
    fn limit(&self, mut load: usize, mut source: usize, max: Power) -> (usize, Power, Option<u32>) {
        let mut room = max as i64;
        let mut cut = None;
        while !(load..self.branches[load].end as usize).contains(&source) {
            let b = &self.branches[load];
            let up = b.capacity - self.state[load].flow;
            if up < room {
                room = up;
                cut = Some(b.low_edge);
            }
            load = b.parent as usize;
        }
        let mut down_limit = room;
        while source != load {
            let b = &self.branches[source];
            let down = b.capacity + self.state[source].flow;
            if down < room && down <= down_limit {
                down_limit = down;
                cut = Some(b.high_edge);
            }
            source = b.parent as usize;
        }
        (load, down_limit as Power, cut)
    }

    // Signed delta also handles rollback. Propagate a changed minimum
    // only through open child edges. A reversal can reopen a closed edge.
    fn adjust(&mut self, mut at: usize, join: usize, delta: i64, mut dirty: bool) {
        while at != join {
            let b = &self.branches[at];
            let changed = dirty && self.refresh(at);
            let flow = &mut self.state[at].flow;
            let open = *flow > -b.capacity;
            *flow += delta;
            let now = *flow > -b.capacity;
            dirty = open != now || (now && changed);
            at = b.parent as usize;
        }
        while dirty && self.refresh(at) {
            let b = &self.branches[at];
            dirty = self.state[at].flow > -b.capacity;
            at = b.parent as usize;
        }
    }
}
