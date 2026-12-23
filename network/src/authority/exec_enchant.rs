//! 铭刻附魔权威命令执行：与单机共用 `mw-actions::enchant::run_enchant`，
//! 经 `exec_inv::commit_player_stage` 原子落盘并封存会话回执。

use super::act_terrain::LocalTerrain;
use super::command::{AuthorityCommand, CommandReceipt};
use super::command_enchant::EnchantCmd;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::enchant::run_enchant;
use mw_session::{Digest, OpId, PlayerId};

/// 执行一条铭刻附魔命令；任何校验失败时封存 `NOT_EXECUTED`，零扣料、零历练损失。
pub(super) fn run_enchant_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let AuthorityCommand::Enchant(ench) = cmd else {
        bail!("not an enchant command");
    };
    let stage = match plan(st, ticket, player, ench, now) {
        Ok(stage) => stage,
        Err(_) => {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
            return Err(crate::RequestError::Rejected.into());
        }
    };
    super::exec_inv::commit_player_stage(st, (player, op, now, digest), stage)
}

fn plan(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &EnchantCmd,
    now: u64,
) -> Result<mw_mod_player::PlayerStage> {
    st.ensure_player(player, ticket, now)?;
    let pos = cmd.station_pos();
    let chunk = super::command_target::chunk_of_block(&pos);
    st.grants
        .can_edit(ticket, chunk)
        .ok_or_else(|| anyhow!("chunk access denied"))?;
    if !st.claims_allow_edit(player, pos) {
        bail!("claim permission denied");
    }
    let feet = st
        .players
        .core(player)
        .map(|c| c.pose.pos)
        .ok_or_else(|| anyhow!("player missing"))?;
    let reach = f64::from(mw_actions::reach::block_reach()) + 3.0;
    if (0..3).any(|k| (f64::from(pos[k]) + 0.5 - feet[k]).abs() > reach) {
        bail!("out of reach");
    }
    let snapshot = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .ok_or_else(|| anyhow!("terrain unavailable"))?
        .1;
    let lo = [pos[0] - 4, pos[1] - 1, pos[2] - 4];
    let hi = [pos[0] + 4, pos[1] + 2, pos[2] + 4];
    let terrain = LocalTerrain::gather(snapshot, &st.block_table, &st.chunk_revs, lo, hi);
    let op = cmd.into_op(st.world_seed);
    let outcome = run_enchant(&st.players.state, player.0, &terrain, &op, None)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    Ok(outcome.stage)
}
