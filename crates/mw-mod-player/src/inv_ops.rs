//! 背包槽位操作：复用 `mw_items::transfer` 的纯函数，与单机界面语义一致。

use crate::{InvKind, InvOp};
use mw_items::player::HOTBAR;
use mw_items::tools_inventory_sorting_later::{sort_with, SortRule};
use mw_items::transfer::{click_left, click_right, collect_to_cursor, drag, quick_move_within};
use mw_items::{ItemRegistry, PlayerInv};
use mw_runtime::Reject;

/// 整理规则编号：0 按类别（默认）、1 按物品标识、2 数量多的在前。
fn sort_rule(code: u8) -> Result<SortRule, Reject> {
    match code {
        0 => Ok(SortRule::Category),
        1 => Ok(SortRule::Name),
        2 => Ok(SortRule::CountDesc),
        _ => Err(Reject::Invalid("未知整理规则")),
    }
}

pub(crate) fn run_inv(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    let slot = usize::from(op.slot);
    if op.kind == InvKind::Place {
        return crate::section_ops::place(reg, p, op);
    }
    if op.kind == InvKind::Section {
        return crate::section_ops::run(reg, p, op);
    }
    if op.kind == InvKind::GridClear {
        for i in 0..p.grid.len() {
            if let Some(s) = p.grid.get(i) {
                let rest = p.give(reg, s);
                p.grid.set(i, rest);
            }
        }
        if let Some(c) = p.cursor.0.take() {
            p.cursor.0 = p.give(reg, c);
        }
        return Ok(());
    }
    if slot >= p.inv.len() {
        return Err(Reject::Invalid("格号越界"));
    }
    match op.kind {
        InvKind::Section | InvKind::GridClear | InvKind::Place => {
            unreachable!("选区与清格已在上面处理")
        }
        InvKind::Sort => {
            let rule = sort_rule(op.button)?;
            let end = p.inv.len();
            sort_with(reg, &mut p.inv, HOTBAR..end, &p.locked, rule);
        }
        InvKind::Lock => p.toggle_lock(slot),
        InvKind::Select => {
            if slot >= HOTBAR {
                return Err(Reject::Invalid("只能选中快捷栏"));
            }
            p.select(slot);
        }
        InvKind::Click => match op.button {
            0 => click_left(reg, p.inv.slot_mut(slot), &mut p.cursor),
            1 => click_right(reg, p.inv.slot_mut(slot), &mut p.cursor),
            2 => collect_to_cursor(reg, &mut p.inv, &mut p.cursor),
            _ => return Err(Reject::Invalid("未知按键")),
        },
        InvKind::Drag => {
            let end = usize::from(op.slot2);
            if end < slot || end >= p.inv.len() || op.button > 1 {
                return Err(Reject::Invalid("拖放范围无效"));
            }
            let cells: Vec<usize> = (slot..=end).collect();
            drag(reg, &mut p.inv, &cells, &mut p.cursor, op.button == 1);
        }
        InvKind::QuickMove => {
            // 扩容部件优先装上；装上会让格数变化，放不下就作废。
            if p.inv
                .get(slot)
                .is_some_and(|s| reg.get(s.item).expand.is_some())
            {
                let mut equipped = false;
                crate::section_ops::guarded(reg, p, |p| {
                    equipped = p.equip(reg, slot);
                    Ok(())
                })?;
                if equipped {
                    return Ok(());
                }
            }
            if p.wear_armor(reg, slot) {
                return Ok(());
            }
            let to = if slot < HOTBAR {
                HOTBAR..p.inv.len()
            } else {
                0..HOTBAR
            };
            quick_move_within(reg, &mut p.inv, slot, to);
        }
    }
    Ok(())
}
