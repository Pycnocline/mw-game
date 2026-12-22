//! Ranked residual dispatch. Only a fully delivered request changes the
//! active supply lists. Partial routes are reversible in exact reverse order.
//!
//! 多端口储能的每个口是一路供给，几个口另外共用一份整台限额。限额见底的口在
//! 被找到时才从路径表里摘掉，记成一步“取走 0”，和取电一起按相反顺序撤回。

use super::charge::charge;
use super::compact::MAX_TOTAL;
use super::direct::draw;
use super::{Paths, Terminal, Tree, BUDGET, BUDGET_PER_ITEM, EMPTY, NONE};
use crate::route::Method;
use crate::shared::Pools;
use crate::solve::allocate_within;
use crate::supplies::Supplies;
use crate::{AllocInput, Allocation, Power, Wait};

mod pooled;

pub(super) struct Supply {
    pub(super) terminal: Terminal,
    pub(super) node: usize,
    pub(super) left: Power,
    next: u32,
}

struct Draw {
    rank: usize,
    join: usize,
    /// 0 表示这个口因整台限额见底被摘掉，没有取电。
    amount: Power,
    cut: Option<u32>,
}

struct Dispatch<'a> {
    active: Supplies,
    supplies: Vec<Supply>,
    paths: Paths<'a>,
    trial: Vec<Draw>,
    pools: Pools,
}

impl Tree {
    pub(in crate::scheduled) fn solve(&mut self, input: &AllocInput) -> Option<Allocation> {
        self.solve_after(input, None)
    }

    /// 同 [`Self::solve`]，但先一次供上 `served` 记下的各节点申请之和，不占端口额度，
    /// 再逐项处理 `input` 里的申请。`served` 须出自 [`Self::grants`]。不支持多端口储能。
    pub(in crate::scheduled) fn solve_after(
        &mut self,
        input: &AllocInput,
        served: Option<&[i64]>,
    ) -> Option<Allocation> {
        if served.is_none() && self.deep && !self.gave_up {
            let items = (input.spec.nodes + input.loads.len()) as u64;
            let budget = BUDGET + BUDGET_PER_ITEM * items;
            if let Some(found) = allocate_within(input, Method::Flow, budget) {
                return Some(found);
            }
            self.gave_up = true;
        }
        let mut total: Power = 0;
        let mut supplies = Vec::with_capacity(self.order.len());
        for &terminal in &self.order {
            let (port, left) = terminal.offer(input);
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
        if (supplies.len() < 2 && served.is_none()) || total > MAX_TOTAL {
            return None;
        }
        self.fold(input.loads, input.spec.links.len());
        let tree = &*self;
        let branches = tree.compact.branches.as_slice();
        let mut out = Allocation {
            source_out: vec![0; input.spec.sources.len()],
            store_out: vec![0; input.spec.stores.len()],
            store_in: vec![0; input.spec.stores.len()],
            ..Allocation::default()
        };
        for s in &mut supplies {
            s.node = tree.place(s.node);
        }
        let mut state = vec![EMPTY; branches.len()];
        if let Some(served) = served {
            for s in &supplies {
                *out.output(s.terminal) = s.left;
            }
            let flow = draw(&tree.compact, &mut supplies, served)?;
            for s in &supplies {
                *out.output(s.terminal) -= s.left;
            }
            for (state, flow) in state.iter_mut().zip(flow) {
                state.flow = flow;
            }
        }
        let mut active = Supplies::new(tree.compact.roots.len(), supplies.len());
        for (rank, s) in supplies.iter().enumerate().filter(|(_, s)| s.left != 0) {
            active.append(branches[s.node].root as usize, rank);
        }
        let mut pools = Pools::discharge(input);
        for (rank, s) in supplies.iter().enumerate() {
            if let Terminal::Store(i) = s.terminal {
                pools.join(i, rank, branches[s.node].root as usize);
            }
        }
        let mut paths = Paths { branches, state };
        for (rank, s) in supplies.iter_mut().enumerate().rev() {
            if s.left == 0 {
                continue;
            }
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
            pools,
        };
        out.loads = crate::solve::serve_at(
            input,
            branches.len(),
            |node| tree.place(node),
            |load| dispatch.request(tree.place(load.port.node), load.demand, &mut out),
        );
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

impl Allocation {
    fn output(&mut self, terminal: Terminal) -> &mut Power {
        match terminal {
            Terminal::Source(i) => &mut self.source_out[i],
            Terminal::Store(i) => &mut self.store_out[i],
        }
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
            let have = self.available(rank as usize);
            if have == 0 {
                self.hide(rank as usize);
                lower_bound = rank + 1;
                continue;
            }
            let (join, amount, cut) = self.paths.limit(load, s.node, need.min(have));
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
            // 这一笔用完了整台限额而口上还有余量：马上摘掉，否则它还排在
            // 下界之前，查找会提前停在更靠后的供给上。
            let rank = rank as usize;
            if need > 0 && self.supplies[rank].left > amount && self.available(rank) == 0 {
                self.hide(rank);
            }
        }
        for draw in self.trial.drain(..) {
            // 摘掉的口不必放回：整台限额到这里确实见底了。
            if draw.amount == 0 {
                continue;
            }
            let s = &mut self.supplies[draw.rank];
            s.left -= draw.amount;
            match s.terminal {
                Terminal::Source(i) => out.source_out[i] += draw.amount,
                Terminal::Store(i) => {
                    out.store_out[i] += draw.amount;
                    self.pools.take(i, draw.amount);
                }
            }
            if s.left == 0 {
                self.active.exhaust(root, draw.rank);
            }
        }
        self.retire_emptied();
        Wait::None
    }

    // The reference reports the LAST failed rank, which may precede a
    // successful partial draw. Undo later draws before inspecting a skipped
    // path, since a later saturation could hide its original bottleneck.
    fn rollback(&mut self, load: usize, root: usize) -> Option<(usize, Wait)> {
        let mut failure = None;
        let mut ranks = self.active.reversed(root);
        while failure.is_none() {
            let Some(rank) = ranks.next() else {
                break;
            };
            // 整台限额早先已见底的口不在供给链里，撤到它时直接放回。
            while self.trial.last().is_some_and(|d| d.rank > rank) {
                let draw = self.trial.pop().expect("checked");
                debug_assert_eq!(draw.amount, 0);
                self.paths.undo(load, &draw, &self.supplies[draw.rank]);
            }
            if self.trial.last().is_none_or(|d| d.rank != rank) {
                // 整台限额已见底的口没有被试过，不算失败。
                if self.available(rank) == 0 {
                    continue;
                }
                let s = &self.supplies[rank];
                let (_, amount, cut) = self.paths.limit(load, s.node, s.left);
                debug_assert_eq!(amount, 0);
                failure = Some((rank, Wait::Link(cut.unwrap() as usize)));
                break;
            }
            // 同一个口可能先取过电、随后又因限额见底被摘掉，两步都撤。
            while self.trial.last().is_some_and(|d| d.rank == rank) {
                let draw = self.trial.pop().expect("checked");
                self.paths.undo(load, &draw, &self.supplies[draw.rank]);
                if let Some(edge) = draw.cut {
                    failure = Some((rank, Wait::Link(edge as usize)));
                }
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
        if draw.amount == 0 {
            self.adjust(s.node, s.node, 0, true);
            return;
        }
        self.adjust(load, draw.join, -(draw.amount as i64), false);
        self.adjust(s.node, draw.join, draw.amount as i64, s.left == draw.amount);
    }
}
