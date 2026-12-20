//! 动能可再生发电内容组：风机叶片、水轮与地热井的登记 id 查表和出力换算。
//!
//! 出力数值用厘单位（`Cu`，1 单位 = 100 厘单位）；风机复用 `wind_output_cu`，
//! 水轮复用 `water_output_cu`，地热井复用 `geothermal_slots_free`。

use crate::{geothermal_slots_free, water_output_cu, wind_output_cu, Cu, Units, Wind};

/// 风机叶片的登记数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blade {
    /// 叶片物品登记 id。
    pub id: &'static str,
    /// 风机输出能级（0 至 2），随叶片决定。
    pub tier: u8,
    /// 额定输出，单位/秒。
    pub rated: Units,
    /// 要求的空域半径，单位为方块。
    pub clearance_radius: u32,
}

/// 木、金属、复合三种叶片，按能级升序。
pub const BLADES: [Blade; 3] = [
    Blade {
        id: "base:blade_wood",
        tier: 0,
        rated: 8,
        clearance_radius: 4,
    },
    Blade {
        id: "base:blade_metal",
        tier: 1,
        rated: 24,
        clearance_radius: 6,
    },
    Blade {
        id: "base:blade_composite",
        tier: 2,
        rated: 72,
        clearance_radius: 8,
    },
];

/// 水轮的登记数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waterwheel {
    /// 水轮方块登记 id。
    pub id: &'static str,
    /// 每格流水的出力，厘单位/秒。
    pub per_cell_cu: Cu,
}

/// 木水轮与金属水轮。每格流水 0.5 与 1.5 单位/秒，至多计 9 格。
pub const WATERWHEELS: [Waterwheel; 2] = [
    Waterwheel {
        id: "base:waterwheel_t0",
        per_cell_cu: 50,
    },
    Waterwheel {
        id: "base:waterwheel_t1",
        per_cell_cu: 150,
    },
];

/// 地热井固定输出，单位/秒。
pub const GEOTHERMAL_OUTPUT: Units = 30;
/// 地热井方块登记 id。
pub const GEOTHERMAL_WELL_ID: &str = "base:geothermal_well_t1";

/// 按叶片登记 id 查叶片。
pub fn blade_for(id: &str) -> Option<&'static Blade> {
    BLADES.iter().find(|b| b.id == id)
}

/// 风机装某种叶片时的出力，厘单位/秒；叶片 id 未知返回 `None`。
///
/// `solid_in_sphere` 为空域球内实心占比（百分点，超过 100 按 100）。
pub fn wind_hub_output_cu(
    blade_id: &str,
    centre_above_sea: i32,
    solid_in_sphere: u32,
    w: Wind,
) -> Option<Cu> {
    let b = blade_for(blade_id)?;
    Some(wind_output_cu(
        b.rated,
        centre_above_sea,
        solid_in_sphere,
        w,
    ))
}

/// 水轮在给定流水格数下的出力，厘单位/秒；水轮 id 未知返回 `None`。
pub fn waterwheel_output_cu(id: &str, flowing_cells: u32) -> Option<Cu> {
    let w = WATERWHEELS.iter().find(|w| w.id == id)?;
    Some(water_output_cu(w.per_cell_cu, flowing_cells))
}

/// 水轮的额定出力（满 9 格流水），厘单位/秒。
pub fn waterwheel_rated_cu(id: &str) -> Option<Cu> {
    waterwheel_output_cu(id, 9)
}

/// 能否在该位置再建一口地热井：必须在热源区上，且该热源现有井数不足 4。
pub fn can_build_geothermal(on_heat_source: bool, existing_on_source: u32) -> bool {
    on_heat_source && geothermal_slots_free(existing_on_source) > 0
}

/// 一处热源上 `wells` 口地热井的总出力，厘单位/秒；每处热源最多计 4 口。
pub fn geothermal_total_cu(wells: u32) -> Cu {
    GEOTHERMAL_OUTPUT * 100 * u64::from(wells.min(4))
}
