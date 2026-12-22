//! 汇总采样并写出 `gpu-bench.md` 与 `gpu-bench.json`。

use mw_graphics::GpuParts;
use serde_json::{json, Value};
use std::{fs, path::Path};

pub(super) struct Sample {
    pub cpu_ms: f32,
    pub gpu_ms: Option<f32>,
    pub parts: Option<GpuParts>,
}

pub(super) struct Station {
    pub key: &'static str,
    pub title: &'static str,
    pub drawn_chunks: usize,
    pub draw_calls: usize,
    pub samples: Vec<Sample>,
}

pub(super) struct Head {
    pub adapter: String,
    pub backend: String,
    pub driver: String,
    pub size: [u32; 2],
    pub tier: String,
    pub build: String,
}

/// 显示顺序即表格列顺序。
const COLUMNS: [(&str, &str); 6] = [
    ("gpu", "显卡整帧"),
    ("shadow", "阴影"),
    ("opaque", "不透明"),
    ("sky", "天空"),
    ("translucent", "半透明"),
    ("cpu", "处理器提交"),
];

fn values(samples: &[Sample], column: &str) -> Vec<f32> {
    samples
        .iter()
        .filter_map(|s| match column {
            "gpu" => s.gpu_ms,
            "shadow" => s.parts.map(|p| p.shadow),
            "opaque" => s.parts.map(|p| p.opaque),
            "sky" => s.parts.map(|p| p.sky),
            "translucent" => s.parts.map(|p| p.translucent),
            _ => Some(s.cpu_ms),
        })
        .collect()
}

/// 最近秩分位数；没有样本时为 `None`。
fn percentile(mut values: Vec<f32>, p: f32) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    let rank = (p * values.len() as f32).ceil() as usize;
    values.get(rank.saturating_sub(1)).copied()
}

fn cell(samples: &[Sample], column: &str) -> String {
    match (
        percentile(values(samples, column), 0.5),
        percentile(values(samples, column), 0.95),
    ) {
        (Some(mid), Some(high)) => format!("{mid:.2} / {high:.2}"),
        _ => "测不到".to_string(),
    }
}

fn markdown(head: &Head, stations: &[Station]) -> String {
    let mut out = format!(
        "# 显卡耗时\n\n显卡 `{}`（{}，驱动 {}），画面 {}×{}，档位 {}，版本 {}。\n\
         单位毫秒，每格是中位数 / 95 分位。\n\n| 机位 |",
        head.adapter, head.backend, head.driver, head.size[0], head.size[1], head.tier, head.build
    );
    for (_, title) in COLUMNS {
        out.push_str(&format!(" {title} |"));
    }
    out.push_str(" 区块数 | 绘制调用 |\n|");
    out.push_str(&" --- |".repeat(COLUMNS.len() + 3));
    out.push('\n');
    for s in stations {
        out.push_str(&format!("| {} |", s.title));
        for (column, _) in COLUMNS {
            out.push_str(&format!(" {} |", cell(&s.samples, column)));
        }
        out.push_str(&format!(" {} | {} |\n", s.drawn_chunks, s.draw_calls));
    }
    out
}

fn to_json(head: &Head, stations: &[Station]) -> Value {
    let stations: Vec<Value> = stations
        .iter()
        .map(|s| {
            let columns: serde_json::Map<String, Value> = COLUMNS
                .iter()
                .map(|(column, _)| {
                    let v = values(&s.samples, column);
                    let stats = json!({
                        "p50": percentile(v.clone(), 0.5),
                        "p95": percentile(v, 0.95),
                    });
                    (column.to_string(), stats)
                })
                .collect();
            json!({
                "key": s.key,
                "drawn_chunks": s.drawn_chunks,
                "draw_calls": s.draw_calls,
                "samples": s.samples.len(),
                "ms": columns,
            })
        })
        .collect();
    json!({
        "schema": "mw-game/gpu-bench/v1",
        "adapter": head.adapter,
        "backend": head.backend,
        "driver": head.driver,
        "size": head.size,
        "tier": head.tier,
        "build": head.build,
        "stations": stations,
    })
}

pub(super) fn write(dir: &Path, head: &Head, stations: &[Station]) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("写入报告失败：{e}");
    fs::create_dir_all(dir).map_err(fail)?;
    let md = markdown(head, stations);
    fs::write(dir.join("gpu-bench.md"), &md).map_err(fail)?;
    let text = serde_json::to_string_pretty(&to_json(head, stations)).map_err(|e| e.to_string())?;
    fs::write(dir.join("gpu-bench.json"), text).map_err(fail)?;
    println!("{md}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(gpu_ms: Option<f32>) -> Sample {
        Sample {
            cpu_ms: 1.,
            gpu_ms,
            parts: None,
        }
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let v = vec![4., 1., 3., 2.];
        assert_eq!(percentile(v.clone(), 0.5), Some(2.));
        assert_eq!(percentile(v, 0.95), Some(4.));
        assert_eq!(percentile(Vec::new(), 0.5), None);
    }

    #[test]
    fn missing_timestamps_are_reported_not_zeroed() {
        let samples = [sample(None)];
        assert_eq!(cell(&samples, "gpu"), "测不到");
        assert_eq!(cell(&samples, "cpu"), "1.00 / 1.00");
    }
}
