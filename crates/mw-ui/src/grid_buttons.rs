//! 背包界面合成格旁的“平分”和“清空”按钮。

use mw_items::{Grid, ItemRegistry, PlayerInv};

use crate::draw::DrawList;
use crate::inventory_layout::Layout;
use crate::widgets::button;
use crate::UiAction;

/// 左键按在按钮上时执行并返回需要丢出的动作；没按到按钮返回 `None`。
pub(crate) fn press(
    l: &Layout,
    (x, y): (f32, f32),
    grid: &mut Grid,
    reg: &ItemRegistry,
    player: &mut PlayerInv,
) -> Option<Vec<UiAction>> {
    if l.spread.contains(x, y) {
        grid.spread();
        return Some(Vec::new());
    }
    if l.clear.contains(x, y) {
        let mut left = Vec::new();
        for i in 0..grid.cells.len() {
            left.extend(grid.cells.take_from(i, u32::MAX));
        }
        return Some(
            left.into_iter()
                .filter_map(|s| player.give(reg, s))
                .map(UiAction::Drop)
                .collect(),
        );
    }
    None
}

pub(crate) fn draw(out: &mut DrawList, l: &Layout, (x, y): (f32, f32)) {
    button(
        out,
        l.spread,
        &crate::i18n::tr("ui.inv.spread"),
        l.spread.contains(x, y),
        true,
    );
    button(
        out,
        l.clear,
        &crate::i18n::tr("ui.inv.clear"),
        l.clear.contains(x, y),
        true,
    );
}
