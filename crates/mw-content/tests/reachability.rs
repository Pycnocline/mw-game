//! 默认物品的来源。

use mw_content::default_items;
use mw_content::shard::load_shard;
use mw_content::shard_items::{item_key, INDUSTRY_GROUPS};

/// 地形、植物与特产方块：只能在世界里开采或采集。
const WILD: &str = "\
    creative_source \
    ore_sulfur specialty_red_crystal specialty_resin_vine specialty_frost_moss bloom_gold \
    bloom_blue bloom_white bloom_violet shroom_brown shroom_red shroom_pale needle_shrub \
    pine_sprout ice_bloom bog_flower glow_fern spore_bulb dry_bush thorn_shrub \
    cactus_flower cactus clay deep_stone ice limestone sandstone permafrost silt \
    moss_stone biome_surface_highland biome_surface_riverbank biome_surface_wetland \
    biome_surface_gravel_flat biome_surface_snow_ridge biome_surface_dry_steppe \
    biome_surface_boreal topsoil_loam log_birch leaves_birch log_pine leaves_pine \
    log_steam leaves_steam biome_surface_lavender biome_surface_blossom biome_surface_redwood biome_surface_rain biome_surface_grove biome_surface_birch biome_surface_golden log_redwood leaves_redwood leaves_violet leaves_golden leaves_rain lavender bloom_red bloom_pink leaf_vine sea_grass \
    ruin_brick ruin_brick_cracked ruin_floor ruin_pillar \
    ruin_marker ruin_stair ruin_door_t1 ruin_door_t2 ruin_door_t3 regolith_t1 regolith_t2 \
    regolith_t3 slag_rock glassy_rock vacuum_dust clump_rock clump_crust reef_crystal_rock \
    reef_slag_rock reef_tundra_soil reef_bridge_plank realm_ground_1 realm_ground_2 \
    realm_ground_3 realm_ground_4 realm_ground_5 realm_ground_6 specialty_near_spore_bloom \
    specialty_near_rime_flower specialty_far_ash_cap specialty_far_slag_bloom \
    specialty_deep_glow_lichen specialty_reef_crystal specialty_reef_slag \
    specialty_reef_tundra specialty_realm_1 specialty_realm_2 specialty_realm_3 \
    specialty_realm_4 specialty_realm_5 specialty_realm_6 volcanic_glass cooled_basalt \
";

#[test]
fn builtin_data_loads_and_every_item_is_reachable_or_raw() {
    let (items, recipes) = default_items().unwrap();
    assert!(items.len() > 20 && recipes.all().len() > 15);
    let raw = [
        "log",
        "stone",
        "cobble",
        "sand",
        "coal",
        "copper_ore",
        "iron_ore",
        "grass",
        "dirt",
        "leaves",
        "gravel",
        "snow",
        "red_sand",
        "tin_ore",
        "zinc_ore",
        "nickel_ore",
        "sulfur",
        "quartz",
        // 库网：矿脉方块只能开采，创造盘只来自创造模式。
        "vault_ore_resonite",
        "vault_ore_resonite_charged",
        "vault_disk_creative",
        // 食物：来自农田与饲养，那些玩法接入前由创造背包提供。
        // 算力单元：机房控制器按流体配方产出，宿主随即取走投给研究系统。
        "compute_unit",
        "berry",
        "roast_meat",
        // 渔获来自钓鱼，不走配方。
        "raw_fish",
        // 青铜工具和钟在砂床上浇铸，不走配方。
        "bronze_pick",
        "bronze_axe",
        "bronze_shovel",
        "bronze_bell",
        // 村民邀请函只在创造物品栏里取；小村生成做好后村民自己会来。
        "village_invite",
        // 满桶：从机器流体槽灌装，或用空桶在世界里舀起，不走配方。
        "bucket_water",
        "bucket_lava",
        "bucket_hydrogen",
        "bucket_oxygen",
        "bucket_crude_oil",
    ];
    // 工业分片物品里许多是开采或机器产出，对应方块与机器接入前没有来源，
    // 这里只统计数量；旧表物品仍须有来源。
    let shard_keys: std::collections::BTreeSet<String> = INDUSTRY_GROUPS
        .iter()
        .flat_map(|g| load_shard(g.json).unwrap().entries)
        .filter(|e| e.kind == "item")
        .map(|e| item_key(&e.id).to_owned())
        // 机器壳的放置物品已有暂定合成配方，不在此豁免，须走下面的来源断言。
        // 物流方块的放置物品暂无合成配方。
        .chain(
            mw_content::logistics_blocks::logistics_blocks()
                .into_iter()
                .map(|b| b.key),
        )
        // 终局与魔法分组里的物品与方块的放置物品暂无合成配方，规则模块接线时补。
        .chain(
            mw_content::shard_items::ENDGAME_GROUPS
                .iter()
                .chain(mw_content::shard_items::MAGIC_GROUPS)
                .flat_map(|g| load_shard(g.json).unwrap().entries)
                .filter(|e| e.kind == "item" || e.kind == "block")
                .map(|e| item_key(&e.id).to_owned()),
        )
        // 热锭是冷却器的输入，目前没有产出途径（待设计），同样只统计数量。
        .chain(
            mw_content::shard_items::HOT_INGOTS
                .iter()
                .map(|h| h.0.to_owned()),
        )
        .collect();
    let mut sourceless = 0;
    for id in items.ids() {
        let d = items.get(id);
        if shard_keys.contains(&d.key) {
            sourceless += usize::from(recipes.makers(id).is_empty());
            continue;
        }
        assert!(
            raw.contains(&d.key.as_str())
                || WILD.split_whitespace().any(|k| k == d.key)
                || !recipes.makers(id).is_empty(),
            "{} 无来源",
            d.key
        );
    }
    println!("分片物品无配方来源：{sourceless}");
}
