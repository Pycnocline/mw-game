//! 权威模拟线程请求枚举与分发逻辑。

use super::boundary::save_boundary;
use super::chat::{ChatBatch, ChatKind, ChatSendAck};
use super::command::{AuthorityCommand, CommandReceipt};
use super::dim_route::{issuer_dim, tick_extra};
use super::exec::execute_command;
use super::exec_srv::execute_server_command;
use super::roster::{roster_snapshot, RosterSnapshot};
use super::srv_cmd::{ServerCommand, ServerCommandReceipt};
use super::state::{refresh_publications, AuthorityState};
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_session::OpId;
use mw_world::ChunkPos;
use std::path::PathBuf;
use std::sync::mpsc;
use tokio::sync::oneshot;

pub(super) enum SimRequest {
    Mount(Box<super::state::Mount>),
    Read(super::recovery::Query),
    Presence(super::presence::Query),
    Wildlife {
        query: super::wildlife::Query,
        reply: oneshot::Sender<Result<Vec<u8>>>,
    },
    Tick(mpsc::Sender<Result<()>>),
    Command {
        ticket: [u8; 32],
        op: OpId,
        scope: crate::dimension::DimScope,
        raw: Vec<u8>,
        cmd: AuthorityCommand,
        target: ChunkPos,
        reply: oneshot::Sender<Result<CommandReceipt>>,
    },
    ServerCommand {
        ticket: [u8; 32],
        op: OpId,
        raw_line: String,
        cmd: ServerCommand,
        reply: oneshot::Sender<Result<ServerCommandReceipt>>,
    },
    ChatSend {
        ticket: [u8; 32],
        msg_id: u64,
        kind: ChatKind,
        text: String,
        reply: oneshot::Sender<Result<ChatSendAck>>,
    },
    ChatPoll {
        ticket: [u8; 32],
        since_seq: u64,
        max_count: usize,
        reply: oneshot::Sender<Result<ChatBatch>>,
    },
    Save(PathBuf, mpsc::Sender<Result<()>>),
    Backup(PathBuf, u64, usize, mpsc::Sender<Result<String>>),
    Placements(mpsc::Sender<Result<u64>>),
    Roster(mpsc::Sender<Result<RosterSnapshot>>),
    RosterQuery {
        ticket: [u8; 32],
        reply: oneshot::Sender<Result<RosterSnapshot>>,
    },
    InvQuery {
        ticket: [u8; 32],
        reply: oneshot::Sender<Result<super::inv_query::InvSnapshot>>,
    },
    DeathQuery {
        ticket: [u8; 32],
        after: u64,
        reply: oneshot::Sender<Result<(super::death_query::DeathNotice, String)>>,
    },
    ChestQuery {
        ticket: [u8; 32],
        pos: [i32; 3],
        reply: oneshot::Sender<Result<super::chest_query::ChestSnapshot>>,
    },
    FactoryQuery {
        ticket: [u8; 32],
        pos: [i32; 3],
        reply: oneshot::Sender<Result<super::factory_query::MachineSnapshot>>,
    },
    VaultQuery(super::vault_query::Query),
    CargoQuery(super::cargo_query::Query),
    DecksQuery(super::decks_query::Query),
    VehicleQuery(super::vehicle_query::Query),
    MotionQuery(super::motion_query::Query),
}

