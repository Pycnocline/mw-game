//! 打印、JSON 与回归阈值。
use super::run::{Dist, Run, PHASES};
use super::site::Site;
use serde_json::json;

/// 分配次数随机器数增长指数的上限。1 是线性；留出余量给哈希表扩容。
const MAX_ALLOC_SLOPE: f64 = 1.3;

/// 场景构成。
pub struct Shape {
    machines: usize,
    kinds: usize,
    recipes: usize,
    lines: usize,
    batteries: usize,
}

impl Shape {
    pub fn of(site: &Site) -> Self {
        Self {
            machines: site.machines.len(),
            kinds: site.kinds,
            recipes: site.recipes,
            lines: site.lines,
            batteries: site.batteries,
        }
    }
}

fn ms(ns: u64) -> f64 {
    ns as f64 / 1e6
}

pub fn print(n: usize, run: &Run, site: &Site) {
    eprintln!(
        "n={n} 加工机器={} 发电机={} threads={} 机器种类={} 配方={} 物流线={} 电池={} 做过活={} 在途={} 成品={} 分配/步={:.0} 字节/步={:.0} 摘要={:016x}",
        site.machines.len(),
        site.generators,
        run.threads,
        site.kinds,
        site.recipes,
        site.lines,
        site.batteries,
        run.worked,
        run.in_transit,
        run.delivered,
        run.allocs_per_step,
        run.bytes_per_step,
        run.digest
    );
    for (name, s) in PHASES.iter().zip(&run.phases) {
        eprintln!(
            "  {name:<13} p50={:9.3}ms p99={:9.3}ms max={:9.3}ms",
            ms(s.median_ns),
            ms(s.p99_ns),
            ms(s.max_ns)
        );
    }
    eprintln!(
        "  save          p50={:9.3}ms max={:9.3}ms bytes={}",
        ms(run.save.median_ns),
        ms(run.save.max_ns),
        run.save_bytes
    );
}

fn stat(s: &Dist) -> serde_json::Value {
    json!({"median_ns": s.median_ns, "p99_ns": s.p99_ns, "max_ns": s.max_ns})
}

pub fn json(results: &[(usize, Shape, Vec<Run>)], storage: bool, steps: usize) -> String {
    let tiers: Vec<_> = results
        .iter()
        .map(|(n, shape, runs)| {
            let runs: Vec<_> = runs
                .iter()
                .map(|r| {
                    let phases: serde_json::Map<_, _> = PHASES
                        .iter()
                        .zip(&r.phases)
                        .map(|(name, s)| (name.to_string(), stat(s)))
                        .collect();
                    json!({
                        "threads": r.threads,
                        "phases": phases,
                        "save": stat(&r.save),
                        "save_bytes": r.save_bytes,
                        "allocs_per_step": r.allocs_per_step,
                        "bytes_per_step": r.bytes_per_step,
                        "live_bytes": r.live_bytes,
                        "digest": format!("{:016x}", r.digest),
                        "worked": r.worked,
                        "in_transit": r.in_transit,
                        "delivered": r.delivered,
                    })
                })
                .collect();
            json!({
                "n": n, "machines": shape.machines, "kinds": shape.kinds,
                "recipes": shape.recipes, "lines": shape.lines,
                "batteries": shape.batteries, "runs": runs,
            })
        })
        .collect();
    let doc = json!({
        "format": "mw-game/mixed-factory/v1",
        "storage": storage,
        "steps": steps,
        "tiers": tiers,
    });
    format!("{doc:#}")
}

/// 相邻两档的单线程分配次数增长指数超过上限即失败。分配次数不依赖机器快慢。
pub fn check(results: &[(usize, Shape, Vec<Run>)]) -> Result<(), String> {
    if results
        .iter()
        .any(|r| r.2[0].delivered == 0 && r.2[0].in_transit == 0)
    {
        return Err("物流线没有任何货物在途或入箱，场景没有跑起来".into());
    }
    for pair in results.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let (x, y) = (a.2[0].allocs_per_step, b.2[0].allocs_per_step);
        if x <= 0.0 || y <= 0.0 || a.0 == b.0 {
            continue;
        }
        let slope = (y / x).ln() / (b.0 as f64 / a.0 as f64).ln();
        eprintln!("分配增长指数 {}→{}：{slope:.2}", a.0, b.0);
        if slope > MAX_ALLOC_SLOPE {
            return Err(format!("分配增长指数 {slope:.2} 超过 {MAX_ALLOC_SLOPE}"));
        }
    }
    Ok(())
}
