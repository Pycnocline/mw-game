//! 流程图的绘制。卡片里从上到下：第几步和在哪做、做出什么、要做几次。

use mw_items::flow::{Node, Res};
use mw_items::ItemRegistry;

use super::events::{buttons, card_parts, Control};
use super::layout::{Wire, CARD_H, CARD_W};
use super::{Camera, FlowView, Scene, HEADER};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::pixel::{raised, sunken, RAISED, SUNKEN};
use crate::recipe_window::{fluid_color, fluid_name, station_name};
use crate::skin::{BAD_INK, GOOD_INK, INK, INK_DIM};
use crate::theme::*;
use crate::widgets::{button, tooltip_lines};

const BACK: Color = Color(24, 25, 29, 250);
const WIRES: [Color; 6] = [
    Color::rgb(0xe05252),
    Color::rgb(0xe8a13a),
    Color::rgb(0x8ccb4f),
    Color::rgb(0x3fc6c0),
    Color::rgb(0x6f8ff0),
    Color::rgb(0xc278d8),
];
/// 缩得比这还小时只画图标。
const READABLE: f32 = 0.55;

fn screen(c: Camera, r: Rect) -> Rect {
    Rect::new(
        c.x + r.x * c.zoom,
        c.y + r.y * c.zoom,
        r.w * c.zoom,
        r.h * c.zoom,
    )
}

pub(super) fn res_name(reg: &ItemRegistry, res: &Res) -> String {
    match res {
        Res::Item(i) => crate::i18n::item_def_name(reg.get(*i)),
        Res::Fluid(key) => fluid_name(key),
    }
}

/// 数量：物品写个数，液体写升。
fn amount(res: &Res, n: u64) -> String {
    match res {
        Res::Item(_) => format!("×{n}"),
        Res::Fluid(_) if n < 1000 => format!("{n} mL"),
        Res::Fluid(_) => format!("{} L", (n as f64 / 100.0).round() / 10.0),
    }
}

fn icon(out: &mut DrawList, reg: &ItemRegistry, r: Rect, res: &Res) {
    match res {
        Res::Item(i) => out.item(r, *i, Color::rgb(reg.get(*i).color)),
        Res::Fluid(key) => {
            out.fill(r.inset(r.w * 0.08), fluid_color(key));
        }
    }
}

fn tr(key: &str, args: &[(&str, &str)]) -> String {
    crate::i18n::tr_args(key, args)
}

/// 卡片底部的一句话：要做几次、缺多少。
fn status(node: &Node, res: &Res) -> (String, Color) {
    let short = node.need.saturating_sub(node.have);
    if node.way.is_none() {
        return if short == 0 {
            (crate::i18n::tr("ui.flow.ready"), GOOD_INK)
        } else {
            let n = amount(res, short);
            (tr("ui.flow.missing", &[("n", &n)]), BAD_INK)
        };
    }
    if node.runs == 0 {
        return (crate::i18n::tr("ui.flow.in_stock"), GOOD_INK);
    }
    let runs = node.runs.to_string();
    (tr("ui.flow.runs", &[("n", &runs)]), INK_DIM)
}

fn wire(out: &mut DrawList, c: Camera, w: &Wire, color: Color) {
    let t = (2.0 * c.zoom).max(1.0);
    let at = |p: (f32, f32)| (c.x + p.0 * c.zoom, c.y + p.1 * c.zoom);
    for pair in w.points.windows(2) {
        let (a, b) = (at(pair[0]), at(pair[1]));
        let r = Rect::new(
            a.0.min(b.0),
            a.1.min(b.1),
            (a.0 - b.0).abs() + t,
            (a.1 - b.1).abs() + t,
        );
        out.fill(r, color);
    }
    let Some(&end) = w.points.last() else { return };
    let (x, y) = at(end);
    let s = (2.0 * c.zoom).max(1.0);
    for i in 1..=3 {
        let i = i as f32;
        out.fill(
            Rect::new(x - i * s, y - i * s + t / 2.0, s, 2.0 * i * s),
            color,
        );
    }
}

