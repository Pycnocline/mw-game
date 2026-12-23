//! 载具上的机器和电网照常运转。
//!
//! 工厂只看得见地形镜像里的方块，所以载具上的变化由这里报给它，坐标是口袋坐标。只报已经写进日志的
//! 变化：崩溃重放在同样的次序上再报一遍，工厂走到同样的状态。能不能在车上转由
//! `mw_factory_host::FactoryState::rides` 决定，不能转的不报，内容一直停放着。
use super::Decks;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_fleet::{pocket, pocketed, SpaceKey};
use mw_world::{BlockId, BlockPos, WorldEvent, AIR};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type Cells = BTreeMap<BlockPos, BlockId>;

/// 工厂已经知道的载具方块。
#[derive(Default)]
pub(super) struct Running {
    /// 每种方块能不能在载具上运转，第一次用到时算。
    rides: Option<Arc<Vec<bool>>>,
    known: BTreeMap<SpaceKey, Cells>,
    /// 方块变过、还没报给工厂的载具。
    dirty: BTreeSet<SpaceKey>,
}

impl Running {
    pub fn touch(&mut self, key: SpaceKey) {
        self.dirty.insert(key);
    }

    /// 正在运转的设备所在的口袋。
    pub fn pockets(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let all = self.known.iter();
        all.flat_map(|(key, cells)| cells.keys().map(|c| pocket(*key, *c)))
    }

    /// 这个口袋里的设备没了，返回它是哪种方块。
    pub fn forget(&mut self, at: BlockPos) -> Option<BlockId> {
        let (key, cell) = pocketed(at)?;
        self.known.get_mut(&key)?.remove(&cell)
    }

    /// 和载具现在的方块比，列出变化。
    fn diff(&mut self, key: SpaceKey, now: Cells) -> Vec<WorldEvent> {
        let was = self.known.remove(&key).unwrap_or_default();
        let cells: BTreeSet<BlockPos> = was.keys().chain(now.keys()).copied().collect();
        let of = |c: &Cells, at: &BlockPos| c.get(at).copied().unwrap_or(AIR);
        let changed = cells.into_iter().filter_map(|cell| {
            let (old, new) = (of(&was, &cell), of(&now, &cell));
            let pos = pocket(key, cell);
            (old != new).then_some(WorldEvent::BlockChanged { pos, old, new })
        });
        let changed = changed.collect();
        if !now.is_empty() {
            self.known.insert(key, now);
        }
        changed
    }
}

impl Decks {
    /// 这辆载具上能运转的设备。
    fn running_cells(&self, key: SpaceKey, rides: &[bool]) -> Cells {
        let space = self.spaces.get(key).filter(|s| s.wrap().is_none());
        let cells = space.map_or_else(Vec::new, |s| s.cells()).into_iter();
        cells
            .filter(|(_, b)| rides.get(b.0 as usize) == Some(&true))
            .collect()
    }
}

impl AuthorityState {
    /// 每种方块能不能在载具上运转，按存档编号。没有工厂线时都不能。
    pub(in crate::authority) fn rides_aboard(&mut self) -> Result<Arc<Vec<bool>>> {
        if let Some(rides) = &self.decks.running.rides {
            return Ok(rides.clone());
        }
        let blocks = self.deck_blocks()?;
        let factory = self.factory.as_ref().map(|f| f.state());
        let ids = (0..self.block_names.len() as u32).map(BlockId);
        let rides = ids.map(|id| factory.is_some_and(|f| f.rides(&*blocks, id)));
        let rides = Arc::new(rides.collect());
        Ok(self.decks.running.rides.insert(rides).clone())
    }

    /// 把载具上的方块变化报给工厂。推进工厂和执行机器命令之前调用。
    pub(in crate::authority) fn sync_aboard(&mut self) -> Result<()> {
        if self.decks.running.dirty.is_empty() || self.factory.is_none() {
            return Ok(());
        }
        let rides = self.rides_aboard()?;
        let mut events = Vec::new();
        for key in std::mem::take(&mut self.decks.running.dirty) {
            let now = self.decks.running_cells(key, &rides);
            events.extend(self.decks.running.diff(key, now));
        }
        if let Some(host) = self.factory.as_mut().filter(|_| !events.is_empty()) {
            // 挖掉和撞碎的在 `works.rs` 里已经倒空，这里不该再掉出东西。
            let left = host.aboard_changed(&events);
            if left > 0 {
                eprintln!("mw-network: 载具上有 {left} 台设备没倒空就不见了");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_differences_are_reported() {
        let mut run = Running::default();
        let (key, at) = (SpaceKey(3), BlockPos::new(1, 2, 3));
        let one = Cells::from([(at, BlockId(5))]);
        let first = run.diff(key, one.clone());
        let pos = pocket(key, at);
        let (old, new) = (AIR, BlockId(5));
        assert_eq!(first, [WorldEvent::BlockChanged { pos, old, new }]);
        assert!(run.diff(key, one).is_empty());
        assert_eq!(run.pockets().collect::<Vec<_>>(), [pos]);
        assert_eq!(run.diff(key, Cells::new()).len(), 1);
        assert_eq!(run.pockets().count(), 0);
    }
}
