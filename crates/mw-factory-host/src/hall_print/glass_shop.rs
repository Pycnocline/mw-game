//! 玻璃车间：玻璃厂房的起步版，一座纯碱窑给一座小熔窑供料，出玻璃块。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const GLASS_SHOP: HallPrint = HallPrint {
    id: "glass_shop",
    terminal_block: "plant_terminal_glass",
    terminal: [2, 1, 1],
    last: [21, 8, 17],
    shell,
    fixtures: &[
        ([7, 1, 6], "glass_soda_kiln_t3"),
        ([13, 1, 6], "plant_loader"),
        ([17, 1, 6], "glass_pot_kiln_t3"),
        ([17, 1, 5], "plant_control"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 7], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([21, 1, 8], "port_item_out"),
        ([21, 1, 2], "port_energy_t4"),
        ([9, 1, 17], "cleanroom_door"),
        ([9, 2, 17], "cleanroom_door"),
    ],
};

/// 白墙配钢柱，一圈带形窗，屋顶中间一排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 9 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (8, 9) if x % 6 == 3 => "plant_exhaust",
        (8, _) => "plant_roof",
        (_, 0 | 17) if pillar => "plant_column",
        (4..=5, _) => "plant_window_band",
        _ => "plant_wall",
    }
}
