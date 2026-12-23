//! 世界边缘的箱子和物品管同原点附近的一样送货，中途存读不丢。

use mw_logistics::Stack;
use mw_machine::{register_machine_blocks, Factory, Plant};
use mw_mod_logistics::site::{Conduits, Containers, Pipes};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR, HORIZONTAL_LIMIT};

/// 从 `at` 的箱子经六格管送到另一头的箱子；返回每 50 毫秒两头各有几件。
fn deliver(at: BlockPos) -> Vec<[u32; 2]> {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let [pipe, chest] = ["base:pipe_t0", "base:chest"].map(|n| reg.lookup(n).unwrap());
    let grid = Grid::new(GridSpec::default());
    let mut factory = Factory::new(Plant::new(grid, Box::new(FlowAllocator)));
    let mut world = World::new();
    let ends = [at, at.offset([7, 0, 0])];
    // 管线贴着区块边，邻近区块也得载入，否则会等着不接。
    for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        let near = at.offset([dx * 16, 0, dz * 16]);
        world.insert_chunk(near.chunk(), Chunk::filled(AIR));
    }
    for x in 0..8 {
        let kind = if x % 7 == 0 { chest } else { pipe };
        world.set_block(at.offset([x, 0, 0]), kind);
    }
    let conduits = Conduits::new(&reg);
    let mut chests = Containers::new(&reg, 64);
    let mut pipes = Pipes::new(&mut factory, 4);
    let events = world.drain_events();
    chests.on_events(&world, &events);
    pipes.note(&world, &conduits, &events);
    pipes.rebuild(&world, &conduits, &factory, &mut chests);
    let from = chests.chest_at(&world, ends[0]).unwrap();
    let load = Stack { item: 1, count: 16 };
    from.write().unwrap().set_slot(0, Some(load));
    let mut seen = Vec::new();
    let mut now = 0;
    for _ in 0..200 {
        now += 50;
        factory.tick_to(now).unwrap();
        seen.push(ends.map(|p| {
            let chest = chests.chest_at(&world, p).unwrap();
            let total = chest.read().unwrap().total();
            total
        }));
    }
    let mut store = MemoryStore::default();
    assert_eq!(chests.save_state(&mut store), Vec::<String>::new());
    let mut back = Containers::new(&reg, 64);
    assert_eq!(back.load_state(&mut store), Vec::<String>::new());
    let end = back.chest_at(&world, ends[1]).unwrap();
    assert_eq!(end.read().unwrap().total(), 16);
    seen
}

#[test]
fn far_pipes_deliver_like_near_ones() {
    let near = deliver(BlockPos::new(0, 4, 0));
    assert_eq!(near.last(), Some(&[0, 16]));
    // 对齐到区块边上，四周的区块和原点处一样。
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() / 16 * 16 - 64;
    for at in [edge, -edge] {
        assert_eq!(deliver(BlockPos::new(at, 4, -at)), near, "{at}");
    }
}
