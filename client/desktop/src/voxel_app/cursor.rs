//! 鼠标捕获状态机：纯判定条件、首帧位移抑制与瞬时捕获失败的有界重试。

use super::Play;
use winit::window::CursorGrabMode;

/// 瞬时 `set_cursor_grab` 失败时的最大自动重试次数。
pub(super) const MAX_GRAB_RETRIES: u8 = 10;

/// 决定当前帧是否应捕获鼠标的只读上下文。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CursorContext {
    /// 窗口是否拥有系统输入焦点。
    pub(super) focused: bool,
    /// 暂停菜单、背包或任意模态界面是否打开。
    pub(super) ui_open: bool,
    /// 聊天框、全屏地图或联机模态弹窗等叠加层是否接管输入。
    pub(super) overlay_captures: bool,
    /// 指挥台俯视视角是否激活。
    pub(super) command_active: bool,
    /// 玩家是否处于死亡画面。
    pub(super) dead: bool,
}

/// 只有在有焦点且没有任何界面、叠加层、指挥台或死亡画面占用时才捕获鼠标。
pub(super) fn should_capture_cursor(ctx: &CursorContext) -> bool {
    ctx.focused && !ctx.ui_open && !ctx.overlay_captures && !ctx.command_active && !ctx.dead
}

/// 鼠标捕获同步需要跨帧保留的状态。
#[derive(Clone, Copy, Debug)]
pub(super) struct CursorState {
    focused: bool,
    last_want: bool,
    drop_first_motion: bool,
    os_grabbed: bool,
    retry_left: u8,
}

impl CursorState {
    /// 按窗口初始焦点创建状态。
    pub(super) fn new(focused: bool) -> Self {
        Self {
            focused,
            last_want: false,
            drop_first_motion: false,
            os_grabbed: false,
            retry_left: if focused { MAX_GRAB_RETRIES } else { 0 },
        }
    }

    /// 更新窗口焦点；重获焦点时重置捕获重试预算，失焦时清零重试与首帧抑制。
    pub(super) fn note_focus(&mut self, focused: bool) {
        self.focused = focused;
        if focused {
            self.retry_left = MAX_GRAB_RETRIES;
        } else {
            self.retry_left = 0;
            self.drop_first_motion = false;
        }
    }

    /// 取出并清除“跳过首次原始鼠标位移”标志。
    pub(super) fn take_drop_first_motion(&mut self) -> bool {
        std::mem::take(&mut self.drop_first_motion)
    }

    /// 根据期望捕获状态更新沿变化：从不需要变为需要时重置重试预算。
    pub(super) fn update_want(&mut self, want: bool) {
        if want && !self.last_want {
            self.retry_left = MAX_GRAB_RETRIES;
        } else if !want {
            self.retry_left = 0;
        }
        self.last_want = want;
    }

    /// 判断本次同步是否应调用系统 `set_cursor_grab`，允许时消耗一次重试预算。
    pub(super) fn should_try_grab(&mut self, want: bool, locked: bool) -> bool {
        self.update_want(want);
        if !want || locked || self.retry_left == 0 {
            return false;
        }
        self.retry_left -= 1;
        true
    }

    /// 系统捕获成功后更新状态：仅在从未锁定进入锁定时跳过下一条原始鼠标位移。
    pub(super) fn on_grab_success(&mut self, was_locked: bool) {
        self.retry_left = 0;
        self.os_grabbed = true;
        if !was_locked {
            self.drop_first_motion = true;
        }
    }

    /// 释放捕获时清除首帧位移抑制，并返回是否需要撤销此前的桌面 OS 捕获。
    pub(super) fn take_os_release(&mut self) -> bool {
        self.drop_first_motion = false;
        std::mem::take(&mut self.os_grabbed)
    }
}

impl Play {
    fn cursor_context(&self) -> CursorContext {
        CursorContext {
            focused: self.cursor_state.focused,
            ui_open: self.vui.ui.open(),
            overlay_captures: self.overlay.captures(),
            command_active: self.command.active(),
            dead: self.game.vitals_view().dead,
        }
    }

    fn clear_held_actions(&mut self) {
        self.attack = false;
        self.using = false;
        self.use_pressed = false;
        self.pick = false;
        self.left_down = false;
    }

    fn clear_released_inputs(&mut self) {
        self.touch.clear();
        self.pad.reset_latch();
        // 失去捕获时松开的键收不到，清掉才不会松键后继续走。
        self.keys.clear();
        self.sprint_tap = false;
        self.input.clear();
        self.overlay.show_players = false;
    }

