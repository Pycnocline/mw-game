//! 权威受力验权表与只读重力/参考系/接触查询辅助函数。
use crate::contact::{solve_contact, ContactInput};
use crate::requests::ForceAuthority;
use crate::{ContactResult, FrameSample, GravityField, GravitySample, PhysicsError};
use std::collections::{BTreeMap, BTreeSet};

/// 目标物体在权威验权表中的状态记录。
#[derive(Clone, Debug, PartialEq)]
pub struct TargetEntry {
    /// 物体质量（正有限值）。
    pub mass: f64,
    /// 目标当前是否有效（未销毁、未卸载失效）。
    pub alive: bool,
    /// 允许施力的包白名单；`None` 表示允许任何已校验的包。
    pub allowed_packs: Option<BTreeSet<String>>,
}

/// 简单的内存权威目标表，供测试与宿主适配器直接复用。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TargetTable {
    entries: BTreeMap<u64, TargetEntry>,
}

impl TargetTable {
    /// 创建空目标表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记或更新一个目标物体。
    ///
    /// # Errors
    ///
    /// 质量非正或非有限时返回 [`PhysicsError::InvalidValue`]。
    pub fn register(
        &mut self,
        target_id: u64,
        mass: f64,
        allowed_packs: Option<BTreeSet<String>>,
    ) -> Result<(), PhysicsError> {
        if !mass.is_finite() || mass <= 0.0 {
            return Err(PhysicsError::InvalidValue("目标质量必须为正有限值".into()));
        }
        self.entries.insert(
            target_id,
            TargetEntry {
                mass,
                alive: true,
                allowed_packs,
            },
        );
        Ok(())
    }

    /// 标记目标是否存活/有效（失效后后续施力与未结算请求都会被拒绝）。
    pub fn set_alive(&mut self, target_id: u64, alive: bool) {
        if let Some(entry) = self.entries.get_mut(&target_id) {
            entry.alive = alive;
        }
    }

    /// 移除目标记录。
    pub fn remove(&mut self, target_id: u64) -> Option<TargetEntry> {
        self.entries.remove(&target_id)
    }
}

impl ForceAuthority for TargetTable {
    fn authorize_and_mass(&self, target_id: u64, caller_pack: &str) -> Option<f64> {
        let entry = self.entries.get(&target_id)?;
        if !entry.alive || !entry.mass.is_finite() || entry.mass <= 0.0 {
            return None;
        }
        if let Some(ref allowed) = entry.allowed_packs {
            if !allowed.contains(caller_pack) {
                return None;
            }
        }
        Some(entry.mass)
    }
}

/// 只读查询指定 `(维度, 位置, 游戏时刻)` 处的局部重力样本。
#[must_use]
pub fn query_gravity(
    field: &dyn GravityField,
    dim: &str,
    pos: [f64; 3],
    time_ms: u64,
) -> GravitySample {
    field.sample(dim, pos, time_ms)
}

/// 只读校验并返回参考系样本快照。
///
/// # Errors
///
/// 样本含非有限分量时返回 [`PhysicsError::InvalidValue`]。
pub fn query_frame_sample(sample: &FrameSample) -> Result<FrameSample, PhysicsError> {
    sample.validate()?;
    Ok(*sample)
}

/// 只读查询单个接触步的库仑摩擦与分离结果。
///
/// # Errors
///
/// 输入含非法值时返回 [`PhysicsError::InvalidValue`]。
pub fn query_contact(input: &ContactInput) -> Result<ContactResult, PhysicsError> {
    solve_contact(input)
}
