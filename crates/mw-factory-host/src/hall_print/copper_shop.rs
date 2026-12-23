//! 铜车间：铜厂房的起步版。一套熔炼加四个电解槽，只出铜锭和铜线；以后照铜厂房接着摆电解槽和压延设备。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const COPPER_SHOP: HallPrint = HallPrint {
    id: "copper_shop",
    terminal_block: "plant_terminal_copper",
    terminal: [2, 1, 1],
    last: [46, 12, 23],
    shell,
    fixtures: &[
        ([5, 1, 4], "copper_flash_shaft_t4"),
        ([13, 1, 4], "copper_flash_settler_t4"),
        ([22, 1, 4], "copper_converter_t4"),
        ([30, 1, 4], "copper_anode_furnace_t4"),
        ([38, 1, 4], "copper_anode_wheel_t4"),
        ([44, 1, 4], "plant_loader"),
        ([4, 1, 3], "plant_control"),
        ([29, 1, 3], "plant_control"),
        ([4, 1, 10], "plant_power"),
        ([5, 1, 15], "copper_cell_t4"),
        ([8, 1, 15], "copper_cell_t4"),
        ([11, 1, 15], "copper_cell_t4"),
        ([14, 1, 15], "copper_cell_t4"),
        ([5, 1, 14], "plant_control"),
        ([5, 1, 21], "plant_power"),
        ([26, 1, 15], "copper_rod_caster_t4"),
        ([36, 1, 15], "copper_wire_mill_t4"),
        ([42, 1, 15], "plant_loader"),
        ([23, 1, 14], "plant_control"),
        ([25, 1, 19], "plant_power"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([0, 1, 15], "port_fluid_in_t1"),
        ([0, 1, 19], "port_fluid_in_t1"),
        ([46, 1, 8], "port_item_out"),
        ([46, 1, 2], "port_energy_t4"),
        ([46, 1, 16], "port_energy_t4"),
        ([6, 1, 0], "door_steel"),
        ([6, 2, 0], "door_steel"),
    ],
};

/// 白墙配钢柱，一圈带形窗；屋顶过道上方采光，中间一排排风扇抽走烟气和酸雾。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 9 == 1;
    match (y, z) {
        (0, _) => "concrete",
        (12, 13) if x % 5 == 3 => "plant_exhaust",
        (12, 12) if !pillar => "plant_glass",
        (12, _) => "plant_roof",
        (_, 0 | 23) if pillar => "plant_column",
        (4..=6, _) => "plant_window_band",
        _ => "plant_wall",
    }
}
