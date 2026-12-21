//! 电力分片燃料发电机与变压器：缺失的分片方块被跳过而不是报错，数值表含燃料发电机与一至七级变压器。
use mw_content::{default_items, Content, CHEM1_JSON, POWER_SHARD_JSON};
use mw_world::Registry;

#[test]
fn table_holds_fuel_generators_and_transformers() {
    let d: serde_json::Value = serde_json::from_str(POWER_SHARD_JSON).unwrap();
    let keys: Vec<_> = d.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "fluid_generators",
            "fluid_recipes",
            "fluids",
            "generators",
            "liquids",
            "machines",
            "transformers"
        ]
    );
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
    // 三档燃烧室是单方块近似的燃料发电机（输出上限取分片的每口 270），让展示世界与玩家有三档电源。
    assert_eq!(
        blocks,
        [
            "base:generator_t2",
            "base:combustion_chamber_controller_t3",
            "base:incinerator_t1",
            "base:waterwheel_t0",
            "base:waterwheel_t1",
            "base:wind_hub"
        ]
    );
}

#[test]
fn a_world_without_shard_blocks_loads_nothing_and_does_not_fail() {
    let (items, recipes) = default_items().unwrap();
    Content::load_power_shard(&items, &recipes, &Registry::new()).unwrap();
}

#[test]
fn fluid_ids_match_the_chemistry_content() {
    // 烧流体发电机按位置取流体编号，列表与化工内容不同就会烧错流体。
    let power: serde_json::Value = serde_json::from_str(POWER_SHARD_JSON).unwrap();
    let chem: serde_json::Value = serde_json::from_str(CHEM1_JSON).unwrap();
    assert_eq!(power["fluids"], chem["fluids"]);
    let gens = power["fluid_generators"].as_array().unwrap();
    let blocks: Vec<_> = gens.iter().map(|g| g["block"].as_str().unwrap()).collect();
    assert_eq!(
        blocks,
        [
            "base:gas_generator_t1",
            "base:gas_generator_t2",
            "base:steam_engine_t0",
            "base:enriched_reactor_controller_t4",
            "base:plasma_turbine_controller_t5"
        ]
    );
}
