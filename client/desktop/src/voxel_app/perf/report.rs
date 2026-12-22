//! 把子进程写出的报告变成页面上的结果表。

use crate::gpu_bench::summary::{self, Row};
use mw_ui::perf_screen::{PerfRow, PerfView};
use std::path::Path;

fn label(row: &Row) -> String {
    let tier = mw_ui::i18n::tr(&format!("desk.perf.tier.{}", row.tier));
    if row.scale >= 100 {
        return tier;
    }
    let method = if row.own {
        "desk.perf.own"
    } else {
        "desk.perf.general"
    };
    format!("{tier} · {}% {}", row.scale, mw_ui::i18n::tr(method))
}

pub(super) fn view(dir: &Path) -> PerfView {
    let read = std::fs::read_to_string(dir.join("gpu-bench.json")).map_err(|e| e.to_string());
    match read.and_then(|text| summary::parse(&text)) {
        Ok(s) => PerfView::Done {
            adapter: s.adapter,
            columns: s.sizes.iter().map(|[w, h]| format!("{w}×{h}")).collect(),
            rows: s
                .rows
                .iter()
                .map(|row| PerfRow {
                    label: label(row),
                    values: (row.fps.iter())
                        .map(|v| v.map_or_else(|| "—".to_owned(), |fps| format!("{fps:.0}")))
                        .collect(),
                })
                .collect(),
        },
        Err(why) => PerfView::Failed(why),
    }
}
