//! 右键远程输电站：先点一端再点另一端配对，点已配对的站拆开，点同一座取消选择。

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
fn two_clicks_pair_two_stations_and_a_click_on_a_pair_cuts_it() {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let station = reg
        .lookup("base:remote_station")
        .expect("remote station block");
    let mut world = World::new();
    let (a, b, c) = (
        BlockPos::new(1, 1, 1),
        BlockPos::new(1_001, 1, 1),
        BlockPos::new(2_001, 1, 1),
    );
    for p in [a, b, c] {
        world.insert_chunk(p.chunk(), Chunk::filled(AIR));
        world.set_block(p, station);
    }
    let events = world.drain_events();
    state.industry.apply(&world, &events);
    let ind = &mut state.industry;
    assert!(ind.usable(a));
    assert!(!ind.usable(BlockPos::new(5, 5, 5)));
    // 点 a 选中，再点 a 取消，什么都没配。
    assert!(ind.use_block(a));
    assert_eq!(ind.take_notice(), Some("play.factory.remote.selected"));
    assert!(ind.use_block(a));
    assert_eq!(ind.take_notice(), Some("play.factory.remote.cancelled"));
    assert!(ind.shop.factory.cables.remote_pairs().is_empty());
    // a、b 配对。
    assert!(ind.use_block(a));
    assert!(ind.use_block(b));
    assert_eq!(ind.take_notice(), Some("play.factory.remote.paired"));
    assert_eq!(ind.shop.factory.cables.remote_pairs(), vec![(a, b)]);
    // 点已配对的 b：拆开；c 之后与 a 配对。
    assert!(ind.use_block(b));
    assert_eq!(ind.take_notice(), Some("play.factory.remote.unpaired"));
    assert!(ind.shop.factory.cables.remote_pairs().is_empty());
    assert!(ind.use_block(c));
    assert!(ind.use_block(a));
    assert_eq!(
        state.industry.shop.factory.cables.remote_pairs(),
        vec![(a, c)]
    );
}
