//! 基准报告模型与零依赖 JSON / Markdown 输出。

use super::explore::ExploreSample;
use super::scenarios::EnterSample;
use super::stats::{summarize_us, us_to_ms, HostInfo, Percentiles};
use mw_stream::QueuePeaks;

/// 单次失败或超时记录（与成功样本分开单列，不丢弃慢样本）。
#[derive(Clone, Debug)]
pub struct RunFailure {
    pub run_index: usize,
    pub reason: String,
}

/// 单个场景在某一线程配置下的汇总。
#[derive(Clone, Debug)]
pub struct ScenarioReport {
    pub scenario: String,
    pub threads: usize,
    pub requested_runs: usize,
    pub cache_method: String,
    pub playable_collision_us: Percentiles,
    pub playable_us: Percentiles,
    pub view_ready_us: Percentiles,
    pub target_chunks: usize,
    pub queue_peaks: QueuePeaks,
    pub peak_rss_kib: Option<u64>,
    pub raw_playable_us: Vec<u64>,
    pub raw_view_ready_us: Vec<u64>,
    pub persisted_checks: (usize, usize),
    pub failures: Vec<RunFailure>,
}

impl ScenarioReport {
    pub fn from_samples(
        scenario: &str,
        threads: usize,
        requested_runs: usize,
        samples: &[EnterSample],
        failures: Vec<RunFailure>,
    ) -> Self {
        let mut peaks = QueuePeaks::default();
        let mut peak_rss: Option<u64> = None;
        let mut target_chunks = 0usize;
        let mut persisted_ok = 0usize;
        let mut persisted_total = 0usize;
        let col: Vec<u64> = samples.iter().map(|s| s.playable_collision_us).collect();
        let play: Vec<u64> = samples.iter().map(|s| s.playable_us).collect();
        let view: Vec<u64> = samples.iter().map(|s| s.view_ready_us).collect();
        for s in samples {
            peaks.generating = peaks.generating.max(s.queue_peaks.generating);
            peaks.waiting_to_insert = peaks.waiting_to_insert.max(s.queue_peaks.waiting_to_insert);
            peaks.waiting_to_mesh = peaks.waiting_to_mesh.max(s.queue_peaks.waiting_to_mesh);
            peaks.lighting = peaks.lighting.max(s.queue_peaks.lighting);
            peaks.meshing = peaks.meshing.max(s.queue_peaks.meshing);
            if let Some(r) = s.peak_rss_kib {
                peak_rss = Some(peak_rss.map_or(r, |cur| cur.max(r)));
            }
            target_chunks = target_chunks.max(s.target_chunks);
            if let Some(ok) = s.edit_persisted {
                persisted_total += 1;
                if ok {
                    persisted_ok += 1;
                }
            }
        }
        let cache_method = samples
            .first()
            .map_or_else(|| "n/a".to_string(), |s| s.cache_method.clone());
        Self {
            scenario: scenario.to_string(),
            threads,
            requested_runs,
            cache_method,
            playable_collision_us: summarize_us(&col),
            playable_us: summarize_us(&play),
            view_ready_us: summarize_us(&view),
            target_chunks,
            queue_peaks: peaks,
            peak_rss_kib: peak_rss,
            raw_playable_us: play,
            raw_view_ready_us: view,
            persisted_checks: (persisted_ok, persisted_total),
            failures,
        }
    }
}

