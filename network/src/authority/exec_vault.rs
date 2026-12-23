//! 库网写命令：下单、撤单、从网络取到背包、从背包存进网络。
//!
//! 与工厂窗口命令同一套顺序：先核对，写交接日志，再提交；提交不成作废日志并整条拒绝。
//! 存取的一条日志含玩家域与库网两部分。回执的修订是提交后的库网修订。

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_journal::Handoff;
use mw_mod_player::{Op, PlayerStage};
use mw_runtime::action::ResKey;
use mw_session::{Digest, OpId, PlayerId};
use mw_vault_host::VAULT_CURSOR;
use mw_vault_host::{BagMove, Carried, GearOp, VaultOp};

/// 已通过票据与会话准入的库网命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_vault_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match run(st, ticket, who, cmd, now) {
        Ok(receipt) => {
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(_) => {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, op, digest): (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Vault { pos, op: action } = cmd else {
        bail!("not a vault command");
    };
    if !st.chests.containers.locks.allows(*pos, player.0) {
        bail!("容器已上锁");
    }
    st.ensure_player(player, ticket, now)?;
    if matches!(action, VaultOp::CutFace { .. }) {
        may_cut(st, ticket, player, *pos)?;
    }
    if !super::vault_reach::reaches(st, player, *pos) {
        bail!("终端够不着");
    }
    // 经随身终端动货要有电，做成了才扣。
    let remote = matches!(action, VaultOp::Take { .. } | VaultOp::Put { .. })
        && super::vault_reach::only_by_pocket(st, player, *pos);
    if remote
        && !st
            .factory
            .as_ref()
            .is_some_and(|f| f.vault_charged(player.0))
    {
        bail!("随身终端没电了，到终端跟前右键一次充满");
    }
    let action = &fill_carried(st, player, action)?;
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if !host.vault_ready(*pos, action) {
        bail!("终端不在线");
    }
    let player_stage = bag_stage(st, player, *pos, action)?;
    // 存取可能有一部分落在外接口旁的箱子里，库网只做盘里那部分。
    let (disks, boxes) = super::exec_vault_boxes::split(st, *pos, action)?;
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: st.factory.as_ref().map_or(0, |f| f.vault_rev()) + u64::from(disks.is_some()),
        placements: 0,
    };
    let mut parts = Vec::new();
    if let Some(stage) = &player_stage {
        parts.extend(st.player_part(player, stage));
    }
    parts.extend(disks.as_ref().and_then(|op| st.vault_part(*pos, op)));
    parts.extend(boxes.as_ref().and_then(|b| st.chest_part(b)));
    let logged = st.log_parts(
        Ledger::Command,
        (player, op, now, digest),
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if disks.is_some_and(|op| !host.vault_apply(*pos, &op)) {
        st.void_logged(logged, player, op, now);
        bail!("库网拒绝了这个操作");
    }
    if let Some(boxes) = boxes {
        st.chests.commit(boxes, st.world.now_ms());
    }
    if let Some(stage) = player_stage {
        st.players.commit_stage(stage, st.world.now_ms());
    }
    if let (true, Some(f)) = (remote, st.factory.as_mut()) {
        f.vault_spend(player.0);
    }
    if let VaultOp::CutFace { .. } = action {
        let cut = st.factory.as_ref().is_some_and(|f| f.vault_cut(*pos) != 0);
        let line = if cut {
            "已断开这一面"
        } else {
            "已接回这一面"
        };
        st.chat.tell(player, line.into())?;
    }
    Ok(receipt)
}

/// 断面是改动世界里的线缆：要拿着库网扳手，并且这里许他改。
fn may_cut(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    pos: [i32; 3],
) -> Result<()> {
    let held = st.players.core(player).and_then(|c| c.active().held());
    let wrench =
        held.is_some_and(|h| st.players.registry().get(h.item).key == mw_vault_host::tools::WRENCH);
    anyhow::ensure!(wrench, "要拿着库网扳手");
    let chunk = super::command::chunk_of_block(&pos);
    st.grants
        .can_edit(ticket, chunk)
        .ok_or_else(|| anyhow!("chunk access denied"))?;
    anyhow::ensure!(st.claims_allow_edit(player, pos), "claim permission denied");
    // 刚放下的线缆要先收进工厂镜像。
    st.sync_factory()
}

fn key(c: Carried) -> ResKey {
    ResKey::new(c.item, c.data)
}

/// 一件进、一件出合成一次背包操作，这样腾出的格子能接住换回来的东西。
/// 只收不交时逐件发放（机柜里拆下的服务器有好几件）。
fn gear_ops(moved: BagMove) -> Vec<Op> {
    let BagMove { take, mut give } = moved;
    let Some((slot, take)) = take else {
        return give
            .into_iter()
            .map(|c| Op::Give {
                key: key(c),
                count: 1,
            })
            .collect();
    };
    vec![match give.pop() {
        Some(back) => Op::Exchange {
            slot: Some(slot),
            key: key(take),
            returned: vec![key(back)],
        },
        None => Op::TakeSlot {
            slot,
            key: key(take),
            count: 1,
        },
    }]
}

/// 插盘、放卡和点机柜：物品内容以服务端背包那一格为准，客户端给的一概不用。
fn fill_carried(st: &AuthorityState, player: PlayerId, action: &VaultOp) -> Result<VaultOp> {
    let mut out = action.clone();
    let (slot, to) = match &mut out {
        VaultOp::Gear(GearOp::RackInsert { slot, disk, .. }) => (*slot, disk),
        VaultOp::Gear(GearOp::CardInsert { slot, stack, .. }) => (*slot, stack),
        VaultOp::Gear(GearOp::CabinetClick { slot, part, .. }) => {
            // 空格就是空手。
            let held = slot.and_then(|s| st.players.held_in(player, s));
            if held.is_none() {
                *slot = None;
            }
            *part = held.unwrap_or_default();
            return Ok(out);
        }
        _ => return Ok(out),
    };
    *to = st
        .players
        .held_in(player, slot)
        .ok_or_else(|| anyhow!("那一格是空的"))?;
    Ok(out)
}

/// 存取时背包一侧的差量；订单操作不动背包。放不下、格里不是这种物品或数量不够都拒绝。
/// 只认不带附加数据的物品：网络按种类记数，带数据的（盘、卡、用过的工具）存进去会丢内容。
fn bag_stage(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [i32; 3],
    action: &VaultOp,
) -> Result<Option<PlayerStage>> {
    let plain = |item: &str| ResKey {
        item: item.to_owned(),
        data: Vec::new(),
    };
    let op = match action {
        VaultOp::Take { item, qty } => Op::Give {
            key: plain(item),
            count: *qty,
        },
        VaultOp::Put { slot, item, qty } if *slot == VAULT_CURSOR => Op::TakeCursor {
            key: plain(item),
            count: *qty,
        },
        VaultOp::Put { slot, item, qty } => Op::TakeSlot {
            slot: *slot,
            key: plain(item),
            count: *qty,
        },
        VaultOp::Draw { .. } => bail!("成批取料只由工程单位发起"),
        VaultOp::OrderStart { .. }
        | VaultOp::OrderCancel { .. }
        | VaultOp::Keep { .. }
        | VaultOp::CutFace { .. } => return Ok(None),
        VaultOp::Gear(gear) => {
            let host = st
                .factory
                .as_mut()
                .ok_or_else(|| anyhow!("no factory line"))?;
            let moved = host
                .vault_gear_bag(pos, gear)
                .ok_or_else(|| anyhow!("做不了这个操作"))?;
            let ops = gear_ops(moved);
            if ops.is_empty() {
                return Ok(None);
            }
            return st.players.plan_all(player, ops).map(Some);
        }
    };
    st.players.plan(player, op, None).map(Some)
}
