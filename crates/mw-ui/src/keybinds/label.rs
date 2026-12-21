//! 键名与按键提示的本地化显示。

use super::{gamepad, pad_adapter, Action, KeyBinds};

/// 功能键一行提示，给暂停菜单用：`F1 HUD · F3 调试 · F6 探针 · F7 信息`。
pub fn function_hint(keys: &KeyBinds) -> String {
    let short = |a: Action| {
        crate::i18n::tr(match a {
            Action::HideHud => "key.hint.hud",
            Action::DebugInfo => "key.hint.debug",
            Action::ProbePanel => "key.hint.probe",
            _ => "key.hint.info",
        })
    };
    [
        Action::HideHud,
        Action::DebugInfo,
        Action::ProbePanel,
        Action::LookPanel,
    ]
    .iter()
    .map(|a| format!("{} {}", key_label(keys.key(*a)), short(*a)))
    .collect::<Vec<_>>()
    .join(" · ")
}

/// 按当前输入提示模式生成 HUD 底部简短操作提示。
pub fn hud_hint(
    mode: pad_adapter::InputPromptMode,
    keys: &KeyBinds,
    pad: &gamepad::PadBinds,
) -> String {
    let inv = mode.action_label(Action::Inventory, keys, pad);
    let drop = mode.action_label(Action::Drop, keys, pad);
    let jump = mode.action_label(Action::Jump, keys, pad);
    let menu = match mode {
        pad_adapter::InputPromptMode::KeyboardMouse => "Esc".to_string(),
        pad_adapter::InputPromptMode::Gamepad => gamepad::PadButton::Start.label(),
    };
    [
        (inv, "key.hint.inv"),
        (drop, "key.hint.drop"),
        (jump, "key.hint.jump"),
        (menu, "key.hint.menu"),
    ]
    .into_iter()
    .map(|(btn, label)| format!("{btn} {}", crate::i18n::tr(label)))
    .collect::<Vec<_>>()
    .join(" · ")
}

/// 键名的中文显示：`KeyE` 显示为 E，`ShiftLeft` 显示为左 Shift。
pub fn key_label(name: &str) -> String {
    let (ctrl, alt, shift, main) = mw_keymap::split_chord(name);
    if main.is_empty() {
        return crate::i18n::tr("key.name.unbound");
    }
    if ctrl || alt || shift {
        let mut out = String::new();
        for (on, m) in [(ctrl, "Ctrl+"), (alt, "Alt+"), (shift, "Shift+")] {
            if on {
                out.push_str(m);
            }
        }
        return out + &key_label(main);
    }
    if let Some(c) = name.strip_prefix("Key").filter(|c| c.len() == 1) {
        return c.to_string();
    }
    if let Some(d) = name.strip_prefix("Digit") {
        return d.to_string();
    }
    if let Some(m) = name.strip_prefix("Mouse") {
        return match m {
            "Left" => crate::i18n::tr("key.mouse.left"),
            "Right" => crate::i18n::tr("key.mouse.right"),
            "Middle" => crate::i18n::tr("key.mouse.middle"),
            "Back" => crate::i18n::tr("key.mouse.back"),
            "Forward" => crate::i18n::tr("key.mouse.forward"),
            n => crate::i18n::tr_args("key.mouse.other", &[("id", n)]),
        };
    }
    match name {
        "Slash" => "/".into(),
        "Space" => crate::i18n::tr("key.name.space"),
        "ShiftLeft" => crate::i18n::tr("key.name.shift_left"),
        "ShiftRight" => crate::i18n::tr("key.name.shift_right"),
        "ControlLeft" => crate::i18n::tr("key.name.ctrl_left"),
        "ControlRight" => crate::i18n::tr("key.name.ctrl_right"),
        "AltLeft" => crate::i18n::tr("key.name.alt_left"),
        "AltRight" => crate::i18n::tr("key.name.alt_right"),
        "Tab" => "Tab".into(),
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        other => other.to_string(),
    }
}
