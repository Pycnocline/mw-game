//! 冶炼炉物料状态域：旧存档没有这个域，只读热力域也能成功；坏数据整体拒绝。
use mw_machine::{Factory, Plant};
use mw_mod_machine::ThermalSite;
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World};

fn site() -> ThermalSite {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:smelter_controller_t1", 1))
        .unwrap();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    let mut thermal = ThermalSite::install(&mut factory, &reg);
    let mut world = World::new();
    let pos = BlockPos::new(1, 1, 1);
    world.insert_chunk(pos.chunk(), Chunk::default());
    world.drain_events();
    world.set_block(pos, reg.lookup("base:smelter_controller_t1").unwrap());
    let events = world.drain_events();
    thermal.apply(&mut factory, &world, &events, |_| false);
    thermal
}

#[test]
fn the_thermal_domain_alone_loads_an_old_save_and_the_item_domain_is_strict() {
    // 旧版本只写热力域：新站点读它成功，物料域缺失时没有在制货物。
    let thermal = site().save(0);
    let mut fresh = site();
    fresh.load(&thermal, 0).unwrap();
    // 新版本写出的空物料域（版本 1、0 条）可读回；坏版本、残缺、多余字节都拒绝。
    let io = fresh.save_io();
    assert_eq!(io, [1, 0, 0, 0, 0]);
    fresh.load_io(&io).unwrap();
    assert!(fresh.load_io(&[2, 0, 0, 0, 0]).is_err());
    assert!(fresh.load_io(&[1, 1, 0, 0, 0]).is_err());
    assert!(fresh.load_io(&[1, 0, 0, 0, 0, 9]).is_err());
}
