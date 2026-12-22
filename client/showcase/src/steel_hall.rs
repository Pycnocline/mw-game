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

/// 炼钢厂房，在芯片厂房南边。
pub const SAMPLE: Sample = Sample {
    id: "steel-hall",
    name: "炼钢厂房",
    title: "红墙的炼钢厂房，煤和铁矿进，钢板和能发电的煤气出",
    origin: BlockPos::new(470, 64, 130),
    print: "steel_hall",
    parts: &[
        (COAL, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (ORE, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (OXYGEN, "tank_t2"),
        ([-3, 1, 7], "fluid_pipe_t0"),
        ([-2, 1, 7], "fluid_pipe_t0"),
        ([-1, 1, 7], "fluid_pipe_t0"),
        (WATER, "mass_tank_t0"),
        ([-3, 1, 9], "fluid_pipe_t0"),
        ([-2, 1, 9], "fluid_pipe_t0"),
        ([-1, 1, 9], "fluid_pipe_t0"),
        ([31, 1, 4], "pipe_t0"),
        ([32, 1, 4], "pipe_t0"),
        (PLATES, "drawer_2"),
        ([31, 1, 7], "fluid_pipe_t0"),
        ([32, 1, 7], "fluid_pipe_t0"),
        (GAS, "mass_tank_t0"),
        ([31, 1, 9], "fluid_pipe_t0"),
        ([32, 1, 9], "fluid_pipe_t0"),
        (WARM, "mass_tank_t0"),
        ([31, 1, 2], "cable_t5"),
        ([32, 1, 2], "cable_t5"),
        ([33, 1, 2], "creative_source"),
    ],
    yard: &[],
    parked: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([31, 1, 4], [32, 1, 4]),
    ],
    goods: &[(COAL, "coal", 1_024), (ORE, "iron_ore", 1_536)],
    fluids: &[(OXYGEN, "oxygen", 80_000), (WATER, "water", 160_000)],
    product: (PLATES, "plate_steel"),
    warm_ms: 90_000,
    views: "inside 472 3 137.5 90 -4 11\nfurnaces 478 3.5 137.5 62 -2 17\nmills 497 4 137.5 -62 -8 17\noutside 486 8 168 0 -10 17\n",
};
