//! 已探索的列：玩家走过、加载过的地方都会留在地图上，离开后也不消失。
//!
//! 列按 [`Region`] 分块存放并记住哪些区域改过，存盘只写改过的区域。

use crate::column::{Column, MapSource};
use crate::region::{region_of, Region, RegionPos};
use crate::sweep::Sweep;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// 已探索地表列的缓存。
#[derive(Default)]
pub struct MapCache {
    /// 写盘线程与缓存共享同一份区域，改动时才复制。
    regions: HashMap<RegionPos, Arc<Region>>,
    changed: BTreeSet<RegionPos>,
}

impl MapCache {
    /// 读取 (x, z) 处已缓存的列。
    pub fn get(&self, x: i32, z: i32) -> Option<Column> {
        self.regions.get(&region_of(x, z))?.get(x, z)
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
    pub fn insert(&mut self, x: i32, z: i32, column: Column) -> bool {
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

    /// 按 `sweep` 的待刷新名单读最多 `budget` 列。没加载的列保留旧记录。返回内容有变的列数。
    pub fn refresh(&mut self, sweep: &mut Sweep, src: &dyn MapSource, budget: usize) -> usize {
        let mut changed = 0;
        for _ in 0..budget {
            let Some((x, z)) = sweep.next() else {
                break;
            };
            if let Some(column) = src.column(x, z, sweep.near_y()) {
                changed += usize::from(self.insert(x, z, column));
            }
        }
        changed
    }
}
