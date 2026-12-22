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
            "bus",
            "cables",
            "diodes",
            "fluid_generators",
            "fluid_recipes",
            "fluids",
            "gearboxes",
            "generators",
            "liquids",
            "machines",
            "shafts",
            "transformers"
        ]
    );
    // 能量口：一至七级、宽 1、2、4 共 21 个，上限为该级额定功率 10×3^级 乘宽度。
    // 另有线缆支架、分线盒、线路开关与电网计量表四件输电部件，不算口。
    let all = d["cables"].as_array().unwrap();
    assert_eq!(all.len(), 21 + 4);
    let ports: Vec<_> = all
        .iter()
        .filter(|c| c["block"].as_str().unwrap().contains("energy_port"))
        .collect();
    assert_eq!(ports.len(), 21);
    let p = ports
        .iter()
        .find(|c| c["block"] == "base:energy_port_t3_w2")
        .unwrap();
    assert_eq!(
        (p["tier"].as_u64(), p["capacity"].as_u64()),
        (Some(3), Some(540))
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
            "base:wind_hub",
            "base:hand_crank_t0",
            "base:creative_source"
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
            "base:steam_engine_t1",
            "base:steam_engine_t2",
            "base:enriched_reactor_controller_t4",
            "base:plasma_turbine_controller_t5",
            "base:fuel_cell_controller_t3"
        ]
    );
}

#[test]
fn bus_blocks_register_when_the_world_has_them() {
    use mw_machine::{Factory, Plant};
    use mw_power::{FlowAllocator, Grid, GridSpec};
    use mw_world::{BlockDef, BlockRegistry};
    let names = [
        "base:busbar_t4",
        "base:busbar_relay_t6",
        "base:busbar_terminal_t3",
        "base:remote_station",
    ];
    let mut reg = Registry::new();
    for (i, n) in names.iter().enumerate() {
        reg.register(BlockDef::solid(n, i as u32 + 1)).unwrap();
    }
    let (items, recipes) = default_items().unwrap();
    let content = Content::load_power_shard(&items, &recipes, &reg).unwrap();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    content.install(&mut factory);
    for n in names {
        assert!(factory.cables.is_bus(reg.lookup(n).unwrap()), "{n}");
    }
}
