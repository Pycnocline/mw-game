//! 权威命令执行与会话幂等门禁逻辑（运行在独占 `World` 的模拟线程上）。

use super::command::{AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use super::terrain::TERRAIN_ID;
use anyhow::{anyhow, bail, Context, Result};
use mw_runtime::RawCmd;
use mw_session::{Admit, OpId, Phase, PlayerId};
use mw_world::ChunkPos;

pub(super) fn execute_command(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    op: OpId,
    raw: &[u8],
    cmd: &AuthorityCommand,
    target_chunk: ChunkPos,
) -> Result<CommandReceipt> {
    let (player, generation) = st
        .grants
        .authorize(ticket, target_chunk)
        .context("command access denied")?;
    let mut digest_input = generation.to_le_bytes().to_vec();
    digest_input.extend_from_slice(raw);
    let digest = mw_session::digest(&digest_input);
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
