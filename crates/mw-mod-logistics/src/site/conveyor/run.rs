//! 传送带与机械臂的运行集：接到工厂时钟上，按周期走一步。

use mw_logistics::client::Shared;
use mw_logistics::conveyor::{step, turned, Cell, Cells, Ports, PERIOD_MS};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::Dropped;
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 按（本格，对面格）找存储句柄。
pub(super) type Stores = BTreeMap<(BlockPos, BlockPos), Shared<dyn ItemStore>>;

#[derive(Default)]
pub(super) struct RunSet {
    pub(super) cells: Cells,
    pub(super) stores: Stores,
    pub(super) moving: BTreeSet<BlockPos>,
    /// 每台采石机下次下挖的时刻；不存档，读档后重新数一个间隔。
    pub(super) due: BTreeMap<BlockPos, u64>,
    /// 上次走到哪个时刻，同一时刻不走两次。
    last_ms: u64,
}

impl RunSet {
    pub(super) fn power(&mut self, direct: &BTreeSet<BlockPos>) {
        self.moving = turned(&self.cells, direct);
    }

    /// 有货可走，或有在转的机械臂要看看身后。
    fn busy(&self) -> bool {
        self.moving.iter().any(|p| {
            self.cells
                .get(p)
                .is_some_and(|c| c.arm || c.slots.iter().any(Option::is_some))
        })
    }
}

/// 一格拆掉时带上或爪里的货。
pub(super) fn dropped(pos: BlockPos, cell: &Cell) -> Option<Dropped> {
    let items: Vec<(u32, u32)> = cell.slots.iter().flatten().map(|&i| (i, 1)).collect();
    (!items.is_empty()).then(|| Dropped {
        pos,
        items,
        fluids: Vec::new(),
    })
}

struct Doors<'a>(&'a Stores);

impl Ports for Doors<'_> {
    fn give(&mut self, to: BlockPos, from: BlockPos, item: u32) -> bool {
        self.0.get(&(from, to)).is_some_and(|store| {
            let mut store = store.write().unwrap_or_else(|e| e.into_inner());
            store.give(Stack { item, count: 1 }) == 1
        })
    }

    fn take(&mut self, from: BlockPos, to: BlockPos) -> Option<u32> {
        let mut store = self
            .0
            .get(&(to, from))?
            .write()
            .unwrap_or_else(|e| e.into_inner());
        store.take(1, &|_| true).map(|s| s.item)
    }
}

/// 下一个周期边界。
fn next(now_ms: u64) -> u64 {
    (now_ms / PERIOD_MS + 1) * PERIOD_MS
}

pub(super) struct SharedRuns(pub(super) Shared<RunSet>);

impl PowerClient for SharedRuns {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.busy().then(|| next(now_ms))
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        // 只在周期边界走，别的客户端把时间切得多细都一样。
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        let set = &mut *set;
        if now_ms % PERIOD_MS != 0 || now_ms == set.last_ms {
            return;
        }
        set.last_ms = now_ms;
        step(&mut set.cells, &set.moving, &mut Doors(&set.stores));
    }
}
