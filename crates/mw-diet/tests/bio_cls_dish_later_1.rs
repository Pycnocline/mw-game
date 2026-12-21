//! 饮品、蛋糕、饼干、冻点、腌菜、炒菜与串烤玩法验收：读分片，驱动 `bio_cls_dish_later_1` 公开接口。
//! 期望值（名称、做法、工序、份数、饱足、类别）按登记册说明列手工抄录，不取自被测实现。

use mw_diet::bio_cls_dish_later_1::*;
use mw_diet::Category;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "bio-cls-dish-later-1";
/// 标识|名称|做法|工序|食材*份数|饱足|类别|加水|可选配料
const TABLE: &str = "base:dish_infuse_tea|茶|冲|煮|tea_dried*1|0|-|1|-
base:dish_infuse_tea_milk|奶茶|冲|煮|tea_dried*1,milk*1|2|乳品|1|-
base:dish_infuse_coffee|咖啡|冲|煮|coffee_ground*1|0|-|1|-
base:dish_infuse_coffee_milk|奶咖|冲|煮|coffee_ground*1,milk*1|2|乳品|1|-
base:dish_infuse_coffee_sweet|甜咖啡|冲|煮|coffee_ground*1,sugar*1|1|-|1|-
base:dish_infuse_cocoa|热可可|冲|煮|cocoa_powder*1,milk*1,sugar*1|3|乳品|0|-
base:dish_cake_plain|蛋糕|蛋糕|烤|flour_wheat*2,sugar*1,egg*1,butter*1|9|谷物,肉蛋,乳品|0|-
base:dish_cake_berry|浆果蛋糕|蛋糕|烤|flour_wheat*2,sugar*1,egg*1,butter*1,produce_berry*1|10|谷物,肉蛋,乳品,蔬果|0|-
base:dish_cake_choc|巧克力蛋糕|蛋糕|烤|flour_wheat*2,sugar*1,egg*1,butter*1,chocolate*1|10|谷物,肉蛋,乳品|0|-
base:dish_cake_cheese|奶酪蛋糕|蛋糕|烤|flour_wheat*2,sugar*1,egg*1,cheese*1|11|谷物,肉蛋,乳品|0|-
base:dish_cookie_plain|糖饼干|饼干|烤|flour_wheat*1,sugar*1,butter*1|4|谷物,乳品|0|-
base:dish_cookie_nut|坚果饼干|饼干|烤|flour_wheat*1,sugar*1,butter*1,nut*1|6|谷物,乳品,蔬果|0|-
base:dish_cookie_choc|巧克力饼干|饼干|烤|flour_wheat*1,sugar*1,butter*1,chocolate*1|5|谷物,乳品|0|-
base:dish_cookie_barley|大麦饼干|饼干|烤|flour_barley*1,sugar*1,butter*1|4|谷物,乳品|0|-
base:dish_frozen_plain|奶冻|冻|冻|cream*1,sugar*1,ice_shard*1|3|乳品|0|-
base:dish_frozen_berry|浆果冻|冻|冻|cream*1,sugar*1,ice_shard*1,produce_berry*1|4|乳品,蔬果|0|-
base:dish_frozen_choc|巧克力冻|冻|冻|cream*1,sugar*1,ice_shard*1,chocolate*1|4|乳品|0|-
base:dish_frozen_citrus|柑橘冻|冻|冻|cream*1,sugar*1,ice_shard*1,citrus*1|4|乳品,蔬果|0|-
base:dish_pickle_cucumber|腌黄瓜|腌|切,发酵|produce_cucumber*2,salt*1|2|蔬果|0|vinegar*1
base:dish_pickle_cabbage|腌甘蓝|腌|切,发酵|produce_cabbage*2,salt*1|2|蔬果|0|vinegar*1
base:dish_pickle_carrot|腌胡萝卜|腌|切,发酵|produce_carrot*2,salt*1|2|蔬果|0|vinegar*1
base:dish_pickle_chili|腌辣椒|腌|切,发酵|produce_chili*2,salt*1|2|蔬果|0|vinegar*1
base:dish_stirfry_egg_tomato|番茄炒蛋|炒|切,煎|egg*1,produce_tomato*2|5|肉蛋,蔬果|0|-
base:dish_stirfry_meat_chili|辣椒炒肉|炒|切,煎|meat_raw*1,produce_chili*2|6|肉蛋,蔬果|0|-
base:dish_stirfry_meat_cabbage|甘蓝炒肉|炒|切,煎|meat_raw*1,produce_cabbage*2|6|肉蛋,蔬果|0|-
base:dish_stirfry_tofu_bean|豆腐炒豆|炒|切,煎|tofu*1,produce_bean*2|7|植物蛋白,蔬果|0|-
base:dish_stirfry_fish_leek|葱炒鱼|炒|切,煎|fish_raw*1,produce_leek*2|5|肉蛋,蔬果|0|-
base:dish_skewer_meat_chili|辣椒肉串|串|切,烤|meat_raw*1,produce_chili*1|5|肉蛋,蔬果|0|-
base:dish_skewer_meat_shroom|菇肉串|串|切,烤|meat_raw*1,produce_shroom*1|5|肉蛋,蔬果|0|-
base:dish_skewer_fish_citrus|柑橘鱼串|串|切,烤|fish_raw*1,citrus*1|3|肉蛋,蔬果|0|-";
const MACHINES: [(&str, &str); 8] = [
    ("切", "base:cookware_board"),
    ("煮", "base:cookware_clay_pot"),
    ("煎", "base:cookware_pan"),
    ("烤", "base:cookware_earth_oven"),
    ("榨", "base:cookware_juicer"),
    ("发酵", "base:cookware_ferment_jar"),
    ("蒸", "base:cookware_steamer"),
    ("冻", "base:cookware_icebox"),
];

