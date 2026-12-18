//! 200 空系统稳态零堆分配与调度开销测试（验收 11）。

use mw_runtime::{BuildError, Builder, Context, Module, ModuleSet, System, Wake, WorldConfig};
use std::alloc::{GlobalAlloc, Layout, System as SysAlloc};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

struct CountingAlloc;
static COUNTING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { SysAlloc.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { SysAlloc.dealloc(ptr, layout) }
    }
}

struct EmptySys(&'static str);
impl System for EmptySys {
    type Snapshot = ();
    fn name(&self) -> &'static str {
        self.0
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn snapshot(&self) {}
    fn save(&self) -> Vec<u8> {
        Vec::new()
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self(self.0))
    }
}

struct Empty200;
impl Module for Empty200 {
    fn id(&self) -> &'static str {
        "base:empty"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        for i in 0..200 {
            let name: &'static str = Box::leak(format!("base:e_{i:03}").into_boxed_str());
            b.system(EmptySys(name))?;
        }
        Ok(())
    }
}

#[test]
fn steady_state_200_empty_systems_zero_alloc() {
    let mut set = ModuleSet::new();
    set.add(Empty200);
    let mut world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            seed: 0,
        })
        .unwrap();

    // 预热
    for _ in 0..10 {
        world.step().unwrap();
    }

    ALLOCS.store(0, Ordering::SeqCst);
    COUNTING.store(true, Ordering::SeqCst);
    let t0 = Instant::now();
    for _ in 0..1000 {
        world.step().unwrap();
    }
    let elapsed_ns = t0.elapsed().as_nanos();
    COUNTING.store(false, Ordering::SeqCst);

    let allocs = ALLOCS.load(Ordering::SeqCst);
    let avg_us = (elapsed_ns as f64) / 1000.0 / 1000.0;
    eprintln!("200 empty systems: avg_step_us={avg_us:.2}, steady_allocs={allocs}");
    assert_eq!(allocs, 0, "稳态 1000 步调度路径不应发生堆分配");
}
