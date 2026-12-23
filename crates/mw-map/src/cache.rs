//! 已探索的列：玩家走过、加载过的地方都会留在地图上，离开后也不消失。
//!
//! 列按 [`Region`] 分块存放并记住哪些区域改过，存盘只写改过的区域。

use crate::column::{Column, MapSource};
use crate::region::{region_of, Region, RegionPos};
use crate::sweep::Sweep;
use mw_coord::Coord;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// 已探索地表列的缓存。
#[derive(Default)]
pub struct MapCache {
    /// 写盘线程与缓存共享同一份区域，改动时才复制。
    regions: HashMap<RegionPos, Arc<Region>>,
    changed: BTreeSet<RegionPos>,
}

/// 连着读相邻的列：记住上一次所在的区域，换区域时才查表。
pub(crate) struct Reader<'a> {
    cache: &'a MapCache,
    at: RegionPos,
    region: Option<&'a Region>,
}

impl Reader<'_> {
    pub fn get(&mut self, x: Coord, z: Coord) -> Option<Column> {
        let at = region_of(x, z);
        if at != self.at {
            self.at = at;
            self.region = self.cache.region(at);
        }
        self.region?.get(x, z)
    }
}

impl MapCache {
    pub(crate) fn reader(&self) -> Reader<'_> {
        let at = (0, 0);
        Reader {
            cache: self,
            at,
            region: self.region(at),
        }
    }

    fn region(&self, at: RegionPos) -> Option<&Region> {
        self.regions.get(&at).map(|r| &**r)
    }

    /// 读取 (x, z) 处已缓存的列。
    pub fn get(&self, x: Coord, z: Coord) -> Option<Column> {
        self.region(region_of(x, z))?.get(x, z)
    }

    /// 已缓存的列数。
    pub fn len(&self) -> usize {
        self.regions.values().map(|r| r.len()).sum()
    }

    /// 缓存是否为空。
    pub fn is_empty(&self) -> bool {
        self.regions.values().all(|r| r.is_empty())
    }

    /// 记下一列，内容有变时返回 `true` 并把所在区域记为改过。
    pub fn insert(&mut self, x: Coord, z: Coord, column: Column) -> bool {
        let at = region_of(x, z);
        let region = self.regions.entry(at).or_default();
        if region.get(x, z) == Some(column) {
            return false;
        }
        Arc::make_mut(region).set(x, z, column);
        self.changed.insert(at);
        true
    }

    /// 放入从文件读回的区域，不算改动。
    pub fn restore(&mut self, at: RegionPos, region: Region) {
        self.regions.insert(at, Arc::new(region));
        self.changed.remove(&at);
    }

    /// 取走自上次以来改过的区域，按坐标升序。
    pub fn take_changed(&mut self) -> Vec<(RegionPos, Arc<Region>)> {
        std::mem::take(&mut self.changed)
            .into_iter()
            .filter_map(|at| Some((at, self.regions.get(&at)?.clone())))
            .collect()
    }

    /// 按 `sweep` 的待刷新名单读最多 `budget` 列。没加载的列保留旧记录。返回内容有变的列。
    pub fn refresh(
        &mut self,
        sweep: &mut Sweep,
        src: &dyn MapSource,
        budget: usize,
    ) -> Vec<(Coord, Coord)> {
        let mut changed = Vec::new();
        for _ in 0..budget {
            let Some((x, z)) = sweep.next() else {
                break;
            };
            if let Some(column) = src.column(x, z, sweep.near_y()) {
                if self.insert(x, z, column) {
                    changed.push((x, z));
                }
            }
        }
        changed
    }
}
