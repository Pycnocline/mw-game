use mw_items::lookup::{availability, how_to_make, search, used_for};
use mw_items::{builtin, Grid, Inventory, ItemStack, RecipeRegistry};

fn put(g: &mut Grid, r: &mw_items::ItemRegistry, cells: &[(usize, &str)]) {
    for &(i, k) in cells {
        g.cells.set(i, Some(ItemStack::new(r.id(k).unwrap(), 1)));
    }
}

/// 地形、植物与特产方块：只能在世界里开采或采集。
const WILD: &str = "\
    ore_sulfur specialty_red_crystal specialty_resin_vine specialty_frost_moss bloom_gold \
    bloom_blue bloom_white bloom_violet shroom_brown shroom_red shroom_pale needle_shrub \
    pine_sprout ice_bloom bog_flower glow_fern spore_bulb dry_bush thorn_shrub \
    cactus_flower cactus clay deep_stone ice limestone sandstone permafrost silt \
    moss_stone biome_surface_highland biome_surface_riverbank biome_surface_wetland \
    biome_surface_gravel_flat biome_surface_snow_ridge biome_surface_dry_steppe \
    biome_surface_boreal topsoil_loam log_birch leaves_birch log_pine leaves_pine \
    log_steam leaves_steam ruin_brick ruin_brick_cracked ruin_floor ruin_pillar \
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
    let (items, recipes) = builtin().unwrap();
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
        "berry",
        "roast_meat",
        // 满桶：从机器流体槽灌装，或用空桶在世界里舀起，不走配方。
        "bucket_water",
        "bucket_lava",
        "bucket_hydrogen",
        "bucket_oxygen",
        "bucket_crude_oil",
    ];
    for id in items.ids() {
        let d = items.get(id);
        assert!(
            raw.contains(&d.key.as_str())
                || WILD.split_whitespace().any(|k| k == d.key)
                || !recipes.makers(id).is_empty(),
            "{} 无来源",
            d.key
        );
    }
}

#[test]
fn shapeless_and_shaped_match_anywhere_in_grid() {
    let (r, rec) = builtin().unwrap();
    let mut g = Grid::new(3, 3);
    put(&mut g, &r, &[(4, "log")]);
    assert_eq!(g.preview(&rec).unwrap().count, 4);
    let mut g = Grid::new(3, 3);
    put(&mut g, &r, &[(5, "plank"), (8, "plank")]);
    assert_eq!(g.find(&rec).unwrap().id, "stick_from_plank");
    let mut g = Grid::new(2, 2);
    put(&mut g, &r, &[(1, "plank"), (3, "plank")]);
    assert_eq!(g.find(&rec).unwrap().id, "stick_from_plank");
}

#[test]
fn mirrored_shape_matches_and_wrong_shape_does_not() {
    let (r, rec) = builtin().unwrap();
    let mut g = Grid::new(3, 3);
    put(&mut g, &r, &[(0, "coal"), (3, "stick")]);
    assert_eq!(g.find(&rec).unwrap().id, "torch");
    let mut g = Grid::new(3, 3);
    put(&mut g, &r, &[(0, "stick"), (3, "coal")]);
    assert!(g.find(&rec).is_none());
    let mut g = Grid::new(3, 3);
    put(
        &mut g,
        &r,
        &[
            (0, "iron_ingot"),
            (1, "iron_ingot"),
            (2, "iron_ingot"),
            (4, "stick"),
            (7, "stick"),
        ],
    );
    assert_eq!(g.find(&rec).unwrap().id, "iron_pick");
    let mut m = Grid::new(3, 3);
    put(
        &mut m,
        &r,
        &[
            (0, "iron_ingot"),
            (1, "iron_ingot"),
            (2, "iron_ingot"),
            (4, "stick"),
        ],
    );
    assert!(m.find(&rec).is_none());
}

#[test]
fn shapeless_ignores_order_but_needs_exact_multiset() {
    let (r, rec) = builtin().unwrap();
    let mut g = Grid::new(3, 3);
    put(
        &mut g,
        &r,
        &[(8, "glass"), (0, "wire"), (4, "iron_ingot"), (2, "wire")],
    );
    assert_eq!(g.find(&rec).unwrap().id, "circuit");
    g.cells
        .set(5, Some(ItemStack::new(r.id("sand").unwrap(), 1)));
    assert!(g.find(&rec).is_none());
}

#[test]
fn craft_consumes_one_of_each_and_craft_all_stops_when_full() {
    let (r, rec) = builtin().unwrap();
    let mut g = Grid::new(2, 2);
    g.cells
        .set(0, Some(ItemStack::new(r.id("log").unwrap(), 3)));
    let out = g.craft_once(&rec).unwrap();
    assert_eq!(out.count, 4);
    assert_eq!(g.cells.get(0).unwrap().count, 2);
    let mut inv = Inventory::new(1);
    inv.set(0, Some(ItemStack::new(r.id("plank").unwrap(), 60)));
    assert_eq!(g.craft_all_into(&r, &rec, &mut inv), 1);
    assert_eq!(inv.get(0).unwrap().count, 64);
    assert_eq!(g.cells.get(0).unwrap().count, 1);
}

