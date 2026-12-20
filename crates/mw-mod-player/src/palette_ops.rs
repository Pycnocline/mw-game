//! 创造物品栏的取物：只有创造模式能用，物品凭空来去，账里记成生成与消耗。
//! 规则与单机界面的创造页一致：左键拿满一组（光标上有东西就清掉）、中键取满、右键一件一件加、
//! Shift+左键放进背包、垃圾格清掉光标。

use crate::Mode;
use crate::PlayerCore;
use mw_items::{ItemRegistry, ItemStack};
use mw_runtime::{Ledger, Place, Reason, Reject, ResKey};

/// 左键：光标空就取满一组，不空就清掉。
pub(crate) const LEFT: u8 = 0;
/// 右键：光标上同种物品加一件，否则换成一件。
pub(crate) const RIGHT: u8 = 1;
/// Shift+左键：整组放进背包，放不下的不放。
pub(crate) const GIVE: u8 = 2;
/// 垃圾格：清掉光标。
pub(crate) const TRASH: u8 = 3;
/// 中键：取满一组，光标上原有的被替换。
pub(crate) const FILL: u8 = 4;

fn stack(reg: &ItemRegistry, key: &ResKey, n: u32) -> Result<ItemStack, Reject> {
    let item = reg.id(&key.item).ok_or(Reject::Missing)?;
    let data = reg.intern_data(key.data.iter().cloned().collect());
    Ok(ItemStack {
        item,
        count: n,
        data,
    })
}

fn row(l: &mut Ledger, reg: &ItemRegistry, player: u64, s: ItemStack, add: bool) {
    let key = crate::rec::res_key(reg, s);
    let n = i64::from(s.count);
    if add {
        l.push(key.clone(), Place::Mint(Reason::Spawn), -n);
        l.push(key, Place::Inventory(player), n);
    } else {
        l.push(key.clone(), Place::Inventory(player), -n);
        l.push(key, Place::Burn(Reason::Consume), n);
    }
}

pub(crate) fn run(
    reg: &ItemRegistry,
    core: &mut PlayerCore,
    player: u64,
    key: &ResKey,
    button: u8,
) -> Result<Ledger, Reject> {
    if core.mode != Mode::Creative {
        return Err(Reject::Invalid("只有创造模式能用物品栏取物"));
    }
    let p = core.active_mut();
    let mut l = Ledger::default();
    let old = p.cursor.0;
    let new = match button {
        TRASH => None,
        LEFT | RIGHT | FILL | GIVE => {
            let one = stack(reg, key, 1)?;
            let full = one.with_count(reg.max_stack(one.item));
            match button {
                LEFT => old.is_none().then_some(full),
                FILL => Some(full),
                RIGHT => {
                    let have = old.filter(|c| c.item == one.item).map_or(0, |c| c.count);
                    Some(one.with_count((have + 1).min(full.count)))
                }
                _ => {
                    let mut trial = p.clone();
                    let rest = trial.give(reg, full).map_or(0, |r| r.count);
                    *p = trial;
                    let put = full.count - rest;
                    if put > 0 {
                        row(&mut l, reg, player, full.with_count(put), true);
                    }
                    return Ok(l);
                }
            }
        }
        _ => return Err(Reject::Invalid("未知取物操作")),
    };
    if let Some(o) = old {
        row(&mut l, reg, player, o, false);
    }
    if let Some(n) = new {
        row(&mut l, reg, player, n, true);
    }
    p.cursor.0 = new;
    Ok(l)
}
