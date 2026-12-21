//! 农区与水产类方块：鱼池、鱼篓、汁嘴、集雨桶、肥沃农田、遮光罩、补光灯与农区接口。

use super::{FISH_POND_T1, FISH_POND_T3, FISH_TRAP, SAP_TAP};

/// 鱼篓待取鱼数上限。
pub const FISH_TRAP_CAP: u32 = 4;
/// 养鱼塘水域边长（3×3）。
pub const POND_T1_SIDE: u32 = 3;
/// 大型养鱼塘水域边长（5×5）。
pub const POND_T3_SIDE: u32 = 5;
/// 养鱼塘每条鱼吃的饲料，1/4 份。
pub const POND_T1_FEED_QUARTERS: u32 = 1;
/// 大型养鱼塘每条鱼吃的配合饲料，1/4 份（1/2 份）。
pub const POND_T3_FEED_QUARTERS: u32 = 2;
/// 汁嘴每周期渗出的枫汁，1/4 份。
pub const SAP_PER_CYCLE_QUARTERS: u32 = 1;
/// 汁嘴自带容量，1/4 份（1 份）。
pub const SAP_CAPACITY_QUARTERS: u32 = 4;
/// 集雨桶容量，1/4 份（4 份）。
pub const RAIN_CATCHER_CAPACITY_QUARTERS: u32 = 16;
/// 肥沃农田的养分库存上限。
pub const RICH_NUTRIENT_CAP: u32 = 200;
/// 遮光罩罩住范围的边长（3×3）。
pub const SHADE_SIDE: i32 = 3;
/// 补光灯半径（格）。
pub const LAMP_RADIUS: i32 = 3;

/// 养鱼塘产鱼：按周期与饲料两头取小，返回（得鱼数，剩余饲料 1/4 份）。
/// `large` 为大型养鱼塘；围出的水域边长不足时不产鱼。
pub fn pond_fish(large: bool, side: u32, feed_quarters: u32, elapsed_ms: u64) -> (u32, u32) {
    let (spec, need, min_side) = if large {
        (FISH_POND_T3, POND_T3_FEED_QUARTERS, POND_T3_SIDE)
    } else {
        (FISH_POND_T1, POND_T1_FEED_QUARTERS, POND_T1_SIDE)
    };
    if side < min_side {
        return (0, feed_quarters);
    }
    let by_time = spec.cycles(elapsed_ms).min(u64::from(u32::MAX)) as u32;
    let n = by_time.min(feed_quarters / need);
    (n, feed_quarters - n * need)
}

/// 鱼篓：已有 `pending` 条待取，经过 `elapsed_ms` 后的待取数，封顶 4 条。
pub fn trap_fish(pending: u32, elapsed_ms: u64) -> u32 {
    let add = FISH_TRAP.cycles(elapsed_ms).min(u64::from(FISH_TRAP_CAP)) as u32;
    pending.saturating_add(add).min(FISH_TRAP_CAP)
}

/// 汁嘴：已存 `stored` 个 1/4 份，经过 `elapsed_ms` 后的存量，封顶 1 份。
pub fn sap_stored(stored: u32, elapsed_ms: u64) -> u32 {
    let add = SAP_TAP
        .cycles(elapsed_ms)
        .min(u64::from(SAP_CAPACITY_QUARTERS)) as u32;
    stored
        .saturating_add(add * SAP_PER_CYCLE_QUARTERS)
        .min(SAP_CAPACITY_QUARTERS)
}

/// 集雨桶是否进水：只在下雨时。
pub fn rain_catcher_accepts(raining: bool) -> bool {
    raining
}

/// 集雨桶进水 `add_quarters` 后的存量（1/4 份）：不下雨不变，封顶 4 份。
pub fn rain_catcher_fill(stored: u32, add_quarters: u32, raining: bool) -> u32 {
    if !raining {
        return stored.min(RAIN_CATCHER_CAPACITY_QUARTERS);
    }
    stored
        .saturating_add(add_quarters)
        .min(RAIN_CATCHER_CAPACITY_QUARTERS)
}

/// 肥沃农田施肥：每 1/4 份肥料加的养分与普通农田相同，上限 200。
pub fn rich_fertilize(nutrient: u32, quarters: u32) -> u32 {
    nutrient
        .saturating_add(
            quarters.saturating_mul(crate::bio_crop_crossing::QUARTER_FERTILIZER_NUTRIENT),
        )
        .min(RICH_NUTRIENT_CAP)
}

/// 偏移（dx, dz）处的作物是否在遮光罩范围：以罩为中心的 3×3。
pub fn shade_covers(dx: i32, dz: i32) -> bool {
    dx.abs() <= SHADE_SIDE / 2 && dz.abs() <= SHADE_SIDE / 2
}

/// 光照要求“夜”的作物是否满足：夜间自然满足，白天需在遮光罩内。
pub fn night_need_met(is_night: bool, under_shade: bool) -> bool {
    is_night || under_shade
}

/// 偏移（dx, dy, dz）处是否在补光灯半径内：半径 3 格的立方体（与照料器同一量法）。
pub fn lamp_covers(dx: i32, dy: i32, dz: i32) -> bool {
    dx.abs().max(dy.abs()).max(dz.abs()) <= LAMP_RADIUS
}

/// 农区接口的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    /// 物品口：输入种子、肥料，输出收获物。
    Item,
    /// 流体口：输入水。
    Fluid,
}

/// 接口上流过的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// 种子（输入）。
    Seed,
    /// 肥料（输入）。
    Fertilizer,
    /// 收获物（输出）。
    Harvest,
    /// 水（输入）。
    Water,
}

/// 接口是否允许该物流；`input` 为 true 表示向农场管理器输入。
pub fn port_allows(port: Port, flow: Flow, input: bool) -> bool {
    matches!(
        (port, flow, input),
        (Port::Item, Flow::Seed | Flow::Fertilizer, true)
            | (Port::Item, Flow::Harvest, false)
            | (Port::Fluid, Flow::Water, true)
    )
}
