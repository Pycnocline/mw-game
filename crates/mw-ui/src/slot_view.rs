//! 格子面板的绘制：格子、拖动高亮、指针上的物品与悬停提示。

use mw_items::{Cursor, ItemRegistry, ItemStack};

use crate::draw::{Color, DrawList, Rect};
use crate::slots::{Region, SlotPanel, Target};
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

/// 在被锁定的背包格右上角画一个小方块作标记。
pub fn draw_locks(out: &mut DrawList, panel: &SlotPanel, locked: &[usize]) {
    for &(rect, t) in &panel.slots {
        if t.region == Region::Player && locked.contains(&t.index) {
            out.fill(
                Rect::new(rect.right() - 8.0, rect.y + 2.0, 6.0, 6.0),
                Color::rgb(0xe6be3c),
            );
        }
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
        widgets::durability_bar(out, reg, r.inset(-4.0), c);
        widgets::count_label(out, r.inset(-6.0), c.count);
    } else if let Some(s) = panel.hit().and_then(stack_at) {
        let lines = crate::tips::stack_lines(reg, s);
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        widgets::tooltip_lines(out, &lines, x, y, screen);
    }
}
