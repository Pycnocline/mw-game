//! 拾取：玩家（距离、按实际容纳量部分或整堆入包）→ 掉落（按编号取走相同件数）。

use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::reach::check_pickup;
use crate::Part;
use mw_mod_drops::{DropsDomain, Intent as DropsIntent};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Reject, ResKey};

fn room_for(views: &BaseViews<'_>, player: u64, key: &ResKey) -> u32 {
    let Some(core) = views.player.core(player) else {
        return 0;
    };
    let reg = views.player.registry();
    let Some(item) = reg.id(&key.item) else {
        return 0;
    };
    let max = reg.max_stack(item);
    let data = if key.data.is_empty() {
        None
    } else {
        let map: mw_items::ItemData = key.data.iter().cloned().collect();
        reg.intern_data(map)
    };
    core.active()
        .inv
        .slots()
        .iter()
        .map(|slot| match slot {
            None => max,
            Some(s) if s.item == item && s.data == data => max.saturating_sub(s.count),
            Some(_) => 0,
        })
        .fold(0u32, u32::saturating_add)
}

pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    drop_id: u64,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let pile = views.drops.get(drop_id).ok_or(Reject::Missing)?;
    let feet = views.feet(player).ok_or(Reject::Missing)?;
    check_pickup(feet, pile.pos)?;
    let fit = room_for(views, player, &pile.key);
    // 放不下任何一件时沿用整堆数量交给玩家域，返回标准的 `Reject::NoSpace`。
    let take = if fit == 0 {
        pile.count
    } else {
        pile.count.min(fit)
    };
    let give = Op::Give {
        key: pile.key,
        count: take,
    };
    player_part(views, player, vec![(give, Book::Transfer)], plans)
}

pub(crate) fn check_drops(
    views: &BaseViews<'_>,
    drop_id: u64,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let take = plans
        .player
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .find_map(|p| match &p.op {
            Op::Give { count, .. } => Some(*count),
            _ => None,
        })
        .unwrap_or(u32::MAX);
    let intent = DropsIntent::Take {
        id: drop_id,
        max: take,
        expect: None,
    };
    let checked = DropsDomain::check(views.drops, &intent)?;
    plans.drops = Some(checked.plan.clone());
    Ok(Part::of::<DropsDomain>(&checked))
}