impl FlowView {
    fn card(&self, out: &mut DrawList, reg: &ItemRegistry, s: &Scene, at: usize, r: Rect) {
        let c = s.camera;
        let z = c.zoom;
        let node = &s.graph.nodes[at];
        let res = self.book.res(node.res);
        let on = screen(c, r);
        raised(out, on, RAISED);
        if at == 0 {
            out.frame(on, ACCENT, (2.0 * z).max(1.0));
        }
        let parts = card_parts(r);
        let picture = screen(c, parts.icon);
        sunken(out, screen(c, parts.icon.inset(-2.0)), SUNKEN);
        icon(out, reg, picture, res);
        if z < READABLE {
            return;
        }
        let text = |out: &mut DrawList, x: f32, y: f32, t: String, size: f32, color| {
            out.text(c.x + x * z, c.y + y * z, t, size * z, color, Align::Left);
        };
        let place = match node.way {
            None => crate::i18n::tr("ui.flow.raw"),
            Some(w) => station_name(reg, &self.book.ways(node.res)[w].station),
        };
        let head = match node.step {
            Some(step) => format!("{step}. {place}"),
            None => place,
        };
        text(out, r.x + 6.0, r.y + 4.0, head, TEXT_SIZE - 2.0, INK_DIM);
        let title = format!("{} {}", res_name(reg, res), amount(res, node.need));
        text(out, r.x + 44.0, r.y + 22.0, title, TEXT_SIZE, INK);
        let (line, color) = status(node, res);
        text(out, r.x + 44.0, r.y + 40.0, line, TEXT_SIZE - 2.0, color);
        if let Some(rect) = self.switch_rect(node, r) {
            let now = node.way.map_or(0, |w| w + 1);
            let total = self.book.ways(node.res).len();
            let label = if now == 0 {
                crate::i18n::tr("ui.flow.craft")
            } else {
                tr(
                    "ui.flow.way",
                    &[("n", &now.to_string()), ("total", &total.to_string())],
                )
            };
            let b = screen(c, rect);
            raised(out, b, RAISED);
            out.text(
                b.x + b.w / 2.0,
                b.y + 1.0 * z,
                label,
                (TEXT_SIZE - 3.0) * z,
                INK,
                Align::Center,
            );
        }
        if !node.inputs.is_empty() {
            let b = screen(c, parts.toggle);
            raised(out, b, RAISED);
            let open = s.expanded[at];
            out.text(
                b.x + b.w / 2.0,
                b.y,
                if open { "−" } else { "+" },
                TITLE_SIZE * z,
                INK,
                Align::Center,
            );
        }
        if node.inputs.iter().any(|e| e.back) {
            let t = crate::i18n::tr("ui.flow.loop");
            text(
                out,
                r.right() - 34.0,
                r.y + 40.0,
                t,
                TEXT_SIZE - 2.0,
                BAD_INK,
            );
        }
    }

    /// 悬停说明：这一步每做一次放什么、出什么。
    fn tip(&self, out: &mut DrawList, reg: &ItemRegistry, s: &Scene, at: usize) {
        let node = &s.graph.nodes[at];
        let res = self.book.res(node.res);
        let mut lines = vec![res_name(reg, res)];
        if let Some(w) = node.way {
            let way = &self.book.ways(node.res)[w];
            let each = way
                .inputs
                .iter()
                .map(|&(i, n)| {
                    let r = self.book.res(i);
                    format!("{} {}", res_name(reg, r), amount(r, n))
                })
                .collect::<Vec<_>>()
                .join(" + ");
            let gets = amount(res, way.out);
            lines.push(tr("ui.flow.each", &[("in", &each), ("out", &gets)]));
            lines.push(tr(
                "ui.flow.total",
                &[
                    ("need", &amount(res, node.need)),
                    ("have", &amount(res, node.have)),
                ],
            ));
        }
        lines.push(crate::i18n::tr("ui.flow.hint.focus"));
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &lines, self.pointer.0, self.pointer.1, self.size);
    }

    pub(crate) fn draw(&self, reg: &ItemRegistry, inv: &mw_items::Inventory, out: &mut DrawList) {
        let s = self.scene(inv);
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), BACK);
        let hover = self.card_at(&s);
        let view = Rect::new(0.0, 0.0, self.size.0, self.size.1);
        let visible = |r: Rect| r.right() > 0.0 && r.x < view.w && r.bottom() > 0.0 && r.y < view.h;
        for w in &s.layout.wires {
            let base = WIRES[w.from % WIRES.len()];
            let color = match hover {
                Some(h) if h != w.from && h != w.to => base.with_alpha(50),
                _ => base,
            };
            wire(out, s.camera, w, color);
        }
        for &(at, r) in &s.layout.cards {
            if visible(screen(s.camera, Rect::new(r.x, r.y, CARD_W, CARD_H))) {
                self.card(out, reg, &s, at, r);
            }
        }
        self.header(out, reg, &s);
        if let Some(at) = hover {
            self.tip(out, reg, &s, at);
        }
    }

    fn header(&self, out: &mut DrawList, reg: &ItemRegistry, s: &Scene) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, HEADER), PANEL);
        let res = self.book.res(self.target);
        let name = res_name(reg, res);
        let n = amount(res, self.count);
        let title = tr("ui.flow.title", &[("name", &name), ("n", &n)]);
        out.text(10.0, 7.0, title, TITLE_SIZE, TEXT, Align::Left);
        let steps = s.graph.nodes.iter().filter(|n| n.step.is_some()).count();
        let hint = tr("ui.flow.hint", &[("steps", &steps.to_string())]);
        out.text(10.0, 28.0, hint, TEXT_SIZE - 1.0, TEXT_DIM, Align::Left);
        for (control, r) in buttons(self.size, !self.back.is_empty()) {
            let label = match control {
                Control::Back => crate::i18n::tr("ui.flow.back"),
                Control::Fewer => "−".into(),
                Control::More => "+".into(),
                Control::All => crate::i18n::tr(if self.all {
                    "ui.flow.collapse"
                } else {
                    "ui.flow.expand"
                }),
                Control::Fit => crate::i18n::tr("ui.flow.fit"),
                Control::Close => "×".into(),
            };
            let over = r.contains(self.pointer.0, self.pointer.1);
            button(out, r, &label, over, true);
        }
    }
}
