//! 汽车车间样板：起步版，只出小车。钢板、涂料、玻璃从西边进，发动机、车轮和载具核心是手工做好的。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const STEEL: Cell = [-4, 1, 2];
const PAINT: Cell = [-4, 1, 4];
const GLASS: Cell = [-4, 1, 6];
const ENGINES: Cell = [-4, 1, 8];
const WHEELS: Cell = [-4, 1, 14];
const CORES: Cell = [-4, 1, 16];
/// 东墙外收整车的四格柜。
const CARS: Cell = [40, 1, 23];

/// 汽车车间。
pub const SAMPLE: Sample = Sample {
    id: "car-shop",
    name: "汽车车间",
    title: "起步用的汽车车间，车身自己做，发动机和车轮用手工做的",
    origin: BlockPos::new(820, 64, 100),
    print: "car_shop",
    parts: &[
        (STEEL, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (PAINT, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (GLASS, "drawer_1"),
        ([-3, 1, 6], "pipe_t0"),
        ([-2, 1, 6], "pipe_t0"),
        ([-1, 1, 6], "pipe_t0"),
        (ENGINES, "drawer_1"),
        ([-3, 1, 8], "pipe_t0"),
        ([-2, 1, 8], "pipe_t0"),
        ([-1, 1, 8], "pipe_t0"),
        (WHEELS, "drawer_1"),
        ([-3, 1, 14], "pipe_t0"),
        ([-2, 1, 14], "pipe_t0"),
        ([-1, 1, 14], "pipe_t0"),
        (CORES, "drawer_1"),
        ([-3, 1, 16], "pipe_t0"),
        ([-2, 1, 16], "pipe_t0"),
        ([-1, 1, 16], "pipe_t0"),
        ([38, 1, 23], "pipe_t0"),
        ([39, 1, 23], "pipe_t0"),
        (CARS, "drawer_4"),
        ([38, 1, 2], "cable_t4"),
        ([39, 1, 2], "cable_t4"),
        ([40, 1, 2], "creative_source"),
        ([38, 1, 4], "cable_t4"),
        ([39, 1, 4], "cable_t4"),
        ([40, 1, 4], "creative_source"),
    ],
    yard: &[([3, 11, 12], [34, 11, 12], "vault_lamp_lit"), ([3, 11, 22], [34, 11, 22], "vault_lamp_lit")],
    parked: &[
        ([46, 1, 30], "car"),
    ],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 6], [-2, 1, 6]),
        ([-3, 1, 8], [-2, 1, 8]),
        ([-3, 1, 14], [-2, 1, 14]),
        ([-3, 1, 16], [-2, 1, 16]),
        ([38, 1, 23], [39, 1, 23]),
    ],
    goods: &[
        (STEEL, "plate_steel", 1024),
        (PAINT, "paint_white", 128),
        (GLASS, "glass", 256),
        (ENGINES, "vehicle_engine", 96),
        (WHEELS, "vehicle_wheel", 128),
        (CORES, "vehicle_core", 32),
    ],
    fluids: &[],
    product: (CARS, "vehicle_kit_car"),
    warm_ms: 200000,
    views: "inside 855 6 122.5 -75 -12 11\nnorth 854 5 112 -95 -10 11\noutside 882 14 156 -50 -12 15.5\n",
};
