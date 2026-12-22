//! 炼化厂房样板：波形钢墙，从西到东依次是常压塔、减压塔、裂解炉、重整反应器、聚合釜，末端一座火炬。
//! 西边供原油和催化剂，东边收塑料板与塑料粉，轻油、燃料油、沥青各进一只罐。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：原油罐、催化剂抽屉柜。
const CRUDE: Cell = [-4, 1, 4];
const CATALYST: Cell = [-4, 1, 8];
/// 收塑料板与塑料粉的双格柜，三只产品罐。
const PLASTIC: Cell = [64, 1, 3];
const LIGHT: Cell = [64, 1, 6];
const FUEL: Cell = [64, 1, 9];
const BITUMEN: Cell = [64, 1, 12];

/// 炼化厂房，在重工厂房东边。
pub const SAMPLE: Sample = Sample {
    id: "refinery-hall",
    name: "炼化厂房",
    title: "炼化厂房，原油进，轻油、燃料油、沥青和塑料出，多余的轻气上火炬",
    origin: BlockPos::new(660, 64, 170),
    print: "refinery_hall",
    parts: &[
        (CRUDE, "mass_tank_t0"),
        ([-3, 1, 4], "fluid_pipe_t0"),
        ([-2, 1, 4], "fluid_pipe_t0"),
        ([-1, 1, 4], "fluid_pipe_t0"),
        (CATALYST, "drawer_1"),
        ([-3, 1, 8], "pipe_t0"),
        ([-2, 1, 8], "pipe_t0"),
        ([-1, 1, 8], "pipe_t0"),
        ([61, 1, 3], "pipe_t0"),
        ([62, 1, 3], "pipe_t0"),
        ([63, 1, 3], "pipe_t0"),
        (PLASTIC, "drawer_2"),
        ([61, 1, 6], "fluid_pipe_t0"),
        ([62, 1, 6], "fluid_pipe_t0"),
        ([63, 1, 6], "fluid_pipe_t0"),
        (LIGHT, "mass_tank_t0"),
        ([61, 1, 9], "fluid_pipe_t0"),
        ([62, 1, 9], "fluid_pipe_t0"),
        ([63, 1, 9], "fluid_pipe_t0"),
        (FUEL, "mass_tank_t0"),
        ([61, 1, 12], "fluid_pipe_t0"),
        ([62, 1, 12], "fluid_pipe_t0"),
        ([63, 1, 12], "fluid_pipe_t0"),
        (BITUMEN, "mass_tank_t0"),
        ([61, 1, 16], "cable_t5"),
        ([62, 1, 16], "cable_t5"),
        ([63, 1, 16], "creative_source"),
        ([-1, 1, 18], "cable_t5"),
        ([-2, 1, 18], "cable_t5"),
        ([-3, 1, 18], "creative_source"),
    ],
    yard: &[
        ([3, 14, 11], [57, 14, 11], "vault_lamp_lit"),
        ([3, 8, 22], [57, 8, 22], "vault_lamp_lit"),
        ([3, 8, 1], [57, 8, 1], "vault_lamp_lit"),
    ],
    parked: &[],
    arrows: &[
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 8], [-2, 1, 8]),
        ([61, 1, 3], [62, 1, 3]),
    ],
    goods: &[(CATALYST, "catalyst", 256)],
    fluids: &[(CRUDE, "crude_oil", 160_000)],
    product: (PLASTIC, "plate_plastic"),
    warm_ms: 120_000,
    views:
        "inside 663 6 180.5 75 -12 11\noutside 690 12 218 0 -10 17\ncorner 650 16 212 48 -18 10\n",
};
