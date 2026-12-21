//! 常驻查询栏：背包、创造栏、机器窗口、库网窗口打开时贴在屏幕右侧，
//! 一边看物品列表和搜索，一边看“怎么做 / 能用来做什么”，不必切到整页配方查询。
//! 状态（搜索词、选中物品、页签）跨窗口保留。只依赖 `mw-items` 的查询接口。

mod draw;
mod events;

use mw_items::lookup::{how_to_make, search, used_for, Availability};
use mw_items::{Inventory, ItemId, ItemRegistry, Recipe};

use crate::draw::Rect;
use crate::theme::*;
use crate::widgets::{grid_rects, grid_width};
use crate::Data;

/// 物品格每行最多个数。
const MAX_COLS: usize = 5;
/// 查询栏的常规宽度：五列物品格加两侧边距，同时放得下一张配方卡片。
pub const DOCK_WIDTH: f32 = 232.0;
/// 窄到这个宽度（四列）还放不下就不显示。
pub const DOCK_MIN: f32 = 173.0;
/// 查询栏与屏幕边缘、窗口之间的间距。
const EDGE: f32 = 4.0;
/// 物品格以下留给页签、名称与配方卡片的高度。
const BOTTOM: f32 = 206.0;

/// 查询栏当前看哪一类配方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockMode {
    HowToMake,
    UsedFor,
}

/// 查询栏的状态。
#[derive(Debug)]
pub struct LookupDock {
    pub(crate) query: String,
    pub(crate) focus: bool,
    pub(crate) selected: Option<ItemId>,
    pub(crate) mode: DockMode,
    pub(crate) page: usize,
    pub(crate) scroll: usize,
    pub(crate) pointer: (f32, f32),
    results: Option<Vec<ItemId>>,
}

impl Default for LookupDock {
    fn default() -> Self {
        Self {
            query: String::new(),
            focus: false,
            selected: None,
            mode: DockMode::HowToMake,
            page: 0,
            scroll: 0,
            pointer: (0.0, 0.0),
            results: None,
        }
    }
}

/// 查询栏的摆法：`rect` 是它的位置，`shift` 是当前窗口为它让位要横移的距离（不大于 0）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub rect: Rect,
    pub shift: f32,
}

/// `panel` 是当前窗口居中时的外框。右侧够宽就不动窗口；不够就把窗口左移；
/// 左移到底仍不够再缩窄查询栏；缩到 [`DOCK_MIN`] 还放不下返回 `None`。
pub fn place(size: (f32, f32), panel: Rect) -> Option<Placement> {
    let width = (size.0 - panel.w - 3.0 * EDGE).min(DOCK_WIDTH).floor();
    if width < DOCK_MIN || size.1 < 200.0 + BOTTOM / 2.0 {
        return None;
    }
    let x = size.0 - width - EDGE;
    let shift = (x - EDGE - panel.right()).min(0.0).floor();
    Some(Placement {
        rect: Rect::new(x, EDGE, width, size.1 - 2.0 * EDGE),
        shift,
    })
}

impl LookupDock {
    /// 当前搜索词命中的物品，按类别排序。
    pub fn results(&mut self, reg: &ItemRegistry) -> &[ItemId] {
        self.results.get_or_insert_with(|| search(reg, &self.query))
    }

    pub(crate) fn cached<'a>(&'a self, reg: &ItemRegistry) -> std::borrow::Cow<'a, [ItemId]> {
        match &self.results {
            Some(r) => r.as_slice().into(),
            None => search(reg, &self.query).into(),
        }
    }

    pub(crate) fn requery(&mut self, reg: &ItemRegistry, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.results = Some(search(reg, &self.query));
        self.scroll = 0;
    }

    /// 直接看某个物品，例如以后在窗口里对物品按查询键。
    pub fn show(&mut self, item: ItemId, mode: DockMode) {
        (self.selected, self.mode, self.page) = (Some(item), mode, 0);
    }

    /// 此刻卡片上显示的配方，连同它的缺料情况、页号与总页数。
    pub(crate) fn current<'a>(
        &self,
        data: &Data<'a>,
        inv: &Inventory,
    ) -> Option<(&'a Recipe, Availability, usize, usize)> {
        let item = self.selected?;
        let mut list = match self.mode {
            DockMode::HowToMake => how_to_make(data.recipes, item, inv),
            DockMode::UsedFor => used_for(data.recipes, item, inv),
        };
        let total = list.len();
        let page = self.page.min(total.checked_sub(1)?);
        let (recipe, avail) = list.swap_remove(page);
        Some((recipe, avail, page, total))
    }

    /// “摆进合成格”按钮的位置。
    pub(crate) fn fill_button(rect: Rect) -> Rect {
        let w = grid_width(Self::cols(rect));
        Rect::new(rect.x + PAD, rect.bottom() - PAD - 22.0, w, 22.0)
    }

    /// 对某个物品按查询键：第一次看怎么做，同一物品再按一次看能用来做什么。
    pub(crate) fn look_up(&mut self, item: ItemId) {
        let again = self.selected == Some(item) && self.mode == DockMode::HowToMake;
        let mode = if again {
            DockMode::UsedFor
        } else {
            DockMode::HowToMake
        };
        self.show(item, mode);
    }

    pub(crate) fn cols(rect: Rect) -> usize {
        let fit = (rect.w - 2.0 * PAD + SLOT_GAP) / (SLOT_SIZE + SLOT_GAP);
        (fit.floor() as usize).clamp(1, MAX_COLS)
    }

    pub(crate) fn rows(rect: Rect) -> usize {
        (((rect.h - 58.0 - BOTTOM) / (SLOT_SIZE + SLOT_GAP)).floor() as usize).max(2)
    }

    /// 物品格里此刻显示的物品。没在搜索时，收藏的物品按收藏顺序排在最前。
    pub(crate) fn cells(
        &self,
        rect: Rect,
        reg: &ItemRegistry,
        marks: &[String],
    ) -> Vec<(Rect, ItemId)> {
        let rects = grid_rects(
            rect.x + PAD,
            rect.y + 58.0,
            Self::cols(rect),
            Self::rows(rect),
        );
        let mut list = self.cached(reg).into_owned();
        if self.query.is_empty() {
            let front: Vec<ItemId> = marks.iter().filter_map(|k| reg.id(k)).collect();
            list.retain(|id| !front.contains(id));
            list.splice(0..0, front);
        }
        rects
            .into_iter()
            .zip(list.into_iter().skip(self.scroll * Self::cols(rect)))
            .collect()
    }

    pub(crate) fn search_box(rect: Rect) -> Rect {
        Rect::new(
            rect.x + PAD,
            rect.y + 28.0,
            grid_width(Self::cols(rect)),
            24.0,
        )
    }

    /// 页签（0 怎么做，1 能用来做什么）。
    pub(crate) fn tab(rect: Rect, i: usize) -> Rect {
        let y = rect.y + 58.0 + Self::rows(rect) as f32 * (SLOT_SIZE + SLOT_GAP) + 4.0;
        let w = (grid_width(Self::cols(rect)) - 4.0) / 2.0;
        Rect::new(rect.x + PAD + i as f32 * (w + 4.0), y, w, 22.0)
    }

    pub(crate) fn card_y(rect: Rect) -> f32 {
        Self::tab(rect, 0).bottom() + 30.0
    }
}
