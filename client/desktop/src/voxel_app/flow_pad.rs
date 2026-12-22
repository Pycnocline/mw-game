//! 体素局里手柄输入的分流、输入采样与游戏快捷键触发，避免界面打开时输入穿透到世界。
#![forbid(unsafe_code)]

use super::Play;
use mw_player::{FrameInput, MoveInput};
use mw_ui::{Action, Key as UiKey, PadFrame, PadRoute, UiEvent};
use winit::keyboard::KeyCode as Key;

impl Play {
    /// 轮询手柄并按当前界面状态分流；返回值 `(pad_frame, allow_gameplay)`。
    ///
    /// 当手柄改键页等待新键或任意界面/叠加层打开时，本方法会返回 `allow_gameplay = false`，
    /// 并将界面导航事件暂存到 `self.pad_ui`，严禁穿透到游戏世界操作。
    pub(super) fn poll_pad_route(&mut self, dt: f32) -> (PadFrame, bool) {
        let access = self.vui.ui.ui.settings.accessibility.clone();
        let pad = self.pad.poll(&access, dt);
        let listening_pad = self.vui.ui.ui.listening_pad();
        let ui_open = self.vui.ui.open();
        let overlay_busy = self.overlay.captures();
        let route = self
            .pad
            .route(&pad, dt, listening_pad, ui_open || overlay_busy);
        let mut gameplay_pad = false;
        match route {
            PadRoute::Bind(button) => {
                self.vui.ui.ui.bind_pad(button);
                self.apply_settings();
                self.save_settings_now();
            }
            PadRoute::Ui(events) => {
                // 聊天/全屏地图占用时不要把手柄按键送入底层物品界面。
                if ui_open {
                    self.pad_ui.extend(events);
                }
            }
            PadRoute::Gameplay => {
                gameplay_pad = true;
            }
        }
        let active = self.locked && !ui_open && !overlay_busy && gameplay_pad;
        if active {
            let drop_pressed = {
                let binds = &self.vui.ui.ui.settings.pad_binds;
                if pad.pause_pressed {
                    self.pad_ui.push(UiEvent::Key(UiKey::Escape));
                    false
                } else if pad.action_pressed(binds, Action::Inventory) {
                    self.pad_ui.push(UiEvent::Key(UiKey::Inventory));
                    false
                } else if pad.action_pressed(binds, Action::Recipes) {
                    self.pad_ui.push(UiEvent::Key(UiKey::Recipes));
                    false
                } else if pad.action_pressed(binds, Action::SwapHands) {
                    self.pad_ui.push(UiEvent::Key(UiKey::SwapHands));
                    false
                } else {
                    pad.action_pressed(binds, Action::Drop)
                }
            };
            if drop_pressed {
                self.throw_key();
            }
        }
        (pad, active)
    }

    /// 采样本帧输入。鼠标增量、滚轮和单击事件取走后清零；非游玩状态严格归零防止穿透。
    pub(super) fn sample(&mut self, dt: f32) -> FrameInput {
        let (pad, active) = self.poll_pad_route(dt);
        let touch = self.touch.take(std::time::Instant::now());
        let held = |k| self.keys.contains(&k);
        let axis = |a, b| i8::from(held(a)) as f32 - i8::from(held(b)) as f32;
        let settings = &self.vui.ui.ui.settings;
        let access = &settings.accessibility;
        let pad_binds = &settings.pad_binds;
        let mut mouse_delta = (std::mem::take(&mut self.mouse) + touch.look) * settings.sensitivity;
        if access.invert_mouse_y {
            mouse_delta.y = -mouse_delta.y;
        }
        if active {
            mouse_delta.x += pad.look_delta.0;
            mouse_delta.y += pad.look_delta.1;
        } else {
            mouse_delta = glam::Vec2::ZERO;
            self.pad.reset_latch();
        }
        let sneak_raw = active
            && (held(Key::ShiftLeft) || touch.sneak || pad.action_held(pad_binds, Action::Sneak));
        let sprint_raw = active
            && (held(Key::ControlLeft)
                || touch.sprint
                || pad.action_held(pad_binds, Action::Sprint));
        let attack_raw =
            active && (self.attack || touch.dig || pad.action_held(pad_binds, Action::Attack));
        let use_raw = active && (self.using || pad.action_held(pad_binds, Action::Use));
        let sneak = self.pad.latch_update(
            access,
            sneak_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Sneak,
        );
        let sprint = self.pad.latch_update(
            access,
            sprint_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Sprint,
        );
        let attack_held = self.pad.latch_update(
            access,
            attack_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Attack,
        );
        let use_held = self.pad.latch_update(
            access,
            use_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Use,
        );
        let sprint_tap =
            std::mem::take(&mut self.sprint_tap) || pad.action_pressed(pad_binds, Action::Sprint);
        let use_tap =
            std::mem::take(&mut self.use_pressed) || pad.action_pressed(pad_binds, Action::Use);
        let forward =
            (axis(Key::KeyW, Key::KeyS) + pad.move_axis.1 + touch.walk.y).clamp(-1.0, 1.0);
        let right = (axis(Key::KeyD, Key::KeyA) + pad.move_axis.0 + touch.walk.x).clamp(-1.0, 1.0);
        let jump =
            active && (held(Key::Space) || touch.jump || pad.action_held(pad_binds, Action::Jump));
        let mut raw_scroll = std::mem::take(&mut self.scroll);
        // 联机时只有服务端认的创造身份才能按高速飞，否则会被拉回。
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.game.set_cruise(self.net.is_none() || creative);
        let alive = !self.game.vitals_view().dead;
        self.game.set_dash(active && alive && held(Key::KeyZ));
        // 按住调速键时鼠标左右和滚轮归速度条，镜头不动。
        let tuning = active && alive && held(Key::KeyX) && self.game.can_tune_flight();
        self.tune_flight(tuning, &mut mouse_delta, &mut raw_scroll);
        let raw_slot = self.slot.take();
        FrameInput {
            mouse_delta,
            movement: if active {
                MoveInput {
                    forward,
                    right,
                    jump,
                    sprint,
                    sneak,
                }
            } else {
                MoveInput::default()
            },
            sprint_pressed: active && sprint_tap,
            // 开关式按键也要松开：菜单开着时不能接着挖、接着用。
            attack_held: active && attack_held,
            creative_break: false,
            holds_weapon: false,
            use_pressed: active && use_tap,
            use_held: active && use_held,
            scroll: if active {
                raw_scroll + pad.hotbar_step
            } else {
                0
            },
            slot_key: if active { raw_slot } else { None },
            holds_block: true,
            block_passable: false,
            held_tool: None,
        }
    }
}
