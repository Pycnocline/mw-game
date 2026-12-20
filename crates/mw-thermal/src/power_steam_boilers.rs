//! 蒸汽锅炉内容组：蒸汽机、小锅炉与砖砌锅炉的登记数值和结构规则。
//!
//! 运行规则沿用 `boiler::Boiler` 与 `boiler::SteamEngine`；这里只做预设构造、
//! 火箱与水箱配套的校验以及蒸汽到电能的整数换算。

use crate::{brick_boiler, Boiler, Ml, Mu, SteamEngine, Units, SMALL_BOILER};

/// 蒸汽机的登记 id。
pub const STEAM_ENGINE_ID: &str = "base:steam_engine_t0";
/// 蒸汽机每换 1 单位消耗的蒸汽毫升数。
pub const STEAM_PER_UNIT_ML: Ml = 4;
/// 蒸汽机额定输出，单位/秒。
pub const ENGINE_RATED_UNITS_S: Units = 10;
/// 小锅炉从冷态升到满热度的时间，秒。
pub const SMALL_WARMUP_S: u64 = 100;
/// 砖砌锅炉火箱数下限。
pub const MIN_BOXES: u32 = 2;
/// 砖砌锅炉火箱数上限。
pub const MAX_BOXES: u32 = 9;
/// 每块火箱满热度的产汽量，毫升/秒。
pub const BOX_STEAM_ML_S: u64 = 60;
/// 每块火箱的燃料热功率，毫热/毫秒。
pub const BOX_FUEL_POWER: u64 = 40;

/// 砖砌锅炉搭建不合法的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrickError {
    /// 火箱数不在 2 至 9 之间。
    BoxCount,
    /// 水箱数与火箱数不相等。
    TankMismatch,
}

/// 新建一台冷态蒸汽机。
pub fn steam_engine() -> SteamEngine {
    SteamEngine::default()
}

/// 蒸汽机一次消耗的蒸汽可换的整数单位数（向下取整，不含机内零头）。
pub fn units_from_steam(steam_ml: Ml) -> Units {
    steam_ml / STEAM_PER_UNIT_ML
}

/// 推进蒸汽机 `dt_ms`：返回换得的毫单位与实际用掉的蒸汽毫升。
pub fn run_engine(e: &mut SteamEngine, dt_ms: u64, load: Units, steam_ml: Ml) -> (Mu, Ml) {
    e.advance(dt_ms, load, steam_ml)
}

/// 新建一台冷态小锅炉。
pub fn new_small_boiler() -> Boiler {
    Boiler::new(SMALL_BOILER)
}

/// 校验火箱与水箱数并新建冷态砖砌锅炉。
pub fn new_brick_boiler(boxes: u32, water_tanks: u32) -> Result<Boiler, BrickError> {
    if !(MIN_BOXES..=MAX_BOXES).contains(&boxes) {
        return Err(BrickError::BoxCount);
    }
    if water_tanks != boxes {
        return Err(BrickError::TankMismatch);
    }
    Ok(Boiler::new(brick_boiler(boxes)))
}

/// 砖砌锅炉的额定产汽，毫升/秒：火箱数 × 60。
pub fn brick_rated_ml_s(boxes: u32) -> u64 {
    BOX_STEAM_ML_S * u64::from(boxes.clamp(MIN_BOXES, MAX_BOXES))
}

/// 砖砌锅炉满热度时的燃料热功率，毫热/毫秒：火箱数 × 40。
pub fn brick_fuel_power(boxes: u32) -> u64 {
    BOX_FUEL_POWER * u64::from(boxes.clamp(MIN_BOXES, MAX_BOXES))
}
