//! 体素局窗口循环的输入采样、鼠标捕获和界面动作。

use super::{Instant, Play};
use mw_player::{FrameInput, MoveInput};
use mw_ui::UiAction;
use winit::{event_loop::ActiveEventLoop, keyboard::KeyCode as Key, window::CursorGrabMode};

impl Play {
    pub(super) fn grab(&mut self, on: bool) {
        self.locked = on
            && self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
                .is_ok();
        if !self.locked {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
        }
        self.window.set_cursor_visible(!self.locked);
        self.attack = false;
        self.using = false;
    }

    pub(super) fn on_focus(&mut self, focused: bool) {
        self.overlay.sfx.set_focused(focused);
        if !focused {
            self.grab(false);
        }
    }

    /// 采样本帧输入。鼠标增量、滚轮和单击事件取走后清零。
    pub(super) fn sample(&mut self) -> FrameInput {
        let held = |k| self.keys.contains(&k);
        let axis = |a, b| i8::from(held(a)) as f32 - i8::from(held(b)) as f32;
        let active = self.locked && !self.vui.ui.open();
        let k = self.vui.ui.ui.settings.sensitivity;
        FrameInput {
            mouse_delta: std::mem::take(&mut self.mouse) * k,
            movement: if active {
                MoveInput {
                    forward: axis(Key::KeyW, Key::KeyS),
                    right: axis(Key::KeyD, Key::KeyA),
                    jump: held(Key::Space),
                    sprint: held(Key::ControlLeft),
                    sneak: held(Key::ShiftLeft),
                }
            } else {
                MoveInput::default()
            },
            sprint_pressed: active && std::mem::take(&mut self.sprint_tap),
            attack_held: active && self.attack,
            creative_break: false,
            holds_weapon: false,
            use_pressed: active && std::mem::take(&mut self.use_pressed),
            use_held: active && self.using,
            scroll: std::mem::take(&mut self.scroll),
            slot_key: self.slot.take(),
            holds_block: true,
        }
    }

    /// 界面打开时释放鼠标，关闭后重新捕获；设置落盘；退出前存档。
    pub(super) fn ui_action(&mut self, events: &ActiveEventLoop, action: UiAction) {
        match action {
            UiAction::Opened => self.grab(false),
            UiAction::Closed => {
                self.last = Instant::now();
                self.grab(true);
                if let Err(e) = crate::storage::save_settings(&self.vui.ui.ui.settings) {
                    eprintln!("{e}");
                }
            }
            UiAction::SaveGame => self.save(),
            UiAction::QuitToTitle => {
                self.save_on_exit();
                self.leave = true;
            }
            UiAction::ExitGame => {
                self.save_on_exit();
                events.exit();
            }
            UiAction::ApplyTag(c) => {
                let note = self.vui.apply_tag(&mut self.game, c);
                self.notice = (note, Instant::now() + std::time::Duration::from_secs(3));
            }
            // 库网终端的动作在 `VoxelUi::vault_action` 里处理。
            UiAction::VaultQuery(_) | UiAction::VaultTake { .. } | UiAction::VaultPutHeld => {}
            UiAction::SettingsChanged(_) => self.apply_settings(),
            UiAction::Drop(stack) => self.game.throw_stack(stack),
        }
    }

    pub(super) fn save(&mut self) {
        if let Err(e) = self.game.save() {
            eprintln!("存档失败：{e}");
        }
        self.vui.save();
        self.overlay.save();
        self.overlay.save_vitals(&self.game);
    }

    /// 正常退出世界时存档并尽力创建一次滚动备份，失败只记日志不阻塞退出。
    pub(super) fn save_on_exit(&mut self) {
        self.save();
        let Some(dir) = self.world.as_deref() else {
            return;
        };
        let stamp = crate::storage::unique_backup_stamp(dir, "b");
        if let Err(e) = mw_save::backup::create_backup(dir, stamp, 5) {
            eprintln!("自动备份失败：{e}");
        }
    }
}
