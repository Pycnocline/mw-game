//! 副手格与收纳包格的点选，规则与单机界面一致：先看格子收不收手里的物品，
//! 不收的格子只许空手取出、或手里同种时补满；收的格子按左右键换位。

use crate::InvOp;
use mw_items::transfer::{click_left, click_right};
use mw_items::{Inventory, ItemRegistry, PlayerInv};
use mw_runtime::Reject;

/// 选区编号。
const OFF: u16 = 0;
const PACK: u16 = 1;

pub(crate) fn run(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    let i = usize::from(op.slot);
    let pack = match op.slot2 {
        OFF => false,
        PACK => true,
        _ => return Err(Reject::Invalid("未知选区")),
    };
    let len = if pack { p.pack.len() } else { p.off.len() };
    if i >= len {
        return Err(Reject::Invalid("格号越界"));
    }
    if op.button == 2 {
        let inv: &mut Inventory = if pack { &mut p.pack } else { &mut p.off };
        let Some(s) = inv.get(i) else {
            return Ok(());
        };
        let rest = p.inv.insert(reg, s);
        let inv = if pack { &mut p.pack } else { &mut p.off };
        inv.set(i, rest);
        return Ok(());
    }
    if op.button > 2 {
        return Err(Reject::Invalid("未知按键"));
    }
    let allowed = p
        .cursor
        .0
        .is_none_or(|c| !pack || p.pack_allows(reg, c.item));
    let inv = if pack { &mut p.pack } else { &mut p.off };
    if !allowed {
        // 只许取：空手可取，手里是同种物品时补满。
        if let (Some(c), Some(s)) = (p.cursor.0, inv.get(i)) {
            if c.same_kind(&s) {
                let n = reg.max_stack(c.item).saturating_sub(c.count).min(s.count);
                inv.take_from(i, n);
                p.cursor.0 = Some(c.with_count(c.count + n));
            }
        }
        return Ok(());
    }
    match op.button {
        1 => click_right(reg, inv.slot_mut(i), &mut p.cursor),
        _ => click_left(reg, inv.slot_mut(i), &mut p.cursor),
    }
    Ok(())
}
