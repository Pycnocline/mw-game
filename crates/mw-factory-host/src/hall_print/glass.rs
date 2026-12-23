//! 玻璃厂房：一条从西往东的浮法线。北排是配料塔、两段熔窑、两段锡槽、两段退火窑和切割机，
//! 南排从东往西接着钢化、切割和研磨，西南角是纯碱窑。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const GLASS: HallPrint = HallPrint {
    id: "glass_hall",
    terminal_block: "plant_terminal_glass",
    terminal: [2, 1, 1],
    last: [95, 12, 23],
    shell,
    fixtures: &[
        ([9, 1, 8], "plant_loader"),
        ([13, 1, 8], "glass_batcher_t4"),
        ([20, 1, 8], "glass_melter_t4"),
        ([28, 1, 8], "glass_melter_t4"),
        ([38, 1, 8], "glass_float_bath_t4"),
        ([50, 1, 8], "glass_float_bath_t4"),
        ([62, 1, 8], "glass_lehr_t4"),
        ([74, 1, 8], "glass_lehr_t4"),
        ([84, 1, 8], "glass_cutter_t4"),
        ([20, 1, 7], "plant_control"),
        ([26, 1, 7], "plant_power"),
        ([62, 1, 7], "plant_control"),
        ([70, 1, 7], "plant_power"),
        ([85, 1, 16], "glass_temperer_t4"),
        ([75, 1, 16], "glass_temperer_t4"),
        ([66, 1, 16], "glass_cutter_t4"),
        ([59, 1, 16], "glass_polisher_t4"),
        ([92, 1, 16], "plant_loader"),
        ([72, 1, 15], "plant_control"),
        ([65, 1, 15], "plant_power"),
        ([8, 1, 16], "glass_soda_kiln_t3"),
        ([14, 1, 16], "plant_loader"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 7], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([0, 1, 13], "port_item_in"),
        ([95, 1, 12], "port_item_out"),
        ([95, 1, 2], "port_energy_t4"),
        ([95, 1, 4], "port_energy_t4"),
        ([0, 1, 20], "port_energy_t4"),
        ([4, 1, 0], "cleanroom_door"),
        ([4, 2, 0], "cleanroom_door"),
    ],
};

/// 长条厂房：白墙配钢柱，南北两道高带形窗，屋顶中缝一排排风扇，两边天窗。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 7;
    match (y, z) {
        (0, _) => "concrete",
        (12, 12) if x % 7 == 3 => "plant_exhaust",
        (12, 5 | 18) if !pillar => "plant_glass",
        (12, _) => "plant_roof",
        (_, 0 | 23) if pillar => "plant_column",
        (3..=4 | 8..=9, _) => "plant_window_band",
        (11, _) => "plant_truss",
        _ => "plant_wall",
    }
}
