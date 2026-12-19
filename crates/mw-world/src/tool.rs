//! 挖掘工具属性、采集门槛与有效破坏用时计算。

use crate::block::UNBREAKABLE;

/// 挖掘工具类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    /// 镐：适用于岩石与矿石。
    Pickaxe,
    /// 斧：适用于木材。
    Axe,
    /// 铲：适用于泥土、沙砾与雪。
    Shovel,
}

/// 方块的采集门槛：需要对应工具类别与最低等级才能按正常速度挖掘并掉落。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarvestReq {
    /// 要求的工具类别。
    pub kind: ToolKind,
    /// 要求的最低工具等级。
    pub min_tier: u8,
}

/// 手持挖掘工具的运行时参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiningTool {
    /// 工具类别。
    pub kind: ToolKind,
    /// 工具等级。
    pub tier: u8,
    /// 挖掘速度倍率（百分比，100 为原速，200 为两倍速）。
    pub speed_pct: u16,
}

/// 工具不匹配或等级不足时的破坏用时倍率（百分比）。
pub const WRONG_TOOL_PENALTY_PCT: u32 = 300;

/// 匹配工具加速后的最短破坏用时（毫秒）。
pub const MIN_BREAK_MS: u32 = 50;

/// 计算在采集门槛与手持工具影响下的实际挖掘毫秒数。
///
/// 不可破坏返回 `None`；瞬间破坏（`base_ms == 0`）保持 `Some(0)`；
/// 无门槛方块保持原时长；有门槛时匹配且等级达标按 `speed_pct` 加速并保底 [`MIN_BREAK_MS`]，
/// 否则按 [`WRONG_TOOL_PENALTY_PCT`] 惩罚。
pub fn effective_break_ms(
    base_ms: u32,
    req: Option<HarvestReq>,
    tool: Option<MiningTool>,
) -> Option<u32> {
    if base_ms == UNBREAKABLE {
        return None;
    }
    if base_ms == 0 {
        return Some(0);
    }
    match req {
        Some(r) => match tool {
            Some(t) if t.kind == r.kind && t.tier >= r.min_tier => {
                let speed = u64::from(t.speed_pct.max(100));
                let ms = (u64::from(base_ms) * 100) / speed;
                Some(ms.max(u64::from(MIN_BREAK_MS)) as u32)
            }
            _ => Some(base_ms.saturating_mul(WRONG_TOOL_PENALTY_PCT) / 100),
        },
        None => Some(base_ms),
    }
}

/// 判断当前手持工具是否满足方块的采集门槛以产生掉落物。
pub fn can_harvest(req: Option<HarvestReq>, tool: Option<MiningTool>) -> bool {
    match req {
        None => true,
        Some(r) => tool.is_some_and(|t| t.kind == r.kind && t.tier >= r.min_tier),
    }
}
