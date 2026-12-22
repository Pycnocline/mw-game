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
        ([8, 1, 9], "battery_mixer_t5:south"),
        ([30, 1, 9], "battery_coater_t5:south"),
        ([52, 1, 9], "battery_calender_t5:south"),
        ([63, 1, 9], "battery_slitter_t5:south"),
        ([11, 1, 16], "battery_packer_t5"),
        ([27, 1, 16], "battery_formation_t5"),
        ([42, 1, 16], "battery_filler_t5"),
        ([54, 1, 16], "battery_winder_t5"),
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
