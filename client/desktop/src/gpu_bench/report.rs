//! 写出 `gpu-bench.json`（全部数字）和 `gpu-bench.md`（给人看的表）。

use super::case::Case;
use super::compare::{judge, Verdict};
use super::stats::{blocks, summary, Sample, Summary, CPU, FRAME};
use mw_graphics::{GpuMemory, GpuReport, PageUse, Renderer};
use serde_json::{json, Map, Value};
use std::{fs, path::Path};

mod memory;
mod tables;

/// 一个绘制步骤画了多少东西。
pub(super) struct Counts {
    pub pass: &'static str,
    pub vertices: u64,
    pub triangles: u64,
    pub pixels: u64,
    /// 平均每个画面像素着色几次。
    pub overdraw: f64,
}

impl Counts {
    /// 最近一帧的数量；没打开统计时为空。
    pub fn of(gpu: &Renderer, case: &Case) -> Vec<Self> {
        let each = gpu.gpu_passes().iter().filter_map(|p| {
            p.counts.map(|c| Self {
                pass: p.name,
                vertices: c.vertices,
                triangles: c.triangles,
                pixels: c.pixels,
                overdraw: c.pixels as f64 / case.pixels(),
            })
        });
        each.collect()
    }
}

/// 一个机位、一种配置的全部数据。
pub(super) struct Series {
    pub station: &'static str,
    pub title: &'static str,
    pub case: Case,
    pub drawn_chunks: usize,
    pub draw_calls: usize,
    /// 多重采样数。
    pub samples_per_pixel: u32,
    pub counts: Vec<Counts>,
    pub memory: GpuMemory,
    /// 不透明、半透明区块网格页。
    pub pages: [PageUse; 2],
    pub rounds: Vec<Vec<Sample>>,
}

impl Series {
    fn values(&self, column: &str) -> Vec<f32> {
        let all = self.rounds.iter().flatten();
        all.filter_map(|s| s.value(column)).collect()
    }

    fn summary(&self, column: &str) -> Option<Summary> {
        summary(self.values(column))
    }

    /// 几个步骤在同一帧里的耗时之和；一个都没画过时为 `None`。
    fn together(&self, steps: &[&str]) -> Option<Summary> {
        let drawn = self.passes();
        if !steps.iter().any(|s| drawn.contains(s)) {
            return None;
        }
        let frames = self.rounds.iter().flatten();
        let sum = |f: &Sample| steps.iter().map(|s| f.value(s)).sum::<Option<f32>>();
        summary(frames.filter_map(sum).collect())
    }

    /// 出现过的绘制步骤，按绘制顺序。
    fn passes(&self) -> Vec<&'static str> {
        let mut names = Vec::new();
        for (name, _) in self.rounds.iter().flatten().flat_map(|s| &s.passes) {
            if !names.contains(name) {
                names.push(*name);
            }
        }
        names
    }
}

pub(super) struct Head {
    pub adapter: String,
    pub backend: String,
    pub driver: String,
    pub build: String,
    pub rounds: usize,
    /// 视距，单位区块。
    pub radius: i32,
    pub transient_saves_memory: bool,
    pub notes: Vec<String>,
}

impl Head {
    pub fn new(gpu: &GpuReport, rounds: usize, radius: i32, notes: Vec<String>) -> Self {
        Self {
            adapter: gpu.name.clone(),
            backend: gpu.backend.clone(),
            driver: gpu.driver_info.clone(),
            build: crate::build_tag(),
            rounds,
            radius,
            transient_saves_memory: gpu.transient_saves_memory,
            notes,
        }
    }
}

/// 绘制步骤的中文名；新加的步骤没登记时直接用原名。
pub(super) fn label(pass: &str) -> &str {
    match pass {
        FRAME => "显卡整帧",
        CPU => "处理器提交",
        "shadow" => "近处阴影",
        "shadow_far" => "远处阴影",
        "lamps" => "灯影",
        "clouds" => "云图",
        "shade" => "云影与环境图",
        "opaque" => "不透明",
        "sky" => "天空",
        "light" => "打光",
        "global light" => "全局光照",
        "waves" => "波形",
        "glass" => "水下玻璃",
        "water" => "水面",
        "translucent" => "半透明",
        "shafts" => "光柱",
        "upscale" => "超分",
        "post" => "后处理",
        "hud" => "界面",
        other => other,
    }
}

