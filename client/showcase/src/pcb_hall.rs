//! 电路板厂房样板：三排连续产线。西边供铜箔、铜板、树脂板和树脂粉、铜线、成品芯片和钛板，南边两只罐供
//! 硫液和液态锡，东边收控制板和主板。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const FOIL: Cell = [-4, 1, 2];
const PLATE: Cell = [-4, 1, 4];
const RESIN: Cell = [-4, 1, 6];
const POWDER: Cell = [-4, 1, 8];
const WIRE: Cell = [-4, 1, 10];
const CHIPS: Cell = [-4, 1, 16];
const FRAMES: Cell = [-4, 1, 18];
/// 硫液罐与液态锡罐。
const ACID: Cell = [8, 1, 28];
const TIN: Cell = [14, 1, 28];
/// 东墙外收控制板的四格柜。
const BOARDS: Cell = [41, 1, 19];

/// 电路板厂房。
pub const SAMPLE: Sample = Sample {
    id: "pcb-hall",
    name: "电路板厂房",
    title: "电路板厂房，铜箔和树脂板进，控制板和主板出",
    origin: BlockPos::new(900, 64, 200),
    print: "pcb_hall",
    parts: &[
        (FOIL, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (PLATE, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (RESIN, "drawer_1"),
        ([-3, 1, 6], "pipe_t0"),
        ([-2, 1, 6], "pipe_t0"),
        ([-1, 1, 6], "pipe_t0"),
        (POWDER, "drawer_1"),
        ([-3, 1, 8], "pipe_t0"),
        ([-2, 1, 8], "pipe_t0"),
        ([-1, 1, 8], "pipe_t0"),
        (WIRE, "drawer_1"),
        ([-3, 1, 10], "pipe_t0"),
        ([-2, 1, 10], "pipe_t0"),
        ([-1, 1, 10], "pipe_t0"),
        (CHIPS, "drawer_1"),
        ([-3, 1, 16], "pipe_t0"),
        ([-2, 1, 16], "pipe_t0"),
        ([-1, 1, 16], "pipe_t0"),
        (FRAMES, "drawer_1"),
        ([-3, 1, 18], "pipe_t0"),
        ([-2, 1, 18], "pipe_t0"),
        ([-1, 1, 18], "pipe_t0"),
        (ACID, "tank_t2"),
        ([8, 1, 27], "fluid_pipe_t0"),
        ([8, 1, 26], "fluid_pipe_t0"),
        ([8, 1, 25], "fluid_pipe_t0"),
        (TIN, "tank_t2"),
        ([14, 1, 27], "fluid_pipe_t0"),
        ([14, 1, 26], "fluid_pipe_t0"),
        ([14, 1, 25], "fluid_pipe_t0"),
        ([39, 1, 19], "pipe_t0"),
        ([40, 1, 19], "pipe_t0"),
        (BOARDS, "drawer_4"),
        ([39, 1, 2], "cable_t5"),
        ([40, 1, 2], "cable_t5"),
        ([41, 1, 2], "creative_source"),
        ([39, 1, 4], "cable_t5"),
        ([40, 1, 4], "cable_t5"),
        ([41, 1, 4], "creative_source"),
        ([39, 1, 6], "cable_t5"),
        ([40, 1, 6], "cable_t5"),
        ([41, 1, 6], "creative_source"),
    ],
    yard: &[],
    parked: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 6], [-2, 1, 6]),
        ([-3, 1, 8], [-2, 1, 8]),
        ([-3, 1, 10], [-2, 1, 10]),
        ([-3, 1, 16], [-2, 1, 16]),
        ([-3, 1, 18], [-2, 1, 18]),
        ([39, 1, 19], [40, 1, 19]),
    ],
    goods: &[
        (FOIL, "copper_foil", 1024),
        (PLATE, "copper_plate", 256),
        (RESIN, "plate_resin", 512),
        (POWDER, "powder_resin", 256),
        (WIRE, "wire", 2048),
        (CHIPS, "ic_g2", 512),
        (FRAMES, "plate_titanium", 256),
    ],
    fluids: &[
        (ACID, "sulfur_solution", 40_000),
        (TIN, "molten_tin", 40_000),
    ],
    product: (BOARDS, "control_board_t3"),
    warm_ms: 180_000,
    views:
        "inside 902 3 222 90 -4 11\nlines 903 6 221 65 -20 11\noutside 940 14 248 -45 -16 15.5\n",
};
