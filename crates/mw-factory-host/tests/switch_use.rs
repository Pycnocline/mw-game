//! 右键线路开关：第一次断开，第二次接通，并给出提示；别的方块不响应。

use mw_factory_host::FactoryState;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

#[test]
fn clicking_a_switch_opens_and_closes_it() {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let switch = reg.lookup("base:grid_switch").expect("switch block");
    let mut world = World::new();
    let at = BlockPos::new(1, 1, 1);
    world.insert_chunk(at.chunk(), Chunk::filled(AIR));
    world.set_block(at, switch);
    let events = world.drain_events();
    state.industry.apply(&world, &events);
    let ind = &mut state.industry;
    assert!(ind.usable(at));
    assert!(!ind.usable(BlockPos::new(5, 5, 5)));
    assert!(ind.use_block(at));
    assert_eq!(ind.take_notice(), Some("play.factory.switch.open"));
    assert!(ind.shop.factory.cables.switch_open(at));
    assert!(ind.use_block(at));
    assert_eq!(ind.take_notice(), Some("play.factory.switch.closed"));
    assert!(!ind.shop.factory.cables.switch_open(at));
}

#[test]
fn clicking_a_creative_source_steps_its_tier_around() {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let source = reg.lookup("base:creative_source").expect("creative source");
    let mut world = World::new();
    let at = BlockPos::new(1, 1, 1);
    world.insert_chunk(at.chunk(), Chunk::filled(AIR));
    world.set_block(at, source);
    let events = world.drain_events();
    state.industry.apply(&world, &events);
    let ind = &mut state.industry;
    assert!(ind.usable(at));
    // 默认四档：点一下到五档，再点三下到零档（五、六、七、零）。
    assert_eq!(ind.shop.factory.power.creative_tier(at), Some(4));
    assert!(ind.use_block(at));
    assert_eq!(ind.take_notice(), Some("play.factory.creative.t5"));
    for _ in 0..3 {
        assert!(ind.use_block(at));
    }
    assert_eq!(ind.take_notice(), Some("play.factory.creative.t0"));
    assert_eq!(ind.shop.factory.power.creative_tier(at), Some(0));
}

#[test]
fn clicking_a_one_way_valve_flips_it() {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let valve = reg.lookup("base:grid_diode").expect("valve block");
    let mut world = World::new();
    let at = BlockPos::new(1, 1, 1);
    world.insert_chunk(at.chunk(), Chunk::filled(AIR));
    world.set_block(at, valve);
    let events = world.drain_events();
    state.industry.apply(&world, &events);
    let ind = &mut state.industry;
    assert!(ind.usable(at));
    assert!(ind.use_block(at));
    assert_eq!(ind.take_notice(), Some("play.factory.diode.flipped"));
    assert!(ind.shop.factory.cables.diode_flipped(at));
    assert!(ind.use_block(at));
    assert_eq!(ind.take_notice(), Some("play.factory.diode.default"));
}

#[test]
fn a_grid_meter_opens_a_window_with_only_a_reading() {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let meter = reg.lookup("base:grid_meter").expect("meter block");
    let mut world = World::new();
    let at = BlockPos::new(1, 1, 1);
    world.insert_chunk(at.chunk(), Chunk::filled(AIR));
    world.set_block(at, meter);
    let events = world.drain_events();
    state.industry.apply(&world, &events);
    assert!(state.industry.is_meter(at));
    let window = state.machine_window(at, 7).expect("window");
    assert_eq!(window.meter.map(|m| m.power), Some(0));
    assert!(window.inputs.is_empty() && window.recipes.is_empty());
    let back = mw_factory_host::MachineWindow::decode(&window.encode()).unwrap();
    assert_eq!(back, window);
}
