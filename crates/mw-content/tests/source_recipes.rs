//! 终局压缩用的原料都要有做法。清单按致密核分片的十三种材料手写，不从被测配方表推出。

use mw_content::shard_items::source_recipes;

#[test]
fn every_absorbed_material_without_a_drop_has_a_source() {
    let recipes = source_recipes(&|_| true);
    let makes = |key: &str| {
        recipes
            .iter()
            .any(|r| r["output"]["item"].as_str() == Some(key))
    };
    // 铁、铜已有熔炼，玄武岩粉在终局配方里，赤晶靠开采掉落。
    for key in [
        "ingot_tin",
        "ingot_zinc",
        "ingot_nickel",
        "ingot_lead",
        "ingot_gold",
        "powder_coal",
        "powder_sulfur",
        "powder_quartz",
        "powder_resin",
        "boule_quartz",
        "tube_resin",
    ] {
        assert!(makes(key), "{key} 没有来源");
    }
}

#[test]
fn missing_items_skip_their_recipes() {
    assert!(source_recipes(&|key| key != "tin_ore")
        .iter()
        .all(|r| r["inputs"][0]["item"] != "tin_ore"));
}
