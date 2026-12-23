//! 汽车厂区样板：照“汽车厂房”图纸搭的整厂，西边九只抽屉柜供料，东边出小车、卡车和工程车；
//! 墙外有办公楼、停满新车的停车场和一圈试车跑道。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const STEEL: Cell = [-4, 1, 2];
const PAINT: Cell = [-4, 1, 4];
const RUBBER: Cell = [-4, 1, 6];
const COPPER: Cell = [-4, 1, 8];
const GEARS: Cell = [-4, 1, 15];
const BOARDS: Cell = [-4, 1, 17];
const BATTERIES: Cell = [-4, 1, 19];
const PLASTIC: Cell = [-4, 1, 21];
const GLASS: Cell = [-4, 1, 23];
/// 东墙外收整车的四格柜。
const CARS: Cell = [76, 1, 12];

/// 汽车厂房。
pub const SAMPLE: Sample = Sample {
    id: "car-hall",
    name: "汽车厂房",
    title: "真实大小的汽车厂，钢板和橡胶进，整车出，门外是停车场和试车跑道",
    origin: BlockPos::new(700, 64, 100),
    print: "car_hall",
    parts: &[
        (STEEL, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (PAINT, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (RUBBER, "drawer_1"),
        ([-3, 1, 6], "pipe_t0"),
        ([-2, 1, 6], "pipe_t0"),
        ([-1, 1, 6], "pipe_t0"),
        (COPPER, "drawer_1"),
        ([-3, 1, 8], "pipe_t0"),
        ([-2, 1, 8], "pipe_t0"),
        ([-1, 1, 8], "pipe_t0"),
        (GEARS, "drawer_1"),
        ([-3, 1, 15], "pipe_t0"),
        ([-2, 1, 15], "pipe_t0"),
        ([-1, 1, 15], "pipe_t0"),
        (BOARDS, "drawer_1"),
        ([-3, 1, 17], "pipe_t0"),
        ([-2, 1, 17], "pipe_t0"),
        ([-1, 1, 17], "pipe_t0"),
        (BATTERIES, "drawer_1"),
        ([-3, 1, 19], "pipe_t0"),
        ([-2, 1, 19], "pipe_t0"),
        ([-1, 1, 19], "pipe_t0"),
        (PLASTIC, "drawer_1"),
        ([-3, 1, 21], "pipe_t0"),
        ([-2, 1, 21], "pipe_t0"),
        ([-1, 1, 21], "pipe_t0"),
        (GLASS, "drawer_1"),
        ([-3, 1, 23], "pipe_t0"),
        ([-2, 1, 23], "pipe_t0"),
        ([-1, 1, 23], "pipe_t0"),
        ([74, 1, 12], "pipe_t0"),
        ([75, 1, 12], "pipe_t0"),
        (CARS, "drawer_4"),
        ([74, 1, 2], "cable_t4"),
        ([75, 1, 2], "cable_t4"),
        ([76, 1, 2], "creative_source"),
        ([74, 1, 4], "cable_t4"),
        ([75, 1, 4], "cable_t4"),
        ([76, 1, 4], "creative_source"),
        ([74, 1, 6], "cable_t4"),
        ([75, 1, 6], "cable_t4"),
        ([76, 1, 6], "creative_source"),
        ([74, 1, 8], "cable_t4"),
        ([75, 1, 8], "cable_t4"),
        ([76, 1, 8], "creative_source"),
    ],
    yard: crate::car_yard::YARD,
    parked: &[
        ([4, 1, 51], "car"),
        ([13, 1, 51], "car"),
        ([22, 1, 51], "car"),
        ([31, 1, 51], "car"),
        ([40, 1, 51], "car"),
        ([49, 1, 51], "truck"),
        ([58, 1, 51], "truck"),
        ([67, 1, 51], "digger"),
        ([85, 1, 42], "car"),
        ([52, 1, 71], "car"),
        ([20, 1, 97], "truck"),
    ],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 6], [-2, 1, 6]),
        ([-3, 1, 8], [-2, 1, 8]),
        ([-3, 1, 15], [-2, 1, 15]),
        ([-3, 1, 17], [-2, 1, 17]),
        ([-3, 1, 19], [-2, 1, 19]),
        ([-3, 1, 21], [-2, 1, 21]),
        ([-3, 1, 23], [-2, 1, 23]),
        ([74, 1, 12], [75, 1, 12]),
    ],
    goods: &[
        (STEEL, "plate_steel", 2048),
        (PAINT, "paint_white", 256),
        (RUBBER, "plate_rubber", 512),
        (COPPER, "copper_plate", 512),
        (GEARS, "gear_brass", 256),
        (BOARDS, "control_board_t3", 128),
        (BATTERIES, "battery_pack_t1", 128),
        (PLASTIC, "plate_plastic", 256),
        (GLASS, "glass", 512),
    ],
    fluids: &[],
    product: (CARS, "vehicle_kit_car"),
    warm_ms: 300000,
    views: "body 730 6 111.5 65 -14 11\ncars 745 6 110.6 180 -14 11\ntrucks 722 7 110.6 190 -14 11\ndiggers 722 7 123.6 190 -14 11\npaint 722 5 112.5 10 -4 11\noutside 676 24 218 40 -14 15.5\nyard 800 14 160 -60 -12 15.5\ntrack 744 5 186 20 -4 9.5\n",
};
