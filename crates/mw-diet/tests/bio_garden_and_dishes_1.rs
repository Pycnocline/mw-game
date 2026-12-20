//! 野生菜园与基础食材玩法验收：读分片，驱动 `bio_garden_and_dishes_1` 公开接口。
//! 期望值（性状、采摘包数、类别、饱足值、炊具工序）按登记册说明列手工抄录，不取自被测实现。

use mw_diet::bio_garden_and_dishes_1::*;
use mw_diet::{compose, missing_processes, Category, DishTemplate, Fill, Slot};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
/// 标识|名称|类别|饱足值
const TABLE: &str = "base:produce_wheat|麦|谷物|2
base:produce_rye|黑麦|谷物|2
base:produce_rice|稻|谷物|2
base:produce_maize|玉米|谷物|2
base:produce_carrot|胡萝卜|蔬果|1
base:produce_cabbage|甘蓝|蔬果|1
base:produce_potato|薯|蔬果|2
base:produce_bean|豆|蔬果|2
base:produce_pumpkin|南瓜|蔬果|2
base:produce_tomato|番茄|蔬果|1
base:produce_chili|辣椒|蔬果|1
base:produce_melon|甜瓜|蔬果|1
base:produce_berry|浆果|蔬果|1
base:flour_wheat|麦粉|谷物|2
base:flour_rye|黑麦粉|谷物|2
base:flour_rice|米粉|谷物|2
base:flour_maize|玉米粉|谷物|2
base:meat_raw|生肉|肉蛋|3
base:egg|鸡蛋|肉蛋|2
base:milk|鲜奶|乳品|2
base:wild_fruit|野果|蔬果|1";
/// 炊具标识与登记册写明的工序。
const COOKWARE: [(&str, &[&str]); 7] = [
    ("base:cookware_board", &["切"]),
    ("base:cookware_clay_pot", &["煮"]),
    ("base:cookware_pan", &["煎"]),
    ("base:cookware_earth_oven", &["烤"]),
    ("base:cookware_juicer", &["榨"]),
    ("base:cookware_ferment_jar", &["发酵"]),
    ("base:stove_electric_t1", &["煮", "煎", "烤"]),
];

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-garden-and-dishes-1/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(s: &Value, id: &str) -> Value {
    s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

fn category(name: &str) -> Category {
    match name {
        "谷物" => Category::Grain,
        "蔬果" => Category::Produce,
        "肉蛋" => Category::MeatEgg,
        _ => Category::Dairy,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-garden-and-dishes-1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 30);
}

#[test]
fn wild_seed_bag_has_fixed_traits_and_opens_by_equal_weights() {
    let t = WILD_SEED_TRAITS;
    assert_eq!((t.growth, t.yield_, t.resist), (2, 2, 2));
    let table = ["base:crop_wheat", "base:crop_rye", "base:crop_rice"];
    let mut hits = [0u32; 3];
    for roll in 0..300 {
        let bag = open_seed_bag(&table, roll).unwrap();
        assert_eq!(bag.traits, t);
        hits[table.iter().position(|c| *c == bag.crop).unwrap()] += 1;
    }
    assert_eq!(hits, [100, 100, 100]);
    assert!(open_seed_bag(&[], 7).is_none());
    let s = shard();
    let e = entry(&s, SEED_BAG_WILD);
    assert_eq!(e["fields"]["traits"]["growth"], 2);
    assert_eq!(e["fields"]["traits"]["yield"], 2);
    assert_eq!(e["fields"]["traits"]["resist"], 2);
}

#[test]
fn wild_garden_gives_three_bags_each_drawn_from_the_region_table() {
    let table = ["base:crop_a", "base:crop_b", "base:crop_c", "base:crop_d"];
    let bags = pick_wild_garden(&table, [0, 5, 10]).unwrap();
    assert_eq!(
        bags.map(|b| b.crop),
        ["base:crop_a", "base:crop_b", "base:crop_c"]
    );
    assert_eq!(WILD_GARDEN_BAGS, 3);
    assert!(pick_wild_garden(&[], [0, 1, 2]).is_none());
    let e = entry(&shard(), WILD_GARDEN);
    assert_eq!(e["kind"], "block");
    assert_eq!(e["fields"]["picks"]["bags"], 3);
    assert_eq!(e["fields"]["picks"]["weights"], "equal");
}

#[test]
fn ingredients_carry_listed_group_and_satiety() {
    let s = shard();
    let mut n = 0;
    for l in TABLE.lines() {
        let f: Vec<&str> = l.split('|').collect();
        let (id, group, satiety): (&str, &str, u32) = (f[0], f[2], f[3].parse().unwrap());
        let i = ingredient(id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(
            (i.category, i.satiety),
            (Some(category(group)), satiety),
            "{id}"
        );
        assert_eq!(i.label, f[1], "{id}");
        let e = entry(&s, id);
        assert_eq!(e["fields"]["satiety"], satiety, "{id}");
        n += 1;
    }
    assert_eq!(n, INGREDIENTS.len());
    assert!(ingredient("base:unknown").is_none());
}

#[test]
fn flour_follows_only_the_listed_sources() {
    assert_eq!(flour_of("base:produce_wheat"), Some("base:flour_wheat"));
    assert_eq!(flour_of("base:produce_rice"), Some("base:flour_rice"));
    assert_eq!(flour_of("base:produce_rye"), None);
    let s = shard();
    assert_eq!(
        entry(&s, "base:flour_wheat")["fields"]["from"],
        "base:produce_wheat"
    );
    assert_eq!(
        entry(&s, "base:flour_rice")["fields"]["from"],
        "base:produce_rice"
    );
}

#[test]
fn cookware_provides_listed_processes_and_stove_covers_three() {
    let s = shard();
    for (id, procs) in COOKWARE {
        assert_eq!(cookware_processes(id).unwrap(), procs, "{id}");
        assert_eq!(
            entry(&s, id)["fields"]["provides"],
            serde_json::json!(procs)
        );
    }
    assert!(cookware_processes("base:flour_wheat").is_none());
    assert_eq!(cookware_consumed("base:cookware_board"), Some(false));
    assert_eq!(cookware_consumed("base:cookware_pan"), None);
    assert_eq!(entry(&s, STOVE_ELECTRIC)["tier"], STOVE_TIER);
    let got = processes_of(&["base:stove_electric_t1"]);
    assert_eq!(
        got,
        BTreeSet::from(["煮".to_owned(), "煎".into(), "烤".into()])
    );
    let both = processes_of(&["base:cookware_board", "base:stove_electric_t1"]);
    assert_eq!(both.len(), 4);
}

#[test]
fn registered_ingredients_cook_into_a_two_step_dish() {
    // 2 份浆果（各 1）加 1 份生肉（3）：总 5，煮和切两道工序，5 * 130 / 100 = 6。
    let t = DishTemplate {
        key: "stew".into(),
        processes: vec!["切".into(), "煮".into()],
        slots: vec![
            Slot {
                fill: Fill::Cat(Category::Produce),
                min: 2,
                max: 2,
            },
            Slot {
                fill: Fill::Cat(Category::MeatEgg),
                min: 1,
                max: 1,
            },
        ],
        name: "炖".into(),
        name_empty: None,
    };
    let berry = ingredient("base:produce_berry").unwrap();
    let meat = ingredient("base:meat_raw").unwrap();
    let dish = compose(&t, &[vec![&berry, &berry], vec![&meat]]).unwrap();
    assert_eq!(dish.base_satiety, 6);
    let have = processes_of(&["base:cookware_board"]);
    assert_eq!(missing_processes(&t, &have), ["煮"]);
}
