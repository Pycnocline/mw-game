//! “数值”表：每个数值一行，画出整段曲线，写明涨了多少、哪一次涨得最多。

use crate::state::State;
use crate::view::{amount, change, duration};
use egui::{pos2, vec2, Color32, Grid, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui};
use mw_trace_model::Series;

const SIZE: egui::Vec2 = vec2(420., 22.);
const LINE: Color32 = Color32::from_rgb(120, 180, 230);
const RISE: Color32 = Color32::from_rgb(230, 150, 90);

/// 横轴，各行共用，才能上下对着看。
#[derive(Clone, Copy)]
struct Axis {
    start: u64,
    end: u64,
}

impl Axis {
    fn of(all: &[Series]) -> Self {
        let first = all.iter().filter_map(|s| s.points.first()).map(|p| p.0);
        let last = all.iter().filter_map(|s| s.points.last()).map(|p| p.0);
        let start = first.min().unwrap_or(0);
        Self {
            start,
            end: last.max().unwrap_or(0).max(start + 1),
        }
    }

    fn x(self, at: u64, rect: Rect) -> f32 {
        let part = (at - self.start) as f64 / (self.end - self.start) as f64;
        rect.left() + part as f32 * rect.width()
    }

    fn at(self, x: f32, rect: Rect) -> u64 {
        let part = f64::from(((x - rect.left()) / rect.width()).clamp(0., 1.));
        self.start + (part * (self.end - self.start) as f64) as u64
    }
}

/// 画一行曲线，返回鼠标指着的时刻。
fn curve(ui: &mut Ui, s: &Series, axis: Axis, mark: Option<u64>) -> Option<u64> {
    let (rect, response) = ui.allocate_exact_size(SIZE, Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0., Color32::from_gray(18));
    let (low, high) = s.ends();
    let y = |v: f64| {
        // 一直不变的画在正中。
        let part = if high > low {
            (v - low) / (high - low)
        } else {
            0.5
        };
        rect.bottom() - 3. - part as f32 * (rect.height() - 6.)
    };
    let mut line: Vec<Pos2> = Vec::with_capacity(s.points.len() * 2);
    for &(at, v) in &s.points {
        // 两次取样之间不知道怎么变的，画成台阶。
        if let Some(before) = line.last().copied() {
            line.push(pos2(axis.x(at, rect), before.y));
        }
        line.push(pos2(axis.x(at, rect), y(v)));
    }
    p.add(Shape::line(line, Stroke::new(1.3, LINE)));
    if let Some(step) = s.biggest_rise() {
        let dot = pos2(axis.x(step.at, rect), y(s.value_at(step.at)));
        p.circle_filled(dot, 2.5, RISE);
    }
    if let Some(at) = mark {
        let faint = Stroke::new(1., Color32::from_white_alpha(70));
        p.vline(axis.x(at, rect), rect.y_range(), faint);
    }
    response.hover_pos().map(|h| axis.at(h.x, rect))
}

pub fn show(ui: &mut Ui, state: &mut State) {
    let time = &state.time;
    let varied = |s: &&Series| s.ends() != (0., 0.);
    let mut rows: Vec<&Series> = time.series.iter().filter(varied).collect();
    // 内存在前，波动大的在前，没变过的在最后。
    rows.sort_by(|a, b| {
        let key = |s: &Series| {
            let (low, high) = s.ends();
            let memory = time.name(s.site).starts_with("mem.");
            (low == high, !memory, low - high)
        };
        let (a, b) = (key(a), key(b));
        (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2))
    });
    if rows.is_empty() {
        ui.label("这份录制里没有数值。游戏录制时每秒取一次样，刚启动就存下的录制可能还没有。");
        return;
    }
    let axis = Axis::of(&time.series);
    let mark = state.mark;
    let read = |at: u64| format!("结束前 {}", duration((axis.end - at) as f64));
    ui.label(match mark {
        Some(at) => format!("鼠标处：{}。“当时”一列是那一刻的值。", read(at)),
        None => format!(
            "最近 {}，每秒一个点。橙点是一次涨得最多的地方。鼠标放在曲线上看当时的值。",
            duration((axis.end - axis.start) as f64)
        ),
    });
    let mut pointed = None;
    Grid::new("curves").striped(true).show(ui, |ui| {
        for n in ["名字", "曲线", "最后", "从头到尾", "一次涨得最多", "当时"] {
            ui.label(RichText::new(n).color(Color32::GRAY));
        }
        ui.end_row();
        for s in rows {
            let name = time.name(s.site);
            ui.label(name);
            pointed = pointed.or(curve(ui, s, axis, mark));
            ui.label(RichText::new(amount(name, s.last())).strong());
            ui.label(change(name, s.change()));
            ui.label(s.biggest_rise().map_or(String::new(), |step| {
                format!("{}，{}", change(name, step.by), read(step.at))
            }));
            ui.label(mark.map_or(String::new(), |at| amount(name, s.value_at(at))));
            ui.end_row();
        }
    });
    if state.mark != pointed {
        state.mark = pointed;
        ui.ctx().request_repaint();
    }
}
