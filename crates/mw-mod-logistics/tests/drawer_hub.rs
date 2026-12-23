//! 联柜器端点：只往范围内已装同种物品的抽屉柜放货，每个柜按自己的格容量收，不出货。

use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::{ChestAccess, Containers};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, World, AIR};

fn world_with(blocks: &[(&str, (Coord, Coord, Coord))]) -> (Registry, World) {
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

/// 紧挨联柜器的抽屉柜往联柜器推送时，管线持着源柜的写锁再让联柜器收货（#2146）。
/// 源柜要被跳过，货进另一个装着同种物品的柜；放在子线程里跑，死锁按超时失败。
#[test]
fn a_hub_skips_the_cabinet_that_is_pushing_into_it() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (reg, world) = world_with(&[
            ("base:drawer_hub", (0, 0, 0)),
            ("base:drawer_1", (1, 0, 0)),
            ("base:drawer_1", (2, 0, 0)),
        ]);
        let mut c = Containers::new(&reg, 64);
        let (source, other) = (BlockPos::new(1, 0, 0), BlockPos::new(2, 0, 0));
        for p in [source, other] {
            let chest = c.chest_at(&world, p).unwrap();
            chest.write().unwrap().give(Stack { item: 5, count: 8 });
        }
        let (_, hub) = c.chest_endpoint(&world, BlockPos::new(0, 0, 0)).unwrap();
        let held = c.chest_at(&world, source).unwrap();
        let mut held = held.write().unwrap();
        let pushed = held.take(3, &|_| true).unwrap();
        let taken = hub.write().unwrap().give(pushed);
        let left = held.count_of(5);
        drop(held);
        done.send((taken, left, count(&mut c, &world, other)))
            .unwrap();
    });
    // 手算：源柜 8 - 3 = 5；另一柜 8 + 3 = 11。
    let got = finished.recv_timeout(std::time::Duration::from_secs(20));
    assert_eq!(got, Ok((3, 5, 11)));
}

/// 管线端点建好以后才放的柜子，联柜器也要认得（和单机一致）。
#[test]
fn a_cabinet_placed_after_the_endpoint_was_built_still_receives() {
    let (reg, mut world) = world_with(&[("base:drawer_hub", (0, 0, 0))]);
    let mut c = Containers::new(&reg, 64);
    let (_, hub) = c.chest_endpoint(&world, BlockPos::new(0, 0, 0)).unwrap();
    let late = BlockPos::new(1, 0, 0);
    world.set_block(late, reg.lookup("base:drawer_1").unwrap());
    c.chest_at(&world, late)
        .unwrap()
        .write()
        .unwrap()
        .give(Stack { item: 5, count: 1 });
    assert_eq!(hub.write().unwrap().give(Stack { item: 5, count: 4 }), 4);
    assert_eq!(count(&mut c, &world, late), 5);
}
