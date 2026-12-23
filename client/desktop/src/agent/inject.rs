//! 合成键鼠事件注入：走真实 `egui` 与窗口绑定层路径，不复制游戏输入逻辑。

use crate::agent::{
    self,
    keys::{BoundInput, ParsedKey},
    parse::ActReq,
    parse_input::{KeyReq, MouseAction, MouseReq, PressAction},
};
use crate::voxel_app::{binds, Play};
use mw_ui::Action as UiBind;
use winit::dpi::PhysicalPosition;
use winit::event::{MouseButton, MouseScrollDelta};

/// 向 `egui` 事件队列追加按键按下/松开及可选文本。
pub fn push_egui_key(key: &ParsedKey, action: PressAction) {
    let send = |pressed: bool| {
        if let Some(ek) = key.egui {
            agent::push_egui_event(egui::Event::Key {
                key: ek,
                physical_key: Some(ek),
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        if pressed {
            if let Some(t) = &key.text {
                if t != " " {
                    agent::push_egui_event(egui::Event::Text(t.clone()));
                }
            }
        }
    };
    match action {
        PressAction::Press => {
            send(true);
            send(false);
        }
        PressAction::Down => send(true),
        PressAction::Up => send(false),
    }
}

/// 向 `egui` 事件队列追加鼠标移动、点击与滚轮。
pub fn push_egui_mouse(req: &MouseReq) {
    let pos = egui::pos2(req.x, req.y);
    agent::push_egui_event(egui::Event::PointerMoved(pos));
    let btn = |pressed: bool| egui::Event::PointerButton {
        pos,
        button: req.button.1,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    match req.action {
        MouseAction::Move => {}
        MouseAction::Click => {
            agent::push_egui_event(btn(true));
            agent::push_egui_event(btn(false));
        }
        MouseAction::Down => agent::push_egui_event(btn(true)),
        MouseAction::Up => agent::push_egui_event(btn(false)),
    }
    if req.scroll != 0.0 {
        agent::push_egui_event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, req.scroll),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
    }
}

impl Play {
    pub(crate) fn apply_look_at(&mut self, at: [f32; 3]) -> (f32, f32) {
        let p = self.game.player();
        let eye = p.body.pos.as_vec3() + glam::Vec3::Y * p.body.eye_height;
        let d = glam::Vec3::from(at) - eye;
        let horiz = (d.x * d.x + d.z * d.z).sqrt().max(1e-5);
        let yaw = d.x.atan2(-d.z);
        let pitch = d.y.atan2(horiz).clamp(-1.55, 1.55);
        let look = &mut self.game.player_mut().look;
        look.yaw = yaw;
        look.pitch = pitch;
        self.immediate = true;
        (yaw, pitch)
    }

    pub(crate) fn ensure_play_focus(&mut self) {
        if !self.vui.ui.open() && !self.overlay.captures() && !self.locked {
            self.window.focus_window();
            self.cursor_state.note_focus(true);
            self.sync_cursor();
        }
    }

    pub(crate) fn inject_key(&mut self, kr: &KeyReq) {
        self.immediate = true;
        push_egui_key(&kr.key, kr.action);
        let text = kr.key.text.as_deref();
        match kr.action {
            PressAction::Press => {
                self.keyboard_parts(kr.key.code, text, false, true);
                self.keyboard_parts(kr.key.code, None, false, false);
            }
            PressAction::Down => self.keyboard_parts(kr.key.code, text, false, true),
            PressAction::Up => self.keyboard_parts(kr.key.code, None, false, false),
        }
    }

    pub(crate) fn inject_mouse(&mut self, mr: &MouseReq) {
        self.immediate = true;
        push_egui_mouse(mr);
        let k = self.window.scale_factor();
        self.cursor_moved(PhysicalPosition::new(
            f64::from(mr.x) * k,
            f64::from(mr.y) * k,
        ));
        match mr.action {
            MouseAction::Move => {}
            MouseAction::Click => {
                self.mouse_button(mr.button.0, true);
                self.mouse_button(mr.button.0, false);
            }
            MouseAction::Down => self.mouse_button(mr.button.0, true),
            MouseAction::Up => self.mouse_button(mr.button.0, false),
        }
        if mr.scroll != 0.0 {
            self.mouse_wheel(MouseScrollDelta::LineDelta(0.0, mr.scroll));
        }
    }

    pub(crate) fn inject_bind(&mut self, action: UiBind, down: bool) {
        let name = self.vui.ui.ui.settings.keys.key(action).to_string();
        let target = agent::keys::parse_bound_input(&name)
            .or_else(|| binds::canonical(action).map(BoundInput::Key));
        match target {
            Some(BoundInput::Key(code)) => self.keyboard_parts(code, None, false, down),
            Some(BoundInput::Mouse(btn)) => self.mouse_button(btn, down),
            None => match action {
                UiBind::Attack => self.mouse_button(MouseButton::Left, down),
                UiBind::Use => self.mouse_button(MouseButton::Right, down),
                UiBind::PickBlock => self.mouse_button(MouseButton::Middle, down),
                _ => {}
            },
        }
    }

    pub(crate) fn start_act_inputs(&mut self, req: &ActReq) {
        self.ensure_play_focus();
        self.immediate = true;
        if let Some(slot) = req.slot {
            self.inject_bind(UiBind::Slot(slot as u8), true);
            self.inject_bind(UiBind::Slot(slot as u8), false);
        }
        if req.scroll != 0 {
            self.mouse_wheel(MouseScrollDelta::LineDelta(0.0, req.scroll as f32));
        }
        self.apply_act_flags(req, true);
    }

    pub(crate) fn release_act_inputs(&mut self, req: &ActReq) {
        self.apply_act_flags(req, false);
    }

    fn apply_act_flags(&mut self, req: &ActReq, down: bool) {
        for (flag, bind) in [
            (req.forward, UiBind::Forward),
            (req.back, UiBind::Back),
            (req.left, UiBind::Left),
            (req.right, UiBind::Right),
            (req.jump, UiBind::Jump),
            (req.sneak, UiBind::Sneak),
            (req.sprint, UiBind::Sprint),
            (req.attack, UiBind::Attack),
            (req.use_item, UiBind::Use),
            (req.pick, UiBind::PickBlock),
        ] {
            if flag {
                self.inject_bind(bind, down);
            }
        }
    }
}
