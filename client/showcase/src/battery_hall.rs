//! 电池厂房样板：白墙蓝顶窗的干燥房，北排从西到东是搅拌、涂布、辊压、分切，南排从东往西接着卷绕、注液、
//! 化成、成组。西边七只抽屉柜供料，东边进石脑油、出二级电池组。

use crate::running_hall::{Cell, Sample};
use mw_world::BlockPos;

/// 供料抽屉柜。
const NICKEL: Cell = [-4, 1, 2];
const LITHIUM: Cell = [-4, 1, 4];
const GRAPHITE: Cell = [-4, 1, 6];
const ALUMINUM: Cell = [-4, 1, 8];
const COPPER: Cell = [-4, 1, 10];
const SEPARATOR: Cell = [-4, 1, 12];
const STEEL: Cell = [-4, 1, 14];
/// 东墙外的石脑油罐与收电池组的双格柜。
const SOLVENT: Cell = [73, 1, 8];
const PACKS: Cell = [73, 1, 4];

/// 电池厂房，在炼钢厂房东边。
pub const SAMPLE: Sample = Sample {
    id: "battery-hall",
    name: "电池厂房",
    title: "干燥洁净的电池厂房，镍、锂和石墨进，电池组出",
    origin: BlockPos::new(515, 64, 130),
    print: "battery_hall",
    parts: &[
        (NICKEL, "drawer_1"),
        ([-3, 1, 2], "pipe_t0"),
        ([-2, 1, 2], "pipe_t0"),
        ([-1, 1, 2], "pipe_t0"),
        (LITHIUM, "drawer_1"),
        ([-3, 1, 4], "pipe_t0"),
        ([-2, 1, 4], "pipe_t0"),
        ([-1, 1, 4], "pipe_t0"),
        (GRAPHITE, "drawer_1"),
        ([-3, 1, 6], "pipe_t0"),
        ([-2, 1, 6], "pipe_t0"),
        ([-1, 1, 6], "pipe_t0"),
        (ALUMINUM, "drawer_1"),
        ([-3, 1, 8], "pipe_t0"),
        ([-2, 1, 8], "pipe_t0"),
        ([-1, 1, 8], "pipe_t0"),
        (COPPER, "drawer_1"),
        ([-3, 1, 10], "pipe_t0"),
        ([-2, 1, 10], "pipe_t0"),
        ([-1, 1, 10], "pipe_t0"),
        (SEPARATOR, "drawer_1"),
        ([-3, 1, 12], "pipe_t0"),
        ([-2, 1, 12], "pipe_t0"),
        ([-1, 1, 12], "pipe_t0"),
        (STEEL, "drawer_1"),
        ([-3, 1, 14], "pipe_t0"),
        ([-2, 1, 14], "pipe_t0"),
        ([-1, 1, 14], "pipe_t0"),
        ([71, 1, 4], "pipe_t0"),
        ([72, 1, 4], "pipe_t0"),
        (PACKS, "drawer_2"),
        (SOLVENT, "mass_tank_t0"),
        ([72, 1, 8], "fluid_pipe_t0"),
        ([71, 1, 8], "fluid_pipe_t0"),
        ([71, 1, 2], "cable_t5"),
        ([72, 1, 2], "cable_t5"),
        ([73, 1, 2], "creative_source"),
        // 满载用电比一路能送的多，西南角再接一路。
        ([-1, 1, 20], "cable_t5"),
        ([-2, 1, 20], "cable_t5"),
        ([-3, 1, 20], "creative_source"),
    ],
    // 屋顶下三条灯带，机器和过道都照得到。
    yard: &[
        ([3, 12, 6], [67, 12, 6], "vault_lamp_lit"),
        ([3, 12, 13], [67, 12, 13], "vault_lamp_lit"),
        ([3, 12, 19], [67, 12, 19], "vault_lamp_lit"),
    ],
    parked: &[],
    arrows: &[
        ([-3, 1, 2], [-2, 1, 2]),
        ([-3, 1, 4], [-2, 1, 4]),
        ([-3, 1, 6], [-2, 1, 6]),
        ([-3, 1, 8], [-2, 1, 8]),
        ([-3, 1, 10], [-2, 1, 10]),
        ([-3, 1, 12], [-2, 1, 12]),
        ([-3, 1, 14], [-2, 1, 14]),
        ([71, 1, 4], [72, 1, 4]),
    ],
    goods: &[
        (NICKEL, "powder_nickel", 512),
        (LITHIUM, "lithium_salt", 768),
        (GRAPHITE, "graphite_powder", 512),
        (ALUMINUM, "plate_aluminum", 256),
        (COPPER, "copper_plate", 256),
        (SEPARATOR, "separator_film", 2048),
        (STEEL, "plate_steel", 512),
    ],
    fluids: &[(SOLVENT, "naphtha", 80_000)],
    product: (PACKS, "battery_pack_t2"),
    warm_ms: 180_000,
    views: "aisle 519 7 142.5 90 -16 11\nnorth 541 9 145 0 -18 11\nsouth 548 9 140 180 -18 11\nwest 517 10 137 90 -24 11\nracks 556 6 142 140 -6 11\n",
};