struct Row {
    id: String,
    name: String,
    craft: String,
    procs: Vec<String>,
    parts: Vec<(String, u8)>,
    satiety: u32,
    groups: Vec<Category>,
    water: bool,
    optional: Vec<(String, u8)>,
}

fn list(s: &str) -> Vec<String> {
    if s == "-" {
        return Vec::new();
    }
    s.split(',').map(str::to_owned).collect()
}

fn counted(s: &str) -> Vec<(String, u8)> {
    list(s)
        .iter()
        .map(|p| {
            let (id, n) = p.split_once('*').unwrap();
            (format!("base:{id}"), n.parse().unwrap())
        })
        .collect()
}

fn rows() -> Vec<Row> {
    TABLE
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            Row {
                id: f[0].into(),
                name: f[1].into(),
                craft: f[2].into(),
                procs: list(f[3]),
                parts: counted(f[4]),
                satiety: f[5].parse().unwrap(),
                groups: list(f[6])
                    .iter()
                    .map(|g| match g.as_str() {
                        "谷物" => Category::Grain,
                        "蔬果" => Category::Produce,
                        "肉蛋" => Category::MeatEgg,
                        "植物蛋白" => Category::PlantProtein,
                        _ => Category::Dairy,
                    })
                    .collect(),
                water: f[7] == "1",
                optional: counted(f[8]),
            }
        })
        .collect()
}

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(s: &Value, id: &str) -> Value {
    let all = s["entries"].as_array().unwrap();
    all.iter().find(|e| e["id"] == id).unwrap().clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let id = |v: &Value| v.as_str().unwrap().to_owned();
    let want: BTreeSet<String> = plan[GROUP].as_array().unwrap().iter().map(id).collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| id(&e["id"]))
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 30);
}

#[test]
fn every_dish_cooks_to_its_listed_name_satiety_and_groups() {
    let all = rows();
    assert_eq!(all.len(), 30);
    assert_eq!(RECIPES.len(), all.len());
    for row in &all {
        let d = cook(&row.id).unwrap_or_else(|e| panic!("{}: {e:?}", row.id));
        assert_eq!(d.name, row.name, "{}", row.id);
        assert_eq!(d.base_satiety, row.satiety, "{}", row.id);
        assert_eq!(d.process_count as usize, row.procs.len(), "{}", row.id);
        let got: BTreeSet<Category> = d.categories.iter().copied().collect();
        assert_eq!(got, row.groups.iter().copied().collect(), "{}", row.id);
        let r = recipe(&row.id).unwrap();
        assert_eq!(r.craft, row.craft);
        assert_eq!(
            r.processes,
            row.procs.iter().map(String::as_str).collect::<Vec<_>>()
        );
        let parts: Vec<(String, u8)> = r.parts.iter().map(|p| (p.0.to_owned(), p.1)).collect();
        assert_eq!(parts, row.parts, "{}", row.id);
        let opt: Vec<(String, u8)> = r.optional.iter().map(|p| (p.0.to_owned(), p.1)).collect();
        assert_eq!(opt, row.optional, "{}", row.id);
        assert_eq!(r.water, row.water, "{}", row.id);
    }
}

