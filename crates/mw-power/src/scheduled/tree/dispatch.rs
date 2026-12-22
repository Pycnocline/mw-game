//! Ranked residual dispatch. Only a fully delivered request changes the
//! active supply lists. Partial routes are reversible in exact reverse order.

use super::charge::charge;
use super::compact::MAX_TOTAL;
use super::{Paths, Terminal, Tree, EMPTY, NONE};
use crate::supplies::Supplies;
use crate::{AllocInput, Allocation, Power, Wait};

pub(super) struct Supply {
    pub(super) terminal: Terminal,
    pub(super) node: usize,
    pub(super) left: Power,
    next: u32,
}

struct Draw {
    rank: usize,
    join: usize,
    amount: Power,
    cut: Option<u32>,
}

struct Dispatch<'a> {
    active: Supplies,
    supplies: Vec<Supply>,
    paths: Paths<'a>,
    trial: Vec<Draw>,
}

impl Tree {
    pub(in crate::scheduled) fn solve(&mut self, input: &AllocInput) -> Option<Allocation> {
        let mut total: Power = 0;
        let mut supplies = Vec::with_capacity(self.order.len());
        for &terminal in &self.order {
            let (port, left) = match terminal {
                Terminal::Source(i) => {
                    let s = &input.spec.sources[i];
                    (s.port, input.source_avail[i].min(s.max_output))
                }
                Terminal::Store(i) => (input.spec.stores[i].port, input.store_avail[i]),
            };
            let left = left.min(port.capacity());
            if left != 0 {
                total = total.checked_add(left)?;
                supplies.push(Supply {
                    terminal,
                    node: port.node,
                    left,
                    next: NONE,
                });
            }
        }
        // A single short source benefits from the general solver's
        // all-load shortfall cache.
        if supplies.len() < 2 || total > MAX_TOTAL {
            return None;
        }
        self.fold(input);
        let tree = &*self;
        let branches = tree.compact.branches.as_slice();
        let mut active = Supplies::new(tree.compact.roots.len(), supplies.len());
        for (rank, s) in supplies.iter_mut().enumerate() {
            s.node = tree.place(s.node);
            active.append(branches[s.node].root as usize, rank);
        }
        let mut paths = Paths {
            branches,
            state: vec![EMPTY; branches.len()],
        };
        for (rank, s) in supplies.iter_mut().enumerate().rev() {
            s.next = std::mem::replace(&mut paths.state[s.node].local, rank as u32);
        }
        for i in (0..paths.state.len()).rev() {
            paths.refresh(i);
        }
        let mut dispatch = Dispatch {
            active,
            supplies,
            paths,
            trial: Vec::new(),
        };
        let mut out = Allocation {
            source_out: vec![0; input.spec.sources.len()],
            store_out: vec![0; input.spec.stores.len()],
            store_in: vec![0; input.spec.stores.len()],
            ..Allocation::default()
        };
        out.loads = crate::solve::serve(input, |load| {
            dispatch.request(tree.place(load.port.node), load.demand, &mut out)
        });
        // Charging adds to what delivery already uses and never reverses it.
        let mut used: Vec<i64> = dispatch.paths.state.iter().map(|s| s.flow.abs()).collect();
        charge(tree, input, &mut dispatch.supplies, &mut used, &mut out);
        out.link_used = tree
            .compact
            .owner
            .iter()
            .map(|&at| used.get(at as usize).map_or(0, |&flow| flow as Power))
            .collect();
        Some(out)
    }
}

impl Dispatch<'_> {
    fn request(&mut self, load: usize, mut need: Power, out: &mut Allocation) -> Wait {
        let root = self.paths.branches[load].root as usize;
        let first = self.active.local(root).next();
        let Some(first) = first else {
            return self.active.wait(root, None);
        };
        let mut lower_bound = first as u32;
        while need > 0 {
            let rank = self.paths.first(load, lower_bound);
            if rank == NONE {
                let failure = self.rollback(load, root);
                return self.active.wait(root, failure);
            }
            // Every draw either finishes the batch, exhausts this source,
            // or cuts its path. Paths from this same load can only lose
            // capacity in their search direction, so ranks increase.
            let s = &self.supplies[rank as usize];
            let (join, amount, cut) = self.paths.limit(load, s.node, need.min(s.left));
            debug_assert!(amount > 0);
            self.trial.push(Draw {
                rank: rank as usize,
                join,
                amount,
                cut,
            });
            if amount == s.left {
                self.paths.state[s.node].local = s.next;
            }
            self.paths
                .adjust(s.node, join, -(amount as i64), amount == s.left);
            self.paths.adjust(load, join, amount as i64, false);
            lower_bound = rank + 1;
            need -= amount;
        }
        for draw in self.trial.drain(..) {
            let s = &mut self.supplies[draw.rank];
            s.left -= draw.amount;
            match s.terminal {
                Terminal::Source(i) => out.source_out[i] += draw.amount,
                Terminal::Store(i) => out.store_out[i] += draw.amount,
            }
            if s.left == 0 {
                self.active.exhaust(root, draw.rank);
            }
        }
        Wait::None
    }

    // The reference reports the LAST failed rank, which may precede a
    // successful partial draw. Undo later draws before inspecting a skipped
    // path, since a later saturation could hide its original bottleneck.
    fn rollback(&mut self, load: usize, root: usize) -> Option<(usize, Wait)> {
        let mut failure = None;
        for rank in self.active.reversed(root) {
            if self.trial.last().is_none_or(|d| d.rank != rank) {
                let s = &self.supplies[rank];
                let (_, amount, cut) = self.paths.limit(load, s.node, s.left);
                debug_assert_eq!(amount, 0);
                failure = Some((rank, Wait::Link(cut.unwrap() as usize)));
                break;
            }
            let draw = self.trial.pop().unwrap();
            self.paths.undo(load, &draw, &self.supplies[draw.rank]);
            if let Some(edge) = draw.cut {
                failure = Some((rank, Wait::Link(edge as usize)));
                break;
            }
        }
        while let Some(draw) = self.trial.pop() {
            self.paths.undo(load, &draw, &self.supplies[draw.rank]);
        }
        failure
    }
}

impl Paths<'_> {
    fn undo(&mut self, load: usize, draw: &Draw, s: &Supply) {
        self.state[s.node].local = draw.rank as u32;
        self.adjust(load, draw.join, -(draw.amount as i64), false);
        self.adjust(s.node, draw.join, draw.amount as i64, s.left == draw.amount);
    }
}
