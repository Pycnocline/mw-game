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
const TERMINAL: Cell = [2, 1, 1];

/// 芯片厂房。z 避开抽水机分区（z=0）。
pub const SAMPLE: Sample = Sample {
    id: "chip-hall",
    name: "芯片厂房",
    title: "真实大小的芯片厂房，沙从西边进，绕一圈变成裸片出来",
    origin: BlockPos::new(470, 64, 100),
    last: [64, 13, 26],
    shell,
    parts: &[
        ([5, 1, 8], "crystal_puller_t5:south"),
        ([11, 1, 8], "crystal_puller_t5:south"),
        ([17, 1, 8], "wafer_saw_t5:south"),
        ([26, 1, 8], "wafer_cleaner_t5:south"),
        ([38, 1, 8], "wafer_implanter_t5:south"),
        ([50, 1, 8], "wafer_implanter_t5:south"),
        ([58, 1, 16], "film_coater_t5"),
        ([51, 1, 16], "film_coater_t5"),
        ([43, 1, 16], "wafer_stepper_t5"),
        ([34, 1, 16], "wafer_stepper_t5"),
        ([25, 1, 16], "wafer_stepper_t5"),
        ([16, 1, 16], "wafer_etcher_t5"),
        ([7, 1, 16], "wafer_etcher_t5"),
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
        ([64, 1, 12], "port_item_out"),
        ([65, 1, 12], "pipe_t0"),
        ([66, 1, 12], "pipe_t0"),
        (CHIPS, "drawer_1"),
        ([64, 1, 2], "port_energy_t5"),
        ([65, 1, 2], "cable_t5"),
        ([66, 1, 2], "cable_t5"),
        ([67, 1, 2], "creative_source"),
        ([64, 1, 4], "port_energy_t5"),
        ([65, 1, 4], "cable_t5"),
        ([66, 1, 4], "cable_t5"),
        ([67, 1, 4], "creative_source"),
        ([64, 1, 6], "port_energy_t5"),
        ([65, 1, 6], "cable_t5"),
        ([66, 1, 6], "cable_t5"),
        ([67, 1, 6], "creative_source"),
        ([64, 1, 8], "port_energy_t5"),
        ([65, 1, 8], "cable_t5"),
        ([66, 1, 8], "cable_t5"),
        ([67, 1, 8], "creative_source"),
        (TERMINAL, "plant_terminal_wafer"),
    ],
    yard: &[],
    arrows: &[([-3, 1, 2], [-2, 1, 2]), ([65, 1, 12], [66, 1, 12])],
    goods: &[(SAND, "sand", 2_048)],
    fluids: &[
        (HYDROGEN, "hydrogen", 80_000),
        (WATER, "distilled_water", 80_000),
        (OXYGEN, "oxygen", 80_000),
    ],
    product: (CHIPS, "chip_g2"),
    terminal: TERMINAL,
    warm_ms: 300_000,
    views: "inside 472 4.6 112.5 90 -5 11\npullers 479 2.6 115 0 14 11\nlitho 505 3 108.5 180 -2 11\nline 533 4.6 112.5 -90 -5 11\noutside 548 16 137 -58 -12 15.5\n",
};

/// 南北两面各开两条带形窗，屋顶三条采光带，其间满铺过滤单元，南沿一排排风扇。
fn shell([x, y, z]: Cell) -> &'static str {
    let pillar = x % 8 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (13, 24) if x % 6 == 2 => "plant_exhaust",
        (13, 5 | 7 | 10 | 14 | 17 | 19) if x % 4 == 2 => "plant_filter_t3",
        (13, 3 | 12 | 22) if !pillar => "plant_glass",
        (13, _) => "plant_roof",
        (_, 0 | 26) if pillar => "plant_column",
        (3..=5 | 9..=10, 0 | 26) => "plant_glass",
        _ => "plant_wall",
    }
}
