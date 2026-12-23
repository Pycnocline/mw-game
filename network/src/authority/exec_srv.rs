//! 服务端斜杠命令（`MWX1`）鉴权、幂等执行与回执生成逻辑。

use super::handoff::Ledger;
use super::srv_cmd::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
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
    let hosting = required.host_grantable() && st.grants.is_host(player) && st.creative(player);
    if !hosting && !st.grants.has_command(player, required) {
        bail!("command permission denied: {}", required.as_str());
    }
    if let Some(chunk) = cmd.target_chunk() {
        st.grants
            .can_edit(ticket, chunk)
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
    let res = run_inner(st, player, ticket, (op, digest, now), cmd);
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
    ticket: &[u8; 32],
    ctx: (OpId, mw_session::Digest, u64),
    cmd: &ServerCommand,
) -> Result<ServerCommandReceipt> {
    let who = (player, ctx.0, ctx.2, ctx.1);
    match cmd {
        ServerCommand::SetBlock { pos, block } => run_setblock(st, who, *pos, block),
        ServerCommand::Give { item, count } => {
            let now = st.world.now_ms();
            st.ensure_player(player, ticket, st.started.elapsed().as_millis() as u64)?;
            let stage = st.players.plan_give(player, item, *count)?;
            // 先落日志再提交：玩家域提交不可失败，修订加一即回执里的新修订。
            let bump = u64::from(!mw_runtime::action::Stage::is_empty(&stage));
            let receipt = ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: st.players.rev(player) + bump,
                chunk: None,
                message: format!("gave {item} x{count}"),
            };
            let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
            st.log_parts(
                Ledger::Server,
                who,
                mw_journal::Handoff::None,
                parts,
                &receipt.encode()?,
            )?;
            let revision = st.players.commit_player(player, stage, now);
            debug_assert_eq!(revision, receipt.revision);
            Ok(receipt)
        }
        ServerCommand::Cheat(c) => super::exec_cheats::run(st, player, ticket, who, *c),
        ServerCommand::TpWaypoint(name) => {
            super::exec_cheats::to_waypoint(st, player, ticket, name)
        }
        ServerCommand::Dim { dim } => run_dim(st, player, ticket, who, dim),
        ServerCommand::Kill => super::exec_kill::run_kill(st, player, ticket, who),
        ServerCommand::Waypoint(line) => super::waypoints::run(st, player, line),
        ServerCommand::Dock(pick) => super::docks::run(st, player, ticket, *pick),
        ServerCommand::Claim(line) => super::claims::run(st, player, line),
        ServerCommand::WebPair => super::web_step::run_webpair(st, player),
        ServerCommand::Sculpt { args } => {
            super::sculpt::execute_sculpt(st, player, ticket, who, args)
        }
        ServerCommand::Forceload(op) => super::srv_cmd_forceload::execute_forceload(st, player, op),
        ServerCommand::Tp { pos } => {
            let rev = st
                .srv_world
                .teleport_revision
                .checked_add(1)
                .context("teleport revision exhausted")?;
            let limit_f32 = mw_world::HORIZONTAL_LIMIT_F32 as f64;
            anyhow::ensure!(
                pos.iter().all(|v| v.is_finite())
                    && mw_world::in_horizontal_bounds_f64(pos[0], pos[2])
                    && pos[0].abs() <= limit_f32
                    && pos[2].abs() <= limit_f32,
                "teleport coordinates out of range"
            );
            anyhow::ensure!(
                st.teleport_player(player, ticket, pos.map(|v| v as f32)),
                "unsafe or unauthorized destination"
            );
            st.srv_world.teleport_revision = rev;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: rev,
                chunk: None,
                message: format!("teleported to {:.2} {:.2} {:.2}", pos[0], pos[1], pos[2]),
            })
        }
        ServerCommand::Time(time_op) => {
            let (revision, message) = st.wildlife.adjust_time(*time_op)?;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision,
                chunk: None,
                message,
            })
        }
        ServerCommand::Weather(id) => {
            let revision = st.wildlife.adjust_weather(id)?;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision,
                chunk: None,
                message: format!("weather set to {id}"),
            })
        }
        admin => super::srv_cmd_admin::execute_admin(st, admin),
    }
}

