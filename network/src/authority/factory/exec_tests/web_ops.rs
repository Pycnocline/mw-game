//! 网页指令：以配对玩家的身份、玩家离线也能执行，授权按玩家核对，日志重放结果一致。

use super::*;
use crate::authority::factory::domain_tests::host_state_with;
use crate::authority::grants::CommandPerm;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::web::{Action, Job};
use mw_mod_factory::FactoryOp;
use serde_json::Value;
use std::sync::mpsc::channel;

const NODE: BlockPos = POS;
const PLAYER: PlayerId = PlayerId(9);
const NODE_POS: [i32; 3] = [POS.x, POS.y, POS.z];

fn state() -> AuthorityState {
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&registry(), items, &recipes, 1, None, 0).unwrap();
    host.set_plan(plan());
    let mut st = host_state_with(Some(host), &[("base:route_node", NODE)]);
    st.sync_factory().unwrap();
    st
}

/// 玩家 9 有 `web` 权限并被授权写主区块；没有在线会话，也没有玩家状态。
fn allowed(st: &mut AuthorityState) {
    st.grants.grant_command(PLAYER, CommandPerm::Web);
    st.grants
        .grant([7; 32], PLAYER, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
}

fn op(kind: Kind, item: &str) -> Action {
    Action::Op(FactoryOp {
        kind,
        pos: NODE_POS,
        item: item.into(),
        n: 1,
    })
}

fn run(st: &mut AuthorityState, player: PlayerId, action: Action) -> Result<Value, String> {
    let (reply, wait) = channel();
    let job = Job {
        player: player.0,
        action,
        reply,
        id: (1, 1, 0),
        claim: Default::default(),
    };
    let result = st.run_web_job(&job).map_err(|e| e.to_string());
    assert!(
        wait.try_recv().is_err(),
        "run_web_job does not reply by itself"
    );
    result
}

fn target(item: &str, keep: u32) -> Action {
    Action::Target {
        node: NODE_POS,
        item: item.into(),
        keep,
    }
}

fn config(st: &AuthorityState) -> Vec<String> {
    st.factory.as_ref().unwrap().config_lines(NODE)
}

#[test]
fn an_offline_player_with_web_permission_orders_and_targets() {
    let mut st = state();
    allowed(&mut st);
    assert!(st.players.core(PLAYER).is_none(), "the player is offline");
    run(&mut st, PLAYER, op(Kind::Configure, "route:add:desk")).unwrap();
    run(
        &mut st,
        PLAYER,
        op(Kind::Configure, "route:order:copper_dust:4"),
    )
    .unwrap();
    run(&mut st, PLAYER, target("copper_dust", 5)).unwrap();
    run(&mut st, PLAYER, target("copper_dust", 9)).unwrap();
    let lines = config(&st);
    assert!(
        lines.contains(&"route:order:copper_dust:4".to_owned()),
        "{lines:?}"
    );
    let maintains: Vec<_> = lines.iter().filter(|l| l.contains("maintain")).collect();
    assert_eq!(maintains, ["route:add:maintain:copper_dust:9"], "{lines:?}");
}

#[test]
fn no_permission_no_grant_or_a_forbidden_setting_changes_nothing() {
    let mut st = state();
    // 没有 web 权限。
    assert_eq!(
        run(&mut st, PLAYER, op(Kind::Configure, "route:add:desk")).unwrap_err(),
        "no_access"
    );
    // 有权限，但没有这个区块的写授权。
    st.grants.grant_command(PLAYER, CommandPerm::Web);
    assert_eq!(
        run(&mut st, PLAYER, op(Kind::Configure, "route:add:desk")).unwrap_err(),
        "no_access"
    );
    allowed(&mut st);
    // 手持盘、整盘程序和搬运物品都不能从网页来。
    for (kind, item) in [
        (Kind::Configure, "disk:write"),
        (Kind::Configure, "remote:bind"),
        (Kind::Configure, "mw-route-program 1\nroute:add:desk"),
        (Kind::Take, "route:add:desk"),
    ] {
        assert_eq!(
            run(&mut st, PLAYER, op(kind, item)).unwrap_err(),
            "refused",
            "{item}"
        );
    }
    // 另一个玩家的授权不能借用。
    assert_eq!(
        run(&mut st, PlayerId(10), op(Kind::Configure, "route:add:desk")).unwrap_err(),
        "no_access"
    );
    assert_eq!(st.factory.as_ref().unwrap().rev(), 0);
}

#[test]
fn a_banned_player_loses_web_access_at_once() {
    let mut st = state();
    allowed(&mut st);
    run(&mut st, PLAYER, op(Kind::Configure, "route:add:desk")).unwrap();
    st.grants.ban(PLAYER);
    assert_eq!(
        run(
            &mut st,
            PLAYER,
            op(Kind::Configure, "route:order:copper_dust:4")
        )
        .unwrap_err(),
        "no_access"
    );
    assert_eq!(st.factory.as_ref().unwrap().rev(), 1);
}

#[test]
fn the_journal_replays_web_ops_to_the_same_factory_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = state();
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    allowed(&mut st);
    for action in [
        op(Kind::Configure, "route:add:desk"),
        op(Kind::Configure, "route:order:copper_dust:4"),
        target("copper_dust", 5),
        target("copper_dust", 9),
        op(Kind::Configure, "route:order:copper_dust:3"),
    ] {
        run(&mut st, PLAYER, action).unwrap();
    }
    // 被拒的不进日志。
    assert!(run(&mut st, PLAYER, op(Kind::Configure, "disk:write")).is_err());
    let (rev, lines) = (st.factory.as_ref().unwrap().rev(), config(&st));
    let mut replay = state();
    replay.handoff = st.handoff.take();
    let redone = recover(&mut replay, 0).unwrap().redone;
    assert_eq!(redone as u64, rev, "one journal record per applied change");
    assert_eq!(replay.factory.as_ref().unwrap().rev(), rev);
    assert_eq!(config(&replay), lines);
}

#[test]
fn a_snapshot_needs_write_access_and_loads_into_a_rehearsal() {
    let mut st = state();
    let err = |st: &mut AuthorityState| st.web_snapshot(PLAYER).unwrap_err().to_string();
    assert_eq!(err(&mut st), "no_access");
    st.grants.grant_command(PLAYER, CommandPerm::Web);
    assert_eq!(err(&mut st), "partial_access");
    allowed(&mut st);
    run(&mut st, PLAYER, op(Kind::Configure, "route:add:desk")).unwrap();
    let bytes = st.web_snapshot(PLAYER).unwrap();
    let snap = mw_rehearsal::Snapshot::decode(&bytes).unwrap();
    let preview = mw_rehearsal::Rehearsal::load(&snap).unwrap();
    let routes = preview.report().routes;
    assert_eq!(routes, [(NODE_POS, config(&st))]);
}
