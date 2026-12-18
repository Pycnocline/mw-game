//! 格子面板的绘制：格子、拖动高亮、指针上的物品与悬停提示。

use mw_items::{Cursor, ItemRegistry, ItemStack};

use crate::draw::{Color, DrawList, Rect};
use crate::slots::{SlotPanel, Target};
use crate::widgets;

/// `stack_at` 返回某格当前内容；`marked` 为需要高亮的格（例如手持格）。
pub fn draw_slots(
    out: &mut DrawList,
    reg: &ItemRegistry,
    panel: &SlotPanel,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
    marked: &dyn Fn(Target) -> bool,
) {
    let hover = panel.hit();
    for &(rect, t) in &panel.slots {
        let mark = marked(t) || panel.dragging().contains(&t);
        widgets::slot(out, reg, rect, stack_at(t), hover == Some(t), mark);
    }
}

/// 指针上的物品和悬停提示，应在最后绘制。
pub fn draw_pointer(
    out: &mut DrawList,
    reg: &ItemRegistry,
    panel: &SlotPanel,
    cursor: Cursor,
    stack_at: &dyn Fn(Target) -> Option<ItemStack>,
    screen: (f32, f32),
) {
    let (x, y) = panel.pointer;
    if let Some(c) = cursor.0 {
        let r = Rect::new(x - 14.0, y - 14.0, 28.0, 28.0);
        out.item(r, c.item, Color::rgb(reg.get(c.item).color));
        widgets::count_label(out, r.inset(-6.0), c.count);
    } else if let Some(s) = panel.hit().and_then(stack_at) {
        widgets::tooltip(out, &reg.get(s.item).name, x, y, screen);
    }
}
