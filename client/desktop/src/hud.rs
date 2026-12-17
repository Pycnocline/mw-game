//! Presentation only. The session decides if a requested operation can be committed.
use egui::{
    pos2, vec2, Align2, Color32 as Color, Context, FontId, Painter, Pos2, Rect, Stroke, Ui,
};
use mw_scene::world::{Block, SLOTS};
use serde_json::Value;

mod icons;
mod orders;
mod panels;
mod play;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Panel {
    Play,
    Menu,
    Orders,
    Help,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Action {
    Open(Panel),
    TogglePower,
    TogglePause,
    CycleSpeed,
    Save,
    Load,
    Home,
    New(bool),
    Quit,
    Command(&'static str, u32),
}

pub struct Status<'a> {
    pub panel: Panel,
    pub view: &'a Value,
    pub power: bool,
    pub paused: bool,
    pub speed: u32,
    pub selected: usize,
    pub flying: bool,
    pub target: Option<Block>,
    pub toast: &'a str,
    pub locked: bool,
}

pub struct Hud {
    quantity: String,
    confirmation: Option<Action>,
}

impl Default for Hud {
    fn default() -> Self {
        Self {
            quantity: "10000".into(),
            confirmation: None,
        }
    }
}

impl Hud {
    pub fn draw(&mut self, ctx: &Context, state: &Status<'_>) -> Option<Action> {
        if state.panel != Panel::Menu {
            self.confirmation = None;
        }
        if state.panel == Panel::Play {
            play::draw(ctx, state);
            return None;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(shade(149)))
            .show(ctx, |ui| panels::draw(self, ui, state))
            .inner
    }
}

const WHITE: Color = Color::from_rgb(242, 249, 253);
const SOFT: Color = Color::from_rgb(181, 206, 217);
const INK: Color = Color::from_rgb(16, 32, 44);
const MINT: Color = Color::from_rgb(104, 242, 199);
const GOLD: Color = Color::from_rgb(255, 194, 73);
const ALERT: Color = Color::from_rgb(255, 150, 115);
const TILE: Color = Color::from_rgb(35, 56, 70);
const LEFT: Align2 = Align2::LEFT_CENTER;
const MID: Align2 = Align2::CENTER_CENTER;
const RIGHT: Align2 = Align2::RIGHT_CENTER;

fn shade(alpha: u8) -> Color {
    Color::from_rgba_unmultiplied(9, 26, 38, alpha)
}

fn rect(at: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_min_size(at, vec2(w, h))
}

fn card(p: &Painter, r: Rect, radius: u8, color: Color) {
    p.rect_filled(r.translate(vec2(0., 3.)), radius, shade(42));
    p.rect(
        r,
        radius,
        color,
        (1., Color::from_white_alpha(36)),
        egui::StrokeKind::Inside,
    );
}

fn text(p: &Painter, at: Pos2, anchor: Align2, s: impl ToString, size: f32, color: Color) -> Rect {
    p.text(at, anchor, s, FontId::proportional(size), color)
}

fn meter(p: &Painter, r: Rect, order: &Value, color: Color) {
    let fraction = count(order, "delivered") as f32 / count(order, "units").max(1) as f32;
    p.rect_filled(r, 4, Color::from_white_alpha(25));
    if fraction > 0. {
        p.rect_filled(
            rect(r.min, r.width() * fraction.min(1.), r.height()),
            4,
            color,
        );
    }
}

fn count(row: &Value, key: &str) -> u64 {
    row[key].as_u64().unwrap_or_default()
}

fn number(v: u64) -> String {
    let mut word = v.to_string();
    for pos in (1..word.len()).rev().skip(2).step_by(3) {
        word.insert(pos, ',');
    }
    word
}

fn tickets(view: &Value) -> &[Value] {
    view["orders"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn active(job: &Value) -> bool {
    !matches!(job["status"].as_str(), Some("cancelled" | "complete"))
}

fn status(job: &Value) -> (&'static str, Color) {
    match job["status"].as_str() {
        Some("blocked") => ("待处理", ALERT),
        Some("running") => ("生产中", MINT),
        Some("queued") => ("排队中", GOLD),
        Some("complete") => ("已完成", MINT),
        Some("cancelled") => ("已取消", SOFT),
        _ => ("待下单", SOFT),
    }
}

fn eta(job: &Value, view: &Value) -> String {
    if !active(job) {
        return if job["status"] == "complete" {
            "成品已入库"
        } else {
            "已停止新批次"
        }
        .into();
    }
    if let Some(eta) = job["eta_ms"].as_u64() {
        let left = eta.saturating_sub(count(view, "now_ms")).div_ceil(1000);
        return format!("剩余 {} 分 {:02} 秒", left / 60, left % 60);
    }
    match job["blocked_reason"].as_str() {
        Some("raw_shortage") => return format!("缺少 {} 件原料", number(count(job, "shortage"))),
        Some("warehouse_missing") => "缺少仓库",
        Some("warehouse_full")
            if count(view, "capacity").saturating_sub(count(view, "stock"))
                >= count(view, "batch_units").max(1) =>
        {
            "交付前需取货"
        }
        Some("warehouse_full") => "成品仓已满",
        Some("press_power_off") => "冲压机断电",
        Some("assembly_power_off") => "装配机断电",
        Some("pipe_broken") => "运输管断开",
        Some("output_broken") => "入库管断开",
        _ => "等待前单",
    }
    .into()
}

#[cfg(test)]
mod tests;
