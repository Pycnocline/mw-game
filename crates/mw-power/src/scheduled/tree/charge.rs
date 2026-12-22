//! Surplus sources charge stores, lowest store index first, as the full solver
//! does. Charging only adds to link use, so a closed edge stays closed and a
//! drained source stays drained: each subtree summary only ever loses ranks.

use super::dispatch::Supply;
use super::{Terminal, Tree, NONE};
use crate::shared::Pools;
use crate::{AllocInput, Allocation, ChargeMode, Power, SourceKind, TermStatus};

/// Index 0 takes any source, index 1 only free ones.
type Ranks = [u32; 2];

struct Charging<'a> {
    tree: &'a Tree,
    used: &'a mut [i64],
    supplies: &'a mut [Supply],
    // Lowest undrained source rank at each node, and the next one after a rank.
    local: Vec<Ranks>,
    next: Vec<Ranks>,
    best: Vec<Ranks>,
}

impl Charging<'_> {
    fn open(&self, at: usize) -> bool {
        self.used[at] < self.tree.compact.branches[at].capacity
    }

    fn end(&self, at: usize) -> usize {
        self.tree.compact.branches[at].end as usize
    }

    fn parent(&self, at: usize) -> usize {
        self.tree.compact.branches[at].parent as usize
    }

    fn refresh(&mut self, at: usize) -> bool {
        let mut best = self.local[at];
        for (class, rank) in best.iter_mut().enumerate() {
            while *rank != NONE && self.supplies[*rank as usize].left == 0 {
                *rank = self.next[*rank as usize][class];
            }
        }
        self.local[at] = best;
        let mut child = at + 1;
        while child < self.end(at) {
            if self.open(child) {
                best = [0, 1].map(|c| best[c].min(self.best[child][c]));
            }
            child = self.end(child);
        }
        std::mem::replace(&mut self.best[at], best) != best
    }

    // Lowest rank reachable from the store over open edges.
    fn first(&self, mut at: usize, class: usize) -> u32 {
        let mut best = NONE;
        loop {
            best = best.min(self.best[at][class]);
            // A root has no capacity, so the walk ends there.
            if !self.open(at) {
                return best;
            }
            at = self.parent(at);
        }
    }

    // Take up to `max` from the source ranked `rank` along the unique path,
    // then refresh what changed.
    fn take(&mut self, store: usize, rank: usize, max: Power) -> Power {
        let Supply { node, left, .. } = self.supplies[rank];
        let (mut a, mut b, mut room) = (store, node, max.min(left) as i64);
        let (mut up, mut down) = (Vec::new(), Vec::new());
        // Preorder numbers put ancestors first, so lift the larger one.
        while a != b {
            let (at, path) = if a > b {
                (&mut a, &mut up)
            } else {
                (&mut b, &mut down)
            };
            room = room.min(self.tree.compact.branches[*at].capacity - self.used[*at]);
            path.push(*at);
            *at = self.parent(*at);
        }
        for &at in up.iter().chain(&down) {
            self.used[at] += room;
        }
        self.supplies[rank].left -= room as Power;
        for at in up.into_iter().chain(down) {
            self.refresh(at);
        }
        let mut at = a;
        while self.refresh(at) && self.open(at) {
            at = self.parent(at);
        }
        room as Power
    }
}

pub(super) fn charge(
    tree: &Tree,
    input: &AllocInput,
    supplies: &mut [Supply],
    used: &mut [i64],
    out: &mut Allocation,
) {
    let want = |i: usize| {
        let store = &input.spec.stores[i];
        if input.topo.store_status[i] != TermStatus::Ok {
            return 0;
        }
        input.store_room[i].min(store.port.capacity())
    };
    let class = |i: usize| usize::from(input.spec.stores[i].charge != ChargeMode::Any);
    let branches = &tree.compact.branches;
    // Which kinds of source still have something left on each network.
    let mut spare = vec![[false; 2]; tree.compact.roots.len()];
    for s in supplies.iter().filter(|s| s.left != 0) {
        if let Terminal::Source(i) = s.terminal {
            let found = &mut spare[branches[s.node].root as usize];
            found[0] = true;
            found[1] |= input.spec.sources[i].kind == SourceKind::Free;
        }
    }
    let root = |i: usize| branches[tree.place(input.spec.stores[i].port.node)].root as usize;
    let mut hungry: Vec<usize> = (0..input.spec.stores.len())
        .filter(|&i| want(i) != 0)
        .collect();
    hungry.retain(|&i| spare[root(i)][class(i)]);
    if hungry.is_empty() {
        return;
    }
    let mut local = vec![[NONE; 2]; used.len()];
    let mut next = vec![[NONE; 2]; supplies.len()];
    for (rank, s) in supplies.iter().enumerate().rev() {
        let Terminal::Source(i) = s.terminal else {
            continue;
        };
        if s.left != 0 {
            let free = input.spec.sources[i].kind == SourceKind::Free;
            for class in 0..=usize::from(free) {
                next[rank][class] = std::mem::replace(&mut local[s.node][class], rank as u32);
            }
        }
    }
    let mut charging = Charging {
        tree,
        best: vec![[NONE; 2]; used.len()],
        used,
        supplies,
        local,
        next,
    };
    let mut networks: Vec<_> = hungry.iter().map(|&i| root(i)).collect();
    networks.sort_unstable();
    networks.dedup();
    for network in networks {
        let start = tree.compact.roots[network] as usize;
        for at in (start..charging.end(start)).rev() {
            charging.refresh(at);
        }
    }
    // 同一储能的几个口共用一份充电限额。
    let mut rooms = Pools::charge(input);
    for i in hungry {
        let mut want = rooms.cap(i, want(i), std::iter::empty());
        let node = tree.place(input.spec.stores[i].port.node);
        while want > 0 {
            let rank = charging.first(node, class(i));
            if rank == NONE {
                break;
            }
            let rank = rank as usize;
            let Terminal::Source(source) = charging.supplies[rank].terminal else {
                unreachable!("only sources charge");
            };
            let moved = charging.take(node, rank, want);
            debug_assert!(moved > 0);
            want -= moved;
            out.source_out[source] += moved;
            out.store_in[i] += moved;
        }
        rooms.take(i, out.store_in[i]);
    }
}
