//! 封装厂房样板：设备都是真实大小，南北两条一样的线隔着过道对望，从西头的冲框机排到东头的切筋测试机，
//! 做二代成品芯片。
//! 西边供裸片、铜板、铜线和沙，两只罐供液态锡和石脑油，东边收成品芯片。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：裸片、铜板、铜线、沙各一只柜；液态锡罐、石脑油罐。
const CHIPS: Cell = [-4, 1, 1];
const COPPER: Cell = [-4, 1, 3];
const WIRE: Cell = [-4, 1, 5];
const SAND: Cell = [-4, 1, 7];
const TIN: Cell = [6, 1, 21];
const NAPHTHA: Cell = [14, 1, 21];
const PARTS: Cell = [53, 1, 9];

/// 封装厂房，在芯片厂房东边。
pub const SAMPLE: Sample = Sample {
    id: "pack-hall",
    name: "封装厂房",
    title: "真实大小的封装厂房，裸片焊上引线框、打线、塑封、测试，变成成品芯片",
    origin: BlockPos::new(550, 64, 100),
    print: "pack_hall",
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
        ([6, 1, 20], "fluid_pipe_t0"),
        ([6, 1, 19], "fluid_pipe_t0"),
        ([6, 1, 18], "fluid_pipe_t0"),
        (NAPHTHA, "tank_t2"),
        ([14, 1, 20], "fluid_pipe_t0"),
        ([14, 1, 19], "fluid_pipe_t0"),
        ([14, 1, 18], "fluid_pipe_t0"),
        ([51, 1, 9], "pipe_t0"),
        ([52, 1, 9], "pipe_t0"),
        (PARTS, "drawer_1"),
        ([51, 1, 3], "cable_t5"),
        ([52, 1, 3], "cable_t5"),
        ([53, 1, 3], "creative_source"),
        ([51, 1, 5], "cable_t5"),
        ([52, 1, 5], "cable_t5"),
        ([53, 1, 5], "creative_source"),
    ],
    yard: crate::pack_yard::YARD,
    parked: &[],
    arrows: &[
        ([-3, 1, 1], [-2, 1, 1]),
        ([-3, 1, 3], [-2, 1, 3]),
        ([-3, 1, 5], [-2, 1, 5]),
        ([-3, 1, 7], [-2, 1, 7]),
        ([51, 1, 9], [52, 1, 9]),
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
    views: "inside 552 4 109.5 90 -5 11\nbonders 573 3 111.5 -25 -4 11\npress 588 3 110.5 20 -2 11\noutside 610 12 134 -45 -12 15.5\nyard 611 14 82 -138 -14 15.5\n",
};
