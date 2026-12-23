#![allow(dead_code)]
use mw_coord::Coord;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{
    BlockFinish, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, FaceCullMesher,
    Registry,
};
use mw_worldgen::{Palette, WorldGen};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 只登记地形方块的注册表。
pub fn registry() -> Registry {
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    reg
}

pub fn streamer(seed: i64, threads: usize, radius_h: i32, radius_v: i32) -> ChunkStreamer {
    streamer_lod(seed, threads, radius_h, radius_v, Vec::new())
}

pub fn streamer_lod(
    seed: i64,
    threads: usize,
    radius_h: i32,
    radius_v: i32,
    lod: Vec<mw_stream::LodRing>,
) -> ChunkStreamer {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let cfg = StreamConfig {
        radius_h,
        radius_v,
        threads,
        max_inserts: 24,
        max_generating: threads * 4,
        max_snapshots: 24,
        lod,
        ..StreamConfig::default()
    };
    ChunkStreamer::new(
        Arc::new(WorldGen::standard(seed, palette)),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    )
}

/// 渲染器一侧保存的网格：按键保存最新一份。
#[derive(Default)]
pub struct Shown {
    pub meshes: HashMap<[Coord; 3], ChunkMesh>,
    pub builds: HashMap<[Coord; 3], u32>,
    pub evicted: Vec<(mw_world::ChunkPos, mw_world::Chunk)>,
}

impl Shown {
    pub fn apply(&mut self, u: mw_stream::StreamUpdate) {
        self.evicted.extend(u.evicted);
        for m in u.meshes {
            let key = m
                .key
                .map(|v| Coord::try_from(v).expect("区块键超出坐标范围"));
            if let Some(old) = self.meshes.get(&key) {
                assert!(m.revision > old.revision, "revision must grow");
            }
            *self.builds.entry(key).or_default() += 1;
            self.meshes.insert(key, m);
        }
        for k in u.removed {
            assert!(
                self.meshes.remove(&k).is_some(),
                "removed key {k:?} was never shown"
            );
        }
    }
}

/// 持续更新直到流水线空闲。
pub fn settle(s: &mut ChunkStreamer, at: BlockPos, shown: &mut Shown) {
    let start = Instant::now();
    loop {
        shown.apply(s.update(at));
        if s.is_idle() {
            // 空闲后再确认一轮，捕获光照引起的重建。
            shown.apply(s.update(at));
            if s.is_idle() {
                return;
            }
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "stream did not settle: {:?}",
            s.stats()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

pub fn key_parts(m: &ChunkMesh) -> (&MeshPart, &MeshPart) {
    (&m.opaque, &m.translucent)
}

/// 每个 `y = 0` 区块中间有一块树叶、别处全空的流式加载，树叶带叶簇贴图。
pub fn streamer_with_bushy_leaves(radius_h: i32, threads: usize) -> ChunkStreamer {
    streamer_with_near_details(radius_h, threads, |f| f.bushy = Some(1))
}

/// 同上，方块带的近处画法由 `finish` 决定。
pub fn streamer_with_near_details(
    radius_h: i32,
    threads: usize,
    finish: impl Fn(&mut BlockFinish),
) -> ChunkStreamer {
    struct OneLeaf(BlockId);
    impl ChunkSource for OneLeaf {
        fn generate(&self, pos: ChunkPos) -> Chunk {
            let mut c = Chunk::filled(BlockId(0));
            if pos.y == 0 {
                c.set(BlockPos::new(8, 8, 8).local(), self.0);
            }
            c
        }
    }
    let mut reg = registry();
    let leaves = reg.lookup("base:leaves").unwrap();
    reg.update(leaves, |d| finish(&mut d.finish)).unwrap();
    let cfg = StreamConfig {
        radius_h,
        radius_v: 1,
        threads,
        ..StreamConfig::default()
    };
    ChunkStreamer::new(
        Arc::new(OneLeaf(leaves)),
        Arc::new(reg),
        Arc::new(FaceCullMesher),
        cfg,
    )
}
