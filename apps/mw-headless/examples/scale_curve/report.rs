//! 版本化 JSON 报告 `mw-game/scale-curve/v1`。
use super::measure::Tier;
use serde_json::{json, Value};

/// 报告格式名。
pub const FORMAT: &str = "mw-game/scale-curve/v1";

/// 一个子系统的曲线。
pub struct Curve {
    /// 子系统名。
    pub name: &'static str,
    /// 规模的计量单位。
    pub unit: &'static str,
    /// 修复前安全上限说明；没有则为空。
    pub cap_note: &'static str,
    /// 各档结果，按规模升序。
    pub tiers: Vec<Tier>,
}

fn tier_json(t: &Tier) -> Value {
    json!({
        "n": t.n,
        "setup_ns": t.setup_ns,
        "step": {
            "n": t.step.n, "min_ns": t.step.min_ns, "median_ns": t.step.median_ns,
            "p99_ns": t.step.p99_ns, "mean_ns": t.step.mean_ns, "total_ns": t.step.total_ns,
        },
        "allocs_per_step": t.allocs_per_step,
        "bytes_per_step": t.bytes_per_step,
        "live_bytes": t.live_bytes,
        "digest": format!("{:016x}", t.digest),
    })
}

/// 汇总成 JSON 文本。`full` 表示是否带 `--full` 档。
pub fn to_json(curves: &[Curve], full: bool, system: Value) -> String {
    let cases: Vec<_> = curves
        .iter()
        .map(|c| {
            json!({
                "name": c.name, "unit": c.unit, "cap_note": c.cap_note,
                "tiers": c.tiers.iter().map(tier_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({
        "format": FORMAT, "full": full, "system": system, "cases": cases,
    }))
    .unwrap()
}

/// 终端摘要：每档规模、中位步耗时与每步分配次数。
pub fn print_table(curves: &[Curve]) {
    for c in curves {
        println!("{} (单位 {})", c.name, c.unit);
        for t in &c.tiers {
            println!(
                "  n={:>7} setup={:>9.1}ms median={:>10.3}ms p99={:>10.3}ms allocs/step={:>10.1}",
                t.n,
                t.setup_ns as f64 / 1e6,
                t.step.median_ns as f64 / 1e6,
                t.step.p99_ns as f64 / 1e6,
                t.allocs_per_step
            );
        }
    }
}
