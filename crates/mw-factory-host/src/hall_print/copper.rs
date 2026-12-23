//! 铜厂房：北排熔炼（反应塔、沉淀池、转炉、阳极炉、浇铸盘），中排十二个电解槽，南排连铸、拉线、压板、制箔、轧排。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const COPPER: HallPrint = HallPrint {
    id: "copper_hall",
    terminal_block: "plant_terminal_copper",
    terminal: [2, 1, 1],
    last: [50, 12, 32],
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
        ([17, 1, 15], "copper_cell_t4"),
        ([20, 1, 15], "copper_cell_t4"),
        ([23, 1, 15], "copper_cell_t4"),
        ([26, 1, 15], "copper_cell_t4"),
        ([29, 1, 15], "copper_cell_t4"),
        ([32, 1, 15], "copper_cell_t4"),
        ([35, 1, 15], "copper_cell_t4"),
        ([38, 1, 15], "copper_cell_t4"),
        ([5, 1, 14], "plant_control"),
        ([5, 1, 21], "plant_power"),
        ([17, 1, 14], "plant_control"),
        ([17, 1, 21], "plant_power"),
        ([29, 1, 14], "plant_control"),
        ([29, 1, 21], "plant_power"),
        ([8, 1, 25], "copper_rod_caster_t4"),
        ([18, 1, 25], "copper_wire_mill_t4"),
        ([26, 1, 25], "copper_plate_mill_t4"),
        ([33, 1, 25], "copper_foil_drum_t4"),
        ([40, 1, 25], "copper_busbar_press_t4"),
        ([46, 1, 25], "plant_loader"),
        ([7, 1, 24], "plant_control"),
        ([31, 1, 24], "plant_control"),
        ([7, 1, 29], "plant_power"),
        ([25, 1, 29], "plant_power"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([0, 1, 15], "port_fluid_in_t1"),
        ([0, 1, 19], "port_fluid_in_t1"),
        ([50, 1, 8], "port_item_out"),
        ([50, 1, 2], "port_energy_t4"),
        ([50, 1, 16], "port_energy_t4"),
        ([50, 1, 22], "port_energy_t4"),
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
        (12, 12 | 23) if !pillar => "plant_glass",
        (12, _) => "plant_roof",
        (_, 0 | 32) if pillar => "plant_column",
        (4..=6, _) => "plant_window_band",
        _ => "plant_wall",
    }
}
