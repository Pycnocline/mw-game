//! 分子系统规模曲线：每个子系统取三档规模，分别测每步耗时与分配次数。
//! cargo run --release --locked -p mw-headless --example scale_curve -- --help
#![deny(missing_docs, unsafe_code)]

mod scale_curve {
    pub(super) mod alloc;
    pub(super) mod joint;
    pub(super) mod machines;
    pub(super) mod measure;
    pub(super) mod report;
    pub(super) mod world_cases;
}

use mw_telemetry::SystemInfo;
use scale_curve::measure::tier;
use scale_curve::report::{print_table, to_json, Curve};
use scale_curve::{machines::*, world_cases::*};

#[global_allocator]
static GLOBAL: scale_curve::alloc::CountingAlloc = scale_curve::alloc::CountingAlloc;

/// 子系统登记：名称、单位、默认三档、`--full` 追加档与安全上限说明。
struct Case {
    name: &'static str,
    unit: &'static str,
    tiers: &'static [usize],
    full: &'static [usize],
    cap_note: &'static str,
    run: fn(usize, usize) -> scale_curve::measure::Tier,
}

const CASES: &[Case] = &[
    Case {
        name: "machines_star",
        unit: "machines",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "",
        run: |n, steps| tier(n, steps, Star::build, Star::step),
    },
    Case {
        name: "machines_trunk",
        unit: "machines",
        tiers: &[100, 500, 2_000],
        full: &[8_000],
        cap_note: "长干线供电求解随机器数约平方增长（Issue 1049）；默认上限 2000，--full 到 8000，十万台在修复前不可跑。",
        run: |n, steps| tier(n, steps, Trunk::build, Trunk::step),
    },
    Case {
        name: "logistics_links",
        unit: "item_links",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "",
        run: |n, steps| tier(n, steps, Chain::build, Chain::step),
    },
    Case {
        name: "logistics_command",
        unit: "item_links",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "",
        run: |n, steps| tier(n, steps, Chain::build, Chain::command),
    },
    Case {
        name: "storage_cabinets",
        unit: "cabinets",
        tiers: &[1_000, 5_000, 20_000],
        full: &[50_000],
        cap_note: "布置命令使 setup 随柜数平方增长（50000 柜约 19 秒）；默认上限 20000，--full 到 50000。",
        run: |n, steps| tier(n, steps, Cabinets::build, Cabinets::step),
    },
    Case {
        name: "save_world",
        unit: "item_links",
        tiers: &[1_000, 10_000, 100_000],
        full: &[],
        cap_note: "存档对象为物流世界，规模与 logistics_links 相同。",
        run: |n, steps| tier(n, steps, Chain::build, Chain::save),
    },
];

fn main() {
    let (mut full, mut steps, mut only, mut out) = (false, 20_usize, None::<String>, None);
    let mut joint = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--joint-commands" => joint = Some(args.next().unwrap().parse::<usize>().unwrap()),
            "--full" => full = true,
            "--steps" => steps = args.next().unwrap().parse().unwrap(),
            "--only" => only = args.next(),
            "--out" => out = args.next(),
            "--list" => {
                for c in CASES {
                    println!("{} {} {:?} full+{:?}", c.name, c.unit, c.tiers, c.full);
                }
                return;
            }
            "--help" | "-h" => {
                println!("scale_curve [--full] [--steps 20] [--only 名称,名称] [--out 文件.json] [--list]");
                println!("scale_curve --joint-commands 2000 [--steps 20]   单独测量联合命令");
                println!("默认每个子系统三档；--full 追加修复前仍可跑的更高档。输出 mw-game/scale-curve/v1。");
                return;
            }
            _ => panic!("unknown option {arg}"),
        }
    }
    assert!(steps > 0);
    if let Some(n) = joint {
        assert!(n > 0 && !full && only.is_none() && out.is_none());
        return scale_curve::joint::measure(n, steps);
    }
    let curves: Vec<Curve> = CASES
        .iter()
        .filter(|c| {
            only.as_ref()
                .is_none_or(|o| o.split(',').any(|x| x == c.name))
        })
        .map(|c| {
            let sizes = c.tiers.iter().chain(if full { c.full } else { &[] });
            Curve {
                name: c.name,
                unit: c.unit,
                cap_note: c.cap_note,
                tiers: sizes.map(|&n| (c.run)(n, steps)).collect(),
            }
        })
        .collect();
    print_table(&curves);
    let json = to_json(&curves, full, SystemInfo::collect().to_json());
    match out {
        Some(path) => std::fs::write(path, json).unwrap(),
        None => println!("{json}"),
    }
}
