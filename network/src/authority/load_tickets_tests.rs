//! 服务端加载票与 `/forceload` 权限、预算、出生区关闭及淘汰保护回归测试。

use crate::authority::exec_srv::execute_server_command;
use crate::authority::grants::{hash_ticket, AuthorityGrants, CommandPerm};
use crate::authority::load_tickets::TicketHost;
use crate::authority::srv_cmd::{ServerCommand, ServerCommandOutcome};
use crate::authority::state::AuthorityState;
use crate::authority::TerrainModule;
use mw_runtime::{MemoryStore, ModuleSet, WorldConfig};
use mw_session::{OpId, PlayerId};
use mw_world::{Chunk, ChunkPos, NameTable, TicketSource, DEFAULT_SPAWN_LOAD_RADIUS};
use std::sync::Arc;

fn make_state(admin: bool) -> (AuthorityState, [u8; 32]) {
    let ticket = [7u8; 32];
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&ticket), PlayerId(1), 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    if admin {
        grants.grant_command(PlayerId(1), CommandPerm::Admin);
    }
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), Default::default()));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.grants = grants;
    (st, ticket)
}

#[test]
fn forceload_requires_admin_and_replays_idempotently() {
    let (mut st, ticket) = make_state(false);
    let line = "/forceload add 5 0 5 1 1";
    let cmd = ServerCommand::parse(line).unwrap();
    assert_eq!(cmd.required_perm(), CommandPerm::Forceload);
    let err = execute_server_command(&mut st, &ticket, OpId(1), line, &cmd).unwrap_err();
    assert!(err.to_string().contains("permission denied"));

    // 授予管理员后成功执行且同一操作号重放返回相同回执。
    st.grants.grant_command(PlayerId(1), CommandPerm::Admin);
    let first = execute_server_command(&mut st, &ticket, OpId(2), line, &cmd).unwrap();
    assert_eq!(first.outcome, ServerCommandOutcome::Applied);
    assert_eq!(st.load_tickets.world_chunk_count(), 27);
    let replay = execute_server_command(&mut st, &ticket, OpId(2), line, &cmd).unwrap();
    assert_eq!(replay, first);

    let list_line = "/forceload list";
    let list_cmd = ServerCommand::parse(list_line).unwrap();
    let listed = execute_server_command(&mut st, &ticket, OpId(3), list_line, &list_cmd).unwrap();
    assert!(listed.message.contains("27/256"));

    let query_line = "/forceload query 6 1 4";
    let query_cmd = ServerCommand::parse(query_line).unwrap();
    let queried =
        execute_server_command(&mut st, &ticket, OpId(4), query_line, &query_cmd).unwrap();
    assert!(queried.message.contains("forced by"));

    // 超出单玩家 64 块预算时拒绝且原状态不变。
    let big_line = "/forceload add 40 0 40 2 1";
    let big_cmd = ServerCommand::parse(big_line).unwrap();
    let err = execute_server_command(&mut st, &ticket, OpId(5), big_line, &big_cmd).unwrap_err();
    assert!(err.to_string().contains("64"));
    assert_eq!(st.load_tickets.world_chunk_count(), 27);

    let rm_line = "/forceload remove 5 0 5";
    let rm_cmd = ServerCommand::parse(rm_line).unwrap();
    execute_server_command(&mut st, &ticket, OpId(6), rm_line, &rm_cmd).unwrap();
    assert_eq!(st.load_tickets.world_chunk_count(), 0);

    // `/forceload remove <id>` 不得越权删除 Internal 或 Spawn 票。
    let internal = st
        .load_tickets
        .add(
            TicketSource::Internal,
            1,
            ChunkPos::new(12, 0, 12),
            0,
            0,
            None,
            0,
        )
        .unwrap();
    let rm_id_line = format!("/forceload remove {}", internal.id);
    let rm_id_cmd = ServerCommand::parse(&rm_id_line).unwrap();
    let err =
        execute_server_command(&mut st, &ticket, OpId(7), &rm_id_line, &rm_id_cmd).unwrap_err();
    assert!(err.to_string().contains("cannot be removed"));
    assert!(st.load_tickets.is_protected(ChunkPos::new(12, 0, 12)));
}

