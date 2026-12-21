//! 轨道采矿后期内容组（`world-orbital-mining-later`）：气态抽吸器的管段与深度面板、升降塔电机的模块槽、
//! 塔体成形检查、矿团筛选板、增益口、无人机仓与首次升降塔采集奖杯。
//!
//! 抽吸表与单趟时序沿用 [`crate::orbital`]（深度 1 至 4，每周期 400、800、1600、3200 份）。
//! 全部整数运算，只依赖游戏时间与调用方给的账面数量。

use crate::orbit::{OrbitKind, OrbitSlot};
use crate::orbital::{schedule, siphon, ClumpType, Trip};

/// 抽吸深度范围的上限（下限为 1）。
pub const MAX_DEPTH: u8 = 4;
/// 每个深度需要的抽吸管段数。
pub const PIPES_PER_DEPTH: u32 = 4;

/// 抽吸器开工检查的失败原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiphonError {
    /// 深度不在 1 至 4。
    BadDepth,
    /// 站不在气态天体轨道位（只有深外域与浮礁带有抽吸表）。
    NotGasOrbit,
    /// 管段不足，还缺 `missing` 段。
    MissingPipes {
        /// 还缺的管段数。
        missing: u32,
    },
}

/// 深度 `depth` 需要的管段总数：每个深度 4 段，即 4 × 深度。
pub fn pipes_needed(depth: u8) -> u32 {
    PIPES_PER_DEPTH * u32::from(depth)
}

/// 抽吸器开工检查：站在气态轨道位、深度与已装管段齐全时返回流体名与每周期份数。
pub fn siphon_start(
    slot: &OrbitSlot,
    depth: u8,
    pipes: u32,
) -> Result<(&'static str, u32), SiphonError> {
    if !(1..=MAX_DEPTH).contains(&depth) {
        return Err(SiphonError::BadDepth);
    }
    let (fluid, per_cycle) = (slot.kind == OrbitKind::Gas)
        .then(|| siphon(slot.region, depth))
        .flatten()
        .ok_or(SiphonError::NotGasOrbit)?;
    match pipes_needed(depth).saturating_sub(pipes) {
        0 => Ok((fluid, per_cycle)),
        missing => Err(SiphonError::MissingPipes { missing }),
    }
}

/// 深度面板的一行：深度、流体名、每周期产量与该深度需要的管段数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthRow {
    /// 深度 1 至 4。
    pub depth: u8,
    /// 流体名。
    pub fluid: &'static str,
    /// 每周期份数。
    pub per_cycle: u32,
    /// 需要的管段数。
    pub pipes: u32,
}

/// 深度面板：区域有抽吸表时列出全部 4 个深度，否则为空。一、二级抽吸器同深度产率相同。
pub fn depth_panel(region: &str) -> Vec<DepthRow> {
    (1..=MAX_DEPTH)
        .filter_map(|depth| {
            siphon(region, depth).map(|(fluid, per_cycle)| DepthRow {
                depth,
                fluid,
                per_cycle,
                pipes: pipes_needed(depth),
            })
        })
        .collect()
}

/// 升降塔电机一、二、三级的模块槽数。
pub fn module_slots(motor_tier: u8) -> u32 {
    match motor_tier {
        1 => 4,
        2 => 8,
        3 => 12,
        _ => 0,
    }
}

/// 第 `slot` 个模块槽（从 0 起）的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotState {
    /// 电机够用，可挂模块。
    Available,
    /// 灰显，需要至少这一级电机。
    NeedsMotor(u8),
    /// 超出三级电机的 12 槽，没有对应槽位。
    None,
}

/// 电机等级不够时槽位灰显并给出所需等级。
pub fn slot_state(motor_tier: u8, slot: u32) -> SlotState {
    if slot < module_slots(motor_tier) {
        return SlotState::Available;
    }
    (1..=3)
        .find(|t| slot < module_slots(*t))
        .map_or(SlotState::None, SlotState::NeedsMotor)
}

/// 塔体成形缺的部件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// 塔基外壳。
    Base,
    /// 支撑外壳。
    Support,
    /// 内构外壳。
    Inner,
    /// 升降塔缆，还缺 `n` 段。
    Cable(u32),
}

/// 塔体成形检查：三种外壳各至少 1 个、缆段数不少于所需，缺失时塔不成形。
pub fn tower_check(
    base: u32,
    support: u32,
    inner: u32,
    cable_have: u32,
    cable_need: u32,
) -> Result<(), Vec<Missing>> {
    let mut miss = Vec::new();
    for (n, m) in [
        (base, Missing::Base),
        (support, Missing::Support),
        (inner, Missing::Inner),
    ] {
        if n == 0 {
            miss.push(m);
        }
    }
    if cable_have < cable_need {
        miss.push(Missing::Cable(cable_need - cable_have));
    }
    if miss.is_empty() {
        Ok(())
    } else {
        Err(miss)
    }
}

/// 筛选板模式。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    /// 只保留列出的类型下标。
    Allow(Vec<usize>),
    /// 排除列出的类型下标。
    Deny(Vec<usize>),
}

/// 应用筛选板：被排除的类型不进入轮询序列，返回保留类型及其原下标；用返回的类型重建序列即位置清零。
pub fn apply_filter(types: &[ClumpType], filter: &Filter) -> Vec<(usize, ClumpType)> {
    types
        .iter()
        .enumerate()
        .filter(|(i, _)| match filter {
            Filter::Allow(l) => l.contains(i),
            Filter::Deny(l) => !l.contains(i),
        })
        .map(|(i, t)| (i, t.clone()))
        .collect()
}

/// 带筛选的单工位调度：返回的趟里 `kind` 为原类型表下标。
pub fn schedule_filtered(
    types: &[ClumpType],
    filter: &Filter,
    d0: u32,
    changes: &[(u64, u32)],
    until_ms: u64,
) -> Vec<Trip> {
    let kept = apply_filter(types, filter);
    let list: Vec<ClumpType> = kept.iter().map(|(_, t)| t.clone()).collect();
    let mut trips = schedule(&list, d0, changes, until_ms);
    for t in &mut trips {
        t.kind = kept[t.kind].0;
    }
    trips
}

/// 增益口：每趟带回量按千分比加成，加成数值待评审由调用方给出；只改数量，不改轮询次序。
pub fn boosted_blocks(base_blocks: u32, bonus_permille: u32) -> u32 {
    let extra = u64::from(base_blocks) * u64::from(bonus_permille) / 1000;
    base_blocks.saturating_add(u32::try_from(extra).unwrap_or(u32::MAX))
}

/// 无人机仓账面：在仓、在途与每趟所需。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DroneDock {
    /// 在仓数。
    pub docked: u32,
    /// 在途数。
    pub in_flight: u32,
    /// 应有总数。
    pub required: u32,
}

impl DroneDock {
    /// 待补的无人机数：应有总数减去在仓与在途，耗尽时用于提示缺几架。
    pub fn missing(&self) -> u32 {
        self.required
            .saturating_sub(self.docked.saturating_add(self.in_flight))
    }
}

/// 首次升降塔采集奖杯：首趟往返带回矿块时触发，只一次。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FirstLiftTrophy {
    awarded: bool,
}

impl FirstLiftTrophy {
    /// 一趟往返结束时调用，带回矿块数大于 0 且尚未授予时返回 true。
    pub fn on_trip_done(&mut self, blocks: u32) -> bool {
        if blocks == 0 || self.awarded {
            return false;
        }
        self.awarded = true;
        true
    }
}
