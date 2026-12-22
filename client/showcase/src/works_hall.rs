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

/// 钢铁厂区，在炼钢厂房南边。
pub const SAMPLE: Sample = Sample {
    id: "works-hall",
    name: "钢铁厂区",
    title: "真实大小的钢铁厂，高炉有三十格高，煤和铁矿进，钢板出",
    origin: BlockPos::new(470, 64, 170),
    print: "works_hall",
    parts: &[
        (COAL, "drawer_1"),
        ([144, 1, 26], "pipe_t0"),
        ([143, 1, 26], "pipe_t0"),
        ([142, 1, 26], "pipe_t0"),
        (ORE, "drawer_1"),
        ([144, 1, 28], "pipe_t0"),
        ([143, 1, 28], "pipe_t0"),
        ([142, 1, 28], "pipe_t0"),
        (OXYGEN, "mass_tank_t0"),
        ([144, 1, 31], "fluid_pipe_t0"),
        ([143, 1, 31], "fluid_pipe_t0"),
        ([142, 1, 31], "fluid_pipe_t0"),
        (WATER, "mass_tank_t0"),
        ([144, 1, 34], "fluid_pipe_t0"),
        ([143, 1, 34], "fluid_pipe_t0"),
        ([142, 1, 34], "fluid_pipe_t0"),
        (PLATES, "drawer_2"),
        ([-3, 1, 28], "pipe_t0"),
        ([-2, 1, 28], "pipe_t0"),
        ([-1, 1, 28], "pipe_t0"),
        (WARM, "mass_tank_t0"),
        ([-3, 1, 31], "fluid_pipe_t0"),
        ([-2, 1, 31], "fluid_pipe_t0"),
        ([-1, 1, 31], "fluid_pipe_t0"),
        ([-1, 1, 20], "cable_t5"),
        ([-2, 1, 20], "cable_t5"),
        ([-3, 1, 20], "creative_source"),
        ([-1, 1, 22], "cable_t5"),
        ([-2, 1, 22], "cable_t5"),
        ([-3, 1, 22], "creative_source"),
        ([-1, 1, 24], "cable_t5"),
        ([-2, 1, 24], "cable_t5"),
        ([-3, 1, 24], "creative_source"),
    ],
    yard: crate::works_yard::YARD,
    parked: &[],
    arrows: &[
        ([144, 1, 26], [143, 1, 26]),
        ([144, 1, 28], [143, 1, 28]),
        ([-1, 1, 28], [-2, 1, 28]),
    ],
    goods: &[(COAL, "coal", 1_024), (ORE, "iron_ore", 1_536)],
    fluids: &[(OXYGEN, "oxygen", 80_000), (WATER, "water", 160_000)],
    product: (PLATES, "plate_steel"),
    warm_ms: 180_000,
    views: "inside 474 7 200.5 82 6 11\niron 543 7 205 -8 18 11\nsteel 523 6 204 -20 12 11\nmill 512 8 198.5 118 -6 11\ncoke 602 8 201 -60 0 11\noutside 425 34 262 48 -8 15.5\nyard 668 26 262 -52 -6 15.5\nstacks 660 22 130 -128 4 9.5\n",
};
