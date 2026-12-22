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
const TERMINAL: Cell = [2, 1, 1];

/// 封装厂房，在芯片厂房东边。
pub const SAMPLE: Sample = Sample {
    id: "pack-hall",
    name: "封装厂房",
    title: "真实大小的封装厂房，裸片焊上引线框、打线、塑封、测试，变成成品芯片",
    origin: BlockPos::new(550, 64, 100),
    last: [50, 9, 17],
    shell,
    parts: &[
        ([5, 1, 6], "frame_stamper_t5:south"),
        ([11, 1, 6], "die_bonder_t5:south"),
        ([16, 1, 6], "die_bonder_t5:south"),
        ([21, 1, 6], "wire_bonder_t5:south"),
        ([26, 1, 6], "wire_bonder_t5:south"),
        ([31, 1, 6], "wire_bonder_t5:south"),
        ([37, 1, 6], "mold_press_t5:south"),
        ([43, 1, 6], "trim_tester_t5:south"),
        ([6, 1, 12], "frame_stamper_t5"),
        ([12, 1, 12], "die_bonder_t5"),
        ([17, 1, 12], "die_bonder_t5"),
        ([22, 1, 12], "wire_bonder_t5"),
        ([27, 1, 12], "wire_bonder_t5"),
        ([32, 1, 12], "wire_bonder_t5"),
        ([37, 1, 12], "mold_press_t5"),
        ([44, 1, 12], "trim_tester_t5"),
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
        ([6, 1, 20], "fluid_pipe_t0"),
        ([6, 1, 19], "fluid_pipe_t0"),
        ([6, 1, 18], "fluid_pipe_t0"),
        ([6, 1, 17], "port_fluid_in_t1"),
        (NAPHTHA, "tank_t2"),
        ([14, 1, 20], "fluid_pipe_t0"),
        ([14, 1, 19], "fluid_pipe_t0"),
        ([14, 1, 18], "fluid_pipe_t0"),
        ([14, 1, 17], "port_fluid_in_t1"),
        ([50, 1, 9], "port_item_out"),
        ([51, 1, 9], "pipe_t0"),
        ([52, 1, 9], "pipe_t0"),
        (PARTS, "drawer_1"),
        ([50, 1, 3], "port_energy_t5"),
        ([51, 1, 3], "cable_t5"),
        ([52, 1, 3], "cable_t5"),
        ([53, 1, 3], "creative_source"),
        ([50, 1, 5], "port_energy_t5"),
        ([51, 1, 5], "cable_t5"),
        ([52, 1, 5], "cable_t5"),
        ([53, 1, 5], "creative_source"),
        (TERMINAL, "plant_terminal_pack"),
    ],
    yard: &[],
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
    terminal: TERMINAL,
    warm_ms: 180_000,
    views: "inside 552 4 109.5 90 -5 11\nbonders 573 3 111.5 -25 -4 11\npress 588 3 110.5 20 -2 11\noutside 610 12 134 -45 -12 15.5\n",
};

/// 白墙配带形窗，南面两条玻璃，屋顶一条采光带，两边各一排过滤单元。
fn shell([x, y, z]: Cell) -> &'static str {
    let pillar = x % 8 == 0 || x == 50;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (9, 4 | 6 | 12 | 14) if x % 4 == 2 => "plant_filter_t3",
        (9, 8 | 9) if !pillar => "plant_glass",
        (9, _) => "plant_roof",
        (_, 0 | 17) if pillar => "plant_column",
        (3..=5, 17) => "plant_glass",
        (4..=5, 0) => "plant_window_band",
        _ => "plant_wall",
    }
}
