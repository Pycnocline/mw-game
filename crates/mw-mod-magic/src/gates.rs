//! 研究项与它解锁的对象。对象表由分片 `unlocks_names` 按中文名对回标识得到，对不上名字的条目
//! （纯规则、尚无标识的）不在表里；整表是暂定的，待平衡与补全。

/// （研究项，它解锁的物品或方块标识）。
pub const UNLOCKS: &[(&str, &[&str])] = &[
    (
        "base:research_alloy",
        &[
            "base:harmony_alloy_ingot",
            "base:thread_alloy",
            "base:cloth_alloy",
        ],
    ),
    (
        "base:research_area_adv",
        &[
            "base:area_grower",
            "base:area_placer",
            "base:area_leveler",
            "base:ritual_planner",
        ],
    ),
    ("base:research_augment", &["base:augment_pod"]),
    (
        "base:research_craft_auto",
        &[
            "base:essence_auto_workbench",
            "base:crafting_crate",
            "base:parcel_packer",
            "base:parcel_unpacker",
            "base:essence_extract_pattern",
        ],
    ),
    (
        "base:research_distill",
        &["base:herb_distillery", "base:herb_extract"],
    ),
    (
        "base:research_essence_basic",
        &["base:essence_furnace", "base:essence_tank"],
    ),
    (
        "base:research_essence_transport",
        &[
            "base:essence_pump",
            "base:essence_mirror",
            "base:essence_tank_label",
            "base:essence_tank_linked",
        ],
    ),
    (
        "base:research_field_basic",
        &["base:essence_tower", "base:readout_plate"],
    ),
    (
        "base:research_field_tune",
        &["base:node_tuner_cap", "base:node_tuner_regen"],
    ),
    ("base:research_harmony_wood", &["base:harmony_fertilizer"]),
    (
        "base:research_infusion_basic",
        &["base:infusion_table_t1", "base:infusion_table_t2"],
    ),
    (
        "base:research_lattice",
        &[
            "base:lattice_core",
            "base:lattice_cell",
            "base:compost_burner",
            "base:leaf_burner",
            "base:slow_transmuter",
        ],
    ),
    ("base:research_merge_equip", &["base:merge_table"]),
    ("base:research_node_craft", &["base:node_core"]),
    ("base:research_remote_ops", &["base:relay_port"]),
    (
        "base:research_ritual_basic",
        &["base:ritual_altar", "base:brew_cauldron"],
    ),
    (
        "base:research_sigil",
        &[
            "base:sigil_haste",
            "base:sigil_compress",
            "base:sigil_light",
            "base:sigil_grow",
            "base:sigil_water",
            "base:sigil_swim",
            "base:life_altar_portable",
            "base:life_altar_rune_orb",
        ],
    ),
    (
        "base:research_small_gen",
        &[
            "base:ash_burner",
            "base:thermal_pile",
            "base:chaff_burner",
            "base:slag_stack",
            "base:beam_relay",
            "base:beam_splitter",
        ],
    ),
    ("base:research_tool_adv", &["base:bag_pouch"]),
    (
        "base:research_weaving",
        &["base:sewing_table", "base:enrich_table", "base:dye_vat"],
    ),
];

/// 使用某个对象需要的研究项，升序；表里没有的对象不受研究限制。
pub fn required_research(object: &str) -> Vec<&'static str> {
    let mut v: Vec<&str> = UNLOCKS
        .iter()
        .filter(|(_, ids)| ids.contains(&object))
        .map(|(r, _)| *r)
        .collect();
    v.sort_unstable();
    v
}
