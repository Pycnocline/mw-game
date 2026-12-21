//! 机器配方公开接口：默认配方、下发锁定、回到自动与拒绝不属于这台机器的配方。
use mw_factory_host::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const AT: BlockPos = BlockPos::new(3, 4, 3);

fn site() -> Industry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(AT, reg.lookup("base:former_t1").unwrap());
    let events = world.drain_events();
    ind.shop.factory.on_events(&world, &events);
    ind
}

#[test]
fn default_pin_auto_and_reject() {
    let mut ind = site();
    let gear = ind.default_recipe(AT, "base:iron_ingot").unwrap();
    assert!(ind.machine_recipe_options(AT).contains(&gear));
    assert_eq!(ind.machine_recipe(AT), None);
    let tube = ind
        .machine_recipe_options(AT)
        .into_iter()
        .find(|&r| r != gear && ind.default_recipe(AT, "iron_ingot") == Some(gear))
        .unwrap();
    ind.set_machine_recipe(AT, Some(tube)).unwrap();
    assert_eq!(ind.machine_recipe(AT), Some(tube));
    ind.set_machine_recipe(AT, None).unwrap();
    assert_eq!(ind.machine_recipe(AT), None);
    assert!(ind.set_machine_recipe(AT, Some(u32::MAX)).is_err());
    assert!(ind
        .set_machine_recipe(BlockPos::new(9, 9, 9), None)
        .is_err());
    assert_eq!(ind.default_recipe(AT, "no_such_item"), None);
}
