//! 常驻物品列表：背包、创造栏、机器窗口、库网窗口打开时铺在屏幕右侧，
//! 带翻页、搜索和书签。点物品打开 [`RecipeWindow`] 看“怎么做 / 能用来做什么”。
//! 状态跨窗口保留。只依赖 `mw-items` 的查询接口。

pub(crate) mod cache;
mod draw;
mod events;

use std::rc::Rc;

use cache::Cache;
use mw_items::{ItemId, ItemRegistry, StationBook};

use crate::draw::Rect;
use crate::recipe_window::{RecipeWindow, Target};
use crate::ui_audio::UiSound;

/// 物品格边长，格子之间不留缝。
pub(crate) const CELL: f32 = 32.0;
/// 查询栏的常规宽度：七列物品加两侧边距。
pub const DOCK_WIDTH: f32 = 232.0;
/// 窄到三列还放不下就不显示。
pub const DOCK_MIN: f32 = 104.0;
/// 查询栏与屏幕边缘、窗口之间的间距。
const EDGE: f32 = 4.0;
/// 翻页行与搜索行的高度。
const BAR: f32 = 24.0;

/// 打开配方窗口时看哪一类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockMode {
    HowToMake,
    UsedFor,
    /// 全部流体配方。
    Fluids,
}

/// 查询栏的状态。
#[derive(Debug, Default)]
pub struct LookupDock {
    pub(crate) query: String,
    pub(crate) focus: bool,
    pub(crate) page: usize,
    /// 只列收藏的物品。
    pub(crate) only_marks: bool,
    pub(crate) pointer: (f32, f32),
    pub(crate) cache: Cache,
    /// 机器等级与流体配方，宿主装入前为空。
    pub(crate) book: Rc<StationBook>,
    pub window: RecipeWindow,
    sounds: Vec<UiSound>,
}

/// 查询栏的摆法。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub rect: Rect,
    /// 当前窗口为它让位要横移的距离（不大于 0）。
    pub shift: f32,
    /// 书签开关：屏幕左下角，被窗口挡住时放到搜索框左边。
    pub mark: Rect,
}

/// `panel` 是当前窗口居中时的外框。右侧够宽就不动窗口；不够就把窗口左移；
/// 左移到底仍不够再减少列数；减到 [`DOCK_MIN`] 还放不下返回 `None`。
pub fn place(size: (f32, f32), panel: Rect) -> Option<Placement> {
    let width = (size.0 - panel.w - 3.0 * EDGE).min(DOCK_WIDTH).floor();
    if width < DOCK_MIN || size.1 < 200.0 {
        return None;
    }
    let x = size.0 - width - EDGE;
    let shift = (x - EDGE - panel.right()).min(0.0).floor();
    let rect = Rect::new(x, EDGE, width, size.1 - 2.0 * EDGE);
    let corner = Rect::new(EDGE, size.1 - BAR - EDGE, BAR, BAR);
    let covered = corner.right() > panel.x + shift && corner.y < panel.bottom();
    let mark = if covered {
        Rect::new(rect.x, rect.bottom() - BAR, BAR, BAR)
    } else {
        corner
    };
    Some(Placement { rect, shift, mark })
}

impl LookupDock {
    /// 取出并清空查询栏与内部配方窗口产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        let mut out = std::mem::take(&mut self.sounds);
        out.extend(self.window.take_sounds());
        out
    }

    pub(crate) fn push_sound(&mut self, sound: UiSound) {
        self.sounds.push(sound);
    }

    /// 当前搜索词命中的物品，按类别排序。
    pub fn results(&mut self, reg: &ItemRegistry) -> Rc<[ItemId]> {
        self.cache.order(reg, &self.query, &[])
    }

    pub(crate) fn requery(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.page = 0;
    }

    /// 打开配方窗口看某个物品。
    pub fn show(&mut self, item: ItemId, mode: DockMode) {
        self.window.open(match mode {
            DockMode::Fluids => Target::AllFluids,
            mode => Target::Item {
                item,
                uses: mode == DockMode::UsedFor,
            },
        });
    }

    /// 对某个物品按查询键：第一次看怎么做，同一物品再按一次看能用来做什么。
    pub(crate) fn look_up(&mut self, item: ItemId) {
        let making = Target::Item { item, uses: false };
        let uses = self.window.target() == Some(&making);
        self.window.open(Target::Item { item, uses });
    }

    /// 物品列表：收藏排最前；打开书签开关时只列收藏。
    pub(crate) fn list(&self, reg: &ItemRegistry, marks: &[String]) -> Vec<ItemId> {
        let all = self.cache.order(reg, &self.query, marks);
        all.iter()
            .copied()
            .filter(|&id| !self.only_marks || marks.contains(&reg.get(id).key))
            .collect()
    }

    pub(crate) fn cols(rect: Rect) -> usize {
        ((rect.w / CELL).floor() as usize).max(1)
    }

    pub(crate) fn rows(rect: Rect) -> usize {
        (((rect.h - 2.0 * (BAR + 6.0)) / CELL).floor() as usize).max(1)
    }

    pub(crate) fn pages(&self, rect: Rect, reg: &ItemRegistry, marks: &[String]) -> usize {
        let per = Self::cols(rect) * Self::rows(rect);
        self.list(reg, marks).len().div_ceil(per).max(1)
    }

    /// 翻页，首尾相接。
    pub(crate) fn turn(&mut self, step: i32, pages: usize) {
        let at = self.page.min(pages.saturating_sub(1)) as i32;
        self.page = (at + step).rem_euclid(pages.max(1) as i32) as usize;
    }

    /// 本页物品格。
    pub(crate) fn cells(
        &self,
        rect: Rect,
        reg: &ItemRegistry,
        marks: &[String],
    ) -> Vec<(Rect, ItemId)> {
        let (cols, rows) = (Self::cols(rect), Self::rows(rect));
        let list = self.list(reg, marks);
        let page = self.page.min(list.len().saturating_sub(1) / (cols * rows));
        // 靠右对齐，多出来的宽度留在窗口一侧。
        let x = rect.right() - cols as f32 * CELL;
        list.into_iter()
            .skip(page * cols * rows)
            .take(cols * rows)
            .enumerate()
            .map(|(i, id)| {
                let at = Rect::new(
                    x + (i % cols) as f32 * CELL,
                    rect.y + BAR + 6.0 + (i / cols) as f32 * CELL,
                    CELL,
                    CELL,
                );
                (at, id)
            })
            .collect()
    }

    /// 顶部的上一页、下一页按钮。
    pub(crate) fn arrows(rect: Rect) -> (Rect, Rect) {
        (
            Rect::new(rect.x, rect.y, BAR, BAR),
            Rect::new(rect.right() - BAR, rect.y, BAR, BAR),
        )
    }

    /// 底部“流体配方”按钮。
    pub(crate) fn fluids_button(rect: Rect) -> Rect {
        Rect::new(rect.right() - BAR, rect.bottom() - BAR, BAR, BAR)
    }

    /// 底部搜索框，让开右侧按钮和可能放在左侧的书签开关。
    pub(crate) fn search_box(rect: Rect, mark: Rect) -> Rect {
        let left = if mark.x >= rect.x { BAR + 4.0 } else { 0.0 };
        Rect::new(
            rect.x + left,
            rect.bottom() - BAR,
            rect.w - left - BAR - 4.0,
            BAR,
        )
    }
}
