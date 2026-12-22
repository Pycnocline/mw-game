//! 下半部分的几张表：这一帧慢在哪、看得见范围内的统计、两份录制对比、随时间变化的数值。

use crate::curves;
use crate::state::{State, Tab};
use crate::view::duration;
use egui::{Color32, Grid, RichText, ScrollArea, Ui};
use mw_trace_model::Verdict;

/// 一张表最多列这么多行。
const ROWS: usize = 60;

fn heads(ui: &mut Ui, names: &[&str]) {
    for n in names {
        ui.label(RichText::new(*n).color(Color32::GRAY));
    }
    ui.end_row();
}

fn blame(ui: &mut Ui, state: &State) {
    let Some(f) = state.frame.and_then(|i| state.time.frames.get(i)) else {
        ui.label("这份录制里没有帧。");
        return;
    };
    ui.label(format!(
        "第 {} 帧用了 {:.2} 毫秒。下面是比平常多花时间的地方，多得最多的在前。后台线程和画面并行，不一定拖慢这一帧。",
        f.number,
        f.ms()
    ));
    Grid::new("blame").striped(true).show(ui, |ui| {
        heads(ui, &["线程", "位置", "这一帧", "平常", "多出"]);
        for b in state.blame.iter().take(ROWS) {
            ui.label(&state.time.lanes[b.lane].name);
            ui.label(state.time.name(b.site));
            ui.label(format!("{:.2} 毫秒", b.ms));
            ui.label(format!("{:.2}", b.usual));
            ui.label(RichText::new(format!("+{:.2}", b.ms - b.usual)).strong());
            ui.end_row();
        }
    });
}

fn stats(ui: &mut Ui, state: &mut State) {
    let rows = state.stats().to_vec();
    ui.label("上面看得见的时间范围内，各处的合计。自身耗时不含里面更细的分段。");
    Grid::new("stats").striped(true).show(ui, |ui| {
        heads(ui, &["位置", "次数", "自身", "合计", "最长一次"]);
        for s in rows.iter().take(ROWS) {
            ui.label(state.time.name(s.site));
            ui.label(s.count.to_string());
            ui.label(RichText::new(duration(s.own as f64)).strong());
            ui.label(duration(s.total as f64));
            ui.label(duration(s.max as f64));
            ui.end_row();
        }
    });
}

fn changes(ui: &mut Ui, state: &State) {
    let Some((name, _)) = &state.base else {
        ui.label("在左边的列表里点“作对比”，选一份旧录制。");
        return;
    };
    ui.label(format!(
        "旧：{name}，新：{}。单位是每帧毫秒。每份切成五段，五段全部更快或更慢才算有变化。两次运行之间机器本身会漂移，所以只写“可能”。",
        state.title
    ));
    Grid::new("changes").striped(true).show(ui, |ui| {
        heads(ui, &["线程", "位置", "旧", "新", "变化", "结论"]);
        for c in state.changes.iter().take(ROWS) {
            let (word, color) = match c.verdict {
                Verdict::Faster => ("可能变快", Color32::from_rgb(120, 190, 140)),
                Verdict::Slower => ("可能变慢", Color32::from_rgb(230, 120, 110)),
                Verdict::Unclear => ("分不清", Color32::GRAY),
            };
            ui.label(&c.lane);
            ui.label(&c.name);
            ui.label(format!("{:.3}", c.old));
            ui.label(format!("{:.3}", c.new));
            ui.label(format!("{:+.3}", c.new - c.old));
            ui.label(RichText::new(word).color(color));
            ui.end_row();
        }
    });
}

pub fn show(ui: &mut Ui, state: &mut State) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.tab, Tab::Blame, "这一帧慢在哪");
        ui.selectable_value(&mut state.tab, Tab::Stats, "范围统计");
        ui.selectable_value(&mut state.tab, Tab::Compare, "两份对比");
        ui.selectable_value(&mut state.tab, Tab::Values, "数值");
    });
    ui.separator();
    ScrollArea::both()
        .auto_shrink(false)
        .show(ui, |ui| match state.tab {
            Tab::Blame => blame(ui, state),
            Tab::Stats => stats(ui, state),
            Tab::Compare => changes(ui, state),
            Tab::Values => curves::show(ui, state),
        });
}
