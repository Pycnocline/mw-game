//! 芯片车间：芯片厂房的起步版，每道工序一台，北排拉晶、切片、清洗、注入，南排镀膜、光刻、刻蚀。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const CHIP_SHOP: HallPrint = HallPrint {
    id: "chip_shop",
    terminal_block: "plant_terminal_wafer",
    terminal: [2, 1, 1],
    last: [40, 11, 20],
    shell,
    fixtures: &[
        ([5, 1, 6], "crystal_puller_t5:south"),
        ([11, 1, 6], "wafer_saw_t5:south"),
        ([20, 1, 6], "wafer_cleaner_t5:south"),
        ([32, 1, 6], "wafer_implanter_t5:south"),
        ([34, 1, 12], "film_coater_t5"),
        ([26, 1, 12], "wafer_stepper_t5"),
        ([17, 1, 12], "wafer_etcher_t5"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_fluid_in_t1"),
        ([0, 1, 6], "port_fluid_in_t1"),
        ([0, 1, 8], "port_fluid_in_t1"),
        ([40, 1, 9], "port_item_out"),
        ([40, 1, 2], "port_energy_t5"),
        ([40, 1, 4], "port_energy_t5"),
        ([40, 1, 6], "port_energy_t5"),
        ([0, 1, 10], "cleanroom_door"),
        ([0, 2, 10], "cleanroom_door"),
    ],
};

/// 南北各两条带形窗，屋顶过道上方采光，两边铺过滤单元，南沿一排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (11, 18) if x % 6 == 2 => "plant_exhaust",
        (11, 3 | 5 | 7 | 11 | 13 | 15) if x % 4 == 2 => "plant_filter_t3",
        (11, 9) if !pillar => "plant_glass",
        (11, _) => "plant_roof",
        (_, 0 | 20) if pillar => "plant_column",
        (3..=5 | 8..=9, 0 | 20) => "plant_glass",
        _ => "plant_wall",
    }
}
