//! 按键绑定：自带动作登记进 [`mw_keymap::Keymap`]，改键、解绑、冲突查询、恢复默认都在这里。
//!
//! 键用物理键名保存（`KeyW`、`Ctrl+KeyG` 这类），与窗口库无关；设置里只存改过的键。

use mw_keymap::{ActionDef, Keymap, Scene};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod accessibility;
pub mod gamepad;
mod label;
pub mod pad_adapter;
pub use label::{function_hint, hud_hint, key_label};

/// 底座自带、可以改键的动作。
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
    /// 全屏切换，默认 F11。
    Fullscreen,
    /// 切换视角，默认 F5。
    CameraView,
    /// 按住显示联机玩家列表，默认 Tab。
    PlayerList,
    /// 对准星指着的东西打开交互菜单，默认 R。
    Interact,
    /// 按住弹出轮盘，默认 V。
    Wheel,
    /// 动作搜索，默认 P。
    Palette,
    /// 框选记角（潜行时清除），默认 B。
    SelectCorner,
    /// 把选区记成蓝图，默认 G。
    BlueprintCopy,
    /// 按蓝图放置，默认 H。
    BlueprintPaste,
    /// 把复制的配方套给选区里的机器，默认 J。
    ApplyRecipe,
    /// 飞行时按住朝准星冲刺，默认 Z。
    Dash,
    /// 按住弹出飞行速度条，默认 X。
    FlySpeed,
}

/// 动作、界面名称的 i18n 键和默认键。
pub const ACTIONS: [(Action, &str, &str); 44] = [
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
    (Action::Fullscreen, "key.action.fullscreen", "F11"),
    (Action::CameraView, "key.action.camera_view", "F5"),
    (Action::PlayerList, "key.action.player_list", "Tab"),
    (Action::Interact, "key.action.interact", "KeyR"),
    (Action::Wheel, "key.action.wheel", "KeyV"),
    (Action::Palette, "key.action.palette", "KeyP"),
    (Action::SelectCorner, "key.action.select_corner", "KeyB"),
    (Action::BlueprintCopy, "key.action.blueprint_copy", "KeyG"),
    (Action::BlueprintPaste, "key.action.blueprint_paste", "KeyH"),
    (Action::ApplyRecipe, "key.action.apply_recipe", "KeyJ"),
    (Action::Dash, "key.action.dash", "KeyZ"),
    (Action::FlySpeed, "key.action.fly_speed", "KeyX"),
];

/// 当前键位。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
pub struct KeyBinds {
    map: Keymap,
}

/// 设置文件里的样子：只存玩家改过的键。
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    overrides: BTreeMap<String, String>,
}

impl From<Stored> for KeyBinds {
    fn from(s: Stored) -> Self {
        let mut out = Self::default();
        out.map.set_overrides(s.overrides);
        out
    }
}

impl From<KeyBinds> for Stored {
    fn from(k: KeyBinds) -> Self {
        Stored {
            overrides: k.map.overrides().clone(),
        }
    }
}

impl Default for KeyBinds {
    fn default() -> Self {
        let mut map = Keymap::default();
        for (action, name, key) in ACTIONS {
            let def = ActionDef {
                id: action.id(),
                name: name.to_string(),
                scene: action.scene(),
                suggested: key.to_string(),
            };
            // 自带动作的 id 由本表生成，不会重复。
            let _ = map.add_builtin(def);
        }
        Self { map }
    }
}

impl KeyBinds {
    /// 动作当前绑定的键名；解绑了返回空串。
    pub fn key(&self, a: Action) -> &str {
        self.map.binding(&a.id())
    }

    /// 键名对应的自带动作；走动层优先。
    pub fn action_of(&self, key: &str) -> Option<Action> {
        self.action_in(key, false)
    }

    /// 按当前场景找键名对应的自带动作：`window` 为真时窗口层优先于走动层。
    /// 当前层没有就看别的层，这样开着窗口时按住的走动键关窗后仍然有效。
    pub fn action_in(&self, key: &str, window: bool) -> Option<Action> {
        let (first, second) = if window {
            (Scene::Window, Scene::Play)
        } else {
            (Scene::Play, Scene::Window)
        };
        let def = self.map.lookup(key, &[first, Scene::Global, second])?;
        Action::from_id(&def.id)
    }

    /// 把键绑给动作。允许撞键，返回同层里被撞上的第一个自带动作。
    pub fn rebind(&mut self, a: Action, key: &str) -> Option<Action> {
        self.map.bind(&a.id(), key);
        self.map
            .conflicts(&a.id())
            .iter()
            .find_map(|d| Action::from_id(&d.id))
    }

    /// 动作登记表（含扩展动作）。
    pub fn keymap(&self) -> &Keymap {
        &self.map
    }

    /// 改键、登记扩展动作用。
    pub fn keymap_mut(&mut self) -> &mut Keymap {
        &mut self.map
    }

    pub fn reset(&mut self) {
        self.map.reset_all();
    }
}

fn index(a: Action) -> usize {
    ACTIONS.iter().position(|x| x.0 == a).unwrap_or(0)
}

impl Action {
    /// 登记表里的 id。
    pub fn id(self) -> String {
        let name = ACTIONS[index(self)].1;
        format!("mw:{}", name.trim_start_matches("key.action."))
    }

    /// 由 id 找回自带动作。
    pub fn from_id(id: &str) -> Option<Self> {
        ACTIONS.iter().map(|a| a.0).find(|a| a.id() == id)
    }

    /// 动作在哪个场景生效。
    pub fn scene(self) -> Scene {
        match self {
            Action::Inventory
            | Action::Recipes
            | Action::SwapHands
            | Action::Slot(_)
            | Action::Fullscreen => Scene::Global,
            _ => Scene::Play,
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
