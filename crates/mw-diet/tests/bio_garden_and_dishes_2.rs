//! 炖菜、煎菜与基础饼玩法验收：读分片，驱动 `bio_garden_and_dishes_2` 公开接口。
//! 期望值（名称、做法、工序、份数、饱足、类别）按登记册说明列手工抄录，不取自被测实现。

#[macro_use]
mod dish_kit;

use mw_diet::bio_garden_and_dishes_2::*;
use mw_diet::{Category, ComposeError};
use serde_json::Value;
use std::collections::BTreeSet;

garden_dish_tests!();
/// 标识|名称|做法|工序|食材*份数|饱足|类别
const TABLE: &str = "base:dish_stew_berry_meat|浆果炖肉|炖|切,煮|berry*2,raw_meat*1|6|蔬果,肉蛋
base:dish_stew_berry_egg|浆果炖鸡蛋|炖|切,煮|berry*2,egg*1|5|蔬果,肉蛋
base:dish_stew_carrot_meat|胡萝卜炖肉|炖|切,煮|produce_carrot*2,raw_meat*1|6|蔬果,肉蛋
base:dish_stew_carrot_egg|胡萝卜炖鸡蛋|炖|切,煮|produce_carrot*2,egg*1|5|蔬果,肉蛋
base:dish_stew_cabbage_meat|甘蓝炖肉|炖|切,煮|produce_cabbage*2,raw_meat*1|6|蔬果,肉蛋
base:dish_stew_cabbage_egg|甘蓝炖鸡蛋|炖|切,煮|produce_cabbage*2,egg*1|5|蔬果,肉蛋
base:dish_stew_potato_meat|薯炖肉|炖|切,煮|produce_potato*2,raw_meat*1|9|蔬果,肉蛋
base:dish_stew_potato_egg|薯炖鸡蛋|炖|切,煮|produce_potato*2,egg*1|7|蔬果,肉蛋
base:dish_stew_bean_meat|豆炖肉|炖|切,煮|produce_bean*2,raw_meat*1|9|蔬果,肉蛋
base:dish_stew_bean_egg|豆炖鸡蛋|炖|切,煮|produce_bean*2,egg*1|7|蔬果,肉蛋
base:dish_stew_pumpkin_meat|南瓜炖肉|炖|切,煮|produce_pumpkin*2,raw_meat*1|9|蔬果,肉蛋
base:dish_stew_pumpkin_egg|南瓜炖鸡蛋|炖|切,煮|produce_pumpkin*2,egg*1|7|蔬果,肉蛋
base:dish_stew_tomato_meat|番茄炖肉|炖|切,煮|produce_tomato*2,raw_meat*1|6|蔬果,肉蛋
base:dish_stew_tomato_egg|番茄炖鸡蛋|炖|切,煮|produce_tomato*2,egg*1|5|蔬果,肉蛋
base:dish_stew_chili_meat|辣椒炖肉|炖|切,煮|produce_chili*2,raw_meat*1|6|蔬果,肉蛋
base:dish_stew_chili_egg|辣椒炖鸡蛋|炖|切,煮|produce_chili*2,egg*1|5|蔬果,肉蛋
base:dish_stew_melon_meat|甜瓜炖肉|炖|切,煮|produce_melon*2,raw_meat*1|6|蔬果,肉蛋
base:dish_stew_melon_egg|甜瓜炖鸡蛋|炖|切,煮|produce_melon*2,egg*1|5|蔬果,肉蛋
base:dish_fry_meat|煎肉|煎|煎|raw_meat*1|3|肉蛋
base:dish_fry_egg|煎鸡蛋|煎|煎|egg*1|2|肉蛋
base:dish_fry_tomato_meat|番茄煎肉|煎|煎|raw_meat*1,produce_tomato*1|4|肉蛋,蔬果
base:dish_fry_tomato_egg|番茄煎鸡蛋|煎|煎|egg*1,produce_tomato*1|3|肉蛋,蔬果
base:dish_fry_chili_meat|辣椒煎肉|煎|煎|raw_meat*1,produce_chili*1|4|肉蛋,蔬果
base:dish_fry_chili_egg|辣椒煎鸡蛋|煎|煎|egg*1,produce_chili*1|3|肉蛋,蔬果
base:dish_fry_bean_meat|豆煎肉|煎|煎|raw_meat*1,produce_bean*1|5|肉蛋,蔬果
base:dish_fry_bean_egg|豆煎鸡蛋|煎|煎|egg*1,produce_bean*1|4|肉蛋,蔬果
base:dish_fry_potato_meat|薯煎肉|煎|煎|raw_meat*1,produce_potato*1|5|肉蛋,蔬果
base:dish_fry_potato_egg|薯煎鸡蛋|煎|煎|egg*1,produce_potato*1|4|肉蛋,蔬果
base:dish_bake_wheat|烤饼|饼|烤|flour_wheat*2|4|谷物
base:dish_bake_wheat_berry|浆果饼|饼|烤|flour_wheat*2,berry*1|5|谷物,蔬果";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-garden-and-dishes-2/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-garden-and-dishes-2"]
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
    }
}

#[test]
fn cookware_decides_whether_a_dish_can_be_made() {
    let r = recipe("base:dish_stew_berry_meat").unwrap();
    let need: Vec<&str> = machines_needed(r);
    assert_eq!(missing_for(r, &need), Vec::<String>::new());
    assert_eq!(missing_for(r, &[]).len(), r.processes.len());
    // 电灶只提供煮、煎、烤，不提供切、榨、发酵。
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
fn wrong_inputs_and_unknown_recipes_are_rejected() {
    assert!(matches!(
        cook("base:dish_missing"),
        Err(CookError::UnknownRecipe(_))
    ));
    let r = recipe("base:dish_stew_berry_meat").unwrap();
    let t = template(r).unwrap();
    let x = ingredient(r.parts[0].0).unwrap();
    let picks: Vec<Vec<&_>> = r.parts.iter().map(|p| vec![&x; usize::from(p.1)]).collect();
    if r.parts.len() > 1 {
        assert!(matches!(
            mw_diet::compose(&t, &picks),
            Err(ComposeError::WrongCategory { slot: 1, .. })
        ));
    }
    let short: Vec<Vec<&_>> = vec![vec![&x]];
    assert!(matches!(
        mw_diet::compose(&t, &short),
        Err(ComposeError::SlotCount { .. })
    ));
}
