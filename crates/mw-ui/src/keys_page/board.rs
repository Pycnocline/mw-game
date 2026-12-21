//! 键盘图：每个键的位置、键名和颜色状态。横向以一个字母键宽为单位。

use mw_keymap::split_chord;

use super::KeysPage;
use crate::draw::Rect;
use crate::settings::Settings;

pub(super) const ROWS: usize = 6;
pub(super) const UNITS_W: f32 = 20.0;

/// 一个键：起始列、行、宽、物理键名、键帽文字。
pub(super) type Cap = (f32, usize, f32, &'static str, &'static str);

/// 从行首依次排开的键：`(宽, 键名, 键帽)`，键名为空表示空位。
type Run = &'static [(f32, &'static str, &'static str)];

#[rustfmt::skip]
const MAIN: [Run; ROWS] = [
    &[
        (1.0, "Escape", "Esc"), (0.5, "", ""), (1.0, "F1", "F1"), (1.0, "F2", "F2"),
        (1.0, "F3", "F3"), (1.0, "F4", "F4"), (0.25, "", ""), (1.0, "F5", "F5"),
        (1.0, "F6", "F6"), (1.0, "F7", "F7"), (1.0, "F8", "F8"), (0.25, "", ""),
        (1.0, "F9", "F9"), (1.0, "F10", "F10"), (1.0, "F11", "F11"), (1.0, "F12", "F12"),
    ],
    &[
        (1.0, "Backquote", "`"), (1.0, "Digit1", "1"), (1.0, "Digit2", "2"), (1.0, "Digit3", "3"),
        (1.0, "Digit4", "4"), (1.0, "Digit5", "5"), (1.0, "Digit6", "6"), (1.0, "Digit7", "7"),
        (1.0, "Digit8", "8"), (1.0, "Digit9", "9"), (1.0, "Digit0", "0"), (1.0, "Minus", "-"),
        (1.0, "Equal", "="), (2.0, "Backspace", "←"),
    ],
    &[
        (1.5, "Tab", "Tab"), (1.0, "KeyQ", "Q"), (1.0, "KeyW", "W"), (1.0, "KeyE", "E"),
        (1.0, "KeyR", "R"), (1.0, "KeyT", "T"), (1.0, "KeyY", "Y"), (1.0, "KeyU", "U"),
        (1.0, "KeyI", "I"), (1.0, "KeyO", "O"), (1.0, "KeyP", "P"), (1.0, "BracketLeft", "["),
        (1.0, "BracketRight", "]"), (1.5, "Backslash", "\\"),
    ],
    &[
        (1.75, "CapsLock", "Caps"), (1.0, "KeyA", "A"), (1.0, "KeyS", "S"), (1.0, "KeyD", "D"),
        (1.0, "KeyF", "F"), (1.0, "KeyG", "G"), (1.0, "KeyH", "H"), (1.0, "KeyJ", "J"),
        (1.0, "KeyK", "K"), (1.0, "KeyL", "L"), (1.0, "Semicolon", ";"), (1.0, "Quote", "'"),
        (2.25, "Enter", "Enter"),
    ],
    &[
        (2.25, "ShiftLeft", "Shift"), (1.0, "KeyZ", "Z"), (1.0, "KeyX", "X"), (1.0, "KeyC", "C"),
        (1.0, "KeyV", "V"), (1.0, "KeyB", "B"), (1.0, "KeyN", "N"), (1.0, "KeyM", "M"),
        (1.0, "Comma", ","), (1.0, "Period", "."), (1.0, "Slash", "/"), (2.75, "ShiftRight", "Shift"),
    ],
    &[
        (1.5, "ControlLeft", "Ctrl"), (1.25, "", ""), (1.5, "AltLeft", "Alt"), (6.5, "Space", "Space"),
        (1.5, "AltRight", "Alt"), (1.25, "", ""), (1.5, "ControlRight", "Ctrl"),
    ],
];

/// 主键区右侧：方向键和鼠标键。
const SIDE: [Cap; 9] = [
    (16.4, 4, 1.0, "ArrowUp", "↑"),
    (15.4, 5, 1.0, "ArrowLeft", "←"),
    (16.4, 5, 1.0, "ArrowDown", "↓"),
    (17.4, 5, 1.0, "ArrowRight", "→"),
    (16.0, 1, 1.3, "MouseLeft", "M1"),
    (17.3, 1, 1.3, "MouseMiddle", "M3"),
    (18.6, 1, 1.3, "MouseRight", "M2"),
    (16.0, 2, 1.3, "MouseBack", "M4"),
    (17.3, 2, 1.3, "MouseForward", "M5"),
];

pub(super) fn caps() -> impl Iterator<Item = Cap> {
    MAIN.iter()
        .enumerate()
        .flat_map(|(row, run)| {
            run.iter().scan(0.0, move |x, &(w, code, cap)| {
                let at = *x;
                *x += w;
                Some((at, row, w, code, cap))
            })
        })
        .filter(|c| !c.3.is_empty())
        .chain(SIDE)
}

pub(super) fn cap_rect(area: Rect, unit: f32, c: Cap) -> Rect {
    let key_h = area.h / ROWS as f32;
    Rect::new(
        area.x + c.0 * unit,
        area.y + c.1 as f32 * key_h,
        c.2 * unit - 2.0,
        key_h - 2.0,
    )
}

/// 键的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Free,
    Used,
    Conflict,
    /// 不能改的键。
    Fixed,
}

impl KeysPage {
    /// 绑在这个物理键上的动作（含组合键）以及它的状态。
    pub(super) fn key_state(&self, s: &Settings, code: &str) -> (State, Vec<String>) {
        let map = s.keys.keymap();
        if code == "Escape" {
            return (State::Fixed, vec![crate::i18n::tr("key.page.fixed_escape")]);
        }
        let mut state = State::Free;
        let mut names = Vec::new();
        for a in self.shown(s) {
            let chord = map.binding(&a.id);
            if split_chord(chord).3 != code {
                continue;
            }
            if !map.conflicts(&a.id).is_empty() {
                state = State::Conflict;
            } else if state == State::Free {
                state = State::Used;
            }
            let name = crate::i18n::tr(&a.name);
            names.push(format!("{}  {name}", crate::keybinds::key_label(chord)));
        }
        (state, names)
    }
}
