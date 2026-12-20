//! 服务端斜杠命令（`MWX1`）鉴权、幂等执行与回执生成逻辑。

use super::srv_cmd::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt, ServerTimeOp};
use super::state::AuthorityState;
use super::terrain::TERRAIN_ID;
use anyhow::{anyhow, bail, Context, Result};
use mw_runtime::RawCmd;
use mw_session::{Admit, OpId, Phase, PlayerId};

pub(super) fn execute_server_command(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    op: OpId,
    raw_line: &str,
    cmd: &ServerCommand,
) -> Result<ServerCommandReceipt> {
    let (player, generation) = st
        .grants
        .authorize_any(ticket)
        .context("command access denied")?;
    let required = cmd.required_perm();
    if !st.grants.has_command(player, required) {
        bail!("command permission denied: {}", required.as_str());
    }
    if let Some(chunk) = cmd.target_chunk() {
        st.grants
            .authorize(ticket, chunk)
            .context("chunk access denied")?;
    }
    let now = st.started.elapsed().as_millis() as u64;
    st.active_players.insert(player, now);
    let mut digest_input = Vec::with_capacity(4 + 8 + raw_line.len());
    digest_input.extend_from_slice(b"MWX1");
    digest_input.extend_from_slice(&generation.to_le_bytes());
    digest_input.extend_from_slice(raw_line.as_bytes());
    let digest = mw_session::digest(&digest_input);

    st.srv_sessions.expire(player, now);
    if matches!(st.srv_sessions.phase(player), Phase::Suspended { .. }) {
        st.srv_sessions
            .resume(player, generation, 0, now, 0)
            .map_err(|_| anyhow!("resume denied"))?;
    } else {
        st.srv_sessions.secure_verified(player);
        st.srv_sessions
            .authenticated(player, generation)
            .map_err(|_| anyhow!("login denied"))?;
    }
    let replay = match st.srv_sessions.submit(player, op, digest) {
        Ok(Admit::New) => None,
        Ok(Admit::Replay(receipt)) => Some(ServerCommandReceipt::decode(&receipt.to_bytes())?),
        Ok(Admit::InFlight) => {
            st.srv_sessions.disconnected(player, now);
            return Err(crate::RequestError::Busy.into());
        }
        Ok(Admit::Stale { .. }) => {
            st.srv_sessions.disconnected(player, now);
            return Err(crate::RequestError::ResyncRequired.into());
        }
        _ => {
            st.srv_sessions.disconnected(player, now);
            bail!("command rejected or conflicted");
        }
    };
    if let Some(receipt) = replay {
        st.srv_sessions.disconnected(player, now);
        return Ok(receipt);
    }
    let res = run_inner(st, player, op, cmd);
    let receipt = match res {
        Ok(r) => r,
        Err(err) => {
            st.srv_sessions.abort(player, op);
            st.srv_sessions.disconnected(player, now);
            return Err(err);
        }
    };
    let encoded = receipt.encode()?;
    st.srv_sessions
        .commit(player, op, encoded)
        .map_err(|_| anyhow!("session commit failed"))?;
    st.srv_sessions.disconnected(player, now);
    Ok(receipt)
}

fn run_inner(
    st: &mut AuthorityState,
    player: PlayerId,
    op: OpId,
    cmd: &ServerCommand,
) -> Result<ServerCommandReceipt> {
    match cmd {
        ServerCommand::SetBlock { pos, block } => run_setblock(st, player, op, *pos, block),
        ServerCommand::Give { item, count } => {
            let seq = st.srv_world.record_give(player, item, *count);
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Deferred,
                revision: seq,
                chunk: None,
                message: format!("give deferred: {item} x{count} (grant #{seq})"),
            })
        }
        ServerCommand::Tp { pos } => {
            st.srv_world.player_positions.insert(player, *pos);
            let rev = st.srv_world.env_revision.saturating_add(1);
            st.srv_world.env_revision = rev;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: rev,
                chunk: None,
                message: format!("teleported to {:.2} {:.2} {:.2}", pos[0], pos[1], pos[2]),
            })
        }
        ServerCommand::Time(time_op) => {
            let msg = apply_time(st, *time_op);
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: st.srv_world.env_revision,
                chunk: None,
                message: msg,
            })
        }
        ServerCommand::Weather(id) => {
            st.srv_world.weather = id.clone();
            st.srv_world.env_revision = st.srv_world.env_revision.saturating_add(1);
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: st.srv_world.env_revision,
                chunk: None,
                message: format!("weather set to {id}"),
            })
        }
        admin => super::srv_cmd_admin::execute_admin(st, admin),
    }
}

fn run_setblock(
    st: &mut AuthorityState,
    player: PlayerId,
    op: OpId,
    pos: [i32; 3],
    block: &str,
) -> Result<ServerCommandReceipt> {
    anyhow::ensure!(op.0 < (1u64 << 63), "operation id out of range");
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let payload = format!("place {} {} {} {block}", pos[0], pos[1], pos[2]).into_bytes();
    let world_op = op.0 | (1u64 << 63);
    let world_receipt = st
        .world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: player.0,
            op: world_op,
            expected_revision,
            payload,
        })
        .map_err(|err| anyhow!("setblock failed: {err:?}"))?;
    let out: &[u8; 20] = world_receipt
        .output
        .as_slice()
        .try_into()
        .context("unexpected terrain receipt")?;
    let chunk = mw_world::ChunkPos::new(
        i32::from_le_bytes(out[0..4].try_into()?),
        i32::from_le_bytes(out[4..8].try_into()?),
        i32::from_le_bytes(out[8..12].try_into()?),
    );
    if world_receipt.revision > expected_revision {
        st.mark_chunk_dirty(chunk);
    }
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: world_receipt.revision,
        chunk: Some(chunk),
        message: format!("setblock {} {} {} {block}", pos[0], pos[1], pos[2]),
    })
}

fn apply_time(st: &mut AuthorityState, op: ServerTimeOp) -> String {
    match op {
        ServerTimeOp::Set(h) => {
            st.srv_world.time_hours = h.rem_euclid(24.0);
            st.srv_world.env_revision = st.srv_world.env_revision.saturating_add(1);
            format!("time set to {:.2}h", st.srv_world.time_hours)
        }
        ServerTimeOp::Add(d) => {
            st.srv_world.time_hours = (st.srv_world.time_hours + d).rem_euclid(24.0);
            st.srv_world.env_revision = st.srv_world.env_revision.saturating_add(1);
            format!("time now {:.2}h", st.srv_world.time_hours)
        }
        ServerTimeOp::Query => {
            let state = if st.srv_world.time_frozen {
                " (frozen)"
            } else {
                ""
            };
            format!("time is {:.2}h{state}", st.srv_world.time_hours)
        }
        ServerTimeOp::Freeze(on) => {
            st.srv_world.time_frozen = on;
            st.srv_world.env_revision = st.srv_world.env_revision.saturating_add(1);
            if on {
                "time frozen".to_owned()
            } else {
                "time resumed".to_owned()
            }
        }
    }
}
