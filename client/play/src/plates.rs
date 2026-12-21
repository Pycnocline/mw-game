//! 整体模型的单机接线：成形结构的外壳合并成整板画，结构散了就撤回逐格画法。
//!
//! 板表只收外壳方块（`mw_content::shard_blocks::CASING_PREFIXES`），控制器、端口、玻璃等照常逐格画。
//! 登记表本身在 `mw_world::model`，这里只决定哪些方块参与、何时同步。

use mw_content::shard_blocks::{CASING_PREFIXES, PLATE_BLOCK};
use mw_world::model::{Fit, ModelLayer, ModelMesher};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkMesher, GreedyMesher, Registry};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 整体模型登记表，加上上次同步时的结构检查次数。
pub(crate) struct Models {
    pub layer: ModelLayer,
    seen: u64,
}

impl Models {
    /// 注册表里没有整板外观方块时返回 `None`，网格照旧逐格画。
    pub fn open(reg: &Registry) -> Option<Self> {
        let plate = reg.lookup(PLATE_BLOCK)?;
        let mut table = BTreeMap::new();
        for i in 1..reg.len() {
            let id = BlockId(i as u32);
            let name = reg.def(id).map_or("", |d| d.name.as_str());
            if name
                .strip_prefix("base:")
                .is_some_and(|k| CASING_PREFIXES.iter().any(|p| k.starts_with(p)))
            {
                table.insert(id, plate);
            }
        }
        Some(Self {
            layer: ModelLayer::new(Fit::Stretch).with_plates(table),
            seen: u64::MAX,
        })
    }

    /// 成形情况变了才同步，返回要重建网格的区块。`checks` 是结构检查累计次数。
    pub fn sync(
        &mut self,
        checks: u64,
        formed: impl FnOnce() -> Vec<(BlockPos, Vec<BlockPos>)>,
    ) -> Vec<mw_world::ChunkPos> {
        if checks == self.seen {
            return Vec::new();
        }
        self.seen = checks;
        let now = formed()
            .into_iter()
            .map(|(controller, cells)| (owner_of(controller), cells))
            .collect();
        self.layer.sync(&now)
    }
}

/// 整体的编号：控制器坐标各取 21 位拼成，同一个控制器永远得同一个编号。
pub(crate) fn owner_of(p: BlockPos) -> u64 {
    let bits = |v: i32| (v as u32 as u64) & 0x1f_ffff;
    bits(p.x) << 42 | bits(p.y) << 21 | bits(p.z)
}

/// 单机与联机共用的网格生成器：有登记表就包一层整体模型。
pub(crate) fn mesher(models: Option<&Models>) -> Arc<dyn ChunkMesher + Send + Sync> {
    match models {
        Some(m) => Arc::new(ModelMesher::new(Arc::new(GreedyMesher), m.layer.clone())),
        None => Arc::new(GreedyMesher),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, ChunkPos};

    fn registry() -> Registry {
        let mut r = Registry::new();
        for (i, n) in [
            "base:shell_t1",
            "base:fission_core_casing",
            "base:port_item_in",
            PLATE_BLOCK,
        ]
        .into_iter()
        .enumerate()
        {
            r.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
        }
        r
    }

    #[test]
    fn only_casings_join_the_plate_table() {
        // 注册顺序：1 外壳、2 堆芯外壳、3 物料口、4 整板外观。
        let reg = registry();
        let plate = reg.lookup(PLATE_BLOCK).unwrap();
        assert_eq!(plate, BlockId(4));
        let m = Models::open(&reg).unwrap();
        let cells = [BlockPos::new(1, 1, 1)];
        // 没登记过，同步一次后登记一个整体：编号取控制器坐标，区块要重建。
        let mut m = m;
        let c = BlockPos::new(1, 1, 1);
        let touched = m.sync(1, || vec![(c, cells.to_vec())]);
        assert!(touched.contains(&ChunkPos::new(0, 0, 0)));
        // 检查次数没变就不再取成形结构。
        assert!(m.sync(1, || panic!("不该再取")).is_empty());
        // 结构散了：撤销，区块再重建一次。
        assert!(!m.sync(2, Vec::new).is_empty());
    }

    #[test]
    fn registries_without_a_plate_block_keep_cell_meshing() {
        let mut r = Registry::new();
        r.register(BlockDef::solid("base:shell_t1", 1)).unwrap();
        assert!(Models::open(&r).is_none());
    }

    #[test]
    fn owners_are_unique_per_controller() {
        let a = owner_of(BlockPos::new(-1, 64, 7));
        assert_ne!(a, owner_of(BlockPos::new(1, 64, 7)));
        assert_ne!(a, owner_of(BlockPos::new(-1, 64, 8)));
        assert_eq!(a, owner_of(BlockPos::new(-1, 64, 7)));
    }
}
