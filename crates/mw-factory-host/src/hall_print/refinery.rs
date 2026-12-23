//! 炼化厂房：工位按足尺寸肩并肩排成两排，配套贴着摆，中间一条走道。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const REFINERY: HallPrint = HallPrint {
    id: "refinery_hall",
    terminal_block: "plant_terminal_refinery",
    terminal: [2, 1, 1],
    last: [60, 20, 23],
    shell,
    fixtures: &[
        // 前排四座常压塔、两座减压塔和火炬肩并肩连成一组；控制柜在正面，配电柜在背后。
        ([6, 1, 3], "refinery_atmos_tower_t4"),
        ([12, 1, 3], "refinery_atmos_tower_t4"),
        ([18, 1, 3], "refinery_atmos_tower_t4"),
        ([24, 1, 3], "refinery_atmos_tower_t4"),
        ([29, 1, 3], "refinery_vacuum_tower_t4"),
        ([34, 1, 3], "refinery_vacuum_tower_t4"),
        ([38, 1, 3], "refinery_flare_t4"),
        ([7, 1, 2], "plant_control"),
        ([31, 1, 2], "plant_control"),
        ([12, 1, 9], "plant_power"),
        ([24, 1, 9], "plant_power"),
        // 前排的加热炉、冷凝器和泵组接在火炬东边。
        ([41, 1, 3], "plant_furnace"),
        ([45, 1, 3], "plant_cooler"),
        ([48, 1, 3], "plant_pump"),
        ([51, 1, 3], "plant_furnace"),
        ([55, 1, 3], "plant_cooler"),
        ([58, 1, 3], "plant_pump"),
        // 后排两座裂解炉、两座重整反应器和两台聚合釜另成一组，上下料台在聚合釜那头。
        ([7, 1, 13], "refinery_cracker_t4"),
        ([15, 1, 13], "refinery_cracker_t4"),
        ([24, 1, 13], "refinery_reformer_t4"),
        ([34, 1, 13], "refinery_reformer_t4"),
        ([42, 1, 13], "refinery_polymerizer_t4"),
        ([49, 1, 13], "refinery_polymerizer_t4"),
        ([55, 1, 13], "plant_loader"),
        ([12, 1, 12], "plant_control"),
        ([31, 1, 12], "plant_control"),
        ([7, 1, 21], "plant_power"),
        ([34, 1, 19], "plant_power"),
        ([21, 1, 19], "plant_furnace"),
        ([26, 1, 19], "plant_cooler"),
        ([42, 1, 20], "plant_cooler"),
        ([11, 1, 21], "plant_pump"),
        ([15, 1, 21], "plant_pump"),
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
