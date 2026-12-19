//! 真实手柄后端：用 `gilrs` 轮询第一个已连接的手柄，换算成设备无关的 [`PadState`]。
//!
//! 只在 `gamepad` 特性开启时编译。换算是纯函数 [`read_state`]，用假的读数就能测，
//! 不需要真实设备；热插拔由 `gilrs` 的事件队列处理，拔掉后下一帧报告断开。
#![forbid(unsafe_code)]

use super::PadBackend;
use gilrs::{Axis, Button, Event, Gilrs};
use mw_ui::keybinds::gamepad::PadButton;
use mw_ui::keybinds::pad_adapter::PadState;

/// 手柄按键到通用按键的对应。扳机另走模拟量，不在这里。
const BUTTONS: [(Button, PadButton); 14] = [
    (Button::South, PadButton::South),
    (Button::East, PadButton::East),
    (Button::West, PadButton::West),
    (Button::North, PadButton::North),
    (Button::LeftTrigger, PadButton::LeftBumper),
    (Button::RightTrigger, PadButton::RightBumper),
    (Button::LeftThumb, PadButton::LeftStick),
    (Button::RightThumb, PadButton::RightStick),
    (Button::DPadUp, PadButton::DpadUp),
    (Button::DPadDown, PadButton::DpadDown),
    (Button::DPadLeft, PadButton::DpadLeft),
    (Button::DPadRight, PadButton::DpadRight),
    (Button::Select, PadButton::Select),
    (Button::Start, PadButton::Start),
];

/// 一个手柄在某一刻的原始读数来源，真实设备和测试各自实现。
pub trait PadReading {
    /// 数字键是否按下。
    fn pressed(&self, button: Button) -> bool;
    /// 轴值，`-1.0..=1.0`。
    fn axis(&self, axis: Axis) -> f32;
    /// 扳机的模拟量，`0.0..=1.0`（没有模拟扳机的手柄用数字键代替）。
    fn trigger(&self, button: Button) -> f32;
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

/// 把一个手柄的读数换算成 [`PadState`]。上推为正：右摇杆 Y 取反成“向下为正”。
pub fn read_state(r: &dyn PadReading) -> PadState {
    let mut s = PadState {
        connected: true,
        ..PadState::default()
    };
    for (from, to) in BUTTONS {
        s.set_button(to, r.pressed(from));
    }
    s.left_stick = (
        finite(r.axis(Axis::LeftStickX)),
        finite(r.axis(Axis::LeftStickY)),
    );
    s.right_stick = (
        finite(r.axis(Axis::RightStickX)),
        -finite(r.axis(Axis::RightStickY)),
    );
    s.left_trigger = finite(r.trigger(Button::LeftTrigger2)).clamp(0.0, 1.0);
    s.right_trigger = finite(r.trigger(Button::RightTrigger2)).clamp(0.0, 1.0);
    s
}

struct Live<'a>(gilrs::Gamepad<'a>);

impl PadReading for Live<'_> {
    fn pressed(&self, button: Button) -> bool {
        self.0.is_pressed(button)
    }
    fn axis(&self, axis: Axis) -> f32 {
        self.0.value(axis)
    }
    fn trigger(&self, button: Button) -> f32 {
        self.0.button_data(button).map_or_else(
            || f32::from(u8::from(self.0.is_pressed(button))),
            |d| d.value(),
        )
    }
}

/// `gilrs` 手柄后端。系统没有手柄子系统时 [`GilrsBackend::open`] 返回 `None`。
pub struct GilrsBackend {
    gilrs: Gilrs,
}

impl GilrsBackend {
    /// 打开手柄子系统；失败（例如沙箱里没有输入设备权限）时返回 `None`，调用方回退空后端。
    pub fn open() -> Option<Self> {
        Gilrs::new().ok().map(|gilrs| Self { gilrs })
    }
}

impl PadBackend for GilrsBackend {
    fn poll(&mut self) -> PadState {
        // 排空事件队列，gilrs 靠它更新按键与轴的缓存并处理热插拔。
        while let Some(Event { .. }) = self.gilrs.next_event() {}
        self.gilrs
            .gamepads()
            .find(|(_, g)| g.is_connected())
            .map_or_else(PadState::default, |(_, g)| read_state(&Live(g)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        down: Vec<Button>,
        axes: Vec<(Axis, f32)>,
        triggers: Vec<(Button, f32)>,
    }

    impl PadReading for Fake {
        fn pressed(&self, b: Button) -> bool {
            self.down.contains(&b)
        }
        fn axis(&self, a: Axis) -> f32 {
            self.axes.iter().find(|x| x.0 == a).map_or(0.0, |x| x.1)
        }
        fn trigger(&self, b: Button) -> f32 {
            self.triggers.iter().find(|x| x.0 == b).map_or(0.0, |x| x.1)
        }
    }

    #[test]
    fn buttons_map_one_to_one() {
        let f = Fake {
            down: vec![
                Button::South,
                Button::LeftTrigger,
                Button::DPadUp,
                Button::Start,
            ],
            ..Fake::default()
        };
        let s = read_state(&f);
        assert!(s.connected);
        assert!(s.pressed(PadButton::South));
        assert!(s.pressed(PadButton::LeftBumper));
        assert!(s.pressed(PadButton::DpadUp));
        assert!(s.pressed(PadButton::Start));
        assert!(!s.pressed(PadButton::East));
        assert!(!s.pressed(PadButton::RightBumper));
    }

    #[test]
    fn mapping_covers_every_pad_button_except_triggers() {
        let mapped: Vec<_> = BUTTONS.iter().map(|b| b.1).collect();
        for b in mw_ui::keybinds::pad_adapter::ALL_BUTTONS {
            let trigger = matches!(b, PadButton::LeftTrigger | PadButton::RightTrigger);
            assert_eq!(mapped.contains(&b), !trigger, "{b:?}");
        }
    }

    #[test]
    fn right_stick_y_flips_so_down_is_positive_and_values_are_sanitised() {
        let f = Fake {
            axes: vec![
                (Axis::LeftStickX, 0.5),
                (Axis::LeftStickY, f32::NAN),
                (Axis::RightStickX, 3.0),
                (Axis::RightStickY, 0.25),
            ],
            triggers: vec![(Button::LeftTrigger2, 0.7), (Button::RightTrigger2, -1.0)],
            ..Fake::default()
        };
        let s = read_state(&f);
        assert_eq!(s.left_stick, (0.5, 0.0));
        assert_eq!(s.right_stick, (1.0, -0.25));
        assert_eq!(s.left_trigger, 0.7);
        assert_eq!(s.right_trigger, 0.0);
    }
}
