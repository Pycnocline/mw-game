//! 工具与在身护甲的耐久磨损操作，以及对应守恒账。

use crate::rec::res_key;
use crate::PlayerCore;
use mw_items::armor::ArmorStats;
use mw_items::ItemRegistry;
use mw_runtime::{Ledger, Place, Reason, Reject};

/// 对手持工具扣除 `amount` 点耐久，耗尽则移除。
pub(super) fn wear(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    player: u64,
    amount: u32,
) -> Result<Ledger, Reject> {
    let p = core.active_mut();
    let held = p.held().ok_or(Reject::Missing)?;
    if reg.get(held.item).tool.is_none() || amount == 0 {
        return Err(Reject::Invalid("手持物不是工具或磨损为零"));
    }
    let n = i64::from(held.count);
    let old = res_key(reg, held);
    let mut l = Ledger::default();
    l.push(old.clone(), Place::Inventory(player), -n);
    l.push(old, Place::Burn(Reason::ToolWear), n);
    let sel = p.selected;
    match reg.damage_tool(held, amount) {
        Some(new) => {
            let key = res_key(reg, new);
            l.push(key.clone(), Place::Mint(Reason::ToolWear), -n);
            l.push(key, Place::Inventory(player), n);
            p.inv.set(sel, Some(new));
        }
        None => p.inv.set(sel, None),
    }
    Ok(l)
}

/// 对所有在身护甲按一次受击原始伤害扣除耐久，耗尽则损坏移除。
pub(super) fn damage_armor(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    player: u64,
    raw_damage: u32,
) -> Ledger {
    let wear = ArmorStats::durability_wear(raw_damage);
    let mut l = Ledger::default();
    if wear == 0 {
        return l;
    }
    let p = core.active_mut();
    for slot in 0..p.armor.len() {
        let Some(stack) = p.armor.get(slot) else {
            continue;
        };
        if reg.get(stack.item).armor.is_none() {
            continue;
        }
        let n = i64::from(stack.count);
        let old = res_key(reg, stack);
        l.push(old.clone(), Place::Inventory(player), -n);
        l.push(old, Place::Burn(Reason::ToolWear), n);
        match reg.damage_armor(stack, wear) {
            Some(new) => {
                let key = res_key(reg, new);
                l.push(key.clone(), Place::Mint(Reason::ToolWear), -n);
                l.push(key, Place::Inventory(player), n);
                p.armor.set(slot, Some(new));
            }
            None => p.armor.set(slot, None),
        }
    }
    l
}
