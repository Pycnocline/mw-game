//! 蜂巢离心机（一档）配方：从分片读取，产出缺失的配方整条跳过，第二产出并入机器配方。

use mw_content::shard_items::{comb_byproducts, comb_recipes, COMB_STATION};

#[test]
fn comb_recipes_follow_the_shard() {
    let (items, _) = mw_content::default_items().unwrap();
    let known = |k: &str| items.id(k).is_some();
    let recipes = comb_recipes(&known);
    // 分片 17 条；乳白蜂巢产鲜奶、油润蜂巢产植物油、酒香蜂巢产乙醇，这三种产出尚未登记。
    assert_eq!(recipes.len(), 14);
    let ids: Vec<&str> = recipes.iter().map(|r| r["id"].as_str().unwrap()).collect();
    for skipped in ["comb_milk", "comb_oil", "comb_ferment"] {
        assert!(!ids
            .iter()
            .any(|i| i.ends_with(&skipped["comb_".len()..]) && i.contains(skipped)));
    }
    assert!(recipes.iter().all(|r| r["station"] == COMB_STATION));
    // 霜晶蜂巢：冰屑 8，蜂蜡 1。
    let frost = recipes
        .iter()
        .find(|r| r["inputs"][0]["item"] == "comb_frost")
        .unwrap();
    assert_eq!(frost["output"]["item"], "ice_shard");
    assert_eq!(frost["output"]["count"], 8);
    // 第二产出：14 条里 11 条带蜂蜡或蜂胶（蜡质与三种彩蜂巢只有一个产出）。
    let side = comb_byproducts(&known);
    assert_eq!(side.len(), 14 - 4);
    assert!(side
        .iter()
        .any(|(id, k, n)| id.ends_with("frost") && k == "beeswax" && *n == 1));
}