/// 完整基准报告。
#[derive(Clone, Debug)]
pub struct BenchReport {
    pub host: HostInfo,
    pub mode: String,
    pub resolution: String,
    pub seed: i64,
    pub radius_h: i32,
    pub radius_v: i32,
    pub chunk_size: [u32; 3],
    pub runs: usize,
    pub explore_secs: u64,
    pub explore_runs: usize,
    pub threads: Vec<usize>,
    pub cache_mode: String,
    pub scenarios: Vec<ScenarioReport>,
    pub explores: Vec<ExploreSample>,
    pub explore_failures: Vec<(usize, String)>,
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn fmt_opt_u64(v: Option<u64>) -> String {
    v.map_or_else(|| "null".to_string(), |x| x.to_string())
}

fn fmt_opt_usize(v: Option<usize>) -> String {
    v.map_or_else(|| "null".to_string(), |x| x.to_string())
}

fn fmt_percentiles_json(p: &Percentiles) -> String {
    format!(
        "{{\"count\":{},\"min_ms\":{:.3},\"p50_ms\":{:.3},\"p95_ms\":{:.3},\"p99_ms\":{:.3},\"max_ms\":{:.3},\"mean_ms\":{:.3}}}",
        p.count,
        us_to_ms(p.min_us),
        us_to_ms(p.p50_us),
        us_to_ms(p.p95_us),
        us_to_ms(p.p99_us),
        us_to_ms(p.max_us),
        p.mean_us / 1000.0
    )
}

fn fmt_peaks_json(q: &QueuePeaks) -> String {
    format!(
        "{{\"generating\":{},\"waiting_to_insert\":{},\"waiting_to_mesh\":{},\"lighting\":{},\"meshing\":{}}}",
        q.generating, q.waiting_to_insert, q.waiting_to_mesh, q.lighting, q.meshing
    )
}

fn fmt_u64_list_ms(vals: &[u64]) -> String {
    let items: Vec<String> = vals
        .iter()
        .map(|&v| format!("{:.3}", us_to_ms(v)))
        .collect();
    format!("[{}]", items.join(","))
}

/// 序列化为 JSON（零外部依赖）。
pub fn to_json(r: &BenchReport) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"mode\": \"{}\",\n", esc(&r.mode)));
    out.push_str(&format!("  \"resolution\": \"{}\",\n", esc(&r.resolution)));
    out.push_str(&format!("  \"seed\": {},\n", r.seed));
    out.push_str(&format!("  \"radius_h\": {},\n", r.radius_h));
    out.push_str(&format!("  \"radius_v\": {},\n", r.radius_v));
    out.push_str(&format!(
        "  \"chunk_size\": [{}, {}, {}],\n",
        r.chunk_size[0], r.chunk_size[1], r.chunk_size[2]
    ));
    out.push_str(&format!("  \"runs\": {},\n", r.runs));
    out.push_str(&format!("  \"explore_secs\": {},\n", r.explore_secs));
    out.push_str(&format!("  \"explore_runs\": {},\n", r.explore_runs));
    let threads_s: Vec<String> = r.threads.iter().map(|t| t.to_string()).collect();
    out.push_str(&format!("  \"threads\": [{}],\n", threads_s.join(", ")));
    out.push_str(&format!("  \"cache_mode\": \"{}\",\n", esc(&r.cache_mode)));
    out.push_str(&format!(
        "  \"host\": {{\"os\":\"{}\",\"arch\":\"{}\",\"cpu\":\"{}\",\"logical_cpus\":{},\"mem_total_kib\":{},\"profile\":\"{}\",\"features\":\"{}\",\"git_commit\":\"{}\"}},\n",
        esc(&r.host.os),
        esc(&r.host.arch),
        esc(&r.host.cpu_model),
        r.host.logical_cpus,
        fmt_opt_u64(r.host.mem_total_kib),
        esc(&r.host.profile),
        esc(&r.host.features),
        esc(&r.host.git_commit)
    ));
    out.push_str("  \"scenarios\": [\n");
    for (i, s) in r.scenarios.iter().enumerate() {
        let fails: Vec<String> = s
            .failures
            .iter()
            .map(|f| {
                format!(
                    "{{\"run\":{},\"reason\":\"{}\"}}",
                    f.run_index,
                    esc(&f.reason)
                )
            })
            .collect();
        out.push_str(&format!(
            "    {{\"scenario\":\"{}\",\"threads\":{},\"requested_runs\":{},\"cache_method\":\"{}\",\"target_chunks\":{},\"playable_collision\":{},\"playable\":{},\"view_ready\":{},\"queue_peaks\":{},\"peak_rss_kib\":{},\"persisted_ok\":{},\"persisted_total\":{},\"raw_playable_ms\":{},\"raw_view_ready_ms\":{},\"failures\":[{}]}}{}\n",
            esc(&s.scenario),
            s.threads,
            s.requested_runs,
            esc(&s.cache_method),
            s.target_chunks,
            fmt_percentiles_json(&s.playable_collision_us),
            fmt_percentiles_json(&s.playable_us),
            fmt_percentiles_json(&s.view_ready_us),
            fmt_peaks_json(&s.queue_peaks),
            fmt_opt_u64(s.peak_rss_kib),
            s.persisted_checks.0,
            s.persisted_checks.1,
            fmt_u64_list_ms(&s.raw_playable_us),
            fmt_u64_list_ms(&s.raw_view_ready_us),
            fails.join(","),
            if i + 1 < r.scenarios.len() { "," } else { "" }
        ));
    }
    out.push_str("  ],\n");
    out.push_str("  \"explores\": [\n");
    for (i, e) in r.explores.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"threads\":{},\"steps\":{},\"sim_secs\":{:.3},\"wall_ms\":{:.3},\"paced_realtime\":{},\"step\":{},\"wait_loaded\":{},\"wait_meshed\":{},\"queue_peaks\":{},\"peak_rss_kib\":{},\"distance_traveled\":{:.3},\"chunks_loaded_end\":{},\"chunks_visited\":{},\"confirmed_edits\":{},\"clip_through_events\":{},\"clip_through_frames\":{},\"rollback_count\":{},\"duplicate_delivery_count\":{},\"duplicate_delivery_note\":\"{}\"}}{}\n",
            e.threads,
            e.steps,
            e.sim_secs,
            e.wall_ms,
            e.paced_realtime,
            fmt_percentiles_json(&e.step_us),
            fmt_percentiles_json(&e.wait_loaded_us),
            fmt_percentiles_json(&e.wait_meshed_us),
            fmt_peaks_json(&e.queue_peaks),
            fmt_opt_u64(e.peak_rss_kib),
            e.distance_traveled,
            e.chunks_loaded_end,
            e.chunks_visited,
            e.confirmed_edits,
            e.clip_through_events,
            e.clip_through_frames,
            e.rollback_count,
            fmt_opt_usize(e.duplicate_delivery_count),
            esc(&e.duplicate_delivery_note),
            if i + 1 < r.explores.len() { "," } else { "" }
        ));
    }
    out.push_str("  ],\n");
    let ef: Vec<String> = r
        .explore_failures
        .iter()
        .map(|(t, msg)| format!("{{\"threads\":{t},\"reason\":\"{}\"}}", esc(msg)))
        .collect();
    out.push_str(&format!("  \"explore_failures\": [{}]\n", ef.join(",")));
    out.push_str("}\n");
    out
}
