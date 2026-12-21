#![cfg(feature = "factory")]
//! 分叉管网的一个出口所在区块没加载时，不能用剩下的出口先建树：出口编号会错位，
//! 按出口序号记的分拣名单就落到别的出口上。区块补齐后树照常建出。

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_machine::register_machine_blocks;
use mw_play::{Conduits, Containers, Industry};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn p(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 1, z)
}

fn settle(
    world: &mut World,
    cond: &mut Conduits,
    cont: &mut Containers,
    ind: &mut Industry,
) {
    let events = world.drain_events();
    cond.on_events(world, &events);
    cont.on_events(world, &events);
    ind.apply_with_pipes(world, cond, cont, &events);
}

#[test]
fn a_fork_waits_until_every_neighbour_chunk_is_loaded() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let mut cond = Conduits::new(&reg);
    let mut cont = Containers::new(&reg, 64);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 1), Chunk::filled(AIR));
    // 岔口在 z=16（第二个区块），北出口的管和箱在 z=15、14（第一个区块，先不加载）。
    for (pos, name) in [
        (p(0, 16), "base:chest"),
        (p(1, 16), "base:pipe_t0"),
        (p(2, 16), "base:pipe_sorter"),
        (p(2, 17), "base:pipe_t0"),
        (p(2, 18), "base:chest"),
        (p(3, 16), "base:pipe_t0"),
        (p(4, 16), "base:chest"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    settle(&mut world, &mut cond, &mut cont, &mut ind);
    ind.tick(0.1);
    assert_eq!(
        ind.pipes().tree_count(),
        0,
        "北出口的区块不在，不能先建只有两个出口的树"
    );
    let mut north = Chunk::filled(AIR);
    for (pos, name) in [(p(2, 15), "base:pipe_t0"), (p(2, 14), "base:chest")] {
        let id = reg.lookup(name).unwrap();
        north.set(
            mw_world::LocalPos::new(
                pos.x.rem_euclid(16) as u8,
                pos.y as u8,
                pos.z.rem_euclid(16) as u8,
            ),
            id,
        );
    }
    world.insert_chunk(ChunkPos::new(0, 0, 0), north);
    settle(&mut world, &mut cond, &mut cont, &mut ind);
    ind.tick(0.1);
    assert_eq!(ind.pipes().tree_count(), 1, "区块补齐后建出三个出口的树");
}
