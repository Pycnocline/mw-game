//! 多端口储能：几个端口条目共用一个存量槽。
//!
//! 主条目记容量、漏电和功率上限，附加条目的 [`Store::shared`] 指向它。各条目的存量
//! 始终写成一样的值，只读存量的求解器不必区分。要结算流量的地方按主条目下标汇总：
//! 整台每秒放出（充入）的量不超过主条目端口的上限，各口另受自己端口的限制。
//! 端口之间不连通，能量只能先记进存量再从别的口放出。

use crate::{AllocInput, Allocation, Energy, Grid, GridSpec, Port, Power, Store, Wait};
use std::sync::Arc;

impl GridSpec {
    /// 是否有储能挂了附加端口。
    pub(crate) fn has_shared_stores(&self) -> bool {
        self.stores.iter().any(|s| s.shared.is_some())
    }

    pub(crate) fn slot_flows(&self, alloc: &Allocation) -> SlotFlows {
        if !self.has_shared_stores() {
            return SlotFlows(Vec::new());
        }
        let mut rows = vec![(0, 0, false); self.stores.len()];
        for (i, store) in self.stores.iter().enumerate() {
            let row = &mut rows[store.shared.unwrap_or(i)];
            row.0 += alloc.store_out[i];
            row.1 += alloc.store_in[i];
            row.2 |= store.shared.is_some() && store.port.node != usize::MAX;
        }
        SlotFlows(rows)
    }
}

/// 按主条目汇总的 `(放出, 充入, 是否多端口)`。没有附加端口时为空。
pub(crate) struct SlotFlows(Vec<(Power, Power, bool)>);

impl SlotFlows {
    pub(crate) fn any(&self) -> bool {
        !self.0.is_empty()
    }

    pub(crate) fn get(&self, i: usize, alloc: &Allocation) -> (Power, Power) {
        self.0
            .get(i)
            .map_or_else(|| (alloc.store_out[i], alloc.store_in[i]), |r| (r.0, r.1))
    }

    pub(crate) fn multi_port(&self, i: usize) -> bool {
        self.0.get(i).is_some_and(|r| r.2)
    }
}

impl Grid {
    /// 给 `store` 这台储能再挂一个端口，返回端口条目的下标。它和主条目共用存量，
    /// 漏电与整台功率上限只按主条目算。`store` 必须是主条目。
    pub fn add_store_port(&mut self, store: usize, port: Port) -> usize {
        let primary = self.spec.stores[store];
        assert!(primary.shared.is_none(), "ports hang on a primary store");
        let held = self.stored[store];
        let index = self.add_store(Store {
            port,
            leak: 0,
            shared: Some(store),
            ..primary
        });
        self.stored[index] = held;
        index
    }

    /// 写入整台储能的存量，从任一端口写都一样。
    pub fn set_stored(&mut self, store: usize, energy: Energy) {
        let slot = self.spec.stores[store].shared.unwrap_or(store);
        let value = energy.min(self.spec.stores[slot].capacity);
        if self.stored[slot] != value {
            self.stored[slot] = value;
            self.mirror_shared();
            Arc::make_mut(&mut self.supply);
        }
    }

    /// Take a store off the grid and return the energy it held. Retiring an extra port
    /// returns nothing; retiring the primary takes all its ports off as well.
    pub fn retire_store(&mut self, store: usize) -> Energy {
        let extra = self.spec.stores[store].shared.is_some();
        for (i, s) in self.spec.stores.iter_mut().enumerate() {
            if i == store || s.shared == Some(store) {
                s.port.node = usize::MAX;
                if i != store {
                    self.stored[i] = 0;
                }
            }
        }
        self.rebuild_after_edit();
        let held = std::mem::take(&mut self.stored[store]);
        if extra {
            0
        } else {
            held
        }
    }

    pub(crate) fn mirror_shared(&mut self) {
        for i in 0..self.spec.stores.len() {
            let s = &self.spec.stores[i];
            if let Some(slot) = s.shared.filter(|_| s.port.node != usize::MAX) {
                self.stored[i] = self.stored[slot];
            }
        }
    }