#[test]
fn shard_rows_match_the_listed_recipes() {
    let s = shard();
    for row in rows() {
        let e = entry(&s, &row.id);
        assert_eq!(e["kind"], "item");
        assert_eq!(e["tier"], 0);
        assert_eq!(e["provisional"], false);
        assert_eq!(e["fields"]["craft"], row.craft.as_str());
        assert_eq!(e["fields"]["satiety"], row.satiety);
        assert_eq!(e["fields"]["processes"], json!(row.procs));
        let rec = &e["fields"]["recipes"][0];
        let pairs =
            |v: &[(String, u8)]| json!(v.iter().map(|p| json!([p.0, p.1])).collect::<Vec<_>>());
        assert_eq!(rec["inputs"], pairs(&row.parts), "{}", row.id);
        assert_eq!(rec["outputs"], json!([[row.id, 1]]));
        if row.optional.is_empty() {
            assert!(rec.get("optional_inputs").is_none(), "{}", row.id);
        } else {
            assert_eq!(rec["optional_inputs"], pairs(&row.optional), "{}", row.id);
        }
        assert_eq!(
            rec["needs_water"].as_bool().unwrap_or(false),
            row.water,
            "{}",
            row.id
        );
        let machines: Vec<&str> = row
            .procs
            .iter()
            .map(|p| MACHINES.iter().find(|m| m.0 == p).unwrap().1)
            .collect();
        assert_eq!(rec["machines"], json!(machines));
        assert_eq!(machines_needed(recipe(&row.id).unwrap()), machines);
    }
}

#[test]
fn cookware_decides_whether_a_dish_can_be_made() {
    let r = recipe(RECIPES[0].id).unwrap();
    assert_eq!(missing_for(r, &machines_needed(r)), Vec::<String>::new());
    assert_eq!(missing_for(r, &[]).len(), r.processes.len());
    // 电灶只提供煮、煎、烤，不提供切、榨、发酵、蒸、冻。
    let stove = ["base:stove_electric_t1"];
    for row in rows() {
        let r = recipe(&row.id).unwrap();
        let want: Vec<String> = row
            .procs
            .iter()
            .filter(|p| !["煮", "煎", "烤"].contains(&p.as_str()))
            .cloned()
            .collect();
        assert_eq!(missing_for(r, &stove), want, "{}", row.id);
    }
}

#[test]
fn unknown_recipes_and_foreign_extras_are_rejected() {
    assert!(matches!(
        cook("base:dish_missing"),
        Err(CookError::UnknownRecipe(_))
    ));
    let id = RECIPES[0].id;
    assert_eq!(
        cook_with(id, &["base:egg_x"]),
        Err(CookError::NotOptional("base:egg_x".into()))
    );
    let r = recipe(id).unwrap();
    let t = template(r).unwrap();
    let x = ingredient(r.parts[0].0).unwrap();
    let short: Vec<Vec<&_>> = vec![vec![&x; 5]];
    assert!(mw_diet::compose(&t, &short).is_err());
}

#[test]
fn vinegar_changes_the_recipe_book_entry_but_not_satiety() {
    let plain = cook("base:dish_pickle_cucumber").unwrap();
    let sour = cook_with("base:dish_pickle_cucumber", &["base:vinegar"]).unwrap();
    assert_eq!(plain.base_satiety, 2);
    assert_eq!(sour.base_satiety, plain.base_satiety);
    assert_ne!(sour.key, plain.key);
    assert_eq!(sour.categories, plain.categories);
    // 其他菜没有可选配料。
    assert!(cook_with("base:dish_cake_plain", &["base:vinegar"]).is_err());
}

#[test]
fn frozen_desserts_need_the_icebox_and_one_ice_shard() {
    let r = recipe("base:dish_frozen_plain").unwrap();
    assert_eq!(machines_needed(r), vec!["base:cookware_icebox"]);
    assert!(r.parts.contains(&("base:ice_shard", 1)));
    assert_eq!(
        missing_for(r, &["base:cookware_icebox"]),
        Vec::<String>::new()
    );
    assert_eq!(
        missing_for(r, &["base:stove_electric_t1"]),
        vec!["冻".to_owned()]
    );
}
