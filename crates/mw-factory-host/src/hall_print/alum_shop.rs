//! 铝厂车间：起步版。北边制氧化铝，中间一排四台电解槽，南边铸锭机，出铝锭。以后接着盖轧机和挤压机。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const ALUM_SHOP: HallPrint = HallPrint {
    id: "alum_shop",
    terminal_block: "plant_terminal_alum",
    terminal: [2, 1, 1],
    last: [35, 13, 33],
    shell,
    fixtures: &[
        ([6, 1, 3], "plant_loader"),
        ([11, 1, 3], "alum_digester_t4"),
        ([18, 1, 3], "alum_precipitator_t4"),
        ([28, 1, 3], "alum_calciner_t4"),
        ([10, 1, 10], "plant_control"),
        ([17, 1, 10], "plant_power"),
        ([6, 1, 13], "plant_control"),
        ([9, 1, 13], "alum_cell_t4"),
        ([13, 1, 13], "alum_cell_t4"),
        ([17, 1, 13], "alum_cell_t4"),
        ([21, 1, 13], "alum_cell_t4"),
        ([24, 1, 13], "plant_power"),
        ([17, 1, 26], "alum_caster_t4"),
        ([14, 1, 30], "plant_control"),
        ([19, 1, 30], "plant_power"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 8], "port_fluid_in_t1"),
        ([35, 1, 30], "port_item_out"),
        ([35, 1, 2], "port_energy_t4"),
        ([35, 1, 4], "port_energy_t4"),
        ([5, 1, 0], "door_steel"),
        ([5, 2, 0], "door_steel"),
        ([35, 1, 16], "door_shutter"),
        ([35, 1, 17], "door_shutter"),
        ([35, 1, 18], "door_shutter"),
        ([35, 1, 19], "door_shutter"),
        ([35, 2, 16], "door_shutter"),
        ([35, 2, 17], "door_shutter"),
        ([35, 2, 18], "door_shutter"),
        ([35, 2, 19], "door_shutter"),
        ([35, 3, 16], "door_shutter"),
        ([35, 3, 17], "door_shutter"),
        ([35, 3, 18], "door_shutter"),
        ([35, 3, 19], "door_shutter"),
        ([35, 4, 16], "door_shutter"),
        ([35, 4, 17], "door_shutter"),
        ([35, 4, 18], "door_shutter"),
        ([35, 4, 19], "door_shutter"),
    ],
};

/// 灰白墙板配钢柱，一圈带形窗；屋顶上一排排气扇，两侧采光带。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 7 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (13, 7 | 20) if x % 5 == 3 => "plant_exhaust",
        (13, 11 | 24) if !pillar => "plant_glass",
        (13, _) => "plant_roof",
        (_, 0 | 33) if pillar => "plant_column",
        (4..=6, _) => "plant_window_band",
        (12, _) => "plant_truss",
        _ => "plant_wall",
    }
}
