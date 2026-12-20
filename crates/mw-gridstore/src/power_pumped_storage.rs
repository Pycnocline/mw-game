//! 抽水蓄能内容规则：机组登记 id 到规格、按 id 装配蓄能站、水库水位计读数。
//!
//! 纯整数逻辑，不读世界也不读时钟。结算沿用 [`crate::pumped`]。

use crate::{HeadPolicy, Station, Unit, PUMP_T2, PUMP_T4, TURBINE_T2, TURBINE_T4};

/// 每单位水量每格高差储存的能量单位数。
pub const UNITS_PER_WATER_HEAD: u64 = 9;

fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

/// 按登记 id 查机组规格；非机组 id 返回 `None`。
pub fn unit_for_id(id: &str) -> Option<Unit> {
    match bare(id) {
        "pump_unit_t2" => Some(PUMP_T2),
        "turbine_unit_t2" => Some(TURBINE_T2),
        "pump_unit_large_t4" => Some(PUMP_T4),
        "turbine_unit_large_t4" => Some(TURBINE_T4),
        _ => None,
    }
}

/// 抽水机组按效率把耗电折成储存量：耗 `drawn` 存 `drawn × 效率 / 100`（向下取整）。
pub fn pump_stored(unit: &Unit, drawn: u64) -> u64 {
    drawn * unit.efficiency_pct / 100
}

/// 水轮机组取出 `taken` 能量时的输出：`taken × 效率 / 100`（向下取整）。
pub fn turbine_output(unit: &Unit, taken: u64) -> u64 {
    taken * unit.efficiency_pct / 100
}

/// 按登记 id 列表建立蓄能站；任一 id 不是机组时返回 `None`。
pub fn build_station(
    unit_ids: &[&str],
    max_water: u64,
    head: u32,
    policy: HeadPolicy,
) -> Option<Station> {
    let units: Option<Vec<Unit>> = unit_ids.iter().map(|id| unit_for_id(id)).collect();
    let mut station = Station::new(max_water, head, policy);
    station.set_units(&units?).then_some(station)
}

/// 水库水位计的显示内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GaugeReading {
    /// 当前水量。
    pub water: u64,
    /// 高差，单位为格。
    pub head: u32,
    /// 当前储能，单位为能量单位。
    pub stored_units: u64,
    /// 最大储能，单位为能量单位。
    pub max_units: u64,
}

/// 读取水位计：水量、高差、储能和最大储能；`head` 是水库当前高差。
pub fn read_gauge(station: &Station, head: u32) -> GaugeReading {
    GaugeReading {
        water: station.water(),
        head,
        stored_units: station.stored_units(),
        max_units: station.max_units(),
    }
}
