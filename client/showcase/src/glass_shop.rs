//! 玻璃车间样板：照“玻璃车间”图纸搭，西边三只抽屉柜供细沙、石灰岩和煤，东边出玻璃。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const SAND: Cell = [-4, 1, 4];
const LIMESTONE: Cell = [-4, 1, 7];
const COAL: Cell = [-4, 1, 10];
/// 东墙外收玻璃的四格柜。
const GLASS: Cell = [24, 1, 8];

/// 玻璃车间。
pub const SAMPLE: Sample = Sample {
    id: "glass-shop",
    name: "玻璃车间",
    title: "一座纯碱窑给一座小熔窑供料，出玻璃块",
    origin: BlockPos::new(1130, 64, 300),
    print: "glass_shop",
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
        ([22, 1, 8], "pipe_t0"),
        ([23, 1, 8], "pipe_t0"),
        (GLASS, "drawer_4"),
        ([22, 1, 2], "cable_t4"),
        ([23, 1, 2], "cable_t4"),
        ([24, 1, 2], "creative_source"),
    ],
    yard: &[],
    parked: &[],
    arrows: &[
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 7], [-2, 1, 7]),
        ([-3, 1, 10], [-2, 1, 10]),
        ([22, 1, 8], [23, 1, 8]),
    ],
    goods: &[
        (SAND, "sand", 512),
        (LIMESTONE, "limestone", 128),
        (COAL, "coal", 128),
    ],
    fluids: &[],
    product: (GLASS, "glass"),
    warm_ms: 200000,
    views: "inside 1133 5 312 70 -12 11\n",
};
