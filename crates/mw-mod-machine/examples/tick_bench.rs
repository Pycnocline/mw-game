//! 加工系统每拍的堆分配次数与耗时：`cargo run --release -p mw-mod-machine --example tick_bench`。
//! 只用公开接口，可在改动前后分别运行对照。

use mw_mod_machine::{AllocStrategy, MachineModule, RecipeSpec, MACHINE_ID};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use std::alloc::{GlobalAlloc, Layout, System as SysAlloc};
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

fn main() {
    let recipe = RecipeSpec {
        id: 1,
        name: "base:stamp_copper_plate".into(),
        min_tier: 1,
        inputs: vec![(1, 2)],
        outputs: vec![(2, 1)],
        duration_ms: 1_000,
        power: 20,
    };
    for n in [100_i32, 1_000, 10_000] {
        let mut set = ModuleSet::new();
        set.add(MachineModule::new(
            AllocStrategy::Flow,
            vec![recipe.clone()],
        ));
        let mut w = set
            .build(WorldConfig {
                seed: 1,
                tick_ms: 50,
                threads: 1,
            })
            .unwrap();
        let mut op = 0;
        let mut send = |w: &mut mw_runtime::World, text: String| {
            op += 1;
            let expected_revision = w.revision(MACHINE_ID).unwrap();
            w.submit(RawCmd {
                player: 1,
                op,
                expected_revision,
                target: MACHINE_ID.into(),
                payload: text.into_bytes(),
            })
            .unwrap();
        };
        for i in 0..n {
            let (x, z) = (i % 100, i / 100);
            send(&mut w, format!("place_machine {x} 2 {z} 1 2 64"));
            send(&mut w, format!("order {x} 2 {z} 1 1000000"));
            send(&mut w, format!("insert {x} 2 {z} 1 1000000"));
        }
        send(&mut w, format!("power {}", n * 20));
        w.advance(500).unwrap();
        let steps = 40;
        let (a0, t0) = (ALLOCS.load(Ordering::Relaxed), Instant::now());
        for _ in 0..steps {
            w.advance(50).unwrap();
        }
        let (a1, dt) = (ALLOCS.load(Ordering::Relaxed), t0.elapsed());
        println!(
            "{n:>6} 台机器: 每拍 {:>9.1} 次分配, {:>10.1} µs",
            (a1 - a0) as f64 / f64::from(steps),
            dt.as_secs_f64() * 1e6 / f64::from(steps)
        );
    }
}
