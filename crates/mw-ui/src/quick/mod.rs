//! 三种“选一个动作来做”的弹出页：轮盘、交互菜单、动作搜索。
//!
//! 页面只认动作 id 和显示文字，选中后交给宿主执行（[`UiAction::RunAction`]），
//! 自己不知道动作做什么。扩展登记的动作与自带动作走同一条路。

mod draw;
mod events;

use crate::keybinds::{key_label, Action};
use crate::settings::Settings;
use crate::ui_audio::UiSound;

/// 一圈的格数。
pub const WHEEL_SLOTS: usize = 8;
/// 轮盘页数。
pub const WHEEL_PAGES: usize = 2;
/// 列表一屏的行数。
const LIST_ROWS: usize = 9;

/// 一个可选项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickEntry {
    /// 动作 id。
    pub id: String,
    /// 显示名称。
    pub label: String,
    /// 右侧小字，一般是绑定的键。
    pub hint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Wheel,
    Menu,
    Search,
    /// 从列表里挑一个放进轮盘的这一格。
    Assign(usize),
}

/// 弹出页的状态。
#[derive(Debug)]
pub struct QuickScreen {
    mode: Mode,
    title: String,
    entries: Vec<QuickEntry>,
    size: (f32, f32),
    pointer: Option<(f32, f32)>,
    query: String,
    cursor: usize,
    page: usize,
    /// 轮盘各格的动作 id，空串为空格。
    slots: Vec<String>,
    /// 轮盘上按下鼠标时的格子，松开在另一格就对调。
    drag: Option<usize>,
    sounds: Vec<UiSound>,
}

/// 能从弹出页执行的自带动作：按一下就完成的那些。
pub const RUNNABLE: [Action; 15] = [
    Action::Inventory,
    Action::Recipes,
    Action::Map,
    Action::Chat,
    Action::Command,
    Action::CameraView,
    Action::HideHud,
    Action::Screenshot,
    Action::SwapHands,
    Action::Drop,
    Action::ToggleMode,
    Action::LookPanel,
    Action::DebugInfo,
    Action::ProbePanel,
    Action::Fullscreen,
];

/// 能执行的动作清单：自带的加扩展登记的。
pub fn runnable_entries(s: &Settings) -> Vec<QuickEntry> {
    let map = s.keys.keymap();
    map.actions()
        .filter(|a| Action::from_id(&a.id).is_none_or(|a| RUNNABLE.contains(&a)))
        .map(|a| QuickEntry {
            id: a.id.clone(),
            label: crate::i18n::tr(&a.name),
            hint: match map.binding(&a.id) {
                "" => String::new(),
                k => key_label(k),
            },
        })
        .collect()
}

/// 默认轮盘：第一页放常用的八个，第二页放其余。
pub fn default_wheel() -> Vec<String> {
    let mut out: Vec<String> = RUNNABLE.iter().map(|a| a.id()).collect();
    out.resize(WHEEL_SLOTS * WHEEL_PAGES, String::new());
    out
}

impl QuickScreen {
    fn new(mode: Mode, title: String, entries: Vec<QuickEntry>, size: (f32, f32)) -> Self {
        Self {
            mode,
            title,
            entries,
            size,
            pointer: None,
            query: String::new(),
            cursor: 0,
            page: 0,
            slots: Vec::new(),
            drag: None,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空弹出页产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 轮盘。
    pub fn wheel(size: (f32, f32), s: &Settings) -> Self {
        let title = crate::i18n::tr("key.action.wheel");
        let mut out = Self::new(Mode::Wheel, title, runnable_entries(s), size);
        out.slots = s.wheel.clone();
        out.slots.resize(WHEEL_SLOTS * WHEEL_PAGES, String::new());
        out
    }

    /// 交互菜单：只列宿主给的、对眼前目标能做的事。
    pub fn menu(size: (f32, f32), title: String, entries: Vec<QuickEntry>) -> Self {
        Self::new(Mode::Menu, title, entries, size)
    }

    /// 动作搜索。
    pub fn search(size: (f32, f32), s: &Settings) -> Self {
        let title = crate::i18n::tr("key.action.palette");
        Self::new(Mode::Search, title, runnable_entries(s), size)
    }

    /// 是否是轮盘（含正在给轮盘挑动作）。
    pub fn is_wheel(&self) -> bool {
        self.mode == Mode::Wheel
    }

    /// 是否在接收打字。
    pub fn typing(&self) -> bool {
        matches!(self.mode, Mode::Search | Mode::Assign(_))
    }

    /// 轮盘当前的摆法，宿主据此存进设置。
    pub fn slots(&self) -> &[String] {
        &self.slots
    }

    /// 搜索词筛过的项。
    fn matches(&self) -> Vec<&QuickEntry> {
        let want = self.query.to_lowercase();
        self.entries
            .iter()
            .filter(|e| {
                want.is_empty() || e.label.to_lowercase().contains(&want) || e.id.contains(&want)
            })
            .collect()
    }

    fn slot_entry(&self, i: usize) -> Option<&QuickEntry> {
        let id = self.slots.get(i)?;
        self.entries.iter().find(|e| e.id == *id)
    }
}
