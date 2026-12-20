//! 水源缓存与脏区块：只属于现场，不是农田规则。

use super::site::SharedSite;
use super::water::{sample_water, Grid, Water, WaterChanges, DRY};
use mw_runtime::local::Interval;
use mw_world::{BlockPos, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

/// 水源缓存与脏区块：只属于现场，不是农田规则。
#[derive(Default, Clone)]
pub struct WaterBook {
    /// 耕地到半径内各区块最近一次采样的水源数。
    pub cache: BTreeMap<BlockPos, Water>,
    /// 灌溉范围可能变化的区块。
    pub dirty: BTreeSet<ChunkPos>,
}

impl WaterBook {
    /// 采样一块地并写入读数。区块未读入且没有缓存时返回 `false`，该地块暂停成长。
    pub(crate) fn sample(
        &mut self,
        grid: &dyn Grid,
        site: &SharedSite,
        pos: BlockPos,
        time: Interval,
        changes: Option<&WaterChanges>,
    ) -> bool {
        let previous = self.cache.get(&pos).copied();
        if previous.is_none() && grid.chunk(pos.chunk()).is_none() {
            return false;
        }
        let water = match (previous, changes) {
            (Some(cached), None) => cached,
            (prior, changes) => sample_water(
                grid,
                pos,
                prior.unwrap_or(DRY),
                changes.unwrap_or(&WaterChanges::new()),
            ),
        };
        let cur = water != DRY;
        site.set(pos, previous.map_or(cur, |w| w != DRY), cur, time.from);
        self.cache.insert(pos, water);
        true
    }
}
