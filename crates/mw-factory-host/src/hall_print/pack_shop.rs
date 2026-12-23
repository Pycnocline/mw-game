//! 封装车间：封装厂房的起步版，每道工序一个工位排成一条线，南面是过道和玻璃。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const PACK_SHOP: HallPrint = HallPrint {
    id: "pack_shop",
    terminal_block: "plant_terminal_pack",
    terminal: [2, 1, 1],
    last: [34, 7, 9],
    shell,
    fixtures: &[
        ([5, 1, 4], "frame_stamper_t5:south"),
        ([8, 1, 4], "plant_control:south"),
        ([11, 1, 4], "die_bonder_t5:south"),
        ([14, 1, 4], "wire_bonder_t5:south"),
        ([17, 1, 4], "plant_power:south"),
        ([20, 1, 4], "mold_press_t5:south"),
        ([23, 1, 4], "plant_control:south"),
        ([26, 1, 4], "trim_tester_t5:south"),
        ([30, 1, 4], "plant_power:south"),
        ([0, 1, 1], "port_item_in"),
        ([0, 1, 3], "port_item_in"),
        ([0, 1, 5], "port_item_in"),
        ([0, 1, 7], "port_item_in"),
        ([6, 1, 9], "port_fluid_in_t1"),
        ([14, 1, 9], "port_fluid_in_t1"),
        ([34, 1, 6], "port_item_out"),
        ([34, 1, 2], "port_energy_t5"),
        ([34, 1, 4], "port_energy_t5"),
        ([20, 1, 9], "cleanroom_door"),
        ([20, 2, 9], "cleanroom_door"),
    ],
};

/// 南墙一整条玻璃，屋顶一条采光带，设备上方一排过滤单元。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 0 || x == 34;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (7, 2 | 4) if x % 4 == 2 => "plant_filter_t3",
        (7, 6 | 7) if !pillar => "plant_glass",
        (7, _) => "plant_roof",
        (_, 0 | 9) if pillar => "plant_column",
        (3..=5, 9) => "plant_glass",
        (4..=5, 0) => "plant_window_band",
        _ => "plant_wall",
    }
}
