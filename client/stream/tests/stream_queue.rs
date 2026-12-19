//! PR 4 测试：预排序偏移表游标静止加载不中断、连续敲块响应与 `ChunkLoader::sorted_offsets` 等价性。

mod common;

use common::{settle, streamer, Shown};
use mw_world::{BlockId, BlockPos, ChunkLoader, World, AIR};

const START: BlockPos = BlockPos::new(8, 70, 8);

#[test]
fn stationary_player_loads_and_meshes_all_target_chunks() {
    let mut s = streamer(1076, 2, 4, 2);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);

    let targets = s.target_chunks(START);
    assert!(!targets.is_empty());
    for cp in targets {
        assert!(s.is_chunk_loaded(cp), "静止加载漏掉区块 {cp:?}");
        assert!(s.is_chunk_meshed(cp), "静止加载未完成网格化 {cp:?}");
    }
}

#[test]
fn sorted_offsets_matches_loader_plan_order() {
    let loader = ChunkLoader::new(5, 3);
    let center = BlockPos::new(40, 20, -24);
    let cc = center.chunk();
    let world = World::new();
    let from_plan = loader.plan(&world, center).load;
    let from_offsets: Vec<_> = ChunkLoader::sorted_offsets(5, 3)
        .into_iter()
        .map(|[dx, dy, dz]| mw_world::ChunkPos::new(cc.x + dx, cc.y + dy, cc.z + dz))
        .collect();
    assert_eq!(from_plan, from_offsets);
}

#[test]
fn continuous_block_edits_rebuild_reliably() {
    let mut s = streamer(1076, 2, 3, 2);
    let mut shown = Shown::default();
    settle(&mut s, START, &mut shown);

    let base = BlockPos::new(8, 60, 8);
    let mut last_rev = shown
        .meshes
        .get(&[base.chunk().x, base.chunk().y, base.chunk().z])
        .map_or(0, |m| m.revision);
    for i in 0..8 {
        let p = base.offset([i, 0, 0]);
        let old = s.world().block_or_air(p);
        let next = if old == AIR { BlockId(1) } else { AIR };
        s.world_mut().set_block(p, next);
        s.mark_interactive(p);
        settle(&mut s, START, &mut shown);
        let key = [p.chunk().x, p.chunk().y, p.chunk().z];
        let rev = shown.meshes.get(&key).map_or(0, |m| m.revision);
        assert!(rev > last_rev, "第 {i} 次编辑后未重建网格");
        last_rev = rev;
    }
}
