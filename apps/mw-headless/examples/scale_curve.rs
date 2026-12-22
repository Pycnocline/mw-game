//! 分子系统规模曲线：每个子系统取三档规模，输出每刻原始耗时与分配次数。
//! 平时经 `tools/run_scale_bench.py` 或 `tools/compare_bench.py` 运行，见 docs/guides/scale-bench.md。
#![deny(missing_docs, unsafe_code)]

mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod edit_cases;
    pub(super) mod joint;
    pub(super) mod light_cases;
    pub(super) mod machines;
    pub(super) mod mesh_cases;
    pub(super) mod probe;
    pub(super) mod tick;
    pub(super) mod world_cases;
}

use scale_curve::probe::{Degrade, Probe};
use scale_curve::tick::{case_json, report_json, tier, Plan, Tier};
use scale_curve::{
    edit_cases::*, light_cases::Lit, machines::*, mesh_cases::Terrain, world_cases::*,
};
use std::ops::RangeInclusive;

#[global_allocator]
static GLOBAL: scale_curve::alloc::CountingAlloc = scale_curve::alloc::CountingAlloc;

/// 子系统登记：名称、单位、默认三档、`--full` 追加档与安全上限说明。
struct Case {
    name: &'static str,
    unit: &'static str,
    tiers: &'static [usize],
    full: &'static [usize],
    cap_note: &'static str,
    /// 采样刻数。整个窗口内场景都在工作，不会跑空。
    ticks: usize,
    run: fn(usize, Plan) -> Tier,
}

const CASES: &[Case] = &[
    Case {
        name: "machines_star",
        unit: "machines",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "",
        ticks: 400,
        run: |n, plan| tier(n, plan, Star::build, Star::step, Star::digest),
    },
    Case {
        name: "machines_trunk",
        unit: "machines",
        tiers: &[100, 500, 2_000],
        full: &[8_000],
        cap_note: "长干线供电求解随机器数约平方增长（Issue 1049）；默认上限 2000，--full 到 8000，十万台在修复前不可跑。",
        ticks: 400,
        run: |n, plan| tier(n, plan, Trunk::build, Trunk::step, Trunk::digest),
    },
    Case {
        name: "logistics_links",
        unit: "item_links",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "",
        ticks: 400,
        run: |n, plan| tier(n, plan, Chain::build, Chain::step, Chain::digest),
    },
    Case {
        name: "logistics_command",
        unit: "item_links",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "",
        ticks: 400,
        run: |n, plan| tier(n, plan, Chain::build, Chain::command, Chain::digest),
    },
    Case {
        name: "storage_cabinets",
        unit: "cabinets",
        tiers: &[1_000, 5_000, 20_000],
        full: &[50_000],
        cap_note: "布置命令使 setup 随柜数平方增长（50000 柜约 19 秒）；默认上限 20000，--full 到 50000。",
        ticks: 400,
        run: |n, plan| tier(n, plan, Cabinets::build, Cabinets::step, Cabinets::digest),
    },
    Case {
        name: "save_world",
        unit: "item_links",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "存档对象为物流世界，规模与 logistics_links 相同。",
        ticks: 120,
        run: |n, plan| tier(n, plan, Chain::build, Chain::save, Chain::digest),
    },
    Case {
        name: "items_relink",
        unit: "item_links",
        tiers: &[1_000, 10_000, 50_000],
        full: &[],
        cap_note: "每刻拆一条互不相连的管线再接回，箱子为空。",
        ticks: 120,
        run: |n, plan| tier(n, plan, Relink::items, Relink::step, Relink::digest),
    },
    Case {
        name: "fluids_relink",
        unit: "fluid_links",
        tiers: &[1_000, 10_000, 50_000],
        full: &[],
        cap_note: "同 items_relink，换成流体管线。",
        ticks: 120,
        run: |n, plan| tier(n, plan, Relink::fluids, Relink::step, Relink::digest),
    },
    Case {
        name: "routed_edit",
        unit: "pipe_cells",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "16 个源箱持续送货，每十刻拆一格再装回。",
        ticks: 100,
        run: |n, plan| tier(n, plan, Routed::build, Routed::step, Routed::digest),
    },
    Case {
        name: "light_edit",
        unit: "chunks",
        tiers: &[300, 1_200, 5_000],
        full: &[],
        cap_note: "",
        ticks: 400,
        run: |n, plan| tier(n, plan, Lit::build, Lit::edit, Lit::digest),
    },
    Case {
        name: "light_reload",
        unit: "chunks",
        tiers: &[300, 1_200, 5_000],
        full: &[],
        cap_note: "",
        ticks: 400,
        run: |n, plan| tier(n, plan, Lit::build, Lit::reload, Lit::digest),
    },
    Case {
        name: "chunk_mesh",
        unit: "chunks",
        tiers: &[400, 1_600],
        full: &[],
        cap_note: "",
        ticks: 400,
        run: |n, plan| tier(n, plan, Terrain::build, Terrain::step, Terrain::digest),
    },
];

