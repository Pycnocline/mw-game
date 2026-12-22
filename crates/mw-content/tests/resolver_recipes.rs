//! 解析炉蓝图用到的每一种方块和各级取芯钻，生存里都要有配方。名单按蓝图独立列出。

#[test]
fn every_resolver_block_and_core_drill_can_be_crafted() {
    let made: std::collections::BTreeSet<String> = mw_content::endgame_recipes::endgame_recipes()
        .expect("recipes")
        .iter()
        .filter_map(|r| Some(r["output"]["item"].as_str()?.to_owned()))
        .collect();
    let mut wanted: Vec<String> = ["sample_port", "output_port", "medium_in", "medium_out"]
        .map(|p| format!("resolver_{p}"))
        .to_vec();
    for n in 3..=7 {
        for part in ["controller", "shell", "energy_port"] {
            wanted.push(format!("resolver_{part}_t{n}"));
        }
    }
    for k in 1..=3 {
        for ring in ["compress", "lag", "stab"] {
            wanted.push(format!("resolver_{ring}_ring_t{k}"));
        }
    }
    wanted.extend((1..=7).map(|t| format!("core_drill_t{t}")));
    let missing: Vec<_> = wanted.iter().filter(|w| !made.contains(*w)).collect();
    assert!(missing.is_empty(), "没有配方：{missing:?}");
}

/// 同一件东西只能有一条装配配方，否则会盖掉终局分档的用量。
#[test]
fn endgame_recipe_ids_are_unique() {
    let recipes = mw_content::endgame_recipes::endgame_recipes().expect("recipes");
    let mut seen = std::collections::BTreeSet::new();
    for r in &recipes {
        let id = r["id"].as_str().expect("id");
        assert!(seen.insert(id.to_owned()), "配方重复：{id}");
    }
}
