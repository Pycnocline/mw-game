//! 手柄到界面事件的纯逻辑转换、摇杆连发、路由分发与不规则格子空间焦点导航。
//!
//! 本模块不依赖窗口库、图形库或手柄驱动，便于在 `mw-ui` 中完整单元测试。
#![forbid(unsafe_code)]

use crate::draw::Rect;
use crate::input::{Key, UiEvent};
use crate::keybinds::gamepad::{NavDir, PadButton};
use crate::keybinds::pad_adapter::PadFrame;

/// 左摇杆推动触发首次离散导航的阈值。
const STICK_ON: f32 = 0.55;
/// 左摇杆回中解除导航状态的迟滞阈值。
const STICK_OFF: f32 = 0.35;
/// 按住左摇杆方向后开始连发的等待时间（秒）。
const REPEAT_DELAY: f32 = 0.38;
/// 左摇杆离散导航连发间隔（秒）。
const REPEAT_INTERVAL: f32 = 0.14;

/// 摇杆离散方向连发状态机，用于界面打开时把连续摇杆轴转为单次方向事件。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StickNav {
    held: Option<NavDir>,
    timer: f32,
    repeating: bool,
}

impl StickNav {
    /// 清空当前按住方向与连发计时。
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// 推进一帧左摇杆轴值 `(right, forward)`，返回本帧应触发的离散方向。
    pub fn update(&mut self, axis: (f32, f32), dt: f32) -> Option<NavDir> {
        let (x, y) = (
            if axis.0.is_finite() { axis.0 } else { 0.0 },
            if axis.1.is_finite() { axis.1 } else { 0.0 },
        );
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let mag = x.hypot(y);
        if mag < STICK_OFF {
            self.reset();
            return None;
        }
        let dir = if x.abs() >= y.abs() {
            if x >= STICK_ON {
                Some(NavDir::Right)
            } else if x <= -STICK_ON {
                Some(NavDir::Left)
            } else {
                None
            }
        } else if y >= STICK_ON {
            Some(NavDir::Up)
        } else if y <= -STICK_ON {
            Some(NavDir::Down)
        } else {
            None
        };
        let Some(dir) = dir else {
            if mag < STICK_ON {
                // 保持在迟滞区间内，不重新触发也不立刻清零。
                return None;
            }
            self.reset();
            return None;
        };
        if self.held != Some(dir) {
            self.held = Some(dir);
            self.timer = REPEAT_DELAY;
            self.repeating = false;
            return Some(dir);
        }
        self.timer -= dt;
        if self.timer <= 0.0 {
            self.repeating = true;
            self.timer = REPEAT_INTERVAL;
            return Some(dir);
        }
        None
    }
}

/// 一帧手柄输入的分流结果。
#[derive(Clone, Debug, PartialEq)]
pub enum PadRoute {
    /// 手柄改键页等待输入中：将刚按下的键交给 `bind_pad`，不触发导航或游戏。
    Bind(PadButton),
    /// 界面打开中：仅输出界面导航事件，禁止穿透到游戏世界。
    Ui(Vec<UiEvent>),
    /// 没有打开界面且未在改键：允许游戏逻辑读取移动、视角与动作。
    Gameplay,
}

fn dir_key(dir: NavDir) -> Key {
    match dir {
        NavDir::Up => Key::Up,
        NavDir::Down => Key::Down,
        NavDir::Left => Key::Left,
        NavDir::Right => Key::Right,
    }
}

/// 在界面打开时把一帧 [`PadFrame`] 转为离散 [`UiEvent`] 列表。
pub fn pad_ui_events(frame: &PadFrame, stick: &mut StickNav, dt: f32) -> Vec<UiEvent> {
    let mut out = Vec::new();
    let dpad = frame.nav_dir();
    if let Some(dir) = dpad {
        stick.reset();
        out.push(UiEvent::Key(dir_key(dir)));
    } else if let Some(dir) = stick.update(frame.move_axis, dt) {
        out.push(UiEvent::Key(dir_key(dir)));
    }
    for &btn in &frame.pressed {
        match btn {
            PadButton::South => out.push(UiEvent::Key(Key::Enter)),
            PadButton::East => out.push(UiEvent::Key(Key::Escape)),
            PadButton::West => out.push(UiEvent::Key(Key::Tab)),
            PadButton::LeftBumper => out.push(UiEvent::Key(Key::PrevPage)),
            PadButton::RightBumper => out.push(UiEvent::Key(Key::NextPage)),
            _ => {}
        }
    }
    out
}

/// 按当前界面状态决定本帧手柄输入的唯一去向，保证改键监听与界面输入绝不穿透到游戏。
pub fn route_pad_frame(
    frame: &PadFrame,
    stick: &mut StickNav,
    dt: f32,
    listening_pad: bool,
    ui_open: bool,
) -> PadRoute {
    if listening_pad {
        stick.reset();
        return match frame.pressed.first().copied() {
            Some(button) => PadRoute::Bind(button),
            None => PadRoute::Ui(Vec::new()),
        };
    }
    if ui_open {
        return PadRoute::Ui(pad_ui_events(frame, stick, dt));
    }
    stick.reset();
    PadRoute::Gameplay
}

/// 在任意矩形集合（含不规则多区域背包布局）中按方向选择最近邻焦点下标。
///
/// 若当前没有焦点则选择 `fallback`（越界时回落到 `0`）；若严格方向内无目标则保持当前下标。
pub fn move_rect_focus(
    rects: &[Rect],
    current: Option<usize>,
    dir: NavDir,
    fallback: usize,
) -> Option<usize> {
    if rects.is_empty() {
        return None;
    }
    let Some(cur) = current.filter(|&i| i < rects.len()) else {
        return Some(fallback.min(rects.len() - 1));
    };
    let origin = rects[cur];
    let (ox, oy) = (origin.x + origin.w * 0.5, origin.y + origin.h * 0.5);
    let mut best: Option<(usize, f32)> = None;
    for (i, r) in rects.iter().enumerate() {
        if i == cur {
            continue;
        }
        let (dx, dy) = (r.x + r.w * 0.5 - ox, r.y + r.h * 0.5 - oy);
        let (primary, cross) = match dir {
            NavDir::Up if dy < -2.0 => (-dy, dx.abs()),
            NavDir::Down if dy > 2.0 => (dy, dx.abs()),
            NavDir::Left if dx < -2.0 => (-dx, dy.abs()),
            NavDir::Right if dx > 2.0 => (dx, dy.abs()),
            _ => continue,
        };
        let score = primary + cross * 2.5;
        if best.is_none_or(|(_, s)| score < s) {
            best = Some((i, score));
        }
    }
    Some(best.map_or(cur, |(i, _)| i))
}
