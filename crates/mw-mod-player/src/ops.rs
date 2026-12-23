//! 各操作对玩家状态的纯变换，并同时给出守恒账。`check` 与 `apply` 共用。

use crate::inv_ops::run_inv;
use crate::rec::res_key;
use crate::{Op, PlayerCore};
use mw_items::{Inventory, ItemData, ItemRegistry, ItemStack};
use mw_runtime::{Ledger, Place, Reason, Reject, ResKey};

mod cursor;
mod wear;
use cursor::{set_cursor, take_cursor};
use wear::{damage_armor, wear};

fn resolve(reg: &ItemRegistry, key: &ResKey, count: u32) -> Result<ItemStack, Reject> {
    if count == 0 {
        return Err(Reject::Invalid("件数须为正"));
    }
    let item = reg.id(&key.item).ok_or(Reject::Missing)?;
    let data: ItemData = key.data.iter().cloned().collect();
    Ok(ItemStack {
        item,
        count,
        data: reg.intern_data(data),
    })
}

fn count_kind(inv: &Inventory, kind: &ItemStack) -> u64 {
    inv.slots()
        .iter()
        .flatten()
        .filter(|s| s.same_kind(kind))
        .map(|s| u64::from(s.count))
        .sum()
}

/// 从后往前扣除同种物品，返回尚未扣够的件数。
fn take_kind(inv: &mut Inventory, kind: &ItemStack, mut n: u32) -> u32 {
    for i in (0..inv.len()).rev() {
        if n == 0 {
            break;
        }
        if inv.get(i).is_some_and(|s| s.same_kind(kind)) {
            n -= inv.take_from(i, n).map_or(0, |s| s.count);
        }
    }
    n
}

fn give(reg: &ItemRegistry, core: &mut PlayerCore, key: &ResKey, count: u32) -> Result<(), Reject> {
    let stack = resolve(reg, key, count)?;
    let mut trial = core.active().clone();
    if let Some(rest) = trial.give(reg, stack) {
        return Err(Reject::NoSpace {
            key: key.clone(),
            short: rest.count,
        });
    }
    *core.active_mut() = trial;
    Ok(())
}

fn take(reg: &ItemRegistry, core: &mut PlayerCore, key: &ResKey, count: u32) -> Result<(), Reject> {
    let kind = resolve(reg, key, count)?;
    let p = core.active_mut();
    let have = count_kind(&p.inv, &kind) + count_kind(&p.pack, &kind);
    if have < u64::from(count) {
        return Err(Reject::Missing);
    }
    let left = take_kind(&mut p.inv, &kind, count);
    take_kind(&mut p.pack, &kind, left);
    Ok(())
}

fn take_off(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    key: &ResKey,
    count: u32,
) -> Result<(), Reject> {
    let kind = resolve(reg, key, count)?;
    let off = &mut core.active_mut().off;
    if count_kind(off, &kind) < u64::from(count) {
        return Err(Reject::Missing);
    }
    take_kind(off, &kind, count);
    Ok(())
}

fn take_slot(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    slot: u16,
    key: &ResKey,
    count: u32,
) -> Result<(), Reject> {
    let kind = resolve(reg, key, count)?;
    let inv = &mut core.active_mut().inv;
    let i = usize::from(slot);
    if i >= inv.len() {
        return Err(Reject::Invalid("槽位越界"));
    }
    match inv.get(i) {
        Some(s) if s.same_kind(&kind) && s.count >= count => {}
        _ => return Err(Reject::Missing),
    }
    inv.take_from(i, count);
    Ok(())
}

/// 见 [`Op::SwapOne`]。
fn swap_one(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    slot: u16,
    from: &ResKey,
    to: &ResKey,
) -> Result<(), Reject> {
    let i = usize::from(slot);
    let single = core.active().inv.get(i).is_some_and(|s| s.count == 1);
    take_slot(reg, core, slot, from, 1)?;
    if single {
        let new = resolve(reg, to, 1)?;
        core.active_mut().inv.set(i, Some(new));
        Ok(())
    } else {
        give(reg, core, to, 1)
    }
}

