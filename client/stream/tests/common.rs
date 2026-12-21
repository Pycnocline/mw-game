#![allow(dead_code)]
use mw_scene::voxel::{ChunkMesh, MeshPart};
use mw_stream::{ChunkStreamer, StreamConfig};
use mw_world::{BlockPos, FaceCullMesher, Registry};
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
    pub meshes: HashMap<[i32; 3], ChunkMesh>,
    pub builds: HashMap<[i32; 3], u32>,
    pub evicted: Vec<(mw_world::ChunkPos, mw_world::Chunk)>,
}

impl Shown {
    pub fn apply(&mut self, u: mw_stream::StreamUpdate) {
        self.evicted.extend(u.evicted);
        for m in u.meshes {
            if let Some(old) = self.meshes.get(&m.key) {
                assert!(m.revision > old.revision, "revision must grow");
            }
            *self.builds.entry(m.key).or_default() += 1;
            self.meshes.insert(m.key, m);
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