fn run_setblock(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, mw_session::Digest),
    pos: [i32; 3],
    block: &str,
) -> Result<ServerCommandReceipt> {
    if !st.claims_allow_edit(who.0, pos) {
        bail!("claim permission denied");
    }
    if st.chests.containers.disposals.get(pos).is_some() {
        bail!("先拆除原弃置点");
    }
    if st.chests.containers.locks.get(pos).is_some() {
        bail!("请先拆除原有箱罐");
    }
    let expected_revision = st.world.revision(TERRAIN_ID).context("terrain missing")?;
    let block = super::cmd_names::block_name(&st.block_names, block)?;
    st.gate_charge_name(who.0, &block)?;
    let payload = format!("place {} {} {} {block}", pos[0], pos[1], pos[2]).into_bytes();
    // 管理命令由独立回执表去重。保留零号写者，避免抬高玩家普通编辑的操作号。
    let world_op = expected_revision
        .checked_add(1)
        .context("terrain revision exhausted")?;
    let message = format!("setblock {} {} {} {block}", pos[0], pos[1], pos[2]);
    let chunk_at = mw_world::ChunkPos::new(
        pos[0].div_euclid(mw_world::CHUNK_SIZE),
        pos[1].div_euclid(mw_world::CHUNK_SIZE),
        pos[2].div_euclid(mw_world::CHUNK_SIZE),
    );
    // 回执在提交前就可确定（修订加一、目标区块），写进日志，重放后与崩溃前一致。
    let planned = ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: expected_revision + 1,
        chunk: Some(chunk_at),
        message: message.clone(),
    };
    let part = st.world_part(TERRAIN_ID, (0, world_op), &payload);
    let logged = st.log_parts(
        Ledger::Server,
        (who.0, who.1, st.world.now_ms(), who.3),
        mw_journal::Handoff::None,
        vec![part],
        &planned.encode()?,
    )?;
    let world_receipt = st
        .world
        .submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: 0,
            op: world_op,
            expected_revision,
            payload,
        })
        .map_err(|err| {
            st.void_logged(logged, who.0, who.1, who.2);
            anyhow!("setblock failed: {err:?}")
        })?;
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
        st.track_vacuum_block(pos, block == mw_factory_host::VACUUM_BLOCK);
    }
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: world_receipt.revision,
        chunk: Some(chunk),
        message,
    })
}

/// `/dim`：先写交接日志，再切门禁并记下玩家的新维度。未挂载的维度直接拒绝，状态不变。
fn run_dim(
    st: &mut AuthorityState,
    player: PlayerId,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, mw_session::Digest),
    dim: &str,
) -> Result<ServerCommandReceipt> {
    let id = mw_worldgen::dimension::DimensionId::parse(dim).map_err(|e| anyhow!(e))?;
    anyhow::ensure!(st.dims.is_mounted(&id), "dimension is not mounted");
    st.ensure_player(player, ticket, who.2)?;
    let receipt = ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: st.players.stable_rev(player) + 1,
        chunk: None,
        message: format!("switched to {dim}"),
    };
    // 离开处只在位姿有效时才有：没有已发布位姿的玩家不记。
    let leave = st.player_position(player).map(|f| f.map(f64::from));
    let logged = st.log_dimension(who, dim, leave, &receipt.encode()?)?;
    if let Err(e) = st.dims.switch(player, id) {
        st.void_logged(logged, player, who.1, who.2);
        bail!("dimension switch failed: {e}");
    }
    st.players.change_dimension(player, dim, leave);
    // 位姿作废：客户端按状态 7 重取作用域后，从落点规则给出的位置重新入场。
    st.leave(player);
    Ok(receipt)
}
