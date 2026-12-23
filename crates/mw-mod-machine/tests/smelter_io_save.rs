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
    // 新版本写出的空物料域（版本 3、0 条）可读回；旧版本 1、2 的空域同样可读；
    // 未来版本、残缺、多余字节都拒绝。
    let io = fresh.save_io();
    assert_eq!(io, [3, 0, 0, 0, 0]);
    fresh.load_io(&io).unwrap();
    fresh.load_io(&[1, 0, 0, 0, 0]).unwrap();
    fresh.load_io(&[2, 0, 0, 0, 0]).unwrap();
    assert!(fresh.load_io(&[0, 0, 0, 0, 0]).is_err());
    assert!(fresh.load_io(&[4, 0, 0, 0, 0]).is_err());
    assert!(fresh.load_io(&[3, 1, 0, 0, 0]).is_err());
    assert!(fresh.load_io(&[3, 0, 0, 0, 0, 9]).is_err());
}

fn bound_site() -> ThermalSite {
    let mut thermal = site();
    let (items, _) = mw_content::default_items().unwrap();
    thermal.bind_items(&items);
    thermal
}

/// 一条物料记录：位置 (1,1,1)、待交 2 批、目标 1000 度、没有在制批、退铁矿 3、待放热铜锭 2。
fn entry(w: &mut mw_runtime::Writer) {
    w.pos(BlockPos::new(1, 1, 1)).u64(2).u32(1000).u32(0);
    // 退矿表：一项（矿种 0 = 铁矿，3 块）；待放热锭表：一项（矿种 1 = 铜矿对应的热铜锭，2 块）。
    w.u32(1).u8(0).u32(3);
    w.u32(1).u8(1).u32(2);
}

#[test]
fn a_version_one_item_domain_still_loads_and_is_rewritten_as_version_three_without_slag_or_soot() {
    // 版本 1（还没有炉渣）：一条记录，读入后待放炉渣与烟尘为 0；再存出的是版本 3，每条末尾多两个 0。
    let mut w = mw_runtime::Writer::new();
    w.u8(1).u32(1);
    entry(&mut w);
    let v1 = w.finish();
    let mut thermal = bound_site();
    thermal.load(&site().save(0), 0).unwrap();
    thermal.load_io(&v1).unwrap();
    let mut w = mw_runtime::Writer::new();
    w.u8(3).u32(1);
    entry(&mut w);
    w.u32(0).u32(0);
    assert_eq!(thermal.save_io(), w.finish());
}

#[test]
fn held_slag_and_soot_round_trip_through_the_version_three_domain() {
    let mut w = mw_runtime::Writer::new();
    w.u8(3).u32(1);
    entry(&mut w);
    w.u32(3).u32(5);
    let v3 = w.finish();
    let mut thermal = bound_site();
    thermal.load(&site().save(0), 0).unwrap();
    thermal.load_io(&v3).unwrap();
    assert_eq!(thermal.save_io(), v3);
    // 截断与多余字节都拒绝。
    assert!(thermal.load_io(&v3[..v3.len() - 1]).is_err());
    assert!(thermal.load_io(&[v3.as_slice(), &[0]].concat()).is_err());
}

#[test]
fn a_version_two_item_domain_with_slag_loads_without_soot_and_is_rewritten_as_version_three() {
    let mut w = mw_runtime::Writer::new();
    w.u8(2).u32(1);
    entry(&mut w);
    w.u32(3);
    let mut thermal = bound_site();
    thermal.load(&site().save(0), 0).unwrap();
    thermal.load_io(&w.finish()).unwrap();
    let mut w = mw_runtime::Writer::new();
    w.u8(3).u32(1);
    entry(&mut w);
    w.u32(3).u32(0);
    assert_eq!(thermal.save_io(), w.finish());
}
