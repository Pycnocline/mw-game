//! 单次操作用的容器只读视图：只拷贝目标坐标处的箱子。
//!
//! `BaseViews` 要求视图是 `'static`，不能借用宿主状态，所以这里是只含本次所需数据的小副本。

use mw_items::ItemRegistry;
use mw_mod_containers::{Chest, Containers, ContainersRead};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 目标坐标处容器与修订的副本。没有拷贝的坐标视为没有容器、修订为 0。
pub(super) struct ChestSnap {
    items: Arc<ItemRegistry>,
    chests: BTreeMap<[i32; 3], Chest>,
    revs: BTreeMap<[i32; 3], u64>,
}

impl ChestSnap {
    pub(super) fn copy(src: &Containers, cells: &[[i32; 3]]) -> Self {
        let mut out = Self {
            items: src.items().clone(),
            chests: BTreeMap::new(),
            revs: BTreeMap::new(),
        };
        for &pos in cells {
            if let Some(chest) = src.get(pos) {
                out.chests.insert(pos, chest.clone());
            }
            out.revs.insert(pos, src.revision(pos));
        }
        out
    }
}

impl ContainersRead for ChestSnap {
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
