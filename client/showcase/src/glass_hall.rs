//! 玻璃厂房样板：照“玻璃厂房”图纸搭，西边三只抽屉柜供细沙、石灰岩和煤，东边出玻璃。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const SAND: Cell = [-4, 1, 4];
const LIMESTONE: Cell = [-4, 1, 7];
const COAL: Cell = [-4, 1, 10];
/// 东墙外收玻璃的四格柜。
const GLASS: Cell = [98, 1, 12];

/// 玻璃厂房。
pub const SAMPLE: Sample = Sample {
    id: "glass-hall",
    name: "玻璃厂房",
    title: "一条浮法线：细沙、石灰岩和煤进，玻璃出",
    origin: BlockPos::new(1000, 64, 300),
    print: "glass_hall",
    parts: &[
        (SAND, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (LIMESTONE, "drawer_1"),
        ([-3, 1, 7], "pipe_t0"),
        ([-2, 1, 7], "pipe_t0"),
        ([-1, 1, 7], "pipe_t0"),
        (COAL, "drawer_1"),
        ([-3, 1, 10], "pipe_t0"),
        ([-2, 1, 10], "pipe_t0"),
        ([-1, 1, 10], "pipe_t0"),
        ([96, 1, 12], "pipe_t0"),
        ([97, 1, 12], "pipe_t0"),
        (GLASS, "drawer_4"),
        ([96, 1, 2], "cable_t4"),
        ([97, 1, 2], "cable_t4"),
        ([98, 1, 2], "creative_source"),
        ([96, 1, 4], "cable_t4"),
        ([97, 1, 4], "cable_t4"),
        ([98, 1, 4], "creative_source"),
        ([-1, 1, 20], "cable_t4"),
        ([-2, 1, 20], "cable_t4"),
        ([-3, 1, 20], "creative_source"),
    ],
    yard: &[],
    parked: &[],
    arrows: &[
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 7], [-2, 1, 7]),
        ([-3, 1, 10], [-2, 1, 10]),
        ([96, 1, 12], [97, 1, 12]),
    ],
    goods: &[
        (SAND, "sand", 2048),
        (LIMESTONE, "limestone", 512),
        (COAL, "coal", 512),
    ],
    fluids: &[],
    product: (GLASS, "glass"),
    warm_ms: 200000,
    views:
        "line 1006 6 314 90 -12 11\nmelter 1012 4 313 70 -6 11\noutside 990 24 350 40 -16 15.5\n",
};
