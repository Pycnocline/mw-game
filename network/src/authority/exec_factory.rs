//! 工厂窗口命令：放入机器、加燃料、取走成品。规则在 `mw_actions::factory`，与单机同一份。
//!
//! 提交与容器命令一致：先写交接日志（玩家域与工厂域各一部分），再提交工厂域（落不下则
//! 作废日志并整条拒绝），最后提交玩家域。回执的修订是提交后的工厂域修订。
//! 被拒时把“未执行”封存在原操作号下，同号重放仍被拒，不会再次搬运。

use super::act_terrain::LocalTerrain;
use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseViews;
use mw_actions::factory::{run_factory, FactoryRequest, FactoryStages, FactoryViews};
use mw_actions::Outcome;
use mw_journal::Handoff;
use mw_mod_factory::{FactoryOp, Kind, FACTORY_ID};
use mw_runtime::action::{Pin, Scope};
use mw_session::{Digest, OpId, PlayerId};

/// 触达与视线核对用的地形范围：机器坐标四周各这么多格，覆盖玩家触达距离。
const REACH_PAD: i32 = 8;

/// 已通过票据与会话准入的工厂窗口命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_factory_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let outcome = match plan(st, ticket, (player, op), cmd, now) {
        Ok(outcome) => outcome,
        Err(_) => return reject(st, who, now),
    };
    // 换档还要改世界里的方块，提交顺序不同。
    let commit = match super::exec_upgrade::is_upgrade(cmd) {
        true => super::exec_upgrade::commit,
        false => commit,
    };
    match commit(st, (player, op, now, digest), cmd, outcome) {
        Ok(receipt) => {
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(_) => reject(st, who, now),
    }
}

fn reject(
    st: &mut AuthorityState,
    (player, op, digest): (PlayerId, OpId, Digest),
    now: u64,
) -> Result<CommandReceipt> {
    let saved = st.seal_not_executed(player, op, digest, now);
    st.sessions.disconnected(player, now);
    saved?;
    Err(crate::RequestError::Rejected.into())
}

fn plan(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, op): (PlayerId, OpId),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<Outcome<FactoryStages>> {
    let AuthorityCommand::Factory {
        pos,
        kind,
        item,
        count,
        expect_rev,
    } = cmd
    else {
        bail!("not a factory command");
    };
    if !st.chests.containers.locks.allows(*pos, player.0) {
        bail!("容器已上锁");
    }
    let kind = Kind::from_code(*kind).ok_or_else(|| anyhow!("unknown factory kind"))?;
    st.ensure_player(player, ticket, now)?;
    if kind == Kind::Upgrade {
        super::exec_upgrade::admit(st, ticket, player, cmd)?;
    }
    // 载具上的机器记在口袋坐标，触达换成载具里的格子核对。换档要改地上的方块，不收。
    let seat = match cmd.in_craft() {
        true => Some(super::exec_pocket::within(st, player, *pos)?),
        false => None,
    };
    if seat.is_some() && (kind == Kind::Upgrade || item.contains("freq:")) {
        bail!("载具上还不能这样操作");
    }
    let snap = match seat {
        Some((cell, feet)) => st
            .players
            .snap(player, Some(super::exec_pocket::closer(feet, cell))),
        None => st.players.snap_pose(player, st.player_pose(player)),
    };
    let host = st
        .factory
        .as_ref()
        .ok_or_else(|| anyhow!("no factory line"))?;
    let terrain = if let Some((cell, _)) = seat {
        let space = st.decks.pocket_space(*pos);
        let space = space.ok_or_else(|| anyhow!("载具不在了"))?;
        LocalTerrain::of_space(space, &st.block_table, cell, cell)
    } else if mw_actions::factory::without_terrain(kind, *pos, item) {
        LocalTerrain::empty(&st.block_table)
    } else {
        LocalTerrain::gather(
            st.world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .ok_or_else(|| anyhow!("terrain unavailable"))?
                .1,
            &st.block_table,
            &st.chunk_revs,
            pos.map(|c| c.saturating_sub(REACH_PAD)),
            pos.map(|c| c.saturating_add(REACH_PAD)),
        )
    };
    let boxes = st.chests.snap(&[]);
    let drops = super::exec_throw::SpawnView::new(st);
    let view = host.view();
    let views = FactoryViews {
        base: BaseViews {
            player: &snap,
            terrain: &terrain,
            containers: &boxes,
            drops: &drops,
            gate: &mw_runtime::action::OpenGate,
        },
        factory: &view,
        seat: seat.map(|(cell, _)| cell),
    };
    let expect = if *expect_rev == 0 {
        Vec::new()
    } else {
        vec![Pin {
            scope: Scope::whole(FACTORY_ID),
            rev: *expect_rev,
        }]
    };
    let req = FactoryRequest {
        player: player.0,
        op: op.0,
        now_ms: st.world.now_ms(),
        seq: op.0,
        action: FactoryOp {
            kind,
            pos: *pos,
            item: item.clone(),
            n: *count,
        },
        expect,
    };
    run_factory(&views, &req).map_err(|r| anyhow!("rejected: {r:?}"))
}

/// 先日志，再工厂域，最后玩家域。
fn commit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    outcome: Outcome<FactoryStages>,
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let FactoryStages {
        base,
        factory: factory_stage,
    } = outcome.stages;
    let player_stage = base.player;
    let host = st
        .factory
        .as_ref()
        .ok_or_else(|| anyhow!("no factory line"))?;
    let mut receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: host.rev() + u64::from(!factory_stage.ops().is_empty()),
        placements: 0,
    };
    let mut parts = Vec::new();
    parts.extend(st.player_part(player, &player_stage));
    parts.extend(st.factory_part(&factory_stage));
    if parts.is_empty() {
        bail!("empty outcome");
    }
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if let Err(e) = host.commit(&factory_stage) {
        st.void_logged(logged, player, op, now);
        return Err(e);
    }
    debug_assert_eq!(host.rev(), receipt.revision);
    // 使用方块的结果提示：编码借回执里工厂命令用不到的 `placements` 带给客户端。
    // 日志里存的回执不带它，同一操作重发时只是没有提示。
    if matches!(cmd, AuthorityCommand::Factory { kind, .. } if Kind::from_code(*kind) == Some(Kind::Use))
    {
        receipt.placements = host.take_use_notice();
    }
    st.players.commit_stage(player_stage, st.world.now_ms());
    Ok(receipt)
}
