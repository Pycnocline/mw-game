//! 按键绑定：每个动作绑一个物理键，改键、冲突互换、恢复默认都在这里。
//!
//! 键用物理键名保存（`KeyW`、`ShiftLeft` 这类），与窗口库无关，旧设置文件缺字段时取默认。

use serde::{Deserialize, Serialize};

pub mod accessibility;
pub mod gamepad;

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

/// 设置页里的分组，每组一页。
pub const GROUPS: [&str; 5] = ["移动", "界面", "功能键", "快捷栏", "鼠标"];

/// 动作、界面上显示的名称和默认键。
pub const ACTIONS: [(Action, &str, &str); 32] = [
    (Action::Forward, "前进", "KeyW"),
    (Action::Back, "后退", "KeyS"),
    (Action::Left, "向左", "KeyA"),
    (Action::Right, "向右", "KeyD"),
    (Action::Jump, "跳跃 / 飞行上升", "Space"),
    (Action::Sneak, "潜行 / 飞行下降", "ShiftLeft"),
    (Action::Sprint, "疾跑", "ControlLeft"),
    (Action::Inventory, "背包", "KeyE"),
    (Action::Recipes, "配方查询", "KeyU"),
    (Action::SwapHands, "交换主副手", "KeyF"),
    (Action::Drop, "丢出物品（加 Ctrl 整组）", "KeyQ"),
    (Action::ToggleMode, "切换生存 / 创造", "KeyC"),
    (Action::HideHud, "隐藏 / 显示 HUD", "F1"),
    (Action::DebugInfo, "调试信息", "F3"),
    (Action::ProbePanel, "探针面板", "F6"),
    (Action::LookPanel, "准星信息面板", "F7"),
    (Action::Slot(0), "快捷栏 1", "Digit1"),
    (Action::Slot(1), "快捷栏 2", "Digit2"),
    (Action::Slot(2), "快捷栏 3", "Digit3"),
    (Action::Slot(3), "快捷栏 4", "Digit4"),
    (Action::Slot(4), "快捷栏 5", "Digit5"),
    (Action::Slot(5), "快捷栏 6", "Digit6"),
    (Action::Slot(6), "快捷栏 7", "Digit7"),
    (Action::Slot(7), "快捷栏 8", "Digit8"),
    (Action::Slot(8), "快捷栏 9", "Digit9"),
    (Action::Chat, "聊天", "KeyT"),
    (Action::Command, "命令", "Slash"),
    (Action::Map, "全屏地图", "KeyM"),
    (Action::Attack, "攻击 / 挖掘", "MouseLeft"),
    (Action::Use, "使用 / 放置", "MouseRight"),
    (Action::Screenshot, "截图", "F2"),
    (Action::PickBlock, "选取方块 / 物品", "MouseMiddle"),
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
    let short = |a: Action| match a {
        Action::HideHud => "HUD",
        Action::DebugInfo => "调试",
        Action::ProbePanel => "探针",
        _ => "信息",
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
            "Left" => "鼠标左键".into(),
            "Right" => "鼠标右键".into(),
            "Middle" => "鼠标中键".into(),
            "Back" => "鼠标侧键后".into(),
            "Forward" => "鼠标侧键前".into(),
            n => format!("鼠标键{n}"),
        };
    }
    match name {
        "Slash" => "/".into(),
        "Space" => "空格".into(),
        "ShiftLeft" => "左Shift".into(),
        "ShiftRight" => "右Shift".into(),
        "ControlLeft" => "左Ctrl".into(),
        "ControlRight" => "右Ctrl".into(),
        "AltLeft" => "左Alt".into(),
        "AltRight" => "右Alt".into(),
        "Tab" => "Tab".into(),
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        other => other.to_string(),
    }
}