#[test]
fn lookup_ranks_craftable_first_and_reports_missing() {
    let (r, rec) = builtin().unwrap();
    let mut inv = Inventory::new(9);
    inv.set(0, Some(ItemStack::new(r.id("iron_ingot").unwrap(), 2)));
    let gear = r.id("gear").unwrap();
    let list = how_to_make(&rec, gear, &inv);
    assert_eq!(list[0].0.id, "press_gear");
    assert!(list[0].1.craftable);
    assert!(!list[1].1.craftable);
    assert_eq!(
        list[1].1.missing,
        vec![ItemStack::new(r.id("iron_ingot").unwrap(), 2)]
    );
    let pick_uses = used_for(&rec, r.id("stick").unwrap(), &inv);
    assert!(pick_uses.iter().any(|(x, _)| x.id == "iron_pick"));
    assert!(availability(rec.get("furnace").unwrap(), &inv).missing[0].count == 8);
}

#[test]
fn search_matches_name_and_key() {
    let (r, _) = builtin().unwrap();
    assert!(search(&r, "镐").len() == 3);
    assert!(search(&r, "COPPER").len() >= 3);
    assert_eq!(search(&r, "").len(), r.len());
}

#[test]
fn bad_recipe_data_is_rejected() {
    let (r, _) = builtin().unwrap();
    let bad = |s: &str| RecipeRegistry::from_json(&r, s).is_err();
    assert!(bad(
        r#"{"recipes":[{"id":"a","output":{"item":"nope"},"shapeless":["log"]}]}"#
    ));
    assert!(bad(
        r#"{"recipes":[{"id":"a","output":{"item":"gear"},"shape":["AB"],"key":{"A":"log"}}]}"#
    ));
    assert!(bad(
        r#"{"recipes":[{"id":"a","output":{"item":"gear"},"shape":["A","AA"],"key":{"A":"log"}}]}"#
    ));
    assert!(bad(r#"{"recipes":[{"id":"a","output":{"item":"gear"}}]}"#));
    let dup = r#"{"id":"a","output":{"item":"gear"},"shapeless":["log"]}"#;
    assert!(bad(&format!(r#"{{"recipes":[{dup},{dup}]}}"#)));
}

#[test]
fn the_recipe_tree_lists_steps_and_what_is_still_missing() {
    use mw_items::tree::plan;
    let (items, recipes) = builtin().unwrap();
    let id = |k: &str| items.id(k).unwrap();
    let mut inv = Inventory::new(36);
    // 木箱要 8 块木板；背包里 1 根原木 + 2 块木板，原木能出 4 块板。
    inv.set(0, Some(ItemStack::new(id("log"), 1)));
    inv.set(1, Some(ItemStack::new(id("plank"), 2)));
    let p = plan(&recipes, &inv, id("chest"), 1).unwrap();
    assert_eq!(p.steps.last().map(|s| s.0.as_str()), Some("chest"));
    // 8 板 = 2 现成 + 6 要做（2 次原木出板，共需 2 原木，背包只有 1）。
    assert_eq!(p.shortfall, vec![ItemStack::new(id("log"), 1)]);
    // 材料充足时没有缺口。
    inv.set(2, Some(ItemStack::new(id("log"), 5)));
    assert!(plan(&recipes, &inv, id("chest"), 1)
        .unwrap()
        .shortfall
        .is_empty());
}

#[test]
fn mutually_dependent_recipes_report_a_cycle() {
    use mw_items::tree::{plan, PlanError};
    use mw_items::{Kind, Recipe};
    let (items, _) = builtin().unwrap();
    let (a, b) = (items.id("gear").unwrap(), items.id("wire").unwrap());
    let mut recipes = RecipeRegistry::default();
    for (id, from, to) in [("a", b, a), ("b", a, b)] {
        recipes
            .add(Recipe {
                id: id.into(),
                station: "workbench".into(),
                kind: Kind::Shapeless(vec![from]),
                output: ItemStack::new(to, 1),
            })
            .unwrap();
    }
    let err = plan(&recipes, &Inventory::new(9), a, 1).unwrap_err();
    assert_eq!(err, PlanError::Cycle(a));
}

#[test]
fn all_logs_craft_four_planks_in_hand_and_workbench() {
    let (r, rec) = builtin().unwrap();
    let plank = r.id("plank").unwrap();
    for (log, expected_id) in [
        ("log", "plank_from_log"),
        ("log_birch", "plank_from_birch"),
        ("log_pine", "plank_from_pine"),
        ("log_steam", "plank_from_steam"),
    ] {
        for dim in [2, 3] {
            let mut g = Grid::new(dim, dim);
            put(&mut g, &r, &[(0, log)]);
            let found = g.find(&rec).unwrap();
            assert_eq!(found.id, expected_id, "{log} in {dim}x{dim}");
            assert_eq!(found.output, ItemStack::new(plank, 4));
        }
    }
}

#[test]
fn workbench_recipes_are_rejected_in_2x2_grid() {
    let (r, rec) = builtin().unwrap();
    let cases = [
        ("kiln_brick", ["cobble", "sand", "sand", "cobble"]),
        ("labeler", ["iron_ingot", "circuit", "", "iron_plate"]),
        ("flow_tool", ["iron_ingot", "gear", "", "iron_plate"]),
        ("circuit", ["iron_ingot", "wire", "wire", "glass"]),
    ];
    for (id, cells) in cases {
        let mut small = Grid::new(2, 2);
        let mut large = Grid::new(3, 3);
        for (i, item) in cells.into_iter().enumerate() {
            if !item.is_empty() {
                put(&mut small, &r, &[(i, item)]);
                put(&mut large, &r, &[((i / 2) * 3 + i % 2, item)]);
            }
        }
        assert!(small.find(&rec).is_none(), "{id} rejected in 2x2");
        assert_eq!(large.find(&rec).unwrap().id, id, "{id} matches in 3x3");
    }
}
