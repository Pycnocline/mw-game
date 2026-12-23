//! 附着空间（载具、大环）里挖掘、破坏和放置方块的音效提示。

use super::SpaceHost;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, AIR};

/// 附着空间方块音效动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceBlockAction {
    /// 正在挖掘附着空间中的方块。
    Dig,
    /// 附着空间中的方块已被破坏。
    Break,
    /// 附着空间中放下了方块。
    Place,
}

/// 本帧附着空间里的方块挖掘、破坏或放置提示，供客户端按材质与主世界位置播放音效。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpaceBlockCue {
    /// 动作类型。
    pub action: SpaceBlockAction,
    /// 对应方块，供客户端解析材质音效。
    pub block: BlockId,
    /// 方块中心在主世界中的三维坐标。
    pub at: [f32; 3],
}

impl SpaceHost {
    /// 计算附着空间内 `at` 格中心在主世界中的三维坐标。
    pub(super) fn world_center(&self, key: SpaceKey, at: BlockPos) -> Option<[f32; 3]> {
        let placed = self
            .nearby(self.now_ms)
            .into_iter()
            .find(|n| n.key == key)?
            .placed;
        let local = [
            f64::from(at.x) + 0.5,
            f64::from(at.y) + 0.5,
            f64::from(at.z) + 0.5,
        ];
        Some(placed.point_out(local).map(|v| v as f32))
    }

    /// 记录正在挖掘的附着空间方块及其主世界坐标。
    pub(super) fn note_dig(&mut self, key: SpaceKey, at: BlockPos) {
        let Some(block) = self
            .spaces
            .get(key)
            .map(|s| s.get(at))
            .filter(|&b| b != AIR)
        else {
            return;
        };
        if let Some(world_at) = self.world_center(key, at) {
            self.block_cue = Some(SpaceBlockCue {
                action: SpaceBlockAction::Dig,
                block,
                at: world_at,
            });
        }
    }

    /// 记录已破坏的附着空间方块及其主世界坐标。
    pub(super) fn note_break(&mut self, block: BlockId, at: [f32; 3]) {
        if block != AIR {
            self.block_cue = Some(SpaceBlockCue {
                action: SpaceBlockAction::Break,
                block,
                at,
            });
        }
    }

    /// 记录在附着空间中放下的方块及其主世界坐标。
    pub(super) fn note_place(&mut self, key: SpaceKey, at: BlockPos, block: BlockId) {
        if block == AIR {
            return;
        }
        if let Some(world_at) = self.world_center(key, at) {
            self.block_cue = Some(SpaceBlockCue {
                action: SpaceBlockAction::Place,
                block,
                at: world_at,
            });
        }
    }

    /// 取出本帧记录的附着空间方块音效提示。
    pub(crate) fn take_block_cue(&mut self) -> Option<SpaceBlockCue> {
        self.block_cue.take()
    }
}
