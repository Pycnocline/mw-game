//! 手柄按键定义、摇杆径向死区、手柄改键表与界面网格焦点导航。
//!
//! 仅描述设备无关的通用布局与纯逻辑，不依赖窗口库或手柄后端。

use super::{Action, ACTIONS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 通用手柄按键标识，使用方位与功能命名，不绑定特定品牌。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PadButton {
    /// 南面键（下方主按键）。
    South,
    /// 东面键（右侧主按键）。
    East,
    /// 西面键（左侧主按键）。
    West,
    /// 北面键（上方主按键）。
    North,
    /// 左肩键。
    LeftBumper,
    /// 右肩键。
    RightBumper,
    /// 左扳机。
    LeftTrigger,
    /// 右扳机。
    RightTrigger,
    /// 左摇杆按下。
    LeftStick,
    /// 右摇杆按下。
    RightStick,
    /// 十字键上。
    DpadUp,
    /// 十字键下。
    DpadDown,
    /// 十字键左。
    DpadLeft,
    /// 十字键右。
    DpadRight,
    /// 选择键。
    Select,
    /// 开始键。
    Start,
}

impl PadButton {
    /// 按键的通用本地化显示名。
    pub fn label(self) -> String {
        let key = match self {
            PadButton::South => "key.pad.south",
            PadButton::East => "key.pad.east",
            PadButton::West => "key.pad.west",
            PadButton::North => "key.pad.north",
            PadButton::LeftBumper => "key.pad.left_bumper",
            PadButton::RightBumper => "key.pad.right_bumper",
            PadButton::LeftTrigger => "key.pad.left_trigger",
            PadButton::RightTrigger => "key.pad.right_trigger",
            PadButton::LeftStick => "key.pad.left_stick",
            PadButton::RightStick => "key.pad.right_stick",
            PadButton::DpadUp => "key.pad.dpad_up",
            PadButton::DpadDown => "key.pad.dpad_down",
            PadButton::DpadLeft => "key.pad.dpad_left",
            PadButton::DpadRight => "key.pad.dpad_right",
            PadButton::Select => "key.pad.select",
            PadButton::Start => "key.pad.start",
        };
        crate::i18n::tr(key)
    }
}

/// 对二维摇杆输入施加径向死区，并将 `[deadzone, 1.0]` 平滑重映射到 `[0.0, 1.0]`。
///
/// 非有限值（如 NaN、无穷大）会被视为 `0.0`，输入分量会限幅到 `[-1.0, 1.0]`，
/// 输出向量幅度不超过 `1.0`。
pub fn radial_deadzone(x: f32, y: f32, deadzone: f32) -> (f32, f32) {
    let axis = |v: f32| {
        if v.is_finite() {
            v.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };
    let (x, y) = (axis(x), axis(y));
    let dz = if deadzone.is_finite() {
        deadzone.clamp(0.0, 0.99)
    } else {
        0.0
    };
    let mag = x.hypot(y);
    if mag <= dz || mag == 0.0 {
        return (0.0, 0.0);
    }
    let factor = ((mag.min(1.0) - dz) / (1.0 - dz)) / mag;
    (x * factor, y * factor)
}

/// 默认手柄绑定：左/右肩键留给快捷栏前后循环，开始键留给暂停菜单。
const DEFAULT_BINDS: [(Action, PadButton); 13] = [
    (Action::Jump, PadButton::South),
    (Action::Sneak, PadButton::East),
    (Action::SwapHands, PadButton::West),
    (Action::Inventory, PadButton::North),
    (Action::Sprint, PadButton::LeftStick),
    (Action::PickBlock, PadButton::RightStick),
    (Action::Use, PadButton::LeftTrigger),
    (Action::Attack, PadButton::RightTrigger),
    (Action::Drop, PadButton::DpadDown),
    (Action::Recipes, PadButton::DpadUp),
    (Action::Chat, PadButton::DpadRight),
    (Action::HideHud, PadButton::DpadLeft),
    (Action::Map, PadButton::Select),
];

fn action_id(action: Action) -> String {
    let static_name = match action {
        Action::Forward => "forward",
        Action::Back => "back",
        Action::Left => "left",
        Action::Right => "right",
        Action::Jump => "jump",
        Action::Sneak => "sneak",
        Action::Sprint => "sprint",
        Action::Inventory => "inventory",
        Action::Recipes => "recipes",
        Action::SwapHands => "swap_hands",
        Action::Drop => "drop",
        Action::ToggleMode => "toggle_mode",
        Action::HideHud => "hide_hud",
        Action::DebugInfo => "debug_info",
        Action::ProbePanel => "probe_panel",
        Action::LookPanel => "look_panel",
        Action::Slot(n) => return format!("slot_{n}"),
        Action::Chat => "chat",
        Action::Command => "command",
        Action::Map => "map",
        Action::Attack => "attack",
        Action::Use => "use",
        Action::Screenshot => "screenshot",
        Action::PickBlock => "pick_block",
        Action::Fullscreen => "fullscreen",
        Action::CameraView => "camera_view",
        Action::PlayerList => "player_list",
        Action::Interact => "interact",
        Action::Wheel => "wheel",
        Action::Palette => "palette",
        Action::SelectCorner => "select_corner",
        Action::BlueprintCopy => "blueprint_copy",
        Action::BlueprintPaste => "blueprint_paste",
        Action::ApplyRecipe => "apply_recipe",
        Action::Dash => "dash",
        Action::FlySpeed => "fly_speed",
    };
    static_name.to_string()
}

/// 手柄按键绑定表，按稳定的动作标识存储，缺省字段反序列化时回落为默认绑定。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PadBinds {
    /// 动作标识到通用手柄按键的映射。
    bindings: BTreeMap<String, PadButton>,
}

impl Default for PadBinds {
    fn default() -> Self {
        Self::default_binds()
    }
}

impl PadBinds {
    /// 构造默认手柄绑定表，各默认按键互不冲突。
    pub fn default_binds() -> Self {
        let mut bindings = BTreeMap::new();
        for &(action, button) in &DEFAULT_BINDS {
            bindings.insert(action_id(action), button);
        }
        Self { bindings }
    }

    /// 查询动作当前绑定的手柄按键。
    pub fn button_of(&self, action: Action) -> Option<PadButton> {
        self.bindings.get(&action_id(action)).copied()
    }

    /// 查询手柄按键当前绑定的动作。
    pub fn action_of(&self, button: PadButton) -> Option<Action> {
        ACTIONS
            .iter()
            .map(|entry| entry.0)
            .find(|&action| self.button_of(action) == Some(button))
    }

    /// 把手柄按键绑给指定动作；若按键已被其他动作占用则互换并返回被换走的动作。
    pub fn rebind(&mut self, action: Action, button: PadButton) -> Option<Action> {
        let key = action_id(action);
        let old = self.bindings.get(&key).copied();
        let other = self.action_of(button).filter(|&a| a != action);
        if let Some(other_action) = other {
            let other_key = action_id(other_action);
            if let Some(prev) = old {
                self.bindings.insert(other_key, prev);
            } else {
                self.bindings.remove(&other_key);
            }
        }
        self.bindings.insert(key, button);
        other
    }

    /// 恢复为默认手柄绑定。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// 界面网格导航方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDir {
    /// 向上移动一行。
    Up,
    /// 向下移动一行。
    Down,
    /// 向左移动一格。
    Left,
    /// 向右移动一格。
    Right,
}

/// 手柄在网格界面中的焦点状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridFocus {
    /// 当前焦点所在格子的下标。
    pub index: usize,
    /// 每行列数。
    pub cols: usize,
    /// 格子总数。
    pub len: usize,
    /// 是否在边界处循环跳转。
    pub wrap: bool,
}

