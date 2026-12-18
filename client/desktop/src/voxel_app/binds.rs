//! 自定义按键：把玩家按下的物理键翻译成各功能原本认的键，其余代码不必关心改键。

use mw_ui::keybinds::ACTIONS;
use mw_ui::{Action, KeyBinds};
use winit::keyboard::KeyCode;

/// 动作原本认的键。攻击和使用没有键盘原键，由鼠标路径处理。
fn canonical(a: Action) -> Option<KeyCode> {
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
        Action::Attack | Action::Use | Action::PickBlock => return None,
    })
}

/// 键名对应的攻击或使用动作；其余动作返回 `None`。
pub fn pointer_action(binds: &KeyBinds, name: &str) -> Option<Action> {
    binds
        .action_of(name)
        .filter(|a| matches!(a, Action::Attack | Action::Use | Action::PickBlock))
}

/// 绑在键名（多半是鼠标键）上的键盘类动作，翻成它原本认的键。
pub fn mapped_key(binds: &KeyBinds, name: &str) -> Option<KeyCode> {
    binds.action_of(name).and_then(canonical)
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

/// 物理键翻成功能认的键。键绑给了某个动作，就当成那个动作的原键；
/// 键原本属于某个动作、现在被改走了，就当没按（`None`）；其余键原样放行。
pub fn translate(binds: &KeyBinds, key: KeyCode) -> Option<KeyCode> {
    let name = format!("{key:?}");
    if let Some(a) = binds.action_of(&name) {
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

    #[test]
    fn rebound_keys_act_as_the_original_and_vacated_keys_do_nothing() {
        let mut b = KeyBinds::default();
        assert_eq!(translate(&b, KeyCode::KeyW), Some(KeyCode::KeyW));
        b.rebind(Action::Forward, "ArrowUp");
        b.rebind(Action::ProbePanel, "F9");
        assert_eq!(translate(&b, KeyCode::ArrowUp), Some(KeyCode::KeyW));
        assert_eq!(translate(&b, KeyCode::F9), Some(KeyCode::F6));
        // 原键空出来：W 和 F6 不再触发。
        assert_eq!(translate(&b, KeyCode::KeyW), None);
        assert_eq!(translate(&b, KeyCode::F6), None);
        // 与动作无关的键原样放行。
        assert_eq!(translate(&b, KeyCode::KeyT), Some(KeyCode::KeyT));
        assert_eq!(translate(&b, KeyCode::Digit3), Some(KeyCode::Digit3));
    }

    #[test]
    fn hotbar_chat_map_and_mouse_buttons_follow_their_bindings() {
        let mut b = KeyBinds::default();
        b.rebind(Action::Slot(0), "KeyZ");
        b.rebind(Action::Map, "KeyN");
        b.rebind(Action::Chat, "Enter");
        assert_eq!(translate(&b, KeyCode::KeyZ), Some(KeyCode::Digit1));
        assert_eq!(translate(&b, KeyCode::Digit1), None);
        assert_eq!(translate(&b, KeyCode::KeyN), Some(KeyCode::KeyM));
        assert_eq!(translate(&b, KeyCode::KeyM), None);
        // 默认的鼠标键认作攻击与使用，改到键盘键后键盘键也认。
        assert_eq!(pointer_action(&b, "MouseLeft"), Some(Action::Attack));
        assert_eq!(pointer_action(&b, "MouseMiddle"), Some(Action::PickBlock));
        b.rebind(Action::Attack, "KeyX");
        assert_eq!(pointer_action(&b, "KeyX"), Some(Action::Attack));
        assert_eq!(translate(&b, KeyCode::KeyX), None);
        // 截图默认 F2，可改键。
        b.rebind(Action::Screenshot, "F10");
        assert_eq!(translate(&b, KeyCode::F10), Some(KeyCode::F2));
        assert_eq!(translate(&b, KeyCode::F2), None);
        // 鼠标键绑给走路时，翻成走路的原键。
        b.rebind(Action::Forward, "MouseMiddle");
        assert_eq!(mapped_key(&b, "MouseMiddle"), Some(KeyCode::KeyW));
        assert_eq!(mouse_name(winit::event::MouseButton::Other(7)), "Mouse7");
    }
}
