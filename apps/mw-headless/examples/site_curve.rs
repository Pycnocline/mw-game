//! 方块场地类子系统的逐刻样本：流体管线、多方块结构与信号报警灯，走游戏本体使用的接口。
//! 平时经 `tools/compare_bench.py` 运行，见 docs/guides/scale-bench.md。
#![deny(missing_docs, unsafe_code)]

mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod cli;
    pub(super) mod cover_case;
    pub(super) mod fluid_case;
    pub(super) mod structure_case;
    pub(super) mod tick;
}
use scale_curve::cli::{self, Case};
use scale_curve::tick::tier;
use scale_curve::{cover_case::Alarmed, fluid_case::Fluids, structure_case::Kilns};

#[global_allocator]
static GLOBAL: scale_curve::alloc::CountingAlloc = scale_curve::alloc::CountingAlloc;

fn main() {
    cli::run(&[
        Case {
            name: "fluid_lines",
            unit: "fluid_links",
            tiers: &[1_000, 10_000],
            full: &[50_000],
            cap_note: "",
            warmup: 40,
            run: |n, plan| tier(n, plan, Fluids::flowing, Fluids::step, Fluids::digest),
        },
        Case {
            name: "fluid_lines_stuck",
            unit: "fluid_links",
            tiers: &[1_000, 10_000],
            full: &[50_000],
            cap_note: "",
            warmup: 40,
            run: |n, plan| tier(n, plan, Fluids::mostly_stuck, Fluids::step, Fluids::digest),
        },
        Case {
            name: "cover_alarms",
            unit: "alarm_lamps",
            tiers: &[1_000, 10_000],
            full: &[],
            cap_note: "",
            warmup: 40,
            run: |n, plan| tier(n, plan, Alarmed::build, Alarmed::step, Alarmed::digest),
        },
        Case {
            name: "structures_edit",
            unit: "kilns",
            tiers: &[1_000, 10_000],
            full: &[],
            cap_note: "",
            warmup: 40,
            run: |n, plan| tier(n, plan, Kilns::build, Kilns::edit, Kilns::digest),
        },
        Case {
            name: "structures_load",
            unit: "kilns",
            tiers: &[1_000, 10_000],
            full: &[],
            cap_note: "",
            warmup: 40,
            run: |n, plan| tier(n, plan, Kilns::build, Kilns::load, Kilns::digest),
        },
    ]);
}
