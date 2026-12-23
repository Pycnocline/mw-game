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
    /// 剪刀：适用于树叶与藤蔓。
    Shears,
}

/// 方块的采集门槛：需要对应工具类别与最低等级才能按正常速度挖掘并掉落。
/// `min_tier` 为 0 表示只是顺手工具：拿对了更快，拿错或空手照常挖、照常掉落。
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
            _ if r.min_tier == 0 => Some(base_ms),
            _ => Some(base_ms.saturating_mul(WRONG_TOOL_PENALTY_PCT) / 100),
        },
        None => Some(base_ms),
    }
}

/// 判断当前手持工具是否满足方块的采集门槛以产生掉落物。
pub fn can_harvest(req: Option<HarvestReq>, tool: Option<MiningTool>) -> bool {
    match req {
        None => true,
        Some(r) => {
            r.min_tier == 0 || tool.is_some_and(|t| t.kind == r.kind && t.tier >= r.min_tier)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 最低等级 0 的顺手工具：拿对了加速，拿错或空手照原速且照常掉落。
    #[test]
    fn preferred_tool_speeds_up_without_gating() {
        let req = Some(HarvestReq {
            kind: ToolKind::Shovel,
            min_tier: 0,
        });
        let tool = |kind| {
            Some(MiningTool {
                kind,
                tier: 1,
                speed_pct: 200,
            })
        };
        assert_eq!(
            effective_break_ms(500, req, tool(ToolKind::Shovel)),
            Some(250)
        );
        assert_eq!(
            effective_break_ms(500, req, tool(ToolKind::Pickaxe)),
            Some(500)
        );
        assert_eq!(effective_break_ms(500, req, None), Some(500));
        assert!(can_harvest(req, None));
    }

    /// 工具等级只在同一类别内比较，高级斧不能替代低级镐；剪刀独立参与匹配。
    #[test]
    fn tier_comparison_is_scoped_to_same_tool_kind() {
        let pick_t1 = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        let pick_t3 = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 3,
        });
        let shears_req = Some(HarvestReq {
            kind: ToolKind::Shears,
            min_tier: 1,
        });
        let iron_axe = Some(MiningTool {
            kind: ToolKind::Axe,
            tier: 3,
            speed_pct: 550,
        });
        let copper_pick = Some(MiningTool {
            kind: ToolKind::Pickaxe,
            tier: 2,
            speed_pct: 350,
        });
        let shears = Some(MiningTool {
            kind: ToolKind::Shears,
            tier: 1,
            speed_pct: 600,
        });
        assert!(!can_harvest(pick_t1, iron_axe));
        assert_eq!(effective_break_ms(1500, pick_t1, iron_axe), Some(4500));
        assert!(!can_harvest(pick_t3, copper_pick));
        assert!(can_harvest(shears_req, shears));
        assert!(!can_harvest(shears_req, iron_axe));
    }
}
