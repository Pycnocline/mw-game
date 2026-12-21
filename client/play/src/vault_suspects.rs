//! 盘架回收的待查名单：由世界事件填入，取代逐帧核对全部盘架。

use mw_vault_site::Racks;
use mw_world::{BlockPos, WorldEvent};
use std::collections::BTreeSet;

/// 可能已经不是盘架、里面还有盘的位置。只有方块变化、区块载入或直接改盘位才会让盘失去盘架，
/// 所以平时不必逐帧核对全部盘架。没有玩家接手时一直留着，直到有人回收。
#[derive(Debug)]
pub(crate) struct Suspects {
    all: bool,
    at: BTreeSet<BlockPos>,
}

impl Default for Suspects {
    fn default() -> Self {
        Self {
            all: true,
            at: BTreeSet::new(),
        }
    }
}

impl Suspects {
    /// 下一次回收核对全部盘架。
    pub fn mark_all(&mut self) {
        self.all = true;
    }

    /// 记下事件碰到的、里面有盘的位置。
    pub fn note(&mut self, racks: &Racks, events: &[WorldEvent]) {
        if self.all {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, .. } if racks.contains(pos) => {
                    self.at.insert(pos);
                }
                WorldEvent::ChunkLoaded(c) => self.at.extend(racks.positions_in(c)),
                _ => {}
            }
        }
    }

    /// 取走要核对的位置，按位置升序。
    pub fn take(&mut self, racks: &Racks) -> Vec<BlockPos> {
        let at = std::mem::take(&mut self.at);
        if std::mem::take(&mut self.all) {
            return racks.positions();
        }
        at.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::vault::VaultNet;
    use crate::vault_disks::{disk_stack, RackUse};
    use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

    /// 每一步都用逐个核对的旧做法算出该回收的盘架，再与名单回收的结果比对。
    #[test]
    fn reaping_from_events_matches_checking_every_rack_every_frame() {
        let game = crate::VoxelGame::new(7, Default::default()).unwrap();
        let (items, _) = game.shared_catalog();
        let reg = game.registry();
        let rack = reg.lookup("base:vault_rack").unwrap();
        let stone = reg.lookup("base:stone").unwrap();
        let disk = disk_stack(&items, &crate::disk_for("vault_disk_1").unwrap()).unwrap();
        for seed in 1..=24u64 {
            let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut roll = move |n: u64| {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                (rng >> 20) % n
            };
            let mut world = World::new();
            let chunks = [-1, 0, 1].map(|x| ChunkPos::new(x, 0, -1));
            for c in chunks {
                world.insert_chunk(c, Chunk::filled(AIR));
            }
            let mut stored = std::collections::BTreeMap::new();
            let mut net = VaultNet::new(reg);
            let mut reaped = 0;
            for frame in 0..400 {
                for _ in 0..roll(4) {
                    let c = chunks[roll(3) as usize];
                    let p = c.origin().offset([15 * roll(2) as i32, roll(2) as i32, 0]);
                    match roll(6) {
                        0 | 1 => drop(world.set_block(p, rack)),
                        2 => drop(world.set_block(p, [AIR, stone][roll(2) as usize])),
                        3 => {
                            if let Some(chunk) = world.remove_chunk(c) {
                                stored.insert(c, chunk);
                            }
                        }
                        4 => {
                            // 偶尔换回一个没有盘架的区块，模拟崩溃后地形与盘架存档不一致。
                            if let Some(chunk) = stored.remove(&c) {
                                let lost = roll(4) == 0;
                                world
                                    .insert_chunk(c, if lost { Chunk::filled(AIR) } else { chunk });
                            }
                        }
                        _ => {
                            let used = net.use_rack(p, Some(disk), &items);
                            assert_ne!(used, RackUse::Ejected(disk));
                        }
                    }
                }
                let all = world.drain_events();
                // 与宿主相同：布局看不到纯地形区块的载入，回收名单看得到。
                let devices: Vec<_> = all
                    .iter()
                    .filter(|e| {
                        !matches!(e, mw_world::WorldEvent::ChunkLoaded(c)
                            if world.chunk(*c).is_some_and(|c| c.palette().iter().all(|&b| b == AIR || b == stone)))
                    })
                    .copied()
                    .collect();
                net.apply(&world, &devices, &all);
                if roll(3) == 0 {
                    continue;
                }
                let racks = net.network_mut_for_test();
                let gone: Vec<BlockPos> = racks
                    .racks()
                    .positions()
                    .into_iter()
                    .filter(|&p| world.block(p).is_some() && !racks.is_rack(p))
                    .collect();
                let want: usize = gone.iter().map(|&p| racks.racks().disks_in(p)).sum();
                let got = net.reap_loaded(&items, |p| world.block(p).is_some());
                assert_eq!(got.len(), want, "seed {seed} frame {frame}");
                let racks = net.network_mut_for_test();
                assert!(gone.iter().all(|&p| !racks.racks().contains(p)));
                reaped += want;
            }
            assert!(reaped > 0, "seed {seed} 没有触发回收");
        }
    }
}