pub(super) fn handle_request(st: &mut AuthorityState, req: SimRequest) {
    match req {
        SimRequest::Mount(m) => m.apply(st),
        SimRequest::Read(query) => query.reply(st),
        SimRequest::Presence(query) => query.respond(st),
        SimRequest::Wildlife { query, reply } => {
            let _ = reply.send(wildlife_reply(st, query));
        }
        SimRequest::Tick(reply) => {
            st.expire_players();
            st.tick_load_tickets();
            let res = st
                .step_world()
                .and_then(|_| st.step_forces())
                .map(|_| st.reconcile_residency())
                .and_then(|_| st.wildlife.tick(st.world.tick_ms().into()))
                .and_then(|_| st.step_nature())
                .and_then(|_| st.step_fleet())
                .and_then(|_| st.step_hamlets())
                .and_then(|_| st.step_circuit())
                .and_then(|_| st.tick_life())
                .and_then(|_| st.step_farm())
                .and_then(|_| st.step_husbandry())
                .and_then(|_| st.step_combat())
                .and_then(|_| st.step_factory())
                .and_then(|_| st.step_hoppers())
                .and_then(|_| st.step_freight())
                .and_then(|_| st.step_web())
                .and_then(|_| st.beat_journal())
                .and_then(|_| refresh_publications(st).map(|_| ()))
                .and_then(|()| tick_extra(st));
            let _ = reply.send(res);
        }
        SimRequest::Command {
            ticket,
            op,
            scope,
            raw,
            cmd,
            target,
            reply,
        } => {
            let res = st
                .in_dim(&scope.dim, |st| {
                    execute_command(st, &ticket, op, &scope, &raw, &cmd, target)
                        .and_then(|r| refresh_publications(st).map(|_| r))
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::ServerCommand {
            ticket,
            op,
            raw_line,
            cmd,
            reply,
        } => {
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| {
                    execute_server_command(st, &ticket, op, &raw_line, &cmd)
                        .and_then(|r| refresh_publications(st).map(|_| r))
                })
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::ChatSend {
            ticket,
            msg_id,
            kind,
            text,
            reply,
        } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("chat access denied")
                .and_then(|(player, _)| {
                    let now = st.started.elapsed().as_millis() as u64;
                    st.active_players.insert(player, now);
                    st.chat.send(player, msg_id, kind, text)
                });
            let _ = reply.send(res);
        }
        SimRequest::ChatPoll {
            ticket,
            since_seq,
            max_count,
            reply,
        } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("chat access denied")
                .map(|(player, _)| {
                    let now = st.started.elapsed().as_millis() as u64;
                    st.active_players.insert(player, now);
                    st.chat.poll_since(player, since_seq, max_count)
                });
            let _ = reply.send(res);
        }
        SimRequest::Save(dir, reply) => {
            let res = save_boundary(st, &dir);
            let _ = reply.send(res);
        }
        SimRequest::Backup(dir, stamp, keep, reply) => {
            let _ = reply.send(super::backup::run(st, &dir, stamp, keep));
        }
        SimRequest::Placements(reply) => {
            let count = st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .map_or(0, |(_, s)| s.placements);
            let _ = reply.send(Ok(count));
        }
        SimRequest::Roster(reply) => {
            let _ = reply.send(Ok(roster_snapshot(st)));
        }
        SimRequest::ChestQuery { ticket, pos, reply } => {
            // 容器按玩家当前所在维度读。
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| super::chest_query::answer(st, &ticket, pos))
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::FactoryQuery { ticket, pos, reply } => {
            // 机器按玩家当前所在维度读。
            let dim = issuer_dim(st, &ticket);
            let res = st
                .in_dim(&dim, |st| super::factory_query::answer(st, &ticket, pos))
                .and_then(|r| r);
            let _ = reply.send(res);
        }
        SimRequest::VaultQuery(q) => q.respond(st),
        SimRequest::CargoQuery(q) => q.respond(st),
        SimRequest::DecksQuery(q) => q.respond(st),
        SimRequest::VehicleQuery(q) => q.respond(st),
        SimRequest::MotionQuery(q) => q.respond(st),
        SimRequest::DeathQuery {
            ticket,
            after,
            reply,
        } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("death notice access denied")
                .and_then(|(player, _)| {
                    let now = st.started.elapsed().as_millis() as u64;
                    st.active_players.insert(player, now);
                    st.ensure_player(player, &ticket, now)?;
                    use super::death_query::{answer, status};
                    Ok((answer(st, player, after), status(st, player)))
                });
            let _ = reply.send(res);
        }
        SimRequest::InvQuery { ticket, reply } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("inventory access denied")
                .and_then(|(player, _)| {
                    let now = st.started.elapsed().as_millis() as u64;
                    st.active_players.insert(player, now);
                    st.ensure_player(player, &ticket, now)?;
                    super::inv_query::snapshot(st, player)
                });
            let _ = reply.send(res);
        }
        SimRequest::RosterQuery { ticket, reply } => {
            let res = st
                .grants
                .authorize_any(&ticket)
                .context("roster access denied")
                .map(|(player, _)| {
                    let now = st.started.elapsed().as_millis() as u64;
                    st.active_players.insert(player, now);
                    roster_snapshot(st)
                });
            let _ = reply.send(res);
        }
    }
}

/// 生物读取在模拟线程上再核对一次作用域：入队之后才发生的换维也使旧请求作废。
fn wildlife_reply(st: &mut AuthorityState, query: super::wildlife::Query) -> Result<Vec<u8>> {
    if let Some(scope) = query.scope() {
        let (player, _) = st
            .grants
            .authorize_any(query.ticket())
            .context("invalid ticket")?;
        st.dims
            .admit(player, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
    }
    // 生物、环境与物理属于请求作用域里的维度；没有作用域的读取属于主维度。
    // 环境请求没有作用域字段，按发请求的玩家当前所在维度读，协议不变。
    let dim = match query.scope() {
        Some(scope) => scope.dim.clone(),
        None => issuer_dim(st, query.ticket()),
    };
    st.in_dim(&dim, |st| st.wildlife.reply(&st.grants, query))?
}
