//! 混合工厂的逐刻样本，供前后对比使用。场景与 `mixed_factory` 相同，单线程推进整刻。
//! 平时经 `tools/compare_bench.py` 运行，见 docs/guides/scale-bench.md。
#![deny(unsafe_code)]

mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod cli;
    pub(super) mod tick;
}
#[allow(dead_code)]
mod mixed_site {
    pub(super) mod kinds;
    pub(super) mod run;
    pub(super) mod site;
}
use mixed_site::{run, site::Site};
use scale_curve::cli::{self, Case};
use scale_curve::tick::{tier, Plan, Tier};
use std::cell::RefCell;

#[global_allocator]
static GLOBAL: scale_curve::alloc::CountingAlloc = scale_curve::alloc::CountingAlloc;

/// 第 120 刻前后各机器才全部开工，更早的刻在测启动过程。
const WARMUP: usize = 120;

fn measure(n: usize, plan: Plan, storage: bool) -> Tier {
    let build = |n| RefCell::new(Site::build(n, storage).unwrap());
    let step = |s: &mut RefCell<Site>| run::step(s.get_mut(), None, &mut [0; 7]).unwrap();
    tier(n, plan, build, step, |s| {
        run::digest(&mut s.borrow_mut()).unwrap()
    })
}

fn main() {
    // 储能会改变电网走哪条求解路径，有无电池两种都测。
    cli::run(&[
        Case {
            name: "mixed_factory",
            unit: "machines",
            tiers: &[1_000, 10_000],
            full: &[100_000],
            cap_note: "",
            warmup: WARMUP,
            run: |n, plan| measure(n, plan, true),
        },
        Case {
            name: "mixed_factory_no_storage",
            unit: "machines",
            tiers: &[1_000, 10_000],
            full: &[100_000],
            cap_note: "",
            warmup: WARMUP,
            run: |n, plan| measure(n, plan, false),
        },
    ]);
}
