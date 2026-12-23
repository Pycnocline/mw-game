//! 载具和大环上的机器和电网照常运转。
//!
//! 工厂只看得见地形镜像里的方块，所以载具上的变化由这里报给它，坐标是口袋坐标。只报已经写进日志的
//! 变化：崩溃重放在同样的次序上再报一遍，工厂走到同样的状态。能不能在车上转由
//! `mw_factory_host::FactoryState::rides` 决定，不能转的不报，内容一直停放着。
//!
//! 大环格子多，只比变过的那几格；首尾相接，接缝两边在工厂看来隔得远，所以要看邻格的管线和漏斗
//! 还不给上去，电缆也不跨过接缝相连。
use super::cargo::carries;
use super::Decks;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_fleet::{pocket, pocketed, SpaceKey};
use mw_space_store::Space;
use mw_world::{BlockId, BlockPos, WorldEvent, AIR};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type Cells = BTreeMap<BlockPos, BlockId>;

/// 一个空间里哪些格子要重新比。
enum Stale {
    All,
    Cells(BTreeSet<BlockPos>),
}

/// 工厂已经知道的载具和大环方块。
#[derive(Default)]
pub(super) struct Running {
    /// 每种方块能不能在载具上运转，第一次用到时算。
    rides: Option<Arc<Vec<bool>>>,
    /// 每种方块要不要让工厂看见：能运转的，和装东西的箱子、漏斗、熔炉。
    shown: Option<Arc<Vec<bool>>>,
    /// 每种方块能不能在大环上运转。
    ring: Option<Arc<Vec<bool>>>,
    known: BTreeMap<SpaceKey, Cells>,
    /// 方块变过、还没报给工厂的空间。
    dirty: BTreeMap<SpaceKey, Stale>,
}

impl Running {
    pub fn touch(&mut self, key: SpaceKey) {
        self.dirty.insert(key, Stale::All);
    }

    /// 只有这几格变了，坐标归到一圈以内。
    pub fn touch_cells(&mut self, key: SpaceKey, cells: impl IntoIterator<Item = BlockPos>) {
        let none = || Stale::Cells(BTreeSet::new());
        if let Stale::Cells(all) = self.dirty.entry(key).or_insert_with(none) {
            all.extend(cells);
        }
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

    /// 和空间现在的方块比，列出变化。空间没了传 `None`。
    fn diff(
        &mut self,
        key: SpaceKey,
        stale: Stale,
        space: Option<&Space>,
        shown: &[bool],
    ) -> Vec<WorldEvent> {
        let seen = |b: &BlockId| shown.get(b.0 as usize) == Some(&true);
        let mut known = self.known.remove(&key).unwrap_or_default();
        let (now, cells): (Cells, BTreeSet<BlockPos>) = match stale {
            Stale::All => {
                let now = space.map_or_else(Vec::new, |s| s.cells());
                let now: Cells = now.into_iter().filter(|(_, b)| seen(b)).collect();
                let cells = known.keys().chain(now.keys()).copied().collect();
                (now, cells)
            }
            Stale::Cells(cells) => {
                let at = |c: &BlockPos| Some((*c, space?.get(*c)));
                let now = cells.iter().filter_map(at).filter(|(_, b)| seen(b));
                (now.collect(), cells)
            }
        };
        let mut changed = Vec::new();
        for cell in cells {
            let new = now.get(&cell).copied().unwrap_or(AIR);
            let old = match new {
                AIR => known.remove(&cell),
                _ => known.insert(cell, new),
            };
            let old = old.unwrap_or(AIR);
            if old != new {
                let pos = pocket(key, cell);
                changed.push(WorldEvent::BlockChanged { pos, old, new });
            }
        }
        if !known.is_empty() {
            self.known.insert(key, known);
        }
        changed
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

    /// 每种方块能不能在大环上运转，按存档编号。
    pub(in crate::authority) fn rides_on_ring(&mut self) -> Result<Arc<Vec<bool>>> {
        if let Some(ring) = &self.decks.running.ring {
            return Ok(ring.clone());
        }
        let rides = self.rides_aboard()?;
        let factory = self.factory.as_ref().map(|f| f.state());
        let alone = |id| factory.is_some_and(|f| !f.looks_around(id));
        let ids = (0..).map(BlockId).zip(rides.iter());
        let ring = Arc::new(ids.map(|(id, runs)| *runs && alone(id)).collect());
        Ok(self.decks.running.ring.insert(ring).clone())
    }

    /// 把载具和大环上的方块变化报给工厂。推进工厂和执行机器命令之前调用。
    pub(in crate::authority) fn sync_aboard(&mut self) -> Result<()> {
        if self.decks.running.dirty.is_empty() || self.factory.is_none() {
            return Ok(());
        }
        // 刚停下的先让工厂看见地上的方块，管里的货才接得上，不会当成没人要的退掉。
        self.sync_factory_ground()?;
        let (shown, ring) = (self.shown_aboard()?, self.rides_on_ring()?);
        let (mut events, mut gone) = (Vec::new(), BTreeSet::new());
        let mut looped = BTreeSet::new();
        let Decks {
            running, spaces, ..
        } = &mut self.decks;
        for (key, stale) in std::mem::take(&mut running.dirty) {
            let space = spaces.get(key);
            let shown = match space.and_then(Space::wrap) {
                Some(_) => {
                    looped.insert(key);
                    &ring
                }
                None => &shown,
            };
            events.extend(running.diff(key, stale, space, shown));
            if running.emptied(key) {
                gone.insert(key);
            }
        }
        if let Some(host) = self.factory.as_mut().filter(|_| !events.is_empty()) {
            // 挖掉和撞碎的在 `works.rs` 里已经倒空，这里掉出来的只有断开的管线里的货。
            if host.aboard_changed(&events, (&gone, &looped), &mut self.chests.containers) {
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
        let mut one = Space::default();
        one.set(at, BlockId(5)).unwrap();
        let shown = [false, false, false, false, false, true];
        let first = run.diff(key, Stale::All, Some(&one), &shown);
        let pos = pocket(key, at);
        let (old, new) = (AIR, BlockId(5));
        assert_eq!(first, [WorldEvent::BlockChanged { pos, old, new }]);
        assert!(run.diff(key, Stale::All, Some(&one), &shown).is_empty());
        assert_eq!(run.pockets().collect::<Vec<_>>(), [pos]);
        // 只比点了名的那几格，没点名的照旧。
        let next = at.offset([1, 0, 0]);
        one.set(next, BlockId(5)).unwrap();
        one.set(at, AIR).unwrap();
        let some = Stale::Cells(BTreeSet::from([next]));
        assert_eq!(run.diff(key, some, Some(&one), &shown).len(), 1);
        assert_eq!(run.pockets().count(), 2);
        assert_eq!(run.diff(key, Stale::All, None, &shown).len(), 2);
        assert_eq!(run.pockets().count(), 0);
    }
}