/// 只供判定器自检，不进默认清单。
const PROBE_TIERS: [usize; 2] = [200, 800];

const HELP: &str = "scale_curve [--full] [--only 名称,名称] [--out 文件.json] [--list]
  --warmup 40       每档丢弃的预热刻数
  --ticks N         覆盖每档采样刻数（默认按场景固定）
  --max-n N         跳过更大的档
  --min-n N         跳过更小的档
  --time-only       跳过分配计数轮
  --probe 方式      只跑判定器自检负载：none、slower、quadratic、alloc
scale_curve --joint-commands 2000 [--steps 20]   单独测量联合命令";

fn probe(kind: &str, plan: Plan, sizes_in: &RangeInclusive<usize>) -> String {
    let degrade = match kind {
        "none" => Degrade::None,
        "slower" => Degrade::Slower,
        "quadratic" => Degrade::Quadratic,
        "alloc" => Degrade::Alloc,
        "rare" => Degrade::Rare,
        "spike" => Degrade::Spike,
        _ => panic!("unknown probe {kind}"),
    };
    let tiers: Vec<_> = PROBE_TIERS
        .into_iter()
        .filter(|n| sizes_in.contains(n))
        .map(|n| {
            let build = |n| Probe::build(n, degrade);
            tier(n, plan, build, Probe::step, Probe::digest)
        })
        .collect();
    case_json("selfcheck_probe", "cells", "", &tiers)
}

fn main() {
    let (mut full, mut only, mut out, mut kind) = (false, None::<String>, None, None);
    let (mut joint, mut steps, mut ticks, mut min_n) = (None, 20_usize, None, 0_usize);
    let (mut warmup, mut max_n, mut time_only) = (40_usize, usize::MAX, false);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().unwrap().parse::<usize>().unwrap();
        match arg.as_str() {
            "--joint-commands" => joint = Some(number()),
            "--steps" => steps = number(),
            "--warmup" => warmup = number(),
            "--ticks" => ticks = Some(number()),
            "--max-n" => max_n = number(),
            "--min-n" => min_n = number(),
            "--full" => full = true,
            "--time-only" => time_only = true,
            "--only" => only = args.next(),
            "--probe" => kind = args.next(),
            "--out" => out = args.next(),
            "--list" => {
                for c in CASES {
                    println!("{} {} {:?} full+{:?}", c.name, c.unit, c.tiers, c.full);
                }
                return;
            }
            "--help" | "-h" => return println!("{HELP}"),
            _ => panic!("unknown option {arg}"),
        }
    }
    assert!(steps > 0 && ticks != Some(0));
    if let Some(n) = joint {
        assert!(n > 0 && !full && only.is_none() && out.is_none());
        return scale_curve::joint::measure(n, steps);
    }
    let plan = |default| Plan {
        warmup,
        ticks: ticks.unwrap_or(default),
        time_only,
    };
    let sizes_in = min_n..=max_n;
    let picked = |name| {
        only.as_ref()
            .is_none_or(|o| o.split(',').any(|x| x == name))
    };
    let cases: Vec<String> = match kind {
        Some(kind) => vec![probe(&kind, plan(400), &sizes_in)],
        None => CASES
            .iter()
            .filter(|c| picked(c.name))
            .map(|c| {
                let sizes = c.tiers.iter().chain(if full { c.full } else { &[] });
                let tiers: Vec<_> = sizes
                    .filter(|n| sizes_in.contains(*n))
                    .map(|&n| (c.run)(n, plan(c.ticks)))
                    .collect();
                case_json(c.name, c.unit, c.cap_note, &tiers)
            })
            .collect(),
    };
    let json = report_json(&cases);
    match out {
        Some(path) => std::fs::write(path, json).unwrap(),
        None => println!("{json}"),
    }
}
