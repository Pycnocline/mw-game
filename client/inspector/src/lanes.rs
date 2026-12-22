//! 时间线：每条泳道按嵌套层画条，滚轮缩放，拖动平移。

use crate::state::State;
use crate::view::{duration, View};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Rect, Sense, Stroke, Ui};
use mw_trace_model::{Bar, Lane, Timeline};

const ROW: f32 = 18.;
const TITLE: f32 = 18.;
const RULER: f32 = 18.;
const FONT: f32 = 11.5;

/// 同名同色。颜色只用来认出同一段，不表示快慢。
fn color(name: &str) -> Color32 {
    let hash = name.bytes().fold(2_166_136_261u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    let hue = (hash % 360) as f32 / 360.;
    egui::ecolor::Hsva::new(hue, 0.42, 0.72, 1.).into()
}

fn ruler(p: &Painter, rect: Rect, view: &View, origin: f64) {
    let step = view.step(f64::from(rect.width() / 110.));
    let first = ((view.start - origin) / step).ceil() as i64;
    for i in first.. {
        let at = i as f64 * step;
        let part = (at + origin - view.start) / view.span;
        if part > 1. {
            break;
        }
        let x = rect.left() + part as f32 * rect.width();
        p.vline(
            x,
            rect.y_range(),
            Stroke::new(1., Color32::from_white_alpha(14)),
        );
        let at = pos2(x + 3., rect.top() + 2.);
        let font = FontId::proportional(FONT);
        p.text(
            at,
            Align2::LEFT_TOP,
            duration(i as f64 * step),
            font,
            Color32::GRAY,
        );
    }
}

/// 画一条泳道，返回鼠标底下的那一条。
fn lane<'a>(
    p: &Painter,
    rect: Rect,
    view: &View,
    time: &Timeline,
    lane: &'a Lane,
    pointer: Option<egui::Pos2>,
) -> Option<&'a Bar> {
    let mut hit = None;
    // 每层已经画到哪个像素；挤在同一像素里的短条只画一次。
    let mut drawn = vec![f32::NEG_INFINITY; usize::from(lane.depth)];
    for b in lane.visible(view.range()) {
        let x = |at| rect.left() + view.x(at, rect.width());
        let (left, right) = (x(b.start).max(rect.left()), x(b.end).min(rect.right()));
        let done = &mut drawn[usize::from(b.depth)];
        if right <= *done + 0.5 {
            continue;
        }
        let right = right.max(left + 1.);
        *done = right;
        let top = rect.top() + f32::from(b.depth) * ROW;
        let body = Rect::from_min_max(pos2(left, top), pos2(right, top + ROW - 1.));
        let name = time.name(b.site);
        p.rect_filled(body, 1., color(name));
        if body.width() > 26. {
            let inside = p.with_clip_rect(body.intersect(p.clip_rect()));
            let text = if body.width() > 120. {
                format!("{name}  {}", duration((b.end - b.start) as f64))
            } else {
                name.to_owned()
            };
            let at = body.left_center() + vec2(4., 0.);
            let font = FontId::proportional(FONT);
            inside.text(at, Align2::LEFT_CENTER, text, font, Color32::from_gray(12));
        }
        if pointer.is_some_and(|at| body.contains(at)) {
            p.rect_stroke(
                body,
                1.,
                Stroke::new(1.5, Color32::WHITE),
                egui::StrokeKind::Inside,
            );
            hit = Some(b);
        }
    }
    hit
}

fn describe(time: &Timeline, b: &Bar) -> String {
    let mut text = format!(
        "{}\n耗时 {}，自身 {}",
        time.name(b.site),
        duration((b.end - b.start) as f64),
        duration(b.own as f64)
    );
    if b.arg != 0 {
        text += &format!("\n附带数字 {}", b.arg);
    }
    if let Some(s) = time.sites.get(b.site as usize).filter(|s| s.line > 0) {
        text += &format!("\n{}:{}", s.file, s.line);
    }
    text
}

/// 滚轮缩放，按住拖动平移，双击看全部。
fn navigate(ui: &Ui, response: &egui::Response, rect: Rect, state: &mut State) {
    if response.dragged() {
        let dx = response.drag_delta().x;
        state.view.pan(dx, rect.width(), &state.limit);
    }
    if response.double_clicked() {
        state.view = state.limit;
    }
    let Some(at) = response.hover_pos() else {
        return;
    };
    let (zoom, scroll) = ui.input(|i| (i.modifiers.shift, i.smooth_scroll_delta));
    let wheel = scroll.y + scroll.x;
    if zoom && wheel != 0. {
        state.view.pan(wheel, rect.width(), &state.limit);
    } else if wheel != 0. {
        let factor = (-f64::from(wheel) / 200.).exp();
        state
            .view
            .zoom(factor, at.x - rect.left(), rect.width(), &state.limit);
    }
}

pub fn show(ui: &mut Ui, state: &mut State) {
    let rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(rect, Sense::click_and_drag());
    navigate(ui, &response, rect, state);
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0., Color32::from_gray(24));
    let (time, view) = (&state.time, &state.view);
    let picked = state.frame.and_then(|i| time.frames.get(i));
    if let Some(f) = picked {
        let x = |at| rect.left() + view.x(at, rect.width());
        let band = Rect::from_x_y_ranges(x(f.start)..=x(f.end), rect.y_range());
        p.rect_filled(band, 0., Color32::from_white_alpha(12));
    }
    let origin = picked.map_or(time.start, |f| f.start) as f64;
    ruler(&p, rect, view, origin);
    let mut top = rect.top() + RULER;
    let mut hit = None;
    for l in &time.lanes {
        if top > rect.bottom() {
            break;
        }
        let font = FontId::proportional(FONT);
        let at = pos2(rect.left() + 4., top + 2.);
        p.text(at, Align2::LEFT_TOP, &l.name, font, Color32::LIGHT_GRAY);
        top += TITLE;
        let height = f32::from(l.depth) * ROW;
        let body = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
        hit = hit.or(lane(&p, body, view, time, l, response.hover_pos()));
        top += height + 4.;
    }
    if let Some(b) = hit {
        let text = describe(time, b);
        response.on_hover_text_at_pointer(text);
    }
}
