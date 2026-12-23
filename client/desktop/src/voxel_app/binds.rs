//! 自定义按键：把玩家按下的物理键翻译成各功能原本认的键，其余代码不必关心改键。

use mw_ui::keybinds::ACTIONS;
use mw_ui::{Action, KeyBinds};
use winit::keyboard::KeyCode;

mod state;
pub use state::InputState;

/// 动作原本认的键。攻击和使用没有键盘原键，由鼠标路径处理。
pub(crate) fn canonical(a: Action) -> Option<KeyCode> {
    const DIGITS: [KeyCode; 9] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    Some(match a {
        Action::Forward => KeyCode::KeyW,
        Action::Back => KeyCode::KeyS,
        Action::Left => KeyCode::KeyA,
        Action::Right => KeyCode::KeyD,
        Action::Jump => KeyCode::Space,
        Action::Sneak => KeyCode::ShiftLeft,
        Action::Sprint => KeyCode::ControlLeft,
        Action::Inventory => KeyCode::KeyE,
        Action::Recipes => KeyCode::KeyU,
        Action::SwapHands => KeyCode::KeyF,
        Action::Drop => KeyCode::KeyQ,
        Action::ToggleMode => KeyCode::KeyC,
        Action::HideHud => KeyCode::F1,
        Action::DebugInfo => KeyCode::F3,
        Action::ProbePanel => KeyCode::F6,
        Action::LookPanel => KeyCode::F7,
        Action::Screenshot => KeyCode::F2,
        Action::Slot(n) => *DIGITS.get(n as usize)?,
        Action::Chat => KeyCode::KeyT,
        Action::Command => KeyCode::Slash,
        Action::Map => KeyCode::KeyM,
        Action::Fullscreen => KeyCode::F11,
        Action::CameraView => KeyCode::F5,
        Action::PlayerList => KeyCode::Tab,
        Action::Interact => KeyCode::KeyR,
        Action::Wheel => KeyCode::KeyV,
        Action::Palette => KeyCode::KeyP,
        Action::SelectCorner => KeyCode::KeyB,
        Action::BlueprintCopy => KeyCode::KeyG,
        Action::BlueprintPaste => KeyCode::KeyH,
        Action::ApplyRecipe => KeyCode::KeyJ,
        Action::Dash => KeyCode::KeyZ,
        Action::FlySpeed => KeyCode::KeyX,
        Action::Attack | Action::Use | Action::PickBlock => return None,
    })
}

/// 按当前场景认键：先认带修饰键的组合，没绑再认单键。
fn action_for(binds: &KeyBinds, chord: &str, window: bool) -> Option<Action> {
    let plain = mw_keymap::split_chord(chord).3;
    binds
        .action_in(chord, window)
        .or_else(|| binds.action_in(plain, window))
}

/// 键名对应的攻击或使用动作；其余动作返回 `None`。
pub fn pointer_action(binds: &KeyBinds, chord: &str, window: bool) -> Option<Action> {
    action_for(binds, chord, window)
        .filter(|a| matches!(a, Action::Attack | Action::Use | Action::PickBlock))
}

/// 绑在键名（多半是鼠标键）上的键盘类动作，翻成它原本认的键。
pub fn mapped_key(binds: &KeyBinds, chord: &str, window: bool) -> Option<KeyCode> {
    action_for(binds, chord, window).and_then(canonical)
}

/// 鼠标键的键名。
pub fn mouse_name(b: winit::event::MouseButton) -> String {
    use winit::event::MouseButton as M;
    match b {
        M::Left => "MouseLeft".into(),
        M::Right => "MouseRight".into(),
        M::Middle => "MouseMiddle".into(),
        M::Back => "MouseBack".into(),
        M::Forward => "MouseForward".into(),
        M::Other(n) => format!("Mouse{n}"),
    }
}

