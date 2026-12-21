//! 整体模型的批量同步：宿主每次拿到“当前成形的全部结构”，只改有变化的那几个。

use crate::coords::{BlockPos, ChunkPos};
use crate::model::ModelLayer;
use std::collections::{BTreeMap, BTreeSet};

impl ModelLayer {
    /// 让登记的整体正好等于 `now`（键是整体的编号，值是它的格）：多出来的撤销，格变了的替换，没变的不动。
    /// 返回要重建网格的区块，可能为空。
    pub fn sync(&self, now: &BTreeMap<u64, Vec<BlockPos>>) -> Vec<ChunkPos> {
        let mut touched = BTreeSet::new();
        let gone: Vec<u64> = {
            let g = self.set.read().unwrap_or_else(|e| e.into_inner());
            g.owners
                .keys()
                .filter(|k| !now.contains_key(k))
                .copied()
                .collect()
        };
        for owner in gone {
            touched.extend(self.remove(owner));
        }
        for (&owner, cells) in now {
            let same = {
                let g = self.set.read().unwrap_or_else(|e| e.into_inner());
                g.owners.get(&owner) == Some(cells)
            };
            if !same {
                touched.extend(self.set(owner, cells));
            }
        }
        touched.into_iter().collect()
    }
}
