//! Surplus sources charge stores, lowest store index first, as the full solver
//! does. Charging only adds to link use, so a closed edge stays closed and a
//! drained source stays drained: each subtree summary only ever loses ranks.

use super::dispatch::Supply;
use super::{Terminal, Tree, NONE};
use crate::{AllocInput, Allocation, ChargeMode, Power, SourceKind, TermStatus};

/// Index 0 takes any source, index 1 only free ones.
type Ranks = [usize; 2];

struct Charging<'a> {
    tree: &'a Tree,
    used: &'a mut [i128],
    // Ranks of the sources at each node, highest first so the next one pops.
    local: Vec<[Vec<usize>; 2]>,
    best: Vec<Ranks>,
}

impl Charging<'_> {
    fn open(&self, at: usize) -> bool {
        self.used[at] < self.tree.branches[at].capacity
    }

    fn refresh(&mut self, at: usize) -> bool {
        let mut best = [0, 1].map(|c| self.local[at][c].last().copied().unwrap_or(NONE));
        let mut child = at + 1;
        while child < self.tree.branches[at].end {
            if self.open(child) {
                best = [0, 1].map(|c| best[c].min(self.best[child][c]));
            }
            child = self.tree.branches[child].end;
        }
        std::mem::replace(&mut self.best[at], best) != best
    }

    // Lowest rank reachable from the store over open edges.
    fn first(&self, mut at: usize, class: usize) -> usize {
        let mut best = NONE;
        loop {
            best = best.min(self.best[at][class]);
            // A root has no capacity, so the walk ends there.
            if !self.open(at) {
                return best;
            }
            at = self.tree.branches[at].parent;
        }
    }

    // Take up to `max` from the source ranked `rank` along the unique path,
    // then refresh what changed. Taking all of `left` removes the rank.
    fn take(&mut self, store: usize, supply: (usize, usize, Power), max: Power) -> Power {
        let (rank, source, left) = supply;
        let (mut a, mut b, mut room) = (store, source, i128::from(max));
        let (mut up, mut down) = (Vec::new(), Vec::new());
        // Preorder numbers put ancestors first, so lift the larger one.
        while a != b {
            let (at, path) = if a > b {
                (&mut a, &mut up)
            } else {
                (&mut b, &mut down)
            };
            room = room.min(self.tree.branches[*at].capacity - self.used[*at]);
            path.push(*at);
            *at = self.tree.branches[*at].parent;
        }
        for &at in up.iter().chain(&down) {
            self.used[at] += room;
        }
        if room == i128::from(left) {
            for class in &mut self.local[source] {
                if let Some(at) = class.iter().rposition(|&r| r == rank) {
                    class.remove(at);
                }
            }
        }
        for at in up.into_iter().chain(down) {
            self.refresh(at);
        }
        let mut at = a;
        while self.refresh(at) && self.open(at) {
            at = self.tree.branches[at].parent;
        }
        room as Power
    }
}

pub(super) fn charge(
    tree: &Tree,
    input: &AllocInput,
    supplies: &mut [Supply],
    used: &mut [i128],
    out: &mut Allocation,
) {
    let want = |i: usize| {
        let store = &input.spec.stores[i];
        if input.topo.store_status[i] != TermStatus::Ok {
            return 0;
        }
        input.store_room[i].min(store.port.capacity())
    };
    if (0..input.spec.stores.len()).all(|i| want(i) == 0) {
        return;
    }
    let mut local: Vec<[Vec<usize>; 2]> = vec![Default::default(); used.len()];
    for (rank, s) in supplies.iter().enumerate().rev() {
        let Terminal::Source(i) = s.terminal else {
            continue;
        };
        if s.left != 0 {
            local[s.node][0].push(rank);
            if input.spec.sources[i].kind == SourceKind::Free {
                local[s.node][1].push(rank);
            }
        }
    }
    let mut charging = Charging {
        tree,
        best: vec![[NONE; 2]; used.len()],
        used,
        local,
    };
    for at in (0..charging.best.len()).rev() {
        charging.refresh(at);
    }
    for (i, store) in input.spec.stores.iter().enumerate() {
        let mut want = want(i);
        if want == 0 {
            continue;
        }
        let node = tree.index[store.port.node];
        let class = usize::from(store.charge != ChargeMode::Any);
        while want > 0 {
            let rank = charging.first(node, class);
            if rank == NONE {
                break;
            }
            let s = &mut supplies[rank];
            let Terminal::Source(source) = s.terminal else {
                unreachable!("only sources charge");
            };
            let moved = charging.take(node, (rank, s.node, s.left), want.min(s.left));
            debug_assert!(moved > 0);
            s.left -= moved;
            want -= moved;
            out.source_out[source] += moved;
            out.store_in[i] += moved;
        }
    }
}