    /// 多端口储能的充放两侧可能在不同电网，一侧的变化要等到下次求解另一侧才知道。
    /// 存量低到限制了放电而且有负载在等，或者空位小到限制了充电时，逐毫秒推进，
    /// 结果才与推进的切法无关。两种情况都在整台功率上限那么多毫单位内结束。
    pub(crate) fn ports_need_step(
        &self,
        slot: usize,
        alloc: &Allocation,
        out: Power,
        fill: Power,
        drain: Power,
    ) -> bool {
        let store = &self.spec.stores[slot];
        let limit = store.port.capacity();
        let held = self.stored[slot];
        let waiting = || {
            alloc.loads.iter().any(|l| {
                l.granted == 0 && matches!(l.wait, Wait::SourceShort | Wait::NoPath | Wait::Link(_))
            })
        };
        (fill > out + store.leak && held < limit && waiting())
            || (out > 0 && drain > fill && store.capacity - held < limit)
    }
}

/// 一次求解里各台多端口储能剩下的整台限额。单端口电网里是空表。
pub(crate) struct Pools {
    /// 端口条目 → 限额下标，单端口储能是 `usize::MAX`。
    slot: Vec<usize>,
    left: Vec<Power>,
    /// 各台储能在供给表里的 `(名次, 连通块)`。
    members: Vec<Vec<(usize, usize)>>,
    touched: Vec<usize>,
}

impl Pools {
    fn new(spec: &GridSpec, avail: &[Power]) -> Self {
        let mut pools = Self {
            slot: Vec::new(),
            left: Vec::new(),
            members: Vec::new(),
            touched: Vec::new(),
        };
        if !spec.has_shared_stores() {
            return pools;
        }
        pools.slot = vec![usize::MAX; spec.stores.len()];
        for (i, store) in spec.stores.iter().enumerate() {
            if let Some(primary) = store.shared {
                pools.slot[primary] = primary;
                pools.slot[i] = primary;
            }
        }
        pools.left = spec
            .stores
            .iter()
            .zip(avail)
            .map(|(s, &a)| a.min(s.port.capacity()))
            .collect();
        pools.members = vec![Vec::new(); spec.stores.len()];
        pools
    }

    pub(crate) fn discharge(input: &AllocInput) -> Self {
        Self::new(input.spec, &input.store_avail)
    }

    pub(crate) fn charge(input: &AllocInput) -> Self {
        Self::new(input.spec, &input.store_room)
    }

    fn of(&self, store: usize) -> Option<usize> {
        self.slot.get(store).copied().filter(|&s| s != usize::MAX)
    }

    pub(crate) fn join(&mut self, store: usize, rank: usize, root: usize) {
        if let Some(slot) = self.of(store) {
            self.members[slot].push((rank, root));
        }
    }

    /// `own` 是这个口自己还能走的量，`pending` 是本批已试走的各储能端口。
    pub(crate) fn cap(
        &self,
        store: usize,
        own: Power,
        pending: impl Iterator<Item = (usize, Power)>,
    ) -> Power {
        let Some(slot) = self.of(store) else {
            return own;
        };
        let used: Power = pending
            .filter(|&(j, _)| self.of(j) == Some(slot))
            .map(|(_, moved)| moved)
            .sum();
        own.min(self.left[slot] - used)
    }

    /// 记下已批准的用量，返回这个口是否和别的口共用限额。
    pub(crate) fn take(&mut self, store: usize, moved: Power) -> bool {
        let Some(slot) = self.of(store) else {
            return false;
        };
        if moved > 0 {
            self.left[slot] -= moved;
            self.touched.push(slot);
        }
        true
    }

    /// 对本批动过限额的各台储能的每个口回调 `(名次, 连通块, 限额是否见底)`。
    pub(crate) fn settle(&mut self, mut each: impl FnMut(usize, usize, bool)) {
        self.touched.sort_unstable();
        self.touched.dedup();
        for slot in self.touched.drain(..) {
            for &(rank, root) in &self.members[slot] {
                each(rank, root, self.left[slot] == 0);
            }
        }
    }
}
