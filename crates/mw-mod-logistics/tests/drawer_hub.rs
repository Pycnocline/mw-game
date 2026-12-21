//! 联柜器端点：只往范围内已装同种物品的抽屉柜放货，每个柜按自己的格容量收，不出货。

use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn world_with(blocks: &[(&str, (i32, i32, i32))]) -> (Registry, World) {
    let mut reg = Registry::new();
    for name in ["base:drawer_1", "base:drawer_hub", "base:drawer_hub_relay"] {
        reg.register(BlockDef::solid(name, 1)).unwrap();
    }
    let mut world = World::new();
    for cx in -1..=1 {
        world.insert_chunk(ChunkPos::new(cx, 0, 0), Chunk::filled(AIR));
    }
    for (name, (x, y, z)) in blocks {
        world.set_block(BlockPos::new(*x, *y, *z), reg.lookup(name).unwrap());
    }
    (reg, world)
}

fn count(c: &mut Containers, w: &World, p: BlockPos) -> u32 {
    let chest = c.chest_at(w, p).unwrap();
    let n = chest.read().unwrap().count_of(5);
    n
}

#[test]
fn a_hub_fills_only_nearby_cabinets_that_already_hold_the_item() {
    let (reg, world) = world_with(&[
        ("base:drawer_hub", (0, 0, 0)),
        ("base:drawer_1", (1, 0, 0)),
        ("base:drawer_1", (2, 0, 0)),
        ("base:drawer_1", (13, 0, 0)),
    ]);
    let mut c = Containers::new(&reg, 64);
    let (near_a, near_b, far) = (
        BlockPos::new(1, 0, 0),
        BlockPos::new(2, 0, 0),
        BlockPos::new(13, 0, 0),
    );
    for p in [near_a, far] {
        c.chest_at(&world, p)
            .unwrap()
            .write()
            .unwrap()
            .give(Stack { item: 5, count: 1 });
    }
    c.chest_at(&world, near_b);
    let (_, hub) = c.chest_endpoint(&world, BlockPos::new(0, 0, 0)).unwrap();
    let mut hub = hub.write().unwrap();
    // 单格柜每格 2048：已有 1 件，还能收 2047；超出的退回。
    assert_eq!(
        hub.give(Stack {
            item: 5,
            count: 3000
        }),
        2047
    );
    assert!(hub.take(10, &|_| true).is_none());
    drop(hub);
    assert_eq!(count(&mut c, &world, near_a), 2048);
    assert_eq!(count(&mut c, &world, near_b), 0, "空柜不接");
    assert_eq!(count(&mut c, &world, far), 1, "范围外不接");
}

#[test]
fn a_relay_touching_the_hub_adds_six_cells_of_reach() {
    // 手算：12 + 6 = 18，所以 x=17 的柜子够得着，x=19 不行。
    let (reg, world) = world_with(&[
        ("base:drawer_hub", (0, 0, 0)),
        ("base:drawer_hub_relay", (0, 1, 0)),
        ("base:drawer_1", (17, 0, 0)),
        ("base:drawer_1", (19, 0, 0)),
    ]);
    let mut c = Containers::new(&reg, 64);
    let (in_reach, out_of_reach) = (BlockPos::new(17, 0, 0), BlockPos::new(19, 0, 0));
    for p in [in_reach, out_of_reach] {
        c.chest_at(&world, p)
            .unwrap()
            .write()
            .unwrap()
            .give(Stack { item: 5, count: 1 });
    }
    let (_, hub) = c.chest_endpoint(&world, BlockPos::new(0, 0, 0)).unwrap();
    assert_eq!(hub.write().unwrap().give(Stack { item: 5, count: 10 }), 10);
    assert_eq!(count(&mut c, &world, in_reach), 11);
    assert_eq!(count(&mut c, &world, out_of_reach), 1);
}
