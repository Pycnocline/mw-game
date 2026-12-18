//! 从帧记录得出结论：卡顿帧、分段占比和诊断提示。

use crate::hub::{Frame, Telemetry};
use crate::stats::{percentile, FrameStats};
use serde_json::{json, Value};

/// 默认卡顿阈值：中位帧时间的三倍，但不低于 20 毫秒。
pub fn default_threshold_us(frames: &[Frame]) -> u64 {
    let mut dt: Vec<u64> = frames.iter().map(|f| f.dt_us).collect();
    dt.sort_unstable();
    (percentile(&dt, 50.0) * 3).max(20_000)
}

pub fn hitches(frames: &[Frame], threshold_us: u64) -> Vec<Value> {
    frames
        .iter()
        .filter(|f| f.dt_us > threshold_us)
        .map(|f| {
            let worst = f.spans.iter().max_by_key(|s| s.1);
let named: u64 = f.spans.iter().map(|s| s.1).sum();
            json!({
                "frame": f.index, "t_ms": f.t_ms, "dt_ms": f.dt_us as f64 / 1000.0,
                "worst_span": worst.map(|s| s.0),
                "worst_span_ms": worst.map_or(0.0, |s| s.1 as f64 / 1000.0),
                "unaccounted_ms": f.dt_us.saturating_sub(named) as f64 / 1000.0,
                "spans_ms": f.spans.iter().map(|(n, u)| json!([n, *u as f64 / 1000.0])).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// 一个分段的汇总行。
#[derive(Clone, Debug, PartialEq)]
pub struct SpanRow {
    pub name: &'static str,
    pub avg_ms: f64,
    pub max_ms: f64,
    /// 占平均帧时间的比例，0 至 1。
    pub share: f64,
}

/// 每个分段在这些帧里的平均耗时、占比与单帧最大值，耗时从高到低。
pub fn breakdown_rows(frames: &[Frame]) -> Vec<SpanRow> {
    let n = frames.len().max(1) as f64;
    let avg_dt = frames.iter().map(|f| f.dt_us).sum::<u64>() as f64 / n;
    let mut names: Vec<&'static str> = frames
        .iter()
        .flat_map(|f| f.spans.iter().map(|s| s.0))
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut rows: Vec<SpanRow> = names
        .into_iter()
        .map(|name| {
            let us: Vec<u64> = frames
                .iter()
                .map(|f| f.spans.iter().filter(|s| s.0 == name).map(|s| s.1).sum())
                .collect();
            let avg = us.iter().sum::<u64>() as f64 / n;
            let max = us.iter().copied().max().unwrap_or(0);
            let share = if avg_dt > 0.0 { avg / avg_dt } else { 0.0 };
            SpanRow {
                name,
                avg_ms: avg / 1000.0,
                max_ms: max as f64 / 1000.0,
                share,
            }
        })
        .collect();
    rows.sort_by(|a, b| b.avg_ms.total_cmp(&a.avg_ms));
    rows
}

/// [`breakdown_rows`] 的 JSON 形式。
pub fn breakdown(frames: &[Frame]) -> Vec<Value> {
    breakdown_rows(frames)
        .into_iter()
        .map(|r| {
            json!({
                "span": r.name, "avg_ms": r.avg_ms, "max_ms": r.max_ms,
                "share": (r.share * 1000.0).round() / 1000.0,
            })
        })
        .collect()
}

/// 给 AI 与开发者的文字结论。每条都带依据的数字。
pub fn diagnose(hub: &Telemetry, last: usize) -> Vec<String> {
    let frames = hub.recent_frames(if last == 0 { usize::MAX } else { last });
    if frames.len() < 30 {
        return vec![format!(
            "样本不足：只有 {} 帧，至少需要 30 帧。",
            frames.len()
        )];
    }
    let dts: Vec<u64> = frames.iter().map(|f| f.dt_us).collect();
    let s = FrameStats::from_micros(&dts);
    let mut out = vec![format!(
        "{} 帧：平均 {:.1} FPS（1% 低帧 {:.1}），帧时间 p50 {:.2} / p99 {:.2} / 最大 {:.2} 毫秒。",
        s.count, s.fps, s.low1_fps, s.p50_ms, s.p99_ms, s.max_ms
    )];
    if s.fps < 55.0 {
        out.push(format!("平均帧率低于 55（{:.1}），整体偏慢。", s.fps));
    }
    let hits = hitches(&frames, default_threshold_us(&frames));
    if !hits.is_empty() {
        let worst = hits
            .iter()
            .max_by(|a, b| a["dt_ms"].as_f64().total_cmp_opt(b["dt_ms"].as_f64()))
            .unwrap();
        out.push(format!(
            "出现 {} 次卡顿（> 阈值），最严重第 {} 帧 {:.1} 毫秒，主要耗时分段：{}。",
            hits.len(),
            worst["frame"],
            worst["dt_ms"].as_f64().unwrap_or(0.0),
            worst["worst_span"]
        ));
    }
    if s.p99_ms > s.p50_ms * 2.5 {
        out.push(format!(
            "p99 是 p50 的 {:.1} 倍，帧时间不稳，查卡顿帧的分段。",
            s.p99_ms / s.p50_ms.max(0.001)
        ));
    }
    let rows = breakdown(&frames);
    if let Some(top) = rows.first() {
        out.push(format!(
            "最耗时分段 {}：平均 {:.2} 毫秒，占帧时间 {:.0}%。",
            top["span"],
            top["avg_ms"].as_f64().unwrap_or(0.0),
            top["share"].as_f64().unwrap_or(0.0) * 100.0
        ));
    }
    let gpu_ms = hub.lock().gauges.get("gpu.frame_ms").copied();
    match gpu_ms {
        Some(g) if g > s.p50_ms * 0.8 => out.push(format!(
            "GPU 耗时 {g:.2} 毫秒，接近帧时间中位数 {:.2}：瓶颈在显卡，优先减绘制量、阴影或分辨率。", s.p50_ms)),
        Some(g) => out.push(format!(
            "GPU 耗时 {g:.2} 毫秒，远低于帧时间中位数 {:.2}：瓶颈在 CPU 或等待同步，看分段与线程占用。", s.p50_ms)),
        None => out.push("没有 GPU 耗时数据：设备不支持时间戳查询，无法区分 CPU 与 GPU 瓶颈。".into()),
    }
    let named: u64 = frames
        .iter()
        .map(|f| f.spans.iter().map(|s| s.1).sum::<u64>())
        .sum();
    let total: u64 = dts.iter().sum();
    if !rows.is_empty() && total > 0 && (total.saturating_sub(named) as f64 / total as f64) > 0.4 {
        out.push(
            "超过 40% 的帧时间不在任何已记录分段内：可能在等垂直同步、呈现或未埋点的代码。".into(),
        );
    }
    out
}

trait CmpOpt {
    fn total_cmp_opt(self, other: Option<f64>) -> std::cmp::Ordering;
}
impl CmpOpt for Option<f64> {
    fn total_cmp_opt(self, other: Option<f64>) -> std::cmp::Ordering {
        self.unwrap_or(0.0).total_cmp(&other.unwrap_or(0.0))
    }
}
