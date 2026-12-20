//! 方块变化、供电与电池的共用入口。现场使用宿主的工厂，电量与燃料不另记副本。
use mw_machine::{Dropped, Factory};
use mw_world::{BlockId, BlockPos, ChunkPos, World, WorldEvent, AIR};
use std::collections::BTreeMap;

type Cells = BTreeMap<BlockPos, BlockId>;

/// 世界事件交给工厂。读档首次见到的终端先恢复，再按顺序执行同批的真实编辑。
/// 区块卸载不会拆机，反复进出视野也不会重复分配机器或电池编号。
pub fn apply(factory: &mut Factory, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
    if !events
        .iter()
        .any(|e| matches!(e, WorldEvent::ChunkLoaded(_)))
    {
        return factory.on_events(world, events);
    }
    // world 已是批末状态。反向记录每次装载后各格首次编辑的 old，用来还原装载时的方块。
    let mut edits = BTreeMap::<ChunkPos, Cells>::new();
    let mut loads = BTreeMap::new();
    let mut current = BTreeMap::<ChunkPos, Cells>::new();
    for (i, event) in events.iter().enumerate().rev() {
        match *event {
            WorldEvent::BlockChanged { pos, old, .. } => {
                edits.entry(pos.chunk()).or_default().insert(pos, old);
            }
            WorldEvent::ChunkLoaded(c) => {
                let last = !current.contains_key(&c);
                current
                    .entry(c)
                    .or_insert_with(|| factory.terminals_in(c).collect());
                loads.insert(i, (edits.remove(&c).unwrap_or_default(), last));
            }
            WorldEvent::ChunkUnloaded(_) => {}
        }
    }
    let terminal = |id| factory.machines.is_machine(id) || factory.power.is_terminal(id);
    let mut all = Vec::with_capacity(events.len());
    for (i, event) in events.iter().enumerate() {
        all.push(*event);
        match *event {
            WorldEvent::ChunkLoaded(c) => {
                let (mut before, last) = loads.remove(&i).expect("已记录装载");
                let known = current.get_mut(&c).expect("已记录区块");
                // 只有最后一次载入能读批末地形，其余轮次只使用有事件佐证的位置。
                if let Some(chunk) = world.chunk(c).filter(|_| last) {
                    for &pos in known.keys() {
                        before.entry(pos).or_insert_with(|| chunk.get(pos.local()));
                    }
                    if chunk.palette().iter().any(|&b| terminal(b)) {
                        let origin = c.origin();
                        for (p, id) in chunk.iter().filter(|&(_, b)| terminal(b)) {
                            let pos = origin.offset([p.x.into(), p.y.into(), p.z.into()]);
                            before.entry(pos).or_insert(id);
                        }
                    }
                }
                // 仍按 x、y、z 登记，避免遍历顺序改变同优先级分电。
                for (pos, new) in before {
                    let old = known.get(&pos).copied().unwrap_or(AIR);
                    if old != new && (old != AIR || terminal(new)) {
                        all.push(WorldEvent::BlockChanged { pos, old, new });
                        record(known, pos, new, terminal(new));
                    }
                }
            }
            WorldEvent::BlockChanged { pos, new, .. } => {
                if let Some(known) = current.get_mut(&pos.chunk()) {
                    record(known, pos, new, terminal(new));
                }
            }
            WorldEvent::ChunkUnloaded(_) => {}
        }
    }
    factory.on_events(world, &all)
}

fn record(known: &mut Cells, pos: BlockPos, new: BlockId, terminal: bool) {
    if terminal {
        known.insert(pos, new);
    } else {
        known.remove(&pos);
    }
}

/// 给指定位置的发电机投入物品，返回实际接受的件数。
pub fn insert_fuel(f: &mut Factory, pos: BlockPos, id: u32, n: u32) -> u32 {
    f.power.insert_fuel(f.plant.grid_mut(), pos, id, n)
}
