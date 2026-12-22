//! 盘架回收名单与逐个核对的做法一致。

#![cfg(feature = "vault")]

use mw_play::{disk_for, disk_stack, RackUse, VaultNet, VoxelGame};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};

/// 每一步都用逐个核对的旧做法算出该回收的盘架，再与名单回收的结果比对。
#[test]
fn reaping_from_events_matches_checking_every_rack_every_frame() {
    let game = VoxelGame::new(7, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let reg = game.registry();
    let rack = reg.lookup("base:vault_rack").unwrap();
    let stone = reg.lookup("base:stone").unwrap();
    let disk = disk_stack(&items, &disk_for("vault_disk_1").unwrap()).unwrap();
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
                            world.insert_chunk(c, if lost { Chunk::filled(AIR) } else { chunk });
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
