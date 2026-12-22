//! 状态比对：每个系统一行，画出它什么时候在变、从哪一刻起两边不一样、后来带坏了谁。

use egui::{pos2, vec2, Color32, Grid, Rect, RichText, ScrollArea, Sense, Ui};
use mw_trace_model::states::{Mark, Part, Report, Row};

const STRIP: egui::Vec2 = vec2(560., 16.);
const MOVED: Color32 = Color32::from_rgb(84, 132, 176);
const DIFFERS: Color32 = Color32::from_rgb(230, 120, 90);

fn color(m: Mark) -> Option<Color32> {
    match m {
        Mark::Still => None,
        Mark::Moved => Some(MOVED),
        Mark::Differs => Some(DIFFERS),
    }
}

/// 毫秒写成秒。
fn clock(ms: u64) -> String {
    format!("{:.2} 秒", ms as f64 / 1000.)
}

fn strip(ui: &mut Ui, part: &Part, row: &Row) {
    let (rect, response) = ui.allocate_exact_size(STRIP, Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0., Color32::from_gray(18));
    let count = row.marks.len().max(1);
    let x = |i: usize| rect.left() + i as f32 / count as f32 * rect.width();
    // 核对次数比像素多时格子会叠在一起，后画不同的，免得被盖住。
    for pass in [Mark::Moved, Mark::Differs] {
        for (i, m) in row.marks.iter().enumerate().filter(|(_, m)| **m == pass) {
            let right = x(i + 1).max(x(i) + 1.);
            let gap = if right - x(i) > 3. { 1. } else { 0. };
            let cell = Rect::from_min_max(pos2(x(i), rect.top()), pos2(right - gap, rect.bottom()));
            p.rect_filled(cell, 0., color(*m).unwrap_or_default());
        }
    }
    let Some(at) = response.hover_pos() else {
        return;
    };
    let i = ((at.x - rect.left()) / rect.width() * count as f32).max(0.) as usize;
    if let (Some(ms), Some(m)) = (part.times.get(i), row.marks.get(i)) {
        let word = match m {
            Mark::Still => "没变",
            Mark::Moved => "变了，两边一样",
            Mark::Differs => "两边不一样",
        };
        response.on_hover_text(format!("{}，{word}", clock(*ms)));
    }
}

fn table(ui: &mut Ui, id: usize, part: &Part, runs: &[String; 2]) {
    Grid::new(("states", id)).striped(true).show(ui, |ui| {
        let heads = ["系统", "从左到右是时间", "第一次不同"].map(str::to_owned);
        let sizes = [
            format!("{} 的字节数", runs[0]),
            format!("{} 的字节数", runs[1]),
        ];
        for h in heads
            .into_iter()
            .chain(sizes)
            .chain(["从第几字节起".into()])
        {
            ui.label(RichText::new(h).color(Color32::GRAY));
        }
        ui.end_row();
        for row in part.rows.iter().filter(|r| r.moves() > 0) {
            ui.label(&row.name);
            strip(ui, part, row);
            if let Some(f) = row.first {
                let at = part.times.get(f.at).copied().unwrap_or(0);
                ui.label(RichText::new(clock(at)).strong().color(DIFFERS));
                for s in f.sizes {
                    ui.label(s.map_or("没有".to_owned(), |n| n.to_string()));
                }
                ui.label(f.offset.to_string());
            }
            ui.end_row();
        }
    });
    let still = part.rows.len() - part.moved();
    if still > 0 {
        ui.weak(format!("另有 {still} 个系统从头到尾没动。"));
    }
}

fn names(rows: &[Row]) -> String {
    let all: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    all.join("、")
}

fn verdict(report: &Report) -> (String, bool) {
    let Some(whole) = report.parts.first() else {
        return ("这份结果是空的。".into(), true);
    };
    let fine = report.parts.get(1);
    match (whole.first(), fine.and_then(Part::first)) {
        (_, Some((at, rows))) => (
            format!(
                "开跑后 {} 第一次不同，先出错的是 {}。",
                clock(at),
                names(rows)
            ),
            false,
        ),
        (Some((at, rows)), None) => (
            format!(
                "粗查在 {} 发现 {} 不同，细查没有重现：同一种跑法每次的结果可能就不同。",
                clock(at),
                names(rows)
            ),
            false,
        ),
        (None, None) if whole.moved() == 0 => (
            "两边一致，但没有一个系统在动，说明不了什么。换一份工厂在运转的存档。".into(),
            false,
        ),
        (None, None) => (
            format!("两边一致，{} 个系统在这段时间里变过。", whole.moved()),
            true,
        ),
    }
}

pub fn show(ui: &mut Ui, report: &Report) {
    let [a, b] = &report.runs;
    ui.label(format!(
        "存档 {}，{a} 和 {b} 各跑一遍（每秒帧数x工业线程数）。",
        report.world
    ));
    let (text, good) = verdict(report);
    let tone = if good {
        Color32::from_rgb(120, 190, 140)
    } else {
        DIFFERS
    };
    ui.label(RichText::new(text).size(17.).color(tone));
    ui.horizontal(|ui| {
        for (c, word) in [(MOVED, "在变，两边一样"), (DIFFERS, "两边不一样")] {
            let (rect, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
            ui.painter().rect_filled(rect, 0., c);
            ui.weak(word);
        }
        ui.weak("越靠上的越早出错，下面的多半是被它带坏的。");
    });
    ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        // 细查放前面，那才是要看的一段。
        for (i, part) in report.parts.iter().enumerate().rev() {
            let (Some(from), Some(to)) = (part.times.first(), part.times.last()) else {
                continue;
            };
            ui.add_space(8.);
            let kind = if i == 0 {
                "整段"
            } else {
                "出问题的那一段"
            };
            ui.strong(format!("{kind}：{} 到 {}", clock(*from), clock(*to)));
            table(ui, i, part, &report.runs);
        }
    });
}
