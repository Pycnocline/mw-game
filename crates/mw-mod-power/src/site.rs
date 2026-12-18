//! 方块变化、供电与电池的共用入口。现场使用宿主的工厂，电量与燃料不另记副本。
use mw_machine::{Dropped, Factory};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos, World, WorldEvent, CHUNK_SIZE};

/// 世界事件交给工厂：新机器入账，拆掉的机器还出库存。
///
/// 区块加载（读档、重新进入视野）时，里面已有的机器和发电设备当作刚放下，
/// 但位置上已经有的不重复建档，区块卸载时机器照常留在工厂里。
pub fn apply(factory: &mut Factory, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
    let mut all = Vec::with_capacity(events.len());
    for event in events {
        all.push(*event);
        if let WorldEvent::ChunkLoaded(c) = *event {
            present_in(factory, world, c, &mut all);
        }
    }
    factory.on_events(world, &all)
}

fn present_in(f: &Factory, world: &World, chunk: ChunkPos, out: &mut Vec<WorldEvent>) {
    let o = chunk.origin();

    for x in 0..CHUNK_SIZE {
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let pos = o.offset([x, y, z]);
                let Some(id) = world.block(pos) else { continue };
                let known = f.machines.machine_at(pos).is_some()
                    || f.power.source_at(pos).is_some()
                    || f.power.store_at(pos).is_some();
                if !known && (f.machines.is_machine(id) || f.power.is_terminal(id)) {
                    out.push(WorldEvent::BlockChanged {
                        pos,
                        old: BlockId(0),
                        new: id,
                    });
                }
            }
        }
    }
}

/// 给指定位置的发电机投入物品，返回实际接受的件数。
pub fn insert_fuel(f: &mut Factory, pos: BlockPos, id: u32, n: u32) -> u32 {
    f.power.insert_fuel(f.plant.grid_mut(), pos, id, n)
}
