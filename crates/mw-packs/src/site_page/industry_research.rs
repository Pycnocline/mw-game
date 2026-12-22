//! 工业研究看板页：进行中的研究、缺哪件样品、已完成的研究。

use super::{SitePage, SiteValue};
use mw_mod_research::ResearchSnapshot;
use mw_runtime::World;

pub(super) fn describe(sim: &World, pos: [i32; 3]) -> Option<SitePage> {
    let (_, view) = sim.snapshot::<ResearchSnapshot>()?;
    view.terminals.binary_search(&pos).ok()?;
    let list = |parts: Vec<String>| {
        if parts.is_empty() {
            SiteValue::Key("empty".into())
        } else {
            SiteValue::Text(parts.join("，"))
        }
    };
    let jobs = view
        .active_jobs
        .iter()
        .zip(&view.active_names)
        .map(|(job, (name, cost))| {
            // 进度是千分算力点，总量是算力点。
            let percent = job.progress_milli / cost.saturating_mul(10).max(1);
            format!("{name} {percent}%")
        })
        .collect();
    let wanted = view
        .wanted
        .iter()
        .map(|w| {
            let sample = mw_content::shard_names::zh_name(&w.sample).unwrap_or(&w.sample);
            format!("{}（{sample}）", w.name)
        })
        .collect();
    Some(SitePage {
        kind: "industry_research".into(),
        rows: vec![
            ("ir_job".into(), list(jobs)),
            ("ir_next".into(), list(wanted)),
            ("ir_done".into(), list(view.done_names.clone())),
        ],
        actions: Vec::new(),
    })
}
