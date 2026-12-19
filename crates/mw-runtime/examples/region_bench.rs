//! 区域分片基准：同一批站点，串行 Sites 与按区域并行的 Sites 在不同线程数下的耗时。
//! 运行：`cargo run --release -p mw-runtime --example region_bench -- [站点数] [每次结算的哈希轮数]`。
//! 每组先核对摘要与串行一致，再取三次最小耗时。

use mw_runtime::sites::{Site, Sites};
use mw_runtime::{BuildError, Builder, Module, ModuleSet, RawCmd, RegionGrid, WorldConfig};
use std::num::NonZeroU64;
use std::time::Instant;

static ROUNDS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(2000);

#[derive(Clone)]
struct Mill(u64);
impl Site for Mill {
    const ID: &'static str = "base:mill";
    type View = u64;
    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self(1))
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(50)
    }
    fn advance(&mut self, _: u64, to: u64, _: u64) -> bool {
        let mut h = self.0 ^ to;
        for _ in 0..ROUNDS.load(std::sync::atomic::Ordering::Relaxed) {
            h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(13) ^ 0xA5;
        }
        self.0 = h;
        true
    }
    fn view(&self) -> u64 {
        self.0
    }
    fn encode(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Ok(Self(u64::from_le_bytes(b.try_into().map_err(|_| "len")?)))
    }
}

struct M(bool);
impl Module for M {
    fn id(&self) -> &'static str {
        "base:bench"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let s = Sites::<Mill>::new(b.seed());
        b.system(if self.0 {
            s.sharded(RegionGrid::default(), 64)
        } else {
            s
        })
    }
}

fn run(sharded: bool, threads: usize, sites: i32) -> (f64, u64) {
    let mut set = ModuleSet::new();
    set.add(M(sharded));
    let mut w = set
        .build(WorldConfig {
            tick_ms: 50,
            threads,
            seed: 1,
        })
        .unwrap();
    let side = (sites as f64).sqrt() as i32;
    for i in 0..sites {
        let rev = w.revision("base:mill").unwrap();
        w.submit(RawCmd {
            player: 1,
            op: i as u64 + 1,
            expected_revision: rev,
            target: "base:mill".into(),
            payload: format!("place {} 64 {}", i % side * 3, i / side * 3).into_bytes(),
        })
        .unwrap();
    }
    let mut best = f64::MAX;
    for _ in 0..3 {
        let t = Instant::now();
        for _ in 0..20 {
            w.step().unwrap();
        }
        best = best.min(t.elapsed().as_secs_f64() * 1000.0 / 20.0);
    }
    (best, w.digest())
}

fn main() {
    let args: Vec<u32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let sites = args.first().copied().unwrap_or(20_000) as i32;
    if let Some(&r) = args.get(1) {
        ROUNDS.store(r, std::sync::atomic::Ordering::Relaxed);
    }
    println!(
        "可用并行度 {:?}，站点 {sites}",
        std::thread::available_parallelism()
    );
    println!("{:<22}{:>12}{:>10}", "配置", "每步 ms", "相对");
    let (base, digest) = run(false, 1, sites);
    println!("{:<22}{:>12.3}{:>10}", "串行 Sites", base, "1.00x");
    for threads in [1, 2, 4, 8] {
        let (ms, d) = run(true, threads, sites);
        assert_eq!(d, digest, "线程数 {threads} 的摘要与串行不同");
        println!(
            "{:<22}{:>12.3}{:>9.2}x",
            format!("分区 {threads} 线程"),
            ms,
            base / ms
        );
    }
}
