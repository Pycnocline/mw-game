//! 箱罐的归属和锁操作。锁本身在背包和设备之间搬运，不放进容器的普通槽。

use super::player_ops::{player_part, Book};
use super::{BasePlans, BaseViews};
use crate::{ContainerOp, Part};
use mw_mod_containers::{lock_slots, Access, CONTAINERS_ID};
use mw_mod_player::Op;
use mw_runtime::action::{Ledger, Pin, Place, Reject, ResKey, Scope, ScopeKey};

/// 锁操作的线上编码。slot 必须为 0，count 为目标编号，安装和取下时为 1。
pub const INSTALL: u8 = 30;
/// 授权玩家。
pub const GRANT_PLAYER: u8 = 31;
/// 撤销玩家。
pub const REVOKE_PLAYER: u8 = 32;
/// 授权设备。1 至 6 对应 +X、-X、+Y、-Y、+Z、-Z，7 为内置排出器。
pub const GRANT_DEVICE: u8 = 33;
/// 撤销设备。
pub const REVOKE_DEVICE: u8 = 34;
/// 拆下锁并收回背包。
pub const UNINSTALL: u8 = 35;

const KEY: &str = "container_lock";

fn part(v: &BaseViews<'_>, pos: [i32; 3]) -> Part {
    let pin = Pin {
        scope: Scope {
            domain: CONTAINERS_ID,
            key: ScopeKey::Block(pos),
        },
        rev: v.containers.rev(pos),
    };
    Part {
        domain: CONTAINERS_ID,
        reads: vec![pin],
        writes: vec![pin],
        ledger: Ledger::default(),
    }
}

pub(super) fn place(v: &BaseViews<'_>, who: u64, plans: &mut BasePlans) -> Result<Part, Reject> {
    let &(pos, block) = plans
        .terrain
        .as_ref()
        .and_then(|p| p.sets.first())
        .ok_or(Reject::Missing)?;
    if v.containers.access(pos).is_some() {
        return Err(Reject::Conflict);
    }
    if v.terrain
        .break_spec(block)
        .is_some_and(|s| lock_slots(&s.name).is_some())
    {
        plans.access = Some((pos, Some(Access::placed(who))));
        return Ok(part(v, pos));
    }
    Ok(Part {
        domain: CONTAINERS_ID,
        reads: vec![],
        writes: vec![],
        ledger: Ledger::default(),
    })
}

pub(super) fn remove(
    v: &BaseViews<'_>,
    pos: [i32; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let pos = mw_mod_terrain::home(v.terrain, pos);
    let mut result = super::brk::check_containers(v, pos, plans)?;
    if v.containers.access(pos).is_some() {
        plans.access = Some((pos, None));
        if result.writes.is_empty() {
            result = part(v, pos);
        }
    }
    Ok(result)
}

pub(super) fn change(
    v: &BaseViews<'_>,
    who: u64,
    pos: [i32; 3],
    op: &ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let mut access = v.containers.access(pos).ok_or(Reject::Missing)?.clone();
    let block = v.terrain.block(pos).ok_or(Reject::Missing)?;
    if op.slot != 0
        || v.terrain
            .break_spec(block)
            .and_then(|s| lock_slots(&s.name))
            .is_none()
    {
        return Err(Reject::Invalid("不是可加锁的箱罐"));
    }
    let mut result = part(v, pos);
    let changed = match op.kind {
        INSTALL | UNINSTALL if op.count == 1 => {
            let mounting = op.kind == INSTALL;
            result.ledger.push(
                ResKey::plain(KEY),
                Place::Machine(pos),
                if mounting { 1 } else { -1 },
            );
            access.install(who, mounting)
        }
        GRANT_PLAYER | REVOKE_PLAYER => access.edit(who, false, op.count, op.kind == GRANT_PLAYER),
        GRANT_DEVICE | REVOKE_DEVICE => access.edit(who, true, op.count, op.kind == GRANT_DEVICE),
        _ => false,
    };
    if !changed {
        return Err(Reject::Invalid("容器锁操作被拒绝"));
    }
    plans.access = Some((pos, Some(access)));
    Ok(result)
}

pub(super) fn player(
    v: &BaseViews<'_>,
    who: u64,
    kind: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let key = ResKey::plain(KEY);
    let ops = match kind {
        INSTALL => vec![(Op::Take { key, count: 1 }, Book::Transfer)],
        UNINSTALL => vec![(Op::Give { key, count: 1 }, Book::Transfer)],
        _ => vec![],
    };
    player_part(v, who, ops, plans)
}
