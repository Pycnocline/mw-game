//! 水电类：下水源取水口、坝体、超大抽水机组与水轮发电机组。

use crate::types::Power;

/// 超大机组的能量口上限（单位/秒），抽水与水轮机组相同。
pub const LARGE_UNIT_PORT_CAP: Power = 7_290;

/// 超大机组规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LargeUnit {
    /// 能量口上限（单位/秒）。
    pub port_cap: Power,
    /// 效率（百分比）。
    pub efficiency_pct: u64,
}

impl LargeUnit {
    /// 按效率换算：输入单位乘效率，向下取整。
    pub fn convert(&self, input_units: u64) -> u64 {
        input_units.saturating_mul(self.efficiency_pct) / 100
    }
}

/// 按登记 id 查超大机组：`pump_unit_large_t6` 效率 87%，`turbine_unit_large_t6` 效率 93%。
pub fn large_unit(id: &str) -> Option<LargeUnit> {
    let eff = match id.strip_prefix("base:").unwrap_or(id) {
        "pump_unit_large_t6" => 87,
        "turbine_unit_large_t6" => 93,
        _ => return None,
    };
    Some(LargeUnit {
        port_cap: LARGE_UNIT_PORT_CAP,
        efficiency_pct: eff,
    })
}

/// 一对抽水机组加水轮机组往返后剩下的单位数：先按 87% 抽水，再按 93% 发电，逐段向下取整。
pub fn round_trip_units(input_units: u64) -> u64 {
    let pump = large_unit("pump_unit_large_t6").map_or(0, |u| u.convert(input_units));
    large_unit("turbine_unit_large_t6").map_or(0, |u| u.convert(pump))
}

/// 下水源取水口标记水面后算出的高差（格）：上水库水面减下水源水面，不足 0 取 0。
pub fn head_blocks(upper_surface_y: i32, lower_surface_y: i32) -> u32 {
    u32::try_from(i64::from(upper_surface_y) - i64::from(lower_surface_y)).unwrap_or(0)
}

/// 坝体围出的上水库：水面只作显示，不会溢出坝顶，高出的部分被截到坝顶。
pub fn displayed_surface(fill_y: i32, dam_top_y: i32) -> i32 {
    fill_y.min(dam_top_y)
}

/// 地热井只能建在地热热源区上。
pub fn geothermal_well_site_ok(on_vent: bool) -> bool {
    on_vent
}
