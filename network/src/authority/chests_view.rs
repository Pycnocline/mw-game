//! 单次操作用的容器只读视图：只拷贝目标坐标处的箱子。
//!
//! `BaseViews` 要求视图是 `'static`，不能借用宿主状态，所以这里是只含本次所需数据的小副本。

use mw_items::ItemRegistry;
use mw_mod_containers::{Chest, Containers, ContainersRead};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 目标坐标处容器与修订的副本。没有拷贝的坐标视为没有容器、修订为 0。
pub(super) struct ChestSnap {
    disposals: mw_mod_containers::disposal::Disposals,
    items: Arc<ItemRegistry>,
    pairs: mw_mod_containers::Pairs,
    chests: BTreeMap<[i32; 3], Chest>,
    access: BTreeMap<[i32; 3], Arc<mw_mod_containers::Access>>,
    revs: BTreeMap<[i32; 3], u64>,
}

impl ChestSnap {
    pub(super) fn copy(src: &Containers, cells: &[[i32; 3]]) -> Self {
        let same: Vec<_> = cells.iter().map(|&p| (p, p)).collect();
        Self::copy_as(src, &same)
    }

    /// 同 [`Self::copy`]，每条是“真正的坐标，副本里当成哪个坐标”。
    pub(super) fn copy_as(src: &Containers, cells: &[([i32; 3], [i32; 3])]) -> Self {
        let mut out = Self {
            disposals: Default::default(),
            items: src.items().clone(),
            pairs: src.pairs().clone(),
            chests: BTreeMap::new(),
            access: BTreeMap::new(),
            revs: BTreeMap::new(),
        };
        for &(from, pos) in cells {
            if let Some(chest) = src.get(from) {
                out.chests.insert(pos, chest.clone());
            }
            out.disposals.set(pos, src.disposals.get(from).cloned());
            if let Some(row) = src.locks.get(from) {
                out.access.insert(pos, row.clone());
            }
            out.revs.insert(pos, src.revision(from));
        }
        out
    }
}

impl ChestSnap {
    /// 副本里 `pos` 处的熔炉推进 `dt_ms` 毫秒；不是熔炉则什么也不做。
    pub(super) fn advance(
        &mut self,
        pos: [i32; 3],
        recipes: &mw_items::RecipeRegistry,
        dt_ms: u64,
    ) {
        if let Some(chest) = self.chests.get_mut(&pos) {
            chest.advance_furnace(recipes, dt_ms);
        }
    }
}

impl ContainersRead for ChestSnap {
    fn disposal(&self, pos: [i32; 3]) -> Option<&mw_mod_containers::disposal::Disposal> {
        self.disposals.get(pos)
    }

    fn access(&self, pos: [i32; 3]) -> Option<&mw_mod_containers::Access> {
        self.access.get(&pos).map(AsRef::as_ref)
    }
    fn pairs(&self) -> Option<&mw_mod_containers::Pairs> {
        Some(&self.pairs)
    }
    fn chest(&self, pos: [i32; 3]) -> Option<&Chest> {
        self.chests.get(&pos)
    }

    fn rev(&self, pos: [i32; 3]) -> u64 {
        self.revs.get(&pos).copied().unwrap_or(0)
    }

    fn max_stack(&self, item: &str) -> Option<u32> {
        let id = self.items.id(item)?;
        Some(self.items.max_stack(id))
    }
}
