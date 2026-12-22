//! 炼钢车间：3 到 5 格的小型机，焦炉、高炉、转炉、连铸机、热轧机南北各一排。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const STEEL: HallPrint = HallPrint {
    id: "steel_hall",
    terminal_block: "plant_terminal_steel",
    terminal: [2, 1, 1],
    last: [30, 8, 14],
    shell,
    fixtures: &[
        ([4, 1, 5], "steel_coke_oven_t3:south"),
        ([4, 1, 9], "steel_coke_oven_t3"),
        ([9, 1, 5], "steel_blast_furnace_t3:south"),
        ([9, 1, 9], "steel_blast_furnace_t3"),
        ([13, 1, 5], "steel_converter_t3:south"),
        ([13, 1, 9], "steel_converter_t3"),
        ([18, 1, 5], "steel_strand_caster_t3:south"),
        ([18, 1, 9], "steel_strand_caster_t3"),
        ([24, 1, 5], "steel_rolling_mill_t3:south"),
        ([24, 1, 9], "steel_rolling_mill_t3"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 7], "port_fluid_in_t1"),
        ([0, 1, 9], "port_fluid_in_t1"),
        ([30, 1, 4], "port_item_out"),
        ([30, 1, 7], "port_fluid_out_t1"),
        ([30, 1, 9], "port_fluid_out_t1"),
        ([30, 1, 2], "port_energy_t5"),
        ([3, 1, 0], "door_steel"),
        ([3, 2, 0], "door_steel"),
    ],
};

/// 波形钢墙配钢柱，南面一条玻璃带，屋顶上嵌一排排风扇和采光带。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 5 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (8, 4 | 10) if x % 5 == 2 => "plant_exhaust",
        (8, 7) if !pillar => "plant_glass",
        (8, _) => "plant_roof",
        (_, 0 | 14) if pillar => "plant_column",
        (2..=5, 14) => "plant_glass",
        _ => "plant_siding",
    }
}
