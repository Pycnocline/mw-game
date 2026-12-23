//! 格子点击与拖放分配的具体写入，同时记录操作。

use mw_items::transfer::{click_left, click_right, drag};
use mw_items::ItemRegistry;

use crate::input::Button;
use crate::slot_ops::{record, record_drag, SlotOp, KIND_CLICK};
use crate::slots::{Containers, Drag, Region, Target};

pub(crate) fn finish_drag(
    reg: &ItemRegistry,
    ctx: &mut dyn Containers,
    d: &Drag,
    ops: &mut Vec<SlotOp>,
) {
    let region = d.cells[0].region;
    // 饰品槽与护甲槽不参与拖动分配。
    if d.cells.len() == 1 || matches!(region, Region::Trinket | Region::Armor) {
        click(reg, ctx, d.cells[0], d.button, ops);
    } else {
        let item = ctx.cursor().0.map(|c| c.item);
        let cells: Vec<usize> = d
            .cells
            .iter()
            .filter(|t| t.region == region && item.is_some_and(|i| ctx.allows(**t, i)))
            .map(|t| t.index)
            .collect();
        let mut placed = Vec::new();
        if let Some((inv, cur)) = ctx.parts(region) {
            let before: Vec<u32> = cells
                .iter()
                .map(|&i| inv.get(i).map_or(0, |s| s.count))
                .collect();
            drag(reg, inv, &cells, cur, d.button == Button::Right);
            for (&i, was) in cells.iter().zip(before) {
                placed.push((i, inv.get(i).map_or(0, |s| s.count).saturating_sub(was)));
            }
        }
        record_drag(ops, region, &cells, d.button == Button::Right, &placed);
    }
    ctx.changed();
}

/// 被点格里当前的件数，快速移动前读取。
pub(crate) fn held_count(ctx: &mut dyn Containers, t: Target) -> u32 {
    ctx.parts(t.region)
        .and_then(|(inv, _)| inv.get(t.index))
        .map_or(0, |s| s.count)
}

pub(crate) fn click(
    reg: &ItemRegistry,
    ctx: &mut dyn Containers,
    t: Target,
    button: Button,
    ops: &mut Vec<SlotOp>,
) {
    record(ops, t, KIND_CLICK, 0, u8::from(button == Button::Right));
    if ctx.click_slot(reg, t) {
        return;
    }
    let allowed = ctx.cursor().0.is_none_or(|c| ctx.allows(t, c.item));
    let Some((inv, cur)) = ctx.parts(t.region) else {
        return;
    };
    if t.index >= inv.len() {
        return;
    }
    if !allowed {
        // 只能取的格子：空手可取，手里是同种物品时可补满。
        match (cur.0, inv.get(t.index)) {
            (Some(c), Some(s)) if c.same_kind(&s) => {
                let n = reg.max_stack(c.item).saturating_sub(c.count).min(s.count);
                inv.take_from(t.index, n);
                cur.0 = Some(c.with_count(c.count + n));
            }
            _ => {}
        }
        return;
    }
    let slot = inv.slot_mut(t.index);
    match button {
        Button::Right => click_right(reg, slot, cur),
        _ => click_left(reg, slot, cur),
    }
}
