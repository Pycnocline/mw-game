//! 联机叠加界面：右上角状态徽标、`Tab` 居中玩家列表、断线/重连弹窗。

use super::hud::label;
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Window};
use mw_ui::i18n::{tr, tr_args};

/// 联机弹窗按钮产生的动作，由窗口循环每帧取走处理。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetAction {
    /// 立即重置退避并重新连接服务端。
    Reconnect,
    /// 断开连接并返回标题界面。
    ReturnToTitle,
}

/// 联机状态徽标语义分类，决定显示配色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetBadgeKind {
    Connecting,
    Connected,
    Reconnecting,
    Disconnected,
}

/// 联机 HUD 所需的精简状态快照。
#[derive(Clone, Debug)]
pub struct NetHudState {
    pub kind: NetBadgeKind,
    pub label: String,
    pub detail: Option<String>,
    pub players: Vec<u64>,
    pub revision: u64,
    pub show_modal: bool,
}

impl NetHudState {
    pub fn connecting() -> Self {
        Self {
            kind: NetBadgeKind::Connecting,
            label: tr("desk.net.connecting"),
            detail: None,
            players: Vec::new(),
            revision: 0,
            show_modal: false,
        }
    }

    fn color(&self) -> Color32 {
        match self.kind {
            NetBadgeKind::Connecting => Color32::from_rgb(245, 215, 130),
            NetBadgeKind::Connected => Color32::from_rgb(130, 220, 145),
            NetBadgeKind::Reconnecting => Color32::from_rgb(255, 175, 100),
            NetBadgeKind::Disconnected => Color32::from_rgb(255, 130, 120),
        }
    }
}

impl Overlay {
    pub fn set_net_status(
        &mut self,
        kind: NetBadgeKind,
        text: String,
        detail: Option<String>,
        show_modal: bool,
    ) {
        let state = self.net.get_or_insert_with(NetHudState::connecting);
        state.kind = kind;
        state.label = text;
        state.detail = detail;
        state.show_modal = show_modal;
    }

    pub fn set_net_roster(&mut self, revision: u64, players: Vec<u64>) {
        let state = self.net.get_or_insert_with(NetHudState::connecting);
        state.revision = revision;
        state.players = players;
    }

    pub fn take_net_action(&mut self) -> Option<NetAction> {
        self.net_action.borrow_mut().take()
    }

    pub(super) fn draw_net_badge(&self, p: &Painter, screen: Rect, y: f32) {
        let Some(net) = &self.net else {
            return;
        };
        label(
            p,
            Pos2::new(screen.right() - 12., y),
            Align2::RIGHT_TOP,
            &net.label,
            13.,
            net.color(),
        );
    }

    pub(super) fn draw_net_overlays(&self, ctx: &egui::Context, p: &Painter, screen: Rect) {
        let Some(net) = &self.net else {
            return;
        };
        if self.show_players && !net.show_modal {
            self.draw_players(p, screen, net);
        }
        if net.show_modal {
            self.draw_net_modal(ctx, net);
        }
    }

    fn draw_players(&self, p: &Painter, screen: Rect, net: &NetHudState) {
        let rows = net.players.len().max(1) as f32;
        let width = 260.;
        let height = 42. + rows * 22.;
        let rect = Rect::from_center_size(screen.center(), egui::vec2(width, height));
        p.rect_filled(rect, 6., Color32::from_black_alpha(195));
        p.rect_stroke(
            rect,
            6.,
            Stroke::new(1_f32, Color32::from_gray(140)),
            egui::StrokeKind::Inside,
        );
        let title = tr_args(
            "desk.net.players_title",
            &[
                ("count", &net.players.len().to_string()),
                ("rev", &net.revision.to_string()),
            ],
        );
        p.text(
            Pos2::new(rect.center().x, rect.top() + 18.),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(14.),
            Color32::from_rgb(245, 225, 175),
        );
        let mut y = rect.top() + 38.;
        if net.players.is_empty() {
            p.text(
                Pos2::new(rect.center().x, y + 6.),
                Align2::CENTER_CENTER,
                tr("desk.net.players_empty"),
                FontId::proportional(13.),
                Color32::from_gray(190),
            );
            return;
        }
        for id in &net.players {
            let line = tr_args("desk.net.player_row", &[("id", &id.to_string())]);
            p.text(
                Pos2::new(rect.left() + 16., y + 6.),
                Align2::LEFT_CENTER,
                line,
                FontId::proportional(13.),
                Color32::WHITE,
            );
            y += 22.;
        }
    }

    fn draw_net_modal(&self, ctx: &egui::Context, net: &NetHudState) {
        let title = if net.kind == NetBadgeKind::Disconnected {
            tr("desk.net.modal_disconnected")
        } else {
            tr("desk.net.modal_reconnecting")
        };
        Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                if let Some(detail) = &net.detail {
                    ui.label(detail);
                    ui.add_space(6.);
                }
                ui.horizontal(|ui| {
                    // 联机弹窗按钮音效在 `Play::handle_net_action` 中发射，避免改动 `overlay/mod.rs`。
                    if ui.button(tr("desk.net.btn_reconnect")).clicked() {
                        *self.net_action.borrow_mut() = Some(NetAction::Reconnect);
                    }
                    if ui.button(tr("desk.net.btn_title")).clicked() {
                        *self.net_action.borrow_mut() = Some(NetAction::ReturnToTitle);
                    }
                });
            });
    }
}
