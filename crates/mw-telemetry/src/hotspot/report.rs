//! 热点报告：按累计耗时取 Top-N，输出 JSON。排序以键打破平局，输出稳定。

use super::table::{RegionKey, Stat, Table};
use serde_json::{json, Value};

fn ms(ns: u64) -> f64 {
    ns as f64 / 1e6
}

fn stat_json(s: &Stat, share_of: u64) -> Value {
    let share = if share_of == 0 {
        0.0
    } else {
        s.total_ns as f64 / share_of as f64
    };
    json!({"calls": s.calls, "work": s.work, "total_ms": ms(s.total_ns),
        "mean_us": if s.calls == 0 { 0.0 } else { s.total_ns as f64 / s.calls as f64 / 1e3 },
        "max_ms": ms(s.max_ns), "share": share})
}

fn region_json(r: RegionKey) -> Value {
    let side = 16i64 << r.shift;
    let (x0, z0) = (i64::from(r.x) * side, i64::from(r.z) * side);
    json!({"region": [r.x, r.z], "block_min": [x0, z0], "block_max": [x0 + side - 1, z0 + side - 1]})
}

fn merged(base: Value, extra: Value) -> Value {
    let (Value::Object(mut a), Value::Object(b)) = (base, extra) else {
        return Value::Null;
    };
    a.extend(b);
    Value::Object(a)
}

pub(super) fn build(t: &Table, top: usize, enabled: bool, sample_every: u32) -> Value {
    let sys_total: u64 = t.systems.values().map(|s| s.total_ns).sum();
    let mut systems: Vec<_> = t.systems.iter().collect();
    systems.sort_by(|a, b| b.1.total_ns.cmp(&a.1.total_ns).then(a.0.cmp(b.0)));
    let systems: Vec<Value> = systems
        .into_iter()
        .take(top)
        .map(|(n, s)| merged(json!({"system": n}), stat_json(s, sys_total)))
        .collect();

    let mut regions: Vec<_> = t.regions.iter().collect();
    regions.sort_by(|a, b| b.1.total_ns.cmp(&a.1.total_ns).then(a.0.cmp(b.0)));
    let reg_total: u64 = t.regions.values().map(|s| s.total_ns).sum();
    let regions: Vec<Value> = regions
        .into_iter()
        .take(top)
        .map(|((n, r), s)| {
            merged(
                merged(json!({"system": n}), region_json(*r)),
                stat_json(s, reg_total),
            )
        })
        .collect();

    let mut sites: Vec<_> = t.sites.iter().collect();
    sites.sort_by(|a, b| b.1 .1.total_ns.cmp(&a.1 .1.total_ns).then(a.0.cmp(b.0)));
    let sites: Vec<Value> = sites
        .into_iter()
        .take(top)
        .map(|((n, p), (r, s))| {
            let at = json!({"system": n, "pos": [p.0, p.1, p.2], "region": [r.x, r.z]});
            merged(at, stat_json(s, reg_total))
        })
        .collect();

    json!({"ok": true, "enabled": enabled, "sample_every": sample_every,
        "ticks": t.ticks, "sampled_ticks": t.sampled_ticks,
        "note": "系统级每拍计时；区域与站点级只在抽样拍计时，耗时为抽样拍累计。",
        "systems": systems, "regions": regions, "sites": sites})
}