/// 在 `core` 上执行操作，返回守恒账。失败时 `core` 可能已部分改动，调用方应传入副本。
pub(crate) fn run_op(
    (reg, recipes): (&ItemRegistry, &mw_items::RecipeRegistry),
    core: &mut PlayerCore,
    player: u64,
    op: &Op,
) -> Result<Ledger, Reject> {
    let mut l = Ledger::default();
    match op {
        Op::Inv(i) => run_inv(reg, core.active_mut(), i)?,
        Op::Clear => {
            let inv = core.active_mut();
            let mut gone: Vec<ItemStack> = inv.cursor.0.take().into_iter().collect();
            for a in 0..crate::diff::AREAS {
                let area = crate::diff::area_mut(inv, a);
                for i in 0..area.len() {
                    gone.extend(area.get(i));
                    area.set(i, None);
                }
            }
            for stack in gone {
                let (key, n) = (res_key(reg, stack), i64::from(stack.count));
                l.push(key.clone(), Place::Inventory(player), -n);
                l.push(key, Place::Burn(Reason::Consume), n);
            }
        }
        Op::Surrender { stacks } => {
            core.active_mut().stow_held(reg);
            for (key, count) in stacks {
                take(reg, core, key, *count)?;
                let n = i64::from(*count);
                l.push(key.clone(), Place::Inventory(player), -n);
                l.push(key.clone(), Place::Burn(Reason::Consume), n);
            }
        }
        Op::Give { key, count } => {
            give(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Mint(Reason::Spawn), -n);
            l.push(key.clone(), Place::Inventory(player), n);
        }
        Op::Exchange {
            slot,
            key,
            returned,
        } => {
            let count =
                u32::try_from(returned.len()).map_err(|_| Reject::Invalid("换回数量过大"))?;
            if let Some(i) = slot {
                take_slot(reg, core, *i, key, count)?;
            } else {
                take(reg, core, key, count)?;
            }
            let n = i64::from(count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
            for k in returned {
                give(reg, core, k, 1)?;
                l.push(k.clone(), Place::Mint(Reason::Spawn), -1);
                l.push(k.clone(), Place::Inventory(player), 1);
            }
        }
        Op::SwapOne { slot, from, to } => {
            swap_one(reg, core, *slot, from, to)?;
            l.push(from.clone(), Place::Inventory(player), -1);
            l.push(from.clone(), Place::Burn(Reason::Consume), 1);
            l.push(to.clone(), Place::Mint(Reason::Spawn), -1);
            l.push(to.clone(), Place::Inventory(player), 1);
        }
        Op::Take { key, count } => {
            take(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::TakeOff { key, count } => {
            take_off(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::TakeCursor { key, count } => {
            take_cursor(reg, core, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::TakeSlot { slot, key, count } => {
            take_slot(reg, core, *slot, key, *count)?;
            let n = i64::from(*count);
            l.push(key.clone(), Place::Inventory(player), -n);
            l.push(key.clone(), Place::Burn(Reason::Consume), n);
        }
        Op::RewriteSlot { slot, from, to } => {
            let i = usize::from(*slot);
            let p = core.active_mut();
            let old = p.inv.get(i).ok_or(Reject::Missing)?;
            if from.item != to.item || res_key(reg, old) != *from || old.count == 0 {
                return Err(Reject::Conflict);
            }
            if to.data.len() > crate::rec::MAX_FIELDS || from == to {
                return Err(Reject::Invalid("物品附加数据过多或未变化"));
            }
            let new = resolve(reg, to, 1)?;
            if res_key(reg, new) != *to {
                return Err(Reject::Invalid("物品附加数据不规范"));
            }
            p.inv.set(i, Some(new));
            if old.count > 1 {
                let rest = ItemStack {
                    count: old.count - 1,
                    ..old
                };
                if let Some(rest) = p.give(reg, rest) {
                    return Err(Reject::NoSpace {
                        key: from.clone(),
                        short: rest.count,
                    });
                }
            }
            l.push(from.clone(), Place::Inventory(player), -1);
            l.push(from.clone(), Place::Burn(Reason::Consume), 1);
            l.push(to.clone(), Place::Mint(Reason::Spawn), -1);
            l.push(to.clone(), Place::Inventory(player), 1);
        }
        Op::Palette { key, button } => {
            return crate::palette_ops::run(reg, core, player, key, *button);
        }
        Op::Craft { dim, mode } => {
            return crate::craft_ops::run(reg, recipes, core, player, (*dim, *mode));
        }
        Op::SetCursor { from, to } => {
            set_cursor(reg, core, from, to)?;
            for (stack, sign) in [(from, -1i64), (to, 1)] {
                if let Some((k, n)) = stack {
                    l.push(k.clone(), Place::Inventory(player), sign * i64::from(*n));
                }
            }
        }
        Op::WearHeld { amount } => return wear(reg, core, player, *amount),
        Op::DamageArmor { raw_damage } => return Ok(damage_armor(reg, core, player, *raw_damage)),
        Op::SwitchMode(m) => core.mode = *m,
        Op::BindRespawn { pos, bed } => {
            if pos.iter().any(|v| !v.is_finite()) {
                return Err(Reject::Invalid("重生点无效"));
            }
            core.respawn = Some(crate::Respawn {
                pos: *pos,
                bed: *bed,
            });
        }
        Op::SetPose(p) => {
            if !p.is_valid() {
                return Err(Reject::Invalid("位姿无效"));
            }
            core.pose = *p;
        }
        Op::AwardXp { amount } => {
            core.progress.award_xp(*amount);
        }
        Op::SpendXp { amount } => {
            if !core.progress.spend_xp(*amount) {
                return Err(Reject::Invalid("历练点数不足"));
            }
        }
        Op::BumpEnchNonce => {
            core.progress.bump_ench_nonce();
        }
    }
    Ok(l)
}
