//! 拾取：玩家（距离、整堆入包）→ 掉落（按编号取走）。

use crate::base::player_ops::{player_part, Book};
use crate::base::{BasePlans, BaseViews};
use crate::reach::check_pickup;
use crate::Part;
use mw_mod_drops::{DropsDomain, Intent as DropsIntent};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Reject};

pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    drop_id: u64,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let pile = views.drops.get(drop_id).ok_or(Reject::Missing)?;
    let feet = views.feet(player).ok_or(Reject::Missing)?;
    check_pickup(feet, pile.pos)?;
    let give = Op::Give {
        key: pile.key,
        count: pile.count,
    };
    player_part(views, player, vec![(give, Book::Transfer)], plans)
}

pub(crate) fn check_drops(
    views: &BaseViews<'_>,
    drop_id: u64,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    // 整堆取走：放不下背包时玩家一侧已整条拒绝，不会只取一部分。
    let intent = DropsIntent::Take {
        id: drop_id,
        max: u32::MAX,
        expect: None,
    };
    let checked = DropsDomain::check(views.drops, &intent)?;
    plans.drops = Some(checked.plan.clone());
    Ok(Part::of::<DropsDomain>(&checked))
}
