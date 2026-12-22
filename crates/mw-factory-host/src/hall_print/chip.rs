//! 芯片厂房：北排拉晶、切片、清洗、注入，南排镀膜、光刻、刻蚀，过道在中间。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const CHIP: HallPrint = HallPrint {
    id: "chip_hall",
    terminal_block: "plant_terminal_wafer",
    terminal: [2, 1, 1],
    last: [64, 13, 26],
    shell,
    fixtures: &[
        ([5, 1, 8], "crystal_puller_t5:south"),
        ([11, 1, 8], "crystal_puller_t5:south"),
        ([17, 1, 8], "wafer_saw_t5:south"),
        ([26, 1, 8], "wafer_cleaner_t5:south"),
        ([38, 1, 8], "wafer_implanter_t5:south"),
        ([50, 1, 8], "wafer_implanter_t5:south"),
        ([58, 1, 16], "film_coater_t5"),
        ([51, 1, 16], "film_coater_t5"),
        ([43, 1, 16], "wafer_stepper_t5"),
        ([34, 1, 16], "wafer_stepper_t5"),
        ([25, 1, 16], "wafer_stepper_t5"),
        ([16, 1, 16], "wafer_etcher_t5"),
        ([7, 1, 16], "wafer_etcher_t5"),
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
