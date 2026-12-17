//! All in-world overlays are paint only. No egui widget can steal a build click.
use super::*;

pub(super) fn draw(ctx: &Context, s: &Status<'_>) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let screen = ctx.screen_rect();
    let margin = (screen.width() * 0.019).clamp(12., 28.);
    let top = screen.min + vec2(margin, margin);
    identity(&p, top, s);
    order(&p, top + vec2(0., 62.), s);
    controls(&p, pos2(screen.right() - margin, top.y), s);
    reticle(&p, screen.center());
    let bar = pos2(screen.center().x, screen.bottom() - 84.);
    palette(&p, bar, s.selected);
    let hints = if s.flying {
        "空格 上升    Shift 下降    左键 拆除    右键 放置    Z 撤销    F 退出飞行"
    } else {
        "WASD 移动    左键 拆除    右键 放置    滚轮 切换    Z 撤销    F 飞行"
    };
    chip(&p, bar + vec2(0., 62.), hints, 13., WHITE);
    let above = bar - vec2(0., 71.);
    if !s.locked {
        chip(
            &p,
            above,
            "点击画面开始操作    ·    Esc 打开菜单",
            15.,
            GOLD,
        );
    } else if let Some(block) = s.target {
        chip(
            &p,
            above,
            &format!("{}    ·    E 检查", block.label()),
            14.,
            WHITE,
        );
    }
    if !s.toast.is_empty() {
        chip(&p, above - vec2(0., 40.), s.toast, 15., MINT);
    }
}

pub(super) fn chip(p: &Painter, pos: Pos2, label: &str, font: f32, color: Color) {
    let galley = p.layout_no_wrap(label.into(), FontId::proportional(font), color);
    let area = Rect::from_center_size(pos, galley.size() + vec2(28., 10.));
    p.rect_filled(area, 8, shade(220));
    p.galley(pos - galley.size() * 0.5, galley, color);
}

fn identity(p: &Painter, at: Pos2, s: &Status<'_>) {
    card(p, rect(at, 240., 52.), 12, shade(235));
    icons::logo(p, at + vec2(27., 26.));
    text(p, at + vec2(52., 26.), LEFT, "海岬工场", 20., WHITE);
    let (label, color) = match (s.power, count(s.view, "links") & 3) {
        (false, _) => ("已断电", ALERT),
        (_, 0) => ("未接线", ALERT),
        (_, 3) => ("已供电", MINT),
        _ => ("部分供电", GOLD),
    };
    let pos = at + vec2(224., 26.);
    let r = text(p, pos, RIGHT, label, 14., color);
    p.circle_filled(r.left_center() - vec2(11., 0.), 4., color);
}

fn order(p: &Painter, at: Pos2, s: &Status<'_>) {
    let jobs = tickets(s.view);
    let job = jobs
        .iter()
        .find(|j| active(j))
        .or_else(|| jobs.last())
        .unwrap_or(&Value::Null);
    card(p, rect(at, 240., 129.), 12, shade(220));
    icons::gear(p, at + vec2(23., 24.));
    text(p, at + vec2(40., 24.), LEFT, "精密齿轮", 16., WHITE);
    let (label, color) = if s.paused {
        ("已暂停", GOLD)
    } else {
        status(job)
    };
    text(p, at + vec2(224., 24.), RIGHT, label, 14., color);
    if jobs.is_empty() {
        text(p, at + vec2(16., 60.), LEFT, "按 O 创建首笔订单", 19., GOLD);
        text(p, at + vec2(16., 100.), LEFT, "每批生产 100 件", 14., SOFT);
        return;
    }
    let amount = number(count(job, "delivered"));
    let end = text(p, at + vec2(16., 58.), LEFT, amount, 27., WHITE).right();
    let total = number(count(job, "units"));
    text(
        p,
        pos2(end + 7., at.y + 61.),
        LEFT,
        format!("/ {total} 件"),
        15.,
        SOFT,
    );
    meter(p, rect(at + vec2(16., 81.), 208., 6.), job, GOLD);
    let time = eta(job, s.view);
    text(p, at + vec2(16., 106.), LEFT, time, 13., WHITE);
    let inventory = if active(job) {
        format!("在途 {}", number(count(s.view, "in_transit")))
    } else {
        format!("库存 {}", number(count(s.view, "stock")))
    };
    text(p, at + vec2(224., 106.), RIGHT, inventory, 13., SOFT);
}

fn controls(p: &Painter, at: Pos2, s: &Status<'_>) {
    let speed = format!("{}×", s.speed);
    let pause = if s.paused { "继续" } else { "暂停" };
    let keys = [
        ("P", pause),
        ("T", speed.as_str()),
        ("O", "订单"),
        ("H", "帮助"),
        ("Esc", "菜单"),
    ];
    let width = 380.;
    let start = at - vec2(width, 0.);
    card(p, rect(start, width, 44.), 11, shade(219));
    let mut x = start.x + 12.;
    for (key, label) in keys {
        let w = if key == "Esc" { 34. } else { 22. };
        let keycap = rect(pos2(x, start.y + 11.), w, 22.);
        let color = if key == "O" {
            GOLD
        } else {
            Color::from_rgb(57, 82, 96)
        };
        p.rect_filled(keycap, 5, color);
        text(
            p,
            keycap.center(),
            MID,
            key,
            13.,
            if key == "O" { INK } else { WHITE },
        );
        text(
            p,
            keycap.right_center() + vec2(6., 0.),
            LEFT,
            label,
            14.,
            WHITE,
        );
        x += 70.;
    }
}

fn reticle(p: &Painter, pos: Pos2) {
    for axis in [vec2(0., 1.), vec2(1., 0.), vec2(-1., 0.), vec2(0., -1.)] {
        let line = [pos + axis * 3., pos + axis * 10.];
        p.line_segment(line, (4., shade(190)));
        p.line_segment(line, (2., WHITE));
    }
    p.circle_filled(pos, 1.2, WHITE);
}

fn palette(p: &Painter, pos: Pos2, selected: usize) {
    let step = 78.;
    let band = Rect::from_center_size(pos, vec2(step * SLOTS.len() as f32 + 12., 90.));
    card(p, band, 14, shade(235));
    for (i, block) in SLOTS.into_iter().enumerate() {
        let slot = rect(band.min + vec2(8. + i as f32 * step, 8.), step - 4., 74.);
        let on = i == selected;
        let accent = if on { GOLD } else { SOFT };
        let color = if on {
            Color::from_rgb(97, 75, 47)
        } else {
            Color::from_rgb(45, 68, 81)
        };
        let border = if on {
            Stroke::new(2.0_f32, GOLD)
        } else {
            Stroke::NONE
        };
        p.rect(slot, 8, color, border, egui::StrokeKind::Inside);
        text(p, slot.min + vec2(8., 12.), LEFT, i + 1, 12., accent);
        icons::block(p, slot.center() - vec2(0., 8.), 46., block);
        text(
            p,
            slot.center() + vec2(0., 22.),
            MID,
            block.label(),
            14.,
            if on { GOLD } else { WHITE },
        );
    }
}
