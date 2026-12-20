//! 富集燃料堆内容组：燃料表、冷却液、增益液与废液的整数记账规则。
//!
//! 能量单位为“单位”，流体量单位为微升（1 毫升 = 1,000 微升），全部整数运算，
//! 只依赖调用方给出的秒数。运行时的逐毫秒推进见 [`crate::enriched::Reactor`]。

/// 控制器登记 id。
pub const CONTROLLER_ID: &str = "base:enriched_reactor_controller_t4";
/// 堆壳登记 id。
pub const CASING_ID: &str = "base:enriched_reactor_casing_t4";
/// 冷却液口、增益液口、废液口登记 id。
pub const PORT_IDS: [&str; 3] = [
    "base:reactor_coolant_port_t4",
    "base:reactor_booster_port_t4",
    "base:reactor_waste_port_t4",
];
/// 冷却液流体 id。
pub const COOLANT_ID: &str = "base:reactor_coolant";
/// 增益液流体 id。
pub const BOOSTER_ID: &str = "base:reactor_booster";
/// 惰性废液流体 id。
pub const WASTE_ID: &str = "base:inert_waste_liquid";

/// 发电口能级。
pub const PORT_LEVEL: u8 = 4;
/// 发电口个数。
pub const PORT_COUNT: u64 = 3;
/// 三个发电口合计的输出上限（单位/秒）。
pub const OUTPUT_CAP: u64 = 2_430;
/// 每输出多少单位耗 1 毫升冷却液。
pub const UNITS_PER_COOLANT_ML: u64 = 100;
/// 增益液使同样燃料多发的百分比。
pub const BOOSTER_BONUS_PCT: u64 = 50;
/// 每 10 毫升燃料额外耗增益液的毫升数（即每毫升耗 0.1 毫升）。
pub const BOOSTER_ML_PER_10_FUEL: u64 = 1;

/// 一档富集液。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuelTier {
    /// 流体登记 id。
    pub id: &'static str,
    /// 每毫升发电量（单位），不含增益。
    pub units_per_ml: u64,
}

/// 四档富集液，按一号至四号排列。
pub const FUELS: [FuelTier; 4] = [
    FuelTier {
        id: "base:enriched_fuel_t1",
        units_per_ml: 600,
    },
    FuelTier {
        id: "base:enriched_fuel_t2",
        units_per_ml: 1_800,
    },
    FuelTier {
        id: "base:enriched_fuel_t3",
        units_per_ml: 5_400,
    },
    FuelTier {
        id: "base:enriched_fuel_t4",
        units_per_ml: 16_200,
    },
];

/// 按流体 id 查富集液档位，未知 id 返回 `None`。
pub fn fuel(id: &str) -> Option<FuelTier> {
    FUELS.iter().copied().find(|f| f.id == id)
}

/// 每毫升实际发电量；开增益液时多发 [`BOOSTER_BONUS_PCT`]，向下取整。
pub fn value_per_ml(tier: FuelTier, booster: bool) -> u64 {
    let bonus = if booster { BOOSTER_BONUS_PCT } else { 0 };
    crate::bounded(u128::from(tier.units_per_ml) * u128::from(100 + bonus) / 100)
}

/// 一段燃烧的资源账，流体量为微升。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// 实际发电量（单位）。
    pub energy_units: u64,
    /// 燃料消耗，向上取整到微升。
    pub fuel_ul: u64,
    /// 冷却液消耗，每 100 单位 1 毫升。
    pub coolant_ul: u64,
    /// 增益液消耗，每毫升燃料 0.1 毫升；不开增益液为 0。
    pub booster_ul: u64,
    /// 产出的惰性废液，每毫升燃料 1 毫升。
    pub waste_ul: u64,
}

/// 以恒定负载运行若干秒的资源账。负载按 [`OUTPUT_CAP`] 截断，负载为 0 时全为 0。
pub fn usage(tier: FuelTier, booster: bool, load: u64, seconds: u64) -> Usage {
    let energy = u128::from(load.min(OUTPUT_CAP)) * u128::from(seconds);
    let value = u128::from(value_per_ml(tier, booster));
    let fuel_ul = (energy * 1_000).div_ceil(value);
    Usage {
        energy_units: crate::bounded(energy),
        fuel_ul: crate::bounded(fuel_ul),
        coolant_ul: crate::bounded(energy * 1_000 / u128::from(UNITS_PER_COOLANT_ML)),
        booster_ul: if booster {
            crate::bounded(fuel_ul * u128::from(BOOSTER_ML_PER_10_FUEL) / 10)
        } else {
            0
        },
        waste_ul: crate::bounded(fuel_ul),
    }
}

/// 冷却液每秒只供 `ml_per_s` 毫升时的输出上限（单位/秒），不超过 [`OUTPUT_CAP`]。
pub fn coolant_limited_output(ml_per_s: u64) -> u64 {
    ml_per_s
        .saturating_mul(UNITS_PER_COOLANT_ML)
        .min(OUTPUT_CAP)
}

/// 废液仓剩余 `room_ul` 微升时最多还能发的电量（单位，向下取整）。
pub fn energy_until_waste_full(tier: FuelTier, booster: bool, room_ul: u64) -> u64 {
    let value = u128::from(value_per_ml(tier, booster));
    crate::bounded(u128::from(room_ul) * value / 1_000)
}
