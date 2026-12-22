//! 沙盒配方、来源、合成与配方树。

use mw_items::lookup::search;
use mw_items::{Grid, Inventory, ItemStack, RecipeRegistry};
use mw_sandbox::builtin;

fn sources() -> Vec<String> {
    let mut out = Vec::new();
    for (_, data) in mw_sandbox::THEMES {
        let file: serde_json::Value = serde_json::from_str(data).unwrap();
        out.extend(file["sources"].as_object().unwrap().keys().cloned());
    }
    out
}

fn put(g: &mut Grid, r: &mw_items::ItemRegistry, cells: &[(usize, &str)]) {
    for &(i, k) in cells {
        g.cells.set(i, Some(ItemStack::new(r.id(k).unwrap(), 1)));
    }
}

#[test]
fn builtin_data_loads_and_every_item_is_reachable_or_raw() {
    let (items, recipes) = builtin().unwrap();
    assert!(items.len() > 20 && recipes.all().len() > 15);
    // 没有配方的物品在主题文件的 sources 里写明来处。
    let raw = sources();
    for id in items.ids() {
        let d = items.get(id);
        assert!(
            raw.contains(&d.key) || !recipes.makers(id).is_empty(),
            "{} 无来源：给它配方，或在主题文件的 sources 里写明来处",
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

#[test]
fn at_station_lists_the_same_recipes_in_the_same_order() {
    let (_, rec) = builtin().unwrap();
    let stations: std::collections::BTreeSet<_> = rec.all().iter().map(|r| &r.station).collect();
    assert!(stations.len() > 2);
    for station in stations {
        let scanned: Vec<_> = rec.all().iter().filter(|r| &r.station == station).collect();
        assert_eq!(rec.at_station(station).collect::<Vec<_>>(), scanned);
    }
    assert_eq!(rec.at_station("nowhere").count(), 0);
}
