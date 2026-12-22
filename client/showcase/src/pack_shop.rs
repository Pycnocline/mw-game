//! 封装车间样板：起步规模，五台机器排成一条线，从西头的冲框机到东头的切筋测试机。
//! 西边供裸片、铜板、铜线和沙，南边两只罐供液态锡和石脑油，东边收成品芯片。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：裸片、铜板、铜线、沙各一只柜；液态锡罐、石脑油罐。
const CHIPS: Cell = [-4, 1, 1];
const COPPER: Cell = [-4, 1, 3];
const WIRE: Cell = [-4, 1, 5];
const SAND: Cell = [-4, 1, 7];
const TIN: Cell = [6, 1, 13];
const NAPHTHA: Cell = [14, 1, 13];
const PARTS: Cell = [37, 1, 6];

/// 封装车间，在封装厂房东边。
pub const SAMPLE: Sample = Sample {
    id: "pack-shop",
    name: "封装车间",
    title: "封装车间，五台机器排成一条线，封装厂从这里起步",
    origin: BlockPos::new(612, 64, 100),
    print: "pack_shop",
    parts: &[
        (CHIPS, "drawer_1"),
        ([-3, 1, 1], "pipe_t0"),
        ([-2, 1, 1], "pipe_t0"),
        ([-1, 1, 1], "pipe_t0"),
        (COPPER, "drawer_1"),
        ([-3, 1, 3], "pipe_t0"),
        ([-2, 1, 3], "pipe_t0"),
        ([-1, 1, 3], "pipe_t0"),
        (WIRE, "drawer_1"),
        ([-3, 1, 5], "pipe_t0"),
        ([-2, 1, 5], "pipe_t0"),
        ([-1, 1, 5], "pipe_t0"),
        (SAND, "drawer_1"),
        ([-3, 1, 7], "pipe_t0"),
        ([-2, 1, 7], "pipe_t0"),
        ([-1, 1, 7], "pipe_t0"),
        (TIN, "tank_t2"),
        ([6, 1, 12], "fluid_pipe_t0"),
        ([6, 1, 11], "fluid_pipe_t0"),
        ([6, 1, 10], "fluid_pipe_t0"),
        (NAPHTHA, "tank_t2"),
        ([14, 1, 12], "fluid_pipe_t0"),
        ([14, 1, 11], "fluid_pipe_t0"),
        ([14, 1, 10], "fluid_pipe_t0"),
        ([35, 1, 6], "pipe_t0"),
        ([36, 1, 6], "pipe_t0"),
        (PARTS, "drawer_1"),
        ([35, 1, 2], "cable_t5"),
        ([36, 1, 2], "cable_t5"),
        ([37, 1, 2], "creative_source"),
        ([35, 1, 4], "cable_t5"),
        ([36, 1, 4], "cable_t5"),
        ([37, 1, 4], "creative_source"),
    ],
    yard: &[],
    parked: &[],
    arrows: &[
        ([-3, 1, 1], [-2, 1, 1]),
        ([-3, 1, 3], [-2, 1, 3]),
        ([-3, 1, 5], [-2, 1, 5]),
        ([-3, 1, 7], [-2, 1, 7]),
        ([35, 1, 6], [36, 1, 6]),
    ],
    goods: &[
        (CHIPS, "chip_g2", 2_048),
        (COPPER, "copper_plate", 512),
        (WIRE, "wire", 1_024),
        (SAND, "sand", 512),
    ],
    fluids: &[(TIN, "molten_tin", 40_000), (NAPHTHA, "naphtha", 40_000)],
    product: (PARTS, "ic_g2"),
    warm_ms: 180_000,
    views:
        "inside 614 3 106.5 90 -4 11\nline 640 3 107.5 -60 -4 11\noutside 652 9 122 -40 -14 15.5\n",
};
