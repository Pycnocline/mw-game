//! 创造物品栏的小操作：取满一组、快捷栏格的点击。

use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};

use crate::creative_screen::CreativeScreen;
use crate::draw::Rect;
use crate::input::Button;

pub(crate) fn full(reg: &ItemRegistry, item: ItemId) -> ItemStack {
    ItemStack::new(item, reg.max_stack(item))
}

/// 快捷栏格的点击：光标空就拿起，光标有东西同类合并、否则互换；右键放一件或取一半。
pub(crate) fn click_hotbar(reg: &ItemRegistry, p: &mut PlayerInv, i: usize, b: Button) {
    debug_assert!(i < HOTBAR);
    let (slot, cur) = (p.inv.get(i), p.cursor.0);
    match (slot, cur, b) {
        (Some(s), None, Button::Right) => {
            let take = s.count.div_ceil(2);
            p.cursor.0 = Some(s.with_count(take));
            p.inv
                .set(i, (s.count > take).then(|| s.with_count(s.count - take)));
        }
        (None, Some(c), Button::Right) => {
            p.inv.set(i, Some(c.with_count(1)));
            p.cursor.0 = (c.count > 1).then(|| c.with_count(c.count - 1));
        }
        (Some(s), Some(c), _) if s.same_kind(&c) => {
            let room = reg.max_stack(s.item).saturating_sub(s.count).min(c.count);
            p.inv.set(i, Some(s.with_count(s.count + room)));
            p.cursor.0 = (c.count > room).then(|| c.with_count(c.count - room));
        }
        _ => {
            p.inv.set(i, cur);
            p.cursor.0 = slot;
        }
    }
}

/// 位置查询，供测试和提示定位。
impl CreativeScreen {
    /// 第 `i` 个结果格的位置（当前滚动位置下），供测试和提示定位。
    pub fn result_cell(&self, i: usize) -> Option<Rect> {
        self.cells(self.rect()).get(i).map(|c| c.0)
    }

    /// 第 `i` 个快捷栏格的位置。
    pub fn hotbar_cell(&self, i: usize) -> Rect {
        self.hotbar(self.rect())[i]
    }

    pub fn trash_cell(&self) -> Rect {
        self.trash(self.rect())
    }

    /// 第 `i` 个标签的位置（创造页状态下）。
    pub fn tab_rect(&self, i: usize) -> Rect {
        self.tab_rects(self.rect())[i]
    }

    /// 当前标签下的物品。
    pub fn shown(&self) -> &[ItemId] {
        &self.results
    }
}
