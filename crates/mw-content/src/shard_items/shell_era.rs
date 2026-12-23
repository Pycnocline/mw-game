//! 机器壳属于哪个时代、用什么金属、哪些不给配方。

use super::shell_recipes::shell_tier;

/// 不给合成配方的壳：创造电源只在创造物品栏里；矿石、黏土和地热热源是世界里长出来的，
/// 用铁板造不出铀矿；红热和降温的钢坯是炼钢时才有的样子。
pub const NOT_CRAFTED: [&str; 8] = [
    "creative_source",
    "ore_uranium",
    "ore_bauxite",
    "ore_chromium",
    "ore_clay",
    "geothermal_vent",
    "hot_steel",
    "cooling_steel",
];

/// 键里没写档位、或写的档位比时代早的机器，最早从哪个时代起：`(键的开头, 档位)`。
/// 一至三档变压器不在内：炼铝的三档电解机要靠它们接电，改用铝会互相卡住。
const ERA_FLOOR: &[(&str, u8)] = &[
    // 电气时代：电网控制、储能、充电、燃油燃气发电、离心机。
    ("grid_switch", 4),
    ("grid_meter", 4),
    ("grid_diode", 4),
    ("charge_", 4),
    ("storage_array_", 4),
    ("array_cell_", 4),
    ("gas_generator_", 4),
    ("semifluid_generator_", 4),
    ("combustion_chamber_", 4),
    ("chamber_oxidizer_", 4),
    ("fuel_cell_", 4),
    ("centrifuge_", 4),
    // 石油，以及传感、开关、显示这些“有控制”的器件。
    ("pump_rig_", 4),
    ("air_separator_", 4),
    ("sensor_stock", 4),
    ("weather_sensor", 4),
    ("threshold_switch", 4),
    ("info_screen", 4),
    ("control_console", 4),
    ("outage_recorder", 4),
    // 信息时代：裂变、放射性、生物培养、机房、洁净室、晶圆厂和封装厂、自动下单。
    ("fission_", 5),
    ("enriched_reactor_", 5),
    ("reactor_", 5),
    ("fuel_salt_", 5),
    ("spent_rod_", 5),
    ("decay_generator_", 5),
    ("culture_controller_", 5),
    ("server_room_", 5),
    ("compute_rack", 5),
    ("source_chamber", 5),
    ("source_shield_plate", 5),
    ("cleanroom_", 5),
    ("plant_filter_t1", 4),
    ("plant_filter_t2", 5),
    ("plant_filter_t3", 5),
    ("plant_terminal_wafer", 5),
    ("plant_terminal_pack", 5),
    ("plant_terminal_reactor", 5),
    ("order_terminal_", 5),
];

/// 机器壳所属的时代，用档位表示。
pub(super) fn shell_era(key: &str) -> u8 {
    let floor = ERA_FLOOR.iter().find(|(p, _)| key.starts_with(p));
    shell_tier(key).max(floor.map_or(0, |f| f.1))
}

/// 各时代的板和齿轮：蒸汽时代及以前用铁，电气时代用铝，信息时代起用钛。
/// 钨和铂在生存里还没有来源，更高的时代先也用钛。
pub(super) fn era_metal(era: u8) -> (&'static str, &'static str) {
    match era {
        0..=3 => ("iron_plate", "gear"),
        4 => ("plate_aluminum", "gear_aluminum"),
        _ => ("plate_titanium", "gear_titanium"),
    }
}
