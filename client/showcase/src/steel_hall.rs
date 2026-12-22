//! 炼钢厂房样板：红色波形钢墙，从西到东依次是焦炉、高炉、转炉、连铸机、热轧机，
//! 南北各一排，正面都朝中间的过道。
//! 西边供煤、铁矿、氧气和水，东边收钢板与炉渣，煤气和温水各进一只罐。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：煤、铁矿的抽屉柜，氧气罐、水罐。
const COAL: Cell = [-4, 1, 2];
const ORE: Cell = [-4, 1, 4];
const OXYGEN: Cell = [-4, 1, 7];
const WATER: Cell = [-4, 1, 9];
/// 收钢板与炉渣的双格柜，收煤气和温水的罐。
const PLATES: Cell = [33, 1, 4];
const GAS: Cell = [33, 1, 7];
const WARM: Cell = [33, 1, 9];
const TERMINAL: Cell = [2, 1, 1];

/// 炼钢厂房，在芯片厂房南边。
pub const SAMPLE: Sample = Sample {
    id: "steel-hall",
    name: "炼钢厂房",
    title: "红墙的炼钢厂房，煤和铁矿进，钢板和能发电的煤气出",
    origin: BlockPos::new(470, 64, 130),
    last: [30, 8, 14],
    shell,
    parts: &[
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
        (COAL, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        ([0, 1, 2], "port_item_in"),
        (ORE, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        ([0, 1, 4], "port_item_in"),
        (OXYGEN, "tank_t2"),
        ([-3, 1, 7], "fluid_pipe_t0"),
        ([-2, 1, 7], "fluid_pipe_t0"),
        ([-1, 1, 7], "fluid_pipe_t0"),
        ([0, 1, 7], "port_fluid_in_t1"),
        (WATER, "mass_tank_t0"),
        ([-3, 1, 9], "fluid_pipe_t0"),
        ([-2, 1, 9], "fluid_pipe_t0"),
        ([-1, 1, 9], "fluid_pipe_t0"),
        ([0, 1, 9], "port_fluid_in_t1"),
        ([30, 1, 4], "port_item_out"),
        ([31, 1, 4], "pipe_t0"),
        ([32, 1, 4], "pipe_t0"),
        (PLATES, "drawer_2"),
        ([30, 1, 7], "port_fluid_out_t1"),
        ([31, 1, 7], "fluid_pipe_t0"),
        ([32, 1, 7], "fluid_pipe_t0"),
        (GAS, "mass_tank_t0"),
        ([30, 1, 9], "port_fluid_out_t1"),
        ([31, 1, 9], "fluid_pipe_t0"),
        ([32, 1, 9], "fluid_pipe_t0"),
        (WARM, "mass_tank_t0"),
        ([30, 1, 2], "port_energy_t5"),
        ([31, 1, 2], "cable_t5"),
        ([32, 1, 2], "cable_t5"),
        ([33, 1, 2], "creative_source"),
        (TERMINAL, "plant_terminal_steel"),
    ],
    yard: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([31, 1, 4], [32, 1, 4]),
    ],
    goods: &[(COAL, "coal", 1_024), (ORE, "iron_ore", 1_536)],
    fluids: &[(OXYGEN, "oxygen", 80_000), (WATER, "water", 160_000)],
    product: (PLATES, "plate_steel"),
    terminal: TERMINAL,
    warm_ms: 90_000,
    views: "inside 472 3 137.5 90 -4 11\nfurnaces 478 3.5 137.5 62 -2 17\nmills 497 4 137.5 -62 -8 17\noutside 486 8 168 0 -10 17\n",
};

/// 波形钢墙配钢柱，南面一条玻璃带，屋顶上嵌一排排风扇和采光带。
fn shell([x, y, z]: Cell) -> &'static str {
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
