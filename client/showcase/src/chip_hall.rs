//! 芯片厂房样板：设备都是真实大小，人在中间的过道里走。北排从西到东是单晶炉、线切割机、清洗台、注入机，
//! 南排从东到西是扩散炉、光刻机、刻蚀机组，料走一圈就从沙变成裸片。
//! 西边供沙、氢气、蒸馏水和氧气，东边收裸片。用电超过一座创造电源，所以接四路电。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：沙的抽屉柜，三只罐。
const SAND: Cell = [-4, 1, 2];
const HYDROGEN: Cell = [-4, 1, 4];
const WATER: Cell = [-4, 1, 6];
const OXYGEN: Cell = [-4, 1, 8];
const CHIPS: Cell = [67, 1, 12];

/// 芯片厂房。
pub const SAMPLE: Sample = Sample {
    id: "chip-hall",
    name: "芯片厂房",
    title: "真实大小的芯片厂房，沙从西边进，绕一圈变成裸片出来",
    origin: BlockPos::new(470, 64, 100),
    print: "chip_hall",
    parts: &[
        (SAND, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (HYDROGEN, "tank_t2"),
        ([-3, 1, 4], "fluid_pipe_t0"),
        ([-2, 1, 4], "fluid_pipe_t0"),
        ([-1, 1, 4], "fluid_pipe_t0"),
        (WATER, "tank_t2"),
        ([-3, 1, 6], "fluid_pipe_t0"),
        ([-2, 1, 6], "fluid_pipe_t0"),
        ([-1, 1, 6], "fluid_pipe_t0"),
        (OXYGEN, "tank_t2"),
        ([-3, 1, 8], "fluid_pipe_t0"),
        ([-2, 1, 8], "fluid_pipe_t0"),
        ([-1, 1, 8], "fluid_pipe_t0"),
        ([65, 1, 12], "pipe_t0"),
        ([66, 1, 12], "pipe_t0"),
        (CHIPS, "drawer_1"),
        ([65, 1, 2], "cable_t5"),
        ([66, 1, 2], "cable_t5"),
        ([67, 1, 2], "creative_source"),
        ([65, 1, 4], "cable_t5"),
        ([66, 1, 4], "cable_t5"),
        ([67, 1, 4], "creative_source"),
        ([65, 1, 6], "cable_t5"),
        ([66, 1, 6], "cable_t5"),
        ([67, 1, 6], "creative_source"),
        ([65, 1, 8], "cable_t5"),
        ([66, 1, 8], "cable_t5"),
        ([67, 1, 8], "creative_source"),
    ],
    yard: crate::chip_yard::YARD,
    parked: &[],
    arrows: &[([-3, 1, 2], [-2, 1, 2]), ([65, 1, 12], [66, 1, 12])],
    goods: &[(SAND, "sand", 2_048)],
    fluids: &[
        (HYDROGEN, "hydrogen", 80_000),
        (WATER, "distilled_water", 80_000),
        (OXYGEN, "oxygen", 80_000),
    ],
    product: (CHIPS, "chip_g2"),
    warm_ms: 300_000,
    views: "inside 472 4.6 112.5 90 -5 11\npullers 479 2.6 115 0 14 11\nlitho 505 3 108.5 180 -2 11\nline 533 4.6 112.5 -90 -5 11\noutside 548 16 137 -58 -12 15.5\nyard 549 22 76 -128 -14 15.5\n",
};
