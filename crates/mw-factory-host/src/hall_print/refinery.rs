//! 炼化厂房：设备按足尺寸排成两排，中间一条走道。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const REFINERY: HallPrint = HallPrint {
    id: "refinery_hall",
    terminal_block: "plant_terminal_refinery",
    terminal: [2, 1, 1],
    last: [60, 20, 23],
    shell,
    fixtures: &[
        // 前排常压塔、减压塔和火炬，后排裂解炉、重整反应器和聚合釜。
        ([6, 1, 3], "refinery_atmos_tower_t4"),
        ([13, 1, 3], "refinery_atmos_tower_t4"),
        ([20, 1, 3], "refinery_atmos_tower_t4"),
        ([27, 1, 3], "refinery_atmos_tower_t4"),
        ([33, 1, 3], "refinery_vacuum_tower_t4"),
        ([39, 1, 3], "refinery_vacuum_tower_t4"),
        ([45, 1, 3], "refinery_flare_t4"),
        ([7, 1, 13], "refinery_cracker_t4"),
        ([16, 1, 13], "refinery_cracker_t4"),
        ([26, 1, 13], "refinery_reformer_t4"),
        ([37, 1, 13], "refinery_reformer_t4"),
        ([46, 1, 13], "refinery_polymerizer_t4"),
        ([54, 1, 13], "refinery_polymerizer_t4"),
        ([0, 1, 4], "port_fluid_in_t4"),
        ([0, 1, 8], "port_item_in"),
        ([60, 1, 3], "port_item_out"),
        ([60, 1, 6], "port_fluid_out_t2"),
        ([60, 1, 9], "port_fluid_out_t2"),
        ([60, 1, 12], "port_fluid_out_t2"),
        ([60, 1, 16], "port_energy_t5"),
        // 满载用电比一路能送的多，西南角再接一路。
        ([0, 1, 18], "port_energy_t5"),
        ([3, 1, 0], "door_steel"),
        ([3, 2, 0], "door_steel"),
    ],
};

/// 灰色波形钢墙配钢柱和桁架，南面两条玻璃带，屋顶上两排防爆排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 6 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (20, 8 | 16) if x % 6 == 3 => "plant_exhaust",
        (20, _) => "plant_roof",
        (_, 0 | 23) if pillar => "plant_column",
        (3..=6 | 11..=12, 23) => "plant_glass",
        (19, _) => "plant_truss",
        _ => "plant_wall",
    }
}
