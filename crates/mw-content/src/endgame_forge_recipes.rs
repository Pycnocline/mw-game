//! 熔星炉的生存配方（暂定，待平衡）。
//!
//! 时代：熔星炉是“超越”时代的标志建筑，本体用智能时代（6 档）的料造，点燃即算进入超越；
//! 等离子舱用 7 档的料。成千上万格的结构块只收便宜材料，贵料只放在核心部件上。
//! 控制器的配方在终局分档提量里（`endgame_scale`），不在这张表。
//! 星熔合金要靠它才炼得出，所以这里哪一项都不收星熔合金。
//! 钨、铂目前生存里还拿不到来源（另一条线在补），在那之前这些配方在生存里做不出来。

use crate::shard_items::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use serde_json::{json, Value};

/// 装配工位。
const STATION: &str = "assembler";
/// 工时按几档装配件算：部件主要是智能时代的料。
const TIER: u8 = 6;

pub(crate) type Inputs = &'static [(&'static str, u64)];

/// `(产出, 份数, 配料)`。
pub const FORGE_RECIPES: &[(&str, u64, Inputs)] = &[
    // 区域取芯钻：各级用同级机壳、传动件和控制板。
    (
        "core_drill_t1",
        1,
        &[("casing_t1", 2), ("drive_t1", 1), ("control_board_t1", 1)],
    ),
    (
        "core_drill_t2",
        1,
        &[("casing_t2", 2), ("drive_t2", 1), ("control_board_t2", 1)],
    ),
    (
        "core_drill_t3",
        1,
        &[("casing_t3", 2), ("drive_t3", 1), ("control_board_t3", 1)],
    ),
    (
        "core_drill_t4",
        1,
        &[("casing_t4", 2), ("drive_t4", 1), ("control_board_t4", 1)],
    ),
    (
        "core_drill_t5",
        1,
        &[("casing_t5", 2), ("drive_t5", 1), ("control_board_t5", 1)],
    ),
    (
        "core_drill_t6",
        1,
        &[("casing_t6", 2), ("drive_t6", 1), ("control_board_t6", 1)],
    ),
    (
        "core_drill_t7",
        1,
        &[("casing_t7", 2), ("drive_t7", 1), ("control_board_t7", 1)],
    ),
    // 结构与装饰块。
    ("deco_vault_pillar", 16, &[("stone", 8), ("iron_plate", 1)]),
    ("deco_vault_plinth", 16, &[("stone", 16)]),
    (
        "deco_star_ceramic_block",
        16,
        &[("brick", 8), ("quartz", 2)],
    ),
    ("deco_star_ceramic_brick", 16, &[("brick", 12)]),
    (
        "deco_star_ceramic_pillar",
        16,
        &[("brick", 8), ("stone", 8)],
    ),
    (
        "deco_stellar_alloy_block",
        16,
        &[("stone", 8), ("plate_tungsten", 1)],
    ),
    (
        "deco_stellar_alloy_grate",
        16,
        &[("iron_plate", 4), ("plate_tungsten", 1)],
    ),
    (
        "deco_primal_alloy_block",
        16,
        &[("stone", 8), ("iron_plate", 4)],
    ),
    ("deco_star_forge_catwalk", 16, &[("iron_plate", 4)]),
    ("fence_steel", 16, &[("plate_steel", 2)]),
    (
        "deco_void_glass_block",
        8,
        &[("glass", 8), ("iron_plate", 1)],
    ),
    ("deco_star_lamp", 8, &[("glass", 4), ("wire", 4)]),
    (
        "deco_resolver_ring_lamp",
        8,
        &[("glass", 4), ("wire", 4), ("quartz", 1)],
    ),
    (
        "deco_star_forge_sun_model",
        8,
        &[("glass", 8), ("wire", 2), ("brick", 2)],
    ),
    // 炉心与线圈。
    (
        "catalyst_forge_coil_t6",
        1,
        &[("wire", 8), ("plate_tungsten", 1)],
    ),
    (
        "star_forge_core_shell",
        8,
        &[("iron_plate", 8), ("plate_tungsten", 1)],
    ),
    (
        "star_forge_core",
        1,
        &[("casing_t6", 8), ("control_board_t6", 4)],
    ),
    // 控制台、口与舱。
    (
        "star_forge_module_socket",
        1,
        &[("casing_t6", 1), ("iron_plate", 4)],
    ),
    (
        "star_forge_ignitor",
        1,
        &[("casing_t6", 2), ("control_board_t6", 2)],
    ),
    (
        "star_forge_burn_console",
        1,
        &[("casing_t6", 2), ("control_board_t6", 3)],
    ),
    (
        "star_forge_upgrade_console",
        1,
        &[("casing_t6", 3), ("control_board_t6", 2)],
    ),
    (
        "star_forge_fuel_port",
        1,
        &[("casing_t6", 2), ("drive_t6", 1)],
    ),
    (
        "star_forge_item_in",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1)],
    ),
    (
        "star_forge_item_out",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1), ("iron_plate", 1)],
    ),
    (
        "star_forge_hot_out",
        1,
        &[("casing_t6", 2), ("actuator_t6", 1), ("brick", 4)],
    ),
    (
        "star_forge_fluid_in",
        1,
        &[("casing_t6", 2), ("drive_t6", 1), ("glass", 4)],
    ),
    (
        "star_forge_molten_out",
        1,
        &[("casing_t6", 2), ("drive_t6", 1), ("brick", 4)],
    ),
    (
        "dense_compressor",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("actuator_t5", 4),
        ],
    ),
    (
        "particle_collector",
        1,
        &[("casing_t5", 4), ("control_board_t5", 4), ("drive_t5", 2)],
    ),
    (
        "star_fuel_synthesizer",
        1,
        &[
            ("casing_t6", 4),
            ("control_board_t6", 2),
            ("actuator_t6", 2),
        ],
    ),
    (
        "star_fuel_feedstock",
        10,
        &[("powder_coal", 4), ("powder_sulfur", 1)],
    ),
    (
        "resolver_medium_mixer",
        1,
        &[("casing_t5", 4), ("control_board_t5", 2), ("drive_t5", 2)],
    ),
    (
        "hot_medium_cooler",
        1,
        &[
            ("casing_t5", 4),
            ("control_board_t5", 2),
            ("actuator_t5", 2),
        ],
    ),
    (
        "star_forge_plasma_out",
        1,
        &[("casing_t6", 2), ("drive_t6", 2)],
    ),
    (
        "star_forge_energy_port_t6",
        1,
        &[("casing_t6", 2), ("control_board_t6", 1)],
    ),
    (
        "star_forge_smelt_bay",
        1,
        &[
            ("casing_t6", 4),
            ("control_board_t6", 2),
            ("actuator_t6", 2),
        ],
    ),
    (
        "star_forge_molten_bay",
        1,
        &[("casing_t6", 4), ("control_board_t6", 2), ("drive_t6", 2)],
    ),
    (
        "star_forge_plasma_bay",
        1,
        &[
            ("casing_t7", 4),
            ("control_board_t7", 2),
            ("actuator_t7", 2),
        ],
    ),
];

/// 上表的配方行。
pub fn forge_recipes() -> Vec<Value> {
    let time_ms = assembled_cost(TIER).time_ms;
    FORGE_RECIPES
        .iter()
        .chain(crate::endgame_resolver_recipes::RESOLVER_RECIPES)
        .chain(crate::endgame_catalyst_recipes::CATALYST_RECIPES)
        .map(|&(made, count, inputs)| {
            let inputs: Vec<Value> = inputs
                .iter()
                .map(|&(item, n)| json!({"item": item, "count": n}))
                .collect();
            json!({
                "id": format!("{PROVISIONAL_PREFIX}endgame_{made}"),
                "station": STATION,
                "output": {"item": made, "count": count},
                "inputs": inputs,
                "time_ms": time_ms,
                "energy": energy_for_time(time_ms),
            })
        })
        .collect()
}
