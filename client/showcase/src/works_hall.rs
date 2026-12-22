//! 厂区规模的钢铁厂样板：长 142 格、高 34 格的一整栋，设备都是真实大小。
//!
//! 北排从东到西是焦炉组、热风炉组、高炉、转炉、连铸机，正面朝南对着过道；钢坯到了西头折回来，
//! 南排的压板线从西往东把它压成钢板。东墙供煤、铁矿、氧气和水，西墙收钢板、炉渣和温水。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：煤、铁矿的抽屉柜，氧气罐、水罐。
const COAL: Cell = [145, 1, 26];
const ORE: Cell = [145, 1, 28];
const OXYGEN: Cell = [145, 1, 31];
const WATER: Cell = [145, 1, 34];
/// 收钢板与炉渣的双格柜，收温水的罐。
const PLATES: Cell = [-4, 1, 28];
const WARM: Cell = [-4, 1, 31];
const TERMINAL: Cell = [2, 1, 26];

/// 钢铁厂区，在炼钢厂房南边。
pub const SAMPLE: Sample = Sample {
    id: "works-hall",
    name: "钢铁厂区",
    title: "真实大小的钢铁厂，高炉有三十格高，煤和铁矿进，钢板出",
    origin: BlockPos::new(470, 64, 170),
    last: [141, 34, 61],
    shell,
    parts: &[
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
        (COAL, "drawer_1"),
        ([144, 1, 26], "pipe_t0"),
        ([143, 1, 26], "pipe_t0"),
        ([142, 1, 26], "pipe_t0"),
        ([141, 1, 26], "port_item_in"),
        (ORE, "drawer_1"),
        ([144, 1, 28], "pipe_t0"),
        ([143, 1, 28], "pipe_t0"),
        ([142, 1, 28], "pipe_t0"),
        ([141, 1, 28], "port_item_in"),
        (OXYGEN, "mass_tank_t0"),
        ([144, 1, 31], "fluid_pipe_t0"),
        ([143, 1, 31], "fluid_pipe_t0"),
        ([142, 1, 31], "fluid_pipe_t0"),
        ([141, 1, 31], "port_fluid_in_t1"),
        (WATER, "mass_tank_t0"),
        ([144, 1, 34], "fluid_pipe_t0"),
        ([143, 1, 34], "fluid_pipe_t0"),
        ([142, 1, 34], "fluid_pipe_t0"),
        ([141, 1, 34], "port_fluid_in_t1"),
        (PLATES, "drawer_2"),
        ([-3, 1, 28], "pipe_t0"),
        ([-2, 1, 28], "pipe_t0"),
        ([-1, 1, 28], "pipe_t0"),
        ([0, 1, 28], "port_item_out"),
        (WARM, "mass_tank_t0"),
        ([-3, 1, 31], "fluid_pipe_t0"),
        ([-2, 1, 31], "fluid_pipe_t0"),
        ([-1, 1, 31], "fluid_pipe_t0"),
        ([0, 1, 31], "port_fluid_out_t1"),
        ([0, 1, 20], "port_energy_t5"),
        ([-1, 1, 20], "cable_t5"),
        ([-2, 1, 20], "cable_t5"),
        ([-3, 1, 20], "creative_source"),
        ([0, 1, 22], "port_energy_t5"),
        ([-1, 1, 22], "cable_t5"),
        ([-2, 1, 22], "cable_t5"),
        ([-3, 1, 22], "creative_source"),
        ([0, 1, 24], "port_energy_t5"),
        ([-1, 1, 24], "cable_t5"),
        ([-2, 1, 24], "cable_t5"),
        ([-3, 1, 24], "creative_source"),
        (TERMINAL, "plant_terminal_steel"),
    ],
    yard: crate::works_yard::YARD,
    arrows: &[
        ([144, 1, 26], [143, 1, 26]),
        ([144, 1, 28], [143, 1, 28]),
        ([-1, 1, 28], [-2, 1, 28]),
    ],
    goods: &[(COAL, "coal", 1_024), (ORE, "iron_ore", 1_536)],
    fluids: &[(OXYGEN, "oxygen", 80_000), (WATER, "water", 160_000)],
    product: (PLATES, "plate_steel"),
    terminal: TERMINAL,
    warm_ms: 180_000,
    views: "inside 474 7 200.5 82 6 11\niron 543 7 205 -8 18 11\nsteel 523 6 204 -20 12 11\nmill 512 8 198.5 118 -6 11\ncoke 602 8 201 -60 0 11\noutside 425 34 262 48 -8 15.5\nyard 668 26 262 -52 -6 15.5\nstacks 660 22 130 -128 4 9.5\n",
};

/// 波形钢墙配钢柱，南北墙三条玻璃带，屋顶过道上方一条宽采光带、两侧各一条窄的，其间五排排风扇。
fn shell([x, y, z]: Cell) -> &'static str {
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
