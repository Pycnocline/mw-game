//! 整体模型的单机接线：成形结构的外壳合并成整板画，结构散了就撤回逐格画法。
//!
//! 板表只收外壳与窑砖方块（`CASING_PREFIXES`、`BRICK_PREFIXES`，各配一种整板外观），控制器、端口、玻璃等照常逐格画。
//! 登记表本身在 `mw_world::model`，这里只决定哪些方块参与、何时同步。

use mw_content::shard_blocks::{BRICK_PREFIXES, CASING_PREFIXES, PLATE_BLOCK, PLATE_BRICK_BLOCK};
use mw_mod_structure::StructureSite;
use mw_world::model::{Fit, ModelLayer, ModelMesher};
use mw_world::{
    BlockId, BlockPos, BlockRegistry, ChunkMesher, ChunkPos, GreedyMesher, Registry, World,
    WorldEvent,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 整体模型登记表，加上上次同步时的成形变化次数。
pub(crate) struct Models {
    pub layer: ModelLayer,
    seen: u64,
    /// 远程局自己认结构用的跟踪器：单机直接问工厂，联机没有工厂，按收到的方块认。
    site: Option<StructureSite>,
}

impl Models {
    /// 注册表里没有整板外观方块时返回 `None`，网格照旧逐格画。
    pub fn open(reg: &Registry) -> Option<Self> {
        let plate = reg.lookup(PLATE_BLOCK)?;
        // 窑砖有自己的暖色板；没有它的注册表（老测试表）里窑砖照常逐格画。
        let brick_plate = reg.lookup(PLATE_BRICK_BLOCK);
        let mut table = BTreeMap::new();
        for i in 1..reg.len() {
            let id = BlockId(i as u32);
            let name = reg.def(id).map_or("", |d| d.name.as_str());
            let key = name.strip_prefix("base:").unwrap_or("");
            if CASING_PREFIXES.iter().any(|p| key.starts_with(p)) {
                table.insert(id, (plate, Fit::Frame));
            } else if let (Some(b), true) = (
                brick_plate,
                BRICK_PREFIXES.iter().any(|p| key.starts_with(p)),
            ) {
                table.insert(id, (b, Fit::Tile));
            }
        }
        Some(Self {
            layer: ModelLayer::new(Fit::Frame).with_plates(table),
            seen: u64::MAX,
            site: None,
        })
    }

    /// 远程局的登记表：服务端把成形与否直接写进方块（外观变体），整体模型则由收到的方块在本地认出。
    /// 认结构只看方块，不涉及任何生产状态，不会和服务端分歧。
    pub fn open_remote(reg: &Registry) -> Option<Self> {
        let mut m = Self::open(reg)?;
        let blueprints = mw_factory_host::structure_blueprints(reg);
        let blueprints: Vec<&str> = blueprints.iter().map(String::as_str).collect();
        m.site = StructureSite::new(reg, &blueprints).ok();
        Some(m)
    }

    /// 远程局每帧：把收到的方块事件交给跟踪器，成形情况变了就同步整体，返回要重建网格的区块。
    pub fn on_remote_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<ChunkPos> {
        let Some(site) = self.site.as_mut() else {
            return Vec::new();
        };
        if events.is_empty() {
            return Vec::new();
        }
        site.apply(world, events);
        let changes = site.changes();
        if changes == self.seen {
            return Vec::new();
        }
        let formed = site.formed_cells();
        self.sync(changes, || formed)
    }

    /// 成形情况变了才同步，返回要重建网格的区块。`changes` 是成形情况累计变化次数。
    pub fn sync(
        &mut self,
        changes: u64,
        formed: impl FnOnce() -> Vec<(BlockPos, Vec<BlockPos>)>,
    ) -> Vec<ChunkPos> {
        if changes == self.seen {
            return Vec::new();
        }
        self.seen = changes;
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
        // 变化次数没变就不再取成形结构。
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

    #[cfg(feature = "factory")]
    #[test]
    fn remote_tracker_forms_nothing_in_an_empty_world_and_survives_events() {
        // 完整的工厂注册表：整板外观方块在，蓝图跟踪器装得起来；空世界里什么都不成形。
        let (reg, _, _) =
            crate::registry_setup::build_with(&Default::default(), true, false, &[]).unwrap();
        let mut m = Models::open_remote(&reg).expect("工厂注册表里有整板外观方块");
        assert!(m.site.is_some(), "蓝图都装得起来");
        let mut w = mw_world::World::new();
        w.insert_chunk(ChunkPos::new(0, 0, 0), mw_world::Chunk::default());
        let events = w.drain_events();
        // 第一次同步登记为空：没有整体要撤，也没有要重建的区块。
        assert!(m.on_remote_events(&w, &events).is_empty());
        assert!(m.on_remote_events(&w, &[]).is_empty());
    }

    #[test]
    fn owners_are_unique_per_controller() {
        let a = owner_of(BlockPos::new(-1, 64, 7));
        assert_ne!(a, owner_of(BlockPos::new(1, 64, 7)));
        assert_ne!(a, owner_of(BlockPos::new(-1, 64, 8)));
        assert_eq!(a, owner_of(BlockPos::new(-1, 64, 7)));
    }
}
