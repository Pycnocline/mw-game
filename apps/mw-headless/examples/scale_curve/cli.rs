//! 场景示例共用的命令行：登记一组场景，按参数逐个测量，输出 JSON 报告。
use super::tick::{case_json, report_json, Plan, Tier};

/// 一个场景：名称、单位、默认档、`--full` 追加档与安全上限说明。
pub struct Case {
    /// 场景名，全部示例里唯一。
    pub name: &'static str,
    /// 规模的单位。
    pub unit: &'static str,
    /// 默认档位。
    pub tiers: &'static [usize],
    /// `--full` 追加的档位。
    pub full: &'static [usize],
    /// 档位上限的原因，没有就留空。
    pub cap_note: &'static str,
    /// 默认预热刻数，要长到场景进入稳态。
    pub warmup: usize,
    /// 测一档。
    pub run: fn(usize, Plan) -> Tier,
}

/// 示例的 `main`：参数含义见 `tools/bench_exec.py` 开头。
pub fn run(cases: &[Case]) {
    let (mut warmup, mut ticks, mut max_n) = (None, 400_usize, usize::MAX);
    let (mut min_n, mut full, mut time_only) = (0_usize, false, false);
    let (mut only, mut out) = (None::<String>, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut number = || args.next().unwrap().parse::<usize>().unwrap();
        match arg.as_str() {
            "--warmup" => warmup = Some(number()),
            "--ticks" => ticks = number(),
            "--max-n" => max_n = number(),
            "--min-n" => min_n = number(),
            "--full" => full = true,
            "--time-only" => time_only = true,
            "--only" => only = args.next(),
            "--out" => out = args.next(),
            "--list" => {
                for c in cases {
                    println!("{} {} {:?} full+{:?}", c.name, c.unit, c.tiers, c.full);
                }
                return;
            }
            _ => panic!("unknown option {arg}"),
        }
    }
    assert!(ticks > 0);
    let picked = |c: &&Case| {
        only.as_ref()
            .is_none_or(|o| o.split(',').any(|x| x == c.name))
    };
    let reports: Vec<String> = cases
        .iter()
        .filter(picked)
        .map(|c| {
            let plan = Plan {
                warmup: warmup.unwrap_or(c.warmup),
                ticks,
                time_only,
            };
            let sizes = c.tiers.iter().chain(if full { c.full } else { &[] });
            let tiers: Vec<_> = sizes
                .filter(|&n| (min_n..=max_n).contains(n))
                .map(|&n| (c.run)(n, plan))
                .collect();
            case_json(c.name, c.unit, c.cap_note, &tiers)
        })
        .collect();
    let json = report_json(&reports);
    match out {
        Some(path) => std::fs::write(path, json).unwrap(),
        None => println!("{json}"),
    }
}
