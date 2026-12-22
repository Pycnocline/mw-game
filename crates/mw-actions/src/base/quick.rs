//! 窗口里整格移进箱子（Shift 加点击背包格）。种类 5：`slot` 是主背包格序号，
//! `count` 是界面看到的件数上限。实际件数取背包格现有数、`count` 与箱子放得下的最小值，
//! 放不下的留在原格。箱子一侧用“放入”，先补同种未满格再填空格，与背包的移动规则一致。

use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::{ContainerOp, Part};
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Reject, ResKey};

/// 种类编号。
pub(crate) const QUICK_IN: u8 = 5;

/// 要移动的物品键与件数。
fn plan(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    op: &ContainerOp,
) -> Result<(ResKey, u32), Reject> {
    let reg = views.player.registry();
    let stack = views
        .player
        .core(player)
        .ok_or(Reject::Missing)?
        .active()
        .inv
        .get(usize::from(op.slot))
        .ok_or(Reject::Missing)?;
    let key = res_key(reg, stack);
    let chest = views.containers.chest(pos).ok_or(Reject::Missing)?;
    let top = views
        .containers
        .max_stack(&key.item)
        .ok_or(Reject::Invalid("物品未登记"))?;
    let room_cap = chest.slot_cap().unwrap_or(top);
    let room: u64 = chest
        .keyed()
        .into_iter()
        .map(|c| match c {
            None => u64::from(room_cap),
            Some((k, n)) if k == key => u64::from(room_cap.saturating_sub(n)),
            Some(_) => 0,
        })
        .sum();
    // 换算抽屉里整格放大件按整件算。
    let room = mw_mod_containers::large_room(chest, views.containers.pairs(), &key)
        .map_or(room, u64::from);
    let want = stack.count.min(op.count.max(1));
    let n = u32::try_from(u64::from(want).min(room)).unwrap_or(want);
    if n == 0 {
        return Err(Reject::NoSpace { key, short: want });
    }
    Ok((key, n))
}

pub(crate) fn check_boxes(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (key, n) = plan(views, player, pos, op)?;
    let intent = BoxIntent::Put {
        pos,
        stacks: vec![(key, n)],
        expect: None,
    };
    let checked = ContainersDomain::check(views.containers, &intent)?;
    plans.containers = Some(checked.plan.clone());
    Ok(Part::of::<ContainersDomain>(&checked))
}

pub(crate) fn check_transfer(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (key, count) = plan(views, player, pos, op)?;
    let take = Op::TakeSlot {
        slot: op.slot,
        key,
        count,
    };
    player_part(views, player, vec![(take, Book::Transfer)], plans)
}
