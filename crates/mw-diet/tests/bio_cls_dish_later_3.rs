//! 沙拉、粥、面、派、糖点、蒸点、酿与煎鱼玩法验收：读分片，驱动 `bio_cls_dish_later_3` 公开接口。
//! 期望值（名称、做法、工序、份数、饱足、类别）按登记册说明列手工抄录，不取自被测实现。

use mw_diet::bio_cls_dish_later_3::*;
use mw_diet::Category;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "bio-cls-dish-later-3";
/// 标识|名称|做法|工序|食材*份数|饱足|类别|加水|可选配料
const TABLE: &str =
    "base:dish_salad_bean_potato|豆薯拌|沙拉|切|produce_bean*1,produce_potato*1|4|蔬果|0|-
base:dish_porridge_rice|稻粥|粥|煮|produce_rice*2|4|谷物|1|-
base:dish_porridge_rice_berry|稻浆果粥|粥|煮|produce_rice*2,produce_berry*1|5|谷物,蔬果|1|-
base:dish_porridge_maize_milk|玉米奶粥|粥|煮|produce_maize*2,milk*1|6|谷物,乳品|1|-
base:dish_porridge_barley|大麦粥|粥|煮|produce_barley*2|4|谷物|1|-
base:dish_noodle_wheat|麦面|面|切,煮|flour_wheat*2|5|谷物|1|-
base:dish_noodle_wheat_egg|蛋面|面|切,煮|flour_wheat*2,egg*1|7|谷物,肉蛋|1|-
base:dish_noodle_wheat_meat|肉面|面|切,煮|flour_wheat*2,meat_raw*1|9|谷物,肉蛋|1|-
base:dish_noodle_rye_tomato|番茄黑麦面|面|切,煮|flour_rye*2,produce_tomato*1|6|谷物,蔬果|1|-
base:dish_pie_wheat_berry|浆果派|派|切,烤|flour_wheat*2,produce_berry*2|7|谷物,蔬果|0|-
base:dish_pie_wheat_pumpkin|南瓜派|派|切,烤|flour_wheat*2,produce_pumpkin*2|10|谷物,蔬果|0|-
base:dish_pie_wheat_fruit|野果派|派|切,烤|flour_wheat*2,wild_fruit*2|7|谷物,蔬果|0|-
base:dish_pie_maize_pumpkin|玉米南瓜派|派|切,烤|flour_maize*2,produce_pumpkin*2|10|谷物,蔬果|0|-
base:dish_sweet_berry|浆果蜜饯|糖点|煮|sugar*1,produce_berry*1|2|蔬果|0|-
base:dish_sweet_melon|甜瓜蜜饯|糖点|煮|sugar*1,produce_melon*1|2|蔬果|0|-
base:dish_sweet_pumpkin|南瓜糖|糖点|煮|sugar*1,produce_pumpkin*1|3|蔬果|0|-
base:dish_sweet_fruit|野果糖|糖点|煮|sugar*1,wild_fruit*1|2|蔬果|0|-
base:dish_steam_wheat|馒头|蒸点|蒸|flour_wheat*2|4|谷物|0|-
base:dish_steam_wheat_meat|肉包|蒸点|切,蒸|flour_wheat*2,meat_raw*1|9|谷物,肉蛋|0|-
base:dish_steam_rice_bean|豆沙团|蒸点|切,蒸|flour_rice*2,produce_bean*1|7|谷物,蔬果|0|-
base:dish_brew_honey|蜜酒|酿|发酵|honey*1|2|-|1|-
base:dish_brew_berry|果酒|酿|发酵|produce_berry*2|2|蔬果|0|-
base:dish_brew_barley|麦酒|酿|发酵|produce_barley*2|4|谷物|0|-
base:dish_fry_fish|煎鱼|煎|煎|fish_raw*1|2|肉蛋|0|-
base:dish_fry_fish_tomato|番茄煎鱼|煎|煎|fish_raw*1,produce_tomato*1|3|肉蛋,蔬果|0|-";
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
    assert_eq!(want.len(), 25);
}

#[test]
fn every_dish_cooks_to_its_listed_name_satiety_and_groups() {
    let all = rows();
    assert_eq!(all.len(), 25);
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
