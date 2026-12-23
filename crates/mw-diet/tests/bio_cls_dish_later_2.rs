//! 串、夹饼、薄饼、饭、煎豆腐、沙拉、酿、汤、糖点与笋包玩法验收：读分片，驱动 `bio_cls_dish_later_2` 公开接口。
//! 期望值（名称、做法、工序、份数、饱足、类别）按登记册说明列手工抄录，不取自被测实现。

#[macro_use]
mod dish_kit;

use mw_diet::bio_cls_dish_later_2::*;
use mw_diet::Category;
use serde_json::{json, Value};
use std::collections::BTreeSet;

cls_dish_tests!();

const GROUP: &str = "bio-cls-dish-later-2";
/// 标识|名称|做法|工序|食材*份数|饱足|类别|加水|可选配料
const TABLE: &str = "base:dish_skewer_tofu_leek|葱豆腐串|串|切,烤|tofu*1,produce_leek*1|3|植物蛋白,蔬果|0|-
base:dish_burger_meat|肉夹饼|夹|切,煎,烤|flour_wheat*2,raw_meat*1,produce_cabbage*1|11|谷物,肉蛋,蔬果|0|-
base:dish_burger_egg|蛋夹饼|夹|切,煎,烤|flour_wheat*2,egg*1,produce_cabbage*1|10|谷物,肉蛋,蔬果|0|-
base:dish_burger_meat_cheese|奶酪肉夹饼|夹|切,煎,烤|flour_wheat*2,raw_meat*1,produce_cabbage*1,cheese*1|15|谷物,肉蛋,蔬果,乳品|0|-
base:dish_burger_tofu|豆腐夹饼|夹|切,煎,烤|flour_wheat*2,tofu*1,produce_cabbage*1|10|谷物,植物蛋白,蔬果|0|-
base:dish_flatbread_cheese|奶酪薄饼|薄饼|切,烤|flour_wheat*2,produce_tomato*1,cheese*1|10|谷物,蔬果,乳品|0|-
base:dish_flatbread_meat|肉薄饼|薄饼|切,烤|flour_wheat*2,produce_tomato*1,cheese*1,raw_meat*1|14|谷物,蔬果,乳品,肉蛋|0|-
base:dish_flatbread_shroom|菇薄饼|薄饼|切,烤|flour_wheat*2,produce_tomato*1,cheese*1,produce_shroom*1|11|谷物,蔬果,乳品|0|-
base:dish_rice_egg_leek|蛋葱炒饭|饭|煮,煎|produce_rice*2,egg*1,produce_leek*1|9|谷物,肉蛋,蔬果|0|-
base:dish_rice_meat|肉炒饭|饭|煮,煎|produce_rice*2,raw_meat*1|9|谷物,肉蛋|0|-
base:dish_rice_bean|豆饭|饭|煮,煎|produce_rice*2,produce_bean*1|7|谷物,蔬果|0|-
base:dish_rice_fish|鱼饭|饭|煮,煎|produce_rice*2,fish_raw*1|7|谷物,肉蛋|0|-
base:dish_fry_tofu|煎豆腐|煎|煎|tofu*1|2|植物蛋白|0|-
base:dish_fry_tofu_chili|辣椒煎豆腐|煎|煎|tofu*1,produce_chili*1|3|植物蛋白,蔬果|0|-
base:dish_salad_berry_fruit|果拼|沙拉|切|berry*1,wild_fruit*1|2|蔬果|0|-
base:dish_salad_citrus_nut|柑橘坚果拌|沙拉|切|citrus*1,nut*1|3|蔬果|0|-
base:dish_brew_grape|葡萄酒|酿|发酵|produce_grape*2|2|蔬果|0|-
base:dish_brew_hops|酒花麦酒|酿|发酵|produce_barley*2,produce_hops*1|4|谷物|0|-
base:dish_soup_bamboo|竹笋汤|汤|切,煮|produce_bamboo*2|2|蔬果|1|-
base:dish_soup_cactus|仙人掌汤|汤|切,煮|produce_cactus*2|2|蔬果|1|-
base:dish_sweet_grape|葡萄蜜饯|糖点|煮|sugar*1,dried_grape*1|2|蔬果|0|-
base:dish_sweet_citrus|柑橘蜜饯|糖点|煮|sugar*1,citrus*1|2|蔬果|0|-
base:dish_sweet_nut|坚果糖|糖点|煮|sugar*1,nut*1|3|蔬果|0|-
base:dish_steam_wheat_bamboo|笋包|蒸点|切,蒸|flour_wheat*2,produce_bamboo*1|6|谷物,蔬果|0|-
base:dish_soup_pumpkin|南瓜汤|汤|切,煮|produce_pumpkin*2|5|蔬果|1|-
base:dish_soup_potato|薯汤|汤|切,煮|produce_potato*2|5|蔬果|1|-
base:dish_soup_tomato|番茄汤|汤|切,煮|produce_tomato*2|2|蔬果|1|-
base:dish_soup_shroom|菇汤|汤|切,煮|produce_shroom*2|2|蔬果|1|-
base:dish_salad_tomato_cabbage|番茄甘蓝拌|沙拉|切|produce_tomato*1,produce_cabbage*1|2|蔬果|0|-
base:dish_salad_carrot_leek|胡萝卜葱拌|沙拉|切|produce_carrot*1,produce_leek*1|2|蔬果|0|-";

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
