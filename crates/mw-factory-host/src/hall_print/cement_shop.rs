//! 水泥车间：起步版。北排破碎、生料磨和预热塔，中间两座回转窑，南排篦冷机、水泥磨和预制件成型台，
//! 出混凝土。每排背后贴一组柜子，以后照样往南接着盖。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const CEMENT_SHOP: HallPrint = HallPrint {
    id: "cement_shop",
    terminal_block: "plant_terminal_cement",
    terminal: [2, 1, 1],
    last: [34, 16, 35],
    shell,
    fixtures: &[
        ([3, 1, 3], "cement_crusher_t3"),
        ([10, 1, 3], "cement_raw_mill_t3"),
        ([17, 1, 3], "cement_preheater_t3"),
        ([3, 1, 8], "plant_control"),
        ([8, 1, 8], "plant_power"),
        ([13, 1, 8], "plant_loader"),
        ([9, 1, 15], "cement_kiln_t3"),
        ([25, 1, 15], "cement_kiln_t3"),
        ([4, 1, 20], "plant_control"),
        ([9, 1, 20], "plant_power"),
        ([5, 1, 25], "cement_cooler_t3"),
        ([13, 1, 25], "cement_finish_mill_t3"),
        ([21, 1, 25], "cement_caster_t3"),
        ([3, 1, 30], "plant_control"),
        ([8, 1, 30], "plant_power"),
        ([13, 1, 30], "plant_loader"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 8], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([34, 1, 30], "port_item_out"),
        ([34, 1, 2], "port_energy_t4"),
        ([34, 1, 4], "port_energy_t4"),
        ([5, 1, 0], "door_steel"),
        ([5, 2, 0], "door_steel"),
    ],
};

/// 混凝土墙配钢柱，一圈带形窗，屋顶两排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 17 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (16, 11 | 23) if x % 5 == 3 => "plant_exhaust",
        (16, _) => "plant_roof",
        (_, 0 | 35) if pillar => "plant_column",
        (4..=6, _) => "plant_window_band",
        (15, _) => "plant_truss",
        _ => "plant_wall",
    }
}
