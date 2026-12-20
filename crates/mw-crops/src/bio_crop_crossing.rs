//! 作物架杂交与农田规则：杂交检查节拍、农田湿润与养分、照料器范围与耗电、作物表装载。
//!
//! 时间一律为游戏毫秒，整数运算；检查时刻只由种下时刻与间隔决定，
//! 与更新频率、分段推进方式无关。

use crate::{stage_ms, CropTable, Traits};
use serde_json::{json, Value};

/// 双层作物架两次杂交检查的间隔，30 秒。
pub const CROSS_CHECK_MS: u64 = 30_000;
/// 杂交检查所需的最少成熟邻居数。
pub const MIN_MATURE_NEIGHBORS: usize = 2;
/// 农田养分库存上限。
pub const NUTRIENT_CAP: u32 = 100;
/// 1/4 份肥料增加的养分点数。
pub const QUARTER_FERTILIZER_NUTRIENT: u32 = 25;
/// 农田湿润判定的水源水平半径（格）。
pub const WATER_RADIUS: i32 = 4;
/// 农田湿润判定的水源高差上限（格）。
pub const WATER_HEIGHT: i32 = 1;
/// 降水强度达到该百分比也算湿润。
pub const RAIN_WET_PERCENT: u32 = 50;
/// 照料器作用半径（格）。
pub const TENDER_RADIUS: i32 = 4;
/// 照料器耗电，每秒点数。
pub const TENDER_POWER_PER_S: u64 = 2;

/// 作物架与种植容器的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickKind {
    /// 单架：种一株作物。
    Single,
    /// 双架：留空，用于杂交。
    Double,
    /// 种植箱：装饰容器，不参与杂交与自动化。
    PlanterBox,
}

impl StickKind {
    /// 是否承载作物生长。
    pub fn holds_crop(self) -> bool {
        matches!(self, Self::Single)
    }
    /// 是否按间隔做杂交检查。
    pub fn crosses(self) -> bool {
        matches!(self, Self::Double)
    }
    /// 是否参与照料器等自动化。
    pub fn automated(self) -> bool {
        !matches!(self, Self::PlanterBox)
    }
}

/// 从 `from_ms`（不含）到 `to_ms`（含）之间，自 `placed_ms` 起每 30 秒一次的杂交检查次数。
pub fn cross_checks_between(placed_ms: u64, from_ms: u64, to_ms: u64) -> u64 {
    let done = |t: u64| t.saturating_sub(placed_ms) / CROSS_CHECK_MS;
    done(to_ms).saturating_sub(done(from_ms.max(placed_ms)))
}

/// 农田湿润：4 格内有水源，或降水强度不低于 50%。
pub fn is_moist(water_nearby: bool, rain_percent: u32) -> bool {
    water_nearby || rain_percent >= RAIN_WET_PERCENT
}

/// 偏移（dx, dy, dz）处的水源是否在农田的湿润范围内：水平 4 格内、高差 1 格内。
pub fn water_in_range(dx: i32, dy: i32, dz: i32) -> bool {
    dx.abs() <= WATER_RADIUS && dz.abs() <= WATER_RADIUS && dy.abs() <= WATER_HEIGHT
}

/// 偏移（dx, dy, dz）处的农田是否在照料器作用范围内：半径 4 格的立方体。
pub fn tender_covers(dx: i32, dy: i32, dz: i32) -> bool {
    dx.abs().max(dy.abs()).max(dz.abs()) <= TENDER_RADIUS
}

/// 照料器运转 `ms` 毫秒的耗电，单位为千分点（每秒 2 点即每毫秒 2 千分点）。
pub fn tender_energy_milli(ms: u64) -> u64 {
    ms.saturating_mul(TENDER_POWER_PER_S)
}

/// 施肥：`quarters` 个 1/4 份肥料加养分，上限 100。
pub fn fertilize(nutrient: u32, quarters: u32) -> u32 {
    nutrient
        .saturating_add(quarters.saturating_mul(QUARTER_FERTILIZER_NUTRIENT))
        .min(NUTRIENT_CAP)
}

/// 种子对应的作物标识；非种子标识返回空。
pub fn seed_crop(seed: &str) -> Option<String> {
    seed.strip_prefix("base:seed_")
        .map(|k| format!("base:crop_{k}"))
}

/// 一株作物从种下到成熟的总毫秒数：阶段数乘每阶段时长（含长势加成，节奏 100%）。
pub fn maturity_ms(stages: u8, base_stage_ms: u32, traits: Traits) -> u64 {
    u64::from(stages) * u64::from(stage_ms(base_stage_ms, traits.growth, 100))
}

/// 由分片条目（含 `id` 与 `fields.window`、`stages`、`stage_ms`、`rate_milli`、`produce`）装载作物表。
/// 没有这些字段的条目（种子、方块等）被忽略。
pub fn crop_table_from_entries(entries: &[Value]) -> Result<CropTable, String> {
    let mut crops = Vec::new();
    for e in entries {
        let f = &e["fields"];
        if f["window"].is_null() || f["stages"].is_null() {
            continue;
        }
        let w = &f["window"];
        crops.push(json!({
            "id": e["id"], "temp": w["temp"], "temp_tol": w["temp_tol"],
            "humid": w["humid"], "humid_tol": w["humid_tol"],
            "stages": f["stages"], "stage_ms": f["stage_ms"],
            "rate_milli": f["rate_milli"], "produce": f["produce"],
        }));
    }
    CropTable::from_json(&json!({ "crops": crops }).to_string())
}
