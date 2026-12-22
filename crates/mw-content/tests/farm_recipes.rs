//! 农业物品机器（锯木台、晾晒架、纺车、织机）的暂定配方：产出或输入未登记的整条跳过，第二产出并入。

use mw_content::shard_items::{farm_byproducts, farm_recipes, SAWMILL_PLANKS};

#[test]
fn farm_recipes_cover_the_registered_items() {
    let (items, _) = mw_content::default_items().unwrap();
    let known = |k: &str| items.id(k).is_some();
    let recipes = farm_recipes(&known);
    // 表里 9 条；晾晒架的草料出饲料，饲料归畜牧包、内容层不登记，跳过一条。
    assert_eq!(recipes.len(), 8);
    let of = |s: &str| recipes.iter().filter(|r| r["station"] == s).count();
    assert_eq!(
        (
            of("sawmill_t1"),
            of("drying_rack"),
            of("spinner"),
            of("loom")
        ),
        (2, 2, 3, 1)
    );
    // 手工设备不耗电，电动设备每 50 毫秒耗一份：锯木台 12 秒 = 240 份。
    let saw = recipes
        .iter()
        .find(|r| r["station"] == "sawmill_t1")
        .unwrap();
    assert_eq!(saw["output"]["count"], SAWMILL_PLANKS);
    assert_eq!(saw["energy"], 12_000 / 50);
    let loom = recipes.iter().find(|r| r["station"] == "loom").unwrap();
    assert_eq!(loom["energy"], 0);
    // 锯木台的锯末是第二产出。
    let side = farm_byproducts(&known);
    assert_eq!(side.len(), 2);
    assert!(side.iter().all(|(_, k, n)| k == "sawdust" && *n == 1));
}
