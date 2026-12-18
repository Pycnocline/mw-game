//! 自定义按键：把玩家按下的物理键翻译成各功能原本认的键，其余代码不必关心改键。

use mw_ui::{Action, KeyBinds};
use winit::keyboard::KeyCode;

/// 动作原本认的键。
fn canonical(a: Action) -> KeyCode {
    match a {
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
    }
}

const ALL: [Action; 16] = [
    Action::Forward,
    Action::Back,
    Action::Left,
    Action::Right,
    Action::Jump,
    Action::Sneak,
    Action::Sprint,
    Action::Inventory,
    Action::Recipes,
    Action::SwapHands,
    Action::Drop,
    Action::ToggleMode,
    Action::HideHud,
    Action::DebugInfo,
    Action::ProbePanel,
    Action::LookPanel,
];

/// 物理键翻成功能认的键。键绑给了某个动作，就当成那个动作的原键；
/// 键原本属于某个动作、现在被改走了，就当没按（`None`）；其余键原样放行。
pub fn translate(binds: &KeyBinds, key: KeyCode) -> Option<KeyCode> {
    let name = format!("{key:?}");
    if let Some(a) = binds.action_of(&name) {
        return Some(canonical(a));
    }
    if ALL.iter().any(|a| canonical(*a) == key) {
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
}
