//! 炼化厂房样板：波形钢墙，从西到东依次是常压塔、减压塔、裂解炉、重整反应器、聚合釜，末端一座火炬。
//! 西边供原油和催化剂，东边收塑料板与塑料粉，轻油、燃料油、沥青各进一只罐。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：原油罐、催化剂抽屉柜。
const CRUDE: Cell = [-4, 1, 3];
const CATALYST: Cell = [-4, 1, 7];
/// 收塑料板与塑料粉的双格柜，三只产品罐。
const PLASTIC: Cell = [23, 1, 4];
const LIGHT: Cell = [23, 1, 7];
const FUEL: Cell = [23, 1, 9];
const BITUMEN: Cell = [23, 1, 11];

/// 炼化厂房，在电池厂房东边。
pub const SAMPLE: Sample = Sample {
    id: "refinery-hall",
    name: "炼化厂房",
    title: "炼化厂房，原油进，轻油、燃料油、沥青和塑料出，多余的轻气上火炬",
    origin: BlockPos::new(600, 64, 130),
    print: "refinery_hall",
    parts: &[
        (CRUDE, "mass_tank_t0"),
        ([-3, 1, 3], "fluid_pipe_t0"),
        ([-2, 1, 3], "fluid_pipe_t0"),
        ([-1, 1, 3], "fluid_pipe_t0"),
        (CATALYST, "drawer_1"),
        ([-3, 1, 7], "pipe_t0"),
        ([-2, 1, 7], "pipe_t0"),
        ([-1, 1, 7], "pipe_t0"),
        ([21, 1, 4], "pipe_t0"),
        ([22, 1, 4], "pipe_t0"),
        (PLASTIC, "drawer_2"),
        ([21, 1, 7], "fluid_pipe_t0"),
        ([22, 1, 7], "fluid_pipe_t0"),
        (LIGHT, "mass_tank_t0"),
        ([21, 1, 9], "fluid_pipe_t0"),
        ([22, 1, 9], "fluid_pipe_t0"),
        (FUEL, "mass_tank_t0"),
        ([21, 1, 11], "fluid_pipe_t0"),
        ([22, 1, 11], "fluid_pipe_t0"),
        (BITUMEN, "mass_tank_t0"),
        ([21, 1, 2], "cable_t5"),
        ([22, 1, 2], "cable_t5"),
        ([23, 1, 2], "creative_source"),
        ([-1, 1, 10], "cable_t5"),
        ([-2, 1, 10], "cable_t5"),
        ([-3, 1, 10], "creative_source"),
    ],
    yard: &[],
    arrows: &[
        ([-3, 1, 3], [-2, 1, 3]),
        ([-3, 1, 7], [-2, 1, 7]),
        ([21, 1, 4], [22, 1, 4]),
    ],
    goods: &[(CATALYST, "catalyst", 256)],
    fluids: &[(CRUDE, "crude_oil", 160_000)],
    product: (PLASTIC, "plate_plastic"),
    warm_ms: 120_000,
    views: "inside 604 4 141 62 -8 11\noutside 610 7 160 0 -10 17\ncorner 590 9 152 48 -20 10\n",
};
