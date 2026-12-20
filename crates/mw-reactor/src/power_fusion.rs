//! 聚变环内容组：三代聚变环的启动、缓冲与维持数值，等离子涡轮的换算与净收益。
//!
//! 能量单位为“单位”，功率为“单位/秒”，流体量为毫升，全部整数运算。逐毫秒的充能、
//! 维持与批次推进见 [`crate::fusion::Ring`] 和 [`crate::fusion::Turbine`]。

/// 甲、乙聚变料登记 id。
pub const FEED_IDS: [&str; 2] = ["base:fusion_feed_a", "base:fusion_feed_b"];
/// 高温等离子登记 id。
pub const HOT_PLASMA_ID: &str = "base:hot_plasma";
/// 冷却等离子登记 id。
pub const COOLED_PLASMA_ID: &str = "base:cooled_plasma";
/// 等离子涡轮控制器登记 id。
pub const TURBINE_ID: &str = "base:plasma_turbine_controller_t5";

/// 涡轮发电口宽度。
pub const TURBINE_PORT_WIDTH: u8 = 2;
/// 涡轮输出上限（单位/秒）。
pub const TURBINE_CAP: u64 = 4_860;
/// 每毫升等离子在效率 100% 时的发电量（单位）。
pub const PLASMA_UNITS_PER_ML: u64 = 800;
/// 涡轮效率（百分比）。
pub const TURBINE_EFFICIENCY_PCT: u64 = 90;

/// 一代聚变环的登记数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingSpec {
    /// 控制器登记 id。
    pub id: &'static str,
    /// 能级。
    pub tier: u8,
    /// 启动能量（单位）：缓冲达到它才能开工。
    pub start_units: u64,
    /// 缓冲上限（单位）。
    pub buffer_units: u64,
    /// 维持功率（单位/秒）。
    pub upkeep_per_s: u64,
}

/// 一、二、三代聚变环。
pub const RING_SPECS: [RingSpec; 3] = [
    RingSpec {
        id: "base:fusion_ring_controller_t5",
        tier: 5,
        start_units: 2_000_000,
        buffer_units: 2_200_000,
        upkeep_per_s: 2_000,
    },
    RingSpec {
        id: "base:fusion_ring_controller_t6",
        tier: 6,
        start_units: 20_000_000,
        buffer_units: 22_000_000,
        upkeep_per_s: 6_000,
    },
    RingSpec {
        id: "base:fusion_ring_controller_t7",
        tier: 7,
        start_units: 200_000_000,
        buffer_units: 220_000_000,
        upkeep_per_s: 18_000,
    },
];

/// 按控制器 id 查聚变环，未知 id 返回 `None`。
pub fn ring(id: &str) -> Option<RingSpec> {
    RING_SPECS.iter().copied().find(|r| r.id == id)
}

/// 断电余量秒数：缓冲上限与启动能量的差额只靠缓冲能撑多久（向下取整）。
pub fn reserve_seconds(spec: RingSpec) -> u64 {
    (spec.buffer_units - spec.start_units) / spec.upkeep_per_s
}

/// 从空缓冲以恒定 `supply_per_s` 充到启动能量所需的毫秒数，向上取整；供电为 0 返回 `None`。
pub fn charge_ms(spec: RingSpec, supply_per_s: u64) -> Option<u64> {
    if supply_per_s == 0 {
        return None;
    }
    let ms = (u128::from(spec.start_units) * 1_000).div_ceil(u128::from(supply_per_s));
    Some(crate::bounded(ms))
}

/// 涡轮每毫升等离子实际发电量（单位）：800 × 90% = 720。
pub fn turbine_units_per_ml() -> u64 {
    PLASMA_UNITS_PER_ML * TURBINE_EFFICIENCY_PCT / 100
}

/// 每秒供 `plasma_ml_per_s` 毫升等离子时涡轮的输出（单位/秒），受 [`TURBINE_CAP`] 限制。
pub fn turbine_output(plasma_ml_per_s: u64) -> u64 {
    plasma_ml_per_s
        .saturating_mul(turbine_units_per_ml())
        .min(TURBINE_CAP)
}

/// 涡轮排出的冷却等离子毫升数，与消耗的高温等离子等量。
pub fn exhaust_ml(plasma_ml: u64) -> u64 {
    plasma_ml
}

/// 稳态净收益（单位/秒）：涡轮输出减去维持功率，负值表示净耗电。
pub fn net_per_s(spec: RingSpec, plasma_ml_per_s: u64) -> i64 {
    let out = i128::from(turbine_output(plasma_ml_per_s));
    (out - i128::from(spec.upkeep_per_s)) as i64
}

/// 涡轮输出刚好覆盖维持功率所需的最少等离子（毫升/秒，向上取整）。
pub fn break_even_plasma(spec: RingSpec) -> u64 {
    spec.upkeep_per_s.div_ceil(turbine_units_per_ml())
}
