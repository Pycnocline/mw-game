//! 站点系统每步的堆分配次数与耗时：`cargo run --release -p mw-runtime --example sites_bench`。
//! 1% 的站点每拍到期。规模取 1k / 10k / 100k，只用公开接口，便于在改动前后对照。

use mw_runtime::sites::{Site, Sites};
use mw_runtime::{BuildError, Builder, Module, ModuleSet, RawCmd, WorldConfig};
use std::alloc::{GlobalAlloc, Layout, System as SysAlloc};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static GLOBAL: Counting = Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { SysAlloc.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { SysAlloc.dealloc(p, l) }
    }
}

#[derive(Clone)]
struct Dev(u64, u64);
impl Site for Dev {
    const ID: &'static str = "base:bench_dev";
    type View = u64;
    fn place(args: &[&str]) -> Result<Self, String> {
        Ok(Self(0, args[0].parse().map_err(|_| "period")?))
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(self.1)
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        self.0 += 1;
        true
    }
    fn view(&self) -> u64 {
        self.0
    }
    fn encode(&self) -> Vec<u8> {
        [self.0.to_le_bytes(), self.1.to_le_bytes()].concat()
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        Ok(Self(
            u64::from_le_bytes(b[..8].try_into().map_err(|_| "len")?),
            u64::from_le_bytes(b[8..16].try_into().map_err(|_| "len")?),
        ))
    }
}

struct Mod;
impl Module for Mod {
    fn id(&self) -> &'static str {
        "base:bench_dev"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Dev>::new(b.seed()))
    }
}

fn main() {
    for n in [1_000_i32, 10_000, 100_000] {
        let mut set = ModuleSet::new();
        set.add(Mod);
        let mut w = set
            .build(WorldConfig {
                tick_ms: 50,
                threads: 1,
                seed: 1,
            })
            .unwrap();
        for i in 0..n {
            // 每百个站点有一个周期 50 ms，其余 5 s，稳态下每拍约 1% 到期。
            let period = if i % 100 == 0 { 50 } else { 5_000 };
            let rev = w.revision("base:bench_dev").unwrap();
            w.submit(RawCmd {
                player: 1,
                op: i as u64 + 1,
                expected_revision: rev,
                target: "base:bench_dev".into(),
                payload: format!("place {} 0 {} {period}", i % 512, i / 512).into_bytes(),
            })
            .unwrap();
        }
        w.advance(200).unwrap();
        let steps = 100;
        let (a0, t0) = (ALLOCS.load(Ordering::Relaxed), Instant::now());
        for _ in 0..steps {
            w.advance(50).unwrap();
        }
        let (a1, dt) = (ALLOCS.load(Ordering::Relaxed), t0.elapsed());
        println!(
            "{n:>7} 站点: 每拍 {:>8.1} 次分配, {:>9.1} µs",
            (a1 - a0) as f64 / f64::from(steps),
            dt.as_secs_f64() * 1e6 / f64::from(steps)
        );
    }
}
