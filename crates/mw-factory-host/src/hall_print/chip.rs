//! 芯片厂房：北排拉晶、切片、清洗、注入，南排刻蚀、光刻、镀膜，过道在中间。
//! 控制柜和配电柜夹在工位之间，一排连成一组。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const CHIP: HallPrint = HallPrint {
    id: "chip_hall",
    terminal_block: "plant_terminal_wafer",
    terminal: [2, 1, 1],
    last: [64, 13, 26],
    shell,
    fixtures: &[
        ([3, 1, 8], "crystal_puller_t5:south"),
        ([7, 1, 8], "crystal_puller_t5:south"),
        ([10, 1, 8], "plant_control:south"),
        ([13, 1, 8], "wafer_saw_t5:south"),
        ([17, 1, 8], "wafer_cleaner_t5:south"),
        ([21, 1, 8], "wafer_cleaner_t5:south"),
        ([25, 1, 8], "plant_power:south"),
        ([29, 1, 8], "wafer_implanter_t5:south"),
        ([35, 1, 8], "wafer_implanter_t5:south"),
        ([39, 1, 8], "plant_control:south"),
        ([42, 1, 8], "plant_power:south"),
        ([46, 1, 8], "wafer_implanter_t5:south"),
        ([52, 1, 8], "wafer_implanter_t5:south"),
        ([56, 1, 8], "plant_control:south"),
        ([59, 1, 8], "plant_power:south"),
        ([4, 1, 16], "wafer_etcher_t5"),
        ([8, 1, 16], "wafer_etcher_t5"),
        ([11, 1, 16], "plant_control"),
        ([14, 1, 16], "wafer_etcher_t5"),
        ([18, 1, 16], "wafer_etcher_t5"),
        ([21, 1, 16], "plant_power"),
        ([25, 1, 16], "wafer_stepper_t5"),
        ([30, 1, 16], "wafer_stepper_t5"),
        ([34, 1, 16], "plant_control"),
        ([37, 1, 16], "wafer_stepper_t5"),
        ([41, 1, 16], "plant_power"),
        ([44, 1, 16], "film_coater_t5"),
        ([47, 1, 16], "film_coater_t5"),
        ([50, 1, 16], "plant_control"),
        ([52, 1, 16], "film_coater_t5"),
        ([55, 1, 16], "film_coater_t5"),
        ([58, 1, 16], "plant_power"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_fluid_in_t1"),
        ([0, 1, 6], "port_fluid_in_t1"),
        ([0, 1, 8], "port_fluid_in_t1"),
        ([64, 1, 12], "port_item_out"),
        ([64, 1, 2], "port_energy_t5"),
        ([64, 1, 4], "port_energy_t5"),
        ([64, 1, 6], "port_energy_t5"),
        ([64, 1, 8], "port_energy_t5"),
        ([4, 1, 0], "cleanroom_door"),
        ([4, 2, 0], "cleanroom_door"),
    ],
};

/// 南北两面各开两条带形窗，屋顶三条采光带，其间满铺过滤单元，南沿一排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (13, 24) if x % 6 == 2 => "plant_exhaust",
        (13, 5 | 7 | 10 | 14 | 17 | 19) if x % 4 == 2 => "plant_filter_t3",
        (13, 3 | 12 | 22) if !pillar => "plant_glass",
        (13, _) => "plant_roof",
        (_, 0 | 26) if pillar => "plant_column",
        (3..=5 | 9..=10, 0 | 26) => "plant_glass",
        _ => "plant_wall",
    }
}
