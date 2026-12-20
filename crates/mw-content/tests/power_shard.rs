//! 电力分片燃料发电机与变压器：缺失的分片方块被跳过而不是报错，数值表含燃料发电机与一至七级变压器。
use mw_content::{default_items, Content, POWER_SHARD_JSON};
use mw_world::Registry;

#[test]
fn table_holds_fuel_generators_and_transformers() {
    let d: serde_json::Value = serde_json::from_str(POWER_SHARD_JSON).unwrap();
    let keys: Vec<_> = d.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["generators", "transformers"]);
    let trs = d["transformers"].as_array().unwrap();
    assert_eq!(trs.len(), 7);
    for (i, t) in trs.iter().enumerate() {
        assert_eq!(t["block"], format!("base:transformer_t{}", i + 1));
        assert_eq!(t["high_tier"], i + 1);
    }
    let blocks: Vec<_> = d["generators"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["block"].as_str().unwrap())
        .collect();
    assert_eq!(blocks, ["base:generator_t2", "base:incinerator_t1"]);
}

#[test]
fn a_world_without_shard_blocks_loads_nothing_and_does_not_fail() {
    let (items, recipes) = default_items().unwrap();
    Content::load_power_shard(&items, &recipes, &Registry::new()).unwrap();
}
