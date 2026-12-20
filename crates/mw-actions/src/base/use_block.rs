//! 使用方块：玩家（手持方块扣 1）→ 地形（放置）。

use crate::base::player_ops::{player_part, Book};
use crate::base::tools::held_block;
use crate::base::{BasePlans, BaseViews};
use crate::Part;
use mw_mod_player::Op;
use mw_mod_terrain::{Intent as TerrainIntent, TerrainDomain};
use mw_runtime::action::{Domain, Reject};

/// 面编号对应的外法线，见模块说明。
pub(crate) fn offset(pos: [i32; 3], face: u8) -> Result<[i32; 3], Reject> {
    let (axis, step) = match face {
        0 => (0, 1),
        1 => (0, -1),
        2 => (1, 1),
        3 => (1, -1),
        4 => (2, 1),
        5 => (2, -1),
        _ => return Err(Reject::Invalid("面编号无效")),
    };
    let mut out = pos;
    out[axis] = out[axis]
        .checked_add(step)
        .ok_or(Reject::Invalid("坐标越界"))?;
    Ok(out)
}

pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    hand: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (_, key) = held_block(views, player, hand)?;
    let take = Op::Take { key, count: 1 };
    player_part(views, player, vec![(take, Book::Keep)], plans)
}

pub(crate) fn check_terrain(
    views: &BaseViews<'_>,
    player: u64,
    target: [i32; 3],
    hand: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let (block, _) = held_block(views, player, hand)?;
    let intent = TerrainIntent::Place {
        pos: target,
        block,
        expect: None,
    };
    let checked = TerrainDomain::check(views.terrain, &intent)?;
    plans.terrain = Some(checked.plan.clone());
    Ok(Part::of::<TerrainDomain>(&checked))
}
