//! 钢铁厂：长 142 格的一整栋，设备都是真实大小，拆成一件件的组件挨着摆；钢坯折回来压成钢板。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const WORKS: HallPrint = HallPrint {
    id: "works_hall",
    terminal_block: "plant_terminal_steel",
    terminal: [2, 1, 26],
    last: [141, 34, 61],
    shell,
    fixtures: &[
        // 连铸：切割段在西头，接着浇注段、钢包炉和转炉，四件共用一套柜子。
        ([12, 1, 24], "works_slab_cutter:south"),
        ([32, 1, 24], "works_slab_caster:south"),
        ([46, 1, 24], "works_ladle_furnace:south"),
        ([58, 1, 24], "works_converter:south"),
        ([36, 1, 25], "plant_control:south"),
        ([39, 1, 25], "plant_power:south"),
        // 高炉：炉体居中，出铁场在前，西边是上料斜桥和除尘器，东边三座热风炉。七件用两套柜子。
        ([94, 1, 18], "works_blast_furnace:south"),
        ([94, 1, 24], "works_casting_house:south"),
        ([79, 1, 13], "works_skip_hoist:south"),
        ([83, 1, 8], "works_dust_catcher:south"),
        ([105, 1, 21], "works_hot_stove:south"),
        ([112, 1, 21], "works_hot_stove:south"),
        ([119, 1, 21], "works_hot_stove:south"),
        ([70, 1, 13], "plant_loader:south"),
        ([84, 1, 14], "plant_control:south"),
        ([81, 1, 14], "plant_power:south"),
        ([106, 1, 22], "plant_control:south"),
        ([115, 1, 22], "plant_power:south"),
        // 焦炉：三段连成一座，在厂房东南角，正面朝北。
        ([115, 1, 46], "works_coke_oven"),
        ([125, 1, 46], "works_coke_oven"),
        ([135, 1, 46], "works_coke_oven"),
        ([108, 1, 52], "plant_loader"),
        ([113, 1, 45], "plant_control"),
        ([123, 1, 45], "plant_power"),
        ([50, 1, 36], "mill_furnace"),
        ([63, 1, 36], "press_t5"),
        ([69, 1, 36], "mill_stand"),
        ([75, 1, 36], "mill_stand"),
        ([84, 1, 36], "mill_cooling"),
        ([99, 1, 36], "mill_coiler"),
        ([47, 1, 50], "plant_control:south"),
        ([50, 1, 50], "plant_power:south"),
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
