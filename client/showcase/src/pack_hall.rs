//! 封装厂房样板：紧挨着芯片厂房的长条厂房，一条直线从冲框机排到切筋测试机，做二代成品芯片。
//! 西边供裸片、铜板、铜线和沙，两只罐供液态锡和石脑油，东边收成品芯片。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料：裸片、铜板、铜线、沙各一只柜；液态锡罐、石脑油罐。
const CHIPS: Cell = [-4, 1, 1];
const COPPER: Cell = [-4, 1, 3];
const WIRE: Cell = [-4, 1, 5];
const SAND: Cell = [-4, 1, 7];
const TIN: Cell = [4, 1, 12];
const NAPHTHA: Cell = [12, 1, 12];
const PARTS: Cell = [25, 1, 5];
const TERMINAL: Cell = [2, 1, 1];

/// 封装厂房，在芯片厂房东边。
pub const SAMPLE: Sample = Sample {
    id: "pack-hall",
    name: "封装厂房",
    title: "长条的封装厂房，裸片焊上引线框、打线、塑封、测试，变成成品芯片",
    origin: BlockPos::new(510, 64, 100),
    last: [22, 6, 8],
    shell,
    parts: &[
        ([3, 1, 3], "frame_stamper_t5"),
        ([6, 1, 3], "die_bonder_t5"),
        ([8, 1, 3], "die_bonder_t5"),
        ([11, 1, 3], "wire_bonder_t5"),
        ([12, 1, 3], "wire_bonder_t5"),
        ([13, 1, 3], "wire_bonder_t5"),
        ([16, 1, 3], "mold_press_t5"),
        ([19, 1, 3], "trim_tester_t5"),
        (CHIPS, "drawer_1"),
        ([-3, 1, 1], "pipe_t0"),
        ([-2, 1, 1], "pipe_t0"),
        ([-1, 1, 1], "pipe_t0"),
        ([0, 1, 1], "port_item_in"),
        (COPPER, "drawer_1"),
        ([-3, 1, 3], "pipe_t0"),
        ([-2, 1, 3], "pipe_t0"),
        ([-1, 1, 3], "pipe_t0"),
        ([0, 1, 3], "port_item_in"),
        (WIRE, "drawer_1"),
        ([-3, 1, 5], "pipe_t0"),
        ([-2, 1, 5], "pipe_t0"),
        ([-1, 1, 5], "pipe_t0"),
        ([0, 1, 5], "port_item_in"),
        (SAND, "drawer_1"),
        ([-3, 1, 7], "pipe_t0"),
        ([-2, 1, 7], "pipe_t0"),
        ([-1, 1, 7], "pipe_t0"),
        ([0, 1, 7], "port_item_in"),
        (TIN, "tank_t2"),
        ([4, 1, 11], "fluid_pipe_t0"),
        ([4, 1, 10], "fluid_pipe_t0"),
        ([4, 1, 9], "fluid_pipe_t0"),
        ([4, 1, 8], "port_fluid_in_t1"),
        (NAPHTHA, "tank_t2"),
        ([12, 1, 11], "fluid_pipe_t0"),
        ([12, 1, 10], "fluid_pipe_t0"),
        ([12, 1, 9], "fluid_pipe_t0"),
        ([12, 1, 8], "port_fluid_in_t1"),
        ([22, 1, 5], "port_item_out"),
        ([23, 1, 5], "pipe_t0"),
        ([24, 1, 5], "pipe_t0"),
        (PARTS, "drawer_1"),
        ([22, 1, 3], "port_energy_t5"),
        ([23, 1, 3], "cable_t5"),
        ([24, 1, 3], "cable_t5"),
        ([25, 1, 3], "creative_source"),
        (TERMINAL, "plant_terminal_pack"),
    ],
    arrows: &[
        ([-3, 1, 1], [-2, 1, 1]),
        ([-3, 1, 3], [-2, 1, 3]),
        ([-3, 1, 5], [-2, 1, 5]),
        ([-3, 1, 7], [-2, 1, 7]),
        ([23, 1, 5], [24, 1, 5]),
    ],
    goods: &[
        (CHIPS, "chip_g2", 2_048),
        (COPPER, "copper_plate", 512),
        (WIRE, "wire", 1_024),
        (SAND, "sand", 512),
    ],
    fluids: &[(TIN, "molten_tin", 40_000), (NAPHTHA, "naphtha", 40_000)],
    product: (PARTS, "ic_g2"),
    terminal: TERMINAL,
    warm_ms: 90_000,
    views: "inside 511.5 4 106.5 72 -8 11\noutside 521 6 121 0 -10 15.5\n",
};

/// 白墙配带形窗，南面整条玻璃，屋顶嵌一排过滤单元。
fn shell([x, y, z]: Cell) -> &'static str {
    let pillar = x == 0 || x == 22 || x % 6 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (6, 4) if x % 3 == 1 => "plant_filter_t3",
        (6, _) => "plant_roof",
        (_, 0 | 8) if pillar => "plant_column",
        (2..=4, 8) => "plant_glass",
        (3, 0) => "plant_window_band",
        _ => "plant_wall",
    }
}
