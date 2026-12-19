//! 单个档位的测量：计时轮与分配计数轮各自重建场景，互不污染。
use super::alloc;
use mw_bench::{stats, Stats};
use std::time::Instant;

/// 一个档位的结果。
pub struct Tier {
    /// 规模，单位见所属子系统。
    pub n: usize,
    /// 建场景耗时。
    pub setup_ns: u64,
    /// 每步耗时统计，只来自计时轮。
    pub step: Stats,
    /// 计数轮每步分配次数。
    pub allocs_per_step: f64,
    /// 计数轮每步分配字节。
    pub bytes_per_step: f64,
    /// 计数轮内存活字节净变化（含建场景）。
    pub live_bytes: i64,
    /// 计时轮末状态摘要，用于核对两轮与不同线程数结果一致。
    pub digest: u64,
}

/// `build` 建场景，`step` 推进一步并返回摘要。两轮各建一次。
pub fn tier<S>(
    n: usize,
    steps: usize,
    build: impl Fn(usize) -> S,
    mut step: impl FnMut(&mut S) -> u64,
) -> Tier {
    let start = Instant::now();
    let mut scene = build(n);
    let setup_ns = start.elapsed().as_nanos() as u64;
    let mut digest = 0;
    let samples: Vec<u64> = (0..steps)
        .map(|_| {
            let start = Instant::now();
            digest = step(&mut scene);
            start.elapsed().as_nanos() as u64
        })
        .collect();
    drop(scene);
    alloc::start();
    let mut scene = build(n);
    let before = alloc::read();
    let mut check = 0;
    for _ in 0..steps {
        check = step(&mut scene);
    }
    let after = alloc::stop();
    assert_eq!(digest, check, "计时轮与计数轮的末状态摘要不同");
    let per = |a: u64, b: u64| (a - b) as f64 / steps as f64;
    Tier {
        n,
        setup_ns,
        step: stats(&samples, None, 0).expect("至少一步"),
        allocs_per_step: per(after.allocs, before.allocs),
        bytes_per_step: per(after.bytes, before.bytes),
        live_bytes: after.live,
        digest,
    }
}
