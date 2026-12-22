//! 沙盒配方、来源、合成与配方树。

use mw_items::lookup::search;
use mw_items::{Grid, Inventory, ItemStack, RecipeRegistry};
use mw_sandbox::builtin;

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
    log_steam leaves_steam biome_surface_lavender biome_surface_blossom biome_surface_redwood biome_surface_rain biome_surface_grove biome_surface_birch biome_surface_golden log_redwood leaves_redwood leaves_violet leaves_golden leaves_rain lavender bloom_red bloom_pink leaf_vine sea_grass volcanic_glass cooled_basalt \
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
        // 空桶由扩展配方提供。
        "bucket",
        // 食物：来自农田与饲养，那些玩法接入前由创造背包提供。
        "berry",
        "roast_meat",
        "raw_fish",
        // 青铜工具和钟在砂床上浇铸，不走配方。
        "bronze_pick",
        "bronze_axe",
        "bronze_shovel",
        "bronze_bell",
        // 村民邀请函只在创造物品栏里取。
        "village_invite",
        // 满桶由空桶在世界中舀取得到。
        "bucket_water",
        "bucket_lava",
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
fn search_matches_name_and_key() {
    let (r, _) = builtin().unwrap();
    assert!(search(&r, "镐").len() == 4);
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
fn the_flow_graph_counts_runs_and_uses_what_is_in_stock() {
    use mw_items::flow::{FlowBook, Res};
    use std::collections::HashMap;
    let (items, recipes) = builtin().unwrap();
    let book = FlowBook::new(&items, &recipes, &[]);
    let id = |k: &str| book.id(&Res::Item(items.id(k).unwrap())).unwrap();
    // 木箱要 8 块木板；手里有 2 块，还要做 6 块，原木出板两次。
    let plank = Res::Item(items.id("plank").unwrap());
    let stock = |r: &Res| if *r == plank { 2 } else { 0 };
    let g = book.graph(id("chest"), 1, &HashMap::new(), &stock);
    let node = |k: &str| g.nodes.iter().find(|n| n.res == id(k)).unwrap();
    assert_eq!((node("plank").need, node("plank").runs), (8, 2));
    assert_eq!((node("log").need, node("log").way), (2, None));
    assert_eq!(g.nodes[0].step, Some(2));
}

#[test]
fn shared_parts_merge_and_loops_do_not_recurse() {
    use mw_items::flow::{FlowBook, Res};
    use mw_items::{Kind, Recipe};
    use std::collections::HashMap;
    let (items, _) = builtin().unwrap();
    let id = |k: &str| items.id(k).unwrap();
    let (a, b, c) = (id("gear"), id("sand"), id("log"));
    let mut recipes = RecipeRegistry::default();
    let mut add = |name: &str, from: Vec<_>, to, n| {
        recipes
            .add(Recipe {
                id: name.into(),
                station: "workbench".into(),
                kind: Kind::Shapeless(from),
                output: ItemStack::new(to, n),
            })
            .unwrap();
    };
    add("a", vec![b, c], a, 1);
    add("b", vec![c], b, 1);
    // c 还能由 a 拆出来：默认不走，手动选上后成环也只展开一次。
    add("c", vec![a], c, 1);
    let book = FlowBook::new(&items, &recipes, &[]);
    let res = |i| book.id(&Res::Item(i)).unwrap();
    let g = book.graph(res(a), 3, &HashMap::new(), &|_| 0);
    assert_eq!(g.nodes.len(), 3);
    let log = g.nodes.iter().find(|n| n.res == res(c)).unwrap();
    assert_eq!((log.need, log.way), (6, None));
    let choice = HashMap::from([(res(c), Some(0))]);
    let g = book.graph(res(a), 1, &choice, &|_| 0);
    assert_eq!(g.nodes.len(), 3);
    assert_eq!(
        g.nodes
            .iter()
            .flat_map(|n| &n.inputs)
            .filter(|e| e.back)
            .count(),
        1
    );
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
