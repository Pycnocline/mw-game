//! 炼化厂房：从西到东依次是常压塔、减压塔、裂解炉、重整反应器、聚合釜，末端一座火炬。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const REFINERY: HallPrint = HallPrint {
    id: "refinery_hall",
    terminal_block: "plant_terminal_refinery",
    terminal: [2, 1, 1],
    last: [20, 8, 12],
    shell,
    fixtures: &[
        ([4, 1, 3], "refinery_atmos_tower_t4"),
        ([4, 1, 5], "refinery_atmos_tower_t4"),
        ([4, 1, 7], "refinery_atmos_tower_t4"),
        ([4, 1, 9], "refinery_atmos_tower_t4"),
        ([7, 1, 4], "refinery_vacuum_tower_t4"),
        ([7, 1, 8], "refinery_vacuum_tower_t4"),
        ([10, 1, 4], "refinery_cracker_t4"),
        ([10, 1, 8], "refinery_cracker_t4"),
        ([13, 1, 4], "refinery_reformer_t4"),
        ([13, 1, 8], "refinery_reformer_t4"),
        ([16, 1, 4], "refinery_polymerizer_t4"),
        ([16, 1, 8], "refinery_polymerizer_t4"),
        ([18, 1, 6], "refinery_flare_t4"),
        ([0, 1, 3], "port_fluid_in_t4"),
        ([0, 1, 7], "port_item_in"),
        ([20, 1, 4], "port_item_out"),
        ([20, 1, 7], "port_fluid_out_t2"),
        ([20, 1, 9], "port_fluid_out_t2"),
        ([20, 1, 11], "port_fluid_out_t2"),
        ([20, 1, 2], "port_energy_t5"),
        // 满载用电比一路能送的多，西南角再接一路。
        ([0, 1, 10], "port_energy_t5"),
        ([3, 1, 0], "door_steel"),
        ([3, 2, 0], "door_steel"),
    ],
};

/// 灰色波形钢墙配钢柱和桁架，南面一条玻璃带，屋顶上两排防爆排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 5 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (8, 3 | 9) if x % 3 == 2 => "plant_exhaust",
        (8, _) => "plant_roof",
        (_, 0 | 12) if pillar => "plant_column",
        (2..=4, 12) => "plant_glass",
        (7, _) => "plant_truss",
        _ => "plant_wall",
    }
}
