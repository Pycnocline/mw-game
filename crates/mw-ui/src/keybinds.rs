//! 按键绑定：每个动作绑一个物理键，改键、冲突互换、恢复默认都在这里。
//!
//! 键用物理键名保存（`KeyW`、`ShiftLeft` 这类），与窗口库无关，旧设置文件缺字段时取默认。

use serde::{Deserialize, Serialize};

pub mod accessibility;
pub mod gamepad;
pub mod pad_adapter;

/// 可以改键的动作。数字键 1 至 9 选快捷栏，聊天、地图、调试键不在此列。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Sneak,
    Sprint,
    Inventory,
    Recipes,
    SwapHands,
    Drop,
    ToggleMode,
    /// F1：隐藏或显示全部 HUD。
    HideHud,
    /// F3：调试信息。
    DebugInfo,
    /// F6：开发者探针面板。
    ProbePanel,
    /// F7：准星信息面板。
    LookPanel,
    /// 快捷栏第 n 格，0 至 8。
    Slot(u8),
    /// 打开聊天。
    Chat,
    /// 打开聊天并输入 `/`。
    Command,
    /// 打开全屏地图。
    Map,
    /// 攻击 / 挖掘，默认鼠标左键。
    Attack,
    /// 使用 / 放置，默认鼠标右键。
    Use,
    /// 截图，默认 F2。
    Screenshot,
    /// 选取准星对着的方块或物品，默认鼠标中键。
    PickBlock,
}

/// 设置页里的分组 i18n 键名，每组一页。
pub const GROUPS: [&str; 5] = [
    "key.group.move",
    "key.group.ui",
    "key.group.fn",
    "key.group.hotbar",
    "key.group.mouse",
];

/// 返回分组下标对应的本地化名称。
pub fn group_label(i: usize) -> String {
    GROUPS
        .get(i)
        .map_or_else(String::new, |k| crate::i18n::tr(k))
}

/// 动作、界面名称的 i18n 键和默认键。
pub const ACTIONS: [(Action, &str, &str); 32] = [
    (Action::Forward, "key.action.forward", "KeyW"),
    (Action::Back, "key.action.back", "KeyS"),
    (Action::Left, "key.action.left", "KeyA"),
    (Action::Right, "key.action.right", "KeyD"),
    (Action::Jump, "key.action.jump", "Space"),
    (Action::Sneak, "key.action.sneak", "ShiftLeft"),
    (Action::Sprint, "key.action.sprint", "ControlLeft"),
    (Action::Inventory, "key.action.inventory", "KeyE"),
    (Action::Recipes, "key.action.recipes", "KeyU"),
    (Action::SwapHands, "key.action.swap_hands", "KeyF"),
    (Action::Drop, "key.action.drop", "KeyQ"),
    (Action::ToggleMode, "key.action.toggle_mode", "KeyC"),
    (Action::HideHud, "key.action.hide_hud", "F1"),
    (Action::DebugInfo, "key.action.debug_info", "F3"),
    (Action::ProbePanel, "key.action.probe_panel", "F6"),
    (Action::LookPanel, "key.action.look_panel", "F7"),
    (Action::Slot(0), "key.action.slot_1", "Digit1"),
    (Action::Slot(1), "key.action.slot_2", "Digit2"),
    (Action::Slot(2), "key.action.slot_3", "Digit3"),
    (Action::Slot(3), "key.action.slot_4", "Digit4"),
    (Action::Slot(4), "key.action.slot_5", "Digit5"),
    (Action::Slot(5), "key.action.slot_6", "Digit6"),
    (Action::Slot(6), "key.action.slot_7", "Digit7"),
    (Action::Slot(7), "key.action.slot_8", "Digit8"),
    (Action::Slot(8), "key.action.slot_9", "Digit9"),
    (Action::Chat, "key.action.chat", "KeyT"),
    (Action::Command, "key.action.command", "Slash"),
    (Action::Map, "key.action.map", "KeyM"),
    (Action::Attack, "key.action.attack", "MouseLeft"),
    (Action::Use, "key.action.use", "MouseRight"),
    (Action::Screenshot, "key.action.screenshot", "F2"),
    (Action::PickBlock, "key.action.pick_block", "MouseMiddle"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBinds {
    /// 与 `ACTIONS` 一一对应的键名。
    keys: Vec<String>,
}

impl Default for KeyBinds {
    fn default() -> Self {
        Self {
            keys: ACTIONS.iter().map(|a| a.2.to_string()).collect(),
        }
    }
}

fn index(a: Action) -> usize {
    ACTIONS.iter().position(|x| x.0 == a).unwrap_or(0)
}

impl KeyBinds {
    /// 动作当前绑定的键名。文件被改坏、长度不对时回落到默认。
    pub fn key(&self, a: Action) -> &str {
        let i = index(a);
        match self.keys.get(i) {
            Some(k) if !k.is_empty() => k,
            _ => ACTIONS[i].2,
        }
    }

    /// 键名对应的动作；没绑定返回 `None`。
    pub fn action_of(&self, key: &str) -> Option<Action> {
        ACTIONS.iter().map(|a| a.0).find(|a| self.key(*a) == key)
    }

    /// 把键绑给动作。键已被别的动作占用时两者互换，返回被换走的动作。
    pub fn rebind(&mut self, a: Action, key: &str) -> Option<Action> {
        // 旧文件只存了前面的动作：补齐成默认再改。
        let have = self.keys.len();
        self.keys
            .extend(ACTIONS[have..].iter().map(|a| a.2.to_string()));
        let old = self.key(a).to_string();
        let other = self.action_of(key).filter(|o| *o != a);
        if let Some(o) = other {
            self.keys[index(o)] = old;
        }
        self.keys[index(a)] = key.to_string();
        other
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl Action {
    /// 设置页里属于哪一组，对应 `GROUPS` 的下标。
    pub fn group(self) -> usize {
        match self {
            Action::Forward
            | Action::Back
            | Action::Left
            | Action::Right
            | Action::Jump
            | Action::Sneak
            | Action::Sprint => 0,
            Action::HideHud
            | Action::DebugInfo
            | Action::ProbePanel
            | Action::LookPanel
            | Action::Screenshot => 2,
            Action::Slot(_) => 3,
            Action::Attack | Action::Use | Action::PickBlock => 4,
            _ => 1,
        }
    }

    /// 功能键一类的动作：界面上单独成组，窗口层把它们转回固定的功能键处理。
    pub fn is_function(self) -> bool {
        matches!(
            self,
            Action::HideHud
                | Action::DebugInfo
                | Action::ProbePanel
                | Action::LookPanel
                | Action::Screenshot
        )
    }

    /// 动作的默认键名。
    pub fn default_key(self) -> &'static str {
        ACTIONS[index(self)].2
    }
}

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