/// 显存用途的中文名。
pub(super) fn purpose(group: &str) -> &str {
    match group {
        "chunk_opaque" => "不透明区块页",
        "chunk_translucent" => "半透明区块页",
        "scene_samples" => "多重采样颜色",
        "depth" => "深度",
        "shadow" => "阴影图",
        "fixed_shadow" => "固定阴影图（无区块时用）",
        "effects" => "光影中间画面",
        "textures" => "贴图",
        "dynamic" => "动态物体",
        "draw_lists" => "绘制清单",
        "hud" => "界面",
        "lab" => "实验版",
        "other" => "其他",
        other => other,
    }
}

fn round3(v: f32) -> f64 {
    (f64::from(v) * 1000.).round() / 1000.
}

fn column_json(s: &Series, column: &str) -> Option<Value> {
    let x = s.summary(column)?;
    let blocks: Vec<_> = blocks(&s.rounds, column).into_iter().map(round3).collect();
    Some(json!({
        "mean": round3(x.mean), "p50": round3(x.p50), "p95": round3(x.p95),
        "p99": round3(x.p99), "max": round3(x.max), "blocks": blocks,
    }))
}

fn series_json(s: &Series) -> Value {
    let mut ms = Map::new();
    for column in [FRAME, CPU].into_iter().chain(s.passes()) {
        if let Some(v) = column_json(s, column) {
            ms.insert(column.to_owned(), v);
        }
    }
    let frames: Vec<Value> = s
        .rounds
        .first()
        .into_iter()
        .flatten()
        .map(|f| {
            json!([
                f.gpu_ms.map(round3),
                round3(f.cpu_ms),
                u8::from(f.redrew_shadow)
            ])
        })
        .collect();
    let counts: Map<String, Value> = s
        .counts
        .iter()
        .map(|c| {
            let v = json!({
                "vertices": c.vertices, "triangles": c.triangles, "pixels": c.pixels,
                "overdraw": (c.overdraw * 100.).round() / 100.,
            });
            (c.pass.to_owned(), v)
        })
        .collect();
    let items: Vec<Value> = s
        .memory
        .items
        .iter()
        .take(20)
        .map(|i| json!([i.name, i.count, i.bytes]))
        .collect();
    let groups: Map<String, Value> = s
        .memory
        .groups
        .iter()
        .map(|g| (g.name.clone(), json!(g.bytes)))
        .collect();
    let [opaque, translucent] = s.pages.map(|p| {
        json!({
            "pages": p.pages, "reserved": p.reserved, "used": p.used,
        })
    });
    json!({
        "station": s.station, "case": s.case.key(), "ms": ms, "counts": counts,
        "msaa": s.samples_per_pixel, "drawn_chunks": s.drawn_chunks, "draw_calls": s.draw_calls,
        "memory": {"used": s.memory.used, "reserved": s.memory.reserved, "largest": items,
            "groups": groups, "chunk_pages": {"opaque": opaque, "translucent": translucent}},
        // 第一遍的逐帧数据：显卡毫秒、处理器毫秒、是否重画了阴影图。
        "frames": frames,
    })
}

pub(super) fn to_json(head: &Head, series: &[Series]) -> Value {
    json!({
        "schema": "mw-game/gpu-bench/v2",
        "adapter": head.adapter,
        "backend": head.backend,
        "driver": head.driver,
        "build": head.build,
        "rounds": head.rounds,
        "radius": head.radius,
        "transient_saves_memory": head.transient_saves_memory,
        "notes": head.notes,
        "series": series.iter().map(series_json).collect::<Vec<_>>(),
    })
}

pub(super) fn write(dir: &Path, head: &Head, series: &[Series]) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("写入报告失败：{e}");
    fs::create_dir_all(dir).map_err(fail)?;
    let md = tables::markdown(head, series);
    fs::write(dir.join("gpu-bench.md"), &md).map_err(fail)?;
    let text = serde_json::to_string(&to_json(head, series)).map_err(|e| e.to_string())?;
    fs::write(dir.join("gpu-bench.json"), text).map_err(fail)?;
    println!("{md}");
    Ok(())
}

/// 关掉一项省了多少：同一次运行、同一机位，和全开的那份相减。
fn saving(series: &[Series], off: &Series) -> Option<(f32, Verdict)> {
    let base = off.case.base();
    let on = series
        .iter()
        .find(|s| s.station == off.station && s.case == base)?;
    let (a, b) = (blocks(&on.rounds, FRAME), blocks(&off.rounds, FRAME));
    judge(&a, &b).map(|(delta, verdict)| (-delta, verdict))
}
