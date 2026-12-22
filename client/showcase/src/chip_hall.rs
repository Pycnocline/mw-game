//! 芯片厂房样板：玻璃幕墙的小厂房，北排是单晶炉、切片机、清洗台、掺杂机，南排是镀膜机、光刻机、刻蚀机，
//! 排成一圈，料走一圈就从沙变成裸片。西边供沙、氢气、蒸馏水和氧气，东边收裸片。
//! 满载用电超过一座创造电源，所以接两路电。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：沙的抽屉柜，三只罐。
const SAND: Cell = [-4, 1, 2];
const HYDROGEN: Cell = [-4, 1, 4];
const WATER: Cell = [-4, 1, 6];
const OXYGEN: Cell = [-4, 1, 8];
const CHIPS: Cell = [25, 1, 7];
const TERMINAL: Cell = [2, 1, 1];

/// 芯片厂房。z 避开抽水机分区（z=0）。
pub const SAMPLE: Sample = Sample {
    id: "chip-hall",
    name: "芯片厂房",
    title: "玻璃幕墙的芯片厂房，沙从西边进，绕一圈变成裸片出来",
    origin: BlockPos::new(470, 64, 100),
    last: [22, 6, 10],
    shell,
    parts: &[
        ([4, 1, 3], "crystal_puller_t5"),
        ([6, 1, 3], "crystal_puller_t5"),
        ([9, 1, 3], "wafer_saw_t5"),
        ([12, 1, 3], "wafer_cleaner_t5"),
        ([15, 1, 3], "wafer_implanter_t5"),
        ([17, 1, 3], "wafer_implanter_t5"),
        ([17, 1, 7], "film_coater_t5"),
        ([14, 1, 7], "film_coater_t5"),
        ([11, 1, 7], "wafer_stepper_t5"),
        ([9, 1, 7], "wafer_stepper_t5"),
        ([7, 1, 7], "wafer_stepper_t5"),
        ([4, 1, 7], "wafer_etcher_t5"),
        ([2, 1, 7], "wafer_etcher_t5"),
        (SAND, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        ([0, 1, 2], "port_item_in"),
        (HYDROGEN, "tank_t2"),
        ([-3, 1, 4], "fluid_pipe_t0"),
        ([-2, 1, 4], "fluid_pipe_t0"),
        ([-1, 1, 4], "fluid_pipe_t0"),
        ([0, 1, 4], "port_fluid_in_t1"),
        (WATER, "tank_t2"),
        ([-3, 1, 6], "fluid_pipe_t0"),
        ([-2, 1, 6], "fluid_pipe_t0"),
        ([-1, 1, 6], "fluid_pipe_t0"),
        ([0, 1, 6], "port_fluid_in_t1"),
        (OXYGEN, "tank_t2"),
        ([-3, 1, 8], "fluid_pipe_t0"),
        ([-2, 1, 8], "fluid_pipe_t0"),
        ([-1, 1, 8], "fluid_pipe_t0"),
        ([0, 1, 8], "port_fluid_in_t1"),
        ([22, 1, 7], "port_item_out"),
        ([23, 1, 7], "pipe_t0"),
        ([24, 1, 7], "pipe_t0"),
        (CHIPS, "drawer_1"),
        ([22, 1, 3], "port_energy_t5"),
        ([23, 1, 3], "cable_t5"),
        ([24, 1, 3], "cable_t5"),
        ([25, 1, 3], "creative_source"),
        ([22, 1, 5], "port_energy_t5"),
        ([23, 1, 5], "cable_t5"),
        ([24, 1, 5], "cable_t5"),
        ([25, 1, 5], "creative_source"),
        (TERMINAL, "plant_terminal_wafer"),
    ],
    arrows: &[([-3, 1, 2], [-2, 1, 2]), ([23, 1, 7], [24, 1, 7])],
    goods: &[(SAND, "sand", 2_048)],
    fluids: &[
        (HYDROGEN, "hydrogen", 80_000),
        (WATER, "distilled_water", 80_000),
        (OXYGEN, "oxygen", 80_000),
    ],
    product: (CHIPS, "chip_g2"),
    terminal: TERMINAL,
    warm_ms: 150_000,
    // 厂内斜看、厂外隔着玻璃看、从西南角看供料管道。
    views: "inside 471.5 4 109 68 -8 11\noutside 481 5 122 0 -8 15.5\ncorner 462 8 117 48 -20 10\n",
};

/// 南面和半个屋顶是玻璃，转角立柱，屋顶上嵌两排过滤单元，东头三台排风扇。
fn shell([x, y, z]: Cell) -> &'static str {
    let pillar = x == 0 || x == 22 || x % 6 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (6, 3 | 5 | 7) if x == 20 => "plant_exhaust",
        (6, 3 | 7) if x % 3 == 1 => "plant_filter_t3",
        (6, 4..=6) if !pillar => "plant_glass",
        (6, _) => "plant_roof",
        (_, 0 | 10) if pillar => "plant_column",
        (_, 10) => "plant_glass",
        _ => "plant_wall",
    }
}
