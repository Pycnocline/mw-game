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
const TERMINAL: Cell = [2, 1, 1];

/// 炼化厂房，在炼钢厂房东边、封装厂房南边。
pub const SAMPLE: Sample = Sample {
    id: "refinery-hall",
    name: "炼化厂房",
    title: "炼化厂房，原油进，轻油、燃料油、沥青和塑料出，多余的轻气上火炬",
    origin: BlockPos::new(560, 64, 130),
    last: [20, 8, 12],
    shell,
    parts: &[
        ([4, 1, 3], "refinery_atmos_tower_t4"),
        ([4, 1, 5], "refinery_atmos_tower_t4"),
        ([4, 1, 7], "refinery_atmos_tower_t4"),
        ([4, 1, 9], "refinery_atmos_tower_t4"),
        ([7, 1, 4], "refinery_vacuum_tower_t4"),
        ([7, 1, 8], "refinery_vacuum_tower_t4"),
        ([10, 1, 4], "refinery_cracker_t4"),
        ([10, 1, 8], "refinery_cracker_t4"),
        ([13, 1, 4], "refinery_reformer_t4"),
        ([13, 1, 8], "refinery_reformer_t4"),
        ([16, 1, 4], "refinery_polymerizer_t4"),
        ([16, 1, 8], "refinery_polymerizer_t4"),
        ([18, 1, 6], "refinery_flare_t4"),
        (CRUDE, "mass_tank_t0"),
        ([-3, 1, 3], "fluid_pipe_t0"),
        ([-2, 1, 3], "fluid_pipe_t0"),
        ([-1, 1, 3], "fluid_pipe_t0"),
        ([0, 1, 3], "port_fluid_in_t4"),
        (CATALYST, "drawer_1"),
        ([-3, 1, 7], "pipe_t0"),
        ([-2, 1, 7], "pipe_t0"),
        ([-1, 1, 7], "pipe_t0"),
        ([0, 1, 7], "port_item_in"),
        ([20, 1, 4], "port_item_out"),
        ([21, 1, 4], "pipe_t0"),
        ([22, 1, 4], "pipe_t0"),
        (PLASTIC, "drawer_2"),
        ([20, 1, 7], "port_fluid_out_t2"),
        ([21, 1, 7], "fluid_pipe_t0"),
        ([22, 1, 7], "fluid_pipe_t0"),
        (LIGHT, "mass_tank_t0"),
        ([20, 1, 9], "port_fluid_out_t2"),
        ([21, 1, 9], "fluid_pipe_t0"),
        ([22, 1, 9], "fluid_pipe_t0"),
        (FUEL, "mass_tank_t0"),
        ([20, 1, 11], "port_fluid_out_t2"),
        ([21, 1, 11], "fluid_pipe_t0"),
        ([22, 1, 11], "fluid_pipe_t0"),
        (BITUMEN, "mass_tank_t0"),
        ([20, 1, 2], "port_energy_t5"),
        ([21, 1, 2], "cable_t5"),
        ([22, 1, 2], "cable_t5"),
        ([23, 1, 2], "creative_source"),
        // 满载用电比一路能送的多，西南角再接一路。
        ([0, 1, 10], "port_energy_t5"),
        ([-1, 1, 10], "cable_t5"),
        ([-2, 1, 10], "cable_t5"),
        ([-3, 1, 10], "creative_source"),
        (TERMINAL, "plant_terminal_refinery"),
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
    terminal: TERMINAL,
    warm_ms: 120_000,
    views: "inside 564 4 141 62 -8 11\noutside 570 7 160 0 -10 17\ncorner 550 9 152 48 -20 10\n",
};

/// 灰色波形钢墙配钢柱和桁架，南面一条玻璃带，屋顶上两排防爆排风扇。
fn shell([x, y, z]: Cell) -> &'static str {
    let pillar = x % 5 == 0;
    match (y, z) {
        (0, _) => "concrete",
        (8, 3 | 9) if x % 3 == 2 => "plant_exhaust",
        (8, _) => "plant_roof",
        (_, 0 | 12) if pillar => "plant_column",
        (2..=4, 12) => "plant_glass",
        (7, _) => "plant_truss",
        _ => "plant_wall",
    }
}
