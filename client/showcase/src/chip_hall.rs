//! 芯片厂房样板：一座玻璃幕墙的小厂房，四台切片机、四台光刻机。西边的抽屉柜和水罐经管道供硅棒、蒸馏水，
//! 芯片经管道进东边的抽屉柜，搬运车贴着顶棚来回送货。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供硅棒的抽屉柜、供蒸馏水的水罐、收芯片的抽屉柜。
const RODS: Cell = [-4, 1, 3];
const WATER: Cell = [-4, 1, 7];
const CHIPS: Cell = [21, 1, 7];
const TERMINAL: Cell = [2, 1, 1];

/// 芯片厂房。z 避开抽水机分区（z=0）。
pub const SAMPLE: Sample = Sample {
    id: "chip-hall",
    name: "芯片厂房",
    title: "玻璃幕墙的芯片厂房，搬运车在顶棚下送硅棒和芯片",
    origin: BlockPos::new(470, 64, 100),
    last: [18, 6, 10],
    shell,
    parts: &[
        ([4, 1, 3], "wafer_saw_t5"),
        ([7, 1, 3], "wafer_saw_t5"),
        ([10, 1, 3], "wafer_saw_t5"),
        ([13, 1, 3], "wafer_saw_t5"),
        ([4, 1, 7], "wafer_stepper_t5"),
        ([7, 1, 7], "wafer_stepper_t5"),
        ([10, 1, 7], "wafer_stepper_t5"),
        ([13, 1, 7], "wafer_stepper_t5"),
        (RODS, "drawer_1"),
        ([-3, 1, 3], "pipe_t0"),
        ([-2, 1, 3], "pipe_t0"),
        ([-1, 1, 3], "pipe_t0"),
        ([0, 1, 3], "port_item_in"),
        (WATER, "tank_t2"),
        ([-3, 1, 7], "fluid_pipe_t0"),
        ([-2, 1, 7], "fluid_pipe_t0"),
        ([-1, 1, 7], "fluid_pipe_t0"),
        ([0, 1, 7], "port_fluid_in_t1"),
        ([18, 1, 7], "port_item_out"),
        ([19, 1, 7], "pipe_t0"),
        ([20, 1, 7], "pipe_t0"),
        (CHIPS, "drawer_1"),
        ([18, 1, 3], "port_energy_t5"),
        ([19, 1, 3], "cable_t5"),
        ([20, 1, 3], "cable_t5"),
        ([21, 1, 3], "creative_source"),
        (TERMINAL, "plant_terminal_wafer"),
    ],
    arrows: &[([-3, 1, 3], [-2, 1, 3]), ([19, 1, 7], [20, 1, 7])],
    goods: &[(RODS, "rod_silicon", 2_048)],
    fluids: &[(WATER, "distilled_water", 96_000)],
    product: (CHIPS, "chip_g2"),
    terminal: TERMINAL,
    warm_ms: 60_000,
    // 厂内斜看、厂外隔着玻璃看、从西南角看供料管道。
    views: "inside 473 4 109 62 -8 11\noutside 479 5 121 0 -8 15.5\ncorner 462 8 117 48 -20 10\n",
};

/// 南面和半个屋顶是玻璃，转角立柱，屋顶上嵌一排过滤单元。
fn shell([x, y, z]: Cell) -> &'static str {
    let pillar = x % 6 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (6, 3 | 7) if x % 3 == 1 => "plant_filter_t3",
        (6, 4..=6) if !pillar => "plant_glass",
        (6, _) => "plant_roof",
        (_, 0 | 10) if pillar => "plant_column",
        (_, 10) => "plant_glass",
        _ => "plant_wall",
    }
}
