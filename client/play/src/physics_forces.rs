//! 单机宿主的权威受力请求队列接线与只读物理注册表入口。
//!
//! 玩家（[`crate::actions::LOCAL_PLAYER`]）默认以质量 `1.0` 登记在目标表中；
//! 模组或宿主提交的 [`ForceRequest`] 按游戏时刻与单调提交序稳定结算，
//! 并把速度增量写入玩家身体或留在 [`VoxelGame::last_force_settlements`] 供调用方读取。

use crate::actions::LOCAL_PLAYER;
use crate::game::VoxelGame;
use glam::Vec3;
use mw_physics::{
    ForceQueue, ForceRequest, ForceSettlement, PhysicsError, PhysicsRegistry, TargetTable,
};
use std::collections::BTreeSet;

/// 单机局持有的权威受力队列与目标验权表。
pub(crate) struct ForceHost {
    queue: ForceQueue,
    targets: TargetTable,
    next_order: u64,
    last_settlements: Vec<ForceSettlement>,
}

impl Default for ForceHost {
    fn default() -> Self {
        let mut targets = TargetTable::new();
        let _ = targets.register(LOCAL_PLAYER, 1.0, None);
        Self {
            queue: ForceQueue::new(),
            targets,
            next_order: 0,
            last_settlements: Vec::new(),
        }
    }
}

impl ForceHost {
    fn register_target(
        &mut self,
        target_id: u64,
        mass: f64,
        allowed_packs: Option<BTreeSet<String>>,
    ) -> Result<(), PhysicsError> {
        self.targets.register(target_id, mass, allowed_packs)
    }

    fn submit(&mut self, time_ms: u64, request: ForceRequest) -> Result<bool, PhysicsError> {
        let order = self.next_order;
        let accepted = self.queue.submit(time_ms, order, request, &self.targets)?;
        if accepted {
            self.next_order = self.next_order.saturating_add(1);
        }
        Ok(accepted)
    }

    fn settle(&mut self, from_ms: u64, to_ms: u64) -> &[ForceSettlement] {
        let start_s = from_ms as f64 / 1000.0;
        let end_s = to_ms.max(from_ms) as f64 / 1000.0;
        self.last_settlements = self
            .queue
            .settle_interval(start_s, end_s, &self.targets)
            .unwrap_or_default();
        &self.last_settlements
    }
}

impl VoxelGame {
    /// 只读访问本局启动时冻结的物理注册表（底座默认材质 + 装配计划内包声明）。
    pub fn physics_registry(&self) -> &PhysicsRegistry {
        &self.physics
    }

    /// 登记或更新允许接收 [`ForceRequest`] 的目标物体及其质量与包白名单。
    pub fn register_force_target(
        &mut self,
        target_id: u64,
        mass: f64,
        allowed_packs: Option<BTreeSet<String>>,
    ) -> Result<(), PhysicsError> {
        self.forces.register_target(target_id, mass, allowed_packs)
    }

    /// 向本局权威受力队列提交一次冲量或持续力请求（按当前游戏时刻与提交序入队）。
    pub fn submit_force(&mut self, request: ForceRequest) -> Result<bool, PhysicsError> {
        let now_ms = self.dim.simulation.now_ms();
        self.forces.submit(now_ms, request)
    }

    /// 最近一次物理步的受力结算结果（含已生效操作与结算期被拒操作）。
    pub fn last_force_settlements(&self) -> &[ForceSettlement] {
        &self.forces.last_settlements
    }

    /// 待结算的一次性冲量数量。
    pub fn pending_impulse_count(&self) -> usize {
        self.forces.queue.pending_impulse_count()
    }

    /// 当前活跃（尚未到期）的持续力数量。
    pub fn active_force_count(&self) -> usize {
        self.forces.queue.active_force_count()
    }

    /// 在 `[from_ms, to_ms)` 游戏时间区间内结算受力队列，并施加到本机玩家速度。
    pub(crate) fn settle_forces(&mut self, from_ms: u64, to_ms: u64) {
        for s in self.forces.settle(from_ms, to_ms) {
            if s.target_id == LOCAL_PLAYER {
                let dv = s.delta_vel_local;
                self.player.body.vel += Vec3::new(dv[0] as f32, dv[1] as f32, dv[2] as f32);
            }
        }
    }
}
