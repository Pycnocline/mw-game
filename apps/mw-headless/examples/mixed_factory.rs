//! 混合工厂规模基准：一张电网上多种机器与配方、分叉物品管、电池，经生产宿主推进（Issue 1780）。
//! cargo run --release --locked -p mw-headless --example mixed_factory -- --help
#![deny(unsafe_code)]

mod scale_curve {
    pub(super) mod alloc;
}
mod mixed_site {
    pub(super) mod kinds;
    pub(super) mod report;
    pub(super) mod run;
    pub(super) mod site;
}
use mixed_site::{report, run};

#[global_allocator]
static GLOBAL: scale_curve::alloc::CountingAlloc = scale_curve::alloc::CountingAlloc;

const HELP: &str = "mixed_factory [--sizes 1000,10000] [--threads 1,2,4,8] [--steps 100] [--warmup 20] \
[--no-storage] [--game] [--short] [--check] [--out 文件.json]\n--check：分配次数随机器数的增长指数超过上限时失败。状态摘要随线程数不同总是失败。\n\
--game：走游戏宿主入口，缺电时轮流开工。--short：只给一半发电机加燃料，量缺电时的开销。";

fn list(v: &str) -> Result<Vec<usize>, String> {
    v.split(',')
        .map(|s| {
            s.parse::<usize>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or(format!("需要正整数：{s}"))
        })
        .collect()
}

fn main() -> Result<(), String> {
    let (mut sizes, mut threads) = (vec![1_000, 10_000], vec![1, 2, 4, 8]);
    let (mut steps, mut warmup, mut storage, mut check) = (100, 20, true, false);
    let (mut game, mut short) = (false, false);
    let mut out = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} 缺少参数"));
        match arg.as_str() {
            "--sizes" => sizes = list(&value()?)?,
            "--threads" => threads = list(&value()?)?,
            "--steps" => steps = list(&value()?)?[0],
            "--warmup" => warmup = list(&value()?)?[0],
            "--out" => out = Some(value()?),
            "--no-storage" => storage = false,
            "--check" => check = true,
            "--game" => game = true,
            "--short" => short = true,
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(format!("未知选项 {arg}")),
        }
    }
    let mut results = Vec::new();
    for &n in &sizes {
        let mut runs: Vec<run::Run> = Vec::new();
        let mut shape = None;
        for &t in &threads {
            let (site, one) = run::run(n, storage, t, warmup, steps, 5, (game, short))?;
            shape = Some(report::Shape::of(&site));
            report::print(n, &one, &site);
            if let Some(first) = runs.first() {
                if first.digest != one.digest {
                    return Err(format!(
                        "{n} 台：{} 线程与 {t} 线程的工业状态不同",
                        first.threads
                    ));
                }
            }
            runs.push(one);
        }
        results.push((n, shape.ok_or("没有线程档")?, runs));
    }
    let json = report::json(&results, storage, steps);
    match out {
        Some(path) => std::fs::write(path, json).map_err(|e| e.to_string())?,
        None => println!("{json}"),
    }
    if check {
        report::check(&results)?;
    }
    Ok(())
}
