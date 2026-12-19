//! 基准报告的 Markdown 汇总渲染。

use super::report::BenchReport;
use super::stats::us_to_ms;

/// 生成简洁 Markdown 汇总表。
pub fn to_markdown(r: &BenchReport) -> String {
    let mut out = String::new();
    let mem_gb = r.host.mem_total_kib.map_or_else(
        || "unknown".to_string(),
        |k| format!("{:.1} GiB", k as f64 / 1_048_576.0),
    );
    out.push_str(&format!(
        "- 模式：`{}`，分辨率：`{}`，种子：`{}`，视距半径：`{}` / `{}`，区块尺寸：`{}×{}×{}`\n",
        r.mode,
        r.resolution,
        r.seed,
        r.radius_h,
        r.radius_v,
        r.chunk_size[0],
        r.chunk_size[1],
        r.chunk_size[2]
    ));
    out.push_str(&format!(
        "- 主机：`{}` `{}`，CPU：`{}`（{} 逻辑核），内存：`{}`，构建：`{}`（`{}`），提交：`{}`\n\n",
        r.host.os,
        r.host.arch,
        r.host.cpu_model,
        r.host.logical_cpus,
        mem_gb,
        r.host.profile,
        r.host.features,
        r.host.git_commit
    ));
    out.push_str("| 场景 | 线程 | 成功/请求 | 失败 | 可操作 P50 ms | 可操作 P95 ms | 视距就绪 P50 ms | 视距就绪 P95 ms | 目标区块 | 队列峰值(gen/ins/mesh/lit/msh) | 峰值 RSS MiB |\n");
    out.push_str("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: |\n");
    for s in &r.scenarios {
        let q = s.queue_peaks;
        let rss = s.peak_rss_kib.map_or_else(
            || "n/a".to_string(),
            |k| format!("{:.1}", k as f64 / 1024.0),
        );
        out.push_str(&format!(
            "| {} | {} | {}/{} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {}/{}/{}/{}/{} | {} |\n",
            s.scenario,
            s.threads,
            s.playable_us.count,
            s.requested_runs,
            s.failures.len(),
            us_to_ms(s.playable_us.p50_us),
            us_to_ms(s.playable_us.p95_us),
            us_to_ms(s.view_ready_us.p50_us),
            us_to_ms(s.view_ready_us.p95_us),
            s.target_chunks,
            q.generating,
            q.waiting_to_insert,
            q.waiting_to_mesh,
            q.lighting,
            q.meshing,
            rss
        ));
    }
    if !r.explores.is_empty() {
        out.push_str("\n| 探索线程 | 步数 | 模拟秒 | 墙钟 ms | 单步 P50 ms | 单步 P95 ms | 单步 P99 ms | 单步 Max ms | 加载等待 P50/P95/Max ms | 网格等待 P50/P95/Max ms | 穿地事件 | 回滚 | 重复交货 | 峰值 RSS MiB |\n");
        out.push_str("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- | ---: | ---: | ---: | ---: |\n");
        for e in &r.explores {
            let rss = e.peak_rss_kib.map_or_else(
                || "n/a".to_string(),
                |k| format!("{:.1}", k as f64 / 1024.0),
            );
            let dup = e
                .duplicate_delivery_count
                .map_or_else(|| "n/a".to_string(), |v| v.to_string());
            out.push_str(&format!(
                "| {} | {} | {:.1} | {:.1} | {:.3} | {:.3} | {:.3} | {:.3} | {:.2}/{:.2}/{:.2} | {:.2}/{:.2}/{:.2} | {} | {} | {} | {} |\n",
                e.threads,
                e.steps,
                e.sim_secs,
                e.wall_ms,
                us_to_ms(e.step_us.p50_us),
                us_to_ms(e.step_us.p95_us),
                us_to_ms(e.step_us.p99_us),
                us_to_ms(e.step_us.max_us),
                us_to_ms(e.wait_loaded_us.p50_us),
                us_to_ms(e.wait_loaded_us.p95_us),
                us_to_ms(e.wait_loaded_us.max_us),
                us_to_ms(e.wait_meshed_us.p50_us),
                us_to_ms(e.wait_meshed_us.p95_us),
                us_to_ms(e.wait_meshed_us.max_us),
                e.clip_through_events,
                e.rollback_count,
                dup,
                rss
            ));
        }
    }
    out
}
