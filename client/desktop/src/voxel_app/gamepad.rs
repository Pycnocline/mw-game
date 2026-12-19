//! 桌面端手柄轮询后端接口、空后端默认实现与可达性锁存协调器。
//!
//! 物理手柄轮询由 `gamepad` 特性下的 `real` 提供；没有该特性、
//! 或系统没有手柄子系统时使用 [`NullPadBackend`]。
#![forbid(unsafe_code)]

#[cfg(feature = "gamepad")]
mod real;

use mw_ui::keybinds::accessibility::{Accessibility, LatchSlot, LatchState};
use mw_ui::keybinds::pad_adapter::{InputPromptMode, PadAdapter, PadFrame, PadState};
use mw_ui::pad_nav::{route_pad_frame, PadRoute, StickNav};

/// 非阻塞手柄状态轮询后端接口。
pub trait PadBackend {
    /// 读取本帧原始手柄状态快照；未接入硬件时返回 `PadState::default()`。
    fn poll(&mut self) -> PadState;
}

/// 默认空后端：无物理手柄接入，始终报告断开状态。
#[derive(Clone, Copy, Debug, Default)]
pub struct NullPadBackend;

impl PadBackend for NullPadBackend {
    fn poll(&mut self) -> PadState {
        PadState::default()
    }
}

/// 封装手柄适配器、轮询后端与切换式输入锁存状态。
pub struct GamepadInput {
    adapter: PadAdapter,
    backend: Box<dyn PadBackend>,
    /// 切换式输入锁存状态（潜行 / 疾跑 / 攻击 / 使用）。
    pub latch: LatchState,
    stick: StickNav,
    prev_raw: [bool; 4],
}

fn slot_index(slot: LatchSlot) -> usize {
    match slot {
        LatchSlot::Sneak => 0,
        LatchSlot::Sprint => 1,
        LatchSlot::Attack => 2,
        LatchSlot::Use => 3,
    }
}

impl GamepadInput {
    /// 创建手柄输入协调器：有 `gamepad` 特性且手柄子系统可用时接真实后端，否则用 [`NullPadBackend`]。
    pub fn new() -> Self {
        #[cfg(feature = "gamepad")]
        if let Some(real) = real::GilrsBackend::open() {
            return Self::with_backend(Box::new(real));
        }
        Self::with_backend(Box::new(NullPadBackend))
    }

    /// 使用自定义轮询后端创建手柄输入协调器。
    #[allow(dead_code)] // 预留给后续平台手柄轮询后端与测试接入
    pub fn with_backend(backend: Box<dyn PadBackend>) -> Self {
        Self {
            adapter: PadAdapter::new(),
            backend,
            latch: LatchState::default(),
            stick: StickNav::default(),
            prev_raw: [false; 4],
        }
    }

    /// 轮询手柄并推进适配器状态机；若发生断连则同步清空锁存状态。
    pub fn poll(&mut self, cfg: &Accessibility, dt: f32) -> PadFrame {
        let raw = self.backend.poll();
        let frame = self.adapter.update(&raw, cfg, dt);
        if frame.disconnected {
            self.latch.reset();
            self.prev_raw = [false; 4];
        }
        frame
    }

    /// 推进指定槽位的按住 / 切换锁存状态并返回本帧动作是否生效。
    pub fn latch_update(&mut self, cfg: &Accessibility, held: bool, slot: LatchSlot) -> bool {
        let idx = slot_index(slot);
        let pressed = held && !self.prev_raw[idx];
        self.prev_raw[idx] = held;
        self.latch.update(cfg, pressed, held, slot)
    }

    /// 收到键鼠输入时调用，将按键提示模式切回键鼠。
    pub fn notify_keyboard_mouse(&mut self) {
        self.adapter.notify_keyboard_mouse();
    }

    /// 按当前界面状态将本帧手柄快照分流为改键、界面导航或游戏输入。
    pub fn route(
        &mut self,
        frame: &PadFrame,
        dt: f32,
        listening_pad: bool,
        ui_open: bool,
    ) -> PadRoute {
        route_pad_frame(frame, &mut self.stick, dt, listening_pad, ui_open)
    }

    /// 当前按键提示模式。
    pub fn prompt_mode(&self) -> InputPromptMode {
        self.adapter.prompt_mode
    }

    /// 仅清空按住锁存状态与摇杆连发，保留按键边沿历史（防止打开界面时同帧连击关闭）。
    pub fn reset_latch(&mut self) {
        self.latch.reset();
        self.prev_raw = [false; 4];
        self.stick.reset();
    }

    /// 清空按住、扳机滞回与锁存状态，用于窗口失焦或断开连接。
    pub fn reset(&mut self) {
        self.adapter.reset();
        self.reset_latch();
    }
}
