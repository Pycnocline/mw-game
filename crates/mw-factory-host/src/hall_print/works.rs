//! 钢铁厂：长 142 格的一整栋，设备都是真实大小，钢坯折回来压成钢板。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const WORKS: HallPrint = HallPrint {
    id: "works_hall",
    terminal_block: "plant_terminal_steel",
    terminal: [2, 1, 26],
    last: [141, 34, 61],
    shell,
    fixtures: &[
        ([22, 1, 24], "works_slab_caster:south"),
        ([52, 1, 24], "works_converter:south"),
        ([73, 1, 24], "works_blast_furnace:south"),
        ([95, 1, 24], "works_hot_stoves:south"),
        ([123, 1, 24], "works_coke_ovens:south"),
        ([50, 1, 36], "mill_furnace"),
        ([63, 1, 36], "press_t5"),
        ([69, 1, 36], "mill_stand"),
        ([75, 1, 36], "mill_stand"),
        ([84, 1, 36], "mill_cooling"),
        ([99, 1, 36], "mill_coiler"),
        ([141, 1, 26], "port_item_in"),
        ([141, 1, 28], "port_item_in"),
        ([141, 1, 31], "port_fluid_in_t1"),
        ([141, 1, 34], "port_fluid_in_t1"),
        ([0, 1, 28], "port_item_out"),
        ([0, 1, 31], "port_fluid_out_t1"),
        ([0, 1, 20], "port_energy_t5"),
        ([0, 1, 22], "port_energy_t5"),
        ([0, 1, 24], "port_energy_t5"),
        ([0, 1, 27], "door_steel"),
        ([0, 2, 27], "door_steel"),
    ],
};

/// 波形钢墙配钢柱，南北墙三条玻璃带，屋顶过道上方一条宽采光带、两侧各一条窄的，其间五排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 0 || x == 141;
    match (y, z) {
        (0, _) => "concrete",
        (34, 7 | 20 | 24 | 40 | 54) if x % 7 == 3 => "plant_exhaust",
        (34, 12..=14 | 28..=32 | 47..=49) if !pillar => "plant_glass",
        (34, _) => "plant_roof",
        (_, 0 | 61) if pillar => "plant_column",
        (3..=6 | 15..=18 | 27..=30, 0 | 61) => "plant_glass",
        (18..=26, 10..=50) if z % 8 != 0 => "plant_glass",
        _ => "plant_siding",
    }
}
