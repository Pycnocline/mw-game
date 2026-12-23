//! 电池厂房：干燥房。北排从西到东是搅拌、涂布、辊压、分切，南排从东往西接着卷绕、注液、化成、成组。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const BATTERY: HallPrint = HallPrint {
    id: "battery_hall",
    terminal_block: "plant_terminal_battery",
    terminal: [2, 1, 1],
    last: [70, 13, 24],
    shell,
    fixtures: &[
        // 北排：搅拌、涂布加三段烘干、辊压、分切。配电柜在背后，控制柜在过道一侧。
        ([3, 1, 9], "plant_loader:south"),
        ([8, 1, 9], "battery_mixer_t5:south"),
        ([13, 1, 9], "battery_mixer_t5:south"),
        ([8, 1, 3], "plant_power:south"),
        ([8, 1, 10], "plant_control:south"),
        ([18, 1, 9], "plant_loader:south"),
        ([24, 1, 9], "battery_coater_t5:south"),
        ([31, 1, 9], "battery_dryer_t5:south"),
        ([37, 1, 9], "battery_dryer_t5:south"),
        ([43, 1, 9], "battery_dryer_t5:south"),
        ([31, 1, 3], "plant_power:south"),
        ([24, 1, 10], "plant_control:south"),
        ([50, 1, 9], "battery_calender_t5:south"),
        ([55, 1, 9], "battery_calender_t5:south"),
        ([50, 1, 3], "plant_power:south"),
        ([50, 1, 10], "plant_control:south"),
        ([60, 1, 9], "battery_slitter_t5:south"),
        ([64, 1, 9], "battery_slitter_t5:south"),
        ([60, 1, 4], "plant_power:south"),
        ([60, 1, 10], "plant_control:south"),
        // 南排从东往西：卷绕、注液、化成、成组。
        ([61, 1, 16], "battery_winder_t5"),
        ([65, 1, 16], "battery_winder_t5"),
        ([61, 1, 20], "plant_power"),
        ([61, 1, 15], "plant_control"),
        ([50, 1, 16], "battery_filler_t5"),
        ([55, 1, 16], "battery_filler_t5"),
        ([50, 1, 21], "plant_power"),
        ([50, 1, 15], "plant_control"),
        ([33, 1, 16], "battery_formation_t5"),
        ([37, 1, 16], "battery_formation_t5"),
        ([41, 1, 16], "battery_formation_t5"),
        ([45, 1, 16], "battery_formation_t5"),
        ([37, 1, 21], "plant_power"),
        ([37, 1, 15], "plant_control"),
        ([14, 1, 16], "plant_loader"),
        ([19, 1, 16], "battery_packer_t5"),
        ([25, 1, 16], "battery_packer_t5"),
        ([19, 1, 22], "plant_power"),
        ([19, 1, 15], "plant_control"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 8], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([0, 1, 12], "port_item_in"),
        ([0, 1, 14], "port_item_in"),
        ([70, 1, 4], "port_item_out"),
        ([70, 1, 8], "port_fluid_in_t1"),
        ([70, 1, 2], "port_energy_t5"),
        // 满载用电比一路能送的多，西南角再接一路。
        ([0, 1, 20], "port_energy_t5"),
        ([4, 1, 0], "cleanroom_door"),
        ([4, 2, 0], "cleanroom_door"),
    ],
};

/// 白色墙板配钢柱，南面两条玻璃带；屋顶上几排过滤单元除湿除尘，中间一排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 7 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (13, 4 | 8 | 16 | 20) if x % 5 != 0 => "plant_filter_t1",
        (13, 12) if x % 7 == 3 => "plant_exhaust",
        (13, _) => "plant_roof",
        (_, 0 | 24) if pillar => "plant_column",
        (3..=5 | 9..=10, 24) => "plant_window_band",
        (12, _) => "plant_truss",
        _ => "cleanroom_panel",
    }
}