#[test]
fn spawn_radius_zero_disables_protection_and_temp_ticket_persists() {
    let mut store = MemoryStore::default();
    let host_on =
        TicketHost::open(&mut store, Some([8, 8, 8]), DEFAULT_SPAWN_LOAD_RADIUS, []).unwrap();
    assert!(host_on.is_protected(ChunkPos::new(0, 0, 0)));
    assert!(host_on.is_protected(ChunkPos::new(1, 1, -1)));
    assert_eq!(host_on.world_chunk_count(), 27);

    // 设为 0 关闭出生区强制加载。
    let mut host_off = TicketHost::open(&mut store, Some([8, 8, 8]), 0, []).unwrap();
    assert!(!host_off.is_protected(ChunkPos::new(0, 0, 0)));
    assert_eq!(host_off.world_chunk_count(), 0);

    // 临时票存读档往返并在到期游戏时间回收。
    let temp = host_off
        .add(
            TicketSource::Internal,
            9,
            ChunkPos::new(10, 0, 10),
            0,
            1,
            Some(5_000),
            0,
        )
        .unwrap();
    host_off.save(&mut store).unwrap();
    let mut reloaded = TicketHost::open(&mut store, Some([8, 8, 8]), 0, []).unwrap();
    assert!(reloaded.is_protected(ChunkPos::new(10, 0, 10)));
    assert!(reloaded.expire(4_999).is_empty());
    let expired = reloaded.expire(5_000);
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].id, temp.id);
    assert!(!reloaded.is_protected(ChunkPos::new(10, 0, 10)));
}

#[test]
fn forced_ticket_chunk_survives_fallback_eviction_until_removed() {
    let (mut st, _) = make_state(true);
    let centers = vec![ChunkPos::new(0, 0, 0)];
    let protected = ChunkPos::new(12, 0, 12);
    let sacrifice = ChunkPos::new(15, 0, 15);
    st.load_tickets
        .add(TicketSource::Internal, 2, protected, 0, 0, None, 0)
        .unwrap();
    st.install_with_limit(protected, Chunk::default(), 4, &centers)
        .unwrap();
    st.install_with_limit(sacrifice, Chunk::default(), 4, &centers)
        .unwrap();
    st.install_with_limit(ChunkPos::new(1, 0, 0), Chunk::default(), 4, &centers)
        .unwrap();
    st.install_with_limit(ChunkPos::new(2, 0, 0), Chunk::default(), 4, &centers)
        .unwrap();

    // 挤入新块时，受票保护的 `protected` 必须保留。
    st.install_with_limit(ChunkPos::new(3, 0, 0), Chunk::default(), 4, &centers)
        .unwrap();
    assert!(st.is_resident(protected));
    assert!(!st.is_resident(sacrifice));

    // 移除票据后可正常被淘汰。
    let id = st.load_tickets.list()[0].id;
    st.load_tickets.remove(id);
    st.install_with_limit(ChunkPos::new(4, 0, 0), Chunk::default(), 4, &centers)
        .unwrap();
    assert!(!st.is_resident(protected), "撤票后该区块应可被淘汰");
    assert_eq!(st.load_tickets.set_spawn_radius(None, 0).unwrap(), None);
}

#[test]
fn extra_dimension_temp_ticket_expires_during_tick_extra() {
    let (mut st, _) = make_state(true);
    let dim = mw_worldgen::dimension::DimensionId::parse("base:nether").unwrap();
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(names, Default::default()));
    let extra_world = modules.build(WorldConfig::default()).unwrap();
    let tick_ms = u64::from(extra_world.tick_ms());
    let mut tickets = TicketHost::default();
    let far = ChunkPos::new(7, 0, 7);
    tickets
        .add(TicketSource::Internal, 3, far, 0, 0, Some(tick_ms), 0)
        .unwrap();
    assert!(tickets.is_protected(far));
    st.add_extra_dim_for_test(dim.clone(), extra_world, tickets);

    // 首拍开始时时钟仍为 0，尚未到期；第二拍开始时时钟已达 tick_ms，应被清理。
    crate::authority::dim_route::tick_extra(&mut st).unwrap();
    assert!(
        st.in_dim(&dim, |s| s.load_tickets.is_protected(far))
            .unwrap(),
        "未到到期游戏时刻时不应提前过期"
    );
    crate::authority::dim_route::tick_extra(&mut st).unwrap();
    let still_protected = st
        .in_dim(&dim, |s| s.load_tickets.is_protected(far))
        .unwrap();
    assert!(
        !still_protected,
        "额外维度临时票应在 tick_extra 中按游戏时间到期"
    );
}

#[test]
fn a_host_with_cheats_may_forceload_without_being_admin() {
    let mut grants = AuthorityGrants::new();
    let host = PlayerId(1);
    grants.set_host(host, true);
    assert!(grants.has_command(host, CommandPerm::Forceload));
    assert!(!grants.has_command(host, CommandPerm::Admin));
    grants.set_host(host, false);
    assert!(!grants.has_command(host, CommandPerm::Forceload));
    grants.grant_command(host, CommandPerm::Admin);
    assert!(grants.has_command(host, CommandPerm::Forceload));
}
