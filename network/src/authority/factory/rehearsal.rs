//! 从服务端的工厂宿主拍离线预演快照。

use anyhow::{anyhow, Result};
use mw_factory_host::ChestSource;
use mw_rehearsal::{capture, Capture, Snapshot};
use mw_runtime::PackPlan;
use mw_world::{ChunkPos, Registry};
use std::collections::BTreeSet;

/// 快照里与工厂状态无关的部分：装配计划、方块表与种子。
pub(super) struct Origin {
    pub(super) plan: PackPlan,
    blocks: Vec<mw_rehearsal::BlockInfo>,
    seed: i64,
}

impl Origin {
    /// 方块编号对应的登记名，带 `base:` 和朝向后缀。
    pub(super) fn block_name(&self, id: mw_world::BlockId) -> Option<&str> {
        self.blocks.get(id.0 as usize).map(|b| b.name.as_str())
    }

    pub(super) fn new(registry: &Registry, seed: i64) -> Self {
        Self {
            plan: PackPlan {
                ordered: Vec::new(),
            },
            blocks: mw_rehearsal::block_table(registry),
            seed,
        }
    }
}

impl super::FactoryHost {
    /// 直接用 `open` 装配的测试宿主没有装配计划，拍快照前补上。
    #[cfg(test)]
    pub(in crate::authority) fn set_plan(&mut self, plan: PackPlan) {
        self.origin.plan = plan;
    }

    /// 镜像里含工厂方块或箱子的区块。
    pub(in crate::authority) fn factory_chunks(&self) -> BTreeSet<ChunkPos> {
        self.state
            .factory_chunks(&self.mirror, &|id| self.containers.is_container_block(id))
    }

    /// 拍一份快照；`chests` 是服务端的箱子。
    pub(in crate::authority) fn rehearsal_snapshot(
        &mut self,
        chests: &dyn ChestSource,
    ) -> Result<Snapshot> {
        let containers = &self.containers;
        capture(Capture {
            state: &mut self.state,
            world: &self.mirror,
            blocks: &self.origin.blocks,
            is_container: &|id| containers.is_container_block(id),
            plan: &self.origin.plan,
            seed: self.origin.seed,
            chests,
        })
        .map_err(|e| anyhow!(e))
    }
}