    /// 统一同步光标捕获状态：所有进局、关界面、焦点变化、死亡/重生和每帧更新都走这里。
    pub(super) fn sync_cursor(&mut self) {
        let want = should_capture_cursor(&self.cursor_context());
        let was_locked = self.locked;
        // 触屏只维护逻辑锁定状态，不主动发起桌面 OS 捕获；
        // 但若此前由鼠标发起过 OS 捕获，释放时仍须归还光标，避免键鼠触屏混用卡死。
        if self.touch.seen() {
            self.cursor_state.update_want(want);
            self.locked = want;
            if was_locked != want {
                self.clear_held_actions();
                if !want {
                    if self.cursor_state.take_os_release() {
                        let _ = self.window.set_cursor_grab(CursorGrabMode::None);
                        self.window.set_cursor_visible(true);
                    }
                    self.clear_released_inputs();
                }
            }
            return;
        }
        if want {
            if self.cursor_state.should_try_grab(true, was_locked) {
                let grabbed = self
                    .window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
                    .is_ok();
                if grabbed {
                    self.locked = true;
                    self.cursor_state.on_grab_success(was_locked);
                    self.window.set_cursor_visible(false);
                    self.clear_held_actions();
                    self.gui.egui_ctx().memory_mut(|m| {
                        if let Some(id) = m.focused() {
                            m.surrender_focus(id);
                        }
                    });
                }
            }
        } else {
            self.cursor_state.update_want(false);
            if was_locked {
                self.locked = false;
                if self.cursor_state.take_os_release() {
                    let _ = self.window.set_cursor_grab(CursorGrabMode::None);
                    self.window.set_cursor_visible(true);
                }
                self.clear_held_actions();
                self.clear_released_inputs();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing_ctx() -> CursorContext {
        CursorContext {
            focused: true,
            ui_open: false,
            overlay_captures: false,
            command_active: false,
            dead: false,
        }
    }

    #[test]
    fn truth_table_covers_every_flag() {
        for bits in 0u8..32 {
            let ctx = CursorContext {
                focused: (bits & 1) != 0,
                ui_open: (bits & 2) != 0,
                overlay_captures: (bits & 4) != 0,
                command_active: (bits & 8) != 0,
                dead: (bits & 16) != 0,
            };
            let expect = ctx.focused
                && !ctx.ui_open
                && !ctx.overlay_captures
                && !ctx.command_active
                && !ctx.dead;
            assert_eq!(should_capture_cursor(&ctx), expect, "bits={bits:#b}");
        }
        assert!(should_capture_cursor(&playing_ctx()));
    }

    #[test]
    fn retry_budget_is_bounded_and_resets_properly() {
        let mut st = CursorState::new(true);
        for i in 0..MAX_GRAB_RETRIES {
            assert!(st.should_try_grab(true, false), "attempt {i}");
        }
        assert!(!st.should_try_grab(true, false), "exhausted must stop");

        // false -> true 沿变化重置预算
        assert!(!st.should_try_grab(false, false));
        assert!(st.should_try_grab(true, false));

        // 耗尽后重新获焦重置预算
        for _ in 0..(MAX_GRAB_RETRIES - 1) {
            assert!(st.should_try_grab(true, false));
        }
        assert!(!st.should_try_grab(true, false));
        st.note_focus(false);
        assert!(!st.should_try_grab(true, false));
        st.note_focus(true);
        assert!(st.should_try_grab(true, false));

        // 成功后清零预算
        st.on_grab_success(false);
        assert!(!st.should_try_grab(true, false));
        assert!(!st.should_try_grab(true, true));
    }

    #[test]
    fn drop_first_motion_triggers_once_per_lock_transition() {
        let mut st = CursorState::new(true);
        assert!(!st.take_drop_first_motion());
        assert!(!st.take_os_release());

        st.on_grab_success(false);
        assert!(st.take_drop_first_motion());
        assert!(!st.take_drop_first_motion(), "must consume once");

        // 已锁定状态重复成功不重新置位
        st.on_grab_success(true);
        assert!(!st.take_drop_first_motion());
        assert!(st.take_os_release());
        assert!(!st.take_os_release());

        // 释放与失焦均清除标志；仅此前真实捕获过 OS 光标时才需调用系统释放。
        st.on_grab_success(false);
        assert!(st.take_os_release());
        assert!(!st.take_drop_first_motion());
        assert!(!st.take_os_release());

        st.on_grab_success(false);
        st.note_focus(false);
        assert!(!st.take_drop_first_motion());
        assert!(st.take_os_release());
    }
}
