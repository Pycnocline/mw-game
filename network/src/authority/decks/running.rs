//! 载具上的机器和电网照常运转。
//!
//! 工厂只看得见地形镜像里的方块，所以载具上的变化由这里报给它，坐标是口袋坐标。只报已经写进日志的
//! 变化：崩溃重放在同样的次序上再报一遍，工厂走到同样的状态。能不能在车上转由
//! `mw_factory_host::FactoryState::rides` 决定，不能转的不报，内容一直停放着。
use super::cargo::carries;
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
    /// 每种方块要不要让工厂看见：能运转的，和装东西的箱子、漏斗、熔炉。
    shown: Option<Arc<Vec<bool>>>,
    known: BTreeMap<SpaceKey, Cells>,
    /// 方块变过、还没报给工厂的载具。
    dirty: BTreeSet<SpaceKey>,
}

impl Running {
    pub fn touch(&mut self, key: SpaceKey) {
        self.dirty.insert(key);
    }

    /// 正在运转的设备和管子所在的口袋。箱子的内容不归工厂，不在内。
    pub fn pockets(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let runs = |b: &BlockId| {
            let rides = self.rides.as_ref();
            rides.is_none_or(|r| r.get(b.0 as usize) == Some(&true))
        };
        self.known.iter().flat_map(move |(key, cells)| {
            let mine = cells.iter().filter(move |(_, b)| runs(b));
            mine.map(|(c, _)| pocket(*key, *c))
        })
    }

    /// 工厂还不知道、或已经没有方块的那一辆。
    fn emptied(&self, key: SpaceKey) -> bool {
        !self.known.contains_key(&key)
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
    /// 这辆载具上要让工厂看见的方块。
    fn running_cells(&self, key: SpaceKey, shown: &[bool]) -> Cells {
        let space = self.spaces.get(key).filter(|s| s.wrap().is_none());
        let cells = space.map_or_else(Vec::new, |s| s.cells()).into_iter();
        cells
            .filter(|(_, b)| shown.get(b.0 as usize) == Some(&true))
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
        // 刚停下的先让工厂看见地上的方块，管里的货才接得上，不会当成没人要的退掉。
        self.sync_factory_ground()?;
        let shown = self.shown_aboard()?;
        let (mut events, mut gone) = (Vec::new(), BTreeSet::new());
        for key in std::mem::take(&mut self.decks.running.dirty) {
            let now = self.decks.running_cells(key, &shown);
            events.extend(self.decks.running.diff(key, now));
            if self.decks.running.emptied(key) {
                gone.insert(key);
            }
        }
        if let Some(host) = self.factory.as_mut().filter(|_| !events.is_empty()) {
            // 挖掉和撞碎的在 `works.rs` 里已经倒空，这里掉出来的只有断开的管线里的货。
            if host.aboard_changed(&events, &gone, &mut self.chests.containers) {
                self.chests.mark_external();
            }
        }
        self.keep_adrift();
        Ok(())
    }

    fn shown_aboard(&mut self) -> Result<Arc<Vec<bool>>> {
        if let Some(shown) = &self.decks.running.shown {
            return Ok(shown.clone());
        }
        let rides = self.rides_aboard()?;
        let holds = |id| self.block_table.spec(id).is_some_and(|s| carries(&s));
        let ids = (0..).map(BlockId).zip(rides.iter());
        let shown = Arc::new(ids.map(|(id, runs)| *runs || holds(id)).collect());
        Ok(self.decks.running.shown.insert(shown).clone())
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
