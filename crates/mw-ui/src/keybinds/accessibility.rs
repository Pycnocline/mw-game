//! 可达性与手柄辅助输入设置，以及切换式输入锁存状态机。
//!
//! 仅提供纯数据定义与状态推进逻辑，不直接接入窗口或设置页面。

use serde::{Deserialize, Serialize};

/// 动作的按住 / 切换模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoldMode {
    /// 按住期间生效，松开即结束。
    #[default]
    Hold,
    /// 按下一次开启，再按一次关闭。
    Toggle,
}

/// 默认摇杆径向死区。
const DEFAULT_STICK_DEADZONE: f32 = 0.15;
/// 默认扳机数字触发阈值。
const DEFAULT_TRIGGER_THRESHOLD: f32 = 0.4;

/// 可达性与手柄辅助输入选项。旧设置文件缺字段时自动回落为默认值。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accessibility {
    /// 潜行 / 飞行下降的触发方式。
    pub sneak_mode: HoldMode,
    /// 疾跑的触发方式。
    pub sprint_mode: HoldMode,
    /// 是否反转鼠标垂直视角。
    pub invert_mouse_y: bool,
    /// 是否反转手柄垂直视角。
    pub invert_pad_y: bool,
    /// 坐在载具上时镜头是否随车身倾斜。怕晕可以关掉。
    pub vehicle_tilt: bool,
    /// 附近爆炸时镜头轻轻震动。
    pub blast_shake: bool,
    /// 攻击 / 挖掘是否改为切换式。
    pub toggle_attack: bool,
    /// 使用 / 放置是否改为切换式。
    pub toggle_use: bool,
    /// 摇杆径向死区，范围 `0.0..=0.5`。
    pub stick_deadzone: f32,
    /// 扳机触发阈值，范围 `0.1..=0.95`。
    pub trigger_threshold: f32,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self {
            sneak_mode: HoldMode::Hold,
            sprint_mode: HoldMode::Hold,
            invert_mouse_y: false,
            invert_pad_y: false,
            vehicle_tilt: true,
            blast_shake: true,
            toggle_attack: false,
            toggle_use: false,
            stick_deadzone: DEFAULT_STICK_DEADZONE,
            trigger_threshold: DEFAULT_TRIGGER_THRESHOLD,
        }
    }
}

impl Accessibility {
    /// 将数值选项收敛到合法范围；非有限值（NaN、无穷大）回落到默认值。
    pub fn clamped(mut self) -> Self {
        self.stick_deadzone = if self.stick_deadzone.is_finite() {
            self.stick_deadzone.clamp(0.0, 0.5)
        } else {
            DEFAULT_STICK_DEADZONE
        };
        self.trigger_threshold = if self.trigger_threshold.is_finite() {
            self.trigger_threshold.clamp(0.1, 0.95)
        } else {
            DEFAULT_TRIGGER_THRESHOLD
        };
        self
    }
}

/// 可参与切换锁存的动作槽位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatchSlot {
    /// 潜行 / 飞行下降。
    Sneak,
    /// 疾跑。
    Sprint,
    /// 攻击 / 挖掘。
    Attack,
    /// 使用 / 放置。
    Use,
}

/// 切换式输入锁存状态；暂停、打开界面或失焦时应调用 [`LatchState::reset`]。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LatchState {
    /// 潜行锁存状态。
    pub sneak: bool,
    /// 疾跑锁存状态。
    pub sprint: bool,
    /// 攻击锁存状态。
    pub attack: bool,
    /// 使用锁存状态。
    pub use_action: bool,
}

impl LatchState {
    /// 推进指定槽位的状态并返回本帧动作是否应生效。
    ///
    /// - 切换模式下：`pressed` 为 `true` 时翻转锁存值并返回新值。
    /// - 按住模式下：清除可能残留的锁存位并直接返回 `held`。
    pub fn update(
        &mut self,
        cfg: &Accessibility,
        pressed: bool,
        held: bool,
        slot: LatchSlot,
    ) -> bool {
        let (is_toggle, state) = match slot {
            LatchSlot::Sneak => (cfg.sneak_mode == HoldMode::Toggle, &mut self.sneak),
            LatchSlot::Sprint => (cfg.sprint_mode == HoldMode::Toggle, &mut self.sprint),
            LatchSlot::Attack => (cfg.toggle_attack, &mut self.attack),
            LatchSlot::Use => (cfg.toggle_use, &mut self.use_action),
        };
        if is_toggle {
            if pressed {
                *state = !*state;
            }
            *state
        } else {
            *state = false;
            held
        }
    }

    /// 清空全部锁存状态，用于暂停或窗口失焦。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