impl GridFocus {
    /// 创建从下标 `0` 开始的网格焦点。
    pub fn new(cols: usize, len: usize, wrap: bool) -> Self {
        Self {
            index: 0,
            cols,
            len,
            wrap,
        }
    }

    /// 按方向移动焦点并返回新下标。列数或格数为 `0` 时安全返回 `0`。
    pub fn move_dir(&mut self, dir: NavDir) -> usize {
        if self.len == 0 || self.cols == 0 {
            self.index = 0;
            return 0;
        }
        self.index = self.index.min(self.len - 1);
        let (row, col) = (self.index / self.cols, self.index % self.cols);
        let rows = self.len.div_ceil(self.cols);
        let row_end = ((row + 1) * self.cols).min(self.len) - 1;
        let last = self.len - 1;
        self.index = match dir {
            NavDir::Left if col > 0 => self.index - 1,
            NavDir::Left if self.wrap => row_end,
            NavDir::Right if self.index < row_end => self.index + 1,
            NavDir::Right if self.wrap => row * self.cols,
            NavDir::Up if row > 0 => self.index - self.cols,
            NavDir::Up if self.wrap => ((rows - 1) * self.cols + col).min(last),
            NavDir::Down if row + 1 < rows => (self.index + self.cols).min(last),
            NavDir::Down if self.wrap => col.min(last),
            _ => self.index,
        };
        self.index
    }
}
