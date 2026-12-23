//! 世界最远处的流式加载：区块照常载入、网格和直接生成的一样，走远后旧网格撤掉。
mod common;
use common::{registry, settle, streamer, Shown};
use mw_coord::{from_i64, Coord, HORIZONTAL_LIMIT};
use mw_world::{BlockPos, ChunkMesher, FaceCullMesher};

/// 贴着边界的角落，和（宽度装得下时）2^31 外面一点。
fn places() -> Vec<BlockPos> {
    let edge = Coord::try_from(HORIZONTAL_LIMIT - 4096).unwrap();
    let past = from_i64((1 << 31) + 40);
    [Some(edge), past]
        .into_iter()
        .flatten()
        .map(|v| BlockPos::new(v, 70, -v))
        .collect()
}

#[test]
fn chunks_stream_and_mesh_at_the_edge_of_the_world() {
    let reg = registry();
    for at in places() {
        let mut s = streamer(7, 3, 2, 2);
        let mut shown = Shown::default();
        settle(&mut s, at, &mut shown);
        assert!(s.stats().loaded > 30, "{at:?}");
        assert!(!shown.meshes.is_empty(), "{at:?}");
        for p in s.world().loaded().collect::<Vec<_>>() {
            let direct = FaceCullMesher.mesh(s.world(), &reg, p);
            let shown = shown.meshes.get(&[p.x, p.y, p.z]);
            let count = shown.map_or(0, |m| m.opaque.indices.len());
            assert_eq!(count, direct.opaque.indices.len(), "{p:?}");
        }
        // 一步跳回原点：范围判断要跨整个世界算距离，不能溢出。
        let first: Vec<_> = shown.meshes.keys().copied().collect();
        settle(&mut s, BlockPos::new(8, 70, 8), &mut shown);
        assert!(first.iter().all(|k| !shown.meshes.contains_key(k)));
        assert!(!shown.meshes.is_empty());
    }
}
