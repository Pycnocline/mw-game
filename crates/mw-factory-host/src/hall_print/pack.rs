//! 封装厂房：南北两条一样的线隔着过道对望，从冲框机排到切筋测试机。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const PACK: HallPrint = HallPrint {
    id: "pack_hall",
    terminal_block: "plant_terminal_pack",
    terminal: [2, 1, 1],
    last: [50, 9, 17],
    shell,
    fixtures: &[
        ([5, 1, 6], "frame_stamper_t5:south"),
        ([11, 1, 6], "die_bonder_t5:south"),
        ([16, 1, 6], "die_bonder_t5:south"),
        ([21, 1, 6], "wire_bonder_t5:south"),
        ([26, 1, 6], "wire_bonder_t5:south"),
        ([31, 1, 6], "wire_bonder_t5:south"),
        ([37, 1, 6], "mold_press_t5:south"),
        ([43, 1, 6], "trim_tester_t5:south"),
        ([6, 1, 12], "frame_stamper_t5"),
        ([12, 1, 12], "die_bonder_t5"),
        ([17, 1, 12], "die_bonder_t5"),
        ([22, 1, 12], "wire_bonder_t5"),
        ([27, 1, 12], "wire_bonder_t5"),
        ([32, 1, 12], "wire_bonder_t5"),
        ([37, 1, 12], "mold_press_t5"),
        ([44, 1, 12], "trim_tester_t5"),
        ([0, 1, 1], "port_item_in"),
        ([0, 1, 3], "port_item_in"),
        ([0, 1, 5], "port_item_in"),
        ([0, 1, 7], "port_item_in"),
        ([6, 1, 17], "port_fluid_in_t1"),
        ([14, 1, 17], "port_fluid_in_t1"),
        ([50, 1, 9], "port_item_out"),
        ([50, 1, 3], "port_energy_t5"),
        ([50, 1, 5], "port_energy_t5"),
        ([4, 1, 0], "cleanroom_door"),
        ([4, 2, 0], "cleanroom_door"),
    ],
};

/// 白墙配带形窗，南面两条玻璃，屋顶一条采光带，两边各一排过滤单元。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 0 || x == 50;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (9, 4 | 6 | 12 | 14) if x % 4 == 2 => "plant_filter_t3",
        (9, 8 | 9) if !pillar => "plant_glass",
        (9, _) => "plant_roof",
        (_, 0 | 17) if pillar => "plant_column",
        (3..=5, 17) => "plant_glass",
        (4..=5, 0) => "plant_window_band",
        _ => "plant_wall",
    }
}
