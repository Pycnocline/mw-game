#![allow(dead_code)]
use mw_world::{ChunkPos, Registry};
use mw_worldgen::{Palette, WorkDispatch, WorldGen};

/// 测试用作用域线程派发器，验证并行调度与串行结果一致。
pub struct ScopedDispatch(pub usize);

impl WorkDispatch for ScopedDispatch {
    fn for_each<T: Send>(&self, items: &mut [T], f: impl Fn(&mut T) + Sync + Send) {
        let workers = self.0.clamp(1, items.len().max(1));
        if workers <= 1 {
            for item in items {
                f(item);
            }
            return;
        }
        let step = items.len().div_ceil(workers);
        let f = &f;
        std::thread::scope(|sc| {
            for part in items.chunks_mut(step) {
                sc.spawn(move || {
                    for item in part {
                        f(item);
                    }
                });
            }
        });
    }
}

pub fn make(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    WorldGen::standard(seed, palette)
}

/// 跨原点的一批区块，含地表与地下。
pub fn region() -> Vec<ChunkPos> {
    let mut v = Vec::new();
    for cy in 0..=5 {
        for cz in -2..2 {
            for cx in -2..2 {
                v.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    v
}
