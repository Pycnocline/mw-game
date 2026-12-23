//! 沙拉、粥、面、派、糖点、蒸点、酿与煎鱼玩法验收：读分片，驱动 `bio_cls_dish_later_3` 公开接口。
//! 期望值（名称、做法、工序、份数、饱足、类别）按登记册说明列手工抄录，不取自被测实现。

#[macro_use]
mod dish_kit;

use mw_diet::bio_cls_dish_later_3::*;
use mw_diet::Category;
use serde_json::{json, Value};
use std::collections::BTreeSet;

cls_dish_tests!();

const GROUP: &str = "bio-cls-dish-later-3";
/// 标识|名称|做法|工序|食材*份数|饱足|类别|加水|可选配料
const TABLE: &str =
    "base:dish_salad_bean_potato|豆薯拌|沙拉|切|produce_bean*1,produce_potato*1|4|蔬果|0|-
base:dish_porridge_rice|稻粥|粥|煮|produce_rice*2|4|谷物|1|-
base:dish_porridge_rice_berry|稻浆果粥|粥|煮|produce_rice*2,berry*1|5|谷物,蔬果|1|-
base:dish_porridge_maize_milk|玉米奶粥|粥|煮|produce_maize*2,milk*1|6|谷物,乳品|1|-
base:dish_porridge_barley|大麦粥|粥|煮|produce_barley*2|4|谷物|1|-
base:dish_noodle_wheat|麦面|面|切,煮|flour_wheat*2|5|谷物|1|-
base:dish_noodle_wheat_egg|蛋面|面|切,煮|flour_wheat*2,egg*1|7|谷物,肉蛋|1|-
base:dish_noodle_wheat_meat|肉面|面|切,煮|flour_wheat*2,raw_meat*1|9|谷物,肉蛋|1|-
base:dish_noodle_rye_tomato|番茄黑麦面|面|切,煮|flour_rye*2,produce_tomato*1|6|谷物,蔬果|1|-
base:dish_pie_wheat_berry|浆果派|派|切,烤|flour_wheat*2,berry*2|7|谷物,蔬果|0|-
base:dish_pie_wheat_pumpkin|南瓜派|派|切,烤|flour_wheat*2,produce_pumpkin*2|10|谷物,蔬果|0|-
base:dish_pie_wheat_fruit|野果派|派|切,烤|flour_wheat*2,wild_fruit*2|7|谷物,蔬果|0|-
base:dish_pie_maize_pumpkin|玉米南瓜派|派|切,烤|flour_maize*2,produce_pumpkin*2|10|谷物,蔬果|0|-
base:dish_sweet_berry|浆果蜜饯|糖点|煮|sugar*1,berry*1|2|蔬果|0|-
base:dish_sweet_melon|甜瓜蜜饯|糖点|煮|sugar*1,produce_melon*1|2|蔬果|0|-
base:dish_sweet_pumpkin|南瓜糖|糖点|煮|sugar*1,produce_pumpkin*1|3|蔬果|0|-
base:dish_sweet_fruit|野果糖|糖点|煮|sugar*1,wild_fruit*1|2|蔬果|0|-
base:dish_steam_wheat|馒头|蒸点|蒸|flour_wheat*2|4|谷物|0|-
base:dish_steam_wheat_meat|肉包|蒸点|切,蒸|flour_wheat*2,raw_meat*1|9|谷物,肉蛋|0|-
base:dish_steam_rice_bean|豆沙团|蒸点|切,蒸|flour_rice*2,produce_bean*1|7|谷物,蔬果|0|-
base:dish_brew_honey|蜜酒|酿|发酵|honey*1|2|-|1|-
base:dish_brew_berry|果酒|酿|发酵|berry*2|2|蔬果|0|-
base:dish_brew_barley|麦酒|酿|发酵|produce_barley*2|4|谷物|0|-
base:dish_fry_fish|煎鱼|煎|煎|fish_raw*1|2|肉蛋|0|-
base:dish_fry_fish_tomato|番茄煎鱼|煎|煎|fish_raw*1,produce_tomato*1|3|肉蛋,蔬果|0|-";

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
