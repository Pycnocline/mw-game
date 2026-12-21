//! 手动弃置窗口与单机摘要。联机时使用服务端下发的同型摘要。
use crate::VoxelGame;
pub use mw_actions::base::disposal::{confirm_bin, confirm_sink, RECOVER_BIN, RECOVER_SINK};
pub use mw_mod_containers::disposal::DisposalSummary;
use mw_mod_containers::disposal::{Disposals, BIN_BLOCK, SINK_BLOCK};
use mw_world::{BlockPos, BlockRegistry, WorldEvent};

impl VoxelGame {
    /// 是否需要出示弃置确认窗口。
    pub fn is_disposal(&self, pos: BlockPos) -> bool {
        self.block(pos).is_some_and(|id| {
            self.registry.lookup(BIN_BLOCK) == Some(id)
                || self.registry.lookup(SINK_BLOCK) == Some(id)
        })
    }

    /// 弃液槽使用满桶和空桶成对交换。
    pub fn is_sink(&self, pos: BlockPos) -> bool {
        self.block(pos)
            .is_some_and(|id| self.registry.lookup(SINK_BLOCK) == Some(id))
    }

    /// 以当前维度游戏时间判定有效记录。
    pub fn disposal_summary(&self, pos: BlockPos) -> DisposalSummary {
        let sim = &self.dim.simulation;
        sim.state()
            .base
            .disposals
            .get([pos.x, pos.y, pos.z])
            .map(|s| s.summary(sim.now_ms()))
            .unwrap_or_default()
    }
}

// 非动作途径的地形替换也要清空原记录。
pub(crate) fn on_events(
    sites: &mut Disposals,
    registry: &dyn BlockRegistry,
    events: &[WorldEvent],
) {
    for event in events {
        if let WorldEvent::BlockChanged { pos, old, .. } = *event {
            let p = [pos.x, pos.y, pos.z];
            if sites.get(p).is_some()
                && (registry.lookup(BIN_BLOCK) == Some(old)
                    || registry.lookup(SINK_BLOCK) == Some(old))
            {
                sites.set(p, None);
            }
        }
    }
}
