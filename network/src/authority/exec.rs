//! 权威命令执行与会话幂等门禁逻辑（运行在独占 `World` 的模拟线程上）。

use super::command::{AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use super::terrain::TERRAIN_ID;
use crate::dimension::DimScope;
use anyhow::{anyhow, bail, Context, Result};
use mw_runtime::RawCmd;
use mw_session::{Admit, OpId, Phase, PlayerId};
use mw_world::ChunkPos;

pub(super) fn execute_command(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    op: OpId,
    scope: &DimScope,
    raw: &[u8],
    cmd: &AuthorityCommand,
    target_chunk: ChunkPos,
) -> Result<CommandReceipt> {
    let (player, generation) = st
        .grants
        .authorize_cmd(ticket, cmd)
        .context("command access denied")?;
    // 与写入同在模拟线程判定：入队之后才发生的维度切换，也会让这条在途写请求作废。
    st.dims
        .admit(player, scope)
        .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
    let digest = super::recovery::command_digest(generation, scope, raw);
    let now = st.started.elapsed().as_millis() as u64;
    st.active_players.insert(player, now);
    st.sessions.expire(player, now);
    if matches!(st.sessions.phase(player), Phase::Suspended { .. }) {
        st.sessions
            .resume(player, generation, 0, now, 0)
            .map_err(|_| anyhow!("resume denied"))?;
    } else {
        st.sessions.secure_verified(player);
        st.sessions
            .authenticated(player, generation)
            .map_err(|_| anyhow!("login denied"))?;
    }
    let replay = match st.sessions.submit(player, op, digest) {
        Ok(Admit::New) => None,
        Ok(Admit::Replay(receipt)) if receipt.head() == super::recovery::NOT_EXECUTED => {
            st.sessions.disconnected(player, now);
            return Err(crate::RequestError::Rejected.into());
        }
        Ok(Admit::Replay(receipt)) => Some(CommandReceipt::decode(&receipt.to_bytes())?),
        Ok(Admit::InFlight) => {
            st.sessions.disconnected(player, now);
            return Err(crate::RequestError::Busy.into());
        }
        // 回执已被淘汰：不重新执行，要求客户端先重新取权威状态。
        Ok(Admit::Stale { .. }) => {
            st.sessions.disconnected(player, now);
            return Err(crate::RequestError::ResyncRequired.into());
        }
        _ => {
            st.sessions.disconnected(player, now);
            bail!("command rejected or conflicted");
        }
    };
    if let Some(receipt) = replay {
        st.sessions.disconnected(player, now);
        return Ok(receipt);
    }
    // 只有在写入前确定不执行，且把结论封存在原操作号下，才允许查询返回 NotExecuted。
    let AuthorityCommand::PlaceBlock { block, .. } = cmd else {
        return super::exec_inv::run_inv(st, player, op, cmd, now);
    };
    if !st.block_names.contains(block)
        || st.grants.can_edit(ticket, target_chunk).is_none()
        || !st
            .world
            .snapshot_of::<super::TerrainSnapshot>(TERRAIN_ID)
            .is_some_and(|(_, t)| t.chunks.contains_key(&target_chunk))
    {
        let saved = st
            .sessions
            .commit(player, op, super::recovery::NOT_EXECUTED.to_vec());
        st.sessions.disconnected(player, now);
        saved.map_err(|_| anyhow!("session commit failed"))?;
        return Err(crate::RequestError::Rejected.into());
    }
    submit_to_world(st, player, op, cmd, now)
}

fn submit_to_world(
    st: &mut AuthorityState,
    player: PlayerId,
    op: OpId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let res = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload: cmd.to_runtime_payload(),
    });
    let world_receipt = match res {
        Ok(r) => r,
        Err(err) => {
            st.sessions.abort(player, op);
            st.sessions.disconnected(player, now);
            return Err(anyhow!("command failed: {err:?}"));
        }
    };
    let receipt = parse_receipt(&world_receipt)?;
    st.sessions
        .commit(player, op, receipt.encode().to_vec())
        .map_err(|_| anyhow!("session commit failed"))?;
    st.sessions.disconnected(player, now);
    if world_receipt.revision > expected_revision {
        st.mark_chunk_dirty(receipt.chunk);
    }
    Ok(receipt)
}

fn parse_receipt(world_receipt: &mw_runtime::Receipt) -> Result<CommandReceipt> {
    let out: &[u8; 20] = world_receipt
        .output
        .as_slice()
        .try_into()
        .context("unexpected terrain receipt")?;
    let chunk = ChunkPos::new(
        i32::from_le_bytes(out[0..4].try_into()?),
        i32::from_le_bytes(out[4..8].try_into()?),
        i32::from_le_bytes(out[8..12].try_into()?),
    );
    let placements = u64::from_le_bytes(out[12..20].try_into()?);
    Ok(CommandReceipt {
        chunk,
        revision: world_receipt.revision,
        placements,
    })
}
