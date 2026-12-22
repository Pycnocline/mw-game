//! 给人看的表：总览、单项开关、逐机位的步骤耗时、画了多少、显存。

use super::{label, saving, Head, Series, Summary, Verdict, CPU, FRAME};
use std::fmt::Write;

pub(super) const MB: f64 = 1024. * 1024.;

pub(super) fn row(out: &mut String, cells: impl IntoIterator<Item = String>) {
    out.push('|');
    for c in cells {
        let _ = write!(out, " {c} |");
    }
    out.push('\n');
}

pub(super) fn header(out: &mut String, cells: Vec<String>) {
    let n = cells.len();
    row(out, cells);
    row(out, vec!["---".to_owned(); n]);
}

/// 保持出现顺序的去重。
fn unique<T: PartialEq>(items: impl Iterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

fn overview(out: &mut String, series: &[Series]) {
    let stations = unique(series.iter().map(|s| (s.station, s.title)));
    out.push_str("\n## 显卡整帧\n\n每格是中位数 / 99 分位，单位毫秒。\n\n");
    let mut head = vec!["配置".to_owned()];
    head.extend(stations.iter().map(|(_, t)| (*t).to_owned()));
    header(out, head);
    for case in unique(
        series
            .iter()
            .filter(|s| s.case.off.is_none())
            .map(|s| &s.case),
    ) {
        let mut cells = vec![case.key()];
        for (key, _) in &stations {
            let s = series.iter().find(|s| s.station == *key && s.case == *case);
            let x = s.and_then(|s| s.summary(FRAME));
            cells.push(x.map_or("测不到".into(), |x| {
                format!("{:.2} / {:.2}", x.p50, x.p99)
            }));
        }
        row(out, cells);
    }
}

fn toggles(out: &mut String, series: &[Series]) {
    let off: Vec<_> = series.iter().filter(|s| s.case.off.is_some()).collect();
    if off.is_empty() {
        return;
    }
    let stations = unique(off.iter().map(|s| (s.station, s.title)));
    out.push_str("\n## 关掉一项省多少\n\n正数是省下的毫秒。带 `?` 的分不清是真的还是波动。\n\n");
    let mut head = vec!["配置".to_owned(), "关掉".to_owned()];
    head.extend(stations.iter().map(|(_, t)| (*t).to_owned()));
    header(out, head);
    for case in unique(off.iter().map(|s| &s.case)) {
        let title = case.off.map_or("", |t| t.names().1);
        let mut cells = vec![case.base().key(), title.to_owned()];
        for (key, _) in &stations {
            let s = off.iter().find(|s| s.station == *key && s.case == *case);
            cells.push(match s.and_then(|s| saving(series, s)) {
                Some((ms, Verdict::Unclear)) => format!("{ms:.2} ?"),
                Some((ms, _)) => format!("{ms:.2}"),
                None => "测不到".into(),
            });
        }
        row(out, cells);
    }
}

fn mean_p99(x: Summary) -> String {
    format!("{:.2} / {:.2}", x.mean, x.p99)
}

/// 帧预算表的步骤，和它包含的绘制步骤。
const BUDGET: [(&str, &[&str]); 7] = [
    ("阴影图", &["shadow", "shadow_far"]),
    ("不透明方块", &["opaque"]),
    ("天空与云", &["clouds", "sky"]),
    ("水、玻璃、雨", &["translucent"]),
    ("光柱", &["shafts"]),
    ("全局光照", &["global light"]),
    ("光晕、曝光、曲线", &["post"]),
];

/// 按帧预算表归类。先在每一帧里相加再求分位，所以不能拿步骤表的数字直接加出来。
fn budget(out: &mut String, series: &[Series]) {
    out.push_str("\n## 对照帧预算\n\n平均 / 最慢 1%，单位毫秒。步骤和帧预算文档的表相同。\n\n");
    let mut head = vec!["配置".to_owned(), "机位".to_owned(), "整帧".to_owned()];
    head.extend(BUDGET.iter().map(|(name, _)| (*name).to_owned()));
    header(out, head);
    for s in series.iter().filter(|s| s.case.off.is_none()) {
        let mut cells = vec![s.case.key(), s.title.to_owned()];
        let whole = s.summary(FRAME);
        cells.push(whole.map_or("测不到".into(), mean_p99));
        for (_, steps) in &BUDGET {
            cells.push(s.together(steps).map_or("—".into(), mean_p99));
        }
        row(out, cells);
    }
}

fn steps(out: &mut String, series: &[Series]) {
    out.push_str("\n## 每个步骤\n\n单位毫秒，步骤列是平均 / 最慢 1%（99 分位）。\n");
    for case in unique(
        series
            .iter()
            .filter(|s| s.case.off.is_none())
            .map(|s| &s.case),
    ) {
        let rows: Vec<_> = series.iter().filter(|s| s.case == *case).collect();
        let passes = unique(rows.iter().flat_map(|s| s.passes()));
        let _ = write!(out, "\n### {}\n\n", case.key());
        let fixed = [
            "机位",
            "整帧 P50",
            "P95",
            "P99",
            "最大",
            "平均",
            "处理器 P50",
            "处理器 P99",
        ];
        let mut head: Vec<_> = fixed.map(str::to_owned).into();
        head.extend(passes.iter().map(|p| label(p).to_owned()));
        head.extend(["区块数", "绘制调用"].map(str::to_owned));
        header(out, head);
        for s in rows {
            let mut cells = vec![s.title.to_owned()];
            match s.summary(FRAME) {
                Some(x) => {
                    cells.extend([x.p50, x.p95, x.p99, x.max, x.mean].map(|v| format!("{v:.2}")))
                }
                None => cells.extend(vec!["测不到".to_owned(); 5]),
            }
            let cpu = s.summary(CPU).unwrap_or_default();
            cells.extend([cpu.p50, cpu.p99].map(|v| format!("{v:.2}")));
            for p in &passes {
                let x = s.summary(p);
                cells.push(x.map_or("—".into(), mean_p99));
            }
            cells.extend([s.drawn_chunks.to_string(), s.draw_calls.to_string()]);
            row(out, cells);
        }
    }
}

/// 移动路线里重画阴影图的帧和其余帧分开看。
fn spikes(out: &mut String, series: &[Series]) {
    let mut lines = String::new();
    for s in series.iter().filter(|s| s.station == "walk") {
        let split = |hit: bool| {
            let frames = s.rounds.iter().flatten();
            let ms = frames
                .filter(|f| f.redrew_shadow == hit)
                .filter_map(|f| f.gpu_ms);
            let ms: Vec<_> = ms.collect();
            (ms.len(), super::summary(ms))
        };
        if let ((n, Some(hit)), (_, Some(rest))) = (split(true), split(false)) {
            let cells = [
                s.case.key(),
                n.to_string(),
                format!("{:.2} / {:.2}", hit.p50, hit.max),
                format!("{:.2} / {:.2}", rest.p50, rest.max),
            ];
            row(&mut lines, cells);
        }
    }
    if !lines.is_empty() {
        out.push_str("\n## 移动时的阴影重画\n\n中位数 / 最大值，单位毫秒。\n\n");
        let head = ["配置", "重画的帧数", "重画的帧", "其余的帧"];
        header(out, head.map(str::to_owned).into());
        out.push_str(&lines);
    }
}

fn amounts(out: &mut String, series: &[Series]) {
    let Some(first) = series.iter().find(|s| !s.counts.is_empty()) else {
        out.push_str("\n这块显卡或后端不提供顶点和像素数量。\n");
        return;
    };
    let _ = write!(
        out,
        "\n## 画了多少（{}）\n\n“每像素”是平均每个画面像素着色几次，越大重复画得越多。\n\n",
        first.case.key()
    );
    let head = ["机位", "步骤", "顶点", "三角形", "像素着色", "每像素"];
    header(out, head.map(str::to_owned).into());
    for s in series.iter().filter(|s| s.case == first.case) {
        for c in &s.counts {
            let cells = [
                s.title.to_owned(),
                label(c.pass).to_owned(),
                c.vertices.to_string(),
                c.triangles.to_string(),
                c.pixels.to_string(),
                format!("{:.2}", c.overdraw),
            ];
            row(out, cells);
        }
    }
}

pub(super) fn markdown(head: &Head, series: &[Series]) -> String {
    let mut out = format!(
        "# 显卡耗时\n\n显卡 `{}`（{}，驱动 {}），版本 {}，走了 {} 遍。\n",
        head.adapter, head.backend, head.driver, head.build, head.rounds
    );
    for note in &head.notes {
        let _ = write!(out, "\n> {note}\n");
    }
    overview(&mut out, series);
    toggles(&mut out, series);
    spikes(&mut out, series);
    budget(&mut out, series);
    steps(&mut out, series);
    amounts(&mut out, series);
    super::memory::tables(&mut out, head, series);
    out
}

#[cfg(test)]
mod tests {
    use super::super::{Case, PageUse, Sample};
    use super::*;
    use mw_graphics::voxel::pack::Tier;

    #[test]
    fn budget_steps_are_added_within_a_frame_before_ranking() {
        // 两张阴影图错开重画：每帧合计都是 3，分别取最慢再相加会得到 6。
        let frame = |near, far| Sample {
            gpu_ms: Some(5.),
            passes: vec![("shadow", near), ("shadow_far", far)],
            ..Sample::default()
        };
        let series = Series {
            station: "live",
            title: "玩家当前位置",
            case: Case::new([2560, 1440], Tier::High, 1., false),
            drawn_chunks: 0,
            draw_calls: 0,
            samples_per_pixel: 1,
            counts: Vec::new(),
            memory: Default::default(),
            pages: [PageUse::default(); 2],
            rounds: vec![vec![frame(3., 0.), frame(0., 3.)]],
        };
        let mut out = String::new();
        budget(&mut out, &[series]);
        assert!(out.contains("| 5.00 / 5.00 | 3.00 / 3.00 | — |"), "{out}");
    }
}
