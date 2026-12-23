//! 服务端权威物理注册表查询与受力请求队列接线。
//!
//! 与单机 `mw-play` 共用同一套冻结 [`PhysicsRegistry`] 与 [`ForceQueue`] 规则：
//! - 玩家入场时以质量 `1.0` 登记在目标表中，离场时移除；
//! - 每次权威 tick 按 `[last_ms, world.now_ms())` 结算冲量与持续力并写入在线玩家 `rel_vel`；
//! - 地面摩擦查询统一走启动时冻结的 [`PhysicsRegistry`]。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_physics::{
    ForceQueue, ForceRequest, ForceSettlement, MaterialDef, MaterialId, PhysicsError,
    PhysicsRegistry, TargetTable, DEFAULT_MATERIAL_ID,
};
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::BTreeSet;

/// 服务端模拟线程持有的权威受力请求队列与目标验权表。
pub(super) struct ForceHost {
    queue: ForceQueue,
    targets: TargetTable,
    next_order: u64,
    last_ms: u64,
    last_settlements: Vec<ForceSettlement>,
}

impl ForceHost {
    /// 按初始游戏毫秒构造空受力队列。
    pub(super) fn new(now_ms: u64) -> Self {
        Self {
            queue: ForceQueue::new(),
            targets: TargetTable::new(),
            next_order: 0,
            last_ms: now_ms,
            last_settlements: Vec::new(),
        }
    }

    pub(super) fn register_target(
        &mut self,
        target_id: u64,
        mass: f64,
        allowed_packs: Option<BTreeSet<String>>,
    ) -> Result<(), PhysicsError> {
        self.targets.register(target_id, mass, allowed_packs)
    }

    pub(super) fn remove_target(&mut self, target_id: u64) {
        let _ = self.targets.remove(target_id);
    }

    pub(super) fn submit(
        &mut self,
        time_ms: u64,
        request: ForceRequest,
    ) -> Result<bool, PhysicsError> {
        let order = self.next_order;
        let accepted = self.queue.submit(time_ms, order, request, &self.targets)?;
        if accepted {
            self.next_order = self.next_order.saturating_add(1);
        }
        Ok(accepted)
    }

    fn settle_to(&mut self, now_ms: u64) -> Result<&[ForceSettlement], PhysicsError> {
        let from_s = self.last_ms as f64 / 1000.0;
        let to_s = now_ms.max(self.last_ms) as f64 / 1000.0;
        self.last_settlements = self.queue.settle_interval(from_s, to_s, &self.targets)?;
        self.last_ms = now_ms.max(self.last_ms);
        Ok(&self.last_settlements)
    }
}

/// 按方块名和冻结物理注册表解析材质标识与有效材质定义。
pub(super) fn block_material(physics: &PhysicsRegistry, name: &str) -> (MaterialId, MaterialDef) {
    let mat_id = if let Some(mat) = physics.block_material(name) {
        mat.clone()
    } else {
        let key = match name.strip_prefix("base:").unwrap_or(name) {
            "ice" | "pack_ice" | "blue_ice" => "base:ice",
            "sand" | "red_sand" | "gravel" => "base:sand",
            "clay" | "silt" => "base:mud",
            "snow" => "base:snow",
            _ => DEFAULT_MATERIAL_ID,
        };
        MaterialId(key.to_owned())
    };
    let def = physics.material_or_default(&mat_id);
    (mat_id, def)
}

impl AuthorityState {
    /// 只读访问本服启动时冻结的物理注册表（与单机同源）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn physics_registry(&self) -> &PhysicsRegistry {
        &self.physics
    }

    /// 经冻结物理注册表解析指定位置脚下地面的有效材质（含 `base:player` 配对覆盖）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn ground_material(
        &self,
        space: Option<u32>,
        feet: [f32; 3],
    ) -> (MaterialId, MaterialDef) {
        let cell = [
            feet[0].floor() as i32,
            (feet[1] - 0.05).floor() as i32,
            feet[2].floor() as i32,
        ];
        let name = if let Some(key) = space {
            self.decks
                .at(key, self.world.now_ms())
                .and_then(|deck| {
                    let b = deck.space.get(BlockPos::new(cell[0], cell[1], cell[2]));
                    self.block_table.name(b)
                })
                .unwrap_or("")
        } else {
            self.world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .and_then(|(_, snap)| {
                    let cp = ChunkPos::new(
                        cell[0].div_euclid(CHUNK_SIZE),
                        cell[1].div_euclid(CHUNK_SIZE),
                        cell[2].div_euclid(CHUNK_SIZE),
                    );
                    let lp = LocalPos::new(
                        cell[0].rem_euclid(CHUNK_SIZE) as u8,
                        cell[1].rem_euclid(CHUNK_SIZE) as u8,
                        cell[2].rem_euclid(CHUNK_SIZE) as u8,
                    );
                    let b = snap.chunks.get(&cp)?.get(lp);
                    self.block_table.name(b)
                })
                .unwrap_or("")
        };
        let (mat_id, _) = block_material(&self.physics, name);
        let player_id = MaterialId("base:player".to_owned());
        let effective = self
            .physics
            .resolve_pair(&player_id, &mat_id)
            .unwrap_or_else(|_| self.physics.material_or_default(&mat_id));
        (mat_id, effective)
    }

    /// 登记或更新允许接收 [`ForceRequest`] 的目标物体及其质量与包白名单。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn register_force_target(
        &mut self,
        target_id: u64,
        mass: f64,
        allowed_packs: Option<BTreeSet<String>>,
    ) -> Result<(), PhysicsError> {
        self.forces.register_target(target_id, mass, allowed_packs)
    }

    /// 提交一次冲量或持续力请求（按当前权威游戏时刻与单调提交序入队）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn submit_force(
        &mut self,
        request: ForceRequest,
    ) -> Result<bool, PhysicsError> {
        let now_ms = self.world.now_ms();
        self.forces.submit(now_ms, request)
    }

    /// 结算 `[last_ms, world.now_ms())` 内的受力队列并把速度增量写入在线玩家 `rel_vel`。
    pub(super) fn step_forces(&mut self) -> Result<()> {
        let now_ms = self.world.now_ms();
        let settlements = self
            .forces
            .settle_to(now_ms)
            .map_err(|e| anyhow::anyhow!("force settle failed: {e}"))?
            .to_vec();
        for s in &settlements {
            self.presence
                .add_rel_vel(PlayerId(s.target_id), s.delta_vel_local);
        }
        Ok(())
    }

    /// 最近一次权威 tick 的受力结算结果。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn last_force_settlements(&self) -> &[ForceSettlement] {
        &self.forces.last_settlements
    }

    /// 待结算的一次性冲量数。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn pending_impulse_count(&self) -> usize {
        self.forces.queue.pending_impulse_count()
    }

    /// 当前活跃的持续力数。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn active_force_count(&self) -> usize {
        self.forces.queue.active_force_count()
    }
}
