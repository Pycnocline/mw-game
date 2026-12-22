//! 联柜器与中继的供货范围。

use super::*;
use mw_world::{BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use std::sync::Arc;

#[test]
fn a_hub_feeds_only_cabinets_in_range_that_already_hold_the_kind() {
    let mut reg = Registry::new();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    let (items, _) = mw_content::default_items().unwrap();
    let mut chests = Chests::new(&reg, Arc::new(items));
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    let (hub, holds, empty, far) = (
        BlockPos::new(1, 1, 1),
        BlockPos::new(2, 1, 1),
        BlockPos::new(3, 1, 1),
        BlockPos::new(15, 1, 1),
    );
    world.set_block(hub, reg.lookup("base:drawer_hub").unwrap());
    for p in [holds, empty, far] {
        world.set_block(p, reg.lookup("base:drawer_1").unwrap());
    }
    // 已装着物品 3 的柜子、空柜、超出 12 格的柜子（也装着物品 3）。
    for (p, n) in [(holds, 10), (far, 10)] {
        let c = chests.chest_at(&world, p).unwrap();
        c.write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(3), n));
    }
    chests.chest_at(&world, empty).unwrap();
    let mut a = ChestsAdapter {
        chests: &mut chests,
        ports: Default::default(),
        vacuum: None,
        furnaces: None,
    };
    assert!(a.is_chest_block(&world, hub));
    let (_, store) = a.chest_endpoint(&world, hub).unwrap();
    let put = store.write().unwrap().give(Stack {
        item: 3,
        count: 3000,
    });
    // 只有范围内且已有同种物品的那个柜子收货：2048 - 10。
    assert_eq!(put, 2038);
    let mut count = |p| {
        chests
            .chest_at(&world, p)
            .unwrap()
            .read()
            .unwrap()
            .count_of(3)
    };
    assert_eq!((count(holds), count(empty), count(far)), (2048, 0, 10));
    // 联柜器不出货。
    assert!(a_take(&mut chests, &world, hub).is_none());
}

#[test]
fn a_relay_next_to_the_hub_reaches_six_cells_further() {
    let mut reg = Registry::new();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    let (items, _) = mw_content::default_items().unwrap();
    let mut chests = Chests::new(&reg, Arc::new(items));
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::filled(AIR));
    let (hub, relay, near, far) = (
        BlockPos::new(1, 1, 1),
        BlockPos::new(1, 2, 1),
        BlockPos::new(15, 1, 1),
        BlockPos::new(21, 1, 1),
    );
    world.set_block(hub, reg.lookup("base:drawer_hub").unwrap());
    world.set_block(relay, reg.lookup("base:drawer_hub_relay").unwrap());
    for p in [near, far] {
        world.set_block(p, reg.lookup("base:drawer_1").unwrap());
        let c = chests.chest_at(&world, p).unwrap();
        c.write()
            .unwrap()
            .give(ChestStack::new(mw_items::ItemId(3), 1));
    }
    // 手算：范围 12 + 6 = 18。x=15 距枢纽 14 够得着，x=21 距 20 够不着。
    let mut a = ChestsAdapter {
        chests: &mut chests,
        ports: Default::default(),
        vacuum: None,
        furnaces: None,
    };
    let (_, store) = a.chest_endpoint(&world, hub).unwrap();
    assert_eq!(store.write().unwrap().give(Stack { item: 3, count: 5 }), 5);
    let n = |c: &mut Chests, p| c.chest_at(&world, p).unwrap().read().unwrap().count_of(3);
    assert_eq!((n(&mut chests, near), n(&mut chests, far)), (6, 1));
}

fn a_take(chests: &mut Chests, world: &World, hub: BlockPos) -> Option<Stack> {
    let mut a = ChestsAdapter {
        chests,
        ports: Default::default(),
        vacuum: None,
        furnaces: None,
    };
    let (_, store) = a.chest_endpoint(world, hub).unwrap();
    let out = store.write().unwrap().take(10, &|_| true);
    out
}
