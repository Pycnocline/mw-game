//! 设置里的“按键”页：上面一张键盘图，下面是动作列表。
//!
//! 键盘图用颜色区分空闲、已用、冲突和固定键，点一个键只看绑在它上面的动作；
//! 列表可按场景、搜索词、只看冲突筛选。点键位后按下新键，Esc 取消，Delete 解绑。

mod board;
mod draw;
mod events;
mod layout;

use mw_keymap::{ActionDef, Scene};

use crate::settings::Settings;

/// 页面请宿主做的事：方案文件由客户端读写，界面不碰磁盘。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeymapRequest {
    /// 把当前方案写到文件。
    Export,
    /// 从文件读入方案。
    Import,
}

/// 场景页签。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    All,
    Global,
    Play,
    Window,
    Vehicle,
    Tool,
}

impl Tab {
    fn holds(self, scene: &Scene) -> bool {
        match self {
            Tab::All => true,
            Tab::Global => *scene == Scene::Global,
            Tab::Play => *scene == Scene::Play,
            Tab::Window => *scene == Scene::Window,
            Tab::Vehicle => *scene == Scene::Vehicle,
            Tab::Tool => matches!(scene, Scene::Tool(_)),
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Tab::All => "key.scene.all",
            Tab::Global => "key.scene.global",
            Tab::Play => "key.scene.play",
            Tab::Window => "key.scene.window",
            Tab::Vehicle => "key.scene.vehicle",
            Tab::Tool => "key.scene.tool",
        }
    }
}

/// 按键页的状态。
#[derive(Debug, Default)]
pub struct KeysPage {
    pub(crate) tab: Tab,
    pub(crate) search: String,
    pub(crate) search_focus: bool,
    pub(crate) only_conflicts: bool,
    /// 在键盘图上点中的键。
    pub(crate) key_filter: Option<&'static str>,
    pub(crate) scroll: usize,
    /// 正在等待新键的动作 id。
    pub listening: Option<String>,
    /// 最近一次操作的提示。
    pub note: String,
    /// 是否展示配方查询键（仅在配方查询面板启用时显示）。
    pub show_recipes: bool,
    /// 键盘/手柄焦点：先是列表里的动作，后面接底部按钮。
    pub(crate) focus: Option<usize>,
    pub(crate) request: Option<KeymapRequest>,
}

impl KeysPage {
    /// 页签与搜索框没有排除掉的动作。
    pub(crate) fn rows<'a>(&self, s: &'a Settings) -> Vec<&'a ActionDef> {
        let map = s.keys.keymap();
        let want = self.search.to_lowercase();
        self.shown(s)
            .filter(|a| self.tab.holds(&a.scene))
            .filter(|a| !self.only_conflicts || !map.conflicts(&a.id).is_empty())
            .filter(|a| {
                self.key_filter
                    .is_none_or(|k| mw_keymap::split_chord(map.binding(&a.id)).3 == k)
            })
            .filter(|a| {
                want.is_empty()
                    || crate::i18n::tr(&a.name).to_lowercase().contains(&want)
                    || crate::keybinds::key_label(map.binding(&a.id))
                        .to_lowercase()
                        .contains(&want)
            })
            .collect()
    }

    /// 本局可见的全部动作。
    pub(crate) fn shown<'a>(&self, s: &'a Settings) -> impl Iterator<Item = &'a ActionDef> {
        let hide = (!self.show_recipes).then(|| crate::keybinds::Action::Recipes.id());
        s.keys
            .keymap()
            .actions()
            .filter(move |a| Some(&a.id) != hide.as_ref())
    }

    /// 有动作的页签。
    pub(crate) fn tabs(&self, s: &Settings) -> Vec<Tab> {
        use Tab::*;
        [All, Global, Play, Window, Vehicle, Tool]
            .into_iter()
            .filter(|t| *t == All || self.shown(s).any(|a| t.holds(&a.scene)))
            .collect()
    }

    pub(crate) fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.scroll = 0;
        self.listening = None;
        self.key_filter = None;
    }

    /// 搜索框是否在接收文字。
    pub fn typing(&self) -> bool {
        self.search_focus
    }

    /// Esc：先取消等待新键，再退出搜索；都没有时返回 `false`，由菜单退回上一页。
    pub fn cancel(&mut self) -> bool {
        if self.listening.take().is_some() {
            return true;
        }
        if self.search_focus || self.key_filter.is_some() {
            self.search_focus = false;
            self.search.clear();
            self.key_filter = None;
            self.scroll = 0;
            return true;
        }
        false
    }
}
