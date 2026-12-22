//! 帧时间条：每帧一根，下段是干活的时间，灰色是主动等待。点一下选中。

use crate::state::State;
use egui::{pos2, vec2, Color32, Rect, Sense, Stroke, Ui};

const HEIGHT: f32 = 64.;
/// 图上沿对应的帧时间；更慢的帧顶到头。
const TOP_MS: f64 = 50.;
const GOOD: Color32 = Color32::from_rgb(92, 158, 110);
const SLOW: Color32 = Color32::from_rgb(214, 164, 70);
const BAD: Color32 = Color32::from_rgb(210, 88, 80);
/// 主动等待的部分：限帧、窗口失焦。
const WAIT: Color32 = Color32::from_gray(74);

fn color(ms: f64) -> Color32 {
    match ms {
        v if v <= 1000. / 60. => GOOD,
        v if v <= 1000. / 30. => SLOW,
        _ => BAD,
    }
}

pub fn show(ui: &mut Ui, state: &mut State) {
    let size = vec2(ui.available_width(), HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0., Color32::from_gray(18));
    let frames = &state.time.frames;
    if frames.is_empty() {
        return;
    }
    let height = |ms: f64| (ms / TOP_MS).min(1.) as f32 * (HEIGHT - 4.);
    let columns = (rect.width() as usize).clamp(1, frames.len());
    let width = rect.width() / columns as f32;
    // 帧比像素多时一列画几帧里最慢的，尖峰不会被藏掉。
    let first = |c: usize| c * frames.len() / columns;
    let slowest = |c: usize| {
        let group = first(c)..first(c + 1).max(first(c) + 1);
        group.max_by(|&a, &b| frames[a].busy_ms().total_cmp(&frames[b].busy_ms()))
    };
    for c in 0..columns {
        let Some(f) = slowest(c).map(|i| frames[i]) else {
            continue;
        };
        let x = rect.left() + c as f32 * width;
        let gap = if width > 3. { 1. } else { 0. };
        let bar = |ms: f64| {
            let top = pos2(x, rect.bottom() - height(ms).max(1.));
            Rect::from_min_max(top, pos2(x + width - gap, rect.bottom()))
        };
        painter.rect_filled(bar(f.ms()), 0., WAIT);
        painter.rect_filled(bar(f.busy_ms()), 0., color(f.busy_ms()));
        if state
            .frame
            .is_some_and(|f| (first(c)..first(c + 1)).contains(&f))
        {
            let edge = Stroke::new(1.5, Color32::WHITE);
            let whole = Rect::from_min_max(pos2(x, rect.top()), bar(0.).max);
            painter.rect_stroke(whole, 0., edge, egui::StrokeKind::Inside);
        }
    }
    for ms in [1000. / 60., 1000. / 30.] {
        let y = rect.bottom() - height(ms);
        let line = Stroke::new(1., Color32::from_white_alpha(50));
        painter.hline(rect.x_range(), y, line);
    }
    let Some(at) = response.hover_pos() else {
        return;
    };
    let column = ((at.x - rect.left()) / width).max(0.) as usize;
    let Some(i) = slowest(column.min(columns - 1)) else {
        return;
    };
    let f = frames[i];
    let clicked = response.clicked() || response.dragged();
    let mut text = format!("第 {} 帧，{:.2} 毫秒", f.number, f.ms());
    if f.idle > 0 {
        text += &format!("，其中等待 {:.2}", f.ms() - f.busy_ms());
    }
    response.on_hover_text(text);
    if clicked && state.frame != Some(i) {
        state.select(i);
    }
}
