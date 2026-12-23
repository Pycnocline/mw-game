//! 铜厂房样板：照“铜厂房”图纸搭的整厂，西墙供铜矿、细沙、煤、氧气和水，东墙收铜线、铜板、铜箔和铜排；
//! 南墙外立两根高烟囱。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜和罐。
const ORE: Cell = [-4, 1, 2];
const SAND: Cell = [-4, 1, 6];
const COAL: Cell = [-4, 1, 10];
const OXYGEN: Cell = [-4, 1, 15];
const WATER: Cell = [-4, 1, 19];
/// 东墙外收成品的箱子。
const GOODS: Cell = [53, 1, 8];

/// 铜厂房。
pub const SAMPLE: Sample = Sample {
    id: "copper-hall",
    name: "铜厂房",
    title: "铜矿进、铜线铜箔出的整间冶炼厂房，十二个电解槽一字排开",
    origin: BlockPos::new(900, 64, 100),
    print: "copper_hall",
    parts: &[
        (ORE, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (SAND, "drawer_1"),
        ([-3, 1, 6], "pipe_t0"),
        ([-2, 1, 6], "pipe_t0"),
        ([-1, 1, 6], "pipe_t0"),
        (COAL, "drawer_1"),
        ([-3, 1, 10], "pipe_t0"),
        ([-2, 1, 10], "pipe_t0"),
        ([-1, 1, 10], "pipe_t0"),
        (OXYGEN, "mass_tank_t0"),
        ([-3, 1, 15], "fluid_pipe_t0"),
        ([-2, 1, 15], "fluid_pipe_t0"),
        ([-1, 1, 15], "fluid_pipe_t0"),
        (WATER, "mass_tank_t0"),
        ([-3, 1, 19], "fluid_pipe_t0"),
        ([-2, 1, 19], "fluid_pipe_t0"),
        ([-1, 1, 19], "fluid_pipe_t0"),
        ([51, 1, 8], "pipe_t0"),
        ([52, 1, 8], "pipe_t0"),
        (GOODS, "chest"),
        ([51, 1, 2], "cable_t4"),
        ([52, 1, 2], "cable_t4"),
        ([53, 1, 2], "creative_source"),
        ([51, 1, 16], "cable_t4"),
        ([52, 1, 16], "cable_t4"),
        ([53, 1, 16], "creative_source"),
        ([51, 1, 22], "cable_t4"),
        ([52, 1, 22], "cable_t4"),
        ([53, 1, 22], "creative_source"),
    ],
    yard: &[
        ([10, 1, 35], [12, 26, 37], "chimney"),
        ([24, 1, 35], [26, 26, 37], "chimney"),
    ],
    parked: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 6], [-2, 1, 6]),
        ([-3, 1, 10], [-2, 1, 10]),
        ([51, 1, 8], [52, 1, 8]),
    ],
    goods: &[
        (ORE, "copper_ore", 1_024),
        (SAND, "sand", 256),
        (COAL, "coal", 128),
    ],
    fluids: &[(OXYGEN, "oxygen", 80_000), (WATER, "water", 80_000)],
    product: (GOODS, "wire"),
    warm_ms: 200_000,
    views:
        "inside 901 5 112.5 90 -10 11\ncells 904 8 113 70 -25 11\noutside 880 20 170 40 -10 15.5\n",
};
