//! 生存模式的成批运料：飞行机回工程仓装一批，飞到现场放下。
//!
//! 批次和扣料记在 `mw-construct` 的队列里，随维度存档；飞行机丢了批次还在，之后重新领走。
//! 材料从工程仓和它周围的箱子扣，放不下去的退回同一批箱子。

use super::{Local, Mega};
use crate::chests::Chest;
use crate::crew_api::{put, take};
use crate::game::VoxelGame;
use mw_construct::Supply;
use mw_crew::{Haul, Stall, DEPOT_BLOCK};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::sync::{Arc, RwLock};

/// 工程仓周围找料箱的半径，格。
const STORE_REACH: i32 = 8;
/// 一趟运多少格。
const LOAD: usize = 64;
/// 一次领货最多看多少格。
const SCAN: usize = 4096;

type Store = Arc<RwLock<Chest>>;

struct Stock<'a> {
    stores: &'a [Store],
    bindings: &'a crate::survival::Bindings,
}

impl Supply for Stock<'_> {
    fn take(&mut self, block: BlockId, want: u32) -> u32 {
        let Some(item) = self.bindings.item_of(block) else {
            return 0;
        };
        let mut got = 0;
        for store in self.stores {
            let mut chest = store.write().unwrap_or_else(|e| e.into_inner());
            while got < want && take(&mut chest, item) {
                got += 1;
            }
        }
        got
    }
}

impl VoxelGame {
    /// 工程仓和周围的箱子，工程仓排第一。
    fn stores(&mut self, depot: BlockPos) -> Vec<Store> {
        let mut out: Vec<Store> = self.chest_at(depot).into_iter().collect();
        let span = -STORE_REACH..=STORE_REACH;
        for dx in span.clone() {
            for dy in span.clone() {
                for dz in span.clone() {
                    let at = BlockPos::new(depot.x + dx, depot.y + dy, depot.z + dz);
                    if at == depot {
                        continue;
                    }
                    if let Some(chest) = self.chest_at(at) {
                        if !out.iter().any(|s| Arc::ptr_eq(s, &chest)) {
                            out.push(chest);
                        }
                    }
                }
            }
        }
        out
    }

    fn give_back(&mut self, depot: BlockPos, blocks: impl IntoIterator<Item = (BlockId, u32)>) {
        let stores = self.stores(depot);
        for (block, count) in blocks {
            let Some(item) = self.bindings.item_of(block) else {
                continue;
            };
            for _ in 0..count {
                // 料刚从这些箱子取出，正常放得回；中途被别的东西填满时多出的部分丢弃。
                stores
                    .iter()
                    .any(|s| put(&mut s.write().unwrap_or_else(|e| e.into_inner()), item));
            }
        }
    }

    /// 生存搭建在等、飞行机没派出时，从它的工程仓起飞。
    pub(crate) fn deploy_haulers(&mut self) {
        let Some(depot) = self.dim.works.mega.as_ref().and_then(|m| m.depot) else {
            return;
        };
        let at = BlockPos::new(depot[0], depot[1], depot[2]);
        let works = &mut self.dim.works;
        match works.crew.home() {
            Some(home) => works.crew.set_standby(home == depot),
            // 飞行机在别的工程仓干活时等它们收工。
            None => {
                let there = self.block(at);
                if there.is_some() && there == self.registry.lookup(DEPOT_BLOCK) {
                    self.dim.works.crew.order(depot, Vec::new());
                    self.dim.works.crew.set_standby(true);
                }
            }
        }
    }

    /// 给一架空闲飞行机派货：先接手没人运的批次，没有再领新的。
    pub(crate) fn haul_next(
        &mut self,
        depot: BlockPos,
        carried: &[u64],
    ) -> Result<Option<Haul>, Stall> {
        let Some(mut mega) = self.dim.works.mega.take() else {
            return Ok(None);
        };
        let next = self.pick_haul(&mut mega, depot, carried);
        self.dim.works.mega = Some(mega);
        next
    }

    fn pick_haul(
        &mut self,
        mega: &mut Mega,
        depot: BlockPos,
        carried: &[u64],
    ) -> Result<Option<Haul>, Stall> {
        let haul = |id, at: BlockPos| Haul {
            id,
            at: [at.x, at.y, at.z],
        };
        let waiting = mega.queue.batches(mega.job).iter();
        if let Some(batch) = { waiting }.find(|b| !carried.contains(&b.id)) {
            return Ok(Some(haul(batch.id, batch.cells[0].0)));
        }
        let stores = self.stores(depot);
        let bindings = self.bindings.clone();
        let mut stock = Stock {
            stores: &stores,
            bindings: &bindings,
        };
        let (batch, report) = mega
            .queue
            .claim(mega.job, &Local(self), &mut stock, SCAN, LOAD);
        match batch {
            Some(b) => Ok(Some(haul(b.id, b.cells[0].0))),
            None if !report.missing.is_empty() => Err(Stall::NoMaterial),
            None => Ok(None),
        }
    }

    /// 一批运到现场。
    pub(crate) fn haul_deliver(&mut self, depot: BlockPos, id: u64) {
        let Some(mut mega) = self.dim.works.mega.take() else {
            return;
        };
        let spare = mega.queue.finish(mega.job, id, &mut Local(self));
        self.dim.works.mega = Some(mega);
        self.give_back(depot, spare);
    }

    /// 放弃进行中的生存搭建，在运的料退回箱子。创造模式的铺放不受影响。
    pub(crate) fn megabuild_abort_hauled(&mut self) {
        if self
            .dim
            .works
            .mega
            .as_ref()
            .is_some_and(|m| m.depot.is_some())
        {
            self.megabuild_abort();
        }
    }

    pub(super) fn megabuild_abort(&mut self) {
        let Some(mut mega) = self.dim.works.mega.take() else {
            return;
        };
        let held = mega.queue.cancel(mega.job);
        if let Some(d) = mega.depot {
            self.give_back(BlockPos::new(d[0], d[1], d[2]), held);
            self.dim.works.crew.set_standby(false);
        }
    }
}
