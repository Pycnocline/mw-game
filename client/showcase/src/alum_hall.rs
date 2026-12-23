//! 铝厂房样板：长而低的灰白厂房，电解车间顶上一整排排气塔。西边三只抽屉柜和一只水罐供料，东边出铝板和铝杆。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const BAUXITE: Cell = [-4, 1, 2];
const LYE: Cell = [-4, 1, 4];
const COKE: Cell = [-4, 1, 6];
/// 西墙外的水罐与东墙外收铝材的双格柜。
const WATER: Cell = [-4, 1, 8];
const PRODUCTS: Cell = [89, 1, 30];

/// 铝厂房。
pub const SAMPLE: Sample = Sample {
    id: "alum-hall",
    name: "铝厂房",
    title: "铝土矿、碱块和水进，铝板和铝杆出，中间一排八台电解槽",
    origin: BlockPos::new(880, 64, 100),
    print: "alum_hall",
    parts: &[
        (BAUXITE, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (LYE, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (COKE, "drawer_1"),
        ([-3, 1, 6], "pipe_t0"),
        ([-2, 1, 6], "pipe_t0"),
        ([-1, 1, 6], "pipe_t0"),
        (WATER, "mass_tank_t0"),
        ([-3, 1, 8], "fluid_pipe_t0"),
        ([-2, 1, 8], "fluid_pipe_t0"),
        ([-1, 1, 8], "fluid_pipe_t0"),
        ([87, 1, 30], "pipe_t0"),
        ([88, 1, 30], "pipe_t0"),
        (PRODUCTS, "drawer_2"),
        ([87, 1, 2], "cable_t4"),
        ([88, 1, 2], "cable_t4"),
        ([89, 1, 2], "creative_source"),
        ([87, 1, 4], "cable_t4"),
        ([88, 1, 4], "cable_t4"),
        ([89, 1, 4], "creative_source"),
        ([87, 1, 6], "cable_t4"),
        ([88, 1, 6], "cable_t4"),
        ([89, 1, 6], "creative_source"),
        ([87, 1, 8], "cable_t4"),
        ([88, 1, 8], "cable_t4"),
        ([89, 1, 8], "creative_source"),
        ([87, 1, 10], "cable_t4"),
        ([88, 1, 10], "cable_t4"),
        ([89, 1, 10], "creative_source"),
    ],
    yard: &[
        ([3, 12, 7], [83, 12, 7], "vault_lamp_lit"),
        ([3, 12, 18], [83, 12, 18], "vault_lamp_lit"),
        ([3, 12, 31], [83, 12, 31], "vault_lamp_lit"),
        ([27, 14, 22], [27, 19, 22], "plant_housing"),
        ([27, 20, 22], [27, 20, 22], "plant_column"),
        ([31, 14, 22], [31, 19, 22], "plant_housing"),
        ([31, 20, 22], [31, 20, 22], "plant_column"),
        ([35, 14, 22], [35, 19, 22], "plant_housing"),
        ([35, 20, 22], [35, 20, 22], "plant_column"),
        ([39, 14, 22], [39, 19, 22], "plant_housing"),
        ([39, 20, 22], [39, 20, 22], "plant_column"),
        ([43, 14, 22], [43, 19, 22], "plant_housing"),
        ([43, 20, 22], [43, 20, 22], "plant_column"),
        ([47, 14, 22], [47, 19, 22], "plant_housing"),
        ([47, 20, 22], [47, 20, 22], "plant_column"),
        ([51, 14, 22], [51, 19, 22], "plant_housing"),
        ([51, 20, 22], [51, 20, 22], "plant_column"),
        ([55, 14, 22], [55, 19, 22], "plant_housing"),
        ([55, 20, 22], [55, 20, 22], "plant_column"),
        ([59, 14, 22], [59, 19, 22], "plant_housing"),
        ([59, 20, 22], [59, 20, 22], "plant_column"),
    ],
    parked: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 6], [-2, 1, 6]),
        ([87, 1, 30], [88, 1, 30]),
    ],
    goods: &[
        (BAUXITE, "ore_bauxite", 1536),
        (LYE, "lye", 256),
        (COKE, "coke", 256),
    ],
    fluids: &[(WATER, "water", 80_000)],
    product: (PRODUCTS, "plate_aluminum"),
    warm_ms: 180_000,
    views: "aisle 882 7 112 90 -16 11\npotline 903 9 112 90 -18 11\nsouth 923 9 126 0 -18 11\nyard 866 30 160 45 -20 11\n",
};
