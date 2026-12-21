//! 饮食规则数据项（later）玩法验收：读分片，驱动 `bio_cls_rule_later`。期望值取自登记册说明列。

use mw_crops::bio_cls_rule_later::*;
use mw_crops::bio_misc::DietPreset;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "bio-cls-rule-later";
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let v = shard();
    let e = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    e.unwrap().clone()
}

#[test]
fn shard_ids_equal_plan() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    let v = shard();
    assert_eq!(v["group"], GROUP);
    let have: BTreeSet<String> = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(have.len(), 6);
    for e in v["entries"].as_array().unwrap() {
        assert_eq!(e["kind"], "data");
        assert!(e["tier"].is_null());
        let prov = [
            "base:rule_meal_class",
            "base:rule_nutrient_panel",
            "base:atlas_cuisine",
        ];
        assert_eq!(
            e["provisional"],
            prov.contains(&e["id"].as_str().unwrap()),
            "{e}"
        );
    }
}

#[test]
fn meal_classes_and_eating_time() {
    let want = [
        (0, MealClass::Snack, 800),
        (2, MealClass::Snack, 800),
        (3, MealClass::Light, 1200),
        (5, MealClass::Light, 1200),
        (6, MealClass::Main, 1600),
        (9, MealClass::Main, 1600),
        (10, MealClass::Feast, 2400),
        (14, MealClass::Feast, 2400),
    ];
    for (s, c, ms) in want {
        assert_eq!(meal_class(s), c, "{s}");
        assert_eq!(c.eating_ms(), ms, "{s}");
    }
    // 严格预设：饱足值 8 折算为 6，仍按折算前的 8 分档（正餐，不降为轻食）
    let strict = mw_crops::bio_misc::dish_satiety(DietPreset::Strict, 8);
    assert_eq!(strict, 6);
    assert_eq!(meal_class(8), MealClass::Main);
    let classes = &entry("base:rule_meal_class").fields_classes();
    assert_eq!(classes.len(), 4);
}

trait Fields {
    fn fields_classes(&self) -> Vec<Value>;
}
impl Fields for Value {
    fn fields_classes(&self) -> Vec<Value> {
        self["fields"]["classes"].as_array().unwrap().clone()
    }
}

#[test]
fn hunger_status_five_steps_without_penalty() {
    use HungerStatus::*;
    let s = |cur| hunger_status(DietPreset::Standard, cur, 20).unwrap();
    assert_eq!(s(20), Full);
    assert_eq!(s(19), Peckish);
    assert_eq!(s(15), Peckish);
    assert_eq!(s(14), Hungry);
    assert_eq!(s(10), Hungry);
    assert_eq!(s(9), Starving);
    assert_eq!(s(5), Starving);
    assert_eq!(s(4), Empty);
    assert_eq!(s(0), Empty);
    assert_eq!(hunger_status(DietPreset::Strict, 15, 20), Some(Peckish));
    assert_eq!(hunger_status(DietPreset::Relaxed, 0, 20), None);
    let labels: Vec<&str> = [Full, Peckish, Hungry, Starving, Empty]
        .iter()
        .map(|x| x.label())
        .collect();
    assert_eq!(labels, ["饱", "微饿", "饿", "很饿", "空"]);
    assert!(![Full, Empty].iter().any(|x| x.has_penalty()));
    assert_eq!(entry("base:rule_hunger_status")["fields"]["penalty"], false);
}

#[test]
fn food_tooltip_counts_last_twelve_and_marks_untried() {
    let mut hist: Vec<&str> = vec!["soup"; 3];
    hist.extend(["pie"; 12]);
    // 最近 12 次全是 pie，soup 已滑出窗口但以前吃过
    let t = food_tooltip(DietPreset::Standard, "soup", 6, Some(1), &hist, true);
    assert_eq!(t.tried, Tried::Recent(0));
    let t = food_tooltip(DietPreset::Standard, "pie", 6, Some(0), &hist, true);
    assert_eq!(t.tried, Tried::Recent(12));
    assert_eq!(t.satiety, 6);
    let t = food_tooltip(DietPreset::Strict, "stew", 8, None, &hist, false);
    assert_eq!(t.tried, Tried::Never);
    assert_eq!(t.tried.text(), "尚未尝过");
    assert_eq!(t.satiety, 6);
    assert_eq!(t.nutrient, None);
    assert_eq!(Tried::Recent(2).text(), "最近 12 次吃过 2 次");
}

#[test]
fn nutrient_panel_is_read_only_view() {
    let values = [50, 49, 0, 100];
    let src = [Some("bread"), None, None, Some("milk")];
    let rows = nutrient_panel(values, &src);
    assert!(rows[0].reached && !rows[1].reached && !rows[2].reached && rows[3].reached);
    assert!(rows.iter().all(|r| r.threshold == 50));
    assert_eq!(rows[0].last_source.as_deref(), Some("bread"));
    assert_eq!(rows[1].last_source, None);
    assert_eq!(values, [50, 49, 0, 100]);
    assert_eq!(
        entry("base:rule_nutrient_panel")["fields"]["command_entry"],
        false
    );
}

fn row(name: &str, satiety: u32, nutrient: u8, eaten: u32, enough: bool) -> RecipeRow {
    RecipeRow {
        name: name.to_owned(),
        satiety,
        nutrient,
        eaten,
        enough,
        cooked: eaten > 0,
    }
}

#[test]
fn recipe_view_sorts_and_filters() {
    let rows = vec![
        row("c", 4, 2, 0, true),
        row("a", 8, 0, 5, false),
        row("b", 4, 1, 2, true),
    ];
    let names = |v: Vec<RecipeRow>| v.into_iter().map(|r| r.name).collect::<Vec<_>>();
    assert_eq!(
        names(recipe_view(&rows, SortKey::Name, Filter::All)),
        ["a", "b", "c"]
    );
    assert_eq!(
        names(recipe_view(&rows, SortKey::Satiety, Filter::All)),
        ["b", "c", "a"]
    );
    assert_eq!(
        names(recipe_view(&rows, SortKey::Nutrient, Filter::All)),
        ["a", "b", "c"]
    );
    assert_eq!(
        names(recipe_view(&rows, SortKey::Eaten, Filter::All)),
        ["c", "b", "a"]
    );
    assert_eq!(
        names(recipe_view(&rows, SortKey::Name, Filter::Enough)),
        ["b", "c"]
    );
    assert_eq!(
        names(recipe_view(&rows, SortKey::Name, Filter::NotEnough)),
        ["a"]
    );
    assert_eq!(rows.len(), 3);
}

#[test]
fn atlas_registers_first_time_only_and_ignores_eating_window() {
    let mut a = Atlas::default();
    assert!(a.register("soup"));
    assert!(!a.register("soup"));
    assert!(a.register("pie"));
    assert!(a.is_cooked("soup") && !a.is_cooked("stew"));
    assert_eq!(a.progress(40), (2, 40));
    let e = entry("base:atlas_cuisine");
    assert_eq!(e["fields"]["independent_of_variety_window"], true);
}
