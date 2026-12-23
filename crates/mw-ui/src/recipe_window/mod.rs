//! 配方窗口：叠在当前窗口上，按加工方式分页签，每页上下两张配方卡。
//! 点卡片里的材料或液体接着查，返回键回到上一步。只依赖 `mw-items` 的查询接口。

mod draw;
mod events;
mod layout;
mod model;
mod names;
mod tip;

use mw_items::ItemId;

use crate::ui_audio::UiSound;

pub(crate) use draw::draw;
pub(crate) use events::Hit;
pub use model::{Card, Cell, Page};
pub(crate) use names::{fluid_color, fluid_name, station_name};

/// 每页的配方卡数。
pub const PER_PAGE: usize = 2;
/// 返回上一步最多记这么多层。
const HISTORY: usize = 32;

/// 窗口在查什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// 物品：`uses` 为假看怎么做，为真看能用来做什么。
    Item { item: ItemId, uses: bool },
    /// 液体，含义同上。
    Fluid { key: String, uses: bool },
    /// 全部流体配方。
    AllFluids,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct View {
    target: Target,
    category: usize,
    page: usize,
}

/// 配方窗口的状态；没有查任何东西时不显示。
#[derive(Debug, Default)]
pub struct RecipeWindow {
    view: Option<View>,
    back: Vec<View>,
    sounds: Vec<UiSound>,
}

impl RecipeWindow {
    /// 取出并清空配方窗口产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(crate) fn push_sound(&mut self, sound: UiSound) {
        self.sounds.push(sound);
    }

    pub fn is_open(&self) -> bool {
        self.view.is_some()
    }

    pub fn target(&self) -> Option<&Target> {
        self.view.as_ref().map(|v| &v.target)
    }

    /// 查一个新目标；原来的记进历史。
    pub fn open(&mut self, target: Target) {
        if let Some(v) = self.view.take() {
            if v.target == target {
                self.view = Some(v);
                return;
            }
            self.back.push(v);
            if self.back.len() > HISTORY {
                self.back.remove(0);
            }
        }
        self.view = Some(View {
            target,
            category: 0,
            page: 0,
        });
    }

    /// 回到上一步；没有上一步就关掉。
    pub fn go_back(&mut self) {
        self.view = self.back.pop();
    }

    pub fn close(&mut self) {
        self.view = None;
        self.back.clear();
    }

    /// 换页签，首尾相接。
    pub(crate) fn step_category(&mut self, step: i32, total: usize) {
        if let Some(v) = self.view.as_mut() {
            v.category = wrap(v.category, step, total);
            v.page = 0;
        }
    }

    pub(crate) fn set_category(&mut self, i: usize) {
        if let Some(v) = self.view.as_mut() {
            (v.category, v.page) = (i, 0);
        }
    }

    pub(crate) fn step_page(&mut self, step: i32, total: usize) {
        if let Some(v) = self.view.as_mut() {
            v.page = wrap(v.page, step, total);
        }
    }
}

fn wrap(at: usize, step: i32, total: usize) -> usize {
    if total == 0 {
        return 0;
    }
    (at.min(total - 1) as i32 + step).rem_euclid(total as i32) as usize
}
