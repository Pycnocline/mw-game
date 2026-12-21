//! 背包点选与箱包互转。箱包互转的 `kind`：0 取出整份、1 放入手持、
//! 2 左键点选箱格、3 右键点选箱格、4 从光标放下 `count` 件（与光标交互用同一套规则）、
//! 5 整格移进箱子（见 `quick`）。

use crate::base::cursor::{click, Button, Click};
use crate::base::player_ops::{player_part, Book};
use crate::base::quick;
use crate::base::{BasePlans, BaseViews};
use crate::{ContainerOp, InvOp, Part};
use mw_mod_containers::{ContainersDomain, Dir, Intent as BoxIntent};
use mw_mod_player::{InvKind, InvOp as PlayerInvOp, Op};
use mw_runtime::action::{Domain, Reject, ResKey};

/// 背包操作种类：0 点选、1 拖放、2 快速移动、3 选中格、4 副手/收纳包/升级槽/背部槽/合成格点选、5 整理、6 切换锁定、7 合成格退回背包、8 从光标向一格放下若干件。
fn kind_of(code: u8) -> Result<InvKind, Reject> {
    match code {
        0 => Ok(InvKind::Click),
        1 => Ok(InvKind::Drag),
        2 => Ok(InvKind::QuickMove),
        3 => Ok(InvKind::Select),
        4 => Ok(InvKind::Section),
        5 => Ok(InvKind::Sort),
        6 => Ok(InvKind::Lock),
        7 => Ok(InvKind::GridClear),
        8 => Ok(InvKind::Place),
        _ => Err(Reject::Invalid("未知背包操作")),
    }
}

/// 创造物品栏取物：`item` 是物品表序号，`button` 见 `Op::Palette`。
pub(crate) fn check_palette(
    views: &BaseViews<'_>,
    player: u64,
    item: u32,
    button: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let reg = views.player.registry();
    // 垃圾格不指物品；其余按物品表序号取键，越界拒绝。
    let key = if button == 3 {
        ResKey::plain("")
    } else if (item as usize) < reg.len() {
        ResKey::plain(&reg.get(mw_items::ItemId(item)).key)
    } else {
        return Err(Reject::Invalid("物品序号无效"));
    };
    let palette = Op::Palette { key, button };
    player_part(views, player, vec![(palette, Book::Keep)], plans)
}

/// 合成格取成品：`dim` 为格边长，`mode` 见 `Op::Craft`。
pub(crate) fn check_craft(
    views: &BaseViews<'_>,
    player: u64,
    (dim, mode): (u8, u8),
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    player_part(
        views,
        player,
        vec![(Op::Craft { dim, mode }, Book::Keep)],
        plans,
    )
}

pub(crate) fn check_inv(
    views: &BaseViews<'_>,
    player: u64,
    op: &InvOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let inner = Op::Inv(PlayerInvOp {
        kind: kind_of(op.kind)?,
        slot: op.slot,
        slot2: op.slot2,
        button: op.button,
    });
    player_part(views, player, vec![(inner, Book::Keep)], plans)
}

/// 转移方向与物品键。种类 0：取出，物品为容器该槽内的物品；
/// 种类 1：放入，物品为玩家主手所持，放入容器的 `slot` 槽。
fn resolve(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    op: &ContainerOp,
) -> Result<(Dir, ResKey), Reject> {
    match op.kind {
        0 => {
            let chest = views.containers.chest(pos).ok_or(Reject::Missing)?;
            let slot = chest
                .keyed()
                .into_iter()
                .nth(op.slot as usize)
                .ok_or(Reject::Invalid("槽位越界"))?;
            let (key, _) = slot.ok_or(Reject::Invalid("槽为空"))?;
            Ok((Dir::ToPlayer, key))
        }
        1 => {
            let held = views.held(player).ok_or(Reject::Missing)?;
            if op.count > held.count {
                return Err(Reject::Invalid("数量超过手持数量"));
            }
            let key = crate::base::keys::res_key(views.player.registry(), held);
            Ok((Dir::FromPlayer, key))
        }
        _ => Err(Reject::Invalid("未知转移方式")),
    }
}

/// 光标点选：箱格与光标各算一次结果，两侧分别核对。
fn cursor_click(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    op: &ContainerOp,
) -> Result<Click, Reject> {
    let button = match op.kind {
        2 => Button::Left,
        3 => Button::Right,
        _ => Button::Place(op.count),
    };
    let chest = views.containers.chest(pos).ok_or(Reject::Missing)?;
    let slot = chest
        .keyed()
        .into_iter()
        .nth(op.slot as usize)
        .ok_or(Reject::Invalid("槽位越界"))?;
    let reg = views.player.registry();
    let cursor = views
        .player
        .core(player)
        .ok_or(Reject::Missing)?
        .active()
        .cursor
        .0
        .map(|s| (crate::base::keys::res_key(reg, s), s.count));
    let cap = |k: &ResKey| {
        views
            .containers
            .max_stack(&k.item)
            .ok_or(Reject::Invalid("物品未登记"))
    };
    click(&slot, &cursor, button, &cap, chest.slot_cap())
}

pub(crate) fn check_boxes(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    if op.kind == quick::QUICK_IN {
        return quick::check_boxes(views, player, pos, op, plans);
    }
    if op.kind >= 2 {
        let c = cursor_click(views, player, pos, op)?;
        let intent = BoxIntent::Swap {
            pos,
            slot: u32::from(op.slot),
            from: c.slot_from,
            to: c.slot_to,
            expect: None,
        };
        let checked = ContainersDomain::check(views.containers, &intent)?;
        plans.containers = Some(checked.plan.clone());
        return Ok(Part::of::<ContainersDomain>(&checked));
    }
    let (dir, key) = resolve(views, player, pos, op)?;
    let intent = BoxIntent::Transfer {
        pos,
        slot: u32::from(op.slot),
        count: op.count,
        dir,
        key,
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
    if op.kind == quick::QUICK_IN {
        return quick::check_transfer(views, player, pos, op, plans);
    }
    if op.kind >= 2 {
        let c = cursor_click(views, player, pos, op)?;
        let set = Op::SetCursor {
            from: c.cur_from,
            to: c.cur_to,
        };
        return player_part(views, player, vec![(set, Book::Transfer)], plans);
    }
    let (dir, key) = resolve(views, player, pos, op)?;
    let count = op.count;
    let inner = match dir {
        Dir::ToPlayer => Op::Give { key, count },
        Dir::FromPlayer => Op::Take { key, count },
    };
    player_part(views, player, vec![(inner, Book::Transfer)], plans)
}