/// 物理键翻成功能认的键。`chord` 是带上按着的修饰键后的名字。键绑给了某个动作，
/// 就当成那个动作的原键；键原本属于某个动作、现在被改走了，就当没按（`None`）；其余键原样放行。
pub fn translate(binds: &KeyBinds, key: KeyCode, chord: &str, window: bool) -> Option<KeyCode> {
    if let Some(a) = action_for(binds, chord, window) {
        return canonical(a);
    }
    if ACTIONS.iter().any(|a| canonical(a.0) == Some(key)) {
        return None;
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(b: &KeyBinds, key: KeyCode) -> Option<KeyCode> {
        translate(b, key, &format!("{key:?}"), false)
    }

    #[test]
    fn rebound_keys_act_as_the_original_and_vacated_keys_do_nothing() {
        let mut b = KeyBinds::default();
        assert_eq!(go(&b, KeyCode::KeyW), Some(KeyCode::KeyW));
        b.rebind(Action::Forward, "ArrowUp");
        b.rebind(Action::ProbePanel, "F9");
        assert_eq!(go(&b, KeyCode::ArrowUp), Some(KeyCode::KeyW));
        assert_eq!(go(&b, KeyCode::F9), Some(KeyCode::F6));
        // 原键空出来：W 和 F6 不再触发。
        assert_eq!(go(&b, KeyCode::KeyW), None);
        assert_eq!(go(&b, KeyCode::F6), None);
        // 与动作无关的键原样放行。
        assert_eq!(go(&b, KeyCode::KeyT), Some(KeyCode::KeyT));
        assert_eq!(go(&b, KeyCode::Digit3), Some(KeyCode::Digit3));
    }

    #[test]
    fn hotbar_chat_map_and_mouse_buttons_follow_their_bindings() {
        let mut b = KeyBinds::default();
        b.rebind(Action::Slot(0), "KeyY");
        b.rebind(Action::Map, "KeyN");
        b.rebind(Action::Chat, "Enter");
        assert_eq!(go(&b, KeyCode::KeyY), Some(KeyCode::Digit1));
        assert_eq!(go(&b, KeyCode::Digit1), None);
        assert_eq!(go(&b, KeyCode::KeyN), Some(KeyCode::KeyM));
        assert_eq!(go(&b, KeyCode::KeyM), None);
        // 默认的鼠标键认作攻击与使用，改到键盘键后键盘键也认。
        assert_eq!(pointer_action(&b, "MouseLeft", false), Some(Action::Attack));
        assert_eq!(
            pointer_action(&b, "MouseMiddle", false),
            Some(Action::PickBlock)
        );
        b.rebind(Action::Attack, "KeyX");
        assert_eq!(pointer_action(&b, "KeyX", false), Some(Action::Attack));
        assert_eq!(go(&b, KeyCode::KeyX), None);
        // 截图默认 F2，可改键。
        b.rebind(Action::Screenshot, "F10");
        assert_eq!(go(&b, KeyCode::F10), Some(KeyCode::F2));
        assert_eq!(go(&b, KeyCode::F2), None);
        // 鼠标键绑给走路时，翻成走路的原键。
        b.rebind(Action::Forward, "MouseMiddle");
        assert_eq!(mapped_key(&b, "MouseMiddle", false), Some(KeyCode::KeyW));
        assert_eq!(mouse_name(winit::event::MouseButton::Other(7)), "Mouse7");
    }

    #[test]
    fn chords_win_over_plain_keys_only_when_bound() {
        let mut b = KeyBinds::default();
        let chord = |key, name| translate(&b, key, name, false);
        // 没绑的组合落回单键：潜行时照样能走、Ctrl+Q 照样是丢出。
        assert_eq!(chord(KeyCode::KeyQ, "Ctrl+KeyQ"), Some(KeyCode::KeyQ));
        b.rebind(Action::Map, "Ctrl+KeyQ");
        let chord = |key, name| translate(&b, key, name, false);
        assert_eq!(chord(KeyCode::KeyQ, "Ctrl+KeyQ"), Some(KeyCode::KeyM));
        assert_eq!(chord(KeyCode::KeyQ, "KeyQ"), Some(KeyCode::KeyQ));
        // 解绑后原键失效。
        b.keymap_mut().unbind(&Action::Drop.id());
        assert_eq!(translate(&b, KeyCode::KeyQ, "KeyQ", false), None);
    }
}
