//! 温室阵列规则：控制器档位与种植槽数、气候平移上限、功率、用水、槽内同性状合并、端口用途。
//!
//! 整数运算，只依赖游戏时间；生长与收获沿用 `Greenhouse::advance_to`，
//! 这里只给接线层需要的纯函数与常量，数值与 `Greenhouse::power_w`、`set_shift` 保持一致。

use crate::Traits;

/// 一级控制器的种植槽数。
pub const T3_SLOTS: usize = 8;
/// 二级控制器的种植槽数。
pub const T4_SLOTS: usize = 32;
/// 控制器基础功率，每秒点数。
pub const BASE_POWER_W: u32 = 32;
/// 每个有作物的种植槽另加的功率，每秒点数。
pub const SLOT_POWER_W: u32 = 2;
/// 气候模块每平移一档的功率，每秒点数。
pub const SHIFT_POWER_W: u32 = 8;
/// 单个种植槽的作物株数上限。
pub const MAX_PLANTS: u8 = 64;
/// 每株每阶段的用水量，微份。
pub const WATER_MICRO_PER_PLANT: u32 = 10;

/// 温室端口的用途。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortKind {
    /// 物品口：输入种子与肥料，输出收获物。
    Item,
    /// 流体口：输入水。
    Fluid,
    /// 能量口：能量输入面。
    Power,
}

/// 端口方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// 向温室输入。
    In,
    /// 从温室输出。
    Out,
}

/// 端口在指定方向上是否可用：物品口双向，流体口与能量口只输入。
pub fn port_allows(kind: PortKind, flow: Flow) -> bool {
    matches!(
        (kind, flow),
        (PortKind::Item, _) | (PortKind::Fluid, Flow::In) | (PortKind::Power, Flow::In)
    )
}

/// 控制器档位（3 或 4）对应的种植槽数；其他档位返回空。
pub fn slot_count(tier: u8) -> Option<usize> {
    match tier {
        3 => Some(T3_SLOTS),
        4 => Some(T4_SLOTS),
        _ => None,
    }
}

/// 控制器档位允许的温度与湿度平移上限（各自的绝对档数）：一级 1，二级 2。
pub fn max_shift(tier: u8) -> Option<u8> {
    slot_count(tier).map(|_| tier - 2)
}

/// 外壳等级由控制器决定，与控制器档位相同；非控制器档位返回空。
pub fn shell_tier(controller_tier: u8) -> Option<u8> {
    slot_count(controller_tier).map(|_| controller_tier)
}

/// 气候模块档位（3 或 4）单个模块可提供的最大平移档数。
pub fn module_max_shift(module_tier: u8) -> Option<u8> {
    max_shift(module_tier)
}

/// 控制器在给定档位、有作物的槽数与总平移档数（温度与湿度各取绝对值相加）下的功率，每秒点数。
pub fn power_w(planted_slots: usize, shift_steps: u32) -> u32 {
    BASE_POWER_W + SLOT_POWER_W * planted_slots as u32 + SHIFT_POWER_W * shift_steps
}

/// `plants` 株作物每阶段的用水量，微份。
pub fn stage_water_micro(plants: u8) -> u32 {
    u32::from(plants) * WATER_MICRO_PER_PLANT
}

/// 把两批同种作物并入同一种植槽：性状必须相同，总株数不得超过 64。
pub fn merge_plants(a: (Traits, u8), b: (Traits, u8)) -> Result<(Traits, u8), String> {
    if a.0 != b.0 {
        return Err("traits differ".into());
    }
    let total = u16::from(a.1) + u16::from(b.1);
    if total > u16::from(MAX_PLANTS) {
        return Err("slot full".into());
    }
    Ok((a.0, total as u8))
}
