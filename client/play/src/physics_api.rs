//! 物理时钟的只读诊断，给验收测试和性能面板看补算进度。

use crate::game::VoxelGame;

/// 活动维度物理状态的进度快照，步长与上限见 `mw-mod-physics`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicsProgress {
    /// 物理收到的最晚游戏毫秒。
    pub now_ms: u64,
    /// 已走过的流体步数。
    pub fluid_steps: u64,
    /// 已走过的下落与支撑步数。
    pub fall_steps: u64,
    /// 流体欠时（毫秒），含不足一步的余量。
    pub owed_fluid_ms: u64,
    /// 下落与支撑欠时（毫秒），含不足一步的余量。
    pub owed_fall_ms: u64,
    /// 待更新的流体格数。
    pub pending_fluid: usize,
    /// 待查的重力方块与需支撑方块格数之和。
    pub pending_fall: usize,
}

impl VoxelGame {
    /// 活动维度的物理进度。
    pub fn physics_progress(&self) -> PhysicsProgress {
        let s = self.dim.physics.state();
        PhysicsProgress {
            now_ms: s.now_ms(),
            fluid_steps: s.fluid_steps(),
            fall_steps: s.fall_steps(),
            owed_fluid_ms: s.owed_fluid_ms(),
            owed_fall_ms: s.owed_fall_ms(),
            pending_fluid: s.pending_fluid(),
            pending_fall: s.pending_gravity() + s.pending_support(),
        }
    }

    /// 活动维度待复查或待枯萎的树叶格数。
    pub fn pending_leaves(&self) -> usize {
        self.dim.physics.state().pending_leaves()
    }
}
