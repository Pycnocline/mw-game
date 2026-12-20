//! 进食：饮食（核对能吃）→ 玩家（扣 1 件，`Burn(Consume)`）。任一步拒绝都不扣料。
//!
//! 玩家域按物品键从背包后部往前扣同种一件，不一定是 `slot` 那一格；
//! `slot` 只决定吃的是什么。

use super::{LifePlans, LifeViews};
use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::Part;
use mw_mod_diet::{DietDomain, Intent, Op as DietOp};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Reject, ResKey};

fn food(v: &LifeViews<'_>, player: u64, slot: u16) -> Result<ResKey, Reject> {
    let core = v.base.player.core(player).ok_or(Reject::Missing)?;
    let stack = core
        .active()
        .inv
        .get(usize::from(slot))
        .ok_or(Reject::Missing)?;
    Ok(res_key(v.base.player.registry(), stack))
}

pub(crate) fn check_diet(
    v: &LifeViews<'_>,
    player: u64,
    slot: u16,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let intent = Intent {
        player,
        expect_rev: None,
        op: DietOp::Eat {
            food: food(v, player, slot)?,
        },
    };
    let checked = DietDomain::check(v.diet, &intent)?;
    plans.diet.push(checked.plan.clone());
    Ok(Part::of::<DietDomain>(&checked))
}

pub(crate) fn check_player(
    v: &LifeViews<'_>,
    player: u64,
    slot: u16,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let take = Op::Take {
        key: food(v, player, slot)?,
        count: 1,
    };
    player_part(&v.base, player, vec![(take, Book::Keep)], &mut plans.base)
}
